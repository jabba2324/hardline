"""The surfaces of the HUD and the menus: plates, buttons and frames for both sides.

    blender -b --factory-startup --python tools/blender/make_skin.py -- [names...]

Each is a small relief, worn and then lit from above on the left. They are drawn as
nine slices (src/skin.rs): the outermost BORDER pixels keep their size, the rest is
stretched, or repeated for panels. Everything is made for two pixels to a point.
Writes assets/skin/<side>_<part>[_<state>].png.
"""
import os
import sys

import numpy as np
import OpenImageIO as oiio

OUT = os.path.join(os.getcwd(), "assets", "skin")
FINE = 3                                       # samples to a pixel, each way
STATES = ("", "hover", "pressed", "off")


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a * (1 - t[..., None]) + np.asarray(b) * t[..., None]


def noise(h, w, cells, seed, octaves=5, stretch=1.0):
    """Periodic value noise around 0. `cells` across the width, longer ones if stretched."""
    rng = np.random.default_rng(seed)
    out, amp, total = np.zeros((h, w)), 1.0, 0.0
    for o in range(octaves):
        cx = max(1, round(cells * 2 ** o / stretch))
        cy = max(1, round(cells * 2 ** o * h / w))
        if cx > w // 2 or cy > h // 2:
            break
        g = rng.uniform(-1, 1, (cy, cx))
        x, y = np.arange(w) * cx / w, np.arange(h) * cy / h
        xi, yi = x.astype(int), y.astype(int)
        u, v = smooth(0, 1, x - xi)[None, :], smooth(0, 1, y - yi)[:, None]
        at = lambda a, b: g[np.ix_((yi + b) % cy, (xi + a) % cx)]
        out += amp * ((at(0, 0) * (1 - u) + at(1, 0) * u) * (1 - v) + (at(0, 1) * (1 - u) + at(1, 1) * u) * v)
        total += amp
        amp *= 0.55
    return out / total


class Plate:
    """A relief being made, in pixels of the finished picture."""

    def __init__(self, w, h, seed):
        self.w, self.h, self.seed = w, h, seed
        n = (h * FINE, w * FINE)
        self.y, self.x = (np.mgrid[0:n[0], 0:n[1]] + 0.5) / FINE
        self.z = np.zeros(n)
        self.color = np.zeros(n + (3,))
        self.shine = np.zeros(n)
        self.glow = np.zeros(n + (3,))
        self.alpha = np.ones(n)

    def noise(self, cells, seed, octaves=5, stretch=1.0):
        return noise(self.h * FINE, self.w * FINE, cells, self.seed * 100 + seed, octaves, stretch)

    def inside(self, cuts=(0, 0, 0, 0), radius=0.0):
        """How far inside the outline each point is: cut corners (top left, top right,
        bottom right, bottom left) or round ones."""
        x, y, w, h = self.x, self.y, self.w, self.h
        if radius:
            dx, dy = np.abs(x - w / 2) - w / 2 + radius, np.abs(y - h / 2) - h / 2 + radius
            return radius - np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) - np.minimum(np.maximum(dx, dy), 0)
        d = np.minimum(np.minimum(x, w - x), np.minimum(y, h - y))
        for c, (a, b) in zip(cuts, ((x, y), (w - x, y), (w - x, h - y), (x, h - y))):
            if c:
                d = np.minimum(d, (a + b - c) / 2 ** 0.5)
        return d

    def rivet(self, x, y, r, color):
        d = np.hypot(self.x - x, self.y - y) / r
        on = d < 1
        self.z = np.where(on, self.z.copy() + r * 0.75 * np.sqrt(np.clip(1 - d * d, 0, 1)), self.z)
        self.color[on] = color
        self.shine[on] = 0.9
        # Dirt gathers round it.
        self.color *= (1 - 0.5 * ((d >= 1) * smooth(1.9, 1.0, d)))[..., None]

    def scratches(self, n, deep, light, most=60, lean=0.35):
        rng = np.random.default_rng(self.seed + 7)
        for _ in range(n):
            x, y, l = rng.uniform(0, self.w), rng.uniform(0, self.h), rng.uniform(6, most)
            a = rng.normal(0, lean) + (np.pi / 2 if rng.random() < 0.15 else 0)
            dx, dy = self.x - x, self.y - y
            along, off = dx * np.cos(a) + dy * np.sin(a), np.abs(dy * np.cos(a) - dx * np.sin(a))
            k = smooth(0.75, 0.15, off) * smooth(0, l * 0.3, along) * smooth(l, l * 0.6, along) * rng.uniform(0.3, 1)
            self.z -= deep * k
            self.color = mix(self.color, light, k * 0.45)

    def save(self, name):
        gy, gx = np.gradient(self.z, 1 / FINE)
        n = np.dstack([-gx, -gy, np.ones_like(gx)])
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        light = np.array([-0.42, -0.72, 0.62])
        light /= np.linalg.norm(light)
        lit = np.clip(n @ light, 0, 1) / light[2]
        # What a polished surface mirrors: a bright sky above, a dark room below.
        up = 2 * n[..., 2] * n[..., 1]
        sky = smooth(0.15, -0.95, up) * 0.95 + 0.25 * smooth(-0.05, -0.25, up) * smooth(-0.5, -0.3, up)
        c = self.color * (0.30 + 0.70 * lit)[..., None] + (self.shine * sky)[..., None] * (self.color * 1.6 + 0.10) + self.glow
        a = self.alpha
        k = FINE
        small = lambda m: m.reshape(self.h, k, self.w, k, -1).mean((1, 3))
        cover = small(a)
        c = small(c * a[..., None]) / np.maximum(cover, 1e-4)
        c = np.clip(c, 0, 1)
        out = (np.dstack([np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-6) ** (1 / 2.4) - 0.055), cover]) * 255 + 0.5).astype(np.uint8)
        os.makedirs(OUT, exist_ok=True)
        spec = oiio.ImageSpec(self.w, self.h, 4, oiio.UINT8)
        spec.attribute("oiio:UnassociatedAlpha", 1)
        b = oiio.ImageBuf(spec)
        b.set_pixels(oiio.ROI(), out.copy())
        b.write(os.path.join(OUT, name + ".png"))
        print("SKIN", name, self.w, self.h)


def lin(r, g, b):
    c = np.array([r, g, b])
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


# --- StarFederation: brass rims, dark iron plates, rivets ------------------------------

BRASS, BRASS_DULL, IRON = lin(0.80, 0.55, 0.26), lin(0.47, 0.33, 0.19), lin(0.135, 0.105, 0.085)


def brass_rim(p, d, wide, brass, seed=3):
    """A raised round bar along the outline, tarnished in places."""
    k = np.clip(1 - ((d - wide / 2) / (wide / 2)) ** 2, 0, 1)
    on = (d > 0) & (d < wide)
    p.z = np.where(on, p.z + wide * 0.42 * np.sqrt(k), p.z)
    tarnish = smooth(-0.05, 0.45, p.noise(14, seed, 4))
    dull = mix(np.broadcast_to(brass, p.color.shape), brass * np.array([0.34, 0.33, 0.30]), tarnish)
    p.color[on] = dull[on]
    p.shine[on] = (0.75 - 0.6 * tarnish)[on]
    # The joint beside it is full of dirt.
    p.color *= (1 - 0.65 * smooth(wide + 3.5, wide, d) * (d >= wide))[..., None]
    p.alpha = smooth(-0.35, 0.35, d)


def iron(p, color, rough=0.10):
    n, grain = p.noise(6, 1), p.noise(60, 2, 2)
    p.z += n * 0.9 + grain * rough
    p.color[:] = color * (1 + 0.38 * n + 0.14 * grain)[..., None]
    rust = smooth(0.12, 0.5, p.noise(9, 4)) * 0.42
    p.color = mix(p.color, color * np.array([1.9, 1.05, 0.62]), rust)
    p.shine[:] = 0.05


def sf_button(name, w, h, state, slot=False):
    p = Plate(w, h, 11 + (5 if slot else 0))
    face = {"": lin(0.215, 0.15, 0.105), "hover": lin(0.37, 0.22, 0.12), "pressed": lin(0.60, 0.30, 0.09), "off": lin(0.125, 0.10, 0.085)}[state]
    iron(p, face)
    d = p.inside(radius=5)
    down = state == "pressed"
    # The face bulges a little, and goes in when pressed.
    p.z += (-1 if down else 1) * 2.2 * smooth(5, 15, d)
    if slot and not down:
        # Darker in the middle, for the picture.
        r = np.hypot((p.x - w / 2) / (w * 0.5), (p.y - h * 0.38) / (h * 0.42))
        p.color *= (0.62 + 0.45 * smooth(0.2, 1.1, r))[..., None]
    brass = {"": BRASS * 0.62, "hover": BRASS * 1.15, "pressed": BRASS * 1.25, "off": BRASS_DULL * 0.34}[state]
    brass_rim(p, d, 5.0, brass)
    if down:
        p.glow += (smooth(26, 5, d) * (d > 5) * 0.16)[..., None] * lin(1.0, 0.62, 0.22)
    if state == "hover":
        p.glow += (smooth(16, 5, d) * (d > 5) * 0.05)[..., None] * lin(1.0, 0.7, 0.35)
    p.scratches(10 if slot else 7, 0.3, face * 2.2)
    for x in (9.5, w - 9.5):
        for y in (9.5, h - 9.5):
            p.rivet(x, y, 2.3, brass * (1.0 if state != "off" else 0.8))
    p.save(name)


def sf_panel(name, w, h, trim):
    """Iron plates on iron plates, with a brass bar round all of it."""
    p = Plate(w, h, 21)
    iron(p, lin(0.118, 0.088, 0.068))
    b = BORDER["panel"]
    inner = 512
    # Seams every 256 pixels in the part that is repeated, each with a row of rivets.
    x, y = p.x - b, p.y - b
    for at, axis, other in ((0, y, x), (256, y, x), (0, x, y)):
        off = np.abs((axis - at + inner / 2) % inner - inner / 2)
        line = smooth(1.7, 0.4, off)
        p.z -= 1.6 * line
        p.color *= (1 - 0.62 * line)[..., None]
        p.color *= (1 + 0.3 * smooth(3.5, 2, np.abs(off - 2.5)) * (1 - line))[..., None]
    for gy in (11, 245, 267, 501):
        for gx in (12, 256, 500):
            p.rivet(b + gx, b + gy, 2.6, lin(0.20, 0.155, 0.12))
    p.scratches(60, 0.35, lin(0.34, 0.25, 0.18), 90)
    d = p.inside()
    brass_rim(p, d, trim, BRASS * 0.8)
    for x in (trim / 2 + 7, w - trim / 2 - 7):
        for y in (trim / 2 + 7, h - trim / 2 - 7):
            p.rivet(x, y, 4.0, BRASS)
    p.alpha[:] = 0.975
    p.save(name)


def sf_bar(name):
    w, h = 512 + 2 * BORDER["bar"], 76
    p = Plate(w, h, 31)
    iron(p, lin(0.118, 0.088, 0.068))
    for s in range(0, 512, 128):
        off = np.abs(p.x - BORDER["bar"] - s)
        p.z -= 1.4 * smooth(1.6, 0.4, off)
        p.color *= (1 - 0.55 * smooth(1.6, 0.4, off))[..., None]
        for y in (9, h - 15):
            for x in (-9, 9):
                p.rivet(BORDER["bar"] + s + x, y, 2.2, lin(0.20, 0.155, 0.12))
    p.scratches(26, 0.3, lin(0.34, 0.25, 0.18), 90)
    d = h - p.y
    brass_rim(p, d, 6.0, BRASS * 0.8)
    p.alpha[:] = 0.975
    p.save(name)


def plate(name, side):
    """A small panel."""
    w, h = 320, 160
    p = Plate(w, h, 91)
    if side == "sf":
        iron(p, lin(0.118, 0.088, 0.068))
        d = p.inside(radius=4)
        brass_rim(p, d, 6.0, BRASS * 0.7)
        for x in (12, w - 12):
            for y in (12, h - 12):
                p.rivet(x, y, 2.8, BRASS * 0.8)
    else:
        alloy(p, lin(0.062, 0.092, 0.125))
        d = p.inside(cuts=(14, 0, 14, 0))
        p.z += 2.4 * smooth(5, 2, d)
        p.color[d < 5] = p.color[d < 5] * 1.9 + lin(0.05, 0.07, 0.09)
        edge_wear(p, d, lin(0.45, 0.53, 0.60), 2.2)
        p.glow += (smooth(1.5, 0.4, np.abs(d - 5.6)) * 0.34)[..., None] * lin(0.42, 0.74, 0.95)
    p.scratches(14, 0.3, lin(0.32, 0.30, 0.28), 90)
    p.alpha = 0.975 * smooth(-0.35, 0.35, d)
    p.save(name)


def frame(name, side):
    """Goes over the minimap: nothing in the middle."""
    w = h = 256
    p = Plate(w, h, 41)
    if side == "sf":
        iron(p, lin(0.118, 0.088, 0.068))
        d = p.inside()
        brass_rim(p, d, 9.0, BRASS * 0.85)
        # Plates at the corners, held by a rivet.
        corner = np.minimum(np.minimum(p.x + p.y, w - p.x + p.y), np.minimum(p.x + h - p.y, w - p.x + h - p.y))
        on = (corner < 34) & (d > 0)
        p.color[on] = (BRASS * 0.55)[None]
        p.z = np.where(on, 3.5 + 0.35 * np.minimum(34 - corner, 4), p.z)
        p.shine[on] = 0.25
        for x in (10, w - 10):
            for y in (10, h - 10):
                p.rivet(x, y, 4.2, BRASS)
        shade = 0.55 * smooth(20, 9, d)
        p.alpha = np.where(on | (d < 9), 1.0, shade)
        p.color[(d >= 9) & ~on] = 0.0
        p.shine[(d >= 9) & ~on] = 0.0
    else:
        alloy(p, lin(0.17, 0.215, 0.26))
        d = p.inside()
        corner = np.minimum(np.minimum(p.x + p.y, w - p.x + p.y), np.minimum(p.x + h - p.y, w - p.x + h - p.y))
        inner = np.minimum(d - 7, (corner - 42) / 2 ** 0.5)
        p.z += 2.5 * smooth(0.5, -3, inner)
        edge_wear(p, -inner, lin(0.46, 0.53, 0.59))
        p.glow += (smooth(1.3, 0.3, np.abs(inner + 1.0)) * 0.55)[..., None] * lin(0.42, 0.78, 1.0)
        p.alpha = np.where(inner < 0, 1.0, 0.5 * smooth(9, 0, inner))
        p.color[inner >= 0] = 0.0
        p.glow[inner >= 0] = 0.0
    p.save(name)


# --- NeoAlliance: cut and folded alloy, chipped paint, cold light ----------------------

def alloy(p, color):
    n, brushed = p.noise(5, 1), p.noise(8, 2, 5, 0.06)
    p.z += n * 0.5
    p.color[:] = color * (1 + 0.20 * n + 0.13 * brushed)[..., None]
    grime = smooth(0.05, 0.5, p.noise(7, 5)) * 0.5
    p.color *= (1 - 0.5 * grime)[..., None]
    p.shine[:] = 0.06


def edge_wear(p, d, metal, wide=3.2):
    """Bare metal where the paint is gone: along the edges, and in chips."""
    n = p.noise(26, 8, 4)
    on = (d > 0) & (d < wide * (0.75 + 1.5 * np.clip(n, -0.4, 1)))
    k = on * smooth(-0.35, 0.05, n + 0.1)
    p.color = mix(p.color, metal, k * 0.8)
    p.shine = np.maximum(p.shine, k * 0.35)


def na_button(name, w, h, state, slot=False):
    p = Plate(w, h, 51 + (5 if slot else 0))
    face = {"": lin(0.125, 0.195, 0.265), "hover": lin(0.185, 0.335, 0.455), "pressed": lin(0.15, 0.46, 0.655), "off": lin(0.082, 0.105, 0.128)}[state]
    alloy(p, face)
    cut = 15
    d = p.inside(cuts=(cut, 0, cut, 0))
    down = state == "pressed"
    p.z += (-1.6 if down else 2.6) * smooth(0, 4, d)
    if slot and not down:
        r = np.hypot((p.x - w / 2) / (w * 0.5), (p.y - h * 0.38) / (h * 0.42))
        p.color *= (0.66 + 0.42 * smooth(0.2, 1.1, r))[..., None]
    # A fold line inside the edge.
    line = smooth(1.2, 0.3, np.abs(d - 7.5))
    p.z -= 0.8 * line
    p.color *= (1 - 0.42 * line)[..., None]
    metal = {"": lin(0.42, 0.52, 0.60), "hover": lin(0.62, 0.78, 0.88), "pressed": lin(0.72, 0.88, 0.97), "off": lin(0.17, 0.20, 0.23)}[state]
    edge_wear(p, d, metal, 2.2)
    cold = {"": 0.16, "hover": 0.62, "pressed": 0.95, "off": 0.0}[state]
    # Light along the two cut corners and the lower edge.
    p.glow += (smooth(1.9, 0.5, np.abs(d - 1.2)) * cold * (0.25 + 0.75 * (np.minimum(p.x + p.y, w - p.x + h - p.y) < cut + 7)))[..., None] * lin(0.47, 0.82, 1.0)
    if down:
        p.glow += (smooth(24, 2, d) * 0.14)[..., None] * lin(0.47, 0.82, 1.0)
    p.scratches(12 if slot else 8, 0.25, metal)
    p.alpha = smooth(-0.35, 0.35, d)
    p.save(name)


def na_panel(name, w, h, trim):
    p = Plate(w, h, 61)
    alloy(p, lin(0.062, 0.092, 0.125))
    b = BORDER["panel"]
    inner = 512
    x, y = (p.x - b) % inner, (p.y - b) % inner
    # Sheets cut at an angle: each seam steps aside on its way across.
    step = 22 * smooth(300, 322, x) - 22 * smooth(478, 500, x)
    up = 22 * smooth(120, 142, y) - 22 * smooth(390, 412, y)
    for off in (np.abs(y - 150 - step), np.abs(y - 400 + step), np.abs(x - 210 - up)):
        line = smooth(1.5, 0.4, off)
        p.z -= 1.4 * line
        p.color *= (1 - 0.55 * line)[..., None]
        p.color = mix(p.color, lin(0.25, 0.32, 0.38), smooth(1.2, 0.2, np.abs(off - 2.2)) * 0.35 * smooth(0.0, 0.4, p.noise(20, 12, 3) + 0.1))
    # Countersunk screws.
    for gx, gy in ((196, 136), (226, 166), (496, 386), (24, 386), (226, 414), (496, 136)):
        r = np.hypot(x - gx, y - gy)
        p.z -= 1.5 * smooth(4.2, 2.8, r)
        p.color = mix(p.color, lin(0.20, 0.25, 0.30), smooth(3.6, 2.8, r) * 0.6)
        slot = (np.abs((x - gx) * 0.8 + (y - gy) * 0.6) < 0.7) & (r < 3)
        p.color[slot] *= 0.3
    p.scratches(70, 0.3, lin(0.26, 0.33, 0.39), 110)
    d = p.inside()
    p.z += 2.4 * smooth(trim, trim - 3, d)
    on = d < trim
    p.color[on] = p.color[on] * 1.9 + lin(0.05, 0.07, 0.09)
    edge_wear(p, d, lin(0.45, 0.53, 0.60), 2.6)
    edge_wear(p, trim - d, lin(0.40, 0.48, 0.55), 1.4)
    p.glow += (smooth(1.5, 0.4, np.abs(d - trim - 0.6)) * 0.34)[..., None] * lin(0.42, 0.74, 0.95)
    p.alpha[:] = 0.975
    p.save(name)


def na_bar(name):
    w, h = 512 + 2 * BORDER["bar"], 76
    p = Plate(w, h, 71)
    alloy(p, lin(0.062, 0.092, 0.125))
    x = (p.x - BORDER["bar"]) % 256
    off = np.abs(x - 60 - 18 * smooth(30, 48, p.y))
    line = smooth(1.5, 0.4, off)
    p.z -= 1.4 * line
    p.color *= (1 - 0.55 * line)[..., None]
    p.scratches(30, 0.3, lin(0.26, 0.33, 0.39), 110)
    d = h - p.y
    p.z += 2.0 * smooth(7, 4, d)
    on = d < 6
    p.color[on] = p.color[on] * 2.2 + lin(0.07, 0.10, 0.13)
    edge_wear(p, 6 - d, lin(0.45, 0.53, 0.60), 2.0)
    p.glow += (smooth(1.4, 0.4, np.abs(d - 1.4)) * 0.5)[..., None] * lin(0.42, 0.74, 0.95)
    p.alpha[:] = 0.975
    p.save(name)


def field(name, side):
    """Sunk in, for what is typed."""
    w, h = 192, 64
    p = Plate(w, h, 81)
    (iron if side == "sf" else alloy)(p, lin(0.05, 0.042, 0.036) if side == "sf" else lin(0.032, 0.045, 0.06))
    d = p.inside(radius=4) if side == "sf" else p.inside()
    p.z -= 4 * smooth(0, 5, d)
    if side == "sf":
        brass_rim(p, d, 3.5, BRASS * 0.45)
    else:
        edge_wear(p, d, lin(0.35, 0.43, 0.50), 2.0)
    p.alpha = smooth(-0.35, 0.35, d)
    p.save(name)


def rank(level):
    """Golden chevrons beside the bars of a veteran, one for each level."""
    w, h = 32, 32
    p = Plate(w, h, 17)
    far = np.full_like(p.x, 1e9)
    for i in range(level):
        # The middle line of each: up to the centre and down again.
        top = h / 2 - 5 + (i - (level - 1) / 2) * 7.5
        far = np.minimum(far, np.abs(p.y - top - np.abs(p.x - w / 2) * 0.75 - 0.5) * 0.8 + 40 * np.maximum(np.abs(p.x - w / 2) - 12, 0))
    p.color[:] = lin(0.035, 0.022, 0.01)
    gold = far < 2.1
    p.color[gold] = lin(1.0, 0.74, 0.20)
    p.glow[gold] = lin(0.55, 0.36, 0.06)
    p.z = 1.6 * smooth(2.6, 0.6, far)
    p.alpha = smooth(4.3, 3.6, far)
    p.save(f"rank_{level}")


# As in src/skin.rs.
BORDER = {"button": 16, "cell": 20, "panel": 24, "plate": 16, "bar": 16, "frame": 48, "field": 12}


def main(want):
    for side in ("na", "sf"):
        button, panel, bar = (na_button, na_panel, na_bar) if side == "na" else (sf_button, sf_panel, sf_bar)
        jobs = {f"{side}_panel": lambda n: panel(n, 560, 560, 8), f"{side}_bar": bar,
                f"{side}_frame": lambda n: frame(n, side), f"{side}_field": lambda n: field(n, side), f"{side}_plate": lambda n: plate(n, side)}
        for s in STATES:
            end = f"_{s}" if s else ""
            jobs[f"{side}_button{end}"] = lambda n, s=s: button(n, 192, 64, s)
            jobs[f"{side}_cell{end}"] = lambda n, s=s: button(n, 144, 152, s, True)
        for n, job in jobs.items():
            if not want or n in want:
                job(n)
    for level in (1, 2, 3):
        if not want or "rank" in want:
            rank(level)


main(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
