"""Render the HUD's icons into assets/icons.

    blender -b --factory-startup --python tools/blender/make_icons.py -- [names...]

na_<model>.png, sf_<model>.png   each faction's buildings and units, 192 x 144
steel, ore, water, energy        resources, 96 x 96
armour, rounds, gunnery, cells   research, by its id in tech.ron; `upgrade` for the rest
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
import federation

ROOT = os.path.join(os.getcwd(), "assets")
OUT = os.path.join(ROOT, "icons")
FACTIONS = {"na": alliance, "sf": federation}
UNITS = "mcv drone rifleman rocketeer apc tank gunboat helicopter".split()
BUILDINGS = "hq solar battery pump mine steelworks relay barracks factory aircraft_factory shipyard supply_depot academy gatling nest".split()
# As `attachments` in units.rs, in Blender's axes.
PARTS = {
    "drone": [("drone_rotor", (x, y, .075)) for x in (-.34, .34) for y in (-.31, .31)],
    "rifleman": [("rifleman_leg", (s * .033, 0, .215)) for s in (-1, 1)],
    "rocketeer": [("rifleman_leg", (s * .033, 0, .215)) for s in (-1, 1)],
    "apc": [("apc_turret", (0, -.02, .5))], "tank": [("tank_turret", (0, -.06, .38))], "gunboat": [("gunboat_turret", (0, .62, .2))],
    "gatling": [("gatling_turret", (0, 0, .42))],
    "helicopter": [("helicopter_rotor", (0, 0, .3)), ("helicopter_tail_rotor", (.07, -1.13, .3))],
}
# Linear colour, roughness, metalness.
LOOK = {
    "concrete": (.5, .5, .47, .9, 0), "metal": (.5, .5, .5, .4, 1), "dark": (.08, .08, .085, .5, 1), "glass": (.03, .05, .07, .1, 0),
    "rubber": (.02, .02, .02, .8, 0), "marking": (.75, .74, .7, .6, 0), "ore": (.42, .13, .05, .8, 0), "sandbag": (.3, .22, .13, .9, 0),
    "hull": (.7, .72, .75, .4, 0), "relay": (.9, .02, .01, .3, 0), "light": (.9, .9, .8, .3, 0), "beacon": (.7, .04, .02, .3, 0),
    "furnace": (1, .25, .03, .5, 0), "white": (.6, .63, .66, .3, 0), "panel": (.42, .47, .52, .5, 0), "silver": (.62, .66, .71, .22, 1),
    "chrome": (.8, .83, .87, .1, 1), "graphite": (.05, .055, .065, .45, .3), "azure": (.09, .42, .78, .3, 0), "glow_blue": (.15, .75, 1, .3, 0),
    "glass_na": (.03, .13, .22, .05, 0), "iron": (.13, .115, .105, .5, .8), "brass": (.72, .45, .15, .3, 1), "copper": (.65, .24, .11, .35, 1),
    "soot": (.015, .013, .012, .9, 0), "orange": (.72, .21, .035, .5, 0), "glow_amber": (1, .45, .08, .3, 0), "glass_sf": (.35, .18, .04, .08, 0),
    "leather": (.12, .06, .03, .7, 0), "greatcoat": (.17, .13, .09, .9, 0),
    "water": (.02, .22, .85, .08, 0), "bolt": (1, .62, .03, .3, 0),
}
TEXTURED = {"brick", "timber", "cobble", "patina", "rust", "solar", "ore"}


def dress():
    for m in bpy.data.materials:
        m.use_nodes = True
        nt = m.node_tree
        b = nt.nodes.get("Principled BSDF") or nt.nodes.new("ShaderNodeBsdfPrincipled")
        c = LOOK.get(m.name, (.3, .2, .15, .8, .2))
        if m.name in TEXTURED:
            t = nt.nodes.new("ShaderNodeTexImage")
            t.image = bpy.data.images.load(f"{ROOT}/textures/surface/{m.name}_albedo.png", check_existing=True)
            t.image.alpha_mode = "CHANNEL_PACKED"
            gain = nt.nodes.new("ShaderNodeBrightContrast")
            gain.inputs[1].default_value = .06
            nt.links.new(t.outputs[0], gain.inputs[0])
            nt.links.new(gain.outputs[0], b.inputs["Base Color"])
        else:
            b.inputs["Base Color"].default_value = (*c[:3], 1)
        b.inputs["Roughness"].default_value = c[3]
        b.inputs["Metallic"].default_value = c[4]
        if m.name.startswith(("glow", "relay", "furnace", "light", "bolt")):
            b.inputs["Emission Color"].default_value = (*c[:3], 1)
            b.inputs["Emission Strength"].default_value = .5 if m.name == "bolt" else 1.6


def place(faction, name, at=(0, 0, 0), turn=0.0, scale=1.0):
    """Build a model with its moving parts, facing the front turned by `turn`."""
    done = []
    m = Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(scale, 4)
    for part, off in [(name, (0, 0, 0))] + PARTS.get(name, []):
        kit.parts.clear()
        random.seed(name)
        FACTIONS[faction].MODELS[part]()
        bpy.context.view_layer.update()
        for o in kit.parts:
            if name in BUILDINGS and -.42 < min(v.co.z + o.location.z for v in o.data.vertices) < -.1:
                for v in o.data.vertices:              # the slab's foundations
                    v.co.z = max(v.co.z, -.1 - o.location.z)
            o.matrix_world = m @ Matrix.Translation(off) @ o.matrix_world
            done.append(o)
    bpy.context.view_layer.update()
    return done


def render(name, objects, size, pitch=62.0, margin=1.04, fit=None, sky=False):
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
    for rot, power, angle in (((48, 0, 38), 4.2, .06), ((60, 0, -115), 1.6, .5)):      # key, rim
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
        cyl(.19, .06, (x, 0, z - .64), "copper", seg=28)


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
    torus(.66, .07, (0, 0, 0), "chrome", (R(90), 0, 0), 64)
    for z, s, m in ((-.3, 1.0, "azure"), (.02, .8, "silver")):
        poly([(0, .5 * s), (.5 * s, -.06), (.5 * s, -.28 * s), (0, .2 * s), (-.5 * s, -.28 * s), (-.5 * s, -.06)], .16, (0, 0, z), m, bevel=.02)


def sf_emblem():
    federation.gear(.78, (0, 0, 0), "brass", depth=.16, teeth=14, spokes=0)
    poly(star(.52), .26, (0, -.02, 0), "orange", bevel=.02)


GLYPHS = dict(steel=steel, ore=ore, water=water, energy=energy, armour=armour, rounds=rounds, gunnery=gunnery, cells=cells, upgrade=upgrade,
              na_emblem=na_emblem, sf_emblem=sf_emblem)


def card(f):
    hq = place(f, "hq", (0, 1.5, 0), R(200))
    fit = hq + place(f, "tank", (-2.9, .1, 0), R(222), 1.25) + place(f, "apc", (2.95, .3, 0), R(150), 1.25)
    fit += place(f, "helicopter", (2.7, 2.6, 1.9), R(208), 1.15)
    fit += place(f, "rifleman", (-1.15, -1.5, 0), R(190), 1.9) + place(f, "rocketeer", (.75, -1.6, 0), R(168), 1.9)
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
    for f in FACTIONS:
        for n in BUILDINGS + UNITS:
            if picked(f"{f}_{n}"):
                fresh()
                obs = place(f, n, turn=R(215))
                if n == "shipyard":       # leave out what is under water
                    obs = [o for o in obs if max((o.matrix_world @ Vector(c)).z for c in o.bound_box) > .04]
                render(f"{f}_{n}", obs, (192, 144))
        if picked(f + "_card"):
            fresh()
            card(f)
