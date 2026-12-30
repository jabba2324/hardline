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


# How thick what a hand holds is, half of it: the way the fingers go, and the way
# the palm faces.
GRIPS = {"hose": ((.023, .017), (.033, .032)), "pistol": ((.023, .017), (.026, .026)), "mortar": ((.023, .017), (.03, .03)), "bundle": ((.014, .014), (.036, .03)), "rifle": ((.023, .017), (.026, .026)), "launcher": ((.023, .017), (.021, .017)), "tool": ((.023, .017), (.033, .032)), "grenade": ((.014, .014), (.036, .03))}


def glove(s, weapon, mat, back=None):
    """A hand closed round what it holds, modelled where that is on the weapon and
    then taken along to the hand's joint, which is where `motion.hold` puts it."""
    m, spec = man(), motion.WEAPONS[weapon]
    f, p = m.body.palm[s]
    fingers, palm = spec["right" if s == "R" else "left"]
    way = motion.frame(fingers, palm)
    rel = TURN @ (motion.frame(f, p) @ way.T) @ TURN.T
    centre = Vector(TURN @ np.array(spec["fore"] if s == "L" else (0, 0, 0)))
    to = m.rest[s + "Hand"] + Vector(TURN @ (f * GRIP + p * 0.03))
    F, P = (Vector(TURN @ way[:, i]) for i in (2, 1))
    A = (F.cross(P) if s == "R" else P.cross(F)).normalized()                           # along the bar, to the thumb's side
    rf, rp = GRIPS[weapon][s == "L"]
    empty = weapon in motion.ONE_HANDED and s == "L"
    kit.frames.append(kit.frames[-1] @ Matrix.Translation(to) @ Matrix(rel.tolist()).to_4x4() @ Matrix.Translation(-centre))
    # Round the bar: 0 is where the palm lies, 90 where the fingers leave it, 180 across.
    spot = lambda deg, out, up: centre + A * up - P * (math.cos(R(deg)) * (rp + out)) + F * (math.sin(R(deg)) * (rf + out))
    with on(s + "Hand"):
        bm = bmesh.new()
        deep = rp + 0.002
        for x, w, t in ((-.078, .026, .026), (-.045, .04, .031), (rf * 0.55, .045, .027), (rf * 0.95, .043, .02)):      # palm, from the wrist to the knuckles
            for a in (-w, w):
                for o in (0.0, t):
                    bm.verts.new(centre + F * x + A * a - P * (deep + o - (0.006 if x > rf * .7 else 0)))
        bmesh.ops.convex_hull(bm, input=bm.verts)
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
        add(bm, mat, bevel=0.009, smooth=60)
        for i in range(4):                                                                # little finger first
            up, thick = -.034 + .0232 * i, (.0098, .0112, .0118, .0112)[i]
            trigger = i == 3 and s == "R" and weapon not in ("grenade", "bundle")
            last = 118 if trigger else (150 if empty else (215, 228, 232, 222)[i])
            n = 5 if trigger else 7
            pts = [spot(52 + (last - 52) * k / (n - 1), thick * 0.95, up + (.012 * k / (n - 1) if trigger else 0)) for k in range(n)]
            if trigger:
                pts.append(pts[-1] + F * 0.012 + P * 0.006)
            sweep(pts, thick, mat, 7)
            ball(thick * 1.02, pts[-1], mat, seg=7)
            ball(thick * 1.12, pts[0], mat, seg=7)
        root = centre - F * (rf + .026) + A * .026 - P * (rp + .012)
        tip = [root, spot(-52, .017, .046), spot(-95, .012, .056), spot(-140 if not empty else -115, .012, .06)]
        sweep(tip, .0135, mat, 7)
        ball(.0138, tip[-1], mat, seg=7); ball(.019, root, mat, seg=8)
        if back:                                                                          # a plate over the knuckles
            bm = bmesh.new()
            for x, w in ((-.04, .03), (rf * 0.6, .04)):
                for a in (-w, w):
                    for o in (.028, .038):
                        bm.verts.new(centre + F * x + A * a - P * (deep + o))
            bmesh.ops.convex_hull(bm, input=bm.verts)
            add(bm, back, bevel=0.003)
    kit.frames.pop()
    with on(s + "Hand"):                                                                  # the wrist, whichever way it bends
        ball(0.036, m.rest[s + "Hand"], mat, seg=10)


def clothes(top, bottom, boots, gloves, loose, sole="rubber", weapon="rifle", plate=None):
    """Tunic, trousers, boots and gloves."""
    m = man()
    hands = m.on("LHand", "RHand")
    shin = 0.31
    shell(lambda v: (v[:, 2] > 0.97) & (v[:, 2] < 1.49) & (hands < 0.6) & (m.on("Head") < 0.3), lambda v: loose * (0.75 + 0.5 * m.on("LFore", "RFore")), top, 1500, folds=0.013)
    shell(lambda v: (v[:, 2] > shin - 0.02) & (v[:, 2] < 1.03) & (m.on("LArm", "RArm", "LFore", "RFore", "LHand", "RHand") < 0.2),
          lambda v: loose * (0.8 + 0.9 * np.exp(-((v[:, 2] - shin - 0.05) / 0.07) ** 2)), bottom, 1300, folds=0.014)
    shell(lambda v: (v[:, 2] < shin + 0.03) & (v[:, 2] > 0.055), 0.013, boots, 500, folds=0.004)
    for s in "LR":
        glove(s, weapon, gloves, plate)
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


def cutter():
    """NeoAlliance's repair tool: a boxy emitter between two prongs."""
    side([(-.2, -.02), (-.2, .07), (.12, .08), (.16, .055), (.16, .0), (.1, -.03), (-.1, -.03)], 0.075, (0, 0, 0), "hazard", bevel=0.006)
    cyl(0.03, 0.14, (0, 0.15, 0.03), "rubber", FORWARD, seg=10, bevel=0.004)
    side([(-.21, .0), (-.21, .05), (-.1, .06), (-.1, .0)], 0.085, (0, 0, 0), GREY, bevel=0.005)
    side([(-.02, .0), (.022, .0), (.006, -.09), (-.036, -.09)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    box((0.08, 0.035, 0.07), (0, 0.29, -0.005), "hazard", bevel=0.006)
    for x in (-0.03, 0.03):
        side([(.24, .0), (.24, .055), (.44, .045), (.5, .03), (.44, .02)], 0.014, (x, 0, 0), GREY, bevel=0.003)
    cyl(0.02, 0.1, (0, 0.24, 0.03), GLOW, FORWARD, seg=8, r2=0.008, bevel=0)
    box((0.08, 0.05, 0.012), (0, 0.02, 0.075), GLOW, bevel=0)
    cyl(0.03, 0.14, (0.05, -0.1, 0.06), "dark", FORWARD, seg=8, bevel=0.004)


def trooper_na(role):
    launcher, engineer, sergeant = (role == r for r in ("rocketeer", "engineer", "sergeant"))
    dark, medic = role in ("commando", "sniper", "seal"), role == "medic"
    plate = "hazard" if engineer else GREY if dark else "marking" if medic else ARMOUR
    suit = "rubber" if role in ("commando", "seal") else "fatigue"
    m = man()
    clothes(suit, suit, GREY, "rubber", 0.012, weapon=HOLDS.get(role, "rifle"), plate=GREY)
    torso = between(1.13, 1.445, 0.155)
    shell(torso, lambda v: 0.042 + 0.012 * (v[:, 1] > 0.05), GREY if dark else "marking" if medic else ARMOUR, 210, rim=0.03, bone="Chest", flat=True)
    shell(between(0.985, 1.15), 0.026, GREY, 170, rim=0.02, bone="Spine", flat=True)
    shell(between(1.42, 1.54, 0.12), 0.028, GREY, 90, rim=0.015, bone="Neck", flat=True)
    with on("Chest"):
        side([(.15, 1.2), (.215, 1.24), (.222, 1.33), (.17, 1.42), (.13, 1.42)], 0.16, (0, -0.01, 0), GREY if dark else "marking" if medic else ARMOUR, bevel=0.008)        # breastplate's ridge
        box((0.11, 0.012, 0.02), (0, 0.208, 1.335), BLUE, bevel=0)
        box((0.03, 0.012, 0.012), (0.055, 0.21, 1.29), GLOW, bevel=0)
        taper(0.3, 0.13, 0.36, (0, -0.155, 1.07), GREY, (0.86, 0.72), (0, 0.02), 0.03, bevel=0.01)                              # pack
        if role not in elites.PACKS:
            taper(0.2, 0.06, 0.22, (0, -0.225, 1.12), ARMOUR, (0.8, 0.6), (0, 0.012), 0.02, bevel=0.007)
            for z in (1.17, 1.21, 1.25):
                box((0.1, 0.008, 0.012), (0, -0.257 + (z - 1.12) * 0.1, z), GLOW, bevel=0)
        if engineer:                                                                                                           # generator, lamp and a folded arm
            taper(0.4, 0.15, 0.3, (0, -0.27, 1.08), "hazard", (0.92, 0.85), (0, 0.01), 0.03, bevel=0.01)
            box((0.3, 0.02, 0.05), (0, -0.345, 1.2), "dark", bevel=0.004)
            for x in (-0.1, 0.0, 0.1):
                box((0.03, 0.014, 0.11), (x, -0.346, 1.12), GLOW if x == 0 else GREY, bevel=0.002)
            beam((-0.17, -0.25, 1.3), (-0.2, -0.3, 1.72), 0.016, GREY, 6)
            beam((-0.2, -0.3, 1.72), (-0.12, -0.06, 1.86), 0.012, ARMOUR, 6)
            cyl(0.022, 0.03, (-0.2, -0.315, 1.72), "dark", FORWARD, seg=8, bevel=0.003)
            box((0.06, 0.05, 0.05), (-0.11, -0.04, 1.85), GREY, bevel=0.006)
            box((0.04, 0.008, 0.03), (-0.11, -0.012, 1.845), GLOW, bevel=0)
        elif role in elites.PACKS:
            elites.PACKS[role]()
        elif launcher:
            for x in (-0.11, 0.11):
                cyl(0.036, 0.34, (x, -0.235, 1.06), "dark", seg=8, bevel=0.004)
                cyl(0.03, 0.09, (x, -0.235, 1.4), BLUE, seg=8, r2=0.008, bevel=0)
        else:
            beam((-0.12, -0.16, 1.4), (-0.13, -0.18, 1.78), 0.004, "dark", 5)
            box((0.03, 0.03, 0.05), (-0.12, -0.16, 1.39), "dark", bevel=0.004)
        if sergeant:                                                                                                           # command radio, two whips and a sash
            beam((0.12, -0.16, 1.4), (0.14, -0.2, 1.95), 0.005, "dark", 5)
            box((0.012, 0.012, 0.03), (0.14, -0.2, 1.95), GLOW, bevel=0)
            box((0.2, 0.05, 0.12), (0, -0.23, 1.36), GREY, bevel=0.008)
            box((0.13, 0.008, 0.05), (0, -0.258, 1.36), GLOW, bevel=0)
            side([(.12, 1.44), (.2, 1.4), (.236, 1.3), (.226, 1.2), (.18, 1.2), (.19, 1.3), (.15, 1.38)], 0.07, (-0.06, 0, 0), BLUE, bevel=0.004)
    elites.BOOTS.get(role, lambda: None)()
    with on("Hips"):
        for a in range(-3, 4):                                                                                                 # pouches round the belt
            t = R(90 + a * 42)
            with at((0.182 * math.cos(t), 0.028 + 0.152 * math.sin(t), 0.945), a * 42):
                box((0.075, 0.045, 0.085), (0, 0, 0), GREY if a % 2 else "rubber", bevel=0.007)
        elites.BELTS.get(role, lambda: None)()
    for s, k in (("L", -1), ("R", 1)):
        with limb(s + "Arm", s + "Fore"):                                                                                      # square pauldrons
            with at((k * 0.03, 0, 0.055), lean=k * 6):
                taper(0.135, 0.185, 0.075, (0, 0, -0.02), BLUE if sergeant else plate, (0.62, 0.72), (-k * 0.012, 0), 0.03, bevel=0.008)
                side([(-.09, -.13), (.09, -.13), (.1, -.02), (-.1, -.02)], 0.026, (k * 0.058, 0, 0), plate, bevel=0.006)
                if sergeant:                                                                                                    # chevrons, large enough for up here
                    for i in range(3):
                        side([(-.06, -.07 - .022 * i), (0, -.045 - .022 * i), (.06, -.07 - .022 * i), (.06, -.057 - .022 * i), (0, -.032 - .022 * i), (-.06, -.057 - .022 * i)], 0.034, (k * 0.06, 0, 0), GLOW, bevel=0)
                side([(-.03, -.132), (.03, -.132), (.033, -.02), (-.033, -.02)], 0.03, (k * 0.058, 0, 0), BLUE, bevel=0.002)
        shell(along(s + "Fore", s + "Hand", 0.18, 0.86), 0.022, plate, 56, rim=0.014, bone=s + "Fore", flat=True)
        with limb(s + "Fore", s + "Hand"):
            box((0.055, 0.06, 0.016), (0, 0.035, 0.0), GREY, bevel=0.004)
        shell(along(s + "Thigh", s + "Shin", 0.24, 0.78, 0.005), 0.032, plate, 46, rim=0.022, bone=s + "Thigh", flat=True)
        shell(along(s + "Shin", s + "Foot", 0.16, 0.86, -0.02), 0.026, plate, 56, rim=0.018, bone=s + "Shin", flat=True)
        with limb(s + "Shin", s + "Foot"):                                                                                     # knees
            side([(.045, -.075), (.092, -.045), (.1, .02), (.082, .07), (.045, .085)], 0.105, (0, 0, 0), GREY, bevel=0.01)
            box((0.05, 0.01, 0.014), (0, 0.098, -0.005), BLUE, bevel=0)
    h = m.rest["Head"]
    with on("Head"), at((h.x, h.y + 0.025, h.z + 0.065), tilt=-2):                                                             # closed helmet
        facet([(-.135, [(.045, -.05), (.07, .02), (.045, .085)]), (-.09, [(.08, -.085), (.105, .02), (.07, .125)]), (.02, [(.085, -.095), (.113, .025), (.074, .142)]),
               (.085, [(.074, -.09), (.1, .02), (.062, .122)]), (.125, [(.05, -.07), (.078, .012), (.044, .085)])], GREY if dark else "marking" if medic else ARMOUR, 0.007)
        facet([(.07, [(.05, -.125), (.078, -.07), (.066, -.015)]), (.135, [(.036, -.115), (.056, -.07), (.05, -.02)]), (.155, [(.022, -.098), (.034, -.07), (.03, -.035)])], GREY, 0.005)
        facet([(.075, [(.097, .0), (.1035, .02), (.097, .042)]), (.128, [(.064, -.004), (.068, .017), (.06, .036)]), (.142, [(.03, -.004), (.033, .015), (.028, .032)])], GLOW, 0)
        if sergeant:                                                                                                           # a commander's fin
            side([(-.17, .06), (-.15, .15), (-.06, .2), (.05, .185), (.09, .13), (.02, .13), (-.08, .12), (-.12, .04)], 0.022, (0, 0, 0), BLUE, bevel=0.004)
            side([(-.14, .15), (-.06, .186), (.04, .172), (.06, .15), (-.05, .155)], 0.028, (0, 0, 0), GLOW, bevel=0)
        else:
            box((0.03, 0.17, 0.014), (0, -0.02, 0.134), "hazard" if engineer else BLUE, bevel=0.002)
        elites.HEADS.get(role, lambda: None)()
        if engineer:                                                                                                           # welding shield, pushed up
            with at((0, 0.105, 0.115), tilt=52):
                taper(0.17, 0.014, 0.15, (0, 0, -0.03), GREY, (0.8, 1.0), (0, 0), 0.0, bevel=0.005)
                box((0.1, 0.008, 0.04), (0, 0.01, 0.06), "glass_na", bevel=0)
            for s in (-1, 1):
                cyl(0.026, 0.06, (s * 0.118, 0.03, 0.03), "hazard", FORWARD, seg=8, bevel=0.004)
                cyl(0.02, 0.006, (s * 0.118, 0.088, 0.03), GLOW, FORWARD, seg=8, bevel=0)
        for s in (-1, 1):
            box((0.022, 0.07, 0.06), (s * 0.108, -0.01, -0.02), GREY, bevel=0.006)
            box((0.008, 0.02, 0.02), (s * 0.12, -0.0, 0.0), GLOW, bevel=0)
    with on("Gun"), at(m.rest["Gun"]):
        ({"rocketeer": tube_na, "engineer": cutter} | elites.GUNS).get(role, carbine)()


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


def stick(at_z=0.0):
    """A stick grenade, from where the fist holds it."""
    cyl(0.013, 0.24, (0, 0, at_z - 0.13), WOOD, seg=8, bevel=0.002)
    cyl(0.02, 0.02, (0, 0, at_z - 0.14), BRASS, seg=8, bevel=0.003)
    cyl(0.038, 0.105, (0, 0, at_z + 0.075), IRON, seg=12, bevel=0.005)
    for z in (0.09, 0.15):
        cyl(0.041, 0.012, (0, 0, at_z + z), BRASS, seg=12, bevel=0.002)


def flak_gun():
    """Two short barrels with flared mouths and a drum on top, carried on the shoulder."""
    with at((-0.02, 0, 0)):
        side([(-.42, .09), (-.42, .2), (-.1, .225), (.1, .21), (.1, .1), (-.1, .085)], 0.15, (0, 0, 0), IRON, bevel=0.01)
        box((0.17, 0.05, 0.13), (0, -0.4, 0.085), COPPER, bevel=0.012)
        for x in (-0.042, 0.042):
            cyl(0.03, 0.34, (x, 0.08, 0.155), COPPER, FORWARD, seg=12, bevel=0.004)
            for y in (0.13, 0.2, 0.27, 0.34):
                cyl(0.037, 0.014, (x, y, 0.155), BLACK, FORWARD, seg=12, bevel=0.002)
            cyl(0.02, 0.22, (x, 0.4, 0.155), BLACK, FORWARD, seg=10, bevel=0)
            cyl(0.024, 0.09, (x, 0.59, 0.155), BRASS, FORWARD, seg=12, r2=0.04, bevel=0.003)
            cyl(0.03, 0.004, (x, 0.678, 0.155), "soot", FORWARD, seg=10, bevel=0)
        cyl(0.1, 0.075, (0, -0.1, 0.225), IRON, seg=18, bevel=0.008)
        cyl(0.105, 0.016, (0, -0.1, 0.255), BRASS, seg=18, bevel=0.003)
        cyl(0.03, 0.03, (0, -0.1, 0.3), BLACK, seg=8, bevel=0.004)
        torus(0.05, 0.007, (-0.1, 0.12, 0.25), BRASS, (R(90), 0, 0), seg=16)                                                      # ring sight
        beam((-0.1, 0.12, 0.17), (-0.1, 0.12, 0.2), 0.006, BRASS, 5)
        side([(.24, .11), (.28, .11), (.275, -.05), (.245, -.05)], 0.03, (-0.03, 0, 0), WOOD, bevel=0.007)
    side([(-.02, .1), (.022, .1), (.0, -.085), (-.036, -.08)], 0.034, (0, 0, 0), WOOD, bevel=0.007)
    side([(-.2, .062), (-.12, .062), (-.12, .1), (-.2, .1)], 0.09, (-0.02, 0, 0), "leather", bevel=0.008)


def torch():
    """StarFederation's repair tool: a brass blowtorch as long as an arm."""
    cyl(0.036, 0.26, (0, -0.2, 0.03), BRASS, FORWARD, seg=12, bevel=0.008)
    for y in (-0.17, -0.02):
        cyl(0.041, 0.018, (0, y, 0.03), IRON, FORWARD, seg=12, bevel=0.003)
    cyl(0.018, 0.26, (0, 0.06, 0.03), BLACK, FORWARD, seg=8, bevel=0)
    cyl(0.03, 0.12, (0, 0.18, 0.03), WOOD, FORWARD, seg=10, bevel=0.006)
    cyl(0.026, 0.14, (0, 0.34, 0.03), COPPER, FORWARD, seg=12, r2=0.04, bevel=0.004)
    cyl(0.03, 0.006, (0, 0.478, 0.03), AMBER, FORWARD, seg=12, bevel=0)
    side([(-.02, .02), (.022, .02), (.0, -.09), (-.036, -.085)], 0.032, (0, 0, 0), WOOD, bevel=0.006)
    cyl(0.028, 0.014, (0.0, -0.08, 0.075), IRON, seg=12, bevel=0.003)                                                             # gauge
    cyl(0.022, 0.004, (0.0, -0.08, 0.089), AMBER, seg=12, bevel=0)
    pipe([(0.03, 0.0, 0.03), (0.05, 0.06, 0.06), (0.045, 0.22, 0.06), (0.02, 0.34, 0.04)], 0.007, COPPER, 6)


def star(r, k=.42, n=5):
    return [((r if i % 2 == 0 else r * k) * math.sin(math.pi * i / n), (r if i % 2 == 0 else r * k) * math.cos(math.pi * i / n)) for i in range(2 * n)]


def trooper_sf(role):
    grenadier, flak, engineer = (role == r for r in ("grenadier", "flak", "engineer"))
    m = man()
    mechanic, commissar = (role == r for r in ("mechanic", "commissar"))
    fanatic, scuba = role in ("fanatic", "scuba"), role == "scuba"
    coat = {"mechanic": "canvas", "commissar": "black_cloth", "fanatic": "red_cloth", "flamer": "leather", "scuba": "rubber"}.get(role, "greatcoat")
    clothes(coat, "canvas" if mechanic else "black_cloth" if commissar else "rubber" if scuba else "cloth", BLACK if commissar else "leather", BLACK if commissar else "leather", 0.022, BLACK, HOLDS.get(role, "rifle"))
    if not (mechanic or scuba):
        skirt(coat, 1.02, 0.42 if commissar else 0.53, 0.32 if commissar else 0.285)
    shell(between(1.41, 1.53, 0.13), 0.034, "red_cloth" if commissar else coat, 150, rim=0.02, folds=0.008)                                            # turned-up collar
    head = m.on("Head", "Neck")
    shell(lambda v: (head > 0.6) & (v[:, 2] > 1.5), 0.002, "skin", 520, rim=0)
    plated = not (mechanic or commissar or fanatic)
    if plated:
        shell(between(1.15, 1.41, 0.15, 0.03), 0.05, IRON, 190, rim=0.03, bone="Chest", smooth=45)                                 # breastplate
    shell(between(1.0, 1.075), 0.034, "leather", 130, rim=0.012, bone="Hips")
    with on("Chest"):
        if plated:
            poly(star(0.052), 0.012, (0, 0.203, 1.31), ORANGE, (R(6), 0, 0), bevel=0)
        for z in (1.18, 1.395) if plated else ():
            rivets((-0.1, 0.185 - 0.02 * (z > 1.3), z), (0.1, 0.185 - 0.02 * (z > 1.3), z), 6, 0.008, BRASS)
        for s in (-1, 1):                                                                                                      # straps
            sweep([(s * 0.1, 0.165, 1.4), (s * 0.105, 0.11, 1.475), (s * 0.105, 0.0, 1.485), (s * 0.1, -0.1, 1.42)], 0.013, "leather", 6)
        if not scuba:                                                                                                          # pack
            box((0.27, 0.11, 0.27), (0, -0.165, 1.08), "leather", bevel=0.018)
            box((0.28, 0.03, 0.1), (0, -0.215, 1.25), "leather", bevel=0.01)
        for x in () if scuba else (-0.07, 0.07):
            box((0.02, 0.012, 0.24), (x, -0.225, 1.09), BRASS if x > 0 else BLACK, bevel=0)
        if role in elites.PACKS:
            elites.PACKS[role]()
        elif flak:                                                                                                             # two drums of shells
            for x in (-0.095, 0.095):
                cyl(0.085, 0.09, (x, -0.24, 1.12), IRON, FORWARD, seg=16, bevel=0.008)
                cyl(0.09, 0.02, (x, -0.21, 1.12), BRASS, FORWARD, seg=16, bevel=0.003)
                cyl(0.085, 0.09, (x, -0.24, 1.32), IRON, FORWARD, seg=16, bevel=0.008)
                cyl(0.09, 0.02, (x, -0.21, 1.32), BRASS, FORWARD, seg=16, bevel=0.003)
            for i in range(7):                                                                                                 # and a belt of them across the chest
                t = i / 6
                cyl(0.014, 0.075, (-0.13 + 0.25 * t, 0.198 - 0.05 * abs(t - .5), 1.34 - 0.2 * t), BRASS, (0, R(38), 0), seg=8, r2=0.008, bevel=0)
        elif engineer:                                                                                                         # a boiler with its chimney
            cyl(0.125, 0.34, (0, -0.26, 1.04), COPPER, seg=18, bevel=0.03)
            for z in (1.1, 1.3):
                cyl(0.13, 0.022, (0, -0.26, z), IRON, seg=18, bevel=0.003)
            cyl(0.034, 0.34, (0.08, -0.29, 1.36), BLACK, seg=10, bevel=0)
            cyl(0.05, 0.05, (0.08, -0.29, 1.68), BRASS, seg=10, r2=0.04, bevel=0.004)
            cyl(0.045, 0.016, (-0.03, -0.375, 1.22), BRASS, FORWARD, seg=14, bevel=0.003)
            cyl(0.036, 0.004, (-0.03, -0.39, 1.22), AMBER, (R(90), 0, 0), seg=14, bevel=0)
            box((0.09, 0.02, 0.05), (0, -0.378, 1.1), AMBER, bevel=0.004)
            pipe([(-0.1, -0.24, 1.36), (-0.17, -0.2, 1.47), (-0.2, -0.05, 1.4), (-0.19, 0.12, 1.25)], 0.014, "leather", 8)
        elif grenadier:                                                                                                        # as many as he can carry
            for x in (-0.12, -0.04, 0.04, 0.12):
                with at((x, -0.25, 1.32)):
                    stick()
            box((0.33, 0.08, 0.17), (0, -0.25, 1.1), WOOD, bevel=0.008)
            for z in (1.13, 1.23):
                box((0.34, 0.088, 0.016), (0, -0.25, z), IRON, bevel=0.002)
            sweep([(-0.17, 0.12, 1.42), (-0.06, 0.225, 1.3), (0.06, 0.225, 1.19), (0.17, 0.14, 1.08)], 0.02, "leather", 6)
            for i in range(4):
                t = (i + .5) / 4
                cyl(0.031, 0.075, (-0.13 + 0.26 * t, 0.222 - 0.05 * abs(t - .5), 1.345 - 0.24 * t), IRON, (0, R(20), 0), seg=10, bevel=0.005)
                cyl(0.014, 0.03, (-0.105 + 0.26 * t, 0.222 - 0.05 * abs(t - .5), 1.415 - 0.24 * t), BRASS, (0, R(20), 0), seg=8, bevel=0)
        else:
            cyl(0.055, 0.3, (-0.15, -0.17, 1.4), "cloth", (0, R(90), 0), seg=12, bevel=0.01)                                    # blanket roll
            for x in (-0.09, 0.09):
                cyl(0.058, 0.018, (x - 0.009, -0.17, 1.4), "leather", (0, R(90), 0), seg=12, bevel=0)
            cyl(0.045, 0.2, (0.17, -0.2, 1.1), COPPER, seg=12, bevel=0.012)                                                     # steam flask
            cyl(0.02, 0.05, (0.17, -0.2, 1.3), BRASS, seg=8, bevel=0.003)
            pipe([(0.17, -0.2, 1.33), (0.17, -0.2, 1.38), (0.12, -0.12, 1.47)], 0.009, BRASS, 6)
    if engineer or mechanic:                                                                                                   # his apron, and tools in his belt
        with on("Hips"):
            taper(0.27, 0.016, 0.42, (0, 0.215, 0.62), "leather", (0.95, 1.0), (0, -0.01), 0.02, bevel=0.005)
            for x, l in ((-0.08, .13), (0.0, .17), (0.07, .11)):
                box((0.018, 0.02, l), (x, 0.236, 0.9 - l), IRON if x else BRASS, bevel=0.004)
    elites.BOOTS.get(role, lambda: None)()
    with on("Hips"):
        elites.BELTS.get(role, lambda: None)()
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
                    loft([(-.088 + .004 * i, .02, -.03, .02), (-.07, .062, -.034, .026), (0, .078, -.036, .032), (.07, .062, -.034, .026), (.088 - .004 * i, .02, -.03, .02)], "leather" if engineer or mechanic or fanatic else BRASS if commissar and i == 0 else "black_cloth" if commissar else (ORANGE if i == 0 or (grenadier and i == 2) else IRON), seg=12, power=2.6)
        shell(along(s + "Fore", s + "Hand", 0.6, 0.93), 0.03, "leather", 90, rim=0.016, bone=s + "Fore")                        # gauntlet cuffs
        shell(along(s + "Shin", s + "Foot", 0.35, 0.9), lambda v: 0.022 + 0.005 * np.sin(v[:, 2] * 190), "cloth", 330, rim=0.01, bone=s + "Shin", smooth=40)       # puttees
        with limb(s + "Shin", s + "Foot"):
            loft([(.03, .055, -.06, .06), (.07, .058, -.066, .066), (.092, .036, -.04, .045), (.098, .01, -.012, .014)], IRON, seg=12)
    h = m.rest["Head"]
    with on("Head"), at((h.x, h.y + 0.028, h.z + 0.06)):
        if role in elites.HEADS:
            elites.HEADS[role]()
        elif engineer or mechanic:                                                                                             # leather cap with a lamp
            lathe([(.118, .03), (.121, .05), (.116, .09), (.092, .128), (.045, .15), (0, .154)], (0, -0.012, 0.01), "leather", seg=20, smooth=50)
            torus(0.12, 0.011, (0, -0.012, 0.05), BLACK, seg=20)
            cyl(0.034, 0.035, (0, 0.1, 0.088), BRASS, FORWARD, seg=12, bevel=0.004)
            cyl(0.027, 0.005, (0, 0.134, 0.088), AMBER, FORWARD, seg=12, bevel=0)
        else:
            with at((0, -0.012, 0.028), tilt=-5):                                                                              # kettle hat
                lathe([(.168, -.006), (.17, .0), (.13, .03), (.112, .045), (.108, .085), (.088, .122), (.045, .145), (0, .15)], (0, 0, 0), IRON, seg=22, smooth=50)
                torus(0.112, 0.009, (0, 0, 0.044), "leather", seg=20)
                box((0.014, 0.2, 0.02), (0, 0, 0.132), BLACK, bevel=0.003)
                cyl(0.013, 0.06, (0, 0, 0.145), BRASS, seg=8, r2=0.002, bevel=0)
                poly(star(0.03), 0.01, (0, 0.113, 0.085), ORANGE, (R(14), 0, 0), bevel=0)
        for s in () if role in elites.HEADS else (-1, 1):                                                                      # goggles and respirator
            cyl(0.031, 0.034, (s * 0.036, 0.098, 0.004), BRASS, FORWARD, seg=12, bevel=0.004)
            cyl(0.023, 0.006, (s * 0.036, 0.13, 0.004), AMBER, FORWARD, seg=12, bevel=0)
            cyl(0.026, 0.04, (s * 0.052, 0.09, -0.085), BLACK, (R(-90), 0, R(-38 * s)), seg=10, bevel=0.004)
        if role not in elites.HEADS:
            torus(0.098, 0.009, (0, 0.012, 0.004), "leather", seg=18)
            loft([(.05, .05, -.115, -.03), (.09, .05, -.112, -.03), (.13, .034, -.1, -.042), (.142, .016, -.088, -.055)], "leather", seg=12)
            cyl(0.02, 0.03, (0, 0.132, -0.075), BRASS, FORWARD, seg=10, bevel=0.003)
    with on("Gun"), at(m.rest["Gun"]):
        ({"grenadier": stick, "flak": flak_gun, "engineer": torch} | elites.GUNS).get(role, rifle_sf)()


FORWARD = (R(-90), 0, 0)
MODELS = {f"na_{r}": lambda r=r: trooper_na(r) for r in ("marine", "rocketeer", "engineer", "sergeant", "sniper", "medic", "jet", "cruise", "commando", "seal")}
MODELS |= {f"sf_{r}": lambda r=r: trooper_sf(r) for r in ("conscript", "grenadier", "flak", "engineer", "mechanic", "commissar", "flamer", "mortar", "fanatic", "scuba")}
MODELS |= {"na_mech": lambda: elites.mech(), "sf_cyborg": lambda: elites.cyborg()}
# The weapon each of them holds, for his picture: see WEAPONS in motion.py.
HOLDS = {"rocketeer": "launcher", "flak": "launcher", "engineer": "tool", "grenadier": "grenade", "medic": "tool", "cruise": "launcher", "mechanic": "tool",
         "commissar": "pistol", "flamer": "hose", "mortar": "mortar", "fanatic": "bundle", "scuba": "bundle", "mech": "heavy", "cyborg": "heavy"}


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


import elites      # it uses all of the above
