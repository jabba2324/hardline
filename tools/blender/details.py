"""Details both factions build with: tapering masses, plating, vents, ducts,
walkways, stencils. Things on a wall face local +Y; put them there with `kit.at`.
"""
import contextlib
import re

from mathutils.bvhtree import BVHTree

from kit import *

FWD = (R(-90), 0, 0)      # turns local +Z to the front


# How high the guns of defences turn; `attachments` in units.rs has the same.
MOUNTS = {"gatling": 0.42, "launcher": 0.4, "plasma": 0.46, "flame": 0.36, "flakgun": 0.4, "artillery": 0.38, "suppressor_post": 0.46, "autocannon_post": 0.42}


@contextlib.contextmanager
def scaled(k):
    """Everything made inside comes out `k` times as large."""
    frames.append(frames[-1] @ Matrix.Scale(k, 4))
    try:
        yield
    finally:
        frames.pop()


def lenses():
    """From tech.ron: where each model's relay mast holds its lens, and the mast's scale."""
    text = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../assets/data/tech.ron")).read()
    out = {}
    for b in re.split(r'\n            id: "', text)[1:]:
        at_, model = re.search(r"\n +lens: Some\(\(([^)]*)\)\)", b), re.search(r'\n +model: "(\w+)"', b)
        if at_ and model and "relay: true" not in b:
            x, up, back = map(float, at_.group(1).split(","))
            out[model.group(1)] = ((x, -back, up), 1.5 if "footprint: Large" in b else 1.0)
    for name, up in MOUNTS.items():                            # on the axis it turns round
        x, s = out.pop(name)
        out[name + "_turret"] = ((x[0], x[1], x[2] - up), s)
    return out


def roof(x, y, z):
    """Height of what is under a point."""
    vs, fs = [], []
    for o in parts:
        n = len(vs)
        vs += [o.matrix_world @ v.co for v in o.data.vertices]
        fs += [[n + i for i in p.vertices] for p in o.data.polygons]
    hit = BVHTree.FromPolygons(vs, fs).ray_cast(Vector((x, y, z)), Vector((0, 0, -1)))[0]
    return hit.z if hit else 0.05


def masted(models, mast):
    """Every linked building with its relay mast, standing on whatever roof is under the lens.
    `mast(h, s)` draws one at scale s round a lens at the origin, h over the roof."""
    def wrap(fn, spot, s):
        def build():
            fn()
            with at(spot):
                mast(spot[2] - roof(spot[0], spot[1], spot[2] - 0.05), s)
        return build
    return {n: wrap(f, *LENSES[n]) if n in LENSES else f for n, f in models.items()}


LENSES = lenses()


def rect(w, d, c=0.0):
    """Outline of a rectangle with its corners cut: front right, front left, back left, back right."""
    c = c if isinstance(c, tuple) else (c,) * 4
    w, d = w / 2, d / 2
    out = []
    for (sx, sy), k in zip(((1, 1), (-1, 1), (-1, -1), (1, -1)), c):
        two = [(sx * w, sy * (d - k)), (sx * (w - k), sy * d)] if k else [(sx * w, sy * d)]
        out += two if sx == sy else two[::-1]
    return out


def prism(plan, h, loc, mat, top=None, rot=(0, 0, 0), bevel=0.012, uv=1.0):
    """Solid between a plan, given anticlockwise, and another with as many corners."""
    bm = bmesh.new()
    lo = [bm.verts.new((x, y, 0)) for x, y in plan]
    hi = [bm.verts.new((x, y, h)) for x, y in (top or plan)]
    n = len(plan)
    for i in range(n):
        bm.faces.new((lo[i], lo[(i + 1) % n], hi[(i + 1) % n], hi[i]))
    bm.faces.new(lo[::-1])
    bm.faces.new(hi)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, loc, rot, bevel, uv=uv)


def taper(w, d, h, loc, mat, k=(0.85, 0.85), shift=(0, 0), c=0.0, bevel=0.012, **o):
    """Block whose top is `k` as large as its foot, moved by `shift`."""
    kx, ky = k if isinstance(k, tuple) else (k, k)
    foot = rect(w, d, c)
    return prism(foot, h, loc, mat, [(x * kx + shift[0], y * ky + shift[1]) for x, y in foot], bevel=bevel, **o)


def bolts(a, b, n, r=0.006, mat="metal"):
    """Hexagonal heads along a line on a wall."""
    a, b = Vector(a), Vector(b)
    bm = bmesh.new()
    for i in range(n):
        p = a.lerp(b, i / max(1, n - 1))
        bmesh.ops.create_cone(bm, cap_ends=True, segments=6, radius1=r, radius2=r * 0.8, depth=r,
                              matrix=Matrix.Translation(p + Vector((0, r / 2, 0))) @ Euler(FWD).to_matrix().to_4x4())
    add(bm, mat, uv=0)


def plating(w, h, nx, nz, mat, seed=0, t=0.02, gap=0.012, skip=0.0, alt=None, bolt=None):
    """Separate plates over a wall, standing off it by different amounts."""
    rng = random.Random(seed)
    xs = [0] + sorted((i + rng.uniform(-.18, .18)) / nx for i in range(1, nx)) + [1]
    for i in range(nx):
        zs = [0] + sorted((j + rng.uniform(-.2, .2)) / nz for j in range(1, nz)) + [1]
        for j in range(nz):
            if rng.random() < skip:
                continue
            x0, x1, z0, z1 = w * (xs[i] - .5) + gap / 2, w * (xs[i + 1] - .5) - gap / 2, h * zs[j] + gap / 2, h * zs[j + 1] - gap / 2
            d = t * rng.uniform(.6, 1.3)
            box((x1 - x0, d, z1 - z0), ((x0 + x1) / 2, d / 2, z0), alt if alt and rng.random() < .16 else mat, bevel=0.005)
            if bolt and x1 - x0 > .08 and z1 - z0 > .08:
                for z in (z0 + .02, z1 - .02):
                    bolts((x0 + .02, d, z), (x1 - .02, d, z), 2, .006, bolt)


def louvre(w, h, n=6, mat="dark", frame="metal"):
    """Slatted vent on a wall."""
    box((w, 0.012, h), (0, 0.004, 0), "soot", bevel=0)
    for i in range(n):
        box((w * 0.94, 0.028, 0.006), (0, 0.016, h * (i + 0.5) / n), mat, (R(-38), 0, 0), bevel=0)
    for x in (-w / 2, w / 2):
        box((0.014, 0.034, h + 0.014), (x, 0.014, -0.007), frame, bevel=0.003)
    for z in (-0.007, h - 0.007):
        box((w, 0.034, 0.014), (0, 0.014, z), frame, bevel=0.003)


def fan(r, mat="metal"):
    """Extractor lying on a roof."""
    cyl(r, r * 0.45, (0, 0, 0), mat, seg=20, bevel=0.006)
    cyl(r * 0.86, 0.004, (0, 0, r * 0.45), "soot", seg=20, bevel=0)
    for k in range(5):
        a = math.tau * k / 5
        box((r * 0.7, r * 0.3, 0.004), (r * 0.42 * math.cos(a), r * 0.42 * math.sin(a), r * 0.45 + 0.004), "dark", (R(14), 0, a), bevel=0)
    for k in range(3):
        a = math.pi * k / 3
        d = Vector((math.cos(a), math.sin(a), 0)) * r * 0.92
        beam(Vector((0, 0, r * 0.45 + 0.016)) - d, Vector((0, 0, r * 0.45 + 0.016)) + d, 0.004, mat, 4)
    cyl(r * 0.2, 0.02, (0, 0, r * 0.45), mat, seg=10, bevel=0)


def cooler(w=0.26, d=0.18, h=0.15, mat="metal"):
    """Air conditioner: a cabinet on feet, slatted, a fan on top."""
    for x in (-w * 0.4, w * 0.4):
        box((0.02, d, 0.02), (x, 0, 0), "dark", bevel=0)
    box((w, d, h), (0, 0, 0.02), mat, bevel=0.008)
    with at((0, d / 2, 0.04)):
        louvre(w * 0.8, h * 0.65, 5)
    with at((0, 0, h + 0.02)):
        fan(min(w, d) * 0.38)


def trunk(pts, w, h, mat="metal"):
    """Rectangular duct along level or upright runs, banded where sheets join."""
    for a, b in zip(pts, pts[1:]):
        a, b = Vector(a), Vector(b)
        d = b - a
        lo = Vector(map(min, a, b)) - Vector((w / 2, w / 2, h / 2))
        hi = Vector(map(max, a, b)) + Vector((w / 2, w / 2, h / 2))
        size = hi - lo
        box(size, ((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z), mat, bevel=0.006)
        ax = max(range(3), key=lambda i: abs(d[i]))
        n = max(1, int(abs(d[ax]) / 0.22))
        for i in range(n + 1):
            p = a.lerp(b, i / n)
            s = [w + 0.018, w + 0.018, h + 0.018]
            s[ax] = 0.012
            box(s, (p.x, p.y, p.z - s[2] / 2), mat, bevel=0)


def ladder(h, w=0.09, mat="metal", cage=False):
    for x in (-w / 2, w / 2):
        beam((x, 0.035, 0), (x, 0.035, h + 0.06), 0.005, mat, 4)
    for i in range(int(h / 0.05)):
        beam((-w / 2, 0.035, 0.04 + 0.05 * i), (w / 2, 0.035, 0.04 + 0.05 * i), 0.0035, mat, 4)
    if cage:
        for i in range(int((h - 0.3) / 0.16) + 1):
            torus(0.065, 0.0035, (0, 0.06, 0.3 + 0.16 * i), mat, seg=12)


def walkway(pts, z, w=0.16, mat="metal", rail="metal", legs=0.0, sides=(1, -1)):
    """Grated gangway with handrails; `legs` is how far down it is propped."""
    for a, b in zip(pts, pts[1:]):
        a, b = Vector((*a, z)), Vector((*b, z))
        d = b - a
        with at((a + b) / 2, math.degrees(math.atan2(d.y, d.x))):
            n = d.length + w * 0.98
            box((n, w, 0.014), (0, 0, -0.014), "tread", bevel=0, uv=2.0)
            for s in (-1, 1):
                box((n, 0.012, 0.035), (0, s * w / 2, -0.03), mat, bevel=0)
                if s in sides:
                    railing([(-n / 2, s * w / 2), (n / 2, s * w / 2)], 0, 0.11, rail)
            if legs:
                for x in (-d.length / 2, d.length / 2):
                    for s in (-1, 1):
                        beam((x, s * w * 0.45, -0.02), (x, s * w * 0.45, -legs), 0.01, mat, 4)
                    beam((x, -w * 0.45, -legs * 0.9), (x, w * 0.45, -0.05), 0.006, mat, 4)


def stencil(text, size, mat="marking", loc=(0, 0, 0), rot=(R(90), 0, R(180)), turn=0.0):
    """Lettering, by default on a wall that faces +Y."""
    c = bpy.data.curves.new("t", "FONT")
    c.body, c.size, c.align_x, c.align_y, c.resolution_u, c.extrude = text, size, "CENTER", "CENTER", 2, 0.0015
    o = bpy.data.objects.new("t", c)
    me = bpy.data.meshes.new_from_object(o)
    bm = bmesh.new()
    bm.from_mesh(me)
    bpy.data.objects.remove(o)
    bmesh.ops.rotate(bm, matrix=Matrix.Rotation(R(turn), 3, "Z"), verts=bm.verts)
    add(bm, mat, loc, rot)


def shutter(w, h, mat="corrugated", frame="dark", n=9, lamp="light", number=None):
    """Roller door in a deep frame."""
    box((w, 0.03, h), (0, 0, 0), mat, bevel=0)
    for i in range(1, n):
        box((w, 0.042, h / n * 0.32), (0, 0, h * i / n), mat, bevel=0)
    for s in (-1, 1):
        box((0.05, 0.11, h + 0.05), (s * (w / 2 + 0.025), 0.02, 0), frame, bevel=0.006)
    box((w + 0.14, 0.14, 0.06), (0, 0.03, h), frame, bevel=0.008)
    if lamp:
        box((w * 0.5, 0.012, 0.018), (0, 0.105, h + 0.02), lamp, bevel=0)
    if number:
        stencil(number, h * 0.42, "marking", (0, 0.028, h * 0.55))


def mast(h, r=0.012, mat="metal", bars=3, tip="beacon"):
    """Aerial with cross-pieces and a lamp."""
    beam((0, 0, 0), (0, 0, h * 0.6), r, mat, 8)
    beam((0, 0, h * 0.6), (0, 0, h), r * 0.5, mat, 6)
    for i in range(bars):
        z, w = h * (0.45 + 0.14 * i), 0.09 - 0.018 * i
        beam((-w, 0, z), (w, 0, z), r * 0.4, mat, 4)
        for s in (-1, 1):
            beam((s * w, 0, z - 0.03), (s * w, 0, z + 0.05), r * 0.35, mat, 4)
    if tip:
        ball(0.013, (0, 0, h), tip, 8)


def aerial(r, mat="metal"):
    """Dish on a post, looking up to the front."""
    cyl(0.02, r * 1.1, (0, 0, 0), "dark", seg=10)
    with at((0, 0, r * 1.2), tilt=-52):
        lathe([(0.03, -0.03), (r * 0.5, 0), (r * 0.85, r * 0.16), (r, r * 0.3), (r * 0.97, r * 0.31), (r * 0.8, r * 0.19), (r * 0.45, 0.03), (0.0, 0.02)], (0, 0, 0), mat, seg=24)
        for k in range(3):
            a = R(120 * k)
            beam((r * 0.8 * math.cos(a), r * 0.8 * math.sin(a), r * 0.2), (0, 0, r * 0.75), 0.004, "dark", 4)
        cyl(0.018, 0.05, (0, 0, r * 0.7), "dark", seg=8)


def drum(x, y, z=0.05, mat="azure", r=0.06, h=0.16):
    cyl(r, h, (x, y, z), mat, seg=14, bevel=0.004)
    for k in (0.33, 0.66):
        cyl(r * 1.05, 0.008, (x, y, z + h * k), mat, seg=14, bevel=0)
    cyl(r * 0.85, 0.004, (x, y, z + h - 0.002), "dark", seg=12, bevel=0)


def ammo_box(x, y, z, s, turn=0.0, mat="dark", band="metal"):
    with at((x, y, z), turn):
        box((s, s * 0.62, s * 0.5), (0, 0, 0), mat, bevel=0.006)
        box((s * 1.03, s * 0.65, s * 0.09), (0, 0, s * 0.38), mat, bevel=0.004)
        for k in (-0.3, 0.3):
            box((s * 0.08, s * 0.67, s * 0.52), (k * s, 0, 0), band, bevel=0)


def track(r=0.17, y0=-0.62, y1=0.62, z1=0.36, w=0.2, x=0.38, rollers=6, mat="dark", wheel="metal", shoe=0.062, guard=None):
    """A crawler track with road wheels, sprocket and return rollers, on both sides."""
    top, low = z1, 0.02
    out = [(y0 + .02, low), (y0 - r * 0.8, low + r * 0.55), (y0 - r * 0.95, low + r * 1.15), (y0 - r * 0.45, top), (y1 + r * 0.45, top), (y1 + r * 0.98, low + r * 1.2), (y1 + r * 0.8, low + r * 0.6), (y1 - .02, low)]
    for s in (-1, 1):
        for a, b in zip(out, out[1:] + out[:1]):
            a, b = Vector((0, *a)), Vector((0, *b))
            n = max(1, round((b - a).length / shoe))
            tilt = math.atan2(b.z - a.z, b.y - a.y)
            for k in range(n):
                p = a.lerp(b, (k + 0.5) / n)
                step = (b - a).length / n
                box((w, step * 0.86, 0.018), (s * x, p.y, p.z - 0.009), mat, (tilt, 0, 0), bevel=0)
                box((w * 0.98, step * 0.22, 0.03), (s * x, p.y, p.z - 0.015), mat, (tilt, 0, 0), bevel=0)
        q = (0, R(90), 0)
        wr = (z1 - low) * 0.31
        for i in range(rollers):
            y = y0 + (y1 - y0) * i / (rollers - 1)
            cyl(wr, w * 0.8, (s * x - w * 0.4, y, low + 0.018 + wr), wheel, q, seg=18, bevel=0.006)
            cyl(wr * 0.68, w * 0.84, (s * x - w * 0.42, y, low + 0.018 + wr), mat, q, seg=16, bevel=0)
            cyl(wr * 0.28, w * 0.92, (s * x - w * 0.46, y, low + 0.018 + wr), wheel, q, seg=8, bevel=0.003)
        for y in (y0 - r * 0.42, y1 + r * 0.45):
            cyl(r * 0.52, w * 0.7, (s * x - w * 0.35, y, low + r * 0.95), wheel, q, seg=20, bevel=0.005)
            for k in range(10):
                a = math.tau * k / 10
                box((w * 0.72, 0.018, 0.02), (s * x, y + r * 0.52 * math.cos(a), low + r * 0.95 + r * 0.52 * math.sin(a) - 0.01), wheel, (a, 0, 0), bevel=0)


def tyre(x, y, r, w, hub="metal"):
    """Off-road wheel with a lugged tread."""
    s = 1 if x > 0 else -1
    q = (0, R(90 * s), 0)
    with at((x, y, r)):
        lathe([(r * 0.6, -w / 2), (r * 0.9, -w / 2), (r * 0.97, -w * 0.3), (r * 0.97, w * 0.3), (r * 0.9, w / 2), (r * 0.6, w / 2)], (0, 0, 0), "rubber", q, 24)
        for k in range(20):
            a = math.tau * k / 20
            for d, o in ((1, 0), (-1, .5)):
                a2 = a + o * math.tau / 20
                box((w * 0.5, r * 0.13, r * 0.08), (d * w * 0.25, r * 0.96 * math.cos(a2), r * 0.96 * math.sin(a2)), "rubber", (a2 - R(90), 0, R(14 * d)), bevel=0)
        cyl(r * 0.6, w * 0.3, (s * w * 0.12, 0, 0), hub, q, seg=20, bevel=0.006)
        cyl(r * 0.4, w * 0.1, (s * w * 0.42, 0, 0), "dark", q, seg=16, bevel=0)
        cyl(r * 0.2, w * 0.14, (s * w * 0.42, 0, 0), hub, q, seg=10, bevel=0.003)
        for k in range(6):
            a = math.tau * k / 6
            cyl(r * 0.05, w * 0.12, (s * w * 0.42, r * 0.3 * math.cos(a), r * 0.3 * math.sin(a)), hub, q, seg=6, bevel=0)


def loose_tyre(r, w, hub="metal"):
    """A tyre for the right-hand side by itself, about its axle, so that it can roll and steer."""
    def make():
        with at((0, 0, -r)):
            tyre(1e-4, 0, r, w, hub)
    return make


def facet(stations, mat, bevel=0.008, loc=(0, 0, 0), smooth=20):
    """Flat-sided hull through cross sections: (y, right-hand outline from keel to deck)."""
    bm = bmesh.new()
    rows = [[bm.verts.new((x, y, z)) for x, z in half] + [bm.verts.new((-x, y, z)) for x, z in half[::-1]] for y, half in stations]
    n = len(rows[0])
    for a, b in zip(rows, rows[1:]):
        for k in range(n):
            bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, loc, bevel=bevel, smooth=smooth)
