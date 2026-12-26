"""Render the program's icon for macOS, packaging/macos/icon.png: half of each
faction's emblem on a dark tile with round corners.

    blender -b --factory-startup --python tools/blender/make_app_icon.py
"""
import os
import random
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import bpy
import numpy as np

import kit
import make_icons

SIZE = 1024
TILE, ROUND = 824, 185          # what Apple's own icons measure


def pixels(path):
    img = bpy.data.images.load(path)
    a = np.empty(len(img.pixels), np.float32)
    img.pixels.foreach_get(a)
    return a.reshape(img.size[1], img.size[0], 4)   # the bottom row first


def emblem(name, size, folder):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    kit.parts.clear()
    kit.remap.clear()
    random.seed(name)
    make_icons.GLYPHS[name]()
    bpy.context.view_layer.update()
    make_icons.OUT = folder
    make_icons.render(name, list(kit.parts), (size, size), 78.0)
    return pixels(os.path.join(folder, name + ".png"))


def over(top, below):
    a = top[..., 3:]
    alpha = a + below[..., 3:] * (1 - a)
    rgb = (top[..., :3] * a + below[..., :3] * below[..., 3:] * (1 - a)) / np.maximum(alpha, 1e-6)
    return np.concatenate([rgb, alpha], -1)


with tempfile.TemporaryDirectory() as folder:
    na, sf = emblem("na_emblem", 700, folder), emblem("sf_emblem", 700, folder)

y, x = np.mgrid[0:SIZE, 0:SIZE] + .5 - SIZE / 2
corner = np.hypot(np.maximum(abs(x) - TILE / 2 + ROUND, 0), np.maximum(abs(y) - TILE / 2 + ROUND, 0)) - ROUND
left = np.clip(.5 - x, 0, 1)[..., None]
light = (y / TILE + .5).clip(0, 1)[..., None]
cold, warm = np.array([.055, .095, .15]), np.array([.15, .075, .045])
tile = (cold * left + warm * (1 - left)) * (.55 + .9 * light)
tile = tile + .10 * np.clip(1 + (corner + 7) / 3, 0, 1)[..., None] * light      # a lit rim
icon = np.concatenate([tile, np.clip(.5 - corner, 0, 1)[..., None]], -1)

whole = np.zeros((SIZE, SIZE, 4))
at = (SIZE - 700) // 2
seam = np.clip(abs(x) - 5, 0, 1)
whole[at:at + 700, at:at + 700] = np.where(x[at:at + 700, at:at + 700, None] < 0, na, sf)
whole[..., 3] *= seam
icon = over(whole, icon)

img = bpy.data.images.new("icon", SIZE, SIZE, alpha=True)
img.pixels.foreach_set(icon.astype(np.float32).ravel())
img.filepath_raw = os.path.join(os.getcwd(), "packaging", "macos", "icon.png")
img.file_format = "PNG"
img.save()
