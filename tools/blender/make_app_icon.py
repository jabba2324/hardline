"""Render the program's icon: an H, half in the steel of one faction and half in the
iron of the other, with a glowing hard line for its bar. On a dark tile with round
corners for macOS, packaging/macos/icon.png, and in several sizes for Windows and
for the window, packaging/windows/icon.ico and packaging/icon-64.png.

    blender -b --factory-startup --python tools/blender/make_app_icon.py
"""
import os
import random
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import bpy
import numpy as np

import kit
import make_icons
from kit import ball, poly

SIZE = 1024
BIG = 640                       # the letter
TILE, ROUND = 824, 185          # what Apple's own icons measure


def pixels(path):
    img = bpy.data.images.load(path)
    a = np.empty(len(img.pixels), np.float32)
    img.pixels.foreach_get(a)
    return a.reshape(img.size[1], img.size[0], 4)   # the bottom row first


def letter(size, folder):
    """The two uprights. The bar is the line."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    kit.parts.clear()
    kit.remap.clear()
    random.seed("hardline")
    for side, plate, edge, band, bolt in ((-1, "graphite", "chrome", "azure", "silver"), (1, "iron", "wrought", "orange", "copper")):
        # A corner is cut off at the top outside, and at the bottom inside.
        shape = [(.24, -.95), (.40, -1.0), (.92, -1.0), (.92, .78), (.70, 1.0), (.24, 1.0)]
        inner = [(.58 + (x - .58) * .72, z * .89) for x, z in shape]
        for outline, deep, mat in ((shape, .30, edge), (inner, .38, plate)):
            poly([(side * x, z) for x, z in outline][::side], deep, (0, 0, 0), mat, bevel=.025)
        if side < 0:
            for z in (.36, .60):
                chevron = [(.36, z - .13), (.58, z + .07), (.80, z - .13), (.80, z), (.58, z + .20), (.36, z)]
                poly([(-x, z) for x, z in chevron], .46, (0, 0, 0), band if z < .5 else bolt, bevel=.012)
        else:
            poly(make_icons.star(.25), .48, (.58, 0, .53), band, bevel=.015)
            for x in (.29, .87):
                for z in (-.86, -.62, -.38, .26, .50, .74):
                    ball(.034, (x, -.16, z), bolt)
    bpy.context.view_layer.update()
    make_icons.OUT = folder
    make_icons.render("letter", list(kit.parts), (size, size), 82.0, margin=1.0)
    return pixels(os.path.join(folder, "letter.png"))


def over(top, below):
    a = top[..., 3:]
    alpha = a + below[..., 3:] * (1 - a)
    rgb = (top[..., :3] * a + below[..., :3] * below[..., 3:] * (1 - a)) / np.maximum(alpha, 1e-6)
    return np.concatenate([rgb, alpha], -1)


with tempfile.TemporaryDirectory() as folder:
    front = letter(BIG, folder)

y, x = np.mgrid[0:SIZE, 0:SIZE] + .5 - SIZE / 2
corner = np.hypot(np.maximum(abs(x) - TILE / 2 + ROUND, 0), np.maximum(abs(y) - TILE / 2 + ROUND, 0)) - ROUND
# Cold on one side and warm on the other, flowing into each other.
warm = (1 / (1 + np.exp(-x / 60)))[..., None]
cold_glow, warm_glow = np.array([.25, .62, 1.0]), np.array([1.0, .42, .10])
glow = cold_glow * (1 - warm) + warm_glow * warm
light = (y / TILE + .5).clip(0, 1)[..., None]
tile = (np.array([.045, .075, .12]) * (1 - warm) + np.array([.12, .055, .035]) * warm) * (.5 + .8 * light)
halo = lambda r: np.exp(-(abs(y) / r) ** 1.3)[..., None]
tile = tile + glow * (.55 * halo(60) + .22 * halo(170))
tile = tile + .10 * np.clip(1 + (corner + 7) / 3, 0, 1)[..., None] * light      # a lit rim

whole = np.zeros((SIZE, SIZE, 4))
at = (SIZE - BIG) // 2
whole[at:at + BIG, at:at + BIG] = front
# The line lights the letter as well.
whole[..., :3] = whole[..., :3] * (1.05 + glow * 1.5 * halo(95)) + glow * .30 * halo(55)
icon = over(whole, np.concatenate([tile, np.ones((SIZE, SIZE, 1))], -1))
# White hot in the middle, and widest where the two sides meet.
wide = 15 + 17 * np.exp(-(x / 70) ** 2)
core = np.clip((wide - abs(y)) / 3 + .5, 0, 1)[..., None]
near = np.exp(-np.maximum(abs(y) - wide, 0) / 13)[..., None]
burst = np.exp(-np.hypot(x / 1.5, y) / 46)[..., None]
rgb = icon[..., :3] + glow * near * .95 + (glow * .5 + .5) * burst
rgb = rgb * (1 - core) + (glow * .22 + .84) * core
icon = np.concatenate([rgb.clip(0, 1), np.clip(.5 - corner, 0, 1)[..., None]], -1)


def save(a, *path):
    img = bpy.data.images.new("icon", a.shape[1], a.shape[0], alpha=True)
    img.pixels.foreach_set(a.astype(np.float32).ravel())
    img.filepath_raw = os.path.join(*path)
    img.file_format = "PNG"
    img.save()
    return open(img.filepath_raw, "rb").read()


def smaller(a, size):
    """The mean of what falls on each pixel, weighted by how solid it is."""
    n = a.shape[0]
    edges = np.linspace(0, n, size + 1)
    w = np.stack([np.clip(np.minimum(np.arange(n) + 1, b) - np.maximum(np.arange(n), a0), 0, 1) for a0, b in zip(edges, edges[1:])])
    w /= w.sum(1, keepdims=True)
    solid = np.concatenate([a[..., :3] * a[..., 3:], a[..., 3:]], -1)
    out = np.einsum("ij,jkc,lk->ilc", w, solid, w, optimize=True)
    out[..., :3] /= np.maximum(out[..., 3:], 1e-6)
    return out


packaging = os.path.join(os.getcwd(), "packaging")
save(icon, packaging, "macos", "icon.png")
# Elsewhere icons fill their space.
edge = (SIZE - TILE) // 2 - 8
full = icon[edge:-edge, edge:-edge]
save(smaller(full, 64), packaging, "icon-64.png")
with tempfile.TemporaryDirectory() as folder:
    sizes = [256, 128, 64, 48, 32, 24, 16]
    data = [save(smaller(full, n), folder, f"{n}.png") for n in sizes]
head, start = struct.pack("<HHH", 0, 1, len(sizes)), 6 + 16 * len(sizes)
for n, d in zip(sizes, data):
    head += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(d), start)
    start += len(d)
with open(os.path.join(packaging, "windows", "icon.ico"), "wb") as f:
    f.write(head + b"".join(data))
