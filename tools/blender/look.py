"""The game's surfaces for renders in Blender: the same textures and tints as in
src/assets.rs. Name: (texture, linear tint) or (linear colour, roughness, metalness)."""
import os

import bpy

ROOT = os.path.join(os.getcwd(), "assets", "textures", "surface")
W = (1, 1, 1)
SURFACES = {
    "armour": ("hull", (.80, .88, .98)), "azure": ("hull", (.05, .30, .82)), "facade": ("facade", (1.5, 1.7, 1.9)), "apron": ("apron", (3.4, 4.0, 5.0)),
    "graphite": ("hull", (.10, .115, .135)), "chrome": ((.75, .81, .87), .12, 1), "glow_blue": ((.02, .34, .89), .4, 0), "glass_na": ((.004, .01, .019), .07, 0),
    "brick": ("brick", (.62, .52, .60)), "ashlar": ("ashlar", (1.05, 1.2, 1.7)), "rockface": ("rockface", (1.35, 1.7, 2.6)), "slate": ("slate", (.34, .39, .47)),
    "oxide": ("hull", (.29, .095, .042)), "orange": ("hull", (1.05, .27, .03)), "iron": ("plate", (1.1, 1.15, 1.25)), "wrought": ("metal", (.088, .076, .072)),
    "verdigris": ("metal", (.30, .62, .50), .25), "brass": ("metal", (1.45, .92, .36)), "copper": ("metal", (1.25, .50, .26)), "timber": ("timber", W), "cobble": ("cobble", (.80, .76, .73)),
    "leather": ((.05, .024, .012), .7, 0), "greatcoat": ((.073, .053, .033), .95, 0), "glow_amber": ((.89, .48, .12), .4, 0), "glass_sf": ((.033, .015, .005), .1, 0),
    "adobe": ("concrete", (1.15, .95, .87)), "plaster": ("concrete", (1.56, 1.81, 2.44)), "snow": ((.83, .87, .92), .8, 0), "regolith": ((.21, .21, .205), 1, 0), "pane": ((.01, .017, .024), .07, 0),
    "hazard_red": ("paint", (.39, .02, .011)), "bark": ((.06, .04, .025), .9, 0),
    "fatigue": ((.0195, .0232, .030), .95, 0),
    "banner": ((.60, .073, .005), .9, 0),
    "soot": ((.006, .0058, .0055), .92, 0), "concrete": ("concrete", (.92, 1.12, 1.68)), "corrugated": ("corrugated", (1.6, 1.7, 2.0)),
    "tread": ("tread", (1.5, 2.0, 5.0)), "worn": ("worn", W), "metal": ("metal", W), "dark": ("metal", (.107, .113, .126)), "marking": ("paint", (.75, .73, .64)),
    "rust": ("rust", (1.55, 1.05, .8)), "solar": ("solar", W), "ore": ("ore", W), "paint": ("paint", (.033, .09, .19)), "hull": ("paint", (.46, .45, .37)),
    "hazard": ("paint", (.75, .31, .01)), "camo": ("paint", (.11, .125, .06)),
    "rubber": ((.008, .008, .009), .85, 0), "sandbag": ((.27, .195, .10), .95, 0), "glass": ((.01, .017, .024), .07, 0), "cloth": ((.107, .095, .05), .95, 0),
    "skin": ((.34, .16, .095), .6, 0), "canvas": ((.19, .085, .035), .95, 0), "black_cloth": ((.012, .011, .013), .9, 0), "red_cloth": ((.27, .016, .010), .9, 0), "net": ((.045, .055, .042), 1, 0),
    "glow_violet": ((.62, .10, .95), .4, 0), "glow_green": ((.05, .75, .20), .4, 0), "light": ((.79, .79, .71), .4, 0), "beacon": ((.32, .005, .003), .4, 0), "beacon_ok": ((.007, .21, .022), .4, 0),
    "relay": ((.8, .01, .005), .4, 0), "furnace": ((.9, .16, .02), .4, 0), "silver": ((.6, .67, .77), .25, 1),
    "fur": ("fur", W), "hide": ("hide", W), "tusk": ((.68, .59, .42), .4, 0), "eye": ((.012, .008, .005), .08, 0), "eye_kraken": ((.9, .4, .02), .15, 0),
    "water": ((.02, .22, .85), .08, 0), "bolt": ((1, .62, .03), .3, 0),
}
LIT = {"glow_blue": 1.6, "glow_violet": 2.0, "glow_green": 1.6, "glow_amber": 1.6, "relay": 1.6, "furnace": 1.6, "light": 1.6, "bolt": .5, "eye_kraken": 1.0, "beacon": 1.0}


def dress(vertex_colours=False):
    """Give every material in the file its surface."""
    for m in bpy.data.materials:
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        new, link = nt.nodes.new, nt.links.new
        b, out = new("ShaderNodeBsdfPrincipled"), new("ShaderNodeOutputMaterial")
        link(b.outputs[0], out.inputs[0])
        name = m.name.split(".")[0]
        spec = SURFACES.get(name, SURFACES["metal"])
        if isinstance(spec[0], str):
            a, tint, *rest = spec
            def image(what, colour):
                t = new("ShaderNodeTexImage")
                t.image = bpy.data.images.load(f"{ROOT}/{a}_{what}.png", check_existing=True)
                t.image.alpha_mode = "CHANNEL_PACKED"
                t.image.colorspace_settings.name = colour
                return t
            col, pack = image("albedo", "sRGB"), image("normal", "Non-Color")
            mul = new("ShaderNodeVectorMath")
            mul.operation = "MULTIPLY"
            mul.inputs[1].default_value = tint
            link(col.outputs[0], mul.inputs[0])
            colour = mul.outputs[0]
            metal = new("ShaderNodeMath")
            metal.operation = "MULTIPLY"
            metal.inputs[1].default_value = rest[0] if rest else 1
            link(col.outputs[1], metal.inputs[0])
            link(metal.outputs[0], b.inputs["Metallic"])
            sep, com, nor = new("ShaderNodeSeparateColor"), new("ShaderNodeCombineColor"), new("ShaderNodeNormalMap")
            link(pack.outputs[0], sep.inputs[0])
            link(sep.outputs[0], com.inputs[0])
            link(sep.outputs[1], com.inputs[1])
            com.inputs[2].default_value = 1
            link(com.outputs[0], nor.inputs["Color"])
            link(nor.outputs[0], b.inputs["Normal"])
            link(sep.outputs[2], b.inputs["Roughness"])
        else:
            c, rough, metal = spec
            rgb = new("ShaderNodeRGB")
            rgb.outputs[0].default_value = (*c, 1)
            colour = rgb.outputs[0]
            b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = rough, metal
            if name in LIT:
                b.inputs["Emission Color"].default_value = (*c, 1)
                b.inputs["Emission Strength"].default_value = LIT[name]
        if name in ("fur", "hide"):
            v, mix = new("ShaderNodeVertexColor"), new("ShaderNodeVectorMath")
            v.layer_name, mix.operation = "Tint", "MULTIPLY"
            link(colour, mix.inputs[0])
            link(v.outputs[0], mix.inputs[1])
            colour = mix.outputs[0]
        if vertex_colours:
            v, mix = new("ShaderNodeVertexColor"), new("ShaderNodeVectorMath")
            mix.operation = "MULTIPLY"
            link(colour, mix.inputs[0])
            link(v.outputs[0], mix.inputs[1])
            colour = mix.outputs[0]
        link(colour, b.inputs["Base Color"])
