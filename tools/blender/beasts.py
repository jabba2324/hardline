"""The animals: an attack dog and a stingray for the NeoAlliance, a war bear and a
kraken for the StarFederation. Skinned, each on joints of its own, which
src/beasts.rs moves.

Lengths are metres, in Blender's axes: +Z up, +Y the front. `shrink` brings each to
the game's units. A body is put together from round limbs that are melted into one
skin; its weights come from how near each limb is.
"""
import math

import bmesh
import bpy
import numpy as np

import kit
from details import *
from men import on, shell  # noqa: F401  `on`: what is made inside moves with this joint
from motion import SCALE

R = math.radians
NOW = None


class Beast:
    def __init__(self, scale):
        self.scale, self.joints, self.limbs, self.skin = scale, {}, [], None

    def joint(self, name, at, parent=None):
        self.joints[name] = (Vector(at), parent)

    def limb(self, bone, a, b, ra, rb=None, flat=1.0):
        """A round piece from a to b that bends with this joint; `flat` squeezes it sideways."""
        self.limbs.append((bone, np.array(a, float), np.array(b, float), ra, ra if rb is None else rb, flat))

    def depth(self, p):
        """How far each point is outside of each limb."""
        out = np.empty((len(p), len(self.limbs)))
        for k, (_, a, b, ra, rb, flat) in enumerate(self.limbs):
            squeeze = np.array([1 / flat, 1, 1])
            d = (b - a) * squeeze
            q = (p - a) * squeeze
            t = np.clip(q @ d / max(d @ d, 1e-9), 0, 1)
            out[:, k] = np.linalg.norm(q - t[:, None] * d, axis=1) - (ra + (rb - ra) * t)
        return out

    def weights(self, p, soft):
        d = self.depth(p)
        names = list(self.joints)
        w = np.zeros((len(p), len(names)))
        near = np.exp(-(d - d.min(1, keepdims=True)) / soft)
        for k, limb in enumerate(self.limbs):
            j = names.index(limb[0])
            w[:, j] = np.maximum(w[:, j], near[:, k])
        # No more than four to a point.
        w[w < np.sort(w, axis=1)[:, -4:][:, :1]] = 0
        return w / w.sum(1, keepdims=True)

    def melt(self, fine, smooth=6, bumps=None):
        """One skin over all limbs."""
        bm = bmesh.new()
        for _, a, b, ra, rb, flat in self.limbs:
            a, b = Vector(a), Vector(b)
            way = b - a
            n = max(2, int(way.length / (min(ra, rb) * 0.35 + fine)) + 1)
            turn = (way if way.length > 1e-6 else Vector((0, 0, 1))).to_track_quat("Z", "Y").to_matrix().to_4x4()
            rows, seg = [], 16
            # Round ends, and the sides between them.
            stations = [(-ra * math.cos(x), ra * math.sin(x)) for x in (0.25, 0.65, 1.1)] + [(way.length * i / n, ra + (rb - ra) * i / n) for i in range(n + 1)] + [(way.length + rb * math.cos(x), rb * math.sin(x)) for x in (1.1, 0.65, 0.25)]
            for z, r in stations:
                row = []
                for k in range(seg):
                    t = k * math.tau / seg
                    v = turn @ Vector((r * math.cos(t), r * math.sin(t), z))
                    row.append(bm.verts.new(a + Vector((v.x * flat, v.y, v.z))))
                rows.append(row)
            for p, q in zip(rows, rows[1:]):
                for k in range(seg):
                    bm.faces.new((p[k], p[(k + 1) % seg], q[(k + 1) % seg], q[k]))
            bm.faces.new(rows[0][::-1])
            bm.faces.new(rows[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        ob = self.object(bm)
        m = ob.modifiers.new("melt", "REMESH")
        m.mode, m.voxel_size = "VOXEL", fine
        s = ob.modifiers.new("smooth", "SMOOTH")
        s.factor, s.iterations = 0.5, smooth
        bm = bmesh.new()
        bm.from_object(ob, bpy.context.evaluated_depsgraph_get())
        bpy.data.objects.remove(ob)
        if bumps:
            bm.normal_update()
            for v in bm.verts:
                v.co += v.normal * bumps(v.co)
        self.skin = bm
        return self

    @staticmethod
    def object(bm):
        me = bpy.data.meshes.new("beast")
        bm.to_mesh(me)
        ob = bpy.data.objects.new("beast", me)
        bpy.context.scene.collection.objects.link(ob)
        return ob

    def wear(self, mat, tris, tint=None, where=None, cuts=(), out=0.0, rim=0.0, uv=1.0, smooth=70):
        """Put on the skin, or a coat or plate `out` from it `where` it is to be, in about
        so many triangles. `cuts`: planes (point, normal) for clean edges between what
        `where` takes and what not. `tint(point, normal)`: its colour there."""
        bm = self.skin.copy()
        for p, n in cuts:
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=p, plane_no=n)
        bm.normal_update()
        if where:
            gone = [f for f in bm.faces if not where(f.calc_center_median(), f.normal)]
            bmesh.ops.delete(bm, geom=gone, context="FACES")
        for v, n in [(v, v.normal.copy()) for v in bm.verts]:
            v.co += n * out
        ob = self.object(bm)
        m = ob.modifiers.new("less", "DECIMATE")
        m.ratio = min(1.0, tris / max(1, 2 * len(bm.faces)))
        m.use_symmetry, m.symmetry_axis = True, "X"
        low = bmesh.new()
        low.from_object(ob, bpy.context.evaluated_depsgraph_get())
        bpy.data.objects.remove(ob)
        if rim:
            edges = [e for e in low.edges if e.is_boundary]
            low.normal_update()
            normals = {x: x.normal.copy() for e in edges for x in e.verts}
            new = bmesh.ops.extrude_edge_only(low, edges=edges)["geom"]
            for x in [g for g in new if isinstance(g, bmesh.types.BMVert)]:
                near = min(normals, key=lambda o: (o.co - x.co).length_squared)
                x.co -= normals[near] * rim
        if tint:
            low.normal_update()
            layer = low.verts.layers.float_color.new("Tint")
            for v in low.verts:
                v[layer] = (*tint(v.co, v.normal), 1)
        with on(None):
            add(low, mat, smooth=smooth, uv=uv)


def level(*ys):
    """Cuts across the body at these places along it."""
    return [((0, y, 0), (0, 1, 0)) for y in ys]


def up(*zs):
    return [((0, 0, z), (0, 0, 1)) for z in zs]


def step(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def mix(a, b, k):
    return tuple(x + (y - x) * k for x, y in zip(a, b))


def noisy(size, deep, stretch=(1, 1, 1)):
    return lambda p: deep * (noise.noise(Vector((p.x * stretch[0], p.y * stretch[1], p.z * stretch[2])) / size) + 0.5 * noise.noise(Vector((p.x * stretch[0], p.y * stretch[1], p.z * stretch[2])) / size * 2.3))


def both(f):
    for s, k in (("L", -1), ("R", 1)):
        f(s, k)


def cone(a, b, r, mat, seg=6):
    """A claw, tooth or ear: from a to its point b."""
    a, b = Vector(a), Vector(b)
    way = b - a
    cyl(r, way.length, a, mat, way.to_track_quat("Z", "Y").to_euler(), r2=r * 0.08, seg=seg, bevel=0)


def dog():
    global NOW
    b = NOW = Beast(SCALE)
    j, l = b.joint, b.limb
    j("Hips", (0, -.34, .60))
    j("Spine", (0, -.10, .62), "Hips")
    j("Chest", (0, .16, .61), "Spine")
    j("Neck", (0, .32, .68), "Chest")
    j("Head", (0, .50, .88), "Neck")
    j("Jaw", (0, .53, .845), "Head")
    for i, p in enumerate([(0, -.46, .61), (0, -.57, .47), (0, -.65, .33)]):
        j(f"Tail{i + 1}", p, f"Tail{i}" if i else "Hips")
    l("Hips", (0, -.37, .565), (0, -.20, .565), .115, .112)
    l("Spine", (0, -.20, .57), (0, .0, .555), .108, .125)
    l("Chest", (0, .02, .55), (0, .26, .55), .14, .135, .86)
    l("Chest", (0, .05, .63), (0, .2, .64), .085, .08)
    l("Neck", (0, .25, .62), (0, .47, .84), .112, .078)
    l("Head", (0, .52, .892), (0, .55, .893), .082, .07)
    l("Head", (0, .58, .878), (0, .745, .85), .049, .031)
    l("Jaw", (0, .56, .842), (0, .71, .815), .032, .02)
    l("Tail1", (0, -.45, .61), (0, -.57, .47), .04, .046)
    l("Tail2", (0, -.57, .47), (0, -.65, .33), .046, .042)
    l("Tail3", (0, -.65, .33), (0, -.70, .2), .04, .016)

    def legs(s, k):
        x = k * .105
        j(s + "F1", (x, .22, .52), "Chest")
        j(s + "F2", (x, .13, .34), s + "F1")
        j(s + "F3", (x, .185, .09), s + "F2")
        l(s + "F1", (x * .9, .21, .54), (x, .13, .35), .075, .046, .8)
        l(s + "F2", (x, .13, .35), (x, .185, .1), .037, .025)
        l(s + "F3", (x, .185, .09), (x, .21, .03), .026, .028)
        l(s + "F3", (x, .21, .03), (x, .25, .024), .03, .024)
        j(s + "B1", (x, -.34, .54), "Hips")
        j(s + "B2", (x, -.24, .345), s + "B1")
        j(s + "B3", (x, -.435, .195), s + "B2")
        j(s + "B4", (x, -.41, .05), s + "B3")
        l(s + "B1", (x * .85, -.35, .54), (x, -.24, .36), .095, .055, .75)
        l(s + "B2", (x, -.24, .35), (x, -.43, .2), .05, .026)
        l(s + "B3", (x, -.435, .195), (x, -.41, .055), .024, .023)
        l(s + "B4", (x, -.40, .03), (x, -.345, .024), .029, .024)
    both(legs)
    b.melt(.0125, 5, noisy(.05, .0035, (1.6, .6, 1)))

    TAN, BLACK, PALE = (.42, .22, .095), (.030, .024, .021), (.55, .40, .25)

    def coat(p, n):
        wave = .03 * noise.noise(p * 9)
        c = mix(TAN, PALE, step(.1, -.6, n.z) * step(.3, .45, p.z) * .7)
        saddle = step(.56, .66, p.z + wave) * step(.5, .38, p.y)
        tail = step(-.44, -.5, p.y) * step(.36, .44, p.z) * step(-.3, .3, n.z + .2)
        muzzle = step(.6, .67, p.y)
        return mix(c, BLACK, max(saddle, tail, muzzle))
    b.wear("fur", 2700, coat, uv=3)
    with on("Head"):
        for k in (-1, 1):
            cone((k * .047, .505, .94), (k * .062, .49, 1.05), .041, "black_cloth", 7)
            ball(.0125, (k * .043, .605, .915), "eye", 8)
        ball(.017, (0, .772, .858), "rubber", 8, (1.1, .8, .8))
        for k in (-1, 1):
            cone((k * .02, .735, .838), (k * .019, .738, .808), .006, "tusk", 5)
    with on("Jaw"):
        for k in (-1, 1):
            cone((k * .016, .712, .825), (k * .016, .716, .85), .005, "tusk", 5)
    # Body armour, with a radio and a lamp on top.
    b.wear("armour", 420, None, lambda p, n: -.17 < p.y < .2 and p.z > .5, level(-.17, .2) + up(.5), .018, .012, smooth=50)
    b.wear("azure", 110, None, lambda p, n: -.05 < p.y < -.01, level(-.05, -.01), .025, .012)
    b.wear("azure", 110, None, lambda p, n: .08 < p.y < .115 and p.z > .5, level(.08, .115) + up(.5), .025, .012)
    way = Vector((0, .69, .72))
    lo, hi = Vector((0, .36, .735)), Vector((0, .385, .765))
    b.wear("graphite", 120, None, lambda p, n: (p - lo).dot(way) > 0 > (p - hi).dot(way) and p.z > .6, [(lo, way), (hi, way)], .01, .01)
    with on("Spine"):
        box((.085, .12, .04), (0, -.07, .705), "graphite", bevel=.008)
        box((.05, .05, .012), (0, -.07, .745), "glow_blue", bevel=.003)
        cyl(.004, .17, (.03, -.12, .735), "graphite", (R(-20), 0, 0), seg=5, bevel=0)


def bear():
    global NOW
    b = NOW = Beast(SCALE * .92)
    j, l = b.joint, b.limb
    j("Hips", (0, -.72, .98))
    j("Spine", (0, -.25, 1.06), "Hips")
    j("Chest", (0, .28, 1.04), "Spine")
    j("Neck", (0, .68, 1.1), "Chest")
    j("Head", (0, 1.0, 1.2), "Neck")
    j("Jaw", (0, 1.07, 1.1), "Head")
    j("Tail1", (0, -1.05, 1.0), "Hips")
    l("Hips", (0, -.75, .93), (0, -.45, .95), .36, .39)
    l("Spine", (0, -.45, .93), (0, .1, .93), .4, .42)
    l("Chest", (0, .1, .93), (0, .5, .95), .41, .36)
    l("Chest", (0, .22, 1.22), (0, .42, 1.2), .22, .2)
    l("Neck", (0, .52, 1.06), (0, .93, 1.17), .31, .235)
    l("Head", (0, 1.03, 1.2), (0, 1.1, 1.19), .21, .19)
    l("Head", (0, 1.16, 1.15), (0, 1.38, 1.1), .14, .1)
    l("Jaw", (0, 1.15, 1.05), (0, 1.34, 1.01), .085, .06)
    l("Tail1", (0, -1.08, 1.0), (0, -1.15, .95), .07, .05)
    both(lambda s, k: l("Head", (k * .165, 1.0, 1.375), (k * .18, .995, 1.4), .062, .055, .9))

    def legs(s, k):
        x = k * .26
        j(s + "F1", (x, .45, .9), "Chest")
        j(s + "F2", (x * 1.05, .34, .5), s + "F1")
        j(s + "F3", (x * 1.05, .42, .13), s + "F2")
        l(s + "F1", (x * .95, .42, .92), (x, .34, .52), .215, .145, .9)
        l(s + "F2", (x * 1.05, .34, .5), (x * 1.05, .41, .15), .14, .115)
        l(s + "F3", (x * 1.05, .42, .09), (x * 1.05, .58, .075), .115, .09)
        j(s + "B1", (x, -.72, .85), "Hips")
        j(s + "B2", (x * 1.05, -.5, .5), s + "B1")
        j(s + "B3", (x * 1.02, -.8, .17), s + "B2")
        l(s + "B1", (x * .92, -.72, .85), (x, -.52, .52), .27, .16, .9)
        l(s + "B2", (x * 1.05, -.52, .5), (x * 1.02, -.78, .19), .145, .105)
        l(s + "B3", (x * 1.02, -.78, .09), (x * 1.02, -.56, .07), .11, .09)
    both(legs)
    b.melt(.03, 5, lambda p, f=noisy(.11, .016, (1.5, .55, 1)), g=noisy(.04, .006): f(p) + g(p))

    BROWN, DARK, TAN = (.17, .078, .034), (.05, .025, .014), (.36, .205, .105)

    def coat(p, n):
        wave = .1 * noise.noise(p * 4)
        c = mix(BROWN, DARK, step(.75, .35, p.z + wave))
        c = mix(c, mix(BROWN, TAN, .45), step(.1, .9, n.z) * step(.9, 1.2, p.z) * .6)
        return mix(c, TAN, step(1.16, 1.28, p.y) * step(1.26, 1.14, p.z))
    b.wear("fur", 3300, coat, uv=1.4)
    with on("Head"):
        for k in (-1, 1):
            ball(.022, (k * .1, 1.245, 1.25), "eye", 8)
            cone((k * .045, 1.43, 1.05), (k * .045, 1.44, .96), .016, "tusk", 6)
        ball(.042, (0, 1.485, 1.125), "rubber", 10, (1.1, .7, .8))
    with on("Jaw"):
        for k in (-1, 1):
            cone((k * .035, 1.36, 1.03), (k * .037, 1.37, 1.105), .014, "tusk", 6)
    for s, k in (("L", -1), ("R", 1)):
        for leg, y, x in (("F3", .655, .273), ("B3", -.49, .265)):
            with on(s + leg):
                for i in range(4):
                    d = (i - 1.5) * .046
                    cone((k * x + d, y, .07), (k * x + d * 1.1, y + .065, .012), .017, "tusk", 5)
    # Iron plates over the back and the shoulders, one over the next, held by straps.
    for i, (y0, y1, low) in enumerate(((-.98, -.56, .98), (-.6, -.16, .94), (-.2, .24, .94), (.2, .6, 1.0))):
        b.wear("oxide" if i == 3 else "iron", 150, None, lambda p, n, y0=y0, y1=y1, low=low: y0 < p.y < y1 and p.z > low, level(y0, y1) + up(low), .034 + .012 * i, .03, smooth=45)
    for y0, y1 in ((-.42, -.34), (0, .08)):
        b.wear("leather", 120, None, lambda p, n: y0 < p.y < y1 and p.z < 1.05, level(y0, y1) + up(1.05), .016, .012)
    b.wear("iron", 90, None, lambda p, n: p.z > 1.27 and 1.0 < p.y < 1.22 and abs(p.x) < .13, level(1.0, 1.22) + up(1.27) + [((x, 0, 0), (1, 0, 0)) for x in (-.13, .13)], .02, .016, smooth=45)
    way = Vector((0, .97, .24))
    lo, hi = Vector((0, .71, 1.1)), Vector((0, .775, 1.12))
    b.wear("brass", 110, None, lambda p, n: (p - lo).dot(way) > 0 > (p - hi).dot(way) and p.z > .7, [(lo, way), (hi, way)], .026, .022)
    for i, y in enumerate((-.76, -.38, .02, .4)):
        top = (1.34, 1.4, 1.42, 1.5)[i]
        with on(("Hips", "Hips", "Spine", "Chest")[i]):
            for x in (-.08, .08):
                cone((x, y, top - .05), (x * 1.1, y - .05, top + .13), .035, "brass", 8)


def stingray():
    global NOW
    b = NOW = Beast(.62)
    j, l = b.joint, b.limb
    j("Body", (0, 0, 0))
    for s, k in (("L", -1), ("R", 1)):
        for i, x in enumerate((.26, .58, .9)):
            j(f"{s}W{i + 1}", (k * x, .05 - .1 * i, 0), f"{s}W{i}" if i else "Body")
    for i in range(5):
        j(f"Tail{i + 1}", (0, -.66 - .34 * i, .02), f"Tail{i}" if i else "Body")
    # The disc: how wide its edge is ahead and behind, from nose to tail.
    span, rows, cols = 1.28, 30, 44
    bm = bmesh.new()
    grid = {}
    for side in (1, -1):
        for r in range(rows + 1):
            for c in range(cols + 1):
                u = c / cols * 2 - 1
                a = abs(u)
                front = .86 * (1 - a ** 1.35) + .02 - .20 * a ** 2.4
                back = -.66 * (1 - a ** 2.0) - .24 * a ** 2.6
                t = r / rows
                y = back + (front - back) * t
                edge = (1 - a ** 2.2) ** .8 * max(0.0, math.sin(math.pi * min(1, max(0, t ** .8)))) ** .75
                body = math.exp(-(u / .2) ** 2)
                z = (.055 + .15 * body) * edge * (1 if side > 0 else .55)
                rim = r in (0, rows) or c in (0, cols)
                key = (r, c, 0 if rim else side)
                if key not in grid:
                    grid[key] = bm.verts.new((u * span, y, 0 if rim else side * z))
        for r in range(rows):
            for c in range(cols):
                f = [grid.get((q, k, side)) or grid[(q, k, 0)] for q, k in ((r, c), (r, c + 1), (r + 1, c + 1), (r + 1, c))]
                f = list(dict.fromkeys(f if side > 0 else f[::-1]))
                if len(f) > 2 and not bm.faces.get(f):
                    bm.faces.new(f)
    bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=.002)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    b.skin = bm
    l("Body", (0, .3, 0), (0, -.5, 0), .26, .2)
    for s, k in (("L", -1), ("R", 1)):
        for i, (x0, x1) in enumerate(((.3, .5), (.62, .8), (.94, 1.25))):
            l(f"{s}W{i + 1}", (k * x0, .0 - .1 * i, 0), (k * x1, -.06 - .1 * i, 0), .05)
    TOP, SPOT, PALE = (.045, .10, .16), (.20, .42, .52), (.68, .70, .66)

    def coat(p, n):
        spots = step(.18, .36, noise.noise(p * 11)) * step(.14, .3, abs(p.x))
        edge = step(.75, 1.25, abs(p.x)) * .5
        return mix(mix(TOP, SPOT, max(spots * .85, edge)), PALE, step(.05, -.25, n.z))
    b.wear("hide", 2600, coat, uv=1.5)
    # The tail, and the sting on it.
    tail = Beast(1)
    for i in range(5):
        y = -.60 - .34 * i
        r = .07 * (1 - i / 5.6)
        tail.limb("x", (0, y, .02), (0, y - .36, .02), r, r * .78)
    tail.melt(.016, 2).wear("hide", 420, lambda p, n: mix(TOP, PALE, step(0, -.5, n.z)), uv=2)
    for i in range(5):
        y = -.66 - .34 * i
        l(f"Tail{i + 1}", (0, y, .02), (0, y - .3, .02), .05, .04)
    with on("Tail3"):
        cone((0, -1.42, .05), (0, -1.86, .13), .028, "tusk", 6)
        cone((0, -1.36, .05), (0, -1.62, .11), .02, "tusk", 6)
    with on("Body"):
        for k in (-1, 1):
            ball(.048, (k * .17, .42, .115), "graphite", 12)
            ball(.026, (k * .19, .445, .135), "eye", 8)
        # The listening gear it carries.
        with at((0, -.1, .165)):
            lathe([(.15, 0), (.155, .02), (.13, .07), (.07, .1), (0, .105)], (0, 0, 0), "armour", seg=20)
            torus(.145, .012, (0, 0, .03), "azure", seg=20)
            cyl(.045, .02, (0, 0, .1), "glow_blue", seg=12, bevel=.004)
        box((.1, .22, .05), (0, -.36, .1), "graphite", bevel=.012)
        for k in (-1, 1):
            beam((k * .12, .0, .18), (k * .2, .3, .1), .012, "graphite")
            beam((k * .1, -.2, .18), (k * .17, -.45, .06), .012, "graphite")
    for s, k in (("L", -1), ("R", 1)):
        for i, x in enumerate((.42, .72)):
            with on(f"{s}W{i + 1}"):
                ball(.02, (k * x, .1 - .12 * i, .062 - .018 * i), "glow_blue", 8, (1, 1, .5))


ARMS, LINKS = 8, 6


def kraken():
    global NOW
    b = NOW = Beast(.82)
    j, l = b.joint, b.limb
    j("Body", (0, -.1, .1))
    j("Mantle", (0, -.45, .14), "Body")
    l("Mantle", (0, -.5, .16), (0, -1.0, .18), .3, .24)
    l("Mantle", (0, -1.0, .18), (0, -1.45, .14), .22, .05)
    l("Body", (0, -.12, .1), (0, -.3, .12), .25, .24)
    l("Body", (0, .05, .06), (0, .12, .05), .2, .17)
    both(lambda s, k: l("Body", (k * .2, -.08, .17), (k * .22, -.06, .17), .1, .09))
    # Fins: a fan of thin ribs with skin between them.
    for i in range(9):
        y = -.98 - .05 * i
        both(lambda s, k: l("Mantle", (k * .1, y, .17), (k * (.28 + .22 * math.sin(.35 + i * .33)), y - .1, .17), .035, .018))
    way, long = [], .27
    for i in range(ARMS):
        a = (i + .5) / ARMS * math.tau
        # Ahead, and spread like the spokes of a wheel that is pushed forward.
        side = Vector((math.cos(a), 0, math.sin(a) * .45))
        p = Vector((0, .12, .04)) + Vector((side.x * .15, 0, side.z * .2))
        d = (side * .8 + Vector((0, .8, 0))).normalized()
        for n in range(LINKS):
            j(f"A{i}{n}", p, f"A{i}{n - 1}" if n else "Body")
            q = p + d * long
            r = .088 * (1 - n / (LINKS + .6)) + .006
            l(f"A{i}{n}", p, q, r, .088 * (1 - (n + 1) / (LINKS + .6)) + .006)
            p, d = q, (d + Vector((0, .32, 0)) - side * .08).normalized()
    b.melt(.022, 3, lambda p, f=noisy(.12, .012), g=noisy(.035, .005): f(p) + g(p) if p.y < .3 else g(p) * .6)

    RED, RUST, DARK, PALE = (.24, .026, .030), (.50, .12, .04), (.055, .008, .016), (.72, .34, .26)

    def hide(p, n):
        blotch = step(.05, .4, noise.noise(p * 5) + .5 * noise.noise(p * 13))
        c = mix(mix(RED, DARK, step(-.1, .9, n.z) * .75), RUST, blotch * .7)
        if p.y > .16:
            inward = -n.dot(Vector((p.x, 0, (p.z - .04) * 2)).normalized())
            rings = .5 + .5 * math.sin(p.y * 75)
            c = mix(c, mix(PALE, RED, rings * .6), step(.25, .6, inward) * step(.16, .3, p.y))
        return c
    b.wear("hide", 6800, hide, uv=1.5)
    with on("Body"):
        for k in (-1, 1):
            ball(.062, (k * .285, -.05, .185), "eye_kraken", 14)
            ball(.03, (k * .325, -.035, .19), "rubber", 10, (.7, .5, 1.1))
    # A harness of iron bands, with a lamp.
    for y0, y1 in ((-.56, -.44), (-.95, -.86)):
        b.wear("iron", 150, None, lambda p, n: y0 < p.y < y1, level(y0, y1), .024, .022, smooth=45)
    # Brows of horn, and a crest of it.
    with on("Body"):
        for k in (-1, 1):
            for i in range(4):
                cone((k * (.27 - .05 * i), -.1 + .04 * i, .255 - .01 * i), (k * (.33 - .05 * i), -.2, .36 - .015 * i), .03, "tusk", 6)
    with on("Mantle"):
        for i in range(5):
            cone((0, -1.02 - .09 * i, .38 - .05 * i), (0, -1.12 - .1 * i, .49 - .055 * i), .035 - .003 * i, "tusk", 6)
    with on("Mantle"):
        box((.1, .42, .03), (0, -.70, .475), "wrought", (R(-2), 0, 0), bevel=.008)
        lathe([(.085, 0), (.085, .05), (.06, .08), (.06, .15), (.075, .16), (.04, .2), (0, .21)], (0, -.52, .47), "brass", seg=14)
        cyl(.064, .05, (0, -.52, .56), "glow_amber", seg=12, bevel=.004)
        for y in (-.5, -.905):
            for a in range(-70, 71, 35):
                r = .335 if y > -.9 else .29
                ball(.02, (r * math.sin(R(a)), y, .16 + r * math.cos(R(a))), "brass", 6)


MODELS = {"na_dog": dog, "sf_bear": bear, "na_stingray": stingray, "sf_kraken": kraken}


def weigh():
    """Give every part its joints' weights, as vertex groups, and its place."""
    names = list(NOW.joints)
    soft = .035 if NOW.scale < .2 else .05
    for ob in kit.parts:
        ob.data.transform(ob.matrix_world)
        ob.matrix_world = Matrix()
        bone, n = ob.get("bone", ""), len(ob.data.vertices)
        if bone:
            ob.vertex_groups.new(name=bone).add(range(n), 1.0, "REPLACE")
            continue
        w = NOW.weights(np.array([v.co for v in ob.data.vertices]), soft)
        for j in np.nonzero(w.max(0) > 0.02)[0]:
            g = ob.vertex_groups.new(name=names[j])
            for i in np.nonzero(w[:, j] > 0.02)[0]:
                g.add([int(i)], float(w[i, j]), "REPLACE")


def shrink():
    for ob in kit.parts:
        ob.data.transform(Matrix.Scale(NOW.scale, 4))


def armature():
    """The joints, which belong to each other as their names say; the game reads both."""
    data = bpy.data.armatures.new("beast")
    ob = bpy.data.objects.new("beast", data)
    bpy.context.scene.collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.mode_set(mode="EDIT")
    for n, (at_, parent) in NOW.joints.items():
        e = data.edit_bones.new(n)
        e.head = at_ * NOW.scale
        e.tail = e.head + Vector((0, 0, 0.02))
        if parent:
            e.parent = data.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    return ob
