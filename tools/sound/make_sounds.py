#!/usr/bin/env python3
"""Makes every sound of the game: assets/sounds/*.ogg and CREDITS.md there.

    python3 tools/sound/make_sounds.py CACHE            everything
    python3 tools/sound/make_sounds.py CACHE rifle nuke only these
    python3 tools/sound/make_sounds.py CACHE --reel out.wav   one after the other, to listen to

Needs numpy, ffmpeg and 7z. The recordings all come from OpenGameArt and are public
domain (CC0); they are downloaded into CACHE the first time, about 300 MB. Whatever has
no recording is made here from noise and sines.

Each entry of SOUNDS makes one sound, as a list of variants, so that what is heard often
doesn't always sound the same. How loud each is in the game, how far it carries and how
many there may be at once is in assets/data/sounds.ron.
"""

import fcntl
import glob
import hashlib
import html
import os
import re
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from urllib.parse import unquote

import numpy as np

SR = 44100
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "../../assets/sounds")
CACHE = None
USED = {}
AGENT = "Mozilla/5.0 (X11; Linux x86_64)"

# --- recordings ----------------------------------------------------------------


def fetch(page):
    """The files of a page on OpenGameArt, unpacked."""
    at = os.path.join(CACHE, page)
    os.makedirs(at, exist_ok=True)
    if os.path.exists(at + "/.done"):
        return at
    # Several of us may want it at the same time.
    with open(at + "/.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if os.path.exists(at + "/.done"):
            return at
        curl = lambda url, to: subprocess.run(["curl", "-sfL", "--retry", "3", "-A", AGENT, "-o", to, url], check=True)
        curl("https://opengameart.org/content/" + page, at + "/page.html")
        text = open(at + "/page.html", errors="replace").read()
        if "CC0" not in re.findall(r"license-name'?\"?>([^<]+)<", text):
            sys.exit(f"{page} is no longer CC0: look at it before using it")
        for url in sorted(set(re.findall(r'<a href="(https?://opengameart\.org/sites/default/files/[^"]+\.(?:zip|7z|wav|ogg|mp3|flac))"', text))):
            to = os.path.join(at, re.sub(r"[^A-Za-z0-9._-]", "_", unquote(url.rsplit("/", 1)[1])))
            curl(url, to)
            if to.endswith((".zip", ".7z")):
                subprocess.run(["7z", "x", "-y", "-o" + to.rsplit(".", 1)[0], to], check=True, stdout=subprocess.DEVNULL)
        open(at + "/.done", "w").close()
    return at


def rec(page, name, start=0.0, length=None):
    """A recording as an array; `name` is part of the path of the file."""
    at = fetch(page)
    found = sorted(p for p in glob.glob(at + "/**/*", recursive=True) if name in p[len(at):] and p.lower().endswith((".wav", ".ogg", ".mp3", ".flac")))
    if not found:
        sys.exit(f"{page} has no {name}")
    USED.setdefault(NOW[0], set()).add(page)
    cut = ["-ss", str(start)] + (["-t", str(length)] if length else [])
    raw = subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-i", found[0], *cut, "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, np.float32).astype(np.float64)
    return x / max(np.abs(x).max(), 1e-6)


# --- tools ---------------------------------------------------------------------

NOW = [None]


def rng(*what):
    return np.random.default_rng(int(hashlib.md5(repr((NOW[0], *what)).encode()).hexdigest()[:8], 16))


def n(seconds):
    return int(seconds * SR)


def t(seconds):
    return np.arange(n(seconds)) / SR


def envelope(x, wide=0.01):
    k = max(int(wide * SR), 1)
    s = np.cumsum(np.concatenate([np.zeros(k), x * x]))
    return np.sqrt(np.maximum(s[k:] - s[:-k], 0) / k)


def band(x, low=0, high=None, soft=0.35):
    """Only what is between two frequencies, with soft edges (in octaves)."""
    f = np.fft.rfftfreq(len(x), 1 / SR) + 1e-3
    g = np.ones_like(f)
    if low:
        g *= 1 / (1 + (low / f) ** (2 / soft))
    if high:
        g *= 1 / (1 + (f / high) ** (2 / soft))
    return np.fft.irfft(np.fft.rfft(x) * g, len(x))


def pitch(x, by):
    """Faster and higher, or slower and lower."""
    m = int(len(x) / by)
    return np.interp(np.arange(m) * by, np.arange(len(x)), x)


def fade(x, into=0.002, out=0.05):
    x = x.copy()
    a, b = min(n(into), len(x) // 2), min(n(out), len(x) // 2)
    if a:
        x[:a] *= np.linspace(0, 1, a)
    if b:
        x[-b:] *= np.linspace(1, 0, b) ** 2
    return x


def mix(*layers):
    """Pairs or triples: a sound, how loud, and when it starts."""
    layers = [(l + (0.0,))[:3] if isinstance(l, tuple) else (l, 1.0, 0.0) for l in layers]
    out = np.zeros(max(n(at) + len(x) for x, _, at in layers))
    for x, k, at in layers:
        out[n(at):n(at) + len(x)] += x * k
    return out


def one(x):
    return x / max(np.abs(x).max(), 1e-9)


def drive(x, k):
    """Louder than fits: what a microphone does close to a gun."""
    return np.tanh(one(x) * k) / np.tanh(k)


def room(x, seconds=0.8, wet=0.3, dark=2500, seed=0):
    """The echo of open country."""
    m = n(seconds)
    ir = rng("room", seed).standard_normal(m) * np.exp(-np.arange(m) / m * 6)
    ir = band(ir, 90, dark)
    ir[: n(0.012)] = 0
    size = len(x) + m
    y = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(ir, size), size)
    dry = np.concatenate([x, np.zeros(m)])
    return dry + one(y) * wet * np.abs(x).max()


def trim(x, floor=0.02):
    """Without the silence before and after."""
    e = envelope(x)
    on = np.nonzero(e > e.max() * floor)[0]
    return x[max(on[0] - n(0.004), 0): on[-1] + 1]


def pieces(x, high=0.25, low=0.04, gap=0.12):
    """A recording with several sounds in it, cut up."""
    e, out, start, quiet = envelope(x, 0.02), [], None, 0
    step = n(0.01)
    top = e.max()
    for i in range(0, len(x), step):
        if start is None:
            if e[i] > top * high:
                back = i
                while back > 0 and e[back] > top * low * 0.5 and i - back < n(0.25):
                    back -= step
                start, quiet = max(back, 0), 0
        elif e[i] < top * low:
            quiet += step
            if quiet > n(gap):
                out.append(x[start: i - quiet + step]); start = None
        else:
            quiet = 0
    if start is not None:
        out.append(x[start:])
    return out


def loop(x, cross=0.35):
    """Its end runs into its beginning."""
    m = min(n(cross), len(x) // 3)
    a = np.linspace(0, 1, m)
    y = x[m:].copy()
    y[-m:] = y[-m:] * np.sqrt(1 - a) + x[:m] * np.sqrt(a)
    return y


def level(x, wide=0.4):
    """Evens out how loud a loop is."""
    e = np.sqrt(np.convolve(np.pad(x * x, n(wide) // 2, mode="wrap"), np.ones(256) / 256, "same")[n(wide) // 2:][: len(x)] + 1e-9)
    s = np.fft.irfft(np.fft.rfft(e) * (np.fft.rfftfreq(len(e), 1 / SR) < 1 / wide), len(e))
    return x / np.maximum(s, s.max() * 0.2)


# --- made of nothing -----------------------------------------------------------


def noise(seconds, low=0, high=None, seed=0, tilt=0.0):
    """Hiss; with `tilt` 1 it is as dark as wind."""
    x = rng("noise", seed, low, high).standard_normal(n(seconds))
    if tilt:
        f = np.fft.rfftfreq(len(x), 1 / SR)
        x = np.fft.irfft(np.fft.rfft(x) / np.maximum(f, 25) ** tilt, len(x))
    return one(band(x, low, high) if low or high else x)


def tone(start, end, seconds, bend=1.0, shape="sine", wobble=0.0, rate=6.0):
    """A sweep from one pitch to another."""
    k = np.linspace(0, 1, n(seconds)) ** bend
    f = start * (end / start) ** k * (1 + wobble * np.sin(2 * np.pi * rate * t(seconds)[: len(k)]))
    p = np.cumsum(f) / SR
    if shape == "sine":
        return np.sin(2 * np.pi * p)
    if shape == "saw":
        return sum(np.sin(2 * np.pi * p * h) / h for h in range(1, 14) if max(start, end) * h < 16000) * 0.6
    return sum(np.sin(2 * np.pi * p * h) / h for h in range(1, 16, 2) if max(start, end) * h < 16000) * 0.8


def decay(seconds, life, attack=0.002):
    x = np.exp(-t(seconds) / life)
    a = max(n(attack), 1)
    x[:a] *= np.linspace(0, 1, a)
    return x


def thump(hz=70, seconds=0.5, life=0.12, drop=0.4):
    """The push in the stomach."""
    return tone(hz * 2.2, hz * drop, seconds, 0.35) * decay(seconds, life)


def crackle(seconds, per_second, seed=0, low=800, high=9000, life=0.004):
    """Sparks, embers, Geiger counters."""
    r, x = rng("crackle", seed), np.zeros(n(seconds) + n(life * 6) + 9)
    for at in r.uniform(0, seconds, int(per_second * seconds)):
        m = n(life * 6)
        x[n(at): n(at) + m] += r.standard_normal(m) * np.exp(-np.arange(m) / n(life)) * r.uniform(0.2, 1) ** 2
    return one(band(x[: n(seconds)], low, high))


def dying(x, life, attack=0.002):
    """A recording that fades like `decay`."""
    e = np.exp(-np.arange(len(x)) / SR / life)
    a = max(n(attack), 1)
    e[:a] *= np.linspace(0, 1, a)
    return x * e


def wavy(seconds, slow=0.25, seed=0, least=0.35):
    """Something that comes and goes, the same at both ends."""
    r, x = rng("wavy", seed), np.zeros(n(seconds))
    for h in range(1, max(int(seconds * slow), 1) + 2):
        x += np.sin(2 * np.pi * (h * np.arange(len(x)) / len(x) + r.uniform())) / h ** 0.5
    x = (x - x.min()) / (x.max() - x.min())
    return least + (1 - least) * x


# --- the sounds ----------------------------------------------------------------

OGA = dict(
    guns="the-free-firearm-sound-library", shop="68-workshop-sounds", bang="25-cc0-bang-firework-sfx", sea="battle-at-sea", navy="tiny-naval-battle-sounds-set", war="war-on-water-sndfx",
    grunts="grunts-male-death-and-pain", yells="male-gruntyelling-sounds", falls="75-cc0-breaking-falling-hit-sfx", metal="100-cc0-metal-and-wood-sfx",
    misc="100-cc0-sfx", misc2="100-cc0-sfx-2", scifi="60-cc0-sci-fi-sfx", scifi2="50-cc0-sci-fi-sfx", loops="30-cc0-sfx-loops", water="40-cc0-water-splash-slime-sfx",
    ui="interface-sounds", steps="fantozzis-footsteps-grasssand-stone", electric="electricity-game-sound-pack",
)


def r_(short, name, *a):
    return rec(OGA.get(short, short), name, *a)


def shots(name, times, length=0.55, speed=1.0, seed=0, hard=1.8, dark=9500, push=0.4):
    """Single shots out of a recording from a firing range."""
    out = []
    for i, at in enumerate(times):
        x = band(pitch(r_("guns", name, max(at - 0.02, 0), length), speed), 90, dark)
        i0 = int(np.abs(x).argmax())
        x = x[max(i0 - n(0.004), 0):]
        out.append(fade(mix((drive(x, hard), 1), (thump(100, 0.16, 0.035), push)), 0.0008, min(0.3, length * 0.6)))
    return out


def rifle():
    return shots("AK-47/C_28P", [0.61, 3.25, 6.02, 9.15], 0.7)


def carbine():
    return shots("AR-15/D_32P", [0.7, 5.64], 0.6, 1.06) + shots("Savage 10 .300 Blackout/T_27P", [0.95, 4.96], 0.6, 1.1)


def smg():
    return shots("Carl Gustav M45/G_31P", [0.31, 3.5, 6.72], 0.45, 1.05, dark=6000, push=0.25)


def pistol():
    return shots("1911/A_42P", [0.94, 5.0], 0.8, 0.94) + shots("Smith & Wesson 642/V_27P", [0.8, 6.21], 0.8, 0.92)


def gatling():
    return shots("PPSh/P_30P", [0.96, 4.38, 8.24, 11.42, 15.09], 0.24, 0.84, hard=3, push=0.8)


def autocannon():
    return [room(fade(mix((drive(pitch(trim(r_("bang", f"shot_0{i + 1}")), 0.7), 3), 0.9), (thump(80, 0.25, 0.05), 1.0), (r_("metal", f"metal_hit_0{i + 1}") * 0.3, 0.5, 0.02)), 0.0005, 0.1), 0.4, 0.15, 2600, i) for i in range(3)]


def sniper():
    return shots("Mosin Nagant/M_21P", [1.03, 5.02, 9.15, 14.13], 2.6, 0.9, hard=2.4, push=0.7)


def cannon():
    return [room(fade(mix((drive(pitch(r_("sea", "cannon_fire_1", 0, 1.6), 1.25 + 0.1 * i), 2.2), 1), (drive(trim(r_("bang", f"cannon_0{1 + i}")), 2.5), 0.75), (thump(62, 0.5, 0.11), 0.9), (shots("Mossberg/N_26P", [[0.78, 4.57, 7.94][i % 3]], 0.9, 0.6)[0], 0.6)), 0.0005, 0.4), 0.9, 0.2, 1800, i) for i in range(4)]


def howitzer():
    return [room(fade(mix((drive(pitch(r_("sea", "cannon_fire_1", 0, 2.5), 0.72 + 0.07 * i), 2.6), 1), (pitch(r_("navy", "GunShotGverb"), 0.75 + 0.1 * i), 0.7), (thump(42, 0.9, 0.22), 1)), 0.0005, 0.7), 1.8, 0.3, 1300, i) for i in range(3)]


def mortar():
    return [fade(mix((tone(260, 90, 0.25, 0.6) * decay(0.25, 0.06), 1), (noise(0.35, 200, 2500, i) * decay(0.35, 0.07), 0.8), (r_("metal", f"metal_hit_0{3 + i}"), 0.25)), 0.001, 0.1) for i in range(3)]


def grenade():
    return [fade(mix((pitch(r_("war", "throwgrenade"), 0.9 + 0.12 * i), 0.8), (noise(0.22, 250, 3000, i) * decay(0.22, 0.05), 0.5), (r_("metal", f"keys_0{1 + i}")[: n(0.2)], 0.2)), 0.002, 0.08) for i in range(3)]


def rocket():
    whole = r_("rocket-launch", "launch")
    a = envelope(whole, 0.05).argmax() - n(0.3)
    return [fade(mix((pitch(whole[max(a, 0): max(a, 0) + n(1.9)], 1.05 + 0.12 * i), 0.75), (noise(1.3, 250, 5000, i, 0.4) * decay(1.3, 0.35, 0.03), 0.9), (thump(85, 0.3, 0.07), 0.6), (trim(r_("flare-ignition", "ignition"))[: n(0.7)], 0.3)), 0.004, 0.5) for i in range(4)]


def cruise():
    return [fade(mix((dying(pitch(r_("rocket-engine", "rocket_engine", 0, 3.4), 1.15), 1.1, 0.05), 0.7), (noise(2.8, 150, 4500, i, 0.5) * decay(2.8, 0.8, 0.08), 0.9), (thump(60, 0.6, 0.15), 0.7)), 0.01, 0.9) for i in range(2)]


def flak():
    return [room(fade(mix((drive(trim(r_("bang", f"cannon_0{4 + i}")), 3), 1), (thump(75, 0.3, 0.06), 0.9), (r_("metal", f"metal_slam_01"), 0.3, 0.05)), 0.0005, 0.2), 0.7, 0.2, 2200, i) for i in range(2)]


def flame():
    s = 3.0
    return [loop(mix((noise(s, 110, 2600, 1, 0.55) * wavy(s, 9, 1, 0.55), 1), (noise(s, 1800, 7000, 2) * wavy(s, 13, 2, 0.3), 0.16), (crackle(s, 60, 1), 0.12)), 0.4)]


def plasma():
    out = []
    for i in range(4):
        hz = 900 * (1 + 0.12 * i)
        zap = tone(hz * 2.4, hz * 0.16, 0.5, 0.45, "saw") * decay(0.5, 0.11)
        ring = tone(hz * 0.5, hz * 0.42, 0.7, 1, "sine", 0.03, 31) * decay(0.7, 0.2, 0.01)
        out.append(room(fade(mix((drive(band(zap, 90, 6500), 2), 1), (ring, 0.45), (thump(70, 0.35, 0.09), 0.9), (r_("scifi", f"sfx_15{'abc'[i % 3]}"), 0.4), (noise(0.3, 2500, 9000, i) * decay(0.3, 0.04), 0.3)), 0.001, 0.2), 0.8, 0.25, 4000, i))
    return out


def torpedo():
    return [fade(mix((r_("war", "torpedo1"), 0.8), (r_("water", f"splash_0{4 + i}"), 0.7, 0.1), (r_("water", "loop_bubbles_02", i, 1.4), 0.4, 0.3)), 0.005, 0.5) for i in range(2)]


def bomb_fall():
    return [fade(tone(1700 - 150 * i, 620, 1.1, 1.2, "sine", 0.008, 9) * np.linspace(0.25, 1, n(1.1)) + 0.12 * noise(1.1, 500, 3500, i), 0.15, 0.05) for i in range(3)]


def hit_dirt():
    return [fade(mix((r_("falls", f"rock_falling_0{4 + i}"), 0.6), (noise(0.14, 200, 3500, i) * decay(0.14, 0.02), 1), (thump(120, 0.1, 0.02), 0.4)), 0.0005, 0.08) for i in range(5)]


def hit_metal():
    r = [("falls", "metal_hit_01"), ("falls", "metal_hit_03"), ("metal", "metal_hit_01"), ("metal", "metal_hit_05"), ("metal-impact-sounds", "clink1"), ("metal-impact-sounds", "clink3")]
    return [fade(mix((trim(r_(*k)), 0.9), (noise(0.06, 2500, 11000, i) * decay(0.06, 0.008), 0.5), (tone(3200 + 500 * i, 2300, 0.3, 0.7) * decay(0.3, 0.05), 0.14)), 0.0005, 0.08) for i, k in enumerate(r)]


def hit_stone():
    return [fade(mix((r_("falls", f"rock_breaking_0{1 + i}"), 0.8), (noise(0.1, 600, 6000, i) * decay(0.1, 0.02), 0.6)), 0.0005, 0.1) for i in range(3)]


def boom_small():
    src = [("bang", "bang_01"), ("bang", "bang_04"), ("bang", "bang_07"), ("explosions-4", "explosion3"), ("dull-explosion", "dull")]
    return [room(fade(mix((drive(trim(r_(*k))[: n(1.0)], 2.2), 1), (thump(70, 0.4, 0.09), 0.7), (r_("falls", f"rock_falling_0{1 + i}"), 0.3, 0.12)), 0.0005, 0.35), 0.8, 0.2, 1800, i) for i, k in enumerate(src)]


def boom_medium():
    src = [("chunky-explosion", "Chunky", 0, 2.4), ("sea", "cannon_hit_ship_short", 0, 2.4), ("navy", "ExplosionMetalGverb", 0, 1.5), ("bang", "cannon_02", 0, 1.8)]
    return [room(fade(mix((drive(r_(*k), 2.4), 1), (thump(52, 0.7, 0.17), 0.9), (noise(1.4, 60, 1400, i, 0.5) * decay(1.4, 0.35), 0.6), (r_("falls", f"rock_falling_0{1 + i}"), 0.35, 0.25), (r_("falls", f"metal_falling_0{1 + i}"), 0.2, 0.45)), 0.0005, 0.7), 1.3, 0.3, 1500, i) for i, k in enumerate(src)]


def boom_large():
    out = []
    for i, k in enumerate([("sea", "cannon_hit_1", 0, 3.2), ("chunky-explosion", "Chunky", 0, 3.6), ("sea", "ship_destroyed_short", 0.2, 3.6)]):
        body = pitch(r_(*k), 0.8)
        x = mix((drive(body, 2.8), 1), (pitch(r_("muffled-distant-explosion", "Muffled"), 1.2)[: n(3)], 0.8), (thump(38, 1.2, 0.3), 1), (noise(2.6, 40, 900, i, 0.6) * decay(2.6, 0.7), 0.7), (r_("falls", f"falling_0{1 + i}"), 0.3, 0.5), (r_("falls", f"rock_falling_0{1 + i}"), 0.3, 0.9))
        out.append(room(fade(x, 0.0005, 1.2), 2.0, 0.35, 1100, i))
    return out


def boom_plasma():
    out = []
    for i in range(3):
        x = mix((drive(trim(r_("scifi2", f"explosion_0{1 + i % 2}")), 2), 0.9), (tone(1500 + 200 * i, 70, 0.8, 0.5, "saw") * decay(0.8, 0.2), 0.45), (crackle(1.1, 140, i, 2000, 11000) * decay(1.1, 0.4), 0.35), (thump(55, 0.6, 0.15), 1), (tone(330, 300, 1.2, 1, "sine", 0.05, 23) * decay(1.2, 0.35, 0.02), 0.25))
        out.append(room(fade(x, 0.001, 0.5), 1.2, 0.3, 3500, i))
    return out


def flak_burst():
    return [room(fade(mix((drive(trim(r_("bang", f"fw_0{k}")), 2.5), 1), (thump(80, 0.3, 0.06), 0.6)), 0.0005, 0.4), 1.2, 0.35, 1800, k) for k in (1, 3, 5)]


def splash_small():
    return [fade(trim(r_("water", f"splash_{k}")), 0.002, 0.2) for k in ("02", "04", "08", "12")]


def splash_big():
    return [fade(mix((r_("navy", f"WaterSurfaceExplosion0{k}"), 1), (thump(45, 0.7, 0.18), 0.6), (r_("water", f"splash_0{k}"), 0.3, 0.3)), 0.001, 0.8) for k in (1, 3, 5)]


def collapse():
    out = []
    for i in range(3):
        parts = [(r_("falls", f), 0.5, 0.15 + 0.23 * j) for j, f in enumerate(["breaking_01", f"falling_0{1 + i}", "metal_falling_01", f"rock_breaking_0{1 + i}", "falling_04", "metal_falling_02", f"rock_falling_0{1 + i}", "glass_breaking_01"])]
        x = mix((noise(3.2, 50, 1500, i, 0.6) * decay(3.2, 1.0, 0.15), 0.9), (thump(40, 1.0, 0.25), 0.8), (thump(46, 0.8, 0.2), 0.6, 0.6), *parts, (pitch(r_("misc2", "stones_01"), 0.7), 0.5, 1.5), (pitch(r_("misc2", "stones_03"), 0.7), 0.4, 1.9))
        out.append(room(fade(x, 0.01, 1.2), 1.5, 0.25, 1500, i))
    return out


def death():
    cries = [trim(p) for p in pieces(r_("grunts", "death_pain"), 0.2, 0.04, 0.25) if n(0.18) < len(p) < n(4)]
    cries += [trim(r_("war", f"scream{k}")) for k in (1, 2, 3)]
    # Through the open air, and not all by the same man.
    return [room(fade(band(pitch(c, 0.92 + 0.045 * (i % 5)), 140, 7500), 0.005, 0.12), 0.7, 0.13, 3000, i) for i, c in enumerate(cries)]


def throat(seconds, notes, formants, rough=0.3, breath=0.3, seed=0, growl=0.0):
    """An animal's voice: pulses from its throat through the shape of its mouth.
    `notes`: how high, from the start to the end; `formants`: (hertz, how wide, how loud)."""
    k = np.linspace(0, 1, n(seconds))
    high = np.interp(k, np.linspace(0, 1, len(notes)), notes)
    wander = noise(seconds, 2, 26, seed) / 3.0
    phase = np.cumsum(high * (1 + rough * 0.28 * wander)) / SR
    saw = 1 - 2 * (phase % 1.0)
    # Every other pulse weaker, which makes it hoarse.
    hoarse = saw * (1 - rough * 0.7 * ((phase % 2.0) > 1.0)) * (1 - growl * (0.5 + 0.5 * np.sin(2 * np.pi * np.cumsum(27 + 6 * wander) / SR)))
    air = noise(seconds, 300, 7000, seed + 1) * (0.35 + 0.65 * (phase % 1.0 < 0.5))
    x = hoarse + breath * air * 0.4
    spectrum, f = np.fft.rfft(x), np.fft.rfftfreq(len(x), 1 / SR)
    shape = sum(loud / (1 + ((f - at) / wide) ** 2) for at, wide, loud in formants) + 0.03
    x = np.fft.irfft(spectrum * shape * (f > 30), len(x))
    return x / np.abs(x).max()


def dog():
    """Two or three barks, or a snarl with one at the end."""
    out = []
    def bark(i, up):
        x = throat(0.17, [260 * up, 520 * up, 430 * up, 210 * up], [(700, 260, 1), (1500, 380, 0.8), (2900, 600, 0.35)], 0.65, 0.9, 40 + i)
        return drive(x * np.interp(np.linspace(0, 1, len(x)), [0, 0.08, 0.45, 1], [0, 1, 0.75, 0]), 2.2)
    for i in range(6):
        up = 0.86 + 0.05 * (i % 4)
        gap = 0.23 + 0.03 * (i % 3)
        layers = [(bark(7 * i + k, up * (1 - 0.03 * k)), k * gap, 1 - 0.12 * k) for k in range(2 + i % 2)]
        if i % 3 == 2:
            g = throat(0.5, [95, 120, 150], [(500, 200, 1), (1300, 400, 0.6), (2600, 700, 0.5)], 0.9, 1.0, i, 0.7)
            layers = [(g * np.linspace(0.2, 1, len(g)), 0, 0.7), (bark(90 + i, up), 0.47, 1)]
        whole = np.zeros(n(1.3))
        for x, at, loud in layers:
            a = n(at)
            whole[a:a + len(x)] += x[:len(whole) - a] * loud
        out.append(room(fade(trim(whole)), 0.5, 0.14, 4000, i))
    return out


def dog_hurt():
    out = []
    for i in range(3):
        x = throat(0.34, [620, 1250, 1100, 560], [(1100, 400, 1), (2400, 500, 0.5)], 0.2, 0.35, 60 + i)
        x = x * np.interp(np.linspace(0, 1, len(x)), [0, 0.1, 0.6, 1], [0, 1, 0.6, 0])
        out.append(room(fade(pitch(x, 0.9 + 0.08 * i), 0.003, 0.08), 0.5, 0.16, 4500, i))
    return out


def bear():
    out = []
    for i in range(4):
        long = 1.15 + 0.15 * i
        x = throat(long, [68, 104, 96, 82, 54], [(420, 170, 1), (880, 260, 0.9), (1900, 500, 0.35), (3000, 900, 0.16)], 1.0, 0.9, 70 + i, 0.5)
        low = throat(long, [44, 60, 56, 40], [(210, 120, 1), (520, 200, 0.6)], 1.0, 0.4, 80 + i, 0.3)
        shape = np.interp(np.linspace(0, 1, len(x)), [0, 0.1, 0.55, 1], [0, 1, 0.8, 0])
        out.append(room(fade(drive((x + 0.7 * low) * shape, 2.4), 0.01, 0.2), 0.9, 0.16, 2600, i))
    return out


def kraken():
    """Out of the deep: a groan, and the water that comes with it."""
    out = []
    for i in range(3):
        long = 2.1 + 0.2 * i
        x = throat(long, [34, 46, 62, 48, 30], [(120, 70, 1), (330, 120, 0.8), (760, 200, 0.4), (1500, 500, 0.12)], 1.0, 0.5, 90 + i, 0.45)
        y = throat(long, [150, 205, 170, 92], [(420, 120, 1), (980, 200, 0.5)], 0.5, 0.2, 95 + i, 0.2)
        k = np.linspace(0, 1, len(x))
        wet = r_("water", f"slime_{4 + i:02d}")
        wet = np.pad(band(pitch(wet, 0.55), 60, 2400), (0, len(x)))[:len(x)]
        x = drive(x * np.interp(k, [0, 0.2, 0.6, 1], [0, 1, 0.85, 0]), 2.2) + 0.22 * y * np.interp(k, [0, 0.35, 0.6, 1], [0, 1, 0.6, 0]) + 0.5 * wet
        out.append(room(fade(x, 0.02, 0.4), 1.3, 0.24, 1500, i))
    return out


def bite():
    """Cloth and worse."""
    out = []
    for i in range(4):
        wet = band(trim(r_("water", f"slime_{8 + i:02d}")), 200, 6000)[:n(0.3)]
        snap = crackle(0.16, 240, 20 + i, 500, 7000, 0.003)
        tear = noise(0.22, 900, 7000, 30 + i) * decay(0.22, 0.06)
        x = np.zeros(n(0.36))
        for part, loud in ((wet, 0.7), (snap, 0.8), (tear, 0.5), (thump(95, 0.2, 0.05), 0.8)):
            x[:len(part)] += part[:len(x)] / max(np.abs(part).max(), 1e-6) * loud
        out.append(fade(drive(x, 1.6), 0.002, 0.08))
    return out


def claws():
    """Claws through steel: it shrieks, and gives."""
    out = []
    for i in range(4):
        long = 0.55
        k = np.linspace(0, 1, n(long))
        shriek = sum(tone(a * (1 + 0.04 * i), a * 0.72, long, wobble=0.03, rate=31 + 5 * j) for j, a in enumerate((1430, 2260, 3180)))
        scrape = noise(long, 1200, 9000, 50 + i) * (0.5 + 0.5 * wavy(long, 0.02, 60 + i))
        x = (0.3 * shriek + scrape) * np.interp(k, [0, 0.06, 0.4, 1], [0, 1, 0.5, 0])
        hit = thump(120, long, 0.08) + crackle(long, 50, 70 + i, 700, 6000, 0.008)
        x = x / np.abs(x).max() * 0.6
        m = min(len(x), len(hit))
        out.append(room(fade(drive(x[:m] + 0.9 * hit[:m] / np.abs(hit).max(), 1.7), 0.002, 0.1), 0.4, 0.12, 5000, i))
    return out


def death_burning():
    names = ["1yell3", "2yell5", "3yell6", "3yell13", "yell2", "3yell16"]
    return [room(fade(band(pitch(trim(r_("yells", "/" + k + ".")), 0.96 + 0.03 * i), 140, 7000), 0.005, 0.25), 0.8, 0.15, 3000, i) for i, k in enumerate(names)]


def death_flying():
    """He takes his time about it, and gets farther away."""
    out = []
    for i, k in enumerate(["yell1", "yell2", "yell5"]):
        x = trim(r_("yells", "/" + k + "."))
        m = len(x)
        at = np.cumsum(np.linspace(1.12, 0.72, int(m * 1.1)))
        x = np.interp(at[at < m - 1], np.arange(m), x)
        out.append(room(fade(band(x, 140, 7000), 0.005, 0.5) * np.linspace(1, 0.35, len(x)), 1.2, 0.3, 2500, i))
    return out


def tree_fall():
    """The trunk gives way, the crown comes down through the air, and lands."""
    out = []
    for i in range(3):
        s = 1.7
        split = crackle(0.5, 70 + 25 * i, i, 350, 3800, 0.006) * decay(0.5, 0.16)
        snap = noise(0.16, 250, 4200, i + 3, 0.5) * decay(0.16, 0.025)
        fall = np.clip(t(s) / 0.75, 0, 1) ** 2 * np.exp(-np.maximum(0, t(s) - 0.78) / 0.2)
        leaves = noise(s, 1400, 9000, i + 6, 0.3) * wavy(s, 17, i, 0.35) * fall
        twigs = crackle(0.6, 110, i + 9, 1200, 7000, 0.004) * decay(0.6, 0.17)
        out.append(room(fade(mix((split, 0.9), (snap, 0.8, 0.06), (snap, 0.5, 0.21), (leaves, 0.75), (twigs, 0.5, 0.74), (thump(62 - 5 * i, 0.5, 0.11), 0.9, 0.76), (noise(0.4, 90, 900, i, 0.6) * decay(0.4, 0.09), 0.6, 0.76)), 0.002, 0.3), 0.6, 0.1, 3500, i))
    return out


def crash():
    return [room(fade(mix((drive(r_("sea", "cannon_hit_cannon_1"), 2), 0.9), (r_("falls", "metal_falling_01"), 0.6, 0.15), (r_("metal", "metal_falling_01"), 0.4, 0.35), (r_("falls", f"metal_hit_0{2 + i}"), 0.6), (thump(50, 0.7, 0.16), 1)), 0.0005, 0.6), 1.0, 0.25, 1800, i) for i in range(2)]


# Engines and machines, that go on and on.


def engine_heavy():
    x = r_("engine-sounds2", "engine_sound.", 6, 9)
    return [loop(mix((band(pitch(x, 0.85), 30, 1800), 1), (one(noise(len(x) / SR / 0.85 - 0.01, 60, 500, 1, 0.5)), 0.2)), 0.8)]


def engine_light():
    return [loop(band(pitch(r_("engine-sounds2", "engine_sound_1", 8, 9), 1.3), 45, 3200), 0.8)]


def engine_steam():
    return [loop(mix((r_("steamboat-engine-sound", "steamboat", 0, 7), 1), (r_("steam-boiler-sound-loop", "generator", 0, 7), 0.4)), 0.6)]


def tracks():
    r, x = rng("tracks"), np.zeros(n(4))
    links = [one(trim(r_("metal", f"metal_hit_0{k}"))) for k in (1, 3, 5)] + [one(trim(r_("metal", "metal_sheet_05")))]
    for i in range(44):
        l = links[r.integers(len(links))][: n(0.16)] * r.uniform(0.3, 1)
        at = (n(i / 11) + r.integers(n(0.012))) % len(x)
        idx = (at + np.arange(len(l))) % len(x)
        x[idx] += fade(l, 0.001, 0.05)
    return [mix((band(x, 150, 3500), 1), (noise(4, 60, 700, 2, 0.5), 0.25))]


def rotor_big():
    return [loop(band(level(r_("helicopter-sounds", "helicopter", 12, 9)), 35, 5000), 0.7)]


def rotor_small():
    s = 4.0
    buzz = sum(tone(f, f, s, 1, "saw", 0.012, w) * k for f, w, k in ((186, 1.25, 1), (187.5, 1.75, 0.8), (279, 2.25, 0.5), (375, 1.5, 0.35)))
    return [loop(mix((band(buzz, 120, 4200), 0.55), (noise(s, 500, 5000, 1) * (0.7 + 0.3 * np.sin(2 * np.pi * 23.25 * t(s))), 0.35)), 0.5)]


def rotor_slow():
    return [loop(level(band(pitch(r_("war", "airplane2", 2, 9), 0.9), 30, 1500)), 0.8)]


def jet():
    return [loop(mix((r_("thruster", "space_ship", 1.2, 4), 0.35), (noise(4, 150, 3800, 1, 0.35), 0.9), (tone(410, 410, 4, 1, "sine", 0.004, 2.5), 0.07)), 0.7)]


def engine_ship():
    return [loop(mix((r_("war", "ship2", 0, 5.4), 0.8), (r_("water", "loop_water_02", 0, 5.4), 0.45)), 0.6)]


def windmill():
    s = 4.0
    whoosh = noise(s, 180, 1500, 1, 0.4) * (0.15 + 0.85 * np.maximum(0, np.sin(2 * np.pi * 1.25 * t(s))) ** 2)
    return [mix((whoosh, 1), (tone(98, 98, s, 1, "sine"), 0.12), (tone(196, 196, s, 1, "sine", 0), 0.05))]


def tesla():
    s = 5.0
    hum = band(tone(50, 50, s, 1, "saw") + 0.6 * tone(100, 100, s, 1, "saw"), 45, 1600)
    arcs = crackle(s, 90, 1, 1500, 12000, 0.003) * (wavy(s, 1.4, 1, 0.0) ** 3)
    return [mix((hum, 0.5), (arcs, 1), (crackle(s, 9, 2, 700, 8000, 0.012), 0.6))]


def pump():
    return [loop(mix((r_("loops", "pump_01"), 1), (r_("loops", "water_flowing")[: n(1.9)], 0.2)), 0.35)]


def mine():
    x = r_("misc2", "loop_machine_02", 0, 9)
    return [loop(mix((x, 0.8), (band(r_("loops", "rolling").repeat(1), 40, 900), 0.5), (r_("misc2", "loop_construction_site", 1, 9), 0.5)), 0.7)]


def steelworks():
    s = 8.0
    blows = [(mix((pitch(r_("metal", "metal_slam_01"), 0.6), 1), (thump(50, 0.5, 0.1), 0.8)), 0.8, 0.5 + 2.0 * i) for i in range(4)]
    return [loop(mix((noise(s, 50, 900, 1, 0.5) * wavy(s, 0.5, 1, 0.6), 0.8), (r_("steam-boiler-sound-loop", "generator", 3, s), 0.45), *blows)[: n(s)], 0.4)]


def factory():
    x = r_("misc2", "loop_construction_site", 0, 11)
    return [loop(mix((x, 1), (r_("misc2", "loop_machine_01", 0, 7), 0.5)), 0.9)]


def hum_cold():
    s = 6.0
    return [mix((tone(55, 55, s), 0.8), (tone(110.5, 110.5, s), 0.4), (tone(221, 221, s, 1, "sine", 0.0), 0.12), (noise(s, 900, 4000, 1) * wavy(s, 0.4, 1, 0.5), 0.07))]


def hum_steam():
    s = 7.0
    hiss = noise(s, 1500, 7000, 1) * np.maximum(0, wavy(s, 0.5, 3, 0) - 0.55) * 2
    return [loop(mix((r_("steam-boiler-sound-loop", "generator", 8, s), 1), (hiss, 0.25)), 0.7)]


def weld():
    s = 3.0
    return [mix((crackle(s, 260, 1, 900, 9000, 0.003) * wavy(s, 3, 1, 0.3), 1), (band(tone(100, 100, s, 1, "saw"), 80, 3000) * wavy(s, 3, 1, 0.4), 0.25), (noise(s, 2500, 9000, 2), 0.12))]


def cutter():
    return [loop(mix((r_("loops", "saw"), 0.6), (crackle(2.2, 180, 1, 1500, 10000), 0.6), (noise(2.2, 1200, 7000, 1), 0.2)), 0.3)]


def hammering():
    x = r_("shop", "metal hammering 4.wav", 0, 9)
    return [loop(mix((x, 1), (r_("shop", "ratchet1", 0, 8), 0.35), (r_("shop", "drill2", 0, 8), 0.12)), 0.5)]


def scanner():
    s = 2.0
    beat = (np.sin(2 * np.pi * 9 * t(s)) > 0.2) * 1.0
    beat = np.convolve(beat, np.ones(200) / 200, "same")
    return [mix((tone(1240, 1240, s) * beat, 0.35), (tone(620, 620, s, 1, "sine", 0.02, 3), 0.4), (tone(155, 155, s, 1, "square"), 0.12), (crackle(s, 60, 1, 3000, 12000), 0.12))]


def heal():
    s = 4.0
    return [mix(*[(tone(f, f, s, 1, "sine", 0.002, 5) * wavy(s, 0.5, i, 0.2), 0.4) for i, f in enumerate((440, 554.25, 659.25, 880))])]


def sonic():
    s = 2.0
    beat = 0.35 + 0.65 * np.maximum(0, np.sin(2 * np.pi * 4 * t(s))) ** 2
    return [mix((tone(62, 62, s, 1, "square") * beat, 0.8), (tone(93, 93, s, 1, "saw") * beat, 0.45), (tone(248, 248, s, 1, "sine", 0.03, 4) * beat, 0.3))]


def geiger():
    return [mix((crackle(5, 17, 1, 1800, 9000, 0.0014), 1), (crackle(5, 6, 5, 1800, 9000, 0.0014), 0.7), (tone(74, 74, 5, 1, "sine", 0.0), 0.05))]


def fire():
    return [loop(mix((r_("fireplace-sound-loop", "fire.", 3, 9), 0.5), (noise(9, 60, 700, 1, 0.6) * wavy(9, 1.2, 1, 0.4), 0.7), (crackle(9, 22, 1, 900, 8000, 0.004), 0.5)), 0.6)]


def charging():
    s = 4.0
    return [mix((tone(82, 82, s, 1, "saw", 0.0), 0.3), (tone(164.5, 164.5, s, 1, "sine", 0.01, 2), 0.5), (tone(1312, 1312, s, 1, "sine", 0.004, 5) * wavy(s, 1, 2, 0.2), 0.12), (crackle(s, 25, 1, 2500, 12000), 0.12))]


# Weather and country.


def wind():
    s = 14.0
    return [mix((loop(mix((noise(s + 1, 70, 900, 1, 0.7), 1), (noise(s + 1, 500, 2600, 2, 0.4), 0.18)), 1.0) * wavy(s, 0.4, 1, 0.3), 1))]


def rain():
    return [loop(r_("rain-loopable", "3.ogg", 4, 13), 1.2)]


def sea():
    waves = [r_("beach-ocean-waves", f"wave_0{k}") for k in (1, 2, 3, 4)]
    s, x = 13.0, None
    x = noise(s, 90, 1800, 1, 0.5) * wavy(s, 0.35, 2, 0.35) * 0.5
    for i, w in enumerate(waves):
        idx = (n(0.4 + 3.1 * i) + np.arange(len(w))) % len(x)
        x[idx] += fade(w, 0.4, 0.8) * 0.8
    return [x]


def night():
    s, r = 8.0, rng("night")
    x = np.zeros(n(s))
    for hz, every, k in ((4300, 0.85, 1), (4650, 1.13, 0.6), (3900, 1.6, 0.5)):
        chirp = np.concatenate([np.concatenate([tone(hz, hz * 1.01, 0.028) * np.hanning(n(0.028)), np.zeros(n(0.018))]) for _ in range(4)])
        for at in np.arange(r.uniform(0, 0.4), s - 0.3, every):
            a = n(at + r.uniform(0, 0.05))
            x[a: a + len(chirp)] += chirp * k * r.uniform(0.6, 1)
    return [mix((x, 0.6), (noise(s, 100, 600, 3, 0.6), 0.15))]


def thunder():
    whole = r_("rain-long-thunder", "rain-thunder", 20, 9)
    out = [fade(band(whole, 25, 2500), 0.05, 2.5)]
    for i in range(3):
        crack = drive(mix((noise(0.7, 300, 8000, i) * decay(0.7, 0.09), 1), (crackle(0.6, 60, i, 400, 7000, 0.02), 0.8)), 2)
        roll = noise(5, 28, 260, 5 + i, 0.6) * decay(5, 1.5, 0.05) * wavy(5, 1.6, i, 0.25)
        out.append(room(fade(mix((crack, 0.6), (roll, 1.0, 0.05), (r_("misc2", "thunder_01"), 0.7, 0.1)), 0.001, 1.8), 2.2, 0.35, 900, i))
    return out


# On foot.


def step_soft():
    return [fade(trim(r_("steps", f"Fantozzi-Sand{k}")), 0.002, 0.06) for k in ("L1", "L2", "L3", "R1", "R2", "R3")]


def step_hard():
    return [fade(trim(r_("steps", f"Fantozzi-Stone{k}")), 0.002, 0.06) for k in ("L1", "L2", "L3", "R1", "R2", "R3")]


def step_snow():
    return [fade(mix((crackle(0.24, 700, i, 900, 6500, 0.002) * np.hanning(n(0.24)) ** 0.7, 1), (noise(0.24, 300, 2500, i) * np.hanning(n(0.24)), 0.4)), 0.01, 0.08) for i in range(5)]


def step_mech():
    return [fade(mix((pitch(r_("metal", f"metal_hit_0{k}"), 0.55), 0.7), (thump(65, 0.25, 0.05), 1), (noise(0.2, 1500, 6000, k) * decay(0.2, 0.05, 0.02), 0.15, 0.06)), 0.001, 0.1) for k in (1, 3, 5)]


def swim():
    return [fade(trim(r_("water", f"splash_{k}")), 0.01, 0.2) * 0.8 for k in ("09", "10", "06")]


def reload():
    return [fade(trim(r_("2-gun-reloads", "gun_reload.1")), 0.002, 0.05), fade(trim(r_("gun-reload-sounds", "assaultrifle")), 0.002, 0.05)]


def mine_lay():
    return [mix((r_("metal", "metal_close_01"), 0.8), (tone(1900, 1900, 0.07) * decay(0.07, 0.05), 0.35, 0.55), (tone(2500, 2500, 0.09) * decay(0.09, 0.05), 0.35, 0.68))]


def fuse():
    return [mix(*[(tone(2300, 2300, 0.05) * decay(0.05, 0.03), 0.8, 0.0 + 0.5 * i) for i in range(7)])]


# Building and command.


def built():
    return [room(mix((r_("metal", "metal_slam_01"), 0.8), (r_("metal", "metal_open_01"), 0.4, 0.12), (thump(60, 0.4, 0.09), 0.7), (tone(523, 523, 0.5) * decay(0.5, 0.15), 0.16, 0.2), (tone(784, 784, 0.6) * decay(0.6, 0.2), 0.16, 0.34)), 0.7, 0.2)]


def deploy():
    parts = [(r_("chain-winch-sounds", "winch - Marker #9"), 0.5), (r_("misc2", "metal_hit_01"), 0.7, 0.4), (r_("metal", "metal_slam_01"), 0.8, 1.3), (pitch(r_("metal", "metal_slam_01"), 0.75), 1, 2.1), (thump(48, 0.8, 0.18), 1, 2.1), (noise(1.4, 700, 6000, 1) * decay(1.4, 0.4, 0.02), 0.3, 2.15)]
    return [room(fade(mix(*parts), 0.01, 0.8), 0.9, 0.2)]


def power_down():
    return [fade(mix((tone(330, 42, 1.5, 0.8, "saw") * decay(1.5, 0.6), 0.6), (r_("electric", "powerdown"), 0.35)), 0.01, 0.5)]


def power_up():
    return [fade(mix((tone(48, 340, 1.3, 1.4, "saw") * np.linspace(0.3, 1, n(1.3)), 0.5), (r_("electric", "powerup"), 0.45)), 0.05, 0.35)]


def door():
    return [fade(mix((r_("misc", "door_01")[: n(1.4)], 0.6), (pitch(r_("metal", "metal_open_01"), 0.7), 0.5)), 0.01, 0.4)]


def click():
    return [r_("ui", "click_001"), r_("ui", "click_002")]


def tab():
    return [r_("ui", "select_002")]


def select():
    return [fade(mix((r_("ui", "drop_002"), 0.6), (tone(880, 880, 0.06) * decay(0.06, 0.03), 0.3)), 0.001, 0.03)]


def order_move():
    return [fade(mix((tone(620, 620, 0.06) * decay(0.06, 0.04), 0.6), (tone(830, 830, 0.09) * decay(0.09, 0.05), 0.6, 0.06), (r_("ui", "click_003"), 0.4)), 0.001, 0.03)]


def order_attack():
    return [fade(mix((tone(500, 500, 0.07, 1, "square") * decay(0.07, 0.05), 0.4), (tone(370, 370, 0.12, 1, "square") * decay(0.12, 0.07), 0.45, 0.07), (r_("metal", "keys_02")[: n(0.2)], 0.35)), 0.001, 0.04)]


def place():
    return [mix((r_("ui", "drop_003"), 0.6), (r_("metal", "metal_hit_03"), 0.5), (thump(80, 0.2, 0.05), 0.6))]


def refuse():
    return [fade(mix((tone(180, 170, 0.12, 1, "square") * decay(0.12, 0.1), 0.5), (tone(140, 130, 0.18, 1, "square") * decay(0.18, 0.12), 0.5, 0.14)), 0.002, 0.05)]


def chime(*notes, gap=0.11, life=0.28, shape="sine"):
    return room(mix(*[(tone(f, f, life * 4, 1, shape) * decay(life * 4, life, 0.004), 0.5, i * gap) for i, f in enumerate(notes)]), 0.9, 0.2, 5000)


def message():
    return [chime(660, life=0.15)]


def ready():
    return [chime(440, 660, gap=0.09, life=0.16)]


def research():
    return [chime(523, 659, 784, 1047, gap=0.1, life=0.3)]


def promoted():
    # Two short drum rolls and a bright call.
    x = [(band(tone(f, f, d, 1, "saw", 0.004, 5), 120, 4200) * np.minimum(1, t(d) * 60) * decay(d, 0.3), 0.3, at) for f, d, at in ((523, 0.22, 0), (523, 0.22, 0.13), (784, 0.9, 0.26))]
    return [room(fade(mix(*x, *[(thump(150, 0.1, 0.03), 0.35, i * 0.045) for i in range(6)]), 0.003, 0.3), 0.9, 0.22, 4500)]


def alert():
    x = [(tone(a, b, 0.17, 1, "square") * decay(0.17, 0.3), 0.5, 0.21 * i) for i, (a, b) in enumerate(((780, 780), (585, 585), (780, 780), (585, 585)))]
    return [fade(band(mix(*x), 200, 5000), 0.002, 0.04)]


def lost():
    return [chime(392, 311, 233, gap=0.17, life=0.3, shape="square")]


def spotted():
    return [chime(988, 988, gap=0.13, life=0.1)]


def weapon_ready():
    return [room(mix((tone(196, 392, 0.8, 1.5, "saw") * decay(0.8, 0.8, 0.05), 0.45), (tone(784, 784, 0.9) * decay(0.9, 0.3), 0.4, 0.75), (tone(1175, 1175, 0.9) * decay(0.9, 0.3), 0.3, 0.75)), 1.0, 0.25)]


def start():
    x = [(band(tone(f, f, d, 1, "saw", 0.004, 5), 60, 2600) * np.minimum(1, t(d) * 25) * decay(d, 1.2), 0.35, at) for f, d, at in ((98, 1.7, 0), (147, 1.7, 0), (196, 1.4, 0.28), (294, 1.6, 0.56), (392, 1.8, 0.84))]
    return [room(fade(mix(*x, (thump(45, 1, 0.25), 0.9), (thump(45, 1, 0.25), 0.9, 0.84)), 0.01, 0.9), 1.8, 0.35, 2500)]


def victory():
    x = [(band(tone(f, f, d, 1, "saw", 0.005, 5), 80, 3200) * np.minimum(1, t(d) * 30) * decay(d, 1.6), 0.3, at) for f, d, at in ((262, 0.5, 0), (330, 0.5, 0.2), (392, 0.5, 0.4), (523, 2.6, 0.62), (392, 2.6, 0.62), (330, 2.6, 0.62), (131, 2.6, 0.62))]
    return [room(fade(mix(*x, (thump(50, 1, 0.25), 0.8, 0.62)), 0.005, 1.4), 2.0, 0.35, 3000)]


def defeat():
    x = [(band(tone(f, f * 0.985, d, 1, "saw", 0.004, 4), 50, 1800) * np.minimum(1, t(d) * 12) * decay(d, 1.5), 0.35, at) for f, d, at in ((196, 1.0, 0), (175, 1.0, 0.55), (156, 1.1, 1.1), (131, 3.0, 1.7), (156, 3.0, 1.7), (65, 3.0, 1.7))]
    return [room(fade(mix(*x, (thump(38, 1.4, 0.4), 0.9, 1.7)), 0.01, 1.6), 2.2, 0.35, 1600)]


def captured():
    # Like a flag that goes up: two drum beats and a rising call.
    x = [(band(tone(f, f, d, 1, "saw", 0.004, 5), 80, 3000) * np.minimum(1, t(d) * 40) * decay(d, 0.5), 0.35, at) for f, d, at in ((294, 0.4, 0), (392, 0.4, 0.16), (587, 1.3, 0.32), (392, 1.3, 0.32))]
    return [room(fade(mix(*x, (thump(55, 0.6, 0.16), 0.9), (thump(55, 0.6, 0.16), 0.9, 0.32)), 0.004, 0.5), 1.2, 0.28, 3200)]


def bomber_pass():
    # It is above you before you hear it: most of the sound comes after 2.6 seconds.
    out = []
    for i in range(2):
        s = 6.0
        x = t(s) - 2.5
        near = np.where(x < 0, np.exp(x / 0.28), np.exp(-x / 0.95))
        roar = noise(s, 60, 2600, 30 + i, 0.45) * near
        low = noise(s, 30, 160, 40 + i, 0.5) * np.where(x < 0, np.exp(x / 0.5), np.exp(-x / 1.4))
        f = np.interp(t(s), [0, 2.2, 3.4, s], [1480, 1400, 760, 560])
        whine = np.sin(2 * np.pi * np.cumsum(f) / SR) * near * 0.5
        out.append(room(fade(mix((roar, 1.0), (low, 1.0), (whine, 0.14)), 0.3, 1.2), 1.6, 0.25, 2200, i))
    return out


def emp():
    # A whoomp that swallows everything, crackling, and machines that run down.
    s = 4.5
    suck = band(noise(0.35, 200, 6000, 3), 200, 6000) * np.linspace(0, 1, n(0.35)) ** 3
    zap = drive(mix((tone(2600, 70, 0.9, 0.3, "saw") * decay(0.9, 0.25), 0.7), (noise(0.9, 800, 11000, 4) * decay(0.9, 0.12), 0.9)), 2.2)
    arcs = crackle(3.2, 55, 2, 1500, 12000, 0.006) * decay(3.2, 1.0)
    hum = tone(50, 50, 2.4, 1, "square") * wavy(2.4, 6, 3, 0.1) * decay(2.4, 0.9)
    down = tone(420, 28, 3.0, 0.7, "saw") * decay(3.0, 1.1, 0.05)
    x = mix((suck, 0.5), (zap, 0.9, 0.33), (thump(44, 1.6, 0.42), 1.3, 0.33), (arcs, 0.75, 0.4), (band(hum, 40, 1800), 0.35, 0.45), (band(down, 30, 1500), 0.4, 0.5))
    return [room(fade(x, 0.002, 1.2), 2.2, 0.35, 3200)]


# The end of the world.


def siren():
    s = 7.0
    f = 330 + 330 * np.clip(np.minimum(t(s) / 1.6, (s - t(s)) / 2.2), 0, 1) ** 0.6
    p = np.cumsum(f) / SR
    x = sum(np.sin(2 * np.pi * p * h * d) / h for h in range(1, 9) for d in (1, 1.189))
    return [room(fade(band(x, 200, 3500), 0.3, 1.0), 2.0, 0.4, 2500)]


def missile_launch():
    s = 6.0
    rise = np.minimum(1, t(s) / 0.5) * np.exp(-np.maximum(0, t(s) - 2.4) / 1.3)
    body = mix((noise(s, 35, 900, 1, 0.6), 1), (noise(s, 600, 5000, 2, 0.3), 0.35), (crackle(s, 150, 1, 200, 3500, 0.006), 0.4))[: n(s)] * rise
    return [room(fade(mix((drive(body, 1.8), 1), (dying(r_("rocket-engine", "rocket_engine", 0, 5), 1.8, 0.2), 0.4), (thump(35, 1.5, 0.5), 0.9), (r_("metal", "metal_slam_01"), 0.4)), 0.02, 2), 1.5, 0.25, 1500)]


def missile_fall():
    s = 1.35
    return [fade(mix((tone(2100, 480, s, 1.3, "sine", 0.01, 13), 0.5), (noise(s, 300, 5500, 1, 0.2), 0.7))[: n(s)] * np.linspace(0.08, 1, n(s)) ** 1.6, 0.05, 0.02)]


def nuke():
    s = 11.0
    crack = drive(mix((noise(1.2, 100, 9000, 1) * decay(1.2, 0.16), 1), (r_("sea", "cannon_hit_1", 0, 4), 1), (thump(30, 2.5, 0.7), 1.2)), 3)
    roll = noise(s, 22, 320, 2, 0.7) * decay(s, 3.2, 0.25) * (0.6 + 0.4 * wavy(s, 1.1, 1, 0))
    wave = noise(3.5, 120, 1800, 3, 0.4) * np.hanning(n(3.5)) ** 2
    return [room(fade(mix((crack, 1), (roll, 1.0, 0.1), (wave, 0.5, 0.5), (pitch(r_("muffled-distant-explosion", "Muffled"), 0.6), 0.8, 0.05), (r_("sea", "ship_destroyed_1", 0, 9), 0.4, 0.8)), 0.0005, 4), 3.0, 0.45, 700)]


def orbital_gather():
    s = 5.0
    k = np.linspace(0, 1, n(s))
    return [fade(mix((tone(70, 420, s, 1.8, "saw", 0.01, 7) * k ** 1.5, 0.5), (tone(560, 3300, s, 2.2, "sine", 0.02, 11) * k ** 2, 0.25), (crackle(s, 90, 1, 2000, 12000) * k ** 2, 0.4), (noise(s, 60, 500, 1, 0.5) * k, 0.4)), 0.4, 0.02)]


def orbital_beam():
    s = 4.6
    on = np.minimum(1, t(s) / 0.01) * np.exp(-np.maximum(0, t(s) - 1.6) / 0.8)
    beam = mix((tone(58, 52, s, 1, "saw", 0.03, 17), 0.7), (tone(233, 210, s, 1, "square", 0.05, 29), 0.3), (tone(1750, 1500, s, 1, "sine", 0.06, 37), 0.14), (noise(s, 200, 6000, 1, 0.25), 0.7), (crackle(s, 220, 2, 1200, 11000), 0.4))[: n(s)] * on
    return [room(fade(mix((drive(beam, 2.2), 1), (thump(34, 1.8, 0.5), 1.2), (r_("sea", "cannon_hit_1", 0, 3.4), 0.7)), 0.001, 1.6), 2.4, 0.4, 2500)]


# Name: what makes it, and how loud its loudest quarter of a second is, in dB. Loops last.
SHOTS = {f.__name__: f for f in (tree_fall, rifle, carbine, smg, pistol, gatling, autocannon, sniper, cannon, howitzer, mortar, grenade, rocket, cruise, flak, plasma, torpedo, bomb_fall, hit_dirt, hit_metal, hit_stone, boom_small, boom_medium, boom_large, boom_plasma, flak_burst, splash_small, splash_big, collapse, death, dog, dog_hurt, bear, kraken, bite, claws, death_burning, death_flying, crash, thunder, step_soft, step_hard, step_snow, step_mech, swim, reload, mine_lay, fuse, built, deploy, power_down, power_up, door, click, tab, select, order_move, order_attack, place, refuse, message, ready, research, promoted, alert, lost, spotted, weapon_ready, captured, start, victory, defeat, siren, missile_launch, missile_fall, nuke, orbital_gather, orbital_beam, bomber_pass, emp)}
LOOPS = {f.__name__: f for f in (engine_heavy, engine_light, engine_steam, tracks, rotor_big, rotor_small, rotor_slow, jet, engine_ship, windmill, tesla, pump, mine, steelworks, factory, hum_cold, hum_steam, weld, cutter, hammering, scanner, heal, sonic, geiger, fire, charging, wind, rain, sea, night, flame)}


# These may shake the floor.
DEEP = {"nuke", "emp", "bomber_pass", "orbital_beam", "missile_launch", "howitzer", "boom_large", "thunder"}


def finish(name, x, looped):
    """All as loud as each other to the ear, so that sounds.ron alone decides."""
    length = len(x)
    if not looped:
        # The filters go round in circles, which only loops should do: what comes out before
        # the beginning ends up in this silence, and not as a click at the end.
        x = np.concatenate([x - x.mean(), np.zeros(n(0.5))])
    x = band(x - x.mean(), 36, 15000, 0.2)
    # Many of them at once are only a rumble if each has all the bass it could have, and
    # small speakers play none of it.
    most = 0.5 if name in DEEP else 0.2 if looped else 0.3
    f = np.fft.rfftfreq(len(x), 1 / SR)
    X = np.fft.rfft(x)
    power = np.abs(X) ** 2
    low, all_ = power[f < 130].sum(), power.sum()
    if low > most * all_:
        k = np.sqrt(most / (1 - most) * (all_ - low) / low)
        x = np.fft.irfft(X * (1 - (1 - k) / (1 + (f / 150) ** 6)), len(x))
    if not looped:
        x = fade(x[:length], 0, min(0.06, length / SR / 4))
    # What the ear hears less of counts less.
    f = np.fft.rfftfreq(len(x), 1 / SR) + 1
    ear = np.fft.irfft(np.fft.rfft(x) / (1 + (160 / f) ** 1.6) , len(x))
    loud = np.sqrt((ear * ear).mean()) if looped else envelope(ear, min(0.25, len(x) / SR)).max()
    x = x / max(loud, 1e-6) * 10 ** ((-21 if looped else -15) / 20)
    # Nothing goes over the top; only the very tips are rounded.
    over = np.abs(x) > 0.7
    x[over] = np.sign(x[over]) * (0.7 + 0.25 * np.tanh((np.abs(x[over]) - 0.7) / 0.25))
    return x


def make(name):
    NOW[0] = name
    looped = name in LOOPS
    try:
        out = [finish(name, x, looped) for x in (LOOPS if looped else SHOTS)[name]()]
    except (Exception, SystemExit) as e:
        print(f"{name} FAILED: {e!r}", file=sys.stderr, flush=True)
        return name, [], []
    for i, x in enumerate(out):
        to = os.path.join(OUT, f"{name}-{i + 1}.ogg")
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-", "-c:a", "libvorbis", "-q:a", "3", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-f", "ogg", to + ".part"], input=x.astype(np.float32).tobytes(), check=True)
        # At once, in case a game is just reading it.
        os.replace(to + ".part", to)
    for old in glob.glob(os.path.join(OUT, f"{name}-*.ogg")):
        if int(old.rsplit("-", 1)[1][:-4]) > len(out):
            os.remove(old)
    return name, [len(x) / SR for x in out], sorted(USED.get(name, ()))


def credits(all_used):
    lines = ["# Sounds", "", "Made by `tools/sound/make_sounds.py` from public domain recordings (CC0) and from noise and sines.", "CC0 asks for no credit; these people deserve it all the same.", "", "| Recordings | By | Used for |", "|---|---|---|"]
    for page in sorted({p for u in all_used.values() for p in u}):
        text = open(os.path.join(CACHE, page, "page.html"), errors="replace").read()
        who = re.search(r'field-name-author-submitter.*?<a href="/users/[^"]+"[^>]*>([^<]+)', text, re.S)
        title = re.search(r"<title>(.*?)\s*\|", text)
        name = html.unescape(title[1]) if title else page
        lines.append(f"| [{name}](https://opengameart.org/content/{page}) | {html.unescape(who[1]) if who else '?'} | {', '.join(sorted(n for n, u in all_used.items() if page in u))} |")
    plain = sorted(n for n in {**SHOTS, **LOOPS} if not all_used.get(n))
    lines += ["", "Made here entirely, and under the licence of the game: " + ", ".join(plain) + "."]
    open(os.path.join(OUT, "CREDITS.md"), "w").write("\n".join(lines) + "\n")


def main():
    global CACHE
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    CACHE = os.path.abspath(args.pop(0))
    reel = args[args.index("--reel") + 1] if "--reel" in args else None
    names = [a for a in args if a in SHOTS or a in LOOPS]
    os.makedirs(OUT, exist_ok=True)
    if reel:
        gap, whole = np.zeros(n(0.35)), []
        for name in names or [*SHOTS, *LOOPS]:
            for f in sorted(glob.glob(os.path.join(OUT, f"{name}-*.ogg"))):
                raw = subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-i", f, "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout
                whole += [np.frombuffer(raw, np.float32)[: n(5)], gap]
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-", reel], input=np.concatenate(whole).astype(np.float32).tobytes(), check=True)
        return
    # Processes, not threads: each has its own `NOW`.
    todo, used = names or [*SHOTS, *LOOPS], {}
    with ProcessPoolExecutor(4, initializer=init, initargs=(CACHE,)) as pool:
        for name, seconds, pages in pool.map(make, todo):
            used[name] = pages
            print(f"{name}: {len(seconds)} x {', '.join(f'{s:.1f}' for s in seconds)} s", flush=True)
    if not names:
        credits(used)


def init(cache):
    global CACHE
    CACHE = cache


if __name__ == "__main__":
    main()
