"""The buildings of the towns: where people lived before the war, in the manner of
each landscape. Nobody owns them; infantry takes cover in them.

Each stands on one hex with its door to +Y, in rows with others on both sides and
another at the back: there is room for 1.7 by 1.4. They are built to a scale at
which a storey is about 0.6 high and then enlarged, see `SCALE`. After that a
storey is 0.9 and a door 0.75, for a soldier of 0.7. Foundations go into the ground.
"""
import random

import kit
from details import *
from mathutils import Matrix

SILL = 0.35
FORWARD = FWD


@contextlib.contextmanager
def wall(w, d, face, z=0.0):
    """Work on one wall of a block w wide and d deep: x runs along it, +Y is outwards."""
    turn = {"front": 0, "left": 90, "back": 180, "right": 270}[face]
    far = d / 2 if face in ("front", "back") else w / 2
    a = R(turn)
    with at((-math.sin(a) * far, math.cos(a) * far, z), turn):
        yield


def pane(x, z, w, h, frame, lit=False, shutter=None, sill=None, bars=1):
    """A window in the wall being worked on."""
    box((w + 0.05, 0.03, h + 0.05), (x, 0.004, z - 0.025), frame, bevel=0.005)
    box((w, 0.012, h), (x, 0.018, z), "glass" if lit else "pane", bevel=0)
    for i in range(1, bars + 1):
        box((0.012, 0.012, h), (x - w / 2 + w * i / (bars + 1), 0.024, z), frame, bevel=0)
    if sill:
        box((w + 0.09, 0.07, 0.02), (x, 0.03, z - 0.04), sill, bevel=0.004)
    if shutter:
        for s in (-1, 1):
            box((w * 0.5, 0.018, h + 0.03), (x + s * (w * 0.78 + 0.02), 0.014, z - 0.015), shutter, bevel=0.004)


def door(x, w, h, mat, frame, z=0.0):
    box((w + 0.07, 0.04, h + 0.04), (x, 0.004, z), frame, bevel=0.006)
    box((w, 0.02, h), (x, 0.02, z), mat, bevel=0.004)
    cyl(0.01, 0.02, (x + w * 0.34, 0.03, z + h * 0.45), "brass", FORWARD, seg=8, bevel=0)


def gable(w, d, h, over, z, mat, wall_mat, thick=0.045, snow=0.0):
    """Pitched roof with its ridge along X, and the wall up to it on both sides."""
    poly_yz = [(-d / 2, 0), (d / 2, 0), (0, h)]
    side(poly_yz, w, (0, 0, z), wall_mat, bevel=0.004)
    slope = math.atan2(h, d / 2)
    length = math.hypot(d / 2, h) + over
    for s in (-1, 1):
        with at((0, 0, z + h + 0.012)):
            with at((0, 0, 0), 0 if s > 0 else 180):
                box((w + over * 0.5, length, thick), (0, length / 2 * math.cos(slope), -length / 2 * math.sin(slope) - thick / 2 * math.cos(slope)), mat, (-slope, 0, 0), bevel=0.006)
                if snow:
                    box((w + over * 0.45, length * 0.97, snow), (0, length / 2 * math.cos(slope), -length / 2 * math.sin(slope) + thick * 0.4), "snow", (-slope, 0, 0), bevel=snow * 0.45)
    box((w + over * 0.5, 0.07, 0.04), (0, 0, z + h - 0.005), mat if not snow else "snow", bevel=0.01)


def stack(x, y, z, h, mat, w=0.13, cap="slate"):
    box((w, w, h), (x, y, z), mat, bevel=0.008)
    box((w + 0.05, w + 0.05, 0.03), (x, y, z + h), cap, bevel=0.006)
    cyl(0.03, 0.06, (x, y, z + h + 0.03), "soot", seg=10, bevel=0)


# --- alpine: stone below, plaster and timber above, steep slate roofs ------------

def beams(w, d, z, h, n=4):
    """Timber framing round a storey."""
    for face, l in (("front", w), ("back", w), ("left", d), ("right", d)):
        with wall(w, d, face, z):
            for y in (0.0, h - 0.045):
                box((l + 0.02, 0.03, 0.045), (0, 0.006, y), "timber", bevel=0.004)
            for i in range(n + 1):
                box((0.04, 0.026, h), (-l / 2 + 0.02 + (l - 0.04) * i / n, 0.005, 0), "timber", bevel=0.004)
            for s in (-1, 1):
                a = Vector((s * (l / 2 - 0.03), 0.008, 0.04))
                beam(a, a + Vector((-s * l / n * 0.9, 0, h - 0.08)), 0.017, "timber", 4)


def alpine_house(storeys, w, d, seed):
    rnd = random.Random(seed)
    box((w + 0.04, d + 0.04, 0.6 + SILL), (0, 0, -SILL), "ashlar", bevel=0.012)
    with wall(w + 0.04, d + 0.04, "front"):
        door(-w * 0.22, 0.24, 0.52, "timber", "rockface")
        pane(w * 0.2, 0.2, 0.3, 0.24, "timber", True, "oxide", "ashlar")
        box((0.42, 0.2, 0.05), (-w * 0.22, 0.09, -0.02), "rockface", bevel=0.01)
    for face, l in (("left", d), ("right", d), ("back", w)):
        with wall(w + 0.04, d + 0.04, face):
            for x in (-l * 0.22, l * 0.22):
                pane(x, 0.2, 0.2, 0.22, "timber", rnd.random() < 0.25, "oxide", "ashlar")
    z = 0.6
    for k in range(storeys - 1):
        box((w + 0.1 + 0.05 * k, d + 0.1, 0.58), (0, 0, z), "plaster", bevel=0.008)
        beams(w + 0.1 + 0.05 * k, d + 0.1, z, 0.58)
        for face, l in (("front", w), ("back", w), ("left", d), ("right", d)):
            with wall(w + 0.1 + 0.05 * k, d + 0.1, face, z):
                for x in (-l * 0.27, l * 0.27):
                    pane(x, 0.2, 0.18, 0.24, "timber", rnd.random() < 0.3, None, "timber")
                if face == "front" and k == 0:
                    box((w * 0.8, 0.2, 0.03), (0, 0.1, 0.02), "timber", bevel=0.005)                                 # balcony
                    for i in range(9):
                        box((0.02, 0.015, 0.17), (-w * 0.39 + w * 0.78 * i / 8, 0.19, 0.04), "timber", bevel=0)
                    box((w * 0.82, 0.025, 0.025), (0, 0.19, 0.2), "timber", bevel=0.004)
        z += 0.58
    gable(w + 0.08, d + 0.12, 0.62, 0.17, z, "slate", "timber" if storeys == 1 else "plaster")
    stack(w * 0.28, -d * 0.18, z + 0.15, 0.62, "rockface")
    for i in range(5):                                                                                                # firewood
        cyl(0.042, 0.16, (0.04 + 0.085 * i, d / 2 + 0.02, 0.045), "bark", FORWARD, seg=8, bevel=0)
        if i < 4:
            cyl(0.042, 0.16, (0.0825 + 0.085 * i, d / 2 + 0.02, 0.12), "bark", FORWARD, seg=8, bevel=0)


def alpine_chapel():
    box((0.8, 1.0, 0.85 + SILL), (0, -0.16, -SILL), "ashlar", bevel=0.012)
    with at((0, -0.16, 0), 90):
        gable(1.0, 0.82, 0.55, 0.08, 0.85, "slate", "ashlar")
    for face in ("left", "right"):
        with at((0, -0.16, 0)), wall(0.8, 1.0, face):
            for x in (-0.3, 0.02, 0.34):
                pane(x, 0.28, 0.12, 0.38, "rockface", True, None, "rockface")
                box((0.07, 0.1, 0.6), (x + 0.16, 0.04, 0), "rockface", bevel=0.01)
    box((0.46, 0.46, 1.65 + SILL), (0, 0.45, -SILL), "ashlar", bevel=0.012)                                           # tower
    for z in (0.62, 1.2, 1.6):
        box((0.51, 0.51, 0.045), (0, 0.45, z), "rockface", bevel=0.008)
    with at((0, 0.45, 0)):
        for face in ("front", "left", "right", "back"):
            with wall(0.46, 0.46, face):
                box((0.2, 0.03, 0.24), (0, 0.0, 1.29), "soot", bevel=0.01)
                for i in range(4):
                    box((0.2, 0.03, 0.012), (0, 0.012, 1.31 + i * 0.055), "timber", (R(-30), 0, 0), bevel=0)
        with wall(0.46, 0.46, "front"):
            door(0, 0.24, 0.55, "timber", "rockface")
            cyl(0.08, 0.02, (0, 0.0, 0.94), "glass", FORWARD, seg=16, bevel=0)
            torus(0.085, 0.014, (0, 0.012, 0.94), "rockface", FORWARD, seg=16)
        prism(rect(0.56, 0.56), 0.95, (0, 0, 1.65), "slate", [(x * 0.02, y * 0.02) for x, y in rect(0.56, 0.56)], bevel=0.004)
        cyl(0.01, 0.2, (0, 0, 2.58), "wrought", seg=6, bevel=0)
        ball(0.028, (0, 0, 2.66), "brass", seg=10)


# --- desert: mud brick, flat roofs with parapets, domes, awnings ------------------

def mud(w, d, h, loc, k=0.94):
    """A block of mud brick: walls that lean in, soft edges, a parapet round the roof."""
    x, y, z = loc
    deep = SILL if z == 0 else 0
    taper(w * (1 + 0.02 * bool(deep)), d * (1 + 0.02 * bool(deep)), h + deep, (x, y, z - deep), "adobe", k, bevel=0.03)
    tw, td = w * k, d * k
    for sx, sy, bw, bd in ((0, 1, tw, 0.08), (0, -1, tw, 0.08), (1, 0, 0.08, td), (-1, 0, 0.08, td)):
        box((bw, bd, 0.1), (x + sx * (tw / 2 - 0.04), y + sy * (td / 2 - 0.04), z + h - 0.02), "adobe", bevel=0.025)
    box((tw - 0.1, td - 0.1, 0.01), (x, y, z + h), "sandbag", bevel=0)


def logs(w, n, z):
    """The ends of the roof beams, sticking out of the wall being worked on."""
    for i in range(n):
        cyl(0.022, 0.14, (-w / 2 + w * (i + 0.5) / n, -0.05, z), "bark", FORWARD, seg=8, bevel=0)


def hole(x, z, w, h, lit=False):
    """A small deep window with a lattice."""
    box((w + 0.06, 0.05, 0.03), (x, 0.0, z + h), "timber", bevel=0.004)
    box((w, 0.03, h), (x, -0.004, z), "glass" if lit else "soot", bevel=0)
    for i in range(1, 4):
        box((0.01, 0.012, h), (x - w / 2 + w * i / 4, 0.014, z), "timber", bevel=0)
    box((w, 0.012, 0.01), (x, 0.016, z + h * 0.5), "timber", bevel=0)


def awning(x, w, z, out, mat):
    for s in (-1, 1):
        beam((x + s * w / 2, out, 0), (x + s * w / 2, out, z - 0.1), 0.014, "bark", 6)
    n = 6
    for i in range(n):
        box((w / n, math.hypot(out, 0.12) + 0.03, 0.012), (x - w / 2 + w * (i + 0.5) / n, out / 2, z - 0.06), mat if i % 2 else "sandbag", (R(-math.degrees(math.atan2(0.12, out))), 0, 0), bevel=0)


def jar(x, y, h):
    lathe([(.35 * h, 0), (.5 * h, .3 * h), (.46 * h, .6 * h), (.2 * h, .85 * h), (.26 * h, h)], (x, y, 0), "brick", seg=14)


def desert_house():
    mud(1.15, 1.0, 0.68, (-0.05, -0.08, 0))
    with at((-0.05, -0.08, 0)):
        with wall(1.12, 0.97, "front"):
            door(-0.2, 0.24, 0.51, "timber", "bark")
            hole(0.27, 0.26, 0.18, 0.18, True)
            logs(1.0, 7, 0.62)
            awning(0.0, 0.95, 0.56, 0.36, "banner")
        for f in ("left", "right", "back"):
            with wall(1.12, 0.97, f):
                hole(-0.2, 0.28, 0.13, 0.17)
                hole(0.22, 0.28, 0.13, 0.17, f == "left")
    dome(0.27, 0.24, (0.2, -0.25, 0.68), "adobe", seg=20)
    box((0.3, 0.22, 0.05), (-0.35, -0.2, 0.69), "timber", bevel=0.01)
    jar(0.55, 0.5, 0.2); jar(0.68, 0.36, 0.15); jar(0.42, 0.62, 0.13)


def desert_court():
    """Low rooms round a yard."""
    mud(1.35, 0.55, 0.62, (0, -0.36, 0))
    mud(0.5, 0.72, 0.62, (-0.44, 0.24, 0))
    for x in (-0.36, 0.0, 0.36):
        dome(0.16, 0.13, (x, -0.38, 0.62), "adobe", seg=18)
    with at((0, -0.36, 0)):
        with wall(1.32, 0.53, "front"):
            door(0.2, 0.24, 0.5, "timber", "bark")
            hole(0.5, 0.26, 0.14, 0.18, True)
            logs(1.2, 9, 0.57)
        for f in ("back",):
            with wall(1.32, 0.53, f):
                for x in (-0.42, 0.0, 0.42):
                    hole(x, 0.28, 0.13, 0.17, x == 0)
    with at((-0.44, 0.24, 0)):
        for f in ("left", "front"):
            with wall(0.48, 0.7, f):
                hole(0, 0.28, 0.14, 0.17)
    box((0.9, 0.09, 0.34 + SILL), (0.22, 0.58, -SILL), "adobe", bevel=0.03)
    box((0.09, 0.75, 0.34 + SILL), (0.64, 0.24, -SILL), "adobe", bevel=0.03)
    cyl(0.13, 0.16, (0.22, 0.24, 0), "ashlar", seg=16, bevel=0.012)
    cyl(0.1, 0.012, (0.22, 0.24, 0.155), "glass", seg=16, bevel=0)
    jar(0.45, 0.4, 0.17)


def desert_tall(storeys, seed):
    rnd = random.Random(seed)
    w, d, z = 1.12, 1.02, 0.0
    for k in range(storeys):
        mud(w, d, 0.62, (0, -0.05, z), 0.95)
        with at((0, -0.05, z)):
            for f, l in (("front", w), ("back", w), ("left", d), ("right", d)):
                with wall(w * 0.975, d * 0.975, f):
                    n = 2 if k else 1
                    for i in range(3):
                        if f == "front" and k == 0 and i == 1:
                            door(0, 0.25, 0.5, "timber", "bark")
                        else:
                            hole((i - 1) * l * 0.29, 0.24, 0.13, 0.2, rnd.random() < 0.25)
                    logs(l * 0.85, 6, 0.56)
                    if f == "front" and k == 1:                                                                       # latticed bay
                        box((0.42, 0.18, 0.4), (0, 0.07, 0.12), "timber", bevel=0.01)
                        for i in range(6):
                            box((0.012, 0.012, 0.3), (-0.16 + 0.064 * i, 0.166, 0.17), "bark", bevel=0)
                        box((0.36, 0.01, 0.28), (0, 0.158, 0.18), "glass", bevel=0)
        z += 0.6
        w, d = w * 0.9, d * 0.9
    if storeys == 2:
        mud(0.5, 0.45, 0.4, (0.18, -0.2, z), 0.95)
        beam((-0.35, 0.2, z), (-0.35, 0.2, z + 0.4), 0.012, "bark", 6); beam((0.1, 0.2, z), (0.1, 0.2, z + 0.4), 0.012, "bark", 6)
        box((0.5, 0.34, 0.012), (-0.12, 0.06, z + 0.4), "banner", (R(-4), 0, 0), bevel=0)
    else:                                                                                                             # wind tower
        taper(0.36, 0.36, 0.62, (0, -0.05, z), "adobe", 0.9, bevel=0.02)
        with at((0, -0.05, z)):
            for f in ("front", "back", "left", "right"):
                with wall(0.335, 0.335, f):
                    for x in (-0.08, 0.0, 0.08):
                        box((0.045, 0.03, 0.34), (x, -0.004, 0.2), "soot", bevel=0)
            box((0.4, 0.4, 0.05), (0, 0, 0.62), "adobe", bevel=0.015)


# --- tundra: bright boards and corrugated iron on stilts, blocks of flats, snow ----

def snowcap(w, d, loc, t=0.06):
    box((w, d, t), loc, "snow", bevel=t * 0.45)


def drift(x, y, w, d, h):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=18, v_segments=8, radius=1)
    for v in bm.verts:
        v.co.x *= w * (1 + 0.12 * noise.noise(v.co * 2)); v.co.y *= d; v.co.z = max(v.co.z, -0.3) * h
    add(bm, "snow", (x, y, 0), smooth=80)


def boards(w, d, h, z, mat, step=0.075):
    box((w, d, h), (0, 0, z), mat, bevel=0.006)
    for f, l in (("front", w), ("back", w), ("left", d), ("right", d)):
        with wall(w, d, f, z):
            for i in range(1, int(h / step)):
                box((l, 0.012, 0.008), (0, 0.002, i * step), mat, bevel=0)
            for s in (-1, 1):
                box((0.05, 0.02, h), (s * (l / 2 - 0.02), 0.004, 0), "marking", bevel=0.003)


def tundra_house(mat, seed):
    rnd = random.Random(seed)
    w, d = 1.15, 0.92
    for x in (-0.45, 0.0, 0.45):
        for y in (-0.34, 0.34):
            box((0.09, 0.09, 0.14 + SILL), (x, y, -SILL), "timber", bevel=0.006)
    boards(w, d, 0.58, 0.13, mat)
    with wall(w, d, "front", 0.13):
        door(-0.28, 0.24, 0.5, "timber", "marking")
        pane(0.22, 0.19, 0.3, 0.22, "marking", True, None, "marking", 2)
        for i in range(3):
            box((0.34, 0.11, 0.045), (-0.28, 0.27 - 0.1 * i, -0.13 + 0.045 * i), "timber", bevel=0.004)
    for f in ("left", "right", "back"):
        with wall(w, d, f, 0.13):
            for x in (-0.22, 0.22):
                pane(x, 0.2, 0.17, 0.2, "marking", rnd.random() < 0.4, None, "marking")
    gable(w, d, 0.42, 0.13, 0.71, "corrugated", mat, snow=0.07)
    cyl(0.04, 0.42, (0.32, -0.15, 0.95), "rust", seg=10, bevel=0.004)
    cyl(0.06, 0.03, (0.32, -0.15, 1.38), "rust", seg=10, r2=0.02, bevel=0)
    drift(-0.6, -0.25, 0.26, 0.42, 0.24); drift(0.45, -0.5, 0.42, 0.2, 0.18)


def tundra_flats(storeys, seed):
    """Panel-built flats, taller than anything about."""
    rnd = random.Random(seed)
    w, d, h = 1.3, 0.82, 0.58
    box((w + 0.05, d + 0.05, 0.12 + SILL), (0, 0, -SILL), "concrete", bevel=0.01)
    for k in range(storeys):
        z = 0.12 + h * k
        mat = "paint" if (k + seed) % 2 else "plaster"
        for i in range(3):
            box((w / 3 - 0.012, d, h - 0.012), (-w / 3 + w / 3 * i, 0, z), mat, bevel=0.008)
        for f, xs in (("front", (-0.43, 0.0, 0.43)), ("back", (-0.43, 0.0, 0.43)), ("left", (0.0,)), ("right", (0.0,))):
            with wall(w, d, f, z):
                for x in xs:
                    if f == "front" and k == 0 and x == 0.0:
                        door(0, 0.26, 0.48, "rust", "concrete")
                        box((0.42, 0.26, 0.035), (0, 0.12, 0.51), "concrete", bevel=0.006)
                        snowcap(0.42, 0.26, (0, 0.12, 0.543), 0.045)
                        continue
                    pane(x, 0.19, 0.22, 0.25, "marking", rnd.random() < 0.35)
                    if f == "front" and k and x and rnd.random() < 0.75:                                                # balconies
                        box((0.34, 0.15, 0.025), (x, 0.075, 0.03), "concrete", bevel=0.004)
                        box((0.34, 0.014, 0.13), (x, 0.145, 0.045), rnd.choice(("corrugated", "hazard_red", "paint")), bevel=0.003)
                        snowcap(0.35, 0.04, (x, 0.145, 0.17), 0.025)
    top = 0.12 + h * storeys
    box((w + 0.06, d + 0.06, 0.05), (0, 0, top), "concrete", bevel=0.008)
    snowcap(w, d, (0, 0, top + 0.04), 0.08)
    box((0.3, 0.3, 0.2), (0.3, -0.1, top + 0.06), "concrete", bevel=0.008)
    snowcap(0.32, 0.32, (0.3, -0.1, top + 0.25), 0.06)
    with at((-0.35, 0.0, top + 0.05)):
        cyl(0.008, 0.6, (0, 0, 0), "metal", seg=6, bevel=0)
        for i in range(4):
            box((0.26 - 0.04 * i, 0.008, 0.008), (0, 0, 0.3 + 0.08 * i), "metal", bevel=0)
    trunk([(-w / 2 - 0.05, -0.2, 0.0), (-w / 2 - 0.05, -0.2, top - 0.1)], 0.07, 0.07, "corrugated")
    drift(-0.4, -0.48, 0.45, 0.2, 0.22); drift(0.62, 0.25, 0.18, 0.3, 0.16)


def tundra_store():
    """Half a cylinder of corrugated iron."""
    n = 16
    arc = [(math.cos(math.pi * i / n) * 0.56, math.sin(math.pi * i / n) * 0.66) for i in range(n + 1)]
    side([(-0.56, -SILL)] + [(0.56, -SILL)] + arc, 1.3, (0, 0, 0), "corrugated", bevel=0.004)
    for x in (-0.62, -0.2, 0.2, 0.62):
        side([(p[0] * 1.03, p[1] * 1.03) for p in arc] + [(p[0] * 0.98, p[1] * 0.98) for p in arc[::-1]], 0.04, (x, 0, 0), "rust", bevel=0)
    top = [(math.cos(math.pi * i / n) * 0.6, math.sin(math.pi * i / n) * 0.72) for i in range(4, 13)]
    side(top + [(p[0] * 0.93, p[1] * 0.93) for p in top[::-1]], 1.26, (0, 0, 0), "snow", bevel=0.01)
    for s in (-1, 1):
        with at((s * 0.65, 0, 0), -90 * s):
            door(0, 0.42, 0.42, "hazard_red", "marking")
            pane(0, 0.49, 0.3, 0.08, "marking", True)
    box((0.4, 0.3, 0.6 + SILL), (-0.3, 0.47, -SILL), "corrugated", bevel=0.01)                                        # porch
    snowcap(0.44, 0.36, (-0.3, 0.46, 0.59), 0.07)
    with at((-0.3, 0.62, 0)):
        door(0, 0.27, 0.5, "hazard_red", "marking")
    with at((0, 0.55, 0)):
        cyl(0.12, 0.34, (0.42, 0.08, 0), "rust", seg=16, bevel=0.01); cyl(0.12, 0.34, (0.15, 0.1, 0), "paint", seg=16, bevel=0.01)
        snowcap(0.16, 0.16, (0.42, 0.08, 0.335), 0.03)
    drift(-0.3, -0.62, 0.5, 0.18, 0.26)


# --- moon: pressure domes, tubes and stacked modules, half buried in dust ----------

def hatch(x=0.0, z=0.05):
    box((0.36, 0.09, 0.6), (x, 0.03, z - 0.05), "dark", bevel=0.02)
    box((0.26, 0.03, 0.48), (x, 0.075, z), "hazard", bevel=0.02)
    cyl(0.045, 0.012, (x, 0.09, z + 0.33), "light", FORWARD, seg=12, bevel=0)
    box((0.3, 0.03, 0.025), (x, 0.08, z + 0.51), "light", bevel=0)


def dust(r, h=0.12):
    lathe([(r * 1.16, -0.02), (r * 1.02, h * 0.6), (r * 0.94, h), (r * 0.5, h * 0.9), (0, h * 0.9)], (0, 0, 0), "regolith", seg=26, smooth=80)


def moon_dome():
    cyl(0.62, 0.2 + SILL, (0, 0, -SILL), "hull", seg=24, bevel=0.012)
    dome(0.6, 0.52, (0, 0, 0.2), "hull", seg=28)
    for i in range(8):
        a = R(45 * i + 22)
        pts = [(math.cos(a) * 0.612 * math.cos(t), math.sin(a) * 0.612 * math.cos(t), 0.2 + 0.532 * math.sin(t)) for t in (k * math.pi / 12 for k in range(7))]
        sweep(pts, 0.014, "dark", 6)
    for i in range(8):
        a = 45 * i
        if a == 0:
            continue
        with at((-math.sin(R(a)) * 0.6, math.cos(R(a)) * 0.6, 0.0), a):
            box((0.2, 0.05, 0.13), (0, 0.0, 0.24), "dark", (R(24), 0, 0), bevel=0.015)
            box((0.15, 0.012, 0.09), (0, 0.022, 0.265), "light" if i in (2, 3, 6) else "glass_na", (R(24), 0, 0), bevel=0)
    with at((0, 0.56, 0)):
        box((0.42, 0.34, 0.62), (0, 0.02, 0), "hull", bevel=0.04)
        with at((0, 0.18, 0)):
            hatch()
    cyl(0.16, 0.05, (0, 0, 0.7), "dark", seg=18, bevel=0.01)
    with at((0, 0, 0.75)):
        cyl(0.008, 0.36, (0.05, 0, 0), "metal", seg=6, bevel=0)
        ball(0.022, (0.05, 0, 0.37), "beacon", seg=8)
    dust(0.66)


def moon_tubes():
    """Two pressurised cylinders side by side, under a blanket of dust."""
    for y, l in ((-0.32, 1.3), (0.26, 1.05)):
        cyl(0.29, l, (-l / 2, y, 0.3), "hull", (0, R(90), 0), seg=22, bevel=0.03)
        for x in (-l / 2 + 0.06, -l / 6, l / 6, l / 2 - 0.09):
            cyl(0.305, 0.045, (x, y, 0.3), "dark", (0, R(90), 0), seg=22, bevel=0.006)
        for s in (-1, 1):
            with at((s * (l / 2 + 0.0), y, 0.3), -90 * s):
                cyl(0.12, 0.03, (0, 0.0, 0), "dark", FORWARD, seg=16, bevel=0.006)
                cyl(0.09, 0.012, (0, 0.03, 0), "light" if s > 0 else "glass_na", FORWARD, seg=16, bevel=0)
    with at((0, 0.5, 0)):
        box((0.42, 0.22, 0.62), (0, 0.0, 0), "hull", bevel=0.03)
        with at((0, 0.12, 0)):
            hatch()
    for x in (-0.4, 0.4):
        with at((x, -0.32, 0.58)):
            fan(0.09, "metal")
    with at((0, -0.02, 0.62)):                                                                                        # panels on a frame
        for x in (-0.22, 0.22):
            box((0.4, 0.34, 0.016), (x, 0, 0.08), "solar", (R(18), 0, 0), bevel=0)
            beam((x, 0, -0.1), (x, 0, 0.08), 0.014, "metal", 6)
    box((1.4, 1.2, 0.1 + SILL), (0, -0.05, -SILL - 0.02), "regolith", bevel=0.05)


def moon_stack(storeys, seed):
    """Modules landed on top of each other."""
    rnd = random.Random(seed)
    oct_ = lambda r: [(r * math.cos(R(45 * i + 22.5)), r * math.sin(R(45 * i + 22.5))) for i in range(8)]
    prism(oct_(0.68), 0.1 + SILL, (0, 0, -SILL), "dark", bevel=0.012)
    for k in range(storeys):
        z, r = 0.1 + 0.56 * k, 0.6 - 0.035 * k
        prism(oct_(r * 0.93), 0.06, (0, 0, z), "dark", bevel=0.004)
        prism(oct_(r), 0.46, (0, 0, z + 0.06), "hull" if k % 2 == 0 else "facade", bevel=0.02)
        prism(oct_(r * 1.03), 0.035, (0, 0, z + 0.44), "hazard" if k == 0 else "metal", bevel=0.005)
        flat = r * math.cos(R(22.5))
        for i in range(8):
            a = 45 * i
            with at((-math.sin(R(a)) * flat, math.cos(R(a)) * flat, z), a):
                if k == 0 and i == 0:
                    hatch()
                elif rnd.random() < 0.75:
                    box((0.26, 0.03, 0.17), (0, 0.004, 0.19), "dark", bevel=0.015)
                    box((0.2, 0.012, 0.11), (0, 0.018, 0.22), "light" if rnd.random() < 0.45 else "glass_na", bevel=0)
                else:
                    with at((0, 0, 0.14)):
                        louvre(0.24, 0.22, 5)
    top = 0.1 + 0.56 * storeys
    prism(oct_(0.4), 0.09, (0, 0, top - 0.02), "dark", bevel=0.01)
    with at((0.1, -0.05, top + 0.07)):
        cyl(0.02, 0.2, (0, 0, 0), "metal", seg=8, bevel=0)
        lathe([(.0, .0), (.09, .02), (.17, .07), (.2, .12), (.19, .12), (.09, .035), (0, .02)], (0, 0, 0.2), "hull", (R(-35), R(20), 0), seg=20)
    cyl(0.008, 0.55, (-0.22, 0.1, top), "metal", seg=6, bevel=0)
    ball(0.022, (-0.22, 0.1, top + 0.56), "beacon", seg=8)
    pipe([(-0.62, -0.2, 0.0), (-0.62, -0.2, 0.75), (-0.45, -0.15, 0.75)], 0.03, "metal", 8)
    dust(0.7, 0.1)


# Across, along and up.
SCALE = {"alpine": (1.34, 1.34, 1.5), "desert": (1.34, 1.36, 1.5), "tundra": (1.3, 1.36, 1.5), "moon": (1.26, 1.26, 1.4)}
SCALE_OF = {"alpine_c": (1.5, 1.2, 1.35), "tundra_d": (1.2, 1.36, 1.5)}


def enlarged(name, build):
    def out():
        build()
        big = Matrix.Diagonal((*SCALE_OF.get(name, SCALE[name[:-2]]), 1))
        for ob in kit.parts:
            ob.data.transform(big @ ob.matrix_world)
            ob.matrix_world = Matrix()
    return out


# Two low ones and two tall ones each: see `houses` in src/towns.rs.
MODELS = {
    "alpine_a": lambda: alpine_house(1, 1.12, 0.92, 1), "alpine_b": lambda: alpine_house(2, 1.0, 0.86, 2),
    "alpine_c": alpine_chapel, "alpine_d": lambda: alpine_house(3, 0.98, 0.9, 4),
    "desert_a": desert_house, "desert_b": desert_court, "desert_c": lambda: desert_tall(2, 3), "desert_d": lambda: desert_tall(3, 4),
    "tundra_a": lambda: tundra_house("hazard_red", 1), "tundra_b": tundra_store, "tundra_c": lambda: tundra_house("paint", 5), "tundra_d": lambda: tundra_flats(3, 2),
    "moon_a": moon_dome, "moon_b": moon_tubes, "moon_c": lambda: moon_stack(2, 3), "moon_d": lambda: moon_stack(3, 6),
}
MODELS = {"town_" + n: enlarged(n, f) for n, f in MODELS.items()}
