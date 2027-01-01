#!/usr/bin/env python3
"""A computer opponent for Hardline, to play against, copy and improve.

    python3 bot.py CODE                  join the match with this code
    python3 bot.py                       join any game waiting on your network
    python3 bot.py CODE --level hard     easy, normal or hard
    python3 bot.py CODE --server 192.168.1.20:7777
    python3 bot.py --create --server localhost --speed 4
                                         open a match itself, for another bot to join
    python3 bot.py CODE --team 2         on a team, with whoever else is on it

It needs Python 3.8 or later and nothing else, and plays through hardline-cli,
which has to be beside this file, on the PATH, or named with --cli. The bot sees
only what its own units see, the same as you do.

How it works: `Game` talks to hardline-cli, a line of JSON for each command.
`Bot.think` runs every second or so and does a little of everything: build the
next thing on the list, make units, send the army somewhere. Good places to start
changing it are `LEVELS`, `Bot.wishes` (what to build, in which order) and
`Bot.fight` (when to attack, and where).
"""

import argparse
import json
import math
import os
import random
import shutil
import subprocess
import sys
import time
from collections import Counter

# pause: seconds between two thoughts. lines: how many steel lines (a mine, a pump
# and a steelworks) to grow to. factories: of vehicles. wave: how many
# units to attack with at first, and how many more each time that fails (vehicles
# count as three). guards: how many units come before anything that can wait.
LEVELS = {
    "easy": dict(pause=4.0, lines=1, factories=1, wave=(8, 2), guards=2),
    "normal": dict(pause=1.5, lines=3, factories=2, wave=(10, 4), guards=4),
    "hard": dict(pause=0.7, lines=5, factories=4, wave=(16, 6), guards=9),
}
FIGHTERS = {"marine", "sergeant", "conscript", "rocketeer", "grenadier", "flak", "rocket_drone", "gatling_drone", "plasma_drone",
            "sniper", "jet", "commissar", "flamer", "cruise", "commando", "mech", "mortar", "cyborg", "fanatic"}
VEHICLES = {"atv", "tank", "plasma_tank", "gatling_tank", "heavy_tank", "flame_tank", "buggy", "tank_hunter"}
FOOT = FIGHTERS - {"rocket_drone", "gatling_drone", "plasma_drone", "mortar", "fanatic"}  # can capture things
FIGHTERS |= VEHICLES
# These carry only a few rounds even when they have all of them.
FEW = {"fanatic", "cruise", "sniper", "mortar"}
# What barracks train, in turn; whichever of these the bot's own side has.
SOLDIERS = ["marine", "conscript", "conscript", "marine", "rocketeer", "grenadier"]
# The same once an academy has unlocked them.
VETERANS = ["marine", "conscript", "sniper", "flamer", "rocketeer", "grenadier", "jet", "commissar"]
ELITES = ["mech", "cyborg", "rocketeer", "flamer", "commando", "fanatic", "sniper", "mortar", "mech", "cyborg"]
# What factories make, in turn, to begin with, with tank_design and with war_machines.
WAGONS = ["gatling_tank", "atv", "buggy"]
TANKS = ["tank", "heavy_tank", "tank", "flame_tank"]
MACHINES = ["plasma_tank", "tank_hunter", "tank", "heavy_tank"]
RESEARCH = ["furnaces", "defences", "armour", "veterans", "tank_design", "generators", "elites", "rounds", "drills", "pressure", "gunnery", "war_machines", "heavy_defences", "super_weapons"]
# Turrets, best last; the bot's own side has only some of them. Ships, aircraft,
# mines, suppressors and carriers it leaves to you: a good place to begin improving it.
TURRETS = ["autocannon_turret", "gatling", "launcher", "flame"]
HEAVY_TURRETS = ["plasma"]
LARGE = {"steelworks", "factory", "academy"}
# One of them, for whoever gets that far.
SUPER_WEAPONS = ["uplink", "silo"]
# What makes power: each side has its own.
POWER = ["windmill", "tesla"]


def distance(a, b):
    dq, dr = a[0] - b[0], a[1] - b[1]
    return max(abs(dq), abs(dr), abs(dq + dr))


class Refused(Exception):
    """The game said no, and why."""


class Game:
    """hardline-cli, kept running: a command in, a line of JSON out."""

    def __init__(self, cli):
        self.process = subprocess.Popen([cli, "play", "--json"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")

    def ask(self, command):
        try:
            self.process.stdin.write(command + "\n")
            self.process.stdin.flush()
        except OSError:
            sys.exit("hardline-cli has stopped")
        line = self.process.stdout.readline()
        if not line:
            sys.exit("hardline-cli has stopped")
        answer = json.loads(line)
        if "error" in answer:
            raise Refused(answer["error"])
        return answer

    def tell(self, command):
        """An order that may be refused; the bot thinks again soon anyway."""
        try:
            return self.ask(command)
        except Refused as why:
            if VERBOSE:
                print(f"  {command}: {why}")
            return None


class Bot:
    def __init__(self, game, level, starts, rivals, me):
        self.game, self.level = game, level
        self.me = me
        self.starts = starts  # all there are
        self.rivals = rivals  # where players of other teams began, by their number
        self.wave, self.more = level["wave"]
        self.attacking = 0  # how many set out, or 0 while at home
        self.target = None
        self.searched = set()
        self.squads = {}  # who is to capture, or to hold, which post
        self.angry = set()  # units told to go for any enemy
        self.badly_placed = Counter()
        self.reported = 0
        self.trained = 0
        self.driven = 0

    # --- looking ---------------------------------------------------------------

    def look(self, status):
        view = status["view"]
        self.time, self.speed = view["time"], max(view["speed"], 0.1)
        self.stock, self.net = dict(view["economy"]["stock"]), view["economy"]["net"]
        self.done = set(view["done"])
        self.power_made = 10.4 if "generators" in self.done else 8
        self.home = status["home"]
        mine = lambda x: x["owner"] == self.me
        players = view["players"]
        ours = lambda x: players[x["owner"]]["team"] == players[self.me]["team"]
        self.out = {i for i, p in enumerate(players) if p["out"]}
        self.friends = [b["at"] for b in view["buildings"] if b["def"] == "hq" and ours(b)]
        self.buildings = [b for b in view["buildings"] if mine(b)]
        self.units = [u for u in view["units"] if mine(u)]
        self.enemies = [u for u in view["units"] if not ours(u)]
        self.enemy_buildings = [b for b in view["buildings"] if not ours(b) and b["owner"] not in self.out]
        # Mines run out of ore. Those that soon will don't count, so that others follow.
        self.empty = [m["id"] for m in status["mines"] if not m["ore"]]
        ending = {m["id"] for m in status["mines"] if m["lasts"] < 40}
        self.count = Counter(b["def"] for b in self.buildings if b["id"] not in ending)
        self.ready = [b for b in self.buildings if b["site"] is None and b["online"]]
        self.standing = Counter(b["def"] for b in self.ready)
        self.sites = [b for b in self.buildings if b["site"]]
        self.drones = [u for u in self.units if u["def"] == "drone"]
        self.army = [u for u in self.units if u["def"] in FIGHTERS]
        # Tech buildings, and the objectives in a match for territory.
        self.posts = view["posts"]
        self.territory = bool(view["points"])
        self.held = lambda p: p["owner"] is not None and players[p["owner"]]["team"] == players[self.me]["team"]
        self.wrecks = sum(distance(w["hex"], self.home) < 14 for w in view["wrecks"]) if self.home else 0

    def queued(self, item):
        return sum(b["work"]["queue"].count(item) for b in self.buildings if b["work"])

    # --- thinking --------------------------------------------------------------

    def think(self, status):
        self.look(status)
        if any(u["def"] == "mcv" for u in self.units):
            self.game.tell("deploy")
            return
        if not self.home:
            return
        menu = self.game.ask("menu")
        offers = {o["id"]: o for o in menu["items"]}
        # A hub guides only so many drones, and those only so many sites.
        self.most_drones, self.most_sites = menu["drones"]["most"], menu["sites"]["most"]
        self.power = next(p for p in POWER if p in offers)
        # The best turret that needs nothing else first.
        open_now = lambda names: [t for t in names if t in offers and not offers[t]["note"]]
        self.turret = (open_now(TURRETS) or [None])[-1]
        self.heavy = (open_now(HEAVY_TURRETS) or [None])[-1]
        self.saving = None
        if VERBOSE and self.time > self.reported + 30:
            self.reported = self.time
            print(f"{self.time:.0f}s: " + ", ".join(f"{k} {v:.0f} ({self.net[k]:+.1f})" for k, v in self.stock.items()), "|", dict(self.count), "|", dict(Counter(u["def"] for u in self.units)))
        for mine in self.empty:
            self.game.tell(f"cancel {mine}")
        self.make_drones(offers)
        self.build(offers)
        self.make_army(offers)
        self.fight()
        self.strike()

    def pay(self, cost):
        """Set aside what something costs, if there is enough of everything."""
        if any(self.stock[k] < v for k, v in cost.items()):
            return False
        for k, v in cost.items():
            self.stock[k] -= v
        return True

    def make_drones(self, offers):
        want = 2 if self.standing["steelworks"] == 0 else 2 + self.count["steelworks"]
        want = min(want, self.most_drones)
        have = len(self.drones) + self.queued("drone")
        if have < want and offers["drone"]["at"] and self.pay(offers["drone"]["cost"]):
            self.game.tell("make drone")

    def wishes(self):
        """What the base should have, most important first: a building and how many."""
        have = self.count
        lines = min(self.level["lines"], 1 + self.standing["steelworks"])
        # Whatever is short comes before anything new.
        if self.stock["water"] < 80 and self.net["water"] < 0.5 and have["pump"]:
            yield "pump", self.standing["pump"] + 1
        if have["steelworks"]:
            yield self.power, min(1 + math.ceil(self.power_use() / self.power_made), 24)
        yield self.power, 1
        yield "pump", 1
        yield "mine", 1
        yield "steelworks", 1
        yield from self.turrets(1)
        yield "barracks", 1
        for n in range(2, lines + 1):
            yield "mine", n
            yield "pump", n
            yield "steelworks", n
            if n == 2:
                yield from self.turrets(2)
                yield "academy", 1
                yield "factory", 1
        if self.standing["steelworks"] >= min(2, self.level["lines"]):
            yield "academy", 1
            rich = 1 if self.stock["steel"] > 700 else 0
            yield "factory", min(self.level["factories"], self.standing["steelworks"]) + rich
            yield "barracks", 2 + rich
            yield "depot", 1
            yield from self.turrets(3)
            if self.heavy and self.stock["steel"] > 900:
                yield self.heavy, 1
        if "super_weapons" in self.done and self.stock["steel"] > 1500:
            for weapon in SUPER_WEAPONS:
                yield weapon, 1

    def turrets(self, number):
        """So many of any kind."""
        others = sum(self.count[t] for t in TURRETS if t != self.turret)
        if self.turret and number > others:
            yield self.turret, number - others

    def power_use(self):
        """Energy per second that what stands here needs, beyond what the hub makes."""
        per_second = {"steelworks": 6, "mine": 2, "pump": 1, "factory": 2, "academy": 2, "depot": 1, "barracks": 0.5, "gatling": 0.5, "autocannon_turret": 0.5, "launcher": 1, "flame": 0.8, "plasma": 3, "uplink": 12, "silo": 12}
        return max(0, sum(per_second.get(b["def"], 0) for b in self.buildings) - 3)

    def build(self, offers):
        if not self.drones or len(self.sites) >= min(len(self.drones), self.most_sites):
            return
        for what, number in self.wishes():
            if self.count[what] >= number:
                continue
            offer = offers.get(what)
            if not offer or offer["note"]:
                continue  # not for this side, or needs something else first, which is on the list too
            if not self.pay(offer["cost"]):
                self.saving = offer["cost"]
                return
            if self.place(what, offers) or what in ("pump", "mine", "steelworks", self.power):
                return

    def place(self, what, offers):
        """Put a building somewhere sensible, or a relay post on the way there."""
        try:
            places = self.game.ask(f"sites {what}")["sites"]
        except Refused:
            places = []
        good = [p for p in places if p["linked"] and not p["blocks_way"] and not self.badly_placed[tuple(p["at"])]]
        if what in (self.power, "barracks", "depot"):
            good.reverse()  # leave the room beside the hub to large buildings
        if what in TURRETS + HEAVY_TURRETS and good:
            good.sort(key=lambda p: distance(p["at"], self.front()))
        if good:
            at = good[0]["at"]
            if self.game.tell(f"build {what} {at[0]},{at[1]}"):
                if VERBOSE:
                    print(f"{self.time:.0f}s: {what} at {at}")
                return True
            self.badly_placed[tuple(at)] += 1
            return False
        # Everything near is taken, or out of reach: stretch the network.
        if what != "relay" and self.count["relay"] < 24 and self.pay(offers["relay"]["cost"]):
            far = [p for p in places if not p["linked"]]
            relays = [p for p in self.game.ask("sites relay")["sites"] if p["linked"]]
            if relays:
                to = far[0]["at"] if far else self.front()
                at = min(relays, key=lambda p: distance(p["at"], to))["at"]
                return bool(self.game.tell(f"build relay {at[0]},{at[1]}"))
        return False

    def soldier(self, offers):
        """Mostly rifles, with something against armour among them."""
        ranks = ELITES if "elites" in self.done else VETERANS if "veterans" in self.done else SOLDIERS
        can = [s for s in ranks if s in offers]
        # Aircraft about, and somebody who can only shoot at those?
        flying = sum(e["kind"] == "flying" and e["def"] != "drone" for e in self.enemies)
        if flying > sum(u["def"] == "flak" for u in self.units) and "flak" in offers:
            return "flak"
        self.trained += 1
        return can[self.trained % len(can)]

    def vehicle(self, offers):
        # Somebody to fetch the steel out of wrecks, where there are some.
        if self.wrecks > 1 and "scrapper" in offers and not self.queued("scrapper") and not any(u["def"] == "scrapper" for u in self.units):
            return "scrapper"
        ranks = MACHINES if "war_machines" in self.done else TANKS if "tank_design" in self.done else WAGONS
        can = [v for v in ranks if v in offers]
        self.driven += 1
        return can[self.driven % len(can)]

    def make_army(self, offers):
        keep = self.saving or {}
        # Enough guards first; then only what the economy doesn't need.
        poor = len(self.army) >= self.level["guards"] + 3 * self.standing["steelworks"]
        def affordable(cost):
            return all(self.stock[k] - (keep.get(k, 0) if poor else 0) >= v for k, v in cost.items())

        for item in RESEARCH:
            offer = offers.get(item)
            if self.standing["academy"] and offer and offer["available"] and not offer["queued"]:
                idle = any(b["def"] == "academy" and not b["work"]["queue"] for b in self.ready)
                if idle and affordable(offer["cost"]) and self.pay(offer["cost"]):
                    self.game.tell(f"make {item}")
                break
        for b in self.ready:
            if not b["work"] or len(b["work"]["queue"]) >= 2:
                continue
            if b["def"] == "factory":
                item = self.vehicle(offers)
            elif b["def"] == "barracks":
                # Tanks win matches: riflemen are for the time before them.
                # Elites are worth as much as those.
                if "elites" not in self.done and self.standing["factory"] and len(self.army) > 12 and self.stock["steel"] < 500:
                    continue
                item = self.soldier(offers)
            else:
                continue
            cost = offers[item]["cost"]
            if affordable(cost) and self.pay(cost):
                self.game.tell(f"make {item} {b['id']}")

    # --- fighting --------------------------------------------------------------

    def front(self):
        """Which way the enemy is, as far as is known."""
        hub = self.hub()
        goal = self.goal()
        if goal or hub:
            return goal or hub["at"]
        foreign = lambda s: all(distance(s, f) > 6 for f in self.friends + [self.home])
        new = lambda s: tuple(s) not in self.searched and foreign(s)
        others = [s for who, s in self.rivals.items() if who not in self.out and new(s)] or [s for s in self.starts if new(s)]
        if not others:
            self.searched.clear()
            others = [s for s in self.starts if foreign(s)]
        return min(others, key=lambda s: distance(s, self.home)) if others else self.home

    def hub(self):
        """The nearest one of an enemy's."""
        return min((b for b in self.enemy_buildings if b["def"] == "hq"), key=lambda b: distance(b["at"], self.home), default=None)

    def goal(self):
        """In a match for territory: the nearest objective that an enemy has."""
        theirs = [p["at"] for p in self.posts if "objective" in p["what"] and p["owner"] is not None and not self.held(p)]
        return min(theirs, key=lambda at: distance(at, self.home), default=None) if self.territory else None

    def capture(self):
        """A few soldiers for each thing worth holding; the army does without them."""
        by_id = {u["id"]: u for u in self.army if u["def"] in FOOT and self.fit(u)}
        wanted = [p for p in self.posts if "objective" in p["what"]] if self.territory else []
        tech = [p for p in self.posts if "objective" not in p["what"] and not self.held(p)]
        wanted += sorted(tech, key=lambda p: distance(p["at"], self.home))[:1]
        self.squads = {p["id"]: [i for i in self.squads.get(p["id"], []) if i in by_id] for p in wanted}
        busy = {i for s in self.squads.values() for i in s}
        # Not the first of them: those guard the base.
        spare = len(self.army) - len(busy) - 3
        for p in sorted(wanted, key=lambda p: (self.held(p), distance(p["at"], self.home))):
            squad, size = self.squads[p["id"]], 1 if self.held(p) else 3
            while len(squad) < size and spare > 0:
                free = [u for i, u in by_id.items() if i not in busy]
                if not free:
                    break
                who = min(free, key=lambda u: distance(u["hex"], p["at"]))["id"]
                squad.append(who)
                busy.add(who)
                spare -= 1
            there = 0 if "objective" in p["what"] else 2
            someone = any(distance(by_id[i]["hex"], p["at"]) <= there for i in squad)
            away = [by_id[i] for i in squad if distance(by_id[i]["hex"], p["at"]) > (2 if someone else there) and not by_id[i]["moving"] and not by_id[i]["own"]["attack"]]
            self.order(away, "move", f"{p['at'][0]},{p['at'][1]}")
        self.army = [u for u in self.army if u["id"] not in busy]

    def order(self, units, command, place):
        ids = ",".join(str(u["id"]) for u in units)
        if ids:
            self.game.tell(f"{command} {ids} {place}")

    def fight(self):
        new = [u for u in self.army if u["id"] not in self.angry]
        if new:
            self.order(new, "stance", "attack")
            self.angry.update(u["id"] for u in new)
        self.capture()
        # An enemy at the gates comes first, for everyone who is near.
        near = lambda e: min((distance(e["hex"], b["at"]) for b in self.buildings), default=99)
        # What is under water is for ships to fight.
        raiders = sorted((e for e in self.enemies if near(e) <= 9 and not e.get("under")), key=near)
        if raiders:
            guards = [u for u in self.army if distance(u["hex"], self.home) < 20 and not u["own"]["attack"] and self.fit(u)]
            self.order(guards, "attack", raiders[0]["id"])
            if not self.attacking:
                return
        fit = [u for u in self.army if self.fit(u)]
        strength = sum(3 if u["def"] in VEHICLES or u["def"] in ("mech", "cyborg") else 1 for u in fit)
        if self.attacking and strength < self.attacking * 0.35:
            print(f"{self.time:.0f}s: the attack has failed")
            self.attacking = 0
            self.wave += self.more
        elif not self.attacking and strength >= self.wave:
            print(f"{self.time:.0f}s: attacking with {len(fit)} units")
            self.attacking = strength
        if self.attacking:
            self.advance(fit)
            self.retire([u for u in self.army if not self.fit(u)])
        else:
            self.retire(self.army)

    def strike(self):
        """The super weapon, as soon as there is something to hit."""
        # The bomber goes ahead of the army, and not onto it.
        hub = self.hub()
        ready = any(p["what"] == "airfield" and p["owner"] == self.me and p["reload"] == 0 and not p["stunned"] for p in self.posts)
        if ready and self.attacking and hub:
            far = min((distance(u["hex"], hub["at"]) for u in self.army), default=99)
            if 8 <= far <= 16 and self.game.tell(f"bomb {hub['at'][0]},{hub['at'][1]}"):
                print(f"{self.time:.0f}s: the bomber is on its way")
        for weapon in (b for b in self.ready if b["def"] in SUPER_WEAPONS and (b["charge"] or 0) >= 240):
            hub = [b for b in self.enemy_buildings if b["def"] == "hq"]
            to = hub or self.enemy_buildings
            if to and self.game.tell(f"strike {weapon['id']} {to[0]['at'][0]},{to[0]['at'][1]}"):
                print(f"{self.time:.0f}s: the super weapon has fired")

    def fit(self, unit):
        """Has enough rounds and energy to go anywhere."""
        own = unit["own"]
        return (own["ammo"] or 0) > (0 if unit["def"] in FEW else 8) and own["energy"] > 15 and not own["fleeing"]

    def advance(self, units):
        to = self.front()
        hub = None if self.goal() else self.hub()
        idle = [u for u in units if not u["own"]["attack"]]
        close = [u for u in idle if distance(u["hex"], to) <= 9]
        if hub:
            # Whoever shoots back first, then the hub: nothing else decides a match.
            here = [e for e in self.enemies if distance(e["hex"], to) <= 9 and e["def"] in FIGHTERS]
            self.order(close, "attack", here[0]["id"] if here else hub["id"])
        elif self.goal():
            self.order([u for u in close if not u["moving"]], "move", f"{to[0]},{to[1]}")
        elif close:
            self.searched.add(tuple(to))
        # The rest stays together: the first ones wait halfway for the last.
        rest = [u for u in idle if u not in close]
        if not rest:
            return
        ahead = min(distance(u["hex"], to) for u in rest)
        behind = max(distance(u["hex"], to) for u in rest)
        if behind - ahead > 12 and ahead > 12:
            rest = [u for u in rest if distance(u["hex"], to) > ahead + 6]
        self.move([u for u in rest if not u["moving"] or random.random() < 0.1], to)

    def retire(self, units):
        """To the depot, where there are rounds, or to the side the enemy comes from."""
        depot = next((b for b in self.ready if b["def"] == "depot"), None)
        post = depot["at"] if depot else self.home
        self.move([u for u in units if distance(u["hex"], post) > 4 and not u["moving"] and not u["own"]["attack"]], post)

    def move(self, units, to):
        # Right on top of a building there is no room: aim beside it.
        q, r = to[0] + random.randint(-2, 2), to[1] + random.randint(-2, 2)
        self.order(units, "move", f"{q},{r}")


def find_cli(named):
    here = os.path.dirname(os.path.abspath(__file__))
    places = [named] if named else [os.path.join(here, "hardline-cli"), os.path.join(here, "../MacOS/hardline-cli"), os.path.join(here, "../target/release/hardline-cli"), os.path.join(here, "../target/debug/hardline-cli"), shutil.which("hardline-cli")]
    for p in places:
        if p and os.path.isfile(p):
            return p
    sys.exit("Can't find hardline-cli. Name it with --cli")


def find_match(game):
    """The first game on the network that waits for a player."""
    print("Looking for a game on your network...")
    while True:
        try:
            for server in game.ask("servers --index http://127.0.0.1:1")["servers"]:
                for match in server["matches"]:
                    if server["playable"] and not match["started"] and not match["full"]:
                        return match["code"], server["address"]
        except Refused:
            pass  # nobody yet
        time.sleep(2)


def lobby(game, status, side, team):
    """Take a start away from the others, and wait for the match to begin."""
    chosen = None
    while status["state"] == "lobby":
        room, me = status["lobby"], status["you"]
        teams = [p["team"] for p in room["players"]]
        key = (room["map"]["checksum"], teams)
        if key != chosen and len(room["players"]) > 1:
            chosen = key
            taken = [p["start"] for i, p in enumerate(room["players"]) if i != me]
            rivals = [p["start"] for p in room["players"] if p["team"] != teams[me]] or taken
            free = [i for i in range(len(room["starts"])) if i not in taken]
            best = max(free, key=lambda i: min(distance(room["starts"][i], room["starts"][t]) for t in rivals))
            game.tell(f"choose {side} {best + 1}" + (f" team {team}" if team else ""))
        elif not room["players"][me]["ready"] and len(room["players"]) > 1:
            game.tell("ready")
        starts = room["starts"]
        rivals = {i: starts[p["start"]] for i, p in enumerate(room["players"]) if p["team"] != teams[me]}
        status = game.ask("wait 5")
    return starts, rivals, status


def main():
    global VERBOSE
    sys.stdout.reconfigure(line_buffering=True)
    p = argparse.ArgumentParser(description="A computer opponent for Hardline.")
    p.add_argument("code", nargs="?", help="the match's code; without one, any game on the network")
    p.add_argument("--server", help="the server's address, if the match isn't found by its code")
    p.add_argument("--create", action="store_true", help="open a match on --server and wait there")
    p.add_argument("--speed", default="1", help="how fast that match runs")
    p.add_argument("--seed", help="which map it is played on")
    p.add_argument("--players", type=int, default=2, help="how many can play in that match, 2 to 8")
    p.add_argument("--mode", choices=["conquest", "territory"], default="conquest", help="what it takes to win that match")
    p.add_argument("--team", type=int, help="whoever has the same one is an ally")
    p.add_argument("--level", choices=LEVELS, default="normal")
    p.add_argument("--name", help="what others see")
    p.add_argument("--side", choices=["alliance", "federation"], help="either, if left out")
    p.add_argument("--cli", help="where hardline-cli is")
    p.add_argument("--verbose", action="store_true", help="say what it builds, and what is refused")
    args = p.parse_args()
    VERBOSE = args.verbose
    game = Game(find_cli(args.cli))
    code, server = args.code, args.server
    if not code and not args.create:
        code, server = find_match(game)
    name = (args.name or f"Bot {args.level}").replace(" ", "-")
    how = f"create --speed {args.speed} --players {args.players} --mode {args.mode}" + (f" --seed {args.seed}" if args.seed else "") if args.create else f"join {code}"
    try:
        status = game.ask(f"{how} --name {name}" + (f" --server {server}" if server else ""))
    except Refused as why:
        sys.exit(f"Can't join: {why}")
    print(f"In match {status['code']}, level {args.level}")
    starts, rivals, status = lobby(game, status, args.side or random.choice(["alliance", "federation"]), args.team)
    bot = Bot(game, LEVELS[args.level], starts, rivals, status["you"])
    while status["state"] in ("playing", "reconnecting"):
        if status["state"] == "playing" and status["view"]["speed"] > 0:
            bot.think(status)
            if status["you"] in bot.out:
                break
        time.sleep(LEVELS[args.level]["pause"])
        status = game.ask("status")
    print({"won": "The bot has won", "lost": "The bot has lost", "draw": "A draw"}.get(status["outcome"], status["why"] or ("The bot is out" if status["view"] and status["you"] in bot.out else "The match is over")))
    game.tell("leave")


VERBOSE = False
if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
