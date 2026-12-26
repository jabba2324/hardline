"""Shapes, export, scenery and the first, faction-less set of models.

The two factions are built from these parts in alliance.py and federation.py. The
faction-less buildings and vehicles are not in the game any more but can still be
exported by name; see make_models.py.

Each model is a glTF binary with one primitive per surface material, tiling UVs
(one repeat per world unit) and ambient occlusion in the vertex colours. The
game matches the material names (see `surface` in src/assets.rs) to its own.

Conventions: +Z up, +Y is the front (Bevy's forward), origin at ground level in
the middle of the footprint, one unit = one hex circumradius (about 7 metres).
"""
import contextlib
import math
import os
import random
import sys
import time

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector, noise

OUT = os.path.join(os.getcwd(), "assets", "models")
R = math.radians
CARDS = {"needles", "leaves"}      # foliage: own UVs and normals, no AO bake
parts = []


remap = {}      # material name -> the one to use instead, to dress a shape differently


def material(name):
    name = remap.get(name, name)
    return bpy.data.materials.get(name) or bpy.data.materials.new(name)


frames = [Matrix()]      # where parts are being placed, innermost last


@contextlib.contextmanager
def at(loc=(0, 0, 0), turn=0.0, tilt=0.0, lean=0.0):
    """Everything made inside is placed relative to `loc`, turned (degrees) about Z,
    then tilted about X and leant about Y."""
    frames.append(frames[-1] @ Matrix.LocRotScale(Vector(loc), Euler((R(tilt), R(lean), R(turn))), None))
    try:
        yield
    finally:
        frames.pop()


def add(bm, mat, loc=(0, 0, 0), rot=(0, 0, 0), bevel=0.0, smooth=35, uv=1.0):
    """Finish a part: bevel, box-project UVs in its own space, then place it.
    Bevels are marked, so that they can be worn; see `finish`."""
    if bevel:
        worn = bm.faces.layers.int.new("worn")
        edges = [e for e in bm.edges if e.is_manifold and e.calc_face_angle(0) > R(30)]
        made = bmesh.ops.bevel(bm, geom=edges, offset=bevel, segments=2 if bevel > 0.018 else 1, profile=0.7, affect="EDGES", clamp_overlap=True)
        for f in made["faces"]:
            f[worn] = 1
    bm.normal_update()
    layer = bm.loops.layers.uv.get("UVMap") or bm.loops.layers.uv.new("UVMap")
    if uv:
        off = random.random()
        for f in bm.faces:
            n = f.normal
            ax = 2 if abs(n.z) > 0.85 else 0 if abs(n.x) > abs(n.y) else 1
            for l in f.loops:
                c = l.vert.co
                u, v = ((c.y, c.z), (c.x, c.z), (c.x, c.y))[ax]
                if ax < 2 and abs(n.z) > 0.05:             # keep courses even up a slope
                    v /= math.sqrt(1 - n.z * n.z)
                l[layer].uv = (u * uv + off, v * uv + off)
    me = bpy.data.meshes.new("part")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(material(mat))
    ob = bpy.data.objects.new("part", me)
    ob.matrix_world = frames[-1] @ Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    bpy.context.scene.collection.objects.link(ob)
    for p in me.polygons:
        p.use_smooth = True
    me.set_sharp_from_angle(angle=R(smooth))
    parts.append(ob)
    return ob


def box(size, loc, mat, rot=(0, 0, 0), bevel=0.012, **k):
    """Box standing on loc.z."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    bmesh.ops.scale(bm, vec=size, verts=bm.verts)
    bmesh.ops.translate(bm, vec=(0, 0, size[2] / 2), verts=bm.verts)
    return add(bm, mat, loc, rot, min(bevel, min(size) * 0.3), **k)


def cyl(r, h, loc, mat, rot=(0, 0, 0), r2=None, seg=24, bevel=0.01, **k):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=seg, radius1=r, radius2=r if r2 is None else r2, depth=h)
    bmesh.ops.translate(bm, vec=(0, 0, h / 2), verts=bm.verts)
    return add(bm, mat, loc, rot, min(bevel, r * 0.25, h * 0.25), **k)


def dome(r, h, loc, mat, seg=24, **k):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=12, radius=r)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.co.z < -1e-4], context="VERTS")
    bmesh.ops.scale(bm, vec=(1, 1, h / r), verts=bm.verts)
    return add(bm, mat, loc, **k)


def poly(points, depth, loc, mat, rot=(0, 0, 0), bevel=0.01):
    """Extrude an XZ outline along Y, centred."""
    bm = bmesh.new()
    f = bm.faces.new([bm.verts.new((x, -depth / 2, z)) for x, z in points])
    ext = bmesh.ops.extrude_face_region(bm, geom=[f])
    bmesh.ops.translate(bm, vec=(0, depth, 0), verts=[v for v in ext["geom"] if isinstance(v, bmesh.types.BMVert)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, loc, rot, bevel)


def beam(a, b, r, mat, seg=6):
    a, b = Vector(a), Vector(b)
    d = b - a
    return cyl(r, d.length, a, mat, d.to_track_quat("Z", "Y").to_euler(), seg=seg, bevel=0)


def sweep(pts, r, mat, seg=8):
    """A round section carried along a line of points."""
    pts = [Vector(p) for p in pts]
    bm = bmesh.new()
    rows, side_ = [], None
    for i, p in enumerate(pts):
        d = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        side_ = d.orthogonal().normalized() if side_ is None else (side_ - d * side_.dot(d)).normalized()
        up = d.cross(side_)
        rows.append([bm.verts.new(p + (side_ * math.cos(math.tau * k / seg) + up * math.sin(math.tau * k / seg)) * r) for k in range(seg)])
    for a, b in zip(rows, rows[1:]):
        for k in range(seg):
            bm.faces.new((a[k], a[(k + 1) % seg], b[(k + 1) % seg], b[k]))
    bm.faces.new(rows[0][::-1])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, smooth=50)


def cable(a, b, r=0.006, sag=0.08, mat="rubber", n=7):
    a, b = Vector(a), Vector(b)
    sweep([a.lerp(b, k / n) - Vector((0, 0, sag * 4 * (k / n) * (1 - k / n))) for k in range(n + 1)], r, mat, 5)


def pipe(pts, r, mat="metal", seg=12):
    """Pipework: straight runs, rounded bends and a flange along each long run."""
    pts = [Vector(p) for p in pts]
    path = [pts[0]]
    for a, p, b in zip(pts, pts[1:], pts[2:]):
        u, v = a - p, b - p
        k = min(r * 2.6, u.length * 0.45, v.length * 0.45)
        u, v = p + u.normalized() * k, p + v.normalized() * k
        path += [u.lerp(p, t).lerp(p.lerp(v, t), t) for t in (0, .25, .5, .75, 1)]
    sweep(path + [pts[-1]], r, mat, seg)
    for a, b in zip(pts, pts[1:]):   # flanges
        d = (Vector(b) - Vector(a))
        if d.length > 0.25:
            q = d.to_track_quat("Z", "Y").to_euler()
            cyl(r * 1.35, 0.025, Vector(a) + d * 0.5, mat, q, seg=seg, bevel=0)


def lattice(a, b, w, mat="dark", bays=6, r=0.012):
    """Square truss tower or boom from a to b."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    s = d.cross(Vector((0.02, 1, 0.01))).normalized() * w / 2
    t = d.cross(s).normalized() * w / 2
    ring = lambda k: [a.lerp(b, k) + o for o in (s + t, s - t, -s - t, -s + t)]
    lo, hi = ring(0), ring(1)
    for p, q in zip(lo, hi):
        beam(p, q, r, mat, 5)
    for i in range(bays):
        p, q = ring(i / bays), ring((i + 1) / bays)
        for j in range(4):
            beam(p[j], q[(j + 1) % 4], r * 0.6, mat, 4)
            beam(q[j], q[(j + 1) % 4], r * 0.6, mat, 4)


def pad(radius):
    """Concrete slab, sunk so it covers uneven ground. See the grid notes in hex.rs."""
    turn = 0 if radius > 1 else 30
    cyl(radius, 0.42, (0, 0, -0.36), "concrete", (0, 0, R(turn)), seg=6, bevel=0.02)


def windows(size, loc, rot=(0, 0, 0), n=5):
    """A strip of framed windows: size = (width, height), facing local +Y."""
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    w, h = size
    box((w, 0.02, h), loc, "glass", rot, bevel=0)
    for i in range(n + 1):
        box((0.018, 0.04, h), m @ Vector((-w / 2 + w * i / n, 0, 0)), "dark", rot, bevel=0)
    for z in (0, h):
        box((w + 0.02, 0.045, 0.02), m @ Vector((0, 0, z - 0.01)), "dark", rot, bevel=0)


def roof_clutter(w, d, z, n, seed, at=(0, 0)):
    rng = random.Random(seed)
    for _ in range(n):
        x, y = at[0] + rng.uniform(-w, w) / 2, at[1] + rng.uniform(-d, d) / 2
        if rng.random() < 0.6:
            s = rng.uniform(0.09, 0.2)
            box((s, s * rng.uniform(0.7, 1.4), s * 0.6), (x, y, z), rng.choice(("hull", "metal")))
            cyl(s * 0.32, 0.015, (x, y, z + s * 0.6), "dark", seg=14, bevel=0)
        else:
            cyl(0.025, rng.uniform(0.08, 0.2), (x, y, z), "metal", seg=8)


def container(loc, mat, turn=0.0, stack=1):
    for i in range(stack):
        x, y, z = loc
        z += i * 0.36
        rot = (0, 0, turn + i * 0.03)
        box((0.34, 0.85, 0.35), (x, y, z), mat, rot)
        m = Matrix.LocRotScale(Vector((x, y, z)), Euler(rot), None)
        for k in range(12):
            for sx in (-1, 1):
                box((0.014, 0.03, 0.29), m @ Vector((sx * 0.172, -0.38 + k * 0.069, 0.03)), mat, rot, bevel=0)


def railing(pts, z, h=0.12, mat="hazard"):
    for a, b in zip(pts, pts[1:]):
        beam((*a, z + h), (*b, z + h), 0.006, mat, 4)
        beam((*a, z + h * 0.52), (*b, z + h * 0.52), 0.004, mat, 4)
        n = max(1, int((Vector(b) - Vector(a)).length / 0.18))
        for i in range(n + 1):
            p = Vector(a).lerp(Vector(b), i / n)
            beam((p.x, p.y, z), (p.x, p.y, z + h), 0.005, mat, 4)


def flood(x, y, h=0.9):
    beam((x, y, 0), (x, y, h), 0.014, "metal", 6)
    box((0.16, 0.05, 0.06), (x, y, h), "dark")
    box((0.13, 0.012, 0.04), (x, y + 0.03, h + 0.01), "light", bevel=0)


def rivets(a, b, n, r=0.009, mat="iron"):
    """A row of rivet heads from a to b."""
    a, b = Vector(a), Vector(b)
    bm = bmesh.new()
    for i in range(n):
        p = a.lerp(b, i / max(1, n - 1))
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=r, matrix=Matrix.Translation(p))
    add(bm, mat)


def ball(r, loc, mat, seg=20, scale=(1, 1, 1), **k):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=seg // 2 + 2, radius=r)
    bmesh.ops.scale(bm, vec=scale, verts=bm.verts)
    return add(bm, mat, loc, **k)


def torus(r, t, loc, mat, rot=(0, 0, 0), seg=32, arc=1.0):
    """Ring of radius r and thickness t round local Z, or part of one."""
    bm = bmesh.new()
    n = max(3, round(seg * arc))
    rows = []
    for i in range(n + (arc < 1)):
        a = math.tau * arc * i / n
        c = Vector((math.cos(a), math.sin(a), 0))
        rows.append([bm.verts.new(c * (r + t * math.cos(b)) + Vector((0, 0, t * math.sin(b)))) for b in (math.tau * k / 8 for k in range(8))])
    for i in range(len(rows) if arc >= 1 else len(rows) - 1):
        p, q = rows[i], rows[(i + 1) % len(rows)]
        for k in range(8):
            bm.faces.new((p[k], q[k], q[(k + 1) % 8], p[(k + 1) % 8]))
    if arc < 1:
        bm.faces.new(rows[0][::-1])
        bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, loc, rot, smooth=60)


def lathe(profile, loc, mat, rot=(0, 0, 0), seg=32, smooth=40):
    """Spin (radius, z) points round local Z; closed at both ends."""
    bm = bmesh.new()
    rows = [[bm.verts.new((max(r, 1e-4) * math.cos(math.tau * k / seg), max(r, 1e-4) * math.sin(math.tau * k / seg), z)) for k in range(seg)] for r, z in profile]
    for a, b in zip(rows, rows[1:]):
        for k in range(seg):
            bm.faces.new((a[k], a[(k + 1) % seg], b[(k + 1) % seg], b[k]))
    bm.faces.new(rows[0][::-1])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, loc, rot, smooth=smooth)


# --- unit ------------------------------------------------------------------------

def mcv():
    box((0.34, 1.75, 0.1), (0, 0, 0.17), "dark")
    for y in (-0.68, -0.4, 0.3, 0.62):
        beam((-0.28, y, 0.15), (0.28, y, 0.15), 0.028, "dark", 8)
        for s in (-1, 1):
            cyl(0.15, 0.12, (s * 0.24 + (0 if s > 0 else 0), y, 0.15), "rubber", (0, R(90 * s), 0), seg=28, bevel=0.022)
            cyl(0.085, 0.13, (s * 0.24, y, 0.15), "metal", (0, R(90 * s), 0), seg=16)
            cyl(0.035, 0.145, (s * 0.24, y, 0.15), "dark", (0, R(90 * s), 0), seg=10)
    for s in (-1, 1):       # mudguards, tanks, steps
        for y in (-0.54, 0.46):
            box((0.16, 0.62, 0.02), (s * 0.3, y, 0.325), "dark")
        cyl(0.075, 0.36, (s * 0.27, -0.23, 0.2), "metal", (R(90), 0, 0), seg=18)
        box((0.12, 0.2, 0.12), (s * 0.29, 0.02, 0.14), "hazard" if s > 0 else "dark")
    # cab
    poly([(-.36, 0), (.36, 0), (.36, .24), (.3, .46), (-.3, .46), (-.36, .24)], 0.42, (0, 0.72, 0.27), "paint", bevel=0.022)
    box((0.58, 0.02, 0.17), (0, 0.925, 0.5), "glass", (R(9), 0, 0), bevel=0)
    for s in (-1, 1):
        box((0.02, 0.24, 0.14), (s * 0.335, 0.74, 0.52), "glass", (0, R(-14 * s), 0), bevel=0)
        box((0.02, 0.05, 0.12), (s * 0.41, 0.93, 0.5), "dark")
        box((0.09, 0.03, 0.05), (s * 0.25, 0.94, 0.33), "light", bevel=0.005)
        cyl(0.028, 0.42, (s * 0.3, 0.45, 0.4), "metal", seg=10)
    box((0.4, 0.03, 0.1), (0, 0.94, 0.32), "dark")
    box((0.76, 0.07, 0.09), (0, 0.97, 0.18), "hazard")
    box((0.3, 0.16, 0.05), (0, 0.7, 0.73), "dark")
    for x in (-0.1, 0, 0.1):
        cyl(0.02, 0.02, (x, 0.79, 0.76), "light", (R(-90), 0, 0), seg=8, bevel=0)
    # folded command module
    poly([(-.38, 0), (.38, 0), (.38, .32), (.3, .46), (-.3, .46), (-.38, .32)], 1.25, (0, -0.25, 0.32), "hull", bevel=0.018)
    for y in (-0.72, -0.4, -0.08, 0.24):
        box((0.78, 0.035, 0.3), (0, y, 0.33), "paint")
        box((0.63, 0.035, 0.02), (0, y, 0.78), "paint")
    for s in (-1, 1):
        beam((s * 0.4, -0.75, 0.38), (s * 0.4, -0.2, 0.62), 0.02, "metal", 10)
        beam((s * 0.4, -0.75, 0.38), (s * 0.4, -0.45, 0.51), 0.032, "hazard", 10)
        for y in (-0.56, 0.08):
            box((0.02, 0.2, 0.13), (s * 0.385, y, 0.42), "dark")
    dish(0.2, (0.1, -0.55, 0.82), (R(-20), 0, 0.5))
    roof_clutter(0.4, 0.4, 0.78, 4, 3, (0, 0.02))
    beam((-0.24, -0.78, 0.76), (-0.24, -0.78, 1.25), 0.006, "dark", 5)
    lattice((0.22, -0.8, 0.8), (0.22, 0.28, 0.83), 0.07, "hazard", 9, 0.008)


def dish(r, loc, rot):
    bm = bmesh.new()
    rings = []
    for i in range(7):
        a = i / 6
        rings.append([bm.verts.new((math.cos(t) * r * a, math.sin(t) * r * a, r * 0.42 * a * a)) for t in [k * math.tau / 24 for k in range(24)]] if i else [bm.verts.new((0, 0, 0))])
    for i in range(1, 7):
        for k in range(24):
            n = (k + 1) % 24
            bm.faces.new((rings[0][0], rings[1][k], rings[1][n]) if i == 1 else (rings[i - 1][k], rings[i][k], rings[i][n], rings[i - 1][n]))
    ext = bmesh.ops.extrude_face_region(bm, geom=bm.faces[:])
    bmesh.ops.translate(bm, vec=(0, 0, -r * 0.05), verts=[v for v in ext["geom"] if isinstance(v, bmesh.types.BMVert)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, "hull", loc, rot)
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    tip = m @ Vector((0, 0, r * 0.85))
    for k in range(3):
        a = k * math.tau / 3
        beam(m @ Vector((math.cos(a) * r * 0.9, math.sin(a) * r * 0.9, r * 0.34)), tip, 0.006, "dark", 4)
    cyl(0.025, 0.05, tip, "dark", rot, seg=8)
    beam(loc, (loc[0], loc[1], loc[2] - 0.12), 0.03, "metal", 8)


# --- buildings ---------------------------------------------------------------------

def hq():
    pad(2.3)
    # operations block
    box((2.3, 1.35, 0.62), (0.1, -0.35, 0.05), "concrete", bevel=0.03)
    box((2.36, 1.41, 0.06), (0.1, -0.35, 0.66), "hull")
    box((1.5, 0.95, 0.44), (-0.15, -0.42, 0.72), "hull", bevel=0.025)
    box((1.56, 1.01, 0.05), (-0.15, -0.42, 1.15), "dark")
    box((2.32, 0.05, 0.09), (0.1, 0.33, 0.52), "paint")
    windows((1.25, 0.2), (-0.35, 0.335, 0.25), n=9)
    windows((1.35, 0.2), (-0.15, 0.065, 0.85), n=9)
    windows((0.8, 0.18), (-0.91, -0.42, 0.86), (0, 0, R(90)), 6)
    windows((1.1, 0.18), (1.26, -0.35, 0.28), (0, 0, R(-90)), 7)
    for x in (0.55, 0.95):           # garage doors
        box((0.34, 0.03, 0.38), (x, 0.33, 0.06), "dark")
        for i in range(6):
            box((0.32, 0.045, 0.012), (x, 0.33, 0.1 + i * 0.058), "metal", bevel=0)
    # control tower
    box((0.46, 0.46, 1.5), (0.92, -0.62, 0.05), "concrete", bevel=0.025)
    for i in range(4):
        box((0.48, 0.48, 0.02), (0.92, -0.62, 0.35 + i * 0.3), "dark", bevel=0)
    cyl(0.36, 0.08, (0.92, -0.62, 1.54), "hull", (0, 0, R(22.5)), seg=8)
    cyl(0.3, 0.24, (0.92, -0.62, 1.62), "glass", (0, 0, R(22.5)), r2=0.35, seg=8, bevel=0, smooth=10)
    for k in range(8):
        a = R(45 * k + 22.5)
        c, s = math.cos(a), math.sin(a)
        beam((0.92 + c * 0.3, -0.62 + s * 0.3, 1.62), (0.92 + c * 0.35, -0.62 + s * 0.35, 1.86), 0.012, "dark", 5)
    cyl(0.4, 0.06, (0.92, -0.62, 1.86), "paint", (0, 0, R(22.5)), seg=8)
    railing([(0.92 + 0.35 * math.cos(R(45 * k + 22.5)), -0.62 + 0.35 * math.sin(R(45 * k + 22.5))) for k in range(9)], 1.92, 0.08)
    lattice((0.92, -0.62, 1.92), (0.92, -0.62, 2.75), 0.09, "hazard", 9, 0.008)
    cyl(0.015, 0.05, (0.92, -0.62, 2.75), "beacon", seg=8, bevel=0)
    dish(0.42, (-0.6, -0.55, 1.36), (R(38), 0, R(25)))
    dish(0.2, (0.1, -0.7, 1.32), (R(48), 0, R(-40)))
    roof_clutter(1.2, 0.35, 1.2, 7, 11, (-0.15, -0.2))
    roof_clutter(0.35, 1.0, 0.72, 5, 12, (0.42 + 0.3, 0.1))
    # landing pad
    cyl(0.6, 0.03, (-0.95, 1.08, 0.05), "dark", seg=48)
    cyl(0.56, 0.034, (-0.95, 1.08, 0.05), "marking", seg=48, bevel=0)
    cyl(0.52, 0.037, (-0.95, 1.08, 0.05), "dark", seg=48, bevel=0)
    for x, w, d in ((-0.13, 0.05, 0.44), (0.13, 0.05, 0.44), (0, 0.26, 0.05)):
        box((w, d, 0.01), (-0.95 + x, 1.08, 0.082), "marking", bevel=0)
    for k in range(12):
        a = k * math.tau / 12
        cyl(0.014, 0.03, (-0.95 + math.cos(a) * 0.58, 1.08 + math.sin(a) * 0.58, 0.07), "beacon", seg=6, bevel=0)
    # yard: generator, tanks, stores
    box((0.62, 0.34, 0.34), (-1.35, -0.75, 0.05), "paint", (0, 0, R(90)))
    for y in (-0.95, -0.55):
        cyl(0.035, 0.2, (-1.35, y, 0.39), "metal", seg=10)
    pipe([(-1.35, -0.4, 0.2), (-1.35, -0.1, 0.2), (-1.0, -0.1, 0.2)], 0.035)
    for x in (-0.55, -0.15):
        cyl(0.17, 0.42, (x, -1.42, 0.05), "metal", seg=24)
        dome(0.17, 0.06, (x, -1.42, 0.47), "metal")
    pipe([(-0.35, -1.42, 0.16), (-0.35, -1.0, 0.16)], 0.03)
    container((0.85, 1.05, 0.05), "paint", R(8), 2)
    container((1.28, 0.98, 0.05), "rust", R(-4))
    box((0.3, 0.3, 0.22), (0.3, 1.45, 0.05), "hazard", (0, 0, 0.4))
    flood(-1.65, 0.45); flood(1.55, 0.35); flood(0.2, -1.75)


def solar():
    pad(0.86)
    for y in (-0.38, 0.12):
        for x in (-0.43, 0.0, 0.43):
            if abs(x) > 0.4 and y < -0.3:
                x *= 0.94
            tilt = R(-28)
            beam((x, y, 0), (x, y, 0.27), 0.022, "metal", 8)
            beam((x - 0.17, y, 0.27), (x + 0.17, y, 0.27), 0.012, "metal", 6)
            c = Vector((x, y, 0.28))
            box((0.395, 0.46, 0.02), c, "metal", (tilt, 0, 0), bevel=0.004)
            m = Matrix.LocRotScale(c, Euler((tilt, 0, 0)), None)
            box((0.375, 0.44, 0.008), m @ Vector((0, 0, 0.017)), "solar", (tilt, 0, 0), bevel=0, uv=2.0)
    box((0.26, 0.14, 0.26), (0.18, 0.56, 0.05), "hull")
    box((0.22, 0.02, 0.18), (0.18, 0.63, 0.09), "dark")
    box((0.12, 0.12, 0.18), (-0.12, 0.56, 0.05), "paint")
    pipe([(-0.12, 0.5, 0.075), (-0.12, 0.3, 0.075), (-0.43, 0.3, 0.075)], 0.012, "rubber", 6)


def battery():
    pad(0.86)
    for i, x in enumerate((-0.4, 0.0, 0.4)):
        box((0.3, 0.92, 0.46), (x, -0.08, 0.09), "hull", bevel=0.015)
        box((0.32, 0.94, 0.05), (x, -0.08, 0.05), "dark")
        box((0.302, 0.12, 0.462), (x, 0.26, 0.09), "paint", bevel=0.015)
        for k in range(5):
            y = -0.44 + k * 0.145
            for s in (-1, 1):
                box((0.012, 0.115, 0.32), (x + s * 0.15, y, 0.16), "hull", bevel=0.003)
                for j in range(4):
                    box((0.018, 0.09, 0.008), (x + s * 0.151, y, 0.33 + j * 0.03), "dark", bevel=0)
            cyl(0.052, 0.018, (x, y, 0.55), "dark", seg=18, bevel=0)
            cyl(0.02, 0.026, (x, y, 0.55), "metal", seg=8, bevel=0)
        box((0.05, 0.012, 0.03), (x, 0.385, 0.42), "beacon_ok", bevel=0)
    box((0.42, 0.18, 0.24), (0.0, 0.56, 0.05), "metal")      # transformer
    for k in range(6):
        box((0.012, 0.23, 0.2), (-0.17 + k * 0.068, 0.56, 0.06), "metal", bevel=0)
    for x in (-0.12, 0, 0.12):
        cyl(0.018, 0.11, (x, 0.56, 0.29), "concrete", seg=10)
        cyl(0.028, 0.012, (x, 0.56, 0.33), "concrete", seg=10, bevel=0)
        pipe([(x, 0.56, 0.4), (x * 3.3, 0.36, 0.5)], 0.008, "rubber", 5)


def pump():
    pad(0.86)
    box((0.62, 0.44, 0.42), (-0.22, -0.3, 0.05), "concrete", bevel=0.02)
    poly([(-.35, 0), (.35, 0), (0, .16)], 0.52, (-0.22, -0.3, 0.47), "paint")
    windows((0.32, 0.12), (-0.22, -0.075, 0.25), n=3)
    box((0.14, 0.02, 0.27), (-0.44, -0.075, 0.06), "dark")
    cyl(0.24, 0.6, (0.43, -0.28, 0.05), "hull", seg=32)       # pressure tank
    dome(0.24, 0.08, (0.43, -0.28, 0.65), "hull", 32)
    for z in (0.2, 0.42):
        cyl(0.246, 0.025, (0.43, -0.28, z), "metal", seg=32, bevel=0)
    for x in (-0.28, 0.08):                                      # intake pumps and mains
        box((0.22, 0.2, 0.05), (x, 0.2, 0.05), "dark")
        cyl(0.08, 0.2, (x, 0.2, 0.1), "paint", seg=20)
        cyl(0.055, 0.12, (x, 0.2, 0.3), "dark", seg=16)
        for k in range(8):
            a = k * math.tau / 8
            box((0.008, 0.03, 0.14), (x + math.cos(a) * 0.085, 0.2 + math.sin(a) * 0.085, 0.12), "paint", (0, 0, a + R(90)), bevel=0)
        pipe([(x, 0.22, 0.16), (x, 0.92, 0.16), (x, 1.5, -0.5)], 0.06)
        pipe([(x, 0.16, 0.24), (x, -0.02, 0.24)], 0.04)
        cyl(0.05, 0.012, (x, 0.55, 0.26), "hazard", seg=14, bevel=0)
        beam((x, 0.55, 0.2), (x, 0.55, 0.27), 0.01, "metal", 6)
    pipe([(0.08, 0.05, 0.3), (0.43, 0.05, 0.3), (0.43, -0.1, 0.3)], 0.045)
    railing([(-0.5, 0.42), (0.35, 0.42), (0.35, 0.62), (-0.5, 0.62)], 0.05, 0.13)


def ore_pile(r, h, loc, seed):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=26, radius1=r, radius2=r * 0.12, depth=h)
    bmesh.ops.translate(bm, vec=(0, 0, h / 2), verts=bm.verts)
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=4, use_grid_fill=True)
    for v in bm.verts:
        n = noise.noise(v.co * 7 + Vector((seed, 0, 0))) * 0.5 + noise.noise(v.co * 19 + Vector((seed, 5, 0))) * 0.35
        v.co += Vector((v.co.x, v.co.y, h * 0.4)).normalized() * n * r * 0.22
        v.co.z = max(v.co.z, -0.02)
    add(bm, "ore", loc, uv=1.4, smooth=50)


def mine():
    pad(0.86)
    # headframe over the shaft
    box((0.5, 0.5, 0.1), (0.12, -0.12, 0.05), "concrete")
    cyl(0.17, 0.02, (0.12, -0.12, 0.15), "rubber", seg=24, bevel=0)
    top = 1.42
    for sx in (-1, 1):
        for sy in (-1, 1):
            beam((0.12 + sx * 0.2, -0.12 + sy * 0.2, 0.1), (0.12 + sx * 0.09, -0.12 + sy * 0.09, top), 0.02, "paint", 8)
    for i in range(6):
        k0, k1 = i / 6, (i + 1) / 6
        z0, z1 = 0.1 + (top - 0.1) * k0, 0.1 + (top - 0.1) * k1
        w0, w1 = 0.2 - 0.11 * k0, 0.2 - 0.11 * k1
        c = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        for j in range(4):
            a, b = c[j], c[(j + 1) % 4]
            beam((0.12 + a[0] * w0, -0.12 + a[1] * w0, z0), (0.12 + b[0] * w1, -0.12 + b[1] * w1, z1), 0.009, "paint", 5)
            beam((0.12 + a[0] * w1, -0.12 + a[1] * w1, z1), (0.12 + b[0] * w1, -0.12 + b[1] * w1, z1), 0.009, "paint", 5)
    box((0.34, 0.3, 0.035), (0.12, -0.12, top), "dark")
    railing([(-0.04, -0.26), (0.28, -0.26), (0.28, 0.02), (-0.04, 0.02), (-0.04, -0.26)], top + 0.03, 0.1)
    for x in (0.06, 0.18):
        cyl(0.13, 0.03, (x, -0.12, top + 0.15), "metal", (0, R(90), 0), seg=28)
        cyl(0.1, 0.034, (x - 0.002, -0.12, top + 0.15), "dark", (0, R(90), 0), seg=28, bevel=0)
        beam((x + 0.015, -0.24, top + 0.15), (x + 0.015, -0.62, 0.3), 0.006, "dark", 5)
    # winding house
    box((0.46, 0.24, 0.32), (0.12, -0.62, 0.05), "hull")
    poly([(-.25, 0), (.25, 0), (.25, .05), (-.25, .12)], 0.28, (0.12, -0.62, 0.37), "rust")
    # conveyor to the stockpile
    a, b = Vector((0.0, 0.05, 0.25)), Vector((-0.42, 0.34, 0.68))
    lattice(a, b, 0.12, "hazard", 7, 0.01)
    d = (b - a)
    box((0.09, d.length, 0.02), a + d * 0.5 + Vector((0, 0, 0.06)), "rubber",
        (math.atan2(d.z, math.hypot(d.x, d.y)), 0, math.atan2(-d.x, d.y)), bevel=0)
    beam((-0.38, 0.31, 0), (-0.38, 0.31, 0.6), 0.02, "hazard", 6)
    ore_pile(0.3, 0.36, (-0.45, 0.36, 0.05), 1)
    ore_pile(0.2, 0.2, (0.36, 0.46, 0.05), 2)
    cyl(0.13, 0.5, (-0.5, -0.3, 0.2), "metal", seg=20)
    cyl(0.13, 0.12, (-0.5, -0.3, 0.7), "rust", r2=0.03, seg=20)
    for k in range(4):
        a = R(45 + 90 * k)
        beam((-0.5 + math.cos(a) * 0.11, -0.3 + math.sin(a) * 0.11, 0.04), (-0.5 + math.cos(a) * 0.11, -0.3 + math.sin(a) * 0.11, 0.24), 0.014, "dark", 6)


def chimney(x, y, r, h, z=0.05):
    cyl(r, h, (x, y, z), "concrete", r2=r * 0.68, seg=28)
    for k in (0.8, 0.9):
        rr = r * (1 - 0.32 * k)
        cyl(rr * 1.02, h * 0.05, (x, y, z + h * k), "hazard_red", r2=rr * 0.99, seg=28, bevel=0)
    cyl(r * 0.6, 0.012, (x, y, z + h), "rubber", seg=20, bevel=0)
    for k in range(4):
        a = R(90 * k)
        cyl(0.012, 0.03, (x + math.cos(a) * r * 0.7, y + math.sin(a) * r * 0.7, z + h - 0.03), "beacon", seg=6, bevel=0)


def steelworks():
    pad(2.3)
    # rolling mill
    poly([(-.62, 0), (.62, 0), (.62, .72), (.3, .92), (.3, 1.02), (-.3, 1.02), (-.3, .92), (-.62, .72)], 2.7, (0.85, -0.05, 0.05), "hull", bevel=0.012)
    box((0.62, 2.74, 0.03), (0.85, -0.05, 1.06), "rust")
    for s in (-1, 1):
        box((0.36, 2.74, 0.025), (0.85 + s * 0.47, -0.05, 0.86), "rust", (0, R(32 * s), 0))
        windows((2.3, 0.14), (0.85 + s * 0.63, -0.05, 0.5), (0, 0, R(-90 * s)), 14)
        for k in range(8):
            box((0.05, 0.07, 0.72), (0.85 + s * 0.63, -1.32 + k * 0.363, 0.05), "dark", bevel=0.005)
    box((0.7, 0.04, 0.5), (0.85, 1.31, 0.06), "dark")
    box((0.6, 0.02, 0.05), (0.85, 1.335, 0.08), "furnace", bevel=0)
    # blast furnace
    fx, fy = -0.72, 0.35
    cyl(0.44, 0.5, (fx, fy, 0.05), "concrete", seg=32)
    cyl(0.36, 0.3, (fx, fy, 0.55), "rust", r2=0.42, seg=32)
    cyl(0.42, 0.85, (fx, fy, 0.85), "rust", r2=0.27, seg=32)
    cyl(0.27, 0.22, (fx, fy, 1.7), "dark", r2=0.16, seg=32)
    for z, r in ((0.55, 0.52), (1.0, 0.5), (1.4, 0.43), (1.72, 0.38)):
        cyl(r, 0.025, (fx, fy, z), "dark", seg=24, bevel=0)
        railing([(fx + r * 0.96 * math.cos(k * math.tau / 14), fy + r * 0.96 * math.sin(k * math.tau / 14)) for k in range(15)], z + 0.02, 0.1)
    for k in range(10):
        a = k * math.tau / 10
        box((0.05, 0.03, 0.05), (fx + math.cos(a) * 0.4, fy + math.sin(a) * 0.4, 0.68), "furnace", (0, 0, a), bevel=0)
        pipe([(fx + math.cos(a) * 0.38, fy + math.sin(a) * 0.38, 0.76), (fx + math.cos(a) * 0.5, fy + math.sin(a) * 0.5, 0.86)], 0.022, "metal", 7)
    for s in (-1, 1):
        pipe([(fx + s * 0.1, fy, 1.86), (fx + s * 0.22, fy, 2.2), (fx, fy, 2.42)], 0.05, "metal")
    pipe([(fx, fy, 2.42), (fx - 0.05, -0.55, 1.35), (fx - 0.05, -0.9, 1.0)], 0.075, "rust", 14)
    # hot stoves
    for i, x in enumerate((-1.25, -0.82, -0.39)):
        y = -1.02
        cyl(0.18, 1.15, (x, y, 0.05), "metal", seg=28)
        dome(0.18, 0.15, (x, y, 1.2), "metal", 28)
        for z in (0.3, 0.7, 1.1):
            cyl(0.186, 0.02, (x, y, z), "rust", seg=28, bevel=0)
        pipe([(x, y + 0.17, 0.4), (x, y + 0.36, 0.4)], 0.04, "rust")
    pipe([(-1.3, -0.66, 0.4), (-0.2, -0.66, 0.4), (-0.2, 0.1, 0.4), (-0.35, 0.25, 0.4)], 0.055, "rust")
    chimney(-0.02, -1.45, 0.16, 2.5)
    chimney(0.42, -1.62, 0.12, 2.1)
    # ore yard and skip bridge
    ore_pile(0.36, 0.34, (-1.45, 1.05, 0.05), 4)
    ore_pile(0.28, 0.27, (-1.0, 1.42, 0.05), 5)
    lattice((-1.25, 1.2, 0.2), (fx - 0.05, fy + 0.1, 1.95), 0.16, "hazard", 13, 0.012)
    cyl(0.2, 0.5, (0.0, 1.35, 0.05), "hull", seg=28)          # cooling water
    cyl(0.17, 0.01, (0.0, 1.35, 0.55), "glass", seg=28, bevel=0)
    pipe([(0.0, 1.2, 0.2), (0.0, 0.75, 0.2), (0.25, 0.75, 0.2)], 0.04)
    for k in range(4):                                          # finished steel
        for j in range(4 - k):
            cyl(0.045, 0.6, (1.58 + (j - 1.5 + k / 2) * 0.09, 0.2, 0.1 + k * 0.078), "metal", (R(90), 0, 0), seg=14)
    flood(1.72, -0.7); flood(-1.75, 0.3); flood(0.3, 1.7)


def factory():
    pad(2.3)
    w, d = 2.7, 1.7
    y0 = -0.35
    box((w, d, 0.85), (0, y0, 0.05), "hull", bevel=0.015)
    box((w + 0.03, d + 0.03, 0.22), (0, y0, 0.04), "concrete")
    box((w + 0.02, d + 0.02, 0.09), (0, y0, 0.74), "paint")
    n = 6                                                         # sawtooth roof with skylights
    s = w / n
    for i in range(n):
        x = -w / 2 + s * i
        poly([(0, 0), (s, 0), (0.05, .3), (0, .3)], d - 0.02, (x, y0, 0.9), "metal", bevel=0.004)
        box((0.012, d - 0.16, 0.2), (x - 0.004, y0, 0.95), "glass", bevel=0)
        for k in range(9):
            box((0.02, 0.018, 0.22), (x - 0.006, y0 - d / 2 + 0.1 + k * (d - 0.2) / 8, 0.94), "dark", bevel=0)
    front = y0 + d / 2
    for x in (-0.75, 0.15):                                       # assembly doors
        box((0.72, 0.05, 0.66), (x, front, 0.05), "hazard")
        box((0.64, 0.06, 0.6), (x, front, 0.05), "dark")
        for i in range(8):
            box((0.62, 0.07, 0.012), (x, front, 0.1 + i * 0.07), "metal", bevel=0)
        box((0.5, 0.8, 0.008), (x, front + 0.45, 0.06), "dark", bevel=0)
        for sx in (-0.29, 0.29):
            box((0.03, 0.8, 0.012), (x + sx, front + 0.45, 0.06), "marking", bevel=0)
    windows((0.5, 0.2), (1.0, front + 0.01, 0.4), n=4)
    for sx in (-1, 1):
        windows((1.3, 0.18), (sx * (w / 2 + 0.01), y0, 0.42), (0, 0, R(-90 * sx)), 9)
        for k in range(5):
            box((0.06, 0.06, 0.85), (sx * w / 2, y0 - d / 2 + 0.1 + k * (d - 0.2) / 4, 0.05), "dark", bevel=0.005)
    # gantry crane over the yard
    for x in (-1.35, 0.72):
        for y in (0.75, 1.15):
            beam((x, y, 0.05), (x, 0.95, 1.05), 0.026, "hazard", 8)
        box((0.1, 0.55, 0.06), (x, 0.95, 0.05), "dark")
    lattice((-1.5, 0.95, 1.1), (0.95, 0.95, 1.1), 0.13, "hazard", 16, 0.013)
    box((0.2, 0.2, 0.12), (-0.3, 0.95, 0.96), "paint")
    beam((-0.3, 0.95, 0.96), (-0.3, 0.95, 0.6), 0.006, "dark", 5)
    box((0.42, 0.3, 0.05), (-0.3, 0.95, 0.55), "metal")
    for i, x in enumerate((-0.35, -0.02)):
        cyl(0.14, 0.7, (x, -1.42, 0.05), "metal", seg=24)
        dome(0.14, 0.06, (x, -1.42, 0.75), "metal")
    pipe([(-0.18, -1.42, 0.45), (0.4, -1.42, 0.45), (0.4, -1.15, 0.45)], 0.035)
    chimney(0.85, -1.4, 0.1, 1.5)
    container((1.35, 0.85, 0.05), "rust", R(12))
    container((-0.95, 1.5, 0.05), "paint", R(92))
    flood(1.6, 0.3); flood(-1.75, 0.35)


# --- nature --------------------------------------------------------------------------

def stone(seed, scale, loc, mat, sub=4):
    rng = random.Random(seed)
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=1)
    planes = [(Vector([rng.gauss(0, 1) for _ in range(3)]).normalized(), rng.uniform(0.5, 0.85)) for _ in range(14)]
    o = Vector((seed * 3.1, seed * 1.7, 0))
    for v in bm.verts:
        for n, d in planes:
            over = v.co.dot(n) - d
            if over > 0:
                v.co -= n * over * 0.92
        v.co *= 1 + noise.fractal(v.co * 2.2 + o, 0.9, 2.1, 5) * 0.16
        v.co = Vector((v.co.x * scale[0], v.co.y * scale[1], v.co.z * scale[2]))
    add(bm, mat, loc, (0, 0, rng.uniform(0, 6)), smooth=28, uv=1.6)


def rock():
    stone(1, (0.34, 0.27, 0.24), (0, 0, 0.08), "rock")
    stone(2, (0.17, 0.2, 0.13), (0.33, 0.12, 0.03), "rock", 3)
    stone(3, (0.1, 0.08, 0.07), (-0.26, 0.26, 0.02), "rock", 3)


def boulder():
    stone(5, (0.55, 0.45, 0.6), (0, 0, 0.1), "rock")
    stone(6, (0.35, 0.4, 0.3), (0.42, 0.2, 0.05), "rock")
    stone(7, (0.16, 0.13, 0.12), (-0.5, 0.28, 0.02), "rock", 3)


def ore_rock():
    for i, (x, y, s) in enumerate(((0, 0, 0.3), (0.34, 0.14, 0.18), (-0.24, 0.28, 0.16), (-0.3, -0.2, 0.2), (0.2, -0.32, 0.13), (0.05, 0.4, 0.09))):
        stone(20 + i, (s, s * 0.85, s * 0.8), (x, y, s * 0.25), "ore", 4 if s > 0.15 else 3)


def card(bm, layer, base, along, side, tile=0):
    """Quad from `base` reaching `along`, `side` = half width vector."""
    vs = [bm.verts.new(base + d) for d in (-side, side, along + side, along - side)]
    f = bm.faces.new(vs)
    for l, uv in zip(f.loops, ((0, 0), (1, 0), (1, 1), (0, 1))):
        l[layer].uv = uv


def foliage(bm, mat, centre):
    ob = add(bm, mat, uv=0, smooth=180)
    me = ob.data
    # Puffy normals: light the crown as one soft volume, not as flat cards.
    ns = []
    for l in me.loops:
        v = me.vertices[l.vertex_index].co
        n = Vector((v.x - centre[0], v.y - centre[1], (v.z - centre[2]) * 0.6 + 0.25))
        ns.append(n.normalized())
    me.normals_split_custom_set(ns)


def conifer(seed):
    rng = random.Random(seed)
    H = 1.75
    cyl(0.045, H * 0.96, (0, 0, -0.05), "bark", r2=0.006, seg=8, bevel=0)
    bm = bmesh.new()
    lay = bm.loops.layers.uv.new("UVMap")
    whorls = 15
    for i in range(whorls):
        k = i / (whorls - 1)
        z = 0.2 + (H - 0.32) * k ** 0.92
        length = (0.5 * (1 - k) ** 0.85 + 0.07) * rng.uniform(0.86, 1.1)
        n = max(3, round(7 - 3.5 * k))
        a0 = rng.uniform(0, math.tau)
        for j in range(n):
            a = a0 + j * math.tau / n + rng.uniform(-0.22, 0.22)
            l = length * rng.uniform(0.82, 1.14)
            droop = R(-24 + 48 * k + rng.uniform(-8, 8))
            out = Vector((math.cos(a) * math.cos(droop), math.sin(a) * math.cos(droop), math.sin(droop)))
            flat = Vector((-math.sin(a), math.cos(a), rng.uniform(-0.3, 0.3))).normalized()
            up = out.cross(flat).normalized()
            card(bm, lay, Vector((0, 0, z)), out * l, flat * l * 0.42)
            card(bm, lay, Vector((0, 0, z)), out * l * 0.92, (up * 0.8 + flat * 0.6).normalized() * l * 0.3)
    for j in range(3):
        a = j * math.pi / 3
        card(bm, lay, Vector((0, 0, H - 0.26)), Vector((0, 0, 0.32)), Vector((math.cos(a), math.sin(a), 0)) * 0.08)
    foliage(bm, "needles", (0, 0, H * 0.35))


def broadleaf(seed, H=1.35, spread=0.52, clumps=52, bare=False):
    rng = random.Random(seed)
    trunk = H * 0.42
    cyl(0.06, trunk + 0.05, (0, 0, -0.05), "bark", r2=0.04, seg=9, bevel=0)
    top = Vector((0, 0, trunk))
    centre = Vector((0, 0, H * 0.66))
    tips = []
    for j in range(7):
        a = j * 2.4 + rng.uniform(-0.3, 0.3)
        p = centre + Vector((math.cos(a) * spread * 0.62, math.sin(a) * spread * 0.62, rng.uniform(-0.12, 0.3)))
        beam(top - Vector((0, 0, rng.uniform(0, 0.14))), p, 0.018, "bark", 6)
        tips.append(p)
        if bare:
            for _ in range(5):
                q = p + Vector([rng.uniform(-0.24, 0.24), rng.uniform(-0.24, 0.24), rng.uniform(0.02, 0.3)])
                beam(top.lerp(p, rng.uniform(0.55, 1)), q, 0.007, "bark", 4)
    if bare:
        return
    bm = bmesh.new()
    lay = bm.loops.layers.uv.new("UVMap")
    for i in range(clumps):
        k = (i + 0.5) / clumps
        z = 1 - 1.75 * k
        a = i * 2.39996
        r = math.sqrt(max(0, 1 - z * z))
        d = Vector((math.cos(a) * r, math.sin(a) * r, z))
        lump = 0.8 + 0.25 * noise.noise(d * 2.1 + Vector((seed, 0, 0)))
        shell = Vector((d.x * spread, d.y * spread, d.z * H * 0.33)) * lump
        size = 0.25 * rng.uniform(0.8, 1.2)
        tilt = (d * 0.75 + Vector([rng.uniform(-1, 1) for _ in range(3)]) * 0.7).normalized()
        side = tilt.cross(Vector((0, 0, 1)) if abs(tilt.z) < 0.9 else Vector((1, 0, 0))).normalized()
        for turn in (0, R(68)):
            s2 = Matrix.Rotation(turn, 3, tilt) @ side
            card(bm, lay, centre + shell - tilt * size * 0.7, tilt * size * 1.5, s2 * size * 0.75)
    foliage(bm, "leaves", centre - Vector((0, 0, 0.2)))


def shrub():
    rng = random.Random(8)
    bm = bmesh.new()
    lay = bm.loops.layers.uv.new("UVMap")
    for i in range(15):
        a = i * 2.39996
        d = Vector((math.cos(a), math.sin(a), rng.uniform(0.35, 1.5))).normalized()
        base = Vector((math.cos(a), math.sin(a), 0)) * rng.uniform(0, 0.12)
        side = d.cross(Vector((0, 0, 1))).normalized()
        s = rng.uniform(0.2, 0.32)
        card(bm, lay, base, d * s, side * s * 0.42)
    foliage(bm, "leaves", (0, 0, 0))


# --- finish and export ------------------------------------------------------------------

def bake_ao(ob):
    """Cycles ambient occlusion into the active colour attribute."""
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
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
    sc.cycles.samples = 48
    sc.world = bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.8
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-9, -9, 0), (9, -9, 0), (9, 9, 0), (-9, 9, 0)], [], [(0, 1, 2, 3)])
    go = bpy.data.objects.new("ground", ground)
    sc.collection.objects.link(go)
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.bake(type="AO", target="VERTEX_COLORS")
    bpy.data.objects.remove(go)


CLEAN = ("drone", "helicopter", "turret", "rotor", "leg", "post", "gunboat")      # nothing splashes up from the ground


def weather(me, grime):
    """Turn baked occlusion into colour: edges rubbed bright, dirt in the corners
    and up from the ground, and no two areas quite alike."""
    data = me.color_attributes["Color"].data
    worn = me.attributes.get("worn")
    for p in me.polygons:
        edge = 1.2 if worn and worn.data[p.index].value else 1.0
        for li in p.loop_indices:
            v = me.vertices[me.loops[li].vertex_index].co
            ao = 0.2 + 0.8 * min(1.0, data[li].color[0] * 1.08)
            n = noise.noise(v * 2.3) * 0.6 + noise.noise(Vector((v.x * 7, v.y * 7, v.z * 1.6))) * 0.4
            k = ao * (0.83 + 0.13 * n) * edge
            dirt = (1 - ao) * 0.6
            if grime:
                dirt += max(0.0, 1 - max(0.0, v.z - 0.05) / (0.3 + 0.18 * n)) * 0.5 * (p.normal.z < 0.7)
            dirt = min(1.0, dirt)
            data[li].color = tuple(min(1.0, k * (1 - dirt * c)) for c in (0.22, 0.30, 0.40)) + (1,)


def finish(name):
    """Join by material, bake AO to vertex colours and export."""
    bpy.ops.object.select_all(action="DESELECT")
    for ob in parts:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    ob = bpy.context.active_object
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    me = ob.data
    cards = {i for i, m in enumerate(me.materials) if m.name in CARDS}
    if not cards:
        # Enough vertices for shading to land on big faces.
        bm = bmesh.new()
        bm.from_mesh(me)
        for cut in (0.7, 0.36):
            long = [e for e in bm.edges if e.calc_length() > cut]
            bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=True)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bm.to_mesh(me)
        bm.free()
    col = me.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
    me.color_attributes.active_color = col
    if cards:
        for i, l in enumerate(me.loops):          # darker towards the trunk
            v = me.vertices[l.vertex_index].co
            k = min(1.0, 0.42 + 1.3 * math.hypot(v.x, v.y) + 0.1 * v.z)
            col.data[i].color = (k, k, k, 1)
    else:
        bake_ao(ob)
        weather(me, not any(k in name for k in CLEAN))
    os.makedirs(OUT, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, name + ".glb"), export_format="GLB", use_selection=True,
                              export_vertex_color="ACTIVE", export_materials="EXPORT", export_tangents=True, export_yup=True)
    print(f"MODEL {name}: {sum(len(p.vertices) - 2 for p in me.polygons)} tris, {[m.name for m in me.materials]}")


def relay_post():
    """Laser relay that stands by every building. Lens centre at z = 1.2 (LENS in relay.rs)."""
    cyl(0.085, 0.24, (0, 0, -0.17), "concrete", seg=16, bevel=0.012)
    cyl(0.05, 0.05, (0, 0, 0.07), "dark", seg=12)
    cyl(0.03, 1.0, (0, 0, 0.1), "metal", seg=12, r2=0.02, bevel=0)
    for k in range(3):                                     # stays
        a = R(120 * k + 30)
        beam((0.07 * math.cos(a), 0.07 * math.sin(a), 0.06), (0.018 * math.cos(a), 0.018 * math.sin(a), 0.42), 0.007, "metal", 6)
    box((0.07, 0.05, 0.12), (0, 0.04, 0.42), "hull", bevel=0.006)
    cyl(0.032, 0.03, (0, 0, 0.72), "hazard_red", seg=12, bevel=0)
    cyl(0.052, 0.03, (0, 0, 1.1), "dark", seg=16)
    cyl(0.042, 0.11, (0, 0, 1.145), "relay", seg=20, bevel=0.012)   # lens ring
    cyl(0.055, 0.025, (0, 0, 1.255), "dark", seg=16)
    cyl(0.03, 0.03, (0, 0, 1.28), "dark", seg=12, r2=0.008, bevel=0)


def relay():
    """Stand-alone relay mast. Lens centre at z = 1.92 (own_post in tech.ron)."""
    cyl(0.5, 0.36, (0, 0, -0.3), "concrete", (0, 0, R(30)), seg=6, bevel=0.015)
    legs = [(0.24 * math.cos(R(120 * k + 30)), 0.24 * math.sin(R(120 * k + 30))) for k in range(3)]
    top = 1.72
    ring = lambda z: [(x * (1 - 0.82 * z / top), y * (1 - 0.82 * z / top), 0.06 + z) for x, y in legs]
    for x, y in legs:
        cyl(0.05, 0.05, (x, y, 0.05), "dark", seg=10)
    levels = [0, 0.42, 0.8, 1.14, 1.44, top - 0.02]
    for lo, hi in zip(levels, levels[1:]):                 # lattice
        a, b = ring(lo), ring(hi)
        for k in range(3):
            beam(a[k], b[k], 0.02, "metal", 8)
            beam(a[k], b[(k + 1) % 3], 0.009, "metal", 6)
            beam(b[k], b[(k + 1) % 3], 0.009, "metal", 6)
    box((0.2, 0.14, 0.26), (0.3, -0.2, 0.05), "hull", (0, 0, R(-30)), bevel=0.012)      # power cabinet
    box((0.08, 0.012, 0.05), (0.265, -0.262, 0.2), "beacon_ok", (0, 0, R(-30)), bevel=0)
    pipe([(0.24, -0.14, 0.1), (0.1, -0.06, 0.1), (0.03, -0.02, 0.5)], 0.012, "rubber", 8)
    cyl(0.1, 0.03, (0, 0, 1.77), "hazard_red", seg=20)
    cyl(0.08, 0.035, (0, 0, 1.8), "dark", seg=20)
    cyl(0.066, 0.17, (0, 0, 1.835), "relay", seg=24, bevel=0.016)
    cyl(0.085, 0.035, (0, 0, 2.005), "dark", seg=20)
    cyl(0.012, 0.3, (0, 0, 2.04), "metal", seg=8, bevel=0)
    cyl(0.02, 0.04, (0, 0, 2.32), "beacon", seg=10, bevel=0)


def duct(r, h, t, loc, mat):
    """Open ring: outer radius r, height h, wall t."""
    bm = bmesh.new()
    seg = 28
    prof = [(r, 0.15 * h), (r, 0.85 * h), (r - t * 0.5, h), (r - t, 0.8 * h), (r - t, 0.1 * h), (r - t * 0.5, 0)]
    rows = [[bm.verts.new((math.cos(a) * q, math.sin(a) * q, z)) for q, z in prof] for a in [k * math.tau / seg for k in range(seg)]]
    for k in range(seg):
        a, b = rows[k], rows[(k + 1) % seg]
        for i in range(len(prof)):
            j = (i + 1) % len(prof)
            bm.faces.new((a[i], b[i], b[j], a[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, mat, loc)


def drone():
    """Builder drone. Flies, so the origin is mid-body. Rotors are separate (`attachments` in units.rs)."""
    poly([(-.13, -.02), (-.09, -.08), (.09, -.08), (.13, -.02), (.11, .05), (.05, .085), (-.05, .085), (-.11, .05)], 0.52, (0, 0, 0), "hull", bevel=0.014)
    poly([(-.1, -.03), (-.06, -.07), (.06, -.07), (.1, -.03), (.07, .035), (-.07, .035)], 0.12, (0, 0.3, 0), "dark", bevel=0.016)
    box((0.13, 0.02, 0.05), (0, 0.358, -0.025), "glass", bevel=0.004)
    box((0.15, 0.1, 0.045), (0, -0.1, 0.075), "dark")                       # battery hatch
    box((0.232, 0.05, 0.1), (0, 0.13, -0.045), "hazard", bevel=0.006)
    box((0.232, 0.05, 0.1), (0, -0.2, -0.045), "paint", bevel=0.006)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * 0.34, sy * 0.31
            beam((sx * 0.08, sy * 0.13, 0.0), (x, y, 0.035), 0.026, "metal", 10)
            beam((sx * 0.08, sy * 0.19, -0.03), (x, y, 0.02), 0.012, "dark", 8)
            duct(0.215, 0.09, 0.022, (x, y, 0.02), "hazard" if sy > 0 else "hull")
            for k in range(3):                                              # motor mount
                a = R(120 * k + 45 * sx)
                beam((x, y, 0.035), (x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 0.035), 0.007, "dark", 6)
            cyl(0.036, 0.05, (x, y, 0.015), "dark", seg=16)
        box((0.012, 0.04, 0.02), (sx * 0.555, 0.31, 0.05), "beacon_ok" if sx > 0 else "beacon", bevel=0)
        beam((sx * 0.09, 0.12, -0.06), (sx * 0.16, 0.14, -0.2), 0.01, "metal", 8)     # skids
        beam((sx * 0.09, -0.16, -0.06), (sx * 0.16, -0.18, -0.2), 0.01, "metal", 8)
        beam((sx * 0.16, 0.24, -0.2), (sx * 0.16, -0.26, -0.2), 0.013, "dark", 8)
        cyl(0.02, 0.02, (sx * 0.055, 0.35, -0.055), "light", (R(-90), 0, 0), seg=12, bevel=0)
    # construction head: turret, arm, emitter
    cyl(0.055, 0.045, (0, 0.13, -0.12), "dark", seg=18)
    beam((0, 0.13, -0.12), (0, 0.17, -0.17), 0.022, "metal", 12)
    cyl(0.02, 0.05, (0, 0.165, -0.21), "light", seg=12, r2=0.028, bevel=0)
    for s in (-1, 1):                                                       # material tanks
        cyl(0.045, 0.26, (s * 0.045, 0.02, -0.115), "metal", (R(90), 0, 0), seg=18)
    beam((0.05, -0.22, 0.07), (0.05, -0.22, 0.24), 0.004, "dark", 5)


def drone_rotor():
    cyl(0.026, 0.035, (0, 0, -0.012), "metal", seg=14)
    for k in range(5):
        a = R(72 * k)
        box((0.16, 0.034, 0.006), (0.1 * math.cos(a), 0.1 * math.sin(a), 0.003), "dark", (R(13), 0, a), bevel=0.001)


# --- military -------------------------------------------------------------------------

def side(points, width, loc, mat, bevel=0.01):
    """Extrude a side view, given as (y, z) with +y forward, across X."""
    return poly(points, width, loc, mat, (0, 0, R(90)), bevel)


def loft(stations, mat, seg=20, power=2.0, bevel=0, loc=(0, 0, 0), smooth=40):
    """Skin over cross sections (y, half width, z bottom, z top)."""
    bm = bmesh.new()
    rows = []
    for y, w, z0, z1 in stations:
        row = []
        for k in range(seg):
            a = k * math.tau / seg
            c, s = math.cos(a), math.sin(a)
            x = math.copysign(abs(c) ** (2 / power), c) * w
            z = (z0 + z1) / 2 + math.copysign(abs(s) ** (2 / power), s) * (z1 - z0) / 2
            row.append(bm.verts.new((x, y, z)))
        rows.append(row)
    for a, b in zip(rows, rows[1:]):
        for k in range(seg):
            j = (k + 1) % seg
            bm.faces.new((a[k], a[j], b[j], b[k]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, loc, bevel=bevel, smooth=smooth)


def rifleman(launcher=False):
    """Soldier without legs (see rifleman_leg). Feet at z = 0, hips at 0.215."""
    side([(-.035, .2), (-.045, .3), (-.035, .375), (.03, .375), (.045, .3), (.035, .2)], 0.1, (0, 0, 0), "cloth", bevel=0.012)
    side([(-.05, .25), (-.055, .355), (.045, .355), (.06, .3), (.05, .25)], 0.112, (0, 0, 0), "camo", bevel=0.01)
    box((0.115, 0.095, 0.022), (0, 0, 0.215), "rubber", bevel=0.004)
    for x in (-0.036, 0, 0.036):
        box((0.03, 0.02, 0.04), (x, 0.058, 0.25), "camo", bevel=0.004)
    box((0.1, 0.055, 0.125), (0, -0.078, 0.245), "camo", bevel=0.014)              # pack
    cyl(0.018, 0.1, (-0.05, -0.08, 0.385), "cloth", (0, R(90), 0), seg=10, bevel=0)
    beam((0.035, -0.09, 0.36), (0.035, -0.09, 0.52), 0.0025, "dark", 4)
    cyl(0.019, 0.03, (0, 0, 0.368), "skin", seg=10, bevel=0)
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=16, v_segments=10, radius=0.033)
    add(bm, "skin", (0, 0.004, 0.418))
    dome(0.044, 0.04, (0, 0, 0.42), "camo", seg=20)
    cyl(0.046, 0.008, (0, 0.002, 0.415), "camo", seg=20, bevel=0.002)
    box((0.052, 0.014, 0.016), (0, 0.034, 0.415), "glass", bevel=0.004)
    # arms, holding the rifle across to the front
    grip, fore = Vector((0.03, 0.075, 0.3)), Vector((0.0, 0.155, 0.318))
    if launcher:
        grip, fore = Vector((0.062, 0.085, 0.37)), Vector((0.03, 0.15, 0.385))
    for sh, el, hand in ((Vector((0.066, -0.005, 0.355)), Vector((0.088, 0.02, 0.285)), grip),
                         (Vector((-0.066, -0.005, 0.355)), Vector((-0.075, 0.07, 0.285)), fore)):
        beam(sh, el, 0.02, "cloth", 10)
        beam(el, hand, 0.0165, "cloth", 10)
        for p, r in ((sh, 0.024), (el, 0.02)):
            bm = bmesh.new()
            bmesh.ops.create_uvsphere(bm, u_segments=10, v_segments=7, radius=r)
            add(bm, "cloth", p)
        bm = bmesh.new()
        bmesh.ops.create_uvsphere(bm, u_segments=8, v_segments=6, radius=0.0165)
        add(bm, "skin", hand)
    if launcher:                                                                  # tube on the right shoulder
        a, b = Vector((0.075, -0.2, 0.412)), Vector((0.06, 0.2, 0.42))
        beam(a, b, 0.024, "camo", 16)
        beam(a - (b - a) * 0.08, a, 0.034, "dark", 16)
        beam(b, b + (b - a) * 0.12, 0.031, "hazard", 16)
        box((0.022, 0.06, 0.04), (0.035, 0.06, 0.43), "dark", bevel=0.004)
        for x in (-0.03, 0.03):                                                   # spare rockets
            beam((x, -0.12, 0.25), (x, -0.12, 0.44), 0.017, "metal", 10)
            beam((x, -0.12, 0.44), (x, -0.12, 0.485), 0.019, "hazard", 10)
        return
    a, b = Vector((0.036, 0.005, 0.318)), Vector((-0.004, 0.225, 0.325))
    beam(a, a.lerp(b, 0.35), 0.013, "dark", 6)
    beam(a.lerp(b, 0.3), a.lerp(b, 0.75), 0.0105, "dark", 6)
    beam(a.lerp(b, 0.7), b, 0.005, "metal", 6)
    m = a.lerp(b, 0.42)
    beam(m, m + Vector((0, 0.012, -0.045)), 0.008, "dark", 5)
    beam(m + Vector((0, 0, 0.012)), m + Vector((-0.006, 0.035, 0.013)), 0.008, "dark", 6)


def rifleman_leg():
    """One leg, hanging from its hip at the origin."""
    beam((0, 0, 0.01), (0, 0.006, -0.105), 0.027, "cloth", 12)
    beam((0, 0.006, -0.1), (0, 0, -0.18), 0.021, "cloth", 12)
    box((0.036, 0.012, 0.034), (0, 0.027, -0.12), "camo", bevel=0.005)
    box((0.036, 0.078, 0.032), (0, 0.014, -0.215), "rubber", bevel=0.008)
    beam((0, 0, -0.19), (0, 0, -0.15), 0.022, "rubber", 10)


def wheel(x, y, z, r, w):
    s = 1 if x > 0 else -1
    cyl(r, w, (x - s * w / 2, y, z), "rubber", (0, R(90 * s), 0), seg=26, bevel=0.018)
    cyl(r * 0.58, w + 0.012, (x - s * w / 2, y, z), "camo", (0, R(90 * s), 0), seg=16)
    cyl(r * 0.24, w + 0.03, (x - s * w / 2, y, z), "dark", (0, R(90 * s), 0), seg=8, bevel=0)


def apc():
    """Eight-wheeled armoured carrier. The turret sits at (0, -0.02, 0.5)."""
    side([(-.7, .2), (-.72, .44), (-.6, .5), (.34, .5), (.74, .32), (.66, .2), (.5, .13), (-.6, .13)], 0.42, (0, 0, 0), "camo", bevel=0.012)
    for s in (-1, 1):
        side([(-.7, .27), (-.71, .42), (-.6, .48), (.3, .48), (.62, .34), (.6, .27)], 0.13, (s * 0.265, 0, 0), "camo", bevel=0.012)
        for y in (-0.5, -0.17, 0.17, 0.49):
            wheel(s * 0.315, y, 0.135, 0.135, 0.12)
        for y in (-0.42, -0.12, 0.18):                                  # bolt-on armour
            box((0.016, 0.26, 0.13), (s * 0.335, y, 0.31), "hull", (0, R(-4 * s), 0), bevel=0.006)
        box((0.05, 0.03, 0.035), (s * 0.24, 0.585, 0.37), "light", (R(-20), 0, 0), bevel=0.005)
        box((0.03, 0.02, 0.03), (s * 0.27, -0.72, 0.36), "beacon", bevel=0.004)
        cyl(0.03, 0.34, (s * 0.31, -0.3, 0.49), "metal", (R(90), 0, 0), seg=12)
        beam((s * 0.2, 0.6, 0.18), (s * 0.2, 0.68, 0.18), 0.018, "dark", 8)
    box((0.44, 0.018, 0.2), (0, 0.6, 0.215), "dark", (R(28), 0, 0), bevel=0.004)      # trim vane
    for x in (-0.12, 0.12):
        box((0.11, 0.09, 0.022), (x, 0.4, 0.462), "dark", (R(-24), 0, 0), bevel=0.005)
        box((0.09, 0.02, 0.028), (x, 0.455, 0.45), "glass", (R(-24), 0, 0), bevel=0)
    box((0.3, 0.025, 0.24), (0, -0.72, 0.19), "hull", (R(-3), 0, 0), bevel=0.006)     # ramp
    for x in (-0.11, 0.11):
        box((0.17, 0.24, 0.018), (x, -0.44, 0.5), "hull", bevel=0.005)
    box((0.3, 0.12, 0.05), (0.02, 0.27, 0.495), "dark", bevel=0.006)
    box((0.42, 0.05, 0.012), (0, -0.6, 0.5), "paint", bevel=0)
    beam((-0.18, -0.6, 0.5), (-0.18, -0.68, 0.98), 0.004, "dark", 5)


def apc_turret():
    cyl(0.17, 0.035, (0, 0, 0), "dark", seg=28)
    side([(-.2, .03), (-.17, .14), (.06, .15), (.2, .08), (.2, .03)], 0.26, (0, 0, 0), "camo", bevel=0.012)
    for s in (-1, 1):
        side([(-.17, .035), (-.14, .12), (.04, .12), (.14, .07), (.14, .035)], 0.05, (s * 0.15, 0, 0), "camo", bevel=0.008)
        for k in range(3):
            cyl(0.013, 0.05, (s * 0.185, 0.02 + 0.034 * k, 0.075), "dark", (R(-50), 0, R(-30 * s)), seg=8, bevel=0)
    box((0.09, 0.07, 0.07), (0, 0.2, 0.045), "dark", bevel=0.01)
    cyl(0.02, 0.2, (0, 0.22, 0.08), "metal", (R(-90), 0, 0), seg=14, bevel=0)
    cyl(0.0125, 0.36, (0, 0.38, 0.08), "metal", (R(-90), 0, 0), seg=12, bevel=0)
    cyl(0.02, 0.055, (0, 0.72, 0.08), "dark", (R(-90), 0, 0), seg=12, bevel=0.003)
    cyl(0.065, 0.02, (-0.06, -0.08, 0.145), "hull", seg=18)
    box((0.06, 0.06, 0.07), (0.08, 0.0, 0.145), "dark", bevel=0.008)
    box((0.04, 0.006, 0.03), (0.08, 0.032, 0.17), "glass", bevel=0)
    beam((0.1, -0.15, 0.13), (0.1, -0.17, 0.42), 0.003, "dark", 4)


def gunboat():
    """Patrol gunboat, waterline at z = 0. The gun sits at (0, 0.62, 0.2)."""
    # hull: y, half beam at deck, half beam at keel, keel depth, deck height
    st = [(-1.12, .25, .2, -.1, .13), (-.9, .29, .21, -.15, .13), (-.3, .31, .2, -.18, .135), (.3, .3, .16, -.18, .15),
          (.75, .23, .09, -.17, .18), (1.05, .12, .03, -.14, .215), (1.26, .012, .006, -.04, .25)]
    bm = bmesh.new()
    rows = []
    for y, wd, wk, z0, z1 in st:
        pts = [(-wd, z1), (-(wd * 0.55 + wk * 0.45), (z0 + z1) / 2 - 0.02), (-wk, z0 + 0.03), (0, z0), (wk, z0 + 0.03), (wd * 0.55 + wk * 0.45, (z0 + z1) / 2 - 0.02), (wd, z1)]
        rows.append([bm.verts.new((x, y, z)) for x, z in pts])
    for a, b in zip(rows, rows[1:]):
        for k in range(7):
            j = (k + 1) % 7
            bm.faces.new((a[k], a[j], b[j], b[k]))
    bm.faces.new(rows[0]); bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, "navy", smooth=25)
    for (y0, w0, _, _, z0), (y1, w1, _, _, z1) in zip(st, st[1:]):       # rubbing strake
        for s in (-1, 1):
            beam((s * w0, y0, z0 - 0.02), (s * w1, y1, z1 - 0.02), 0.012, "dark", 6)
    box((0.44, 1.2, 0.012), (0, -0.4, 0.132), "dark", bevel=0)
    # superstructure
    side([(-.42, .13), (-.42, .32), (.2, .32), (.3, .13)], 0.4, (0, 0, 0), "navy", bevel=0.012)
    side([(-.22, .32), (-.2, .5), (.09, .5), (.17, .32)], 0.32, (0, 0, 0), "hull", bevel=0.012)
    box((0.27, 0.014, 0.075), (0, 0.137, 0.39), "glass", (R(24), 0, 0), bevel=0)
    for s in (-1, 1):
        box((0.012, 0.22, 0.07), (s * 0.161, -0.04, 0.395), "glass", bevel=0)
        for y in (-0.3, -0.12, 0.06):
            cyl(0.022, 0.012, (s * 0.196, y, 0.235), "glass", (0, R(90 * s), 0), seg=12, bevel=0)
        cyl(0.035, 0.2, (s * 0.24, -0.55, 0.17), "hazard", (R(90), 0, 0), seg=14)      # life rafts
        beam((s * 0.12, -0.12, 0.5), (0, -0.14, 0.84), 0.01, "metal", 6)
        box((0.012, 0.03, 0.02), (s * 0.17, 0.05, 0.46), "beacon_ok" if s > 0 else "beacon", bevel=0)
        bow = [(s * w * 0.93, y) for y, w, *_ in st[3:]]
        for (xa, ya), (xb, yb) in zip(bow, bow[1:]):
            za, zb = 0.15 + (ya - .3) * 0.1, 0.15 + (yb - .3) * 0.1
            beam((xa, ya, za + 0.1), (xb, yb, zb + 0.1), 0.005, "metal", 4)
            beam((xa, ya, za), (xa, ya, za + 0.1), 0.005, "metal", 4)
    beam((0, -0.14, 0.5), (0, -0.14, 0.98), 0.012, "metal", 8)
    box((0.26, 0.03, 0.02), (0, -0.14, 0.78), "dark")
    dish(0.07, (0, -0.1, 0.86), (R(-75), 0, 0))
    dome(0.055, 0.07, (0.09, -0.32, 0.32), "hull", seg=16)
    box((0.03, 0.03, 0.03), (0, -0.14, 0.98), "light", bevel=0.004)
    cyl(0.05, 0.16, (-0.07, -0.33, 0.32), "dark", (R(12), 0, 0), seg=14)
    box((0.26, 0.2, 0.06), (0, -0.78, 0.135), "hull", bevel=0.01)
    lattice((0.0, -0.95, 0.14), (0.0, -1.06, 0.42), 0.05, "metal", 4, 0.006)


def gunboat_turret():
    cyl(0.13, 0.04, (0, 0, -0.02), "dark", seg=24)
    side([(-.15, .02), (-.13, .15), (.03, .16), (.14, .08), (.14, .02)], 0.21, (0, 0, 0), "navy", bevel=0.016)
    box((0.06, 0.06, 0.06), (0, 0.13, 0.06), "dark", bevel=0.01)
    cyl(0.021, 0.18, (0, 0.15, 0.09), "metal", (R(-86), 0, 0), seg=14, bevel=0)
    cyl(0.014, 0.3, (0, 0.32, 0.1), "metal", (R(-86), 0, 0), seg=12, bevel=0)
    cyl(0.019, 0.04, (0, 0.61, 0.12), "dark", (R(-86), 0, 0), seg=12, bevel=0)
    box((0.045, 0.05, 0.03), (0.06, -0.04, 0.155), "dark", bevel=0.006)


def helicopter():
    """Fighter helicopter, origin mid-body. Main rotor at (0, 0, 0.3), tail rotor at (0.07, -1.13, 0.3)."""
    loft([(.72, .02, -.07, -.03), (.66, .06, -.12, .0), (.5, .1, -.15, .05), (.3, .125, -.155, .1), (0, .135, -.15, .14),
          (-.25, .12, -.12, .15), (-.42, .075, -.03, .13), (-.7, .045, .02, .115), (-1.1, .03, .06, .115)], "camo", power=2.6, smooth=50)
    # canopies, one above the other
    loft([(.6, .03, -.02, .0), (.5, .07, -.03, .09), (.38, .078, .0, .13), (.3, .07, .02, .135)], "glass", power=2.4)
    loft([(.31, .05, .04, .13), (.24, .078, .05, .2), (.12, .08, .06, .225), (.02, .05, .08, .2)], "glass", power=2.4)
    for y in (0.5, 0.38, 0.24, 0.12):
        box((0.165, 0.008, 0.012), (0, y, 0.09 if y > 0.3 else 0.135), "dark", bevel=0)
    # engines and mast
    for s in (-1, 1):
        loft([(.12, .035, .1, .18), (.06, .055, .08, .2), (-.24, .055, .08, .2), (-.36, .03, .1, .18)], "camo", power=3, loc=(s * 0.125, 0, 0))
        cyl(0.038, 0.03, (s * 0.125, 0.11, 0.14), "dark", (R(-90), 0, 0), seg=14, bevel=0)
        cyl(0.034, 0.08, (s * 0.14, -0.34, 0.14), "rust", (R(90), 0, R(18 * s)), seg=14, bevel=0)
        # stub wings and their pods
        side([(-.12, -.012), (-.1, .012), (.06, .014), (.1, -.004)], 0.36, (s * 0.28, 0, -0.03), "camo", bevel=0.004)
        for x, r in ((0.27, 0.047), (0.41, 0.036)):
            cyl(r, 0.32, (s * x, -0.17, -0.095), "hull", (R(-90), 0, 0), seg=16)
            cyl(r * 0.82, 0.012, (s * x, 0.146, -0.095), "dark", (R(-90), 0, 0), seg=16, bevel=0)
            box((0.014, 0.12, 0.05), (s * x, 0, -0.075), "dark", bevel=0)
        box((0.012, 0.04, 0.02), (s * 0.463, 0, -0.03), "beacon_ok" if s > 0 else "beacon", bevel=0)
        # skids
        beam((s * 0.09, 0.24, -0.13), (s * 0.19, 0.25, -0.27), 0.011, "dark", 8)
        beam((s * 0.09, -0.16, -0.11), (s * 0.19, -0.17, -0.27), 0.011, "dark", 8)
        beam((s * 0.19, 0.4, -0.262), (s * 0.19, -0.3, -0.27), 0.013, "dark", 8)
    box((0.14, 0.34, 0.09), (0, -0.05, 0.13), "camo", bevel=0.025)
    cyl(0.022, 0.12, (0, 0, 0.18), "metal", seg=12)
    # tail
    side([(-1.18, .1), (-1.24, .4), (-1.13, .4), (-.98, .1)], 0.022, (0, 0, 0), "camo", bevel=0.005)
    side([(-1.13, .02), (-1.1, .1), (-.98, .1), (-1.03, .0)], 0.02, (0, 0, 0), "camo", bevel=0.004)
    box((0.4, 0.1, 0.014), (0, -0.92, 0.09), "camo", bevel=0.004)
    box((0.034, 0.13, 0.03), (0, -1.12, 0.33), "paint", bevel=0.004)
    cyl(0.018, 0.06, (0.01, -1.13, 0.3), "dark", (0, R(90), 0), seg=10, bevel=0)
    # chin gun and sight
    cyl(0.04, 0.045, (0, 0.44, -0.185), "dark", seg=16)
    cyl(0.011, 0.3, (0, 0.46, -0.175), "metal", (R(-92), 0, 0), seg=10, bevel=0)
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=10, radius=0.036)
    add(bm, "glass", (0, 0.7, -0.09))


def helicopter_rotor():
    cyl(0.04, 0.035, (0, 0, -0.01), "dark", seg=16)
    for k in range(4):
        a = R(90 * k + 20)
        c, s = math.cos(a), math.sin(a)
        box((0.18, 0.03, 0.014), (0.11 * c, 0.11 * s, 0), "metal", (0, 0, a), bevel=0.003)
        box((0.66, 0.056, 0.007), (0.52 * c, 0.52 * s, 0.003), "dark", (R(4), 0, a), bevel=0.002)
        box((0.05, 0.057, 0.008), (0.83 * c, 0.83 * s, 0.003), "hazard", (R(4), 0, a), bevel=0)


def helicopter_tail_rotor():
    cyl(0.014, 0.02, (-0.01, 0, 0), "metal", (0, R(90), 0), seg=10, bevel=0)
    for k in range(4):
        a = R(90 * k)
        box((0.006, 0.026, 0.15), (0, 0.02 * -math.sin(a), 0.02 * math.cos(a)), "dark", (a, 0, 0), bevel=0)


def sandbags(pts, z=0.05, rows=3):
    for a, b in zip(pts, pts[1:]):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        n = max(1, int((b - a).length / 0.085))
        turn = math.atan2(b.y - a.y, b.x - a.x)
        for r in range(rows):
            for i in range(n):
                p = a.lerp(b, (i + (0.5 if r % 2 else 0.15)) / n)
                box((0.092, 0.05, 0.034), (p.x, p.y, z + r * 0.03), "sandbag", (0, 0, turn + random.uniform(-.1, .1)), bevel=0.012)


def bag_wall(a, b, rows, z=0.0, jitter=0.05):
    """Wall of big sandbags from a to b, laid like bricks."""
    a, b = Vector((*a, 0)), Vector((*b, 0))
    n = max(1, round((b - a).length / 0.15))
    turn = math.atan2(b.y - a.y, b.x - a.x)
    for r in range(rows):
        for i in range(n - r % 2):
            p = a.lerp(b, (i + (1.0 if r % 2 else 0.5)) / n)
            box((0.165, 0.105, 0.066), (p.x, p.y, z + r * 0.057), "sandbag", (0, random.uniform(-.04, .04), turn + random.uniform(-jitter, jitter)), bevel=0.024)


def nest_sides(d):
    """Walls round a hex, `d` from the middle, open at the corner at the back:
    (start, end, middle, turn) for each."""
    half = d * math.tan(R(30)) * 0.97
    for k in range(6):
        a = R(60 * k)
        out, along = Vector((math.cos(a), math.sin(a))), Vector((-math.sin(a), math.cos(a)))
        lo, hi = {4: (-half, half * 0.35), 5: (-half * 0.35, half)}.get(k, (-half, half))
        yield out * d + along * lo, out * d + along * hi, out * d + along * (lo + hi) / 2, a + R(90)


def barracks():
    pad(0.86)
    box((1.12, 0.46, 0.44), (0, -0.28, 0.05), "concrete", bevel=0.012)
    box((1.14, 0.48, 0.07), (0, -0.28, 0.05), "dark")
    poly([(-.28, 0), (.28, 0), (.28, .03), (0, .19), (-.28, .03)], 1.2, (0, -0.28, 0.49), "camo", (0, 0, R(90)), bevel=0.006)
    windows((0.86, 0.09), (0.0, -0.046, 0.36), n=8)
    for x in (-0.33, 0.33):
        windows((0.3, 0.09), (x, -0.046, 0.17), n=3)
    box((0.2, 0.16, 0.26), (0, 0.0, 0.05), "hull", bevel=0.01)
    box((0.12, 0.012, 0.2), (0, 0.083, 0.055), "dark")
    box((0.24, 0.2, 0.02), (0, 0.01, 0.31), "paint")
    box((0.1, 0.02, 0.02), (0, 0.095, 0.28), "light", bevel=0)
    for x in (-0.42, 0.2):
        cyl(0.03, 0.1, (x, -0.28, 0.65), "metal", seg=12)
    sandbags([(-0.5, 0.12), (-0.5, 0.4), (-0.28, 0.5)])
    sandbags([(0.5, 0.12), (0.5, 0.4), (0.28, 0.5)])
    for i, (x, y, t) in enumerate(((-0.36, 0.22, 8), (-0.37, 0.34, -5), (0.38, 0.2, 14))):
        box((0.14, 0.09, 0.07), (x, y, 0.05), "camo", (0, 0, R(t)), bevel=0.005)
    beam((0.36, 0.36, 0.05), (0.36, 0.36, 0.95), 0.008, "metal", 8)
    box((0.006, 0.26, 0.15), (0.36, 0.23, 0.78), "paint", (0, 0, R(9)), bevel=0)
    beam((-0.5, -0.45, 0.5), (-0.5, -0.45, 1.05), 0.005, "dark", 5)


def aircraft_factory():
    pad(2.3)
    n = 14                                                       # arched hangar, open at the front
    arc = lambda r, z: [(r * math.cos(math.pi * k / n), z + r * 0.78 * math.sin(math.pi * k / n)) for k in range(n + 1)]
    x0, y0, d = -0.35, -0.55, 2.0
    outer, inner = arc(1.12, 0.22), arc(1.06, 0.22)
    poly([(1.12, 0)] + outer + [(-1.12, 0), (-1.06, 0)] + inner[::-1] + [(1.06, 0)], d, (x0, y0, 0.05), "hull", bevel=0)
    for k in range(6):                                           # ribs
        a = arc(1.145, 0.22)
        y = y0 - d / 2 + 0.05 + k * (d - 0.1) / 5
        for p, q in zip(a, a[1:]):
            beam((x0 + p[0], y, 0.05 + p[1]), (x0 + q[0], y, 0.05 + q[1]), 0.022, "dark", 5)
    poly([(1.06, 0)] + inner + [(-1.06, 0)], 0.03, (x0, y0 - d / 2 + 0.03, 0.05), "metal", bevel=0)
    front = y0 + d / 2
    for s in (-1, 1):                                            # sliding doors, parked open
        box((0.36, 0.05, 0.84), (x0 + s * 1.02, front + 0.03, 0.05), "paint", bevel=0.006)
        box((0.3, 0.06, 0.1), (x0 + s * 1.02, front + 0.03, 0.62), "glass", bevel=0)
    box((2.2, 0.06, 0.05), (x0, front + 0.03, 0.9), "hazard")
    for x in (-0.6, 0, 0.6):                                     # work lights and parts inside
        box((0.3, 0.05, 0.03), (x0 + x, y0 + 0.3, 0.9), "light", bevel=0)
    box((0.5, 0.9, 0.12), (x0, y0 - 0.1, 0.05), "metal", bevel=0.01)
    loft([(.5, .06, .05, .12), (.3, .12, .0, .24), (-.1, .13, .0, .28), (-.3, .06, .1, .26), (-.7, .03, .16, .24)], "camo", power=2.6, loc=(x0, y0, 0.2))
    # apron
    cyl(0.6, 0.012, (-0.35, 1.18, 0.05), "dark", seg=48, bevel=0)
    for r in (0.6, 0.36):
        bm = bmesh.new()
        seg = 48
        for k in range(seg):
            a, b = k * math.tau / seg, (k + 1) * math.tau / seg
            if r < 0.5 and k % 4 == 3:
                continue
            bm.faces.new([bm.verts.new((math.cos(t) * q, math.sin(t) * q, 0)) for t, q in ((a, r), (b, r), (b, r - 0.035), (a, r - 0.035))][::1])
        add(bm, "marking", (-0.35, 1.18, 0.066))
    for k in range(8):
        a = R(45 * k + 22)
        cyl(0.016, 0.03, (-0.35 + 0.66 * math.cos(a), 1.18 + 0.66 * math.sin(a), 0.05), "beacon_ok", seg=8, bevel=0)
    # tower, fuel, clutter
    box((0.42, 0.42, 1.05), (1.25, -0.2, 0.05), "concrete", bevel=0.02)
    cyl(0.32, 0.22, (1.25, -0.2, 1.13), "glass", (0, 0, R(22.5)), r2=0.37, seg=8, bevel=0, smooth=10)
    cyl(0.33, 0.04, (1.25, -0.2, 1.09), "hull", (0, 0, R(22.5)), seg=8)
    cyl(0.41, 0.05, (1.25, -0.2, 1.35), "paint", (0, 0, R(22.5)), seg=8)
    beam((1.25, -0.2, 1.4), (1.25, -0.2, 1.95), 0.01, "metal", 6)
    box((0.03, 0.03, 0.03), (1.25, -0.2, 1.95), "beacon", bevel=0)
    dish(0.16, (1.38, -0.32, 1.44), (R(50), 0, R(-140)))
    for y in (0.55, 0.9):
        cyl(0.14, 0.62, (1.05, y, 0.22), "metal", (0, R(90), 0), seg=22)
        for x in (1.15, 1.55):
            box((0.05, 0.24, 0.12), (x, y, 0.05), "dark")
    box((0.2, 0.16, 0.24), (1.35, 1.25, 0.05), "hazard_red", bevel=0.01)
    container((0.95, -1.35, 0.05), "paint", R(80))
    flood(0.75, 1.5); flood(-1.55, 0.95)


def shipyard():
    """Front (+Y) faces the water; the slipway and piers run out over it."""
    pad(2.3)
    # assembly shed at the back
    box((2.0, 0.85, 0.75), (-0.1, -1.15, 0.05), "hull", bevel=0.012)
    poly([(-.47, 0), (.47, 0), (.47, .03), (0, .26), (-.47, .03)], 2.08, (-0.1, -1.15, 0.8), "rust", (0, 0, R(90)), bevel=0.005)
    box((2.02, 0.87, 0.12), (-0.1, -1.15, 0.04), "concrete")
    box((0.95, 0.03, 0.62), (0, -0.72, 0.05), "dark")
    windows((0.5, 0.14), (-0.8, -0.72, 0.42), n=4)
    windows((0.3, 0.14), (0.72, -0.72, 0.42), n=3)
    # slipway running down into the water
    side([(-.55, .05), (-.55, .13), (1.75, .07), (3.5, -.62), (3.5, -.9), (1.75, -.3)], 0.98, (0, 0, 0), "concrete", bevel=0)
    for s in (-1, 1):
        for a, b in (((-.5, .14), (1.75, .085)), ((1.75, .085), (3.45, -.59))):
            beam((s * 0.27, a[0], a[1]), (s * 0.27, b[0], b[1]), 0.022, "metal", 6)
        # piers on piles either side
        box((0.3, 1.7, 0.05), (s * 0.78, 2.55, 0.02), "bark", bevel=0.008)
        for y in (1.9, 2.4, 2.9, 3.3):
            for x in (0.66, 0.9):
                cyl(0.03, 0.9, (s * x, y, -0.84), "bark", seg=10, bevel=0)
        for y in (2.1, 2.7, 3.25):
            cyl(0.024, 0.06, (s * 0.67, y, 0.07), "dark", seg=10, r2=0.03, bevel=0)
        beam((s * 0.88, 3.32, 0.05), (s * 0.88, 3.32, 0.5), 0.01, "metal", 6)
        box((0.05, 0.05, 0.04), (s * 0.88, 3.32, 0.5), "beacon_ok" if s > 0 else "beacon", bevel=0)
    # hull on the slip
    for y in (-0.25, 0.25, 0.75):
        box((0.62, 0.1, 0.1), (0, y, 0.12), "bark", bevel=0.006)
    loft([(-.5, .2, .24, .46), (-.2, .24, .2, .46), (.5, .22, .2, .47), (.95, .1, .26, .5), (1.12, .015, .4, .52)], "rust", power=3.4, bevel=0, smooth=30)
    # travelling gantry over it
    for s in (-1, 1):
        for y in (0.1, 0.66):
            beam((s * 0.98, y, 0.07), (s * 0.86, 0.38, 1.5), 0.032, "hazard", 8)
        box((0.12, 0.8, 0.07), (s * 0.98, 0.38, 0.05), "dark", bevel=0.01)
        beam((s * 0.95, 0.24, 0.62), (s * 0.95, 0.52, 0.62), 0.018, "hazard", 6)
    lattice((-1.25, 0.38, 1.56), (1.25, 0.38, 1.56), 0.15, "hazard", 18, 0.014)
    box((0.22, 0.24, 0.12), (0.15, 0.38, 1.38), "paint", bevel=0.01)
    beam((0.15, 0.38, 1.38), (0.15, 0.38, 0.9), 0.006, "dark", 5)
    box((0.42, 0.16, 0.03), (0.15, 0.38, 0.86), "metal")
    box((0.2, 0.2, 0.2), (-0.98, 0.38, 1.18), "glass", bevel=0.01)
    # yard
    for i in range(4):
        box((0.7, 0.34, 0.022), (1.5, -0.1 + 0.02 * i, 0.06 + i * 0.026), "rust" if i % 2 else "metal", (0, 0, R(3 * i)), bevel=0)
    for k in range(5):
        cyl(0.035, 0.75, (-1.62 + 0.075 * k, -0.35, 0.09), "metal", (R(-90), 0, 0), seg=12, bevel=0)
    container((-1.45, 0.9, 0.05), "paint", R(100)); container((1.45, 0.75, 0.05), "hazard", R(84))
    flood(-1.55, 0.35, 1.1); flood(1.75, 0.35, 1.1)


def supply_depot():
    """Ammunition dump: crates under a net, shell racks and a loading crane."""
    pad(0.86)
    for x, y in ((-0.62, -0.5), (0.2, -0.5), (-0.62, 0.12), (0.2, 0.12)):       # canopy
        beam((x, y, 0.05), (x, y, 0.62), 0.016, "metal", 8)
    poly([(-.36, 0), (.36, 0), (.34, .03), (0, .15), (-.34, .03)], 0.92, (-0.21, -0.19, 0.6), "camo", (0, 0, R(90)), bevel=0.006)
    rng = random.Random(4)
    for i, (x, y, n) in enumerate(((-0.5, -0.38, 3), (-0.27, -0.38, 4), (-0.03, -0.38, 2), (-0.5, -0.08, 2), (-0.27, -0.1, 3), (0.05, -0.06, 1))):
        for k in range(n):
            t = R(rng.uniform(-6, 6))
            box((0.2, 0.15, 0.1), (x, y, 0.06 + 0.106 * k), "camo" if (i + k) % 3 else "sandbag", (0, 0, t), bevel=0.006)
            box((0.204, 0.03, 0.104), (x, y, 0.058 + 0.106 * k), "dark", (0, 0, t), bevel=0)
    for row in range(3):                                                          # shells in a rack
        for k in range(5 - row):
            x = 0.35 + 0.075 * k + 0.037 * row
            cyl(0.032, 0.26, (x, -0.42, 0.1 + 0.064 * row), "metal", (R(-90), 0, 0), seg=14, bevel=0)
            cyl(0.032, 0.09, (x, -0.16, 0.1 + 0.064 * row), "hazard", (R(-90), 0, 0), r2=0.006, seg=14, bevel=0)
    for y in (-0.38, -0.2):
        box((0.42, 0.03, 0.05), (0.5, y, 0.04), "dark", bevel=0)
    cyl(0.05, 0.62, (0.42, 0.22, 0.05), "hazard", seg=16)                       # crane
    beam((0.42, 0.22, 0.66), (0.0, 0.5, 0.82), 0.026, "hazard", 8)
    beam((0.42, 0.22, 0.66), (0.6, 0.1, 0.62), 0.04, "dark", 8)
    beam((0.0, 0.5, 0.82), (0.0, 0.5, 0.38), 0.005, "dark", 5)
    box((0.18, 0.14, 0.09), (0.0, 0.5, 0.29), "camo", (0, 0, R(20)), bevel=0.006)
    box((0.34, 0.34, 0.006), (0.0, 0.5, 0.052), "hazard", bevel=0)
    box((0.28, 0.28, 0.008), (0.0, 0.5, 0.053), "dark", bevel=0)
    sandbags([(-0.62, 0.34), (-0.42, 0.56), (-0.22, 0.62)])
    sandbags([(0.3, 0.6), (0.52, 0.48), (0.66, 0.2)])
    box((0.05, 0.05, 0.05), (0.42, 0.22, 0.68), "beacon_ok", bevel=0.005)


def rubble():
    """What is left of a building, one hex of it."""
    rng = random.Random(9)
    for i in range(13):
        a, d = rng.uniform(0, math.tau), 0.72 * math.sqrt(rng.random())
        s = rng.uniform(0.07, 0.2)
        stone(60 + i, (s, s * rng.uniform(.6, 1), s * rng.uniform(.4, .8)), (d * math.cos(a), d * math.sin(a), s * 0.2), "concrete" if i % 4 else "dark", 3)
    for i in range(8):
        a, d = rng.uniform(0, math.tau), rng.uniform(0.1, 0.5)
        p = Vector((d * math.cos(a), d * math.sin(a), 0.0))
        q = p + Vector((rng.uniform(-.4, .4), rng.uniform(-.4, .4), rng.uniform(0.08, 0.42)))
        beam(p, q, rng.uniform(0.012, 0.022), "rust", 6)
    for i in range(5):
        box((rng.uniform(.15, .35), rng.uniform(.12, .25), 0.014), (rng.uniform(-.45, .45), rng.uniform(-.45, .45), rng.uniform(0.02, 0.1)),
            "rust" if i % 2 else "dark", (rng.uniform(-.5, .5), rng.uniform(-.5, .5), rng.uniform(0, 3)), bevel=0)


def rocketeer():
    rifleman(launcher=True)


def tank():
    """Battle tank hull. The turret sits at (0, -0.06, 0.38)."""
    side([(-.82, .24), (-.84, .36), (-.7, .4), (.42, .4), (.86, .27), (.74, .15), (-.66, .12)], 0.5, (0, 0, 0), "camo", bevel=0.012)
    for s in (-1, 1):
        # track: a belt round the road wheels
        x = s * 0.36
        outline = [(-.78, .05), (-.88, .16), (-.84, .27), (-.7, .32), (.66, .32), (.84, .27), (.9, .18), (.74, .05), (.55, .0), (-.6, .0)]
        side(outline, 0.17, (x, 0, 0), "rubber", bevel=0.008)
        for a, b in zip(outline, outline[1:] + outline[:1]):                      # links
            a, b = Vector((0, *a)), Vector((0, *b))
            n = max(1, int((b - a).length / 0.062))
            for k in range(n):
                p = a.lerp(b, (k + 0.5) / n)
                box((0.178, 0.034, 0.014), (x, p.y, p.z - 0.007), "dark", (math.atan2(b.z - a.z, b.y - a.y), 0, 0), bevel=0)
        for y in (-0.55, -0.31, -0.07, 0.17, 0.41):
            cyl(0.105, 0.03, (s * 0.435, y, 0.115), "camo", (0, R(90 * s), 0), seg=20)
            cyl(0.035, 0.045, (s * 0.435, y, 0.115), "dark", (0, R(90 * s), 0), seg=10, bevel=0)
        for y, z in ((-0.77, 0.19), (0.77, 0.19)):
            cyl(0.075, 0.035, (s * 0.435, y, z), "dark", (0, R(90 * s), 0), seg=12)
        box((0.2, 1.5, 0.018), (s * 0.365, -0.04, 0.335), "camo", bevel=0.005)    # fenders and skirts
        for k in range(5):
            box((0.018, 0.27, 0.13), (s * 0.465, -0.6 + 0.285 * k, 0.2), "hull" if k % 2 else "camo", bevel=0.005)
        box((0.055, 0.03, 0.035), (s * 0.29, 0.72, 0.31), "light", (R(-20), 0, 0), bevel=0.004)
        box((0.04, 0.02, 0.025), (s * 0.27, -0.84, 0.31), "beacon", bevel=0.003)
        for y in (-0.5, -0.2):
            box((0.13, 0.22, 0.07), (s * 0.375, y, 0.35), "hull", bevel=0.008)
    for k in range(7):                                                            # engine deck
        box((0.42, 0.022, 0.016), (0, -0.74 + 0.045 * k, 0.4), "dark", bevel=0)
    box((0.5, 0.018, 0.06), (0, 0.62, 0.33), "hull", (R(22), 0, 0), bevel=0.004)
    for s in (-1, 1):
        cyl(0.035, 0.1, (s * 0.17, -0.82, 0.32), "rust", (R(90), 0, 0), seg=12, bevel=0)


def tank_turret():
    cyl(0.25, 0.03, (0, 0, 0), "dark", seg=32)
    loft([(-.42, .2, .04, .19), (-.3, .27, .025, .22), (.02, .29, .02, .23), (.2, .24, .03, .2), (.36, .1, .05, .15)], "camo", power=5, seg=28, smooth=30)
    for s in (-1, 1):
        side([(-.2, .04), (-.18, .18), (.05, .18), (.27, .09), (.25, .04)], 0.05, (s * 0.265, 0, 0), "hull", bevel=0.008)
        for k in range(4):
            cyl(0.014, 0.05, (s * 0.3, -0.1 + 0.036 * k, 0.12), "dark", (R(-50), 0, R(-30 * s)), seg=8, bevel=0)
    box((0.42, 0.14, 0.1), (0, -0.46, 0.07), "dark", bevel=0.012)                 # stowage
    box((0.12, 0.1, 0.1), (0, 0.32, 0.06), "dark", bevel=0.014)
    cyl(0.032, 0.72, (0, 0.34, 0.11), "camo", (R(-90), 0, 0), seg=18, bevel=0)
    cyl(0.046, 0.14, (0, 0.62, 0.11), "camo", (R(-90), 0, 0), seg=18)
    cyl(0.04, 0.07, (0, 1.03, 0.11), "dark", (R(-90), 0, 0), seg=16, bevel=0.004)
    cyl(0.075, 0.03, (0.1, -0.1, 0.225), "hull", seg=20)
    cyl(0.065, 0.02, (-0.11, -0.06, 0.225), "camo", seg=20)
    box((0.07, 0.07, 0.08), (-0.12, 0.12, 0.2), "dark", bevel=0.008)
    box((0.05, 0.006, 0.035), (-0.12, 0.158, 0.23), "glass", bevel=0)
    box((0.03, 0.12, 0.03), (0.1, -0.02, 0.3), "dark", bevel=0.004)
    cyl(0.008, 0.2, (0.1, 0.03, 0.315), "metal", (R(-90), 0, 0), seg=8, bevel=0)
    for s in (-1, 1):
        beam((s * 0.17, -0.4, 0.17), (s * 0.18, -0.46, 0.62), 0.004, "dark", 5)


def academy():
    """Research campus: laboratory, observatory, dishes and a wind tunnel."""
    pad(2.3)
    # main laboratory: two storeys, stepped back
    box((2.5, 0.85, 0.52), (0.1, -1.0, 0.05), "concrete", bevel=0.025)
    box((1.9, 0.66, 0.44), (0.1, -1.05, 0.57), "hull", bevel=0.02)
    box((2.54, 0.89, 0.06), (0.1, -1.0, 0.52), "paint", bevel=0.006)
    box((1.94, 0.7, 0.05), (0.1, -1.05, 0.99), "paint", bevel=0.006)
    windows((0.85, 0.24), (-0.65, -0.57, 0.32), n=7)
    windows((0.85, 0.24), (0.85, -0.57, 0.32), n=7)
    windows((1.7, 0.22), (0.1, -0.715, 0.8), n=13)
    roof_clutter(1.5, 0.4, 1.04, 7, 11, (0.1, -1.05))
    # entrance: glazed atrium with steps and a canopy
    box((0.5, 0.34, 0.6), (0.1, -0.5, 0.05), "glass", bevel=0.008)
    for x in (-0.15, 0.02, 0.18, 0.35):
        box((0.02, 0.36, 0.62), (x, -0.49, 0.05), "metal", bevel=0)
    box((0.66, 0.5, 0.04), (0.1, -0.42, 0.66), "paint", bevel=0.008)
    for k in range(3):
        box((0.62 - 0.0 * k, 0.1, 0.02 * (3 - k)), (0.1, -0.28 + 0.1 * k, 0.05), "concrete", bevel=0.004)
    # observatory
    cyl(0.56, 0.5, (-1.2, 0.35, 0.05), "concrete", seg=40, bevel=0.015)
    cyl(0.6, 0.07, (-1.2, 0.35, 0.53), "paint", seg=40)
    dome(0.54, 0.58, (-1.2, 0.35, 0.6), "metal", seg=40)
    for k in range(9):                                                            # open slit with the telescope in it
        a = R(12 + 9 * k)
        box((0.17, 0.09, 0.02), (-1.2, 0.35 + 0.545 * math.cos(a), 0.6 + 0.585 * math.sin(a)), "dark", (R(90) - a, 0, 0), bevel=0)
    beam((-1.2, 0.5, 0.85), (-1.2, 0.98, 1.24), 0.065, "hull", 16)
    beam((-1.2, 0.96, 1.225), (-1.2, 1.0, 1.257), 0.055, "glass", 16)
    windows((0.2, 0.18), (-1.2, 0.915, 0.32), n=2)
    # wind tunnel
    cyl(0.24, 0.4, (0.62, 0.42, 0.36), "hull", (0, R(90), 0), r2=0.15, seg=28)
    cyl(0.15, 0.4, (1.02, 0.42, 0.36), "metal", (0, R(90), 0), seg=28)
    cyl(0.15, 0.36, (1.42, 0.42, 0.36), "hull", (0, R(90), 0), r2=0.24, seg=28)
    cyl(0.2, 0.02, (0.605, 0.42, 0.36), "dark", (0, R(90), 0), seg=28, bevel=0)
    for x in (0.72, 1.22, 1.68):
        box((0.08, 0.34, 0.16), (x, 0.42, 0.05), "dark", bevel=0.008)
    box((0.16, 0.05, 0.14), (1.22, 0.58, 0.3), "glass", bevel=0)
    # dishes, tanks and a test plate
    beam((1.3, 1.05, 0.05), (1.3, 1.05, 0.5), 0.04, "metal", 10)
    dish(0.34, (1.3, 1.05, 0.5), (R(48), 0, R(-150)))
    beam((0.72, 1.4, 0.05), (0.72, 1.4, 0.34), 0.03, "metal", 10)
    dish(0.22, (0.72, 1.4, 0.34), (R(48), 0, R(-150)))
    for i in range(3):
        cyl(0.1, 0.5, (1.62, -0.85 + 0.24 * i, 0.05), "metal", seg=20)
        dome(0.1, 0.05, (1.62, -0.85 + 0.24 * i, 0.55), "metal", seg=20)
    box((0.62, 0.62, 0.014), (-0.2, 1.3, 0.045), "hazard", bevel=0)
    box((0.54, 0.54, 0.02), (-0.2, 1.3, 0.045), "dark", bevel=0)
    lattice((-0.2, 1.3, 0.06), (-0.2, 1.3, 0.75), 0.11, "metal", 6, 0.009)
    box((0.05, 0.05, 0.05), (-0.2, 1.3, 0.75), "beacon_ok", bevel=0.005)
    beam((1.0, -1.05, 1.03), (1.0, -1.05, 1.75), 0.012, "metal", 8)
    box((0.03, 0.03, 0.03), (1.0, -1.05, 1.75), "beacon", bevel=0)
    flood(-0.55, 0.85, 1.0); flood(1.75, 0.75, 1.0)
