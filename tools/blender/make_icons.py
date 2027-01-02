"""Render the HUD's icons into assets/icons.

    blender -b --factory-startup --python tools/blender/make_icons.py -- [names...]

na_<model>.png, sf_<model>.png   each faction's buildings and units, 192 x 144
steel, ore, water, energy        resources, 96 x 96
armour, rounds, gunnery, cells   research, by its id in tech.ron; `upgrade` for the rest
propaganda ... airfield          what can be captured, 192 x 144; `objective`, `stealth`
na_emblem, sf_emblem             96 x 96
na_card, sf_card                 the faction choice, 720 x 400
A name ending in * picks all that start with it.
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import bpy
from mathutils import Matrix, Vector

import kit
from kit import R, ball, beam, box, cyl, lathe, loft, ore_pile, poly, torus
import alliance
import beasts
import federation
import men
import posts
from details import MOUNTS
from look import dress

ROOT = os.path.join(os.getcwd(), "assets")
OUT = os.path.join(ROOT, "icons")
FACTIONS = {"na": alliance, "sf": federation}
UNITS = "mcv drone marine conscript rocketeer grenadier flak engineer sergeant sniper medic jet cruise commando mech mechanic commissar flamer mortar cyborg fanatic apc atv supply_drone tank suppressor plasma_tank missile_platform gatling_tank flak_truck scrapper mine_drone landmine heavy_tank flame_tank artillery_tank tank_hunter buggy biker helix rocket_drone recon_drone bomber plasma_drone gatling_drone chinnuk suicide_drone zeppelin jammer frigate destroyer carrier hornet seal flak_boat submarine missile_sub scuba dog bear stingray kraken".split()
BUILDINGS = "hq windmill tesla pump mine steelworks relay barracks factory aircraft_factory shipyard supply_depot academy uplink silo gatling nest suppressor_post autocannon_post launcher plasma flame flakgun artillery wall".split()
# How they stand for their picture.
MEN = {"marine": ("rifle", "stand", 0), "conscript": ("rifle", "stand", 0), "sergeant": ("rifle", "alert", 0), "rocketeer": ("launcher", "kneel", 0),
       "flak": ("launcher", "stand", 0), "engineer": ("tool", "kneel", 0), "grenadier": ("grenade", "throw", 18), "sniper": ("rifle", "kneel", 0), "medic": ("tool", "stand", 0),
       "jet": ("jet", "fly", 0), "cruise": ("launcher", "kneel", 0), "commando": ("rifle", "stand", 0), "mech": ("heavy", "stand", 0), "mechanic": ("tool", "stand", 0),
       "commissar": ("pistol", "stand", 0), "flamer": ("hose", "stand", 0), "mortar": ("mortar", "run", 4), "cyborg": ("heavy", "stand", 0), "fanatic": ("bundle", "run", 10),
       "seal": ("rifle", "kneel", 0), "scuba": ("bundle", "stand", 0)}
# As `attachments` in units.rs, in Blender's axes.
PARTS = {
    "drone": [("drone_rotor", (x, y, .075)) for x in (-.34, .34) for y in (-.31, .31)],
    "buggy": [("buggy_turret", (0, -.34, .59))], "tank": [("tank_turret", (0, -.06, .38))],
    "atv": [("atv_turret", (0, -.04, .53))], "suppressor": [("suppressor_turret", (0, .02, .35))], "plasma_tank": [("plasma_tank_turret", (0, -.02, .45))],
    "missile_platform": [("missile_platform_turret", (0, -.34, .37))],
    "gatling_tank": [("gatling_tank_turret", (0, 0, .38))], "flak_truck": [("flak_truck_turret", (0, .1, .5))], "heavy_tank": [("heavy_tank_turret", (0, -.06, .42))],
    "flame_tank": [("flame_tank_turret", (0, .14, .375))], "artillery_tank": [("artillery_tank_turret", (0, -.3, .4))],
    "frigate": [("frigate_turret", (0, .82, .22))], "destroyer": [("destroyer_turret", (0, .62, .3))], "flak_boat": [("flak_boat_turret", (0, .28, .45))],
    "wall": [("wall_arm", (0, 0, 0))], "scrapper": [("scrapper_turret", (0, -.16, .56))],
    "uplink": [("uplink_dish", (0, 0, 1.03), 40)], "silo": [("silo_door", (.4, .12, .81)), ("silo_door", (-.4, .12, .81), 180), ("nuke", (0, .12, -.55))],
    **{n: [(n + "_turret", (0, 0, up))] for n, up in MOUNTS.items()}, "windmill": [("windmill_rotor", (0, .28, 1.99))],
    "helix": [("helix_rotor", (x, y, .13)) for x in (-.68, .68) for y in (-.62, .46)],
    "rocket_drone": [("rocket_drone_rotor", (x, -.06, .035)) for x in (-.31, .31)], "recon_drone": [("recon_drone_rotor", (0, -.57, .015))],
    "plasma_drone": [("plasma_drone_rotor", (x, -.04, .08)) for x in (-.54, .54)],
    "gatling_drone": [("gatling_drone_rotor", (x, -.02, .1)) for x in (-.44, .44)], "chinnuk": [("chinnuk_rotor", (0, .82, .53)), ("chinnuk_rotor", (0, -.86, .71))],
    "suicide_drone": [("suicide_drone_rotor", (0, -.45, 0))], "zeppelin": [("zeppelin_rotor", (x, -.5, -.4)) for x in (-.95, .95)],
    "jammer": [("jammer_rotor", (x, y, .07)) for x in (-.34, .34) for y in (-.34, .34)],
}

# Wheels, where models have loose ones: half the gauge, the radius and the axles.
for n, x, r, ys in (("apc", .265, .15, (-.54, -.2, .18, .52)), ("atv", .32, .17, (-.4, .42)), ("buggy", .285, .165, (-.42, .42)), ("supply_drone", .245, .13, (-.42, -.04, .34)),
                    ("missile_platform", .31, .165, (-.7, -.36, .28, .64)), ("flak_truck", .275, .165, (-.62, -.3, .58)),
                    ("scrapper", .285, .175, (-.6, -.26, .54)), ("na_mcv", .31, .165, (-.66, -.3, .32, .66))):
    PARTS[n] = PARTS.get(n, []) + [(n.removeprefix("na_") + "_wheel", (s * x, y, r), 0 if s > 0 else 180) for s in (-1, 1) for y in ys]


def place(faction, name, at=(0, 0, 0), turn=0.0, scale=1.0):
    """Build a model with its moving parts, facing the front turned by `turn`."""
    done = []
    m = Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(scale, 4)
    for part, off, *turned in [(name, (0, 0, 0))] + PARTS.get(name, []) + PARTS.get(f"{faction}_{name}", []):
        kit.parts.clear()
        random.seed(name)
        if name in MEN:
            men.MODELS[f"{faction}_{name}"]()
            men.weigh()
            men.pose(*MEN[name])
            men.shrink()
        elif f"{faction}_{name}" in beasts.MODELS:
            beasts.MODELS[f"{faction}_{name}"]()
            beasts.weigh()
            beasts.shrink()
        else:
            FACTIONS[faction].MODELS[part]()
        bpy.context.view_layer.update()
        for o in kit.parts:
            if name in BUILDINGS and -.42 < min(v.co.z + o.location.z for v in o.data.vertices) < -.1:
                for v in o.data.vertices:              # the slab's foundations
                    v.co.z = max(v.co.z, -.1 - o.location.z)
            o.matrix_world = m @ Matrix.Translation(off) @ Matrix.Rotation(R(turned[0] if turned else 0), 4, "Z") @ o.matrix_world
            done.append(o)
    bpy.context.view_layer.update()
    return done


def render(name, objects, size, pitch=62.0, margin=1.04, fit=None):
    dress()
    sc = bpy.context.scene
    a = R(pitch)
    right, up, back = Vector((1, 0, 0)), Vector((0, math.cos(a), math.sin(a))), Vector((0, -math.sin(a), math.cos(a)))
    pts = [o.matrix_world @ v.co for o in (fit or objects) for v in o.data.vertices]
    span = lambda ax: (min(p.dot(ax) for p in pts), max(p.dot(ax) for p in pts))
    (x0, x1), (y0, y1) = span(right), span(up)
    cam = bpy.data.cameras.new("c")
    cam.type = "ORTHO"
    cam.ortho_scale = max(x1 - x0, (y1 - y0) * size[0] / size[1]) * margin * (1 if size[0] >= size[1] else size[1] / size[0])
    co = bpy.data.objects.new("c", cam)
    co.location = right * (x0 + x1) / 2 + up * (y0 + y1) / 2 + back * 40
    co.rotation_euler = (a, 0, 0)
    sc.collection.objects.link(co)
    sc.camera = co
    for rot, power, angle in (((48, 0, 38), 6.5, .06), ((60, 0, -115), 2.4, .5)):      # key, rim
        l = bpy.data.lights.new("s", "SUN")
        l.energy, l.angle = power, angle
        lo = bpy.data.objects.new("s", l)
        lo.rotation_euler = [R(v) for v in rot]
        sc.collection.objects.link(lo)
    # A sky with a horizon, so that chrome has something to reflect.
    w = bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    nt = w.node_tree
    bg = nt.nodes.get("Background") or nt.nodes.new("ShaderNodeBackground")
    tex, sep, ramp = nt.nodes.new("ShaderNodeTexCoord"), nt.nodes.new("ShaderNodeSeparateXYZ"), nt.nodes.new("ShaderNodeValToRGB")
    nt.links.new(tex.outputs["Generated"], sep.inputs[0])
    nt.links.new(sep.outputs[2], ramp.inputs[0])
    nt.links.new(ramp.outputs[0], bg.inputs[0])
    e = ramp.color_ramp.elements
    e[0].position, e[0].color = 0.0, (.10, .11, .12, 1)
    e[1].position, e[1].color = 1.0, (.25, .42, .75, 1)
    for p, c in ((.02, (.22, .22, .22, 1)), (.06, (1.0, 1.0, 1.0, 1)), (.35, (.6, .74, .95, 1))):
        e.new(p).color = c
    bg.inputs[1].default_value = .85
    sc.render.engine = "CYCLES"
    sc.render.film_transparent = True
    sc.cycles.samples = 48
    sc.cycles.use_denoising = True
    sc.view_settings.view_transform = "Standard"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "ONEAPI", "METAL"):
        try:
            prefs.compute_device_type = kind
        except TypeError:
            continue
        prefs.get_devices()
        if any(d.type == kind for d in prefs.devices):
            for d in prefs.devices:
                d.use = d.type == kind
            sc.cycles.device = "GPU"
            break
    sc.render.resolution_x, sc.render.resolution_y = size
    sc.render.image_settings.file_format = "PNG"
    sc.render.image_settings.color_mode = "RGBA"
    sc.render.filepath = os.path.join(OUT, name + ".png")
    bpy.ops.render.render(write_still=True)
    print("ICON", name)


def star(r, k=.42, n=5):
    return [((r if i % 2 == 0 else r * k) * math.sin(math.pi * i / n), (r if i % 2 == 0 else r * k) * math.cos(math.pi * i / n)) for i in range(2 * n)]


# Glyphs: drawn upright in the XZ plane, seen from the front (-Y).

def steel():
    out = [(-.5, -.5), (.5, -.5), (.5, -.3), (.13, -.3), (.13, .3), (.5, .3), (.5, .5), (-.5, .5), (-.5, .3), (-.13, .3), (-.13, -.3), (-.5, -.3)]
    poly(out, 1.1, (0, 0, 0), "silver", (0, 0, R(38)), bevel=.03)


def ore():
    kit.stone(4, (.5, .42, .46), (-.05, 0, 0), "ore", 3)
    kit.stone(9, (.24, .2, .2), (.42, -.3, -.28), "ore", 3)


def water():
    lathe([(0, -.55), (.2, -.52), (.36, -.4), (.43, -.2), (.4, 0), (.28, .25), (.13, .5), (.04, .7), (0, .78)], (0, 0, 0), "water", seg=48, smooth=80)


def energy():
    poly([(.12, .75), (-.42, -.08), (-.06, -.08), (-.16, -.75), (.42, .16), (.05, .16)], .3, (0, 0, 0), "bolt", (0, 0, R(-14)), bevel=.04)


def armour():
    poly([(0, -.72), (.42, -.36), (.52, .12), (.52, .52), (0, .68), (-.52, .52), (-.52, .12), (-.42, -.36)], .2, (0, 0, 0), "silver", bevel=.05)
    poly([(0, -.5), (.29, -.25), (.36, .12), (.36, .4), (0, .5), (-.36, .4), (-.36, .12), (-.29, -.25)], .26, (0, 0, 0), "graphite", bevel=.03)
    poly([(0, .3), (.2, .0), (.08, .0), (.08, -.28), (-.08, -.28), (-.08, .0), (-.2, .0)], .32, (0, 0, 0), "bolt", bevel=.01)


def rounds():
    for x, z in ((-.42, -.08), (0, .06), (.42, -.08)):
        cyl(.17, .72, (x, 0, z - .62), "brass", seg=28)
        lathe([(.15, 0), (.145, .16), (.1, .38), (0, .56)], (x, 0, z + .1), "graphite", seg=28)
        cyl(.19, .06, (x, 0, z - .64), "wrought", seg=28)


def gunnery():
    torus(.52, .06, (0, 0, 0), "silver", (R(90), 0, 0), 48)
    torus(.24, .035, (0, 0, 0), "silver", (R(90), 0, 0), 36)
    for a in range(4):
        d = Vector((math.cos(R(90 * a)), 0, math.sin(R(90 * a))))
        beam(d * .34, d * .78, .045, "silver", 10)
    ball(.08, (0, 0, 0), "relay", 20)


def cells():
    for x in (-.3, .3):
        cyl(.24, .9, (x, 0, -.6), "graphite", seg=32)
        cyl(.245, .34, (x, 0, -.3), "bolt", seg=32, bevel=0)
        cyl(.1, .14, (x, 0, .3), "silver", seg=20)


def upgrade():
    for z in (-.42, .06):
        poly([(0, .45), (.55, -.05), (.55, -.3), (0, .18), (-.55, -.3), (-.55, -.05)], .24, (0, 0, z), "bolt", bevel=.03)


def na_emblem():
    # Two chevrons on a six-sided plate.
    for r, d, m in ((.78, .14, "chrome"), (.68, .2, "graphite")):
        poly([(r * math.cos(R(60 * k + 30)), r * math.sin(R(60 * k + 30))) for k in range(6)], d, (0, 0, 0), m, bevel=.03)
    for z, s, m in ((-.3, .86, "azure"), (.02, .7, "silver")):
        poly([(0, .5 * s), (.5 * s, -.06), (.5 * s, -.28 * s), (0, .2 * s), (-.5 * s, -.28 * s), (-.5 * s, -.06)], .3, (0, 0, z), m, bevel=.02)


def sf_emblem():
    # A star on a riveted plate ringed with spikes.
    for k in range(8):
        a = R(45 * k)
        poly([(x * math.cos(a) + z * math.sin(a), z * math.cos(a) - x * math.sin(a)) for x, z in ((.17, .56), (0, .97), (-.17, .56))], .12, (0, 0, 0), "copper", bevel=.02)
    for r, d, m in ((.72, .2, "wrought"), (.6, .26, "iron")):
        poly([(r * math.cos(R(45 * k + 22.5)), r * math.sin(R(45 * k + 22.5))) for k in range(8)], d, (0, 0, 0), m, bevel=.03)
    poly(star(.5), .36, (0, 0, 0), "orange", bevel=.02)


GLYPHS = dict(steel=steel, ore=ore, water=water, energy=energy, armour=armour, rounds=rounds, gunnery=gunnery, cells=cells, upgrade=upgrade,
              na_emblem=na_emblem, sf_emblem=sf_emblem)


def card(f):
    hq = place(f, "hq", (0, 1.5, 0), R(200))
    fit = hq + place(f, "tank" if f == "na" else "heavy_tank", (-2.9, .1, 0), R(222), 1.25) + place(f, "apc" if f == "na" else "flak_truck", (2.95, .3, 0), R(150), 1.25)
    fit += place(f, "helix" if f == "na" else "chinnuk", (2.7, 2.6, 1.9), R(208), 1.05)
    one, two = ("marine", "rocketeer") if f == "na" else ("conscript", "flak")
    fit += place(f, one, (-1.15, -1.5, 0), R(190), 1.9) + place(f, two, (.75, -1.6, 0), R(168), 1.9)
    render(f + "_card", fit, (720, 400), 66.0, 1.02)


if __name__ == "__main__":
    want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    picked = lambda n: not want or any(n == w or w.endswith("*") and n.startswith(w[:-1]) for w in want)
    os.makedirs(OUT, exist_ok=True)

    def fresh():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        kit.parts.clear()
        kit.remap.clear()

    for name, fn in GLYPHS.items():
        if picked(name):
            fresh()
            random.seed(name)
            fn()
            bpy.context.view_layer.update()
            render(name, list(kit.parts), (96, 96), 78.0 if name != "ore" else 62.0)
    for name, fn in posts.MODELS.items():
        if picked(name):
            fresh()
            random.seed(name)
            with kit.at((0, 0, 0), 205):
                fn()
                if name == "airfield":
                    with kit.at((0, .62, .2)):
                        posts.stealth()
            bpy.context.view_layer.update()
            for o in kit.parts:
                for v in o.data.vertices:          # foundations
                    v.co.z = max(v.co.z, -.1 - o.location.z) if name not in ("stealth", "emp_bomb") else v.co.z
            render(name, list(kit.parts), (192, 144))
    for f in FACTIONS:
        for n in [n for n in BUILDINGS + UNITS if n in FACTIONS[f].MODELS or f"{f}_{n}" in men.MODELS or f"{f}_{n}" in beasts.MODELS]:
            if picked(f"{f}_{n}"):
                fresh()
                obs = place(f, n, turn=R(215))
                if n == "shipyard":       # leave out what is under water
                    obs = [o for o in obs if max((o.matrix_world @ Vector(c)).z for c in o.bound_box) > .04]
                render(f"{f}_{n}", obs, (192, 144))
        if picked(f + "_card"):
            fresh()
            card(f)
