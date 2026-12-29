"""The infantry: a human body (see motion.py) in each faction's uniform, skinned.

Lengths are metres at rest, arms at 45 degrees, in Blender's axes: +Z up, +Y the
front, the man's right at +X. `finish` shrinks him to the game's units.
"""
import contextlib

import numpy as np

import kit
import motion
from details import *
from motion import GRIP, J, NAMES, SCALE

ARMOUR, BLUE, GREY, GLOW = "armour", "azure", "graphite", "glow_blue"
IRON, BLACK, OXIDE, ORANGE, WOOD, COPPER, BRASS, AMBER = "iron", "wrought", "oxide", "orange", "timber", "copper", "brass", "glow_amber"
TURN = np.array([[-1.0, 0, 0], [0, 0, 1], [0, 1, 0]])       # from motion.py's axes
BODY = None


class Man:
    """The body, smoothed of what no uniform shows."""

    def __init__(self):
        b = motion.Body()
        self.body, self.rest = b, {n: Vector(TURN @ r) for n, r in zip(NAMES, b.rest)}
        self.v, self.w, self.quads = b.verts @ TURN.T, b.weights, np.array(b.quads)
        edges = np.unique(np.sort(np.concatenate([self.quads[:, [i, (i + 1) % 4]] for i in range(4)]), axis=1), axis=0)
        degree = np.bincount(edges.ravel(), minlength=len(self.v))[:, None]
        s = self.v.copy()
        for _ in range(14):
            total = np.zeros_like(s)
            np.add.at(total, edges[:, 0], s[edges[:, 1]])
            np.add.at(total, edges[:, 1], s[edges[:, 0]])
            s += (total / np.maximum(degree, 1) - s) * 0.5
        self.smooth = s
        a, c = s[self.quads[:, 2]] - s[self.quads[:, 0]], s[self.quads[:, 3]] - s[self.quads[:, 1]]
        n, area = np.zeros_like(s), np.cross(a, c)
        for i in range(4):
            np.add.at(n, self.quads[:, i], area)
        self.normal = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
        self.tree = None

    def on(self, *joints):
        return self.w[:, [J[j] for j in joints]].sum(1)

    def nearest(self, points):
        """The weights of the body near some points."""
        from mathutils.kdtree import KDTree
        if self.tree is None:
            self.tree = KDTree(len(self.v))
            for i, p in enumerate(self.v):
                self.tree.insert(p, i)
            self.tree.balance()
        out = np.zeros((len(points), len(NAMES)))
        for k, p in enumerate(points):
            for _, i, d in self.tree.find_n(p, 8):
                out[k] += self.w[i] / (d * d + 1e-5)
        return out / out.sum(1, keepdims=True)


def man():
    global BODY
    BODY = BODY or Man()
    return BODY


@contextlib.contextmanager
def on(bone):
    """What is made inside moves with this joint; `None` bends with the body."""
    n = len(parts)
    yield
    for ob in parts[n:]:
        ob["bone"] = bone or ""


@contextlib.contextmanager
def limb(joint, child, turn=0.0):
    """As `on`, placed along a limb: the origin is at `joint` and `child` straight below it."""
    a, b = man().rest[joint], man().rest[child]
    z = (a - b).normalized()
    y = (Vector((0, 1, 0)) - z * z.y).normalized()
    m = Matrix((y.cross(z), y, z)).transposed().to_4x4()
    kit.frames.append(kit.frames[-1] @ Matrix.Translation(a) @ m @ Matrix.Rotation(R(turn), 4, "Z"))
    with on(joint):
        yield (a - b).length
    kit.frames.pop()


class Cut:
    """Where to take a shell from: which vertices, and the planes (point, outward
    normal) that trim it cleanly."""

    def __init__(self, where, planes):
        self.where, self.planes = where, [(Vector(p), Vector(n).normalized()) for p, n in planes]

    def __call__(self, v):
        return self.where(v)


def shell(where, out, mat, tris, smooth=70, rim=0.012, folds=0.0, bone=None, flat=False):
    """A garment or plate: the body where `where(vertices)` holds, `out` metres larger,
    brought down to about `tris` triangles, with its edges turned in."""
    m = man()
    v, n = m.smooth, m.normal
    keep = where(m.v)
    out = out(m.v) if callable(out) else np.full(len(v), out)
    if folds:
        # Creases run round the limbs, deepest at the joints that bend.
        bend = np.zeros(len(v))
        for name, r in (("LShin", .16), ("RShin", .16), ("LFore", .13), ("RFore", .13), ("LThigh", .15), ("RThigh", .15), ("Spine", .14), ("LArm", .1), ("RArm", .1), ("LFoot", .2), ("RFoot", .2)):
            d = np.linalg.norm(m.v - np.array(m.rest[name]), axis=1)
            bend = np.maximum(bend, np.exp(-(d / r) ** 2))
        wave = np.array([noise.noise(Vector((p[0] * 9, p[1] * 9, p[2] * 34))) + 0.5 * noise.noise(Vector((p[0] * 21, p[1] * 21, p[2] * 50))) for p in m.v])
        out = out + folds * wave * (0.35 + bend)
    p = v + n * out[:, None]
    quads = m.quads[keep[m.quads].all(1)]
    used = np.unique(quads)
    index = {i: k for k, i in enumerate(used)}
    me = bpy.data.meshes.new("shell")
    me.from_pydata([tuple(p[i]) for i in used], [], [[index[i] for i in q] for q in quads])
    ob = bpy.data.objects.new("shell", me)
    bpy.context.scene.collection.objects.link(ob)
    for point, normal in getattr(where, "planes", ()):
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=point, plane_no=normal, clear_outer=True)
        bm.to_mesh(me)
        bm.free()
    mod = ob.modifiers.new("d", "DECIMATE")
    mod.ratio = min(1.0, tris / (2 * len(quads)))
    mod.use_symmetry, mod.symmetry_axis = True, "X"
    bm = bmesh.new()
    bm.from_object(ob, bpy.context.evaluated_depsgraph_get())
    bpy.data.objects.remove(ob)
    if rim:
        edges = [e for e in bm.edges if e.is_boundary]
        bm.normal_update()
        normals = {x: x.normal.copy() for e in edges for x in e.verts}
        new = bmesh.ops.extrude_edge_only(bm, edges=edges)["geom"]
        for x in [g for g in new if isinstance(g, bmesh.types.BMVert)]:
            near = min(normals, key=lambda o: (o.co - x.co).length_squared)
            x.co -= normals[near] * rim
    with on(bone):
        ob = add(bm, mat, smooth=18 if flat else smooth)
    return ob


def between(z0, z1, x=9.0, y0=-9.0, y1=9.0, arms=False):
    """Where to cut a shell from: heights, half width and depth, without the arms unless told."""
    def where(v, e=0.03):
        ok = (v[:, 2] > z0 - e) & (v[:, 2] < z1 + e) & (abs(v[:, 0]) < x + e) & (v[:, 1] > y0 - e) & (v[:, 1] < y1 + e)
        return ok if arms else ok & (man().on("LArm", "RArm", "LFore", "RFore", "LHand", "RHand") < 0.6)
    sides = [((0, 0, z0), (0, 0, -1)), ((0, 0, z1), (0, 0, 1)), ((x, 0, 0), (1, 0, 0)), ((-x, 0, 0), (-1, 0, 0)), ((0, y0, 0), (0, -1, 0)), ((0, y1, 0), (0, 1, 0))]
    return Cut(where, [s for s in sides if max(map(abs, s[0])) < 5])


def along(joint, child, k0, k1, front=-9.0):
    """Where to cut a sleeve from: from k0 to k1 of the way between two joints; `front`
    keeps only what is that far before the limb."""
    m = man()
    a, b = np.array(m.rest[joint]), np.array(m.rest[child])
    d = b - a
    def where(v):
        k = (v - a) @ d / (d @ d)
        side = (v - a) - k[:, None] * d
        near = np.linalg.norm(side, axis=1) < 0.16
        return (k > k0 - 0.1) & (k < k1 + 0.1) & near & (side[:, 1] > front - 0.03) & (m.on(joint, child, *{"LShin": ["LThigh"], "RShin": ["RThigh"]}.get(joint, [])) > 0.45)
    n = np.array([0, 1, 0]) - d * d[1] / (d @ d)
    return Cut(where, [(a + d * k0, -d), (a + d * k1, d)] + ([(a + n / np.linalg.norm(n) * front, -n)] if front > -5 else []))


def clothes(top, bottom, boots, gloves, loose, sole="rubber"):
    """Tunic, trousers, boots and gloves."""
    m = man()
    hands = m.on("LHand", "RHand")
    shin = 0.31
    shell(lambda v: (v[:, 2] > 0.97) & (v[:, 2] < 1.49) & (hands < 0.6) & (m.on("Head") < 0.3), lambda v: loose * (0.75 + 0.5 * m.on("LFore", "RFore")), top, 1500, folds=0.013)
    shell(lambda v: (v[:, 2] > shin - 0.02) & (v[:, 2] < 1.03) & (m.on("LArm", "RArm", "LFore", "RFore", "LHand", "RHand") < 0.2),
          lambda v: loose * (0.8 + 0.9 * np.exp(-((v[:, 2] - shin - 0.05) / 0.07) ** 2)), bottom, 1300, folds=0.014)
    shell(lambda v: (v[:, 2] < shin + 0.03) & (v[:, 2] > 0.055), 0.013, boots, 500, folds=0.004)
    shell(lambda v: (hands > 0.12), 0.006, gloves, 760, rim=0)
    for s in "LR":                                                  # boot soles and toecaps
        x = m.rest[s + "Foot"].x
        with on(s + "Foot"):
            turn = 6 if s == "R" else -6
            with at((x * 1.08, 0.045, 0), -turn):
                plan = [(.036, -.125), (.047, -.08), (.045, 0), (.058, .08), (.052, .13), (.026, .165), (-.02, .165), (-.045, .13), (-.05, .08), (-.038, 0), (-.04, -.08), (-.03, -.125)]
                prism([(p[0] * (1 if s == "R" else -1), p[1]) for p in (plan if s == "R" else plan[::-1])], 0.034, (0, 0, -0.03), sole, bevel=0.006)
                loft([(-.12, .036, 0, .10), (-.08, .046, 0, .12), (0, .045, 0, .11), (.06, .054, 0, .092), (.115, .052, 0, .076), (.15, .036, 0, .058), (.166, .012, 0.004, .035)], boots, seg=14, power=2.8)


def skirt(mat, waist, hem, wide, gap=26, folds=9):
    """The lower half of a coat, open at the front. It swings with the thighs."""
    bm = bmesh.new()
    rows, inner, n = [], [], 34
    for k in range(7):
        t = k / 6
        z = waist + (hem - waist) * t
        rx, ry = 0.175 + (wide - 0.175) * t ** 0.8, 0.135 + (wide * 0.86 - 0.135) * t ** 0.8
        out, back = [], []
        for i in range(n):
            a = R(90 + gap * t / 2 + 2 + (360 - gap * t - 4) * i / (n - 1))
            f = 1 + 0.055 * t * math.sin(folds * a) + 0.02 * t * math.sin(23 * a)
            p = Vector((math.cos(a) * rx * f, 0.035 + math.sin(a) * ry * f, z + 0.012 * t * math.sin(5 * a)))
            out.append(bm.verts.new(p))
            back.append(bm.verts.new(Vector((p.x * 0.955, 0.035 + (p.y - 0.035) * 0.955, p.z))))
        rows.append(out)
        inner.append(back)
    for g, order in ((rows, 1), (inner, -1)):
        for a, b in zip(g, g[1:]):
            for i in range(n - 1):
                bm.faces.new((a[i], b[i], b[i + 1], a[i + 1])[::order])
    for i in range(n - 1):
        bm.faces.new((rows[-1][i], inner[-1][i], inner[-1][i + 1], rows[-1][i + 1]))
    for i in (0, n - 1):
        for k in range(6):
            f = (rows[k][i], inner[k][i], inner[k + 1][i], rows[k + 1][i])
            bm.faces.new(f if i == 0 else f[::-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    with on("skirt"):
        add(bm, mat, smooth=60)


def swing(points, waist, hem):
    """The weights of a coat's skirt."""
    w = np.zeros((len(points), len(NAMES)))
    t = np.clip((waist - points[:, 2]) / (waist - hem), 0, 1)
    k = np.clip(points[:, 0] / 0.2 + 0.5, 0, 1)
    k = k * k * (3 - 2 * k)
    leg = 0.92 * np.minimum(1, t * 1.5) ** 0.8
    w[:, J["Hips"]], w[:, J["RThigh"]], w[:, J["LThigh"]] = 1 - leg, leg * k, leg * (1 - k)
    return w


# --- NeoAlliance -----------------------------------------------------------------

def carbine():
    """Angular bullpup, from its grip."""
    side([(-.29, .0), (-.29, .085), (-.2, .1), (.12, .1), (.2, .085), (.36, .08), (.36, .035), (.12, .03), (.06, .012), (-.1, .012), (-.2, -.03), (-.27, -.03)], 0.05, (0, 0, 0), GREY, bevel=0.005)
    side([(-.24, .035), (-.2, .078), (.09, .078), (.14, .045), (.05, .035)], 0.058, (0, 0, 0), ARMOUR, bevel=0.003)
    box((0.06, 0.09, 0.012), (0, 0.24, 0.052), GLOW, bevel=0)
    side([(-.02, .02), (.022, .02), (.006, -.085), (-.036, -.085)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    side([(-.13, .02), (-.07, .02), (-.085, -.12), (-.145, -.11)], 0.028, (0, 0, 0), "dark", bevel=0.004)
    cyl(0.017, 0.2, (0, 0.34, 0.06), "dark", FORWARD, seg=10, bevel=0)
    cyl(0.011, 0.16, (0, 0.5, 0.075), "metal", FORWARD, seg=8, bevel=0)
    cyl(0.018, 0.05, (0, 0.61, 0.075), "dark", FORWARD, seg=8, bevel=0.003)
    box((0.03, 0.16, 0.012), (0, 0.02, 0.1), "dark", bevel=0.002)
    box((0.036, 0.09, 0.045), (0, 0.03, 0.112), GREY, bevel=0.005)
    box((0.026, 0.006, 0.03), (0, 0.077, 0.12), GLOW, bevel=0)


def tube_na():
    """Square-shouldered rocket launcher."""
    with at((-0.02, 0, 0.0)):
        for y, r, l, mat in ((-.5, .062, .1, GREY), (-.4, .052, .95, ARMOUR), (.55, .064, .13, GREY), (.05, .056, .05, BLUE), (-.2, .056, .03, GREY)):
            cyl(r, l, (0, y, 0.15), mat, FORWARD, seg=8, bevel=0.005)
        cyl(0.04, 0.012, (0, 0.672, 0.15), "soot", FORWARD, seg=12, bevel=0)
        box((0.05, 0.16, 0.05), (-0.075, 0.1, 0.15), GREY, bevel=0.006)
        box((0.034, 0.006, 0.034), (-0.075, 0.181, 0.158), GLOW, bevel=0)
        box((0.03, 0.12, 0.05), (0, 0.0, 0.06), GREY, bevel=0.005)
        side([(.24, .11), (.28, .11), (.275, -.05), (.245, -.05)], 0.03, (-0.03, 0, 0), "rubber", bevel=0.005)
    side([(-.02, .08), (.022, .08), (.006, -.085), (-.036, -.085)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    side([(-.2, .062), (-.12, .062), (-.12, .09), (-.2, .09)], 0.09, (-0.02, 0, 0), "rubber", bevel=0.006)


def trooper_na(launcher):
    m = man()
    clothes("fatigue", "fatigue", GREY, "rubber", 0.012)
    torso = between(1.13, 1.445, 0.155)
    shell(torso, lambda v: 0.042 + 0.012 * (v[:, 1] > 0.05), ARMOUR, 210, rim=0.03, bone="Chest", flat=True)
    shell(between(0.985, 1.15), 0.026, GREY, 170, rim=0.02, bone="Spine", flat=True)
    shell(between(1.42, 1.54, 0.12), 0.028, GREY, 90, rim=0.015, bone="Neck", flat=True)
    with on("Chest"):
        side([(.15, 1.2), (.215, 1.24), (.222, 1.33), (.17, 1.42), (.13, 1.42)], 0.16, (0, -0.01, 0), ARMOUR, bevel=0.008)        # breastplate's ridge
        box((0.11, 0.012, 0.02), (0, 0.208, 1.335), BLUE, bevel=0)
        box((0.03, 0.012, 0.012), (0.055, 0.21, 1.29), GLOW, bevel=0)
        taper(0.3, 0.13, 0.36, (0, -0.155, 1.07), GREY, (0.86, 0.72), (0, 0.02), 0.03, bevel=0.01)                              # pack
        taper(0.2, 0.06, 0.22, (0, -0.225, 1.12), ARMOUR, (0.8, 0.6), (0, 0.012), 0.02, bevel=0.007)
        for z in (1.17, 1.21, 1.25):
            box((0.1, 0.008, 0.012), (0, -0.257 + (z - 1.12) * 0.1, z), GLOW, bevel=0)
        if launcher:
            for x in (-0.11, 0.11):
                cyl(0.036, 0.34, (x, -0.235, 1.06), "dark", seg=8, bevel=0.004)
                cyl(0.03, 0.09, (x, -0.235, 1.4), BLUE, seg=8, r2=0.008, bevel=0)
        else:
            beam((-0.12, -0.16, 1.4), (-0.13, -0.18, 1.78), 0.004, "dark", 5)
            box((0.03, 0.03, 0.05), (-0.12, -0.16, 1.39), "dark", bevel=0.004)
    with on("Hips"):
        for a in range(-3, 4):                                                                                                 # pouches round the belt
            t = R(90 + a * 42)
            with at((0.182 * math.cos(t), 0.028 + 0.152 * math.sin(t), 0.945), a * 42):
                box((0.075, 0.045, 0.085), (0, 0, 0), GREY if a % 2 else "rubber", bevel=0.007)
    for s, k in (("L", -1), ("R", 1)):
        with limb(s + "Arm", s + "Fore"):                                                                                      # square pauldrons
            with at((k * 0.03, 0, 0.055), lean=k * 6):
                taper(0.135, 0.185, 0.075, (0, 0, -0.02), ARMOUR, (0.62, 0.72), (-k * 0.012, 0), 0.03, bevel=0.008)
                side([(-.09, -.13), (.09, -.13), (.1, -.02), (-.1, -.02)], 0.026, (k * 0.058, 0, 0), ARMOUR, bevel=0.006)
                side([(-.03, -.132), (.03, -.132), (.033, -.02), (-.033, -.02)], 0.03, (k * 0.058, 0, 0), BLUE, bevel=0.002)
        shell(along(s + "Fore", s + "Hand", 0.18, 0.86), 0.022, ARMOUR, 56, rim=0.014, bone=s + "Fore", flat=True)
        with limb(s + "Fore", s + "Hand"):
            box((0.055, 0.06, 0.016), (0, 0.035, 0.0), GREY, bevel=0.004)
        shell(along(s + "Thigh", s + "Shin", 0.24, 0.78, 0.005), 0.032, ARMOUR, 46, rim=0.022, bone=s + "Thigh", flat=True)
        shell(along(s + "Shin", s + "Foot", 0.16, 0.86, -0.02), 0.026, ARMOUR, 56, rim=0.018, bone=s + "Shin", flat=True)
        with limb(s + "Shin", s + "Foot"):                                                                                     # knees
            side([(.045, -.075), (.092, -.045), (.1, .02), (.082, .07), (.045, .085)], 0.105, (0, 0, 0), GREY, bevel=0.01)
            box((0.05, 0.01, 0.014), (0, 0.098, -0.005), BLUE, bevel=0)
    h = m.rest["Head"]
    with on("Head"), at((h.x, h.y + 0.025, h.z + 0.065), tilt=-2):                                                             # closed helmet
        facet([(-.135, [(.045, -.05), (.07, .02), (.045, .085)]), (-.09, [(.08, -.085), (.105, .02), (.07, .125)]), (.02, [(.085, -.095), (.113, .025), (.074, .142)]),
               (.085, [(.074, -.09), (.1, .02), (.062, .122)]), (.125, [(.05, -.07), (.078, .012), (.044, .085)])], ARMOUR, 0.007)
        facet([(.07, [(.05, -.125), (.078, -.07), (.066, -.015)]), (.135, [(.036, -.115), (.056, -.07), (.05, -.02)]), (.155, [(.022, -.098), (.034, -.07), (.03, -.035)])], GREY, 0.005)
        facet([(.075, [(.097, .0), (.1035, .02), (.097, .042)]), (.128, [(.064, -.004), (.068, .017), (.06, .036)]), (.142, [(.03, -.004), (.033, .015), (.028, .032)])], GLOW, 0)
        box((0.03, 0.17, 0.014), (0, -0.02, 0.134), BLUE, bevel=0.002)
        for s in (-1, 1):
            box((0.022, 0.07, 0.06), (s * 0.108, -0.01, -0.02), GREY, bevel=0.006)
            box((0.008, 0.02, 0.02), (s * 0.12, -0.0, 0.0), GLOW, bevel=0)
    with on("Gun"), at(m.rest["Gun"]):
        (tube_na if launcher else carbine)()


# --- StarFederation --------------------------------------------------------------

def rifle_sf():
    """Long rifle with a wooden stock and a drum, from its grip."""
    side([(-.29, -.035), (-.29, .075), (-.1, .06), (.0, .075), (.1, .075), (.1, .02), (.0, .02), (-.04, -.02), (-.1, .0)], 0.042, (0, 0, 0), WOOD, bevel=0.007)
    side([(-.3, -.04), (-.285, -.04), (-.285, .08), (-.3, .08)], 0.046, (0, 0, 0), BRASS, bevel=0.003)
    side([(-.06, .03), (.14, .03), (.14, .1), (-.03, .1)], 0.048, (0, 0, 0), BLACK, bevel=0.005)
    side([(-.015, .03), (.02, .03), (-.005, -.085), (-.04, -.08)], 0.034, (0, 0, 0), WOOD, bevel=0.007)
    side([(.14, .025), (.42, .035), (.42, .07), (.14, .08)], 0.044, (0, 0, 0), WOOD, bevel=0.007)
    cyl(0.06, 0.05, (-0.025, 0.09, -0.015), BRASS, (0, R(90), 0), seg=16, bevel=0.005)
    cyl(0.02, 0.06, (-0.03, 0.09, -0.015), BLACK, (0, R(90), 0), seg=8, bevel=0)
    cyl(0.0125, 0.5, (0, 0.14, 0.085), BLACK, FORWARD, seg=8, bevel=0)
    cyl(0.02, 0.07, (0, 0.57, 0.078), COPPER, FORWARD, seg=10, r2=0.026, bevel=0.003)
    for y in (0.22, 0.38):
        cyl(0.034, 0.018, (0, y, 0.062), BRASS, FORWARD, seg=10, bevel=0.003)
    box((0.008, 0.012, 0.03), (0, 0.6, 0.095), BLACK, bevel=0)
    cyl(0.015, 0.14, (0, 0.0, 0.125), BRASS, FORWARD, seg=10, bevel=0.002)


def tube_sf():
    """Copper-banded stovepipe with a flared mouth."""
    with at((-0.02, 0, 0)):
        lathe([(.075, 0), (.055, .06), (.048, .12), (.048, .95), (.052, 1.0), (.072, 1.16), (.078, 1.18), (.05, 1.18)], (0, -0.5, 0.15), IRON, FORWARD, seg=16)
        for y in (-0.36, -0.1, 0.2, 0.44):
            cyl(0.056, 0.035, (0, y, 0.15), COPPER, FORWARD, seg=16, bevel=0.004)
        cyl(0.05, 0.01, (0, 0.672, 0.15), "soot", FORWARD, seg=14, bevel=0)
        cyl(0.02, 0.13, (-0.07, 0.05, 0.19), BRASS, FORWARD, seg=10, bevel=0.003)
        cyl(0.016, 0.004, (-0.07, 0.18, 0.19), AMBER, FORWARD, seg=10, bevel=0)
        side([(.24, .11), (.28, .11), (.275, -.05), (.245, -.05)], 0.03, (-0.03, 0, 0), WOOD, bevel=0.007)
        pipe([(0.03, -0.3, 0.2), (0.03, -0.3, 0.235), (0.03, 0.1, 0.235), (0.03, 0.12, 0.2)], 0.008, COPPER, 6)
    side([(-.02, .1), (.022, .1), (.0, -.085), (-.036, -.08)], 0.034, (0, 0, 0), WOOD, bevel=0.007)
    side([(-.2, .062), (-.12, .062), (-.12, .1), (-.2, .1)], 0.09, (-0.02, 0, 0), "leather", bevel=0.008)


def star(r, k=.42, n=5):
    return [((r if i % 2 == 0 else r * k) * math.sin(math.pi * i / n), (r if i % 2 == 0 else r * k) * math.cos(math.pi * i / n)) for i in range(2 * n)]


def trooper_sf(launcher):
    m = man()
    clothes("greatcoat", "cloth", "leather", "leather", 0.022, BLACK)
    skirt("greatcoat", 1.02, 0.53, 0.285)
    shell(between(1.41, 1.53, 0.13), 0.034, "greatcoat", 150, rim=0.02, folds=0.008)                                            # turned-up collar
    head = m.on("Head", "Neck")
    shell(lambda v: (head > 0.6) & (v[:, 2] > 1.5), 0.002, "skin", 520, rim=0)
    shell(between(1.15, 1.41, 0.15, 0.03), 0.05, IRON, 190, rim=0.03, bone="Chest", smooth=45)                                 # breastplate
    shell(between(1.0, 1.075), 0.034, "leather", 130, rim=0.012, bone="Hips")
    with on("Chest"):
        poly(star(0.052), 0.012, (0, 0.203, 1.31), ORANGE, (R(6), 0, 0), bevel=0)
        for z in (1.18, 1.395):
            rivets((-0.1, 0.185 - 0.02 * (z > 1.3), z), (0.1, 0.185 - 0.02 * (z > 1.3), z), 6, 0.008, BRASS)
        for s in (-1, 1):                                                                                                      # straps
            sweep([(s * 0.1, 0.165, 1.4), (s * 0.105, 0.11, 1.475), (s * 0.105, 0.0, 1.485), (s * 0.1, -0.1, 1.42)], 0.013, "leather", 6)
        box((0.27, 0.11, 0.27), (0, -0.165, 1.08), "leather", bevel=0.018)                                                     # pack
        box((0.28, 0.03, 0.1), (0, -0.215, 1.25), "leather", bevel=0.01)
        for x in (-0.07, 0.07):
            box((0.02, 0.012, 0.24), (x, -0.225, 1.09), BRASS if x > 0 else BLACK, bevel=0)
        if launcher:
            for x in (-0.1, 0.0, 0.1):
                cyl(0.034, 0.32, (x, -0.255, 1.1), COPPER, seg=10, bevel=0.004)
                lathe([(.036, 0), (.03, .05), (.012, .1), (0, .12)], (x, -0.255, 1.42), ORANGE, seg=10)
        else:
            cyl(0.055, 0.3, (-0.15, -0.17, 1.4), "cloth", (0, R(90), 0), seg=12, bevel=0.01)                                    # blanket roll
            for x in (-0.09, 0.09):
                cyl(0.058, 0.018, (x - 0.009, -0.17, 1.4), "leather", (0, R(90), 0), seg=12, bevel=0)
            cyl(0.045, 0.2, (0.17, -0.2, 1.1), COPPER, seg=12, bevel=0.012)                                                     # steam flask
            cyl(0.02, 0.05, (0.17, -0.2, 1.3), BRASS, seg=8, bevel=0.003)
            pipe([(0.17, -0.2, 1.33), (0.17, -0.2, 1.38), (0.12, -0.12, 1.47)], 0.009, BRASS, 6)
    with on("Hips"):
        box((0.07, 0.014, 0.055), (0, 0.2, 1.01), BRASS, bevel=0.005)
        for x in (-0.125, 0.125):
            for d in (-1, 1):
                with at((x + d * 0.024, 0.165 - abs(x + d * 0.024 - (0.1 if x > 0 else -0.1)) * 0.5, 0.965), -30 if x > 0 else 30):
                    box((0.045, 0.045, 0.075), (0, 0, 0), "leather", bevel=0.007)
        with at((-0.19, -0.06, 0.86), 80, lean=0):
            box((0.12, 0.05, 0.13), (0, 0, 0), "leather", bevel=0.012)
    for s, k in (("L", -1), ("R", 1)):
        with limb(s + "Arm", s + "Fore"):                                                                                      # lames over the shoulders
            for i in range(3):
                with at((k * (0.012 + 0.012 * i), 0, 0.052 - 0.042 * i), lean=k * (14 - 5 * i)):
                    loft([(-.088 + .004 * i, .02, -.03, .02), (-.07, .062, -.034, .026), (0, .078, -.036, .032), (.07, .062, -.034, .026), (.088 - .004 * i, .02, -.03, .02)], ORANGE if i == 0 else IRON, seg=12, power=2.6)
        shell(along(s + "Fore", s + "Hand", 0.6, 0.93), 0.03, "leather", 90, rim=0.016, bone=s + "Fore")                        # gauntlet cuffs
        shell(along(s + "Shin", s + "Foot", 0.35, 0.9), lambda v: 0.022 + 0.005 * np.sin(v[:, 2] * 190), "cloth", 330, rim=0.01, bone=s + "Shin", smooth=40)       # puttees
        with limb(s + "Shin", s + "Foot"):
            loft([(.03, .055, -.06, .06), (.07, .058, -.066, .066), (.092, .036, -.04, .045), (.098, .01, -.012, .014)], IRON, seg=12)
    h = m.rest["Head"]
    with on("Head"), at((h.x, h.y + 0.028, h.z + 0.06)):
        with at((0, -0.012, 0.028), tilt=-5):                                                                                  # kettle hat
            lathe([(.168, -.006), (.17, .0), (.13, .03), (.112, .045), (.108, .085), (.088, .122), (.045, .145), (0, .15)], (0, 0, 0), IRON, seg=22, smooth=50)
            torus(0.112, 0.009, (0, 0, 0.044), "leather", seg=20)
            box((0.014, 0.2, 0.02), (0, 0, 0.132), BLACK, bevel=0.003)
            cyl(0.013, 0.06, (0, 0, 0.145), BRASS, seg=8, r2=0.002, bevel=0)
            poly(star(0.03), 0.01, (0, 0.113, 0.085), ORANGE, (R(14), 0, 0), bevel=0)
        for s in (-1, 1):                                                                                                      # goggles and respirator
            cyl(0.031, 0.034, (s * 0.036, 0.098, 0.004), BRASS, FORWARD, seg=12, bevel=0.004)
            cyl(0.023, 0.006, (s * 0.036, 0.13, 0.004), AMBER, FORWARD, seg=12, bevel=0)
            cyl(0.026, 0.04, (s * 0.052, 0.09, -0.085), BLACK, (R(-90), 0, R(-38 * s)), seg=10, bevel=0.004)
        torus(0.098, 0.009, (0, 0.012, 0.004), "leather", seg=18)
        loft([(.05, .05, -.115, -.03), (.09, .05, -.112, -.03), (.13, .034, -.1, -.042), (.142, .016, -.088, -.055)], "leather", seg=12)
        cyl(0.02, 0.03, (0, 0.132, -0.075), BRASS, FORWARD, seg=10, bevel=0.003)
    with on("Gun"), at(m.rest["Gun"]):
        (tube_sf if launcher else rifle_sf)()


FORWARD = (R(-90), 0, 0)
MODELS = {"na_rifleman": lambda: trooper_na(False), "na_rocketeer": lambda: trooper_na(True),
          "sf_rifleman": lambda: trooper_sf(False), "sf_rocketeer": lambda: trooper_sf(True)}


def weigh():
    """Give every part its joints' weights, as vertex groups, and its place."""
    for ob in kit.parts:
        ob.data.transform(ob.matrix_world)
        ob.matrix_world = Matrix()
        bone, n = ob.get("bone", ""), len(ob.data.vertices)
        if bone in J:
            ob.vertex_groups.new(name=bone).add(range(n), 1.0, "REPLACE")
            continue
        at_ = np.array([v.co for v in ob.data.vertices])
        w = swing(at_, 1.02, 0.53) if bone == "skirt" else man().nearest(at_)
        for j in np.nonzero(w.max(0) > 0.02)[0]:
            g = ob.vertex_groups.new(name=NAMES[j])
            for i in np.nonzero(w[:, j] > 0.02)[0]:
                g.add([int(i)], float(w[i, j]), "REPLACE")


def pose(weapon, clip, frame):
    """Put the parts just made into a pose, for a picture; to be called after `weigh`."""
    m, *_ = motion.clips(man().body, weapon, only=clip)[clip]
    for ob in kit.parts:
        groups = [J[g.name] for g in ob.vertex_groups]
        p = np.array([v.co for v in ob.data.vertices]) @ TURN
        w = np.zeros((len(p), len(NAMES)))
        for v in ob.data.vertices:
            for g in v.groups:
                w[v.index, groups[g.group]] = g.weight
        w /= w.sum(1, keepdims=True)
        out = m.skin(frame, p, w) @ TURN.T
        ob.data.vertices.foreach_set("co", out.astype(np.float32).ravel())
        ob.data.update()


def shrink():
    for ob in kit.parts:
        ob.data.transform(Matrix.Scale(SCALE, 4))


def armature():
    """Only so that the exporter writes the weights: the game has the joints from motion.py."""
    data = bpy.data.armatures.new("man")
    ob = bpy.data.objects.new("man", data)
    bpy.context.scene.collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.mode_set(mode="EDIT")
    for n in NAMES:
        b = data.edit_bones.new(n)
        b.head = man().rest[n] * SCALE
        b.tail = b.head + Vector((0, 0, 0.02))
    bpy.ops.object.mode_set(mode="OBJECT")
    return ob
