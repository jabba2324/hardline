"""The buildings of a city that a war has been through, and what is left of a house
once it has been shot down: see `ruined`, which works for those of the towns as well.

Each stands on one hex with its door to +Y and has room for 1.5 by 1.4. Here a storey
is 0.9 high and a door 0.75, for a soldier of 0.7. Foundations go into the ground.
"""
import random

import kit
from details import *
from mathutils import Matrix
from towns import door, pane, wall

SILL = 0.4
FLOOR = 0.86
FACES = ("front", "left", "right", "back")


def streaks(w, h, n, rnd, mat="soot"):
    """Dirt that runs down a wall being worked on."""
    for _ in range(n):
        x, l = rnd.uniform(-w / 2 + 0.06, w / 2 - 0.06), rnd.uniform(0.12, 0.4)
        box((rnd.uniform(0.012, 0.035), 0.004, l), (x, 0.0, rnd.uniform(0.1, max(0.15, h - l))), mat, bevel=0)


def hole(w, h, x, z, lit, rnd, frame="dark"):
    """A window: most are broken, some are boarded up, and in a few somebody lives."""
    k = rnd.random()
    box((w + 0.05, 0.03, h + 0.05), (x, 0.003, z - 0.025), frame, bevel=0)
    if k < 0.10:
        box((w, 0.014, h), (x, 0.016, z), "glass", bevel=0)
    elif k < 0.22:
        box((w, 0.012, h), (x, 0.014, z), "soot", bevel=0)
        for i in range(3):
            box((w * 1.15, 0.014, h * 0.2), (x, 0.03, z + h * (0.08 + 0.3 * i)), "timber", (0, rnd.uniform(-0.12, 0.12), 0), bevel=0)
    elif k < 0.55:
        box((w, 0.012, h), (x, 0.014, z), "soot", bevel=0)
        box((w, 0.012, h * 0.3), (x, 0.02, z), "pane", bevel=0)
    else:
        box((w, 0.012, h), (x, 0.016, z), "pane", bevel=0)
        box((0.016, 0.014, h), (x, 0.022, z), frame, bevel=0)
    box((w + 0.08, 0.06, 0.02), (x, 0.026, z - 0.04), "concrete", bevel=0)


def shopfront(w, h, rnd, sign, text=None):
    """Large panes, an awning or a sign above them, and a door."""
    box((w, 0.03, h), (0, 0.0, 0.03), "dark", bevel=0.005)
    n = 3
    for i in range(n):
        x = -w / 2 + w * (i + 0.5) / n
        if i == 1:
            door(x, 0.3, 0.72, "dark", "metal")
            continue
        box((w / n - 0.06, 0.02, h - 0.2), (x, 0.012, 0.14), "soot" if rnd.random() < 0.5 else "pane", bevel=0)
    box((w + 0.02, 0.06, 0.16), (0, 0.03, h + 0.02), sign, bevel=0.006)
    if text:
        stencil(text, 0.12, "marking", (0, 0.064, h + 0.1))


def parapet(w, d, z, mat, h=0.1, t=0.06):
    for s in (-1, 1):
        box((w, t, h), (0, s * (d - t) / 2, z), mat, bevel=0.006)
        box((t, d - 2 * t, h), (s * (w - t) / 2, 0, z), mat, bevel=0.006)
    box((w - 2 * t, d - 2 * t, 0.012), (0, 0, z), "soot", bevel=0)


def tank_on_legs(x, y, z):
    for a in (-0.1, 0.1):
        for b in (-0.1, 0.1):
            beam((x + a, y + b, z), (x + a * 0.9, y + b * 0.9, z + 0.28), 0.012, "rust", 4)
    cyl(0.17, 0.26, (x, y, z + 0.28), "timber", seg=16, bevel=0.004)
    for k in (0.05, 0.19):
        torus(0.172, 0.007, (x, y, z + 0.28 + k), "rust", seg=16)
    cyl(0.185, 0.1, (x, y, z + 0.54), "rust", seg=16, r2=0.02, bevel=0)


def tower():
    """A slim high-rise that has burnt on one side."""
    rnd = random.Random(1)
    w, d, n = 1.24, 1.16, 4
    box((w + 0.16, d + 0.14, 0.9 + SILL), (0, 0, -SILL), "concrete", bevel=0.012)
    with wall(w + 0.16, d + 0.14, "front"):
        shopfront(1.1, 0.72, rnd, "graphite")
    for f, l in (("left", d), ("right", d), ("back", w)):
        with wall(w + 0.16, d + 0.14, f):
            for x in (-l * 0.27, l * 0.27):
                hole(0.34, 0.4, x, 0.28, False, rnd)
            streaks(l, 0.8, 4, rnd)
    for k in range(n - 1):
        z = 0.9 + FLOOR * k
        box((w, d, FLOOR), (0, 0, z), "concrete", bevel=0.006)
        box((w + 0.07, d + 0.07, 0.07), (0, 0, z), "plaster", bevel=0.008)
        for f, l in zip(FACES, (w, d, d, w)):
            with wall(w, d, f, z):
                for x in (-l * 0.34, 0.0, l * 0.34):
                    hole(l * 0.24, 0.46, x, 0.24, False, rnd)
                for s in (-0.5, -0.17, 0.17, 0.5):
                    box((0.055, 0.07, FLOOR), (s * (l - 0.04), 0.02, 0), "concrete", bevel=0.005)
                if f == "right" and k >= 1:
                    for _ in range(5):
                        box((rnd.uniform(0.1, 0.3), 0.006, rnd.uniform(0.2, 0.5)), (rnd.uniform(-0.4, 0.4), 0.0, rnd.uniform(0.15, 0.35)), "soot", bevel=0)
    top = 0.9 + FLOOR * (n - 1)
    parapet(w + 0.1, d + 0.1, top, "concrete", 0.13)
    box((0.5, 0.42, 0.34), (-0.22, -0.2, top), "concrete", bevel=0.01)
    with at((-0.22, 0.01, top)):
        door(0, 0.2, 0.3, "rust", "dark")
    tank_on_legs(0.3, -0.25, top)
    with at((0.28, 0.3, top)):
        cooler(0.3, 0.2, 0.16, "metal")
    beam((-0.38, -0.3, top + 0.34), (-0.38, -0.3, top + 1.0), 0.01, "metal", 5)
    ball(0.02, (-0.38, -0.3, top + 1.0), "beacon", seg=8)


def office():
    """Bands of glass between bands of stone."""
    rnd = random.Random(2)
    w, d, n = 1.44, 1.3, 3
    box((w, d, 0.88 + SILL), (0, 0, -SILL), "ashlar", bevel=0.012)
    with wall(w, d, "front"):
        for x in (-0.5, 0.5):
            box((0.3, 0.02, 0.56), (x, 0.004, 0.14), "pane", bevel=0)
        for x in (-0.27, 0.27):
            box((0.1, 0.16, 0.8), (x, 0.06, 0), "ashlar", bevel=0.012)
        door(0, 0.36, 0.72, "dark", "metal")
        box((0.84, 0.34, 0.06), (0, 0.15, 0.8), "graphite", bevel=0.01)
        stencil("BANK", 0.13, "marking", (0, 0.326, 0.89), (R(90), 0, R(180)))
        for i in range(2):
            box((0.7, 0.12, 0.05), (0, 0.2 - 0.1 * i, -0.03 + 0.05 * i), "concrete", bevel=0.006)
    for k in range(1, n):
        z = 0.88 + FLOOR * (k - 1)
        box((w - 0.08, d - 0.08, FLOOR), (0, 0, z), "dark", bevel=0)
        box((w, d, 0.3), (0, 0, z), "facade" if k % 2 else "plaster", bevel=0.008)
        for f, l in zip(FACES, (w, d, d, w)):
            with wall(w - 0.08, d - 0.08, f, z):
                m = 6
                for i in range(m):
                    x = -l / 2 + 0.06 + (l - 0.12) * (i + 0.5) / m
                    k2 = rnd.random()
                    if k2 < 0.68:
                        box(((l - 0.12) / m - 0.02, 0.014, 0.5), (x, 0.006, 0.33), "pane" if k2 < 0.6 else "glass", bevel=0)
                    else:
                        box(((l - 0.12) / m - 0.02, 0.01, 0.2), (x, 0.006, 0.33 if k2 < 0.85 else 0.63), "pane", (0, rnd.uniform(-0.2, 0.2), 0), bevel=0)
    top = 0.88 + FLOOR * (n - 1)
    box((w, d, 0.1), (0, 0, top), "ashlar", bevel=0.01)
    parapet(w, d, top + 0.1, "ashlar", 0.08)
    with at((-0.35, -0.2, top + 0.1)):
        cooler(0.4, 0.3, 0.22, "metal")
    with at((0.3, -0.3, top + 0.1)):
        cooler(0.3, 0.3, 0.18, "metal")
    for i in range(5):                                                     # the frame of a sign
        beam((-0.56 + 0.28 * i, 0.5, top + 0.1), (-0.56 + 0.28 * i, 0.5, top + 0.62), 0.012, "rust", 4)
    for z in (0.3, 0.58):
        beam((-0.6, 0.5, top + z), (0.6, 0.5, top + z), 0.012, "rust", 4)
    box((0.34, 0.03, 0.3), (-0.38, 0.52, top + 0.3), "hazard_red", (0, 0.08, 0), bevel=0.004)
    box((0.26, 0.03, 0.26), (0.1, 0.52, top + 0.33), "hazard_red", bevel=0.004)


def flats():
    """Four homes to a floor, in brick, with iron stairs and washing."""
    rnd = random.Random(3)
    w, d, n = 1.46, 1.2, 3
    box((w + 0.05, d + 0.05, 0.16 + SILL), (0, 0, -SILL), "concrete", bevel=0.01)
    h = 0.9
    for k in range(n):
        z = 0.1 + h * k
        box((w, d, h), (0, 0, z), "brick", bevel=0.006)
        box((w + 0.05, d + 0.05, 0.05), (0, 0, z + h - 0.05), "concrete", bevel=0.006)
        for f, l in zip(FACES, (w, d, d, w)):
            with wall(w, d, f, z):
                xs = (-l * 0.36, -l * 0.12, l * 0.12, l * 0.36) if l > 1.3 else (-l * 0.28, l * 0.28)
                for i, x in enumerate(xs):
                    if f == "front" and k == 0 and i in (1, 2):
                        continue
                    hole(0.2, 0.42, x, 0.26, False, rnd, "timber")
                if f == "front" and k == 0:
                    door(0, 0.34, 0.74, "timber", "concrete")
                    box((0.5, 0.2, 0.05), (0, 0.09, 0.8), "concrete", bevel=0.008)
                streaks(l, 0.8, 3, rnd)
    with wall(w, d, "front"):                                                # balconies and a fire escape
        for k in (1, 2):
            z = 0.1 + h * k + 0.16
            box((0.62, 0.2, 0.03), (0.36, 0.1, z), "rust", bevel=0)
            for i in range(9):
                box((0.01, 0.01, 0.2), (0.06 + 0.075 * i, 0.19, z + 0.03), "dark", bevel=0)
            box((0.62, 0.016, 0.016), (0.36, 0.19, z + 0.23), "dark", bevel=0)
            box((0.05, 0.012, 0.6), (0.12 + 0.1 * k, 0.13, z - 0.45), "dark", (0, R(32), 0), bevel=0)
            for i, m in enumerate(("marking", "red_cloth", "azure", "canvas")):
                if (i + k) % 2:
                    box((0.1, 0.008, 0.14), (0.13 + 0.14 * i, 0.205, z + 0.08), m, bevel=0)
    top = 0.1 + h * n
    parapet(w + 0.04, d + 0.04, top, "brick", 0.14)
    stack_y = -0.36
    for x in (-0.5, 0.5):
        box((0.16, 0.2, 0.42), (x, stack_y, top), "brick", bevel=0.008)
        box((0.2, 0.24, 0.04), (x, stack_y, top + 0.4), "concrete", bevel=0.006)
        for y in (-0.05, 0.05):
            cyl(0.03, 0.1, (x, stack_y + y, top + 0.43), "oxide", seg=8, bevel=0)
    for x, y in ((0.1, 0.2), (-0.35, 0.3)):                                  # aerials
        beam((x, y, top), (x, y, top + 0.5), 0.007, "metal", 4)
        for i in range(4):
            box((0.24 - 0.04 * i, 0.006, 0.006), (x, y, top + 0.3 + 0.06 * i), "metal", bevel=0)


def shop():
    rnd = random.Random(4)
    w, d = 1.46, 1.28
    box((w, d, 0.96 + SILL), (0, 0, -SILL), "plaster", bevel=0.01)
    with wall(w, d, "front"):
        shopfront(1.34, 0.7, rnd, "hazard_red", "MARKET")
        for i in range(8):                                                   # a striped awning
            box((1.34 / 8, 0.36, 0.014), (-0.67 + 1.34 * (i + 0.5) / 8, 0.19, 0.7), "marking" if i % 2 else "red_cloth", (R(-24), 0, 0), bevel=0)
    with at((0.5, d / 2 + 0.12, 0)):
        for i in range(3):
            box((0.16, 0.14, 0.12), (-0.17 * i, 0, 0.0), "timber", (0, 0, 0.1 * i), bevel=0.005)
    for f, l in (("left", d), ("right", d), ("back", w)):
        with wall(w, d, f):
            hole(0.3, 0.3, -l * 0.25, 0.4, False, rnd)
            streaks(l, 0.9, 5, rnd)
    with wall(w, d, "back"):
        door(0.3, 0.3, 0.7, "rust", "dark")
    box((w - 0.04, d - 0.04, 0.86), (0, 0, 0.96), "brick", bevel=0.008)
    for f, l in zip(FACES, (w, d, d, w)):
        with wall(w - 0.04, d - 0.04, f, 0.96):
            for x in (-l * 0.3, 0, l * 0.3):
                hole(0.22, 0.42, x, 0.22, False, rnd, "timber")
    top = 1.82
    parapet(w, d, top, "plaster", 0.14)
    with wall(w, d, "front", top):
        taper(0.7, 0.07, 0.3, (0, -0.03, 0.1), "plaster", (0.6, 1))
    with at((-0.3, -0.2, top)):
        cooler(0.34, 0.26, 0.18, "metal")
    trunk([(0.35, -0.1, top + 0.05), (0.35, -0.45, top + 0.05)], 0.14, 0.12, "metal")


def works():
    """A factory hall with a saw-tooth roof and a tall chimney."""
    rnd = random.Random(5)
    w, d, h = 1.5, 1.3, 1.15
    box((w, d, h + SILL), (0, 0, -SILL), "brick", bevel=0.01)
    for f, l in zip(FACES, (w, d, d, w)):
        with wall(w, d, f):
            for s in (-0.5, 0, 0.5):
                box((0.1, 0.05, h), (s * (l - 0.08), 0.01, 0), "brick", bevel=0.006)
            for x in (-l * 0.25, l * 0.25):
                if f == "front" and x > 0:
                    with at((x, 0, 0)):
                        shutter(0.52, 0.76, "corrugated", "dark", 9, "light")
                    continue
                box((0.48, 0.02, 0.62), (x, 0.004, 0.34), "soot", bevel=0)
                for i in range(3):
                    for j in range(3):
                        if rnd.random() < 0.72:
                            box((0.135, 0.012, 0.18), (x - 0.155 + 0.155 * i, 0.014, 0.36 + 0.2 * j), "pane" if rnd.random() < 0.85 else "glass", bevel=0)
                box((0.54, 0.05, 0.035), (x, 0.02, 0.3), "concrete", bevel=0)
            streaks(l, 1.0, 5, rnd, "rust" if f == "left" else "soot")
    t = d / 3
    for i in range(3):                                                       # the roof, glazed to the back
        y = -d / 2 + t * i
        side([(y, h), (y + t, h), (y + 0.02, h + 0.36)], w, (0, 0, 0), "corrugated", bevel=0.004)
        for k in range(6):
            box((w / 6 - 0.03, 0.012, 0.28), (-w / 2 + w * (k + 0.5) / 6, y + 0.006, h + 0.04), "pane" if rnd.random() < 0.7 else "soot", bevel=0)
    cyl(0.13, 2.5, (-0.52, -0.42, 0.9), "brick", seg=18, r2=0.095, bevel=0.004)
    for z in (1.7, 2.6, 3.3):
        torus(0.122 - (z - 1.0) * 0.011, 0.012, (-0.52, -0.42, z), "rust", seg=18)
    cyl(0.1, 0.03, (-0.52, -0.42, 3.38), "soot", seg=18, bevel=0)
    pipe([(0.62, -0.5, 0.2), (0.62, -0.5, 1.75), (0.2, -0.5, 1.75), (0.2, -0.5, 1.3)], 0.045, "rust")
    for x, y in ((0.66, 0.72), (0.5, 0.74)):
        drum(x, y, 0.0, "rust", 0.08, 0.24)


def depot():
    """A warehouse with a loading dock."""
    rnd = random.Random(6)
    w, d, h = 1.5, 1.26, 1.02
    box((w, d + 0.1, 0.16 + SILL), (0, 0, -SILL), "concrete", bevel=0.01)
    box((w - 0.04, d, h), (0, 0, 0.12), "corrugated", bevel=0.006)
    n = 10
    arc = [(-math.cos(math.pi * i / n) * (d / 2 + 0.03), h + 0.1 + math.sin(math.pi * i / n) * 0.34) for i in range(n + 1)]
    side(arc, w, (0, 0, 0), "rust", bevel=0.004)
    for i in range(6):
        x = -w / 2 + w * (i + 0.5) / 6
        side([(y * 1.01, z * 1.006) for y, z in arc], 0.03, (x, 0, 0), "corrugated", bevel=0)
    with wall(w - 0.04, d, "front", 0.12):
        for x in (-0.36, 0.36):
            with at((x, 0, 0)):
                shutter(0.54, 0.7, "metal", "hazard", 10, "light", None)
        box((1.4, 0.3, 0.03), (0, 0.15, 0.84), "rust", (R(-8), 0, 0), bevel=0)
        for x in (-0.68, 0, 0.68):
            beam((x, 0.0, 0.98), (x, 0.28, 0.82), 0.01, "dark", 4)
    for f in ("left", "right"):
        with wall(w - 0.04, d, f, 0.12):
            for x in (-0.35, 0.35):
                hole(0.34, 0.2, x, 0.68, False, rnd)
            streaks(d, 0.9, 8, rnd, "rust")
    with wall(w - 0.04, d, "back", 0.12):
        stencil("07", 0.34, "marking", (0.3, 0.006, 0.45))
        streaks(w, 0.9, 8, rnd, "rust")
    for x, y, t in ((-0.1, 0.72, 0.1), (0.02, 0.7, 0.9)):
        box((0.17, 0.17, 0.15), (x, y, 0.0), "timber", (0, 0, t), bevel=0.005)
    for x in (-0.4, 0.4):
        cyl(0.07, 0.16, (x, 0, h + 0.42), "metal", seg=12, bevel=0.004)
        cyl(0.1, 0.05, (x, 0, h + 0.57), "metal", seg=12, r2=0.03, bevel=0)


def car():
    """Burnt out and left at the kerb."""
    rnd = random.Random(7)
    with scaled(0.62):
        side([(-0.62, 0.1), (0.62, 0.1), (0.63, 0.25), (0.5, 0.34), (-0.56, 0.36), (-0.63, 0.3)], 0.54, (0, 0, 0), "oxide", bevel=0.02)
        side([(-0.42, 0.34), (0.34, 0.34), (0.12, 0.55), (-0.26, 0.55)], 0.44, (0, 0, 0), "oxide", bevel=0.02)
        for s in (-1, 1):
            box((0.012, 0.3, 0.13), (s * 0.222, -0.06, 0.38), "soot", (0, s * -0.16, 0), bevel=0)
            for y in (-0.38, 0.36):
                cyl(0.085, 0.07, (s * 0.25 - 0.035, y, 0.08), "dark", (0, R(90), 0), seg=14, bevel=0.01)
        box((0.36, 0.012, 0.16), (0, 0.235, 0.36), "soot", (R(40), 0, 0), bevel=0)
        for _ in range(8):
            box((rnd.uniform(0.05, 0.14), 0.05, 0.006), (rnd.uniform(-0.4, 0.4), rnd.uniform(-0.8, 0.8), 0.0), rnd.choice(("rust", "dark")), (0, 0, rnd.random() * 3), bevel=0)


def lamp():
    """A street light that no longer works."""
    cyl(0.045, 0.16, (0, 0, -0.03), "dark", seg=10, bevel=0.004)
    beam((0, 0, 0.1), (0, 0, 1.5), 0.016, "metal", 6)
    sweep([(0, 0, 1.45), (0, 0.06, 1.6), (0, 0.3, 1.66)], 0.013, "metal", 6)
    box((0.07, 0.2, 0.035), (0, 0.36, 1.645), "metal", bevel=0.006)
    box((0.05, 0.15, 0.008), (0, 0.36, 1.637), "pane", bevel=0)


# --- ruins ------------------------------------------------------------------------

def cut(bm, co, no):
    """Keep what is behind a plane, and close it there: with the second material, and
    the texture laid on anew."""
    geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
    new = bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-5, plane_co=co, plane_no=no, clear_outer=True)["geom_cut"]
    edges = [e for e in new if isinstance(e, bmesh.types.BMEdge)]
    if edges:
        layer = bm.loops.layers.uv.active
        for f in bmesh.ops.holes_fill(bm, edges=edges, sides=0)["faces"]:
            f.material_index = 1
            f.normal_update()
            n = f.normal
            ax = 2 if abs(n.z) > 0.7 else 0 if abs(n.x) > abs(n.y) else 1
            for l in f.loops:
                c = l.vert.co
                l[layer].uv = ((c.y, c.z), (c.x, c.z), (c.x, c.y))[ax]


def ruined(build, seed, fill="concrete"):
    """What is left of a building: pieces of its outer walls, stepped and broken, and
    inside them and round about a heap of what came down."""
    def out():
        build()
        rnd = random.Random(seed)
        bpy.context.view_layer.update()
        whole = kit.parts[:]
        kit.parts.clear()
        pts = [(ob.matrix_world @ v.co) for ob in whole for v in ob.data.vertices]
        big = [p for p in pts if p.z < 0.5]
        x0, x1 = max(-0.8, min(p.x for p in big)), min(0.8, max(p.x for p in big))
        y0, y1 = max(-0.76, min(p.y for p in big)), min(0.76, max(p.y for p in big))
        tall = sorted(p.z for p in pts)[int(len(pts) * 0.97)]
        # A grid of columns: those at the rim stand higher than the middle.
        n = 5
        xs = [x0 + (x1 - x0) * k for k in (-0.2, 0.15, 0.4, 0.63, 0.85, 1.2)]
        ys = [y0 + (y1 - y0) * k for k in (-0.2, 0.15, 0.4, 0.63, 0.85, 1.2)]
        corner = rnd.randrange(4)
        tops = {}
        for i in range(n):
            for j in range(n):
                rim = i in (0, n - 1) or j in (0, n - 1)
                if not rim:
                    tops[i, j] = 0.16 + rnd.random() * 0.12
                    continue
                near = math.hypot(i - (0, n - 1)[corner % 2], j - (0, n - 1)[corner // 2]) / 5.6
                h = (0.66 - 0.62 * near) * tall + rnd.uniform(-0.22, 0.22)
                tops[i, j] = min(max(h, 0.22 + 0.3 * rnd.random()), 2.0 + rnd.random() * 0.3)
        for ob in whole:
            m = ob.matrix_world.copy()
            me = ob.data
            lo = [min((m @ v.co)[a] for v in me.vertices) for a in range(3)]
            hi = [max((m @ v.co)[a] for v in me.vertices) for a in range(3)]
            bm0 = bmesh.new()
            bm0.from_mesh(me)
            bm0.transform(m)
            parts = bmesh.new()
            for i in range(n):
                for j in range(n):
                    top = tops[i, j]
                    if lo[0] >= xs[i + 1] or hi[0] <= xs[i] or lo[1] >= ys[j + 1] or hi[1] <= ys[j] or lo[2] >= top:
                        continue
                    bm = bm0.copy()
                    tilt = Vector((rnd.uniform(-0.35, 0.35), rnd.uniform(-0.35, 0.35), 1)).normalized()
                    mid = Vector(((xs[i] + xs[i + 1]) / 2, (ys[j] + ys[j + 1]) / 2, top))
                    for co, no in ((Vector((xs[i + 1], 0, 0)), Vector((1, 0, 0))), (Vector((xs[i], 0, 0)), Vector((-1, 0, 0))),
                                   (Vector((0, ys[j + 1], 0)), Vector((0, 1, 0))), (Vector((0, ys[j], 0)), Vector((0, -1, 0))), (mid, tilt)):
                        if bm.faces:
                            cut(bm, co, no)
                    if bm.faces:
                        piece = bpy.data.meshes.new("piece")
                        bm.to_mesh(piece)
                        parts.from_mesh(piece)
                        bpy.data.meshes.remove(piece)
                    bm.free()
            bm0.free()
            if parts.faces:
                parts.to_mesh(me)
                me.materials.append(kit.material("rockface" if fill == "ashlar" else fill))
                me.set_sharp_from_angle(angle=R(35))
                ob.matrix_world = Matrix()
                kit.parts.append(ob)
            else:
                bpy.data.objects.remove(ob)
            parts.free()
        debris(rnd, x0, x1, y0, y1, fill)
    return out


def debris(rnd, x0, x1, y0, y1, fill):
    w, d = x1 - x0, y1 - y0
    bm = bmesh.new()                                                       # the heap inside
    bmesh.ops.create_icosphere(bm, subdivisions=4, radius=1)
    for v in bm.verts:
        k = 1 + 0.35 * noise.noise(v.co * 2.3 + Vector((seedling(rnd), 0, 0))) + 0.16 * noise.noise(v.co * 7)
        v.co = Vector((v.co.x * w * 0.47 * k, v.co.y * d * 0.47 * k, max(v.co.z, -0.3) * 0.44 * k))
    add(bm, "rockface" if fill == "brick" else fill, ((x0 + x1) / 2, (y0 + y1) / 2, 0), smooth=0)
    mats = (fill, fill, "concrete", "soot", "brick" if fill == "brick" else "plaster")
    for _ in range(85):
        a, far = rnd.random() * math.tau, rnd.random() ** 0.6
        x, y = (x0 + x1) / 2 + math.cos(a) * far * w * 0.6, (y0 + y1) / 2 + math.sin(a) * far * d * 0.6
        s = rnd.uniform(0.03, 0.15) * (1.15 - 0.5 * far)
        z = max(0.0, 0.4 * (1 - (far / 0.85) ** 2)) + rnd.uniform(-0.03, 0.04)
        box((s * rnd.uniform(0.8, 1.9), s, s * rnd.uniform(0.35, 0.8)), (x, y, z), rnd.choice(mats), (rnd.uniform(-0.6, 0.6), rnd.uniform(-0.6, 0.6), a), bevel=0)
    for _ in range(9):                                                      # girders and laths
        a = rnd.random() * math.tau
        x, y = (x0 + x1) / 2 + rnd.uniform(-0.3, 0.3) * w, (y0 + y1) / 2 + rnd.uniform(-0.3, 0.3) * d
        l = rnd.uniform(0.25, 0.6)
        beam((x, y, 0.12), (x + math.cos(a) * l * 0.7, y + math.sin(a) * l * 0.7, rnd.uniform(0.3, 0.8)), rnd.uniform(0.01, 0.022), rnd.choice(("rust", "timber", "dark")), 4)


def seedling(rnd):
    return rnd.uniform(0, 50)


MODELS = {"tower": tower, "office": office, "flats": flats, "shop": shop, "factory": works, "depot": depot}
FILL = {"flats": "brick", "shop": "brick", "factory": "brick"}


def models():
    import towns
    out = {"city_" + n: f for n, f in MODELS.items()}
    out.update({f"city_{n}_ruin": ruined(f, i + 1, FILL.get(n, "concrete")) for i, (n, f) in enumerate(MODELS.items())})
    fill = {"alpine": "ashlar", "desert": "adobe", "tundra": "concrete", "moon": "hull"}
    out.update({n + "_ruin": ruined(f, i + 20, fill[n.split("_")[1]]) for i, (n, f) in enumerate(towns.MODELS.items())})
    out.update(city_car=car, city_lamp=lamp)
    return out
