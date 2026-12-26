"""StarFederation models: sooty brick with pale stone dressings, steep slate roofs,
pointed windows, buttresses and pinnacles, over heavy riveted machinery.

Doors, pads, turret mounts and muzzles sit where `exit` in tech.ron, `attachments`
in units.rs and `muzzle` in tech.ron expect them; both factions share those.
"""
from details import *

BRICK, ASH, ROCK, SLATE = "brick", "ashlar", "rockface", "slate"
IRON, BLACK, OXIDE, ORANGE, WOOD, GREEN = "iron", "wrought", "oxide", "orange", "timber", "verdigris"
AMBER, GLASS = "glow_amber", "glass_sf"


def slab(r):
    """Cobbled yard on a rough stone footing, with iron bollards at the corners."""
    turn = 0 if r > 1 else 30
    cyl(r - 0.05, 0.42, (0, 0, -0.372), "cobble", (0, 0, R(turn)), seg=6, bevel=0)
    w = r * math.sqrt(3) / 2
    for k in range(6):
        with at(turn=turn + 60 * k):
            box((0.12, r * 0.97, 0.40), (w - 0.06, 0, -0.372), ROCK, bevel=0.012)
            n = 9 if r > 1 else 4
            for i in range(n):                                       # coping stones
                box((0.13, r * 0.97 / n - 0.012, 0.035), (w - 0.06, r * 0.97 * ((i + 0.5) / n - 0.5), 0.022), ASH, bevel=0.008)
            if r > 1:
                a = R(30)
                cyl(0.035, 0.13, (r * 0.93 * math.cos(a), r * 0.93 * math.sin(a), 0.05), BLACK, seg=8, r2=0.026)
                ball(0.032, (r * 0.93 * math.cos(a), r * 0.93 * math.sin(a), 0.2), BLACK, 10)


def pointed(w, h):
    """Outline of a pointed arch, anticlockwise from the lower right."""
    z = h - w * 0.866
    right = [(-w / 2 + w * math.cos(R(a)), z + w * math.sin(R(a))) for a in (0, 15, 30, 45, 60)]
    return [(w / 2, 0)] + right + [(-x, y) for x, y in right[-2::-1]] + [(-w / 2, 0)]


def arch_frame(w, h, t, d, mat=ASH):
    """Moulded surround of a pointed opening, standing on z = 0."""
    a, b = pointed(w, h), [(x * (1 + 2 * t / w), z if z == 0 else z + (t if abs(x) < 1e-6 else t * max(0, z - h + w * .866) / (w * .866))) for x, z in pointed(w, h)]
    bm = bmesh.new()
    rows = [[bm.verts.new((p[0], y, p[1])) for p, y in ((i, 0), (i, d * 0.7), (((i[0] + o[0]) / 2, (i[1] + o[1]) / 2), d), (o, d), (o, 0))] for i, o in zip(a, b)]
    for p, q in zip(rows, rows[1:]):
        for k in range(5):
            bm.faces.new((p[k], q[k], q[(k + 1) % 5], p[(k + 1) % 5]))
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, mat)


def lancet(w, h, mat=GLASS, lights=None, sill=True):
    """Pointed window with mullions and leading."""
    poly(pointed(w, h), 0.012, (0, 0.002, 0), mat, bevel=0)
    t = max(0.018, w * 0.16)
    arch_frame(w, h, t, 0.05)
    n = lights or (2 if w > 0.13 else 1)
    z = h - w * 0.866
    lead = max(0.003, w * 0.02)
    for i in range(1, n):
        x = -w / 2 + w * i / n
        beam((x, 0.014, 0), (x, 0.014, z + w * 0.1), lead * 1.6, ASH, 6)
    if n > 1:                                                         # heads of the lights, and an eye above
        s = w / n
        for i in range(n):
            pts = [(x - w / 2 + s * (i + 0.5), 0.014, y + z - s * 0.35) for x, y in pointed(s, s * 0.866)[1:-1]]
            for a, b in zip(pts, pts[1:]):
                beam(a, b, lead * 1.4, ASH, 5)
        torus(w * 0.14, lead * 1.4, (0, 0.014, z + w * 0.5), ASH, (R(90), 0, 0), 14)
    k = 1
    while 0.055 * k < z:
        beam((-w / 2, 0.011, 0.055 * k), (w / 2, 0.011, 0.055 * k), lead * 0.6, BLACK, 4)
        k += 1
    if sill:
        box((w + 0.08, 0.075, 0.022), (0, 0.022, -0.022), ASH, bevel=0.005)


def pinnacle(s, h, mat=ASH):
    """Square shaft, four gablets and a crocketed spirelet."""
    box((s, s, h * 0.42), (0, 0, 0), mat, bevel=0.004)
    box((s * 1.25, s * 1.25, h * 0.04), (0, 0, h * 0.4), mat, bevel=0.003)
    for k in range(4):
        with at((0, 0, h * 0.44), 90 * k):
            poly([(-s * 0.55, 0), (s * 0.55, 0), (0, s * 0.95)], s * 0.18, (0, s * 0.5, 0), mat, bevel=0)
    cyl(s * 0.6, h * 0.5, (0, 0, h * 0.44), mat, (0, 0, R(45)), seg=4, r2=s * 0.05, bevel=0)
    for k in range(4):
        a = R(90 * k + 45)
        for t in (0.25, 0.5, 0.75):
            q = s * 0.6 * (1 - t) + s * 0.05
            box((s * 0.16,) * 3, (q * math.cos(a), q * math.sin(a), h * (0.44 + 0.5 * t) - s * 0.08), mat, (0, 0, a), bevel=0)
    box((s * 0.3, s * 0.3, s * 0.22), (0, 0, h * 0.94), mat, (0, 0, R(45)), bevel=0)
    cyl(s * 0.1, h * 0.05, (0, 0, h * 0.95), mat, seg=6, r2=0.001, bevel=0)


def buttress(h, d=0.2, w=0.12, top=None, mat=BRICK):
    """Stepped back twice, each step weathered with a slope of stone."""
    for z0, z1, k in ((0, h * 0.42, 1.0), (h * 0.42, h * 0.8, 0.66), (h * 0.8, h, 0.36)):
        box((w, d * k, z1 - z0), (0, d * k / 2 - 0.01, z0), mat, bevel=0.004)
        q = {1.0: 0.66, 0.66: 0.36, 0.36: 0.0}[k]
        side([(d * q - 0.02, 0), (d * k + 0.012, 0), (d * k + 0.012, 0.016), (d * q - 0.01, 0.016 + d * (k - q) * 1.5)], w + 0.022, (0, 0, z1 - 0.008), ASH, bevel=0.003)
    box((w + 0.03, d + 0.025, 0.07), (0, d / 2, 0), ASH, bevel=0.006)
    if top:
        with at((0, d * 0.2, h)):
            pinnacle(w * 0.72, top)


def course(w, d, z, t=0.03, out=0.022, mat=ASH):
    """String course round a rectangular building."""
    box((w + out * 2, d + out * 2, t), (0, 0, z), mat, bevel=0.007)


def corbels(w, d, z, step=0.075, mat=ASH):
    """A row of little brackets under a cornice, on all four sides."""
    for turn, a, b in ((0, w, d), (90, d, w), (180, w, d), (270, d, w)):
        n = max(2, round(a / step))
        with at(turn=turn):
            for i in range(n):
                side([(0, 0.035), (0.03, 0.035), (0.03, 0.018), (0, 0)], a / n * 0.5, (-a / 2 + a * (i + 0.5) / n, b / 2 - 0.002, z), mat, bevel=0)


def battlements(w, d, z, h=0.09, t=0.045, step=0.13, mat=ASH):
    """Parapet with merlons round a rectangle."""
    for turn, a, b in ((0, w, d), (90, d, w), (180, w, d), (270, d, w)):
        with at((0, 0, z), turn):
            box((a, t, h * 0.5), (0, b / 2 - t / 2, 0), mat, bevel=0.004)
            n = max(2, round(a / step))
            for i in range(n):
                x = -a / 2 + a * (i + 0.5) / n
                box((a / n * 0.58, t, h * 0.5), (x, b / 2 - t / 2, h * 0.5), mat, bevel=0.004)
                side([(-t * 0.7, 0), (t * 0.7, 0), (0, t * 0.5)], a / n * 0.64, (x, b / 2 - t / 2, h), mat, bevel=0)


def quoins(w, d, h, s=0.07, mat=ASH):
    """Long and short stones up the four corners."""
    n = max(2, int(h / 0.075))
    for sx in (-1, 1):
        for sy in (-1, 1):
            for i in range(n):
                a, b = (s, s * 0.55) if i % 2 else (s * 0.55, s)
                box((a, b, h / n * 0.94), (sx * (w / 2 - a / 2 + 0.008), sy * (d / 2 - b / 2 + 0.008), h * i / n), mat, bevel=0.003)


def slates(length, rise, run, mat=SLATE, over=0.04):
    """One slope of a roof along local X, climbing from the origin towards -Y."""
    a = math.atan2(rise, run)
    with at((0, 0, 0), 180, math.degrees(a)):
        box((length, math.hypot(rise, run) + over, 0.022), (0, (math.hypot(rise, run) - over) / 2, -0.004), mat, bevel=0)


def gabled(w, d, h, rise, wall=BRICK, coping=True, crest=True, mat=SLATE):
    """Hall with a steep roof, its ridge along Y."""
    poly([(w / 2, 0), (w / 2, h), (0, h + rise), (-w / 2, h), (-w / 2, 0)], d, (0, 0, 0), wall, bevel=0)
    for s in (-1, 1):
        with at((s * w / 2, 0, h), -90 * s):
            slates(d - (0.06 if coping else -0.05), rise, w / 2, mat)
            box((d, 0.035, 0.03), (0, 0.012, -0.045), ASH, bevel=0.005)
            pipe([(d * 0.46, 0.03, -0.05), (d * 0.46, 0.03, -h)], 0.011, BLACK, 6)                       # downpipe
        if coping:
            for t in (-1, 1):                                          # stone along the gable, with kneelers
                a, b = Vector((s * (w / 2 + 0.03), t * (d / 2 - 0.015), h - 0.02)), Vector((0, t * (d / 2 - 0.015), h + rise + 0.045))
                q = b - a
                box((0.07, q.length, 0.035), a.lerp(b, 0.5) - Vector((0, 0, 0.0)), ASH, (0, 0, 0), bevel=0.005)
                o = parts[-1]
                o.matrix_world = frames[-1] @ Matrix.Translation(a) @ Matrix((Vector((0, 1, 0)), q.normalized(), Vector((0, 1, 0)).cross(q.normalized()))).transposed().to_4x4() @ Matrix.Translation((0, q.length / 2, 0))
                box((0.075, 0.09, 0.075), (s * (w / 2 + 0.012), t * (d / 2 - 0.02), h - 0.06), ASH, bevel=0.006)
    beam((0, -d / 2, h + rise + 0.012), (0, d / 2, h + rise + 0.012), 0.016, "soot", 6)
    if coping:
        for t in (-1, 1):
            with at((0, t * (d / 2 - 0.02), h + rise + 0.03)):
                finial(0.16)
    if crest:
        n = int(d / 0.07)
        for i in range(1, n):
            cyl(0.006, 0.05, (0, -d / 2 + d * i / n, h + rise + 0.02), BLACK, seg=4, r2=0.001, bevel=0)


def finial(h, mat=BLACK):
    """Wrought spike with a cross of leaves."""
    cyl(h * 0.045, h, (0, 0, 0), mat, seg=6, r2=0.002, bevel=0)
    ball(h * 0.09, (0, 0, h * 0.35), mat, 8)
    for k in range(4):
        with at((0, 0, h * 0.55), 90 * k):
            beam((0, 0, 0), (0, h * 0.15, h * 0.05), h * 0.03, mat, 4)
            ball(h * 0.045, (0, h * 0.17, h * 0.06), mat, 6)


def spire(r, h, mat=SLATE, ribs=ASH, dormers=True):
    """Eight-sided spire with stone ribs, little gabled lights at its foot and a finial."""
    cyl(r, h, (0, 0, 0), mat, (0, 0, R(22.5)), seg=8, r2=0.012, bevel=0)
    cyl(r * 1.06, 0.03, (0, 0, -0.01), ASH, (0, 0, R(22.5)), seg=8, bevel=0.005)
    for k in range(8):
        a = R(45 * k + 22.5)
        beam((r * math.cos(a), r * math.sin(a), 0), (0.012 * math.cos(a), 0.012 * math.sin(a), h), 0.011, ribs, 5)
        for t in (0.2, 0.36, 0.52, 0.68):
            q = r * (1 - t) + 0.012
            box((0.026, 0.02, 0.026), (q * math.cos(a), q * math.sin(a), h * t), ribs, (0, 0, a), bevel=0)
    if dormers:
        for k in range(4):
            with at((0, 0, h * 0.05), 90 * k):
                s = r * 0.46
                poly([(s / 2, 0), (s / 2, s * 0.9), (0, s * 1.75), (-s / 2, s * 0.9), (-s / 2, 0)], r * 0.5, (0, r * 0.68, 0), ASH, bevel=0.004)
                with at((0, r * 0.93, s * 0.12)):
                    lancet(s * 0.5, s * 1.05, sill=False)
    with at((0, 0, h - 0.02)):
        finial(max(0.2, h * 0.2))


def stack(r, h, mat=BRICK, base=0.22):
    """Tall eight-sided chimney: panelled base, ribbed shaft, corbelled crown."""
    box((r * 2.9, r * 2.9, base), (0, 0, 0), mat, bevel=0.006)
    course(r * 2.9, r * 2.9, base - 0.01)
    q = (0, 0, R(22.5))
    cyl(r * 1.25, h - base, (0, 0, base), mat, q, seg=8, r2=r * 0.9, bevel=0)
    for k in range(8):
        a = R(45 * k)
        lo, hi = r * 1.25 * 0.95, r * 0.9 * 0.95
        beam((lo * math.cos(a), lo * math.sin(a), base), (hi * math.cos(a), hi * math.sin(a), h * 0.88), r * 0.13, mat, 4)
    for z, k, m in ((h * 0.55, 1.18, ASH), (h * 0.87, 1.12, ASH), (h * 0.9, 1.2, mat), (h * 0.93, 1.3, ASH), (h * 0.955, 1.22, mat), (h * 0.985, 1.28, ASH)):
        cyl(r * k * (1.0 if z > h * 0.6 else 1.02), h * 0.026, (0, 0, z), m, q, seg=8, bevel=0.004)
    cyl(r * 0.8, 0.01, (0, 0, h * 1.011), "soot", q, seg=8, bevel=0)


def portal(w, h, step=True):
    """Pointed doorway: three orders of stone, strapped timber leaves, a gable over it."""
    for i in range(3):
        with at((0, 0.02 + 0.035 * i, 0)):
            arch_frame(w + 0.05 * i, h + 0.035 * i, 0.03, 0.04)
    poly(pointed(w, h), 0.02, (0, 0.012, 0), WOOD, bevel=0)
    beam((0, 0.024, 0), (0, 0.024, h * 0.96), 0.005, BLACK, 4)
    for z in (0.18, 0.5):
        for s in (-1, 1):
            box((w * 0.36, 0.01, 0.016), (s * w * 0.27, 0.026, h * z), BLACK, bevel=0)
    if step:
        for i in range(3):
            box((w + 0.3 - 0.07 * i, 0.26 - 0.07 * i, 0.022), (0, 0.13 - 0.035 * i, -0.012 + 0.022 * i), ASH, bevel=0.004)


def lamp(x, y, h=0.55):
    """Wrought lamp-post."""
    with at((x, y, 0.05)):
        cyl(0.035, 0.05, (0, 0, 0), BLACK, seg=8, r2=0.022)
        beam((0, 0, 0), (0, 0, h), 0.011, BLACK, 6)
        torus(0.02, 0.006, (0, 0, h * 0.45), BLACK, seg=8)
        cyl(0.022, 0.075, (0, 0, h), AMBER, seg=6, r2=0.036, bevel=0)
        for k in range(6):
            a = R(60 * k + 30)
            beam((0.023 * math.cos(a), 0.023 * math.sin(a), h), (0.038 * math.cos(a), 0.038 * math.sin(a), h + 0.076), 0.003, BLACK, 4)
        cyl(0.046, 0.05, (0, 0, h + 0.075), BLACK, seg=6, r2=0.006, bevel=0)
        cyl(0.005, 0.04, (0, 0, h + 0.12), BLACK, seg=4, r2=0.001, bevel=0)


def fence(pts):
    """Spear-headed railings."""
    for a, b in zip(pts, pts[1:]):
        a, b = Vector((*a, 0.05)), Vector((*b, 0.05))
        for z in (0.03, 0.15):
            beam(a + Vector((0, 0, z)), b + Vector((0, 0, z)), 0.005, BLACK, 4)
        n = max(2, int((b - a).length / 0.05))
        for i in range(n + 1):
            p = a.lerp(b, i / n)
            post = i % 6 == 0
            beam(p, p + Vector((0, 0, 0.2 if post else 0.17)), 0.008 if post else 0.0035, BLACK, 4)
            cyl(0.011 if post else 0.008, 0.035, p + Vector((0, 0, 0.2 if post else 0.17)), BLACK, seg=4, r2=0.001, bevel=0)


def star(r, k=0.42):
    return [((r if i % 2 == 0 else r * k) * math.sin(math.pi * i / 5), (r if i % 2 == 0 else r * k) * math.cos(math.pi * i / 5)) for i in range(10)]


def hanging(w, h):
    """Long banner down a wall, from a bracket."""
    beam((-w * 0.6, 0.035, 0), (w * 0.6, 0.035, 0), 0.007, BLACK, 6)
    for s in (-1, 1):
        ball(0.012, (s * w * 0.6, 0.035, 0), BLACK, 8)
        beam((s * w * 0.4, 0, 0), (s * w * 0.4, 0.035, 0), 0.005, BLACK, 4)
    poly([(w / 2, 0), (-w / 2, 0), (-w / 2, -h), (0, -h + w * 0.45), (w / 2, -h)][::-1], 0.006, (0, 0.035, 0), "banner", bevel=0)
    for s in (-1, 1):
        box((w * 0.05, 0.008, h * 0.9), (s * w * 0.41, 0.035, -h * 0.9), "marking", bevel=0)
    poly(star(w * 0.3), 0.01, (0, 0.035, -h * 0.35), "marking", bevel=0)


def flag(x, y, z, h=0.5, turn=0.0):
    with at((x, y, z), turn):
        beam((0, 0, 0), (0, 0, h), 0.009, BLACK, 6)
        cyl(0.014, 0.05, (0, 0, h), BLACK, seg=4, r2=0.001, bevel=0)
        poly([(0.01, 0.0), (0.32, 0.04), (0.23, 0.09), (0.32, 0.15), (0.01, 0.19)], 0.006, (0, 0, h - 0.22), "banner", bevel=0)


def vessel(r, length, mat=IRON, hoops=4, band=BLACK):
    """Riveted pressure vessel lying along +Y from the origin."""
    k = r * 0.35
    lathe([(0, 0), (r * 0.6, k * 0.3), (r * 0.92, k * 0.75), (r, k), (r, length - k), (r * 0.92, length - k * 0.75), (r * 0.6, length - k * 0.3), (0, length)], (0, 0, 0), mat, FWD, 24, 45)
    for i in range(hoops):
        y = k + (length - 2 * k) * i / max(1, hoops - 1)
        cyl(r * 1.03, 0.024, (0, y - 0.012, 0), band, FWD, seg=24, bevel=0)
        bm = bmesh.new()
        for j in range(14):
            a = math.tau * j / 14
            bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.007, matrix=Matrix.Translation((r * 1.03 * math.cos(a), y, r * 1.03 * math.sin(a))))
        add(bm, band, uv=0)


def funnel(r, h, mat=BLACK):
    """Plain riveted smoke pipe with a collar."""
    lathe([(r * 1.3, 0), (r * 1.25, 0.03), (r, 0.05), (r, h * 0.9), (r * 1.18, h * 0.92), (r * 1.18, h), (r * 0.85, h)], (0, 0, 0), mat, seg=16)
    cyl(r * 0.84, 0.008, (0, 0, h - 0.004), "soot", seg=14, bevel=0)
    for z in (0.35, 0.65):
        cyl(r * 1.06, 0.014, (0, 0, h * z), mat, seg=16, bevel=0)


def platform(x, y, r):
    """Paved landing stage with an iron rim and the federation's star."""
    with at((x, y, 0)):
        cyl(r, 0.04, (0, 0, 0.045), ASH, seg=8, bevel=0.006)
        cyl(r * 0.9, 0.008, (0, 0, 0.082), WOOD, seg=8, bevel=0)
        for k in range(8):
            a, b = R(45 * k + 0), R(45 * k + 45)
            beam((r * 0.93 * math.sin(a), r * 0.93 * math.cos(a), 0.09), (r * 0.93 * math.sin(b), r * 0.93 * math.cos(b), 0.09), 0.013, BLACK, 5)
            a = R(45 * k)
            cyl(0.02, 0.05, (r * 0.93 * math.sin(a), r * 0.93 * math.cos(a), 0.09), BLACK, seg=6)
            cyl(0.014, 0.016, (r * 0.93 * math.sin(a), r * 0.93 * math.cos(a), 0.14), AMBER, seg=6, bevel=0)
        poly(star(r * 0.6), 0.006, (0, 0, 0.093), "banner", (R(-90), 0, 0), bevel=0)


# --- buildings ------------------------------------------------------------------------

def searchlight(turn=0.0):
    """Lamp on a yoke, aimed a little up."""
    cyl(0.05, 0.05, (0, 0, 0), BLACK, seg=10)
    with at((0, 0, 0.05), turn):
        for s in (-1, 1):
            box((0.012, 0.03, 0.1), (s * 0.062, 0, 0), BLACK, bevel=0)
        with at((0, 0, 0.09), tilt=16):
            lathe([(0.03, -0.05), (0.055, -0.03), (0.056, 0.05), (0.05, 0.05)], (0, 0, 0), IRON, FWD, 14)
            cyl(0.05, 0.006, (0, 0.046, 0), "light", FWD, seg=14, bevel=0)


def armoured_gate(w, h):
    """Iron leaves on a frame of girders, riveted, with an arched head of stone."""
    arch_frame(w + 0.02, h + 0.07, 0.05, 0.1)
    poly(pointed(w, h + 0.05), 0.02, (0, 0.012, 0), "soot", bevel=0)
    for s in (-1, 1):
        box((w * 0.47, 0.03, h - w * 0.45), (s * w * 0.245, 0.03, 0), IRON, bevel=0.004)
        for z in (0.12, 0.5, 0.86):
            box((w * 0.47, 0.045, 0.02), (s * w * 0.245, 0.03, (h - w * 0.45) * z), BLACK, bevel=0)
            rivets((s * w * 0.06, 0.054, (h - w * 0.45) * z + 0.01), (s * w * 0.44, 0.054, (h - w * 0.45) * z + 0.01), 5, 0.006, BLACK)


def hq():
    """Fortified works: a great hall and its tower, armoured and fed by its own power house."""
    slab(2.3)
    with at((0.5, -0.62, 0.05)):
        box((1.94, 1.9, 0.1), (0, 0, 0), ROCK, bevel=0.012)
        gabled(0.92, 1.8, 0.92, 0.6)                                    # great hall
        for y in (-0.6, 0.62):                                          # ridge vents
            with at((0, y, 1.46)):
                box((0.16, 0.24, 0.12), (0, 0, 0), IRON, bevel=0.006)
                for s in (-1, 1):
                    with at((s * 0.08, 0, 0.02), -90 * s):
                        louvre(0.2, 0.07, 3, IRON, BLACK)
        for s in (-1, 1):                                               # side halls under lean-to roofs
            box((0.46, 1.7, 0.52), (s * 0.66, 0, 0), BRICK, bevel=0)
            with at((s * 0.91, 0, 0.52), -90 * s):
                slates(1.74, 0.24, 0.46)
                box((1.72, 0.05, 0.035), (0, -0.01, -0.03), ASH, bevel=0.005)
            for i, y in enumerate((-0.8, -0.4, 0.0, 0.4, 0.8)):
                with at((s * 0.89, y, 0), -90 * s):
                    buttress(0.62, 0.19, 0.11)
                if i < 4:
                    with at((s * 0.89, y + 0.2, 0.15), -90 * s):
                        lancet(0.15, 0.31) if i % 2 == 0 else plating(0.24, 0.32, 2, 2, IRON, seed=i, bolt=BLACK)
                    with at((s * 0.46, y + 0.2, 0.8), -90 * s):
                        lancet(0.09, 0.11, sill=False)
        with at((0, 0.9, 0)):                                           # front: iron gates under a tall window
            armoured_gate(0.36, 0.44)
            with at((0, 0, 0.62)):
                lancet(0.3, 0.6, AMBER, 3)
            for s in (-1, 1):
                with at((s * 0.45, -0.02, 0)):
                    buttress(1.02, 0.22, 0.14, 0.34)
                with at((s * 0.7, -0.05, 0.1)):
                    plating(0.3, 0.3, 2, 2, IRON, seed=9 + s, bolt=BLACK)
                with at((s * 0.29, 0, 0.98)):
                    hanging(0.13, 0.46)
            box((0.5, 0.5, 0.004), (0, 0.2, 0.0), "tread", bevel=0)
        with at((0, -0.3, 0)):                                          # the tower
            t = 0.76
            box((t, t, 1.92), (0, 0, 0), BRICK, bevel=0)
            with at((0, 0, 1.15)):
                quoins(t, t, 0.72)
            course(t, t, 1.34)
            for k in range(4):
                with at((0, 0, 0), 90 * k):
                    for x in (-0.14, 0.14):
                        with at((x, t / 2, 1.42)):
                            lancet(0.13, 0.36, AMBER if k == 0 else GLASS)
                    for s in (-1, 1):
                        with at((s * (t / 2 - 0.05), t / 2, 0.95)):
                            buttress(0.9, 0.09, 0.08)
            corbels(t, t, 1.86)
            course(t, t, 1.89, 0.035, 0.05)
            battlements(t + 0.1, t + 0.1, 1.925, 0.1)
            for sx, sy in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
                with at((sx * t / 2, sy * t / 2, 1.9)):
                    pinnacle(0.085, 0.36)
            cyl(0.5, 0.42, (0, 0, 1.93), SLATE, (0, 0, R(45)), seg=4, r2=0.17, bevel=0)      # pavilion roof with an iron lookout
            for k in range(4):
                a = R(90 * k + 45)
                beam((0.5 * math.cos(a), 0.5 * math.sin(a), 1.93), (0.17 * math.cos(a), 0.17 * math.sin(a), 2.35), 0.014, GREEN, 5)
            box((0.32, 0.32, 0.03), (0, 0, 2.34), BLACK, bevel=0.005)
            with at((0, 0, 2.37)):
                railing([(-.15, -.15), (.15, -.15), (.15, .15), (-.15, .15), (-.15, -.15)], 0, 0.08, BLACK)
                lattice((0, 0, 0), (0, 0, 0.62), 0.09, BLACK, 6, 0.007)
                with at((0, 0, 0.62)):
                    mast(0.36, 0.009, BLACK, 2)
                for x, y, q in ((0.09, 0.09, -20), (-0.09, 0.09, 35)):
                    with at((x, y, 0)):
                        searchlight(q)
    # power house and its chimneys, against the hall
    with at((-0.95, -0.95, 0.05), 90):
        gabled(0.66, 0.92, 0.42, 0.34)
        with at((0, 0.46, 0.06)):
            lancet(0.2, 0.42, AMBER)
        for y in (-0.24, 0.08):
            with at((0.33, y, 0.1), -90):
                lancet(0.12, 0.25)
        for y in (-0.42, -0.08, 0.26):
            with at((0.33, y, 0), -90):
                buttress(0.45, 0.1, 0.07)
    for x, y, h in ((-1.05, -1.42, 2.25), (-0.6, -1.55, 1.95)):
        with at((x, y, 0.05)):
            stack(0.13, h)
            with at((0, 0.17, 0.2)):
                ladder(h - 0.35, 0.07, BLACK, True)
    with at((-1.55, -0.42, 0.2), -90):
        vessel(0.13, 0.62, "worn")
        for y in (0.14, 0.46):
            box((0.2, 0.05, 0.1), (0, y, -0.15), ASH, bevel=0.006)
    for dx, z in ((0, .44), (-.09, .36)):
        pipe([(-1.35 + dx, -0.42, 0.3), (-1.35 + dx, -0.42, z), (-1.35 + dx, -0.72, z)], 0.026, IRON, 10)
    pipe([(-0.93, -0.42, 0.2), (-0.72, -0.42, 0.2), (-0.72, -0.62, 0.2)], 0.028, IRON, 10)
    pipe([(-0.5, -0.8, 0.62), (-0.3, -0.8, 0.62), (-0.3, -0.8, 0.85), (0.1, -0.8, 0.85)], 0.04, IRON, 10)
    platform(-0.95, 1.08, 0.6)
    lamp(0.18, 0.72); lamp(0.82, 0.72); lamp(-1.8, 0.25)
    for s in (-1, 1):                                                   # bag walls either side of the gate
        bag_wall((0.5 + s * 0.35, 0.95), (0.5 + s * 0.72, 0.85), 3, 0.05)
    fence([(1.25, 0.98), (1.6, 0.72), (1.74, 0.3)])
    for i, (x, y) in enumerate(((1.35, 0.55), (1.5, 0.42), (1.38, 0.38))):
        drum(x, y, mat=("worn", ORANGE, IRON)[i])
    ammo_box(-1.72, 0.0, 0.05, 0.2, 20, WOOD, BLACK)


def solar():
    """Cells on a wrought frame between two stone piers."""
    slab(0.86)
    with at((0.02, -0.04, 0.05)):
        for s in (-1, 1):
            box((0.17, 0.26, 0.07), (s * 0.58, -0.06, 0), ASH, bevel=0.008)
            box((0.12, 0.2, 0.36), (s * 0.58, -0.06, 0.07), BRICK, bevel=0.004)
            with at((s * 0.58, -0.06, 0.43)):
                box((0.15, 0.23, 0.035), (0, 0, 0), ASH, bevel=0.006)
                pinnacle(0.075, 0.3)
        beam((-0.55, -0.06, 0.4), (0.55, -0.06, 0.4), 0.022, BLACK, 10)
        with at((0, -0.06, 0.45), tilt=-35):
            for i in range(3):
                for j in range(2):
                    x, y = -0.33 + 0.33 * i, -0.235 + 0.47 * j
                    box((0.31, 0.45, 0.014), (x, y, 0), IRON, bevel=0)
                    box((0.285, 0.425, 0.004), (x, y, 0.013), "solar", bevel=0, uv=2.2)
            for x in (-0.495, -0.165, 0.165, 0.495):
                box((0.022, 0.97, 0.03), (x, 0, -0.008), BLACK, bevel=0.003)
                rivets((x, -0.45, 0.022), (x, 0.45, 0.022), 12, 0.006, BLACK)
            for y in (-0.48, 0, 0.48):
                box((1.01, 0.022, 0.028), (0, y, -0.008), BLACK, bevel=0.003)
        for x in (-0.3, 0.3):
            beam((x, -0.4, 0), (x, -0.32, 0.6), 0.014, BLACK, 5)
    with at((-0.42, 0.45, 0.05), 0):                                    # switch cabinet, like a little shrine
        gabled(0.24, 0.18, 0.2, 0.14, ASH, coping=False, crest=False)
        with at((0, 0.09, 0.03)):
            lancet(0.1, 0.2, AMBER, 1)
    pipe([(-0.28, 0.46, 0.08), (0.2, 0.46, 0.08), (0.2, 0.1, 0.08)], 0.013, BLACK, 6)
    ammo_box(0.4, 0.42, 0.05, 0.17, -20, WOOD, BLACK)


def battery():
    """Accumulator house: iron cells in a stone arcade, insulators over them."""
    slab(0.86)
    with at((0, -0.2, 0.05)):
        box((1.16, 0.56, 0.08), (0, 0, 0), ASH, bevel=0.01)
        for i in range(4):
            x = -0.42 + 0.28 * i
            for y in (-0.12, 0.12):
                with at((x, y, 0.08)):
                    cyl(0.105, 0.44, (0, 0, 0), IRON if (i + (y > 0)) % 3 else "worn", seg=18, bevel=0.01)
                    for z in (0.05, 0.22, 0.38):
                        cyl(0.111, 0.02, (0, 0, z), BLACK, seg=18, bevel=0)
                    lathe([(0.1, 0), (0.09, 0.025), (0.045, 0.045), (0.02, 0.05)], (0, 0, 0.44), BLACK, seg=18)
                    lathe([(0.025, 0.045), (0.032, 0.075), (0.02, 0.085), (0.03, 0.1), (0.018, 0.11), (0.026, 0.125), (0.01, 0.14), (0.01, 0.17)], (0, 0, 0.44), "marking", seg=12)
                    ball(0.02, (0, 0, 0.615), "brass", 8)
            cable((x, -0.12, 0.7), (x, 0.12, 0.7), 0.007, -0.03, BLACK)
            if i < 3:
                cable((x, 0.12, 0.7), (x + 0.28, -0.12, 0.7), 0.007, 0.03, BLACK)
        for i in range(5):                                                # arcade to the front
            x = -0.56 + 0.28 * i
            box((0.05, 0.06, 0.34), (x, 0.27, 0.08), ASH, bevel=0.006)
            with at((x, 0.29, 0.08)):
                buttress(0.42, 0.09, 0.06, 0.2 if i in (0, 4) else None, ASH)
            if i < 4:
                with at((x + 0.14, 0.265, 0.08)):
                    arch_frame(0.21, 0.4, 0.035, 0.03)
        box((1.2, 0.05, 0.05), (0, 0.27, 0.5), ASH, bevel=0.006)
        for s in (-1, 1):
            with at((s * 0.61, -0.02, 0.08), -90 * s):
                plating(0.5, 0.3, 3, 1, IRON, 3, bolt=BLACK)
    with at((-0.34, 0.42, 0.05)):
        gabled(0.24, 0.18, 0.2, 0.14, BRICK, coping=False, crest=False)
        with at((0, 0.09, 0.03)):
            lancet(0.09, 0.18, AMBER, 1)
    cable((-0.34, 0.42, 0.38), (-0.42, 0.0, 0.74), 0.007, 0.05, BLACK)
    fence([(0.05, 0.6), (0.36, 0.6), (0.6, 0.2)]); drum(0.28, 0.4, mat=ORANGE)


def pump():
    """Engine house with its chimney, and mains running out from the shore."""
    slab(0.86)
    with at((-0.16, -0.3, 0.05), 90):
        gabled(0.52, 0.8, 0.44, 0.36)
        for y in (-0.22, 0.02, 0.26):
            with at((0.26, y, 0.12), -90):
                lancet(0.13, 0.28)
            with at((0.26, y - 0.12, 0), -90):
                buttress(0.42, 0.1, 0.06)
        with at((0, 0.4, 0.05)):
            lancet(0.2, 0.44, AMBER)
    with at((0.48, -0.4, 0.05)):
        stack(0.085, 1.25)
    for x in (0.02, 0.36):                                              # pumps and mains
        box((0.22, 0.26, 0.06), (x, 0.28, 0.05), ASH, bevel=0.008)
        lathe([(0.03, 0), (0.09, 0.015), (0.09, 0.05), (0.075, 0.06), (0.075, 0.17), (0.09, 0.18), (0.09, 0.21), (0.03, 0.23)], (x, 0.15, 0.2), ORANGE if x > 0.1 else IRON, FWD, 18)
        for k in range(8):
            a = R(45 * k)
            cyl(0.009, 0.25, (x + 0.08 * math.cos(a), 0.14, 0.2 + 0.08 * math.sin(a)), BLACK, FWD, seg=6, bevel=0)
        pipe([(x, 0.36, 0.18), (x, 0.95, 0.14), (x, 1.5, -0.45)], 0.062, "worn", 14)
        for y in (0.56, 0.84):
            box((0.17, 0.06, 0.11), (x, y, 0.04), ASH, bevel=0.006)
            cyl(0.08, 0.02, (x, y + 0.08, 0.15), BLACK, FWD, seg=14, bevel=0)
        pipe([(x, 0.16, 0.2), (x, 0.02, 0.2), (x, 0.02, 0.36), (x, -0.08, 0.36)], 0.036, IRON, 10)
    with at((0.19, 0.58, 0.05)):                                          # valve
        beam((0, 0, 0), (0, 0, 0.2), 0.01, BLACK, 6); torus(0.05, 0.008, (0, 0, 0.2), ORANGE, seg=14); beam((-0.05, 0, 0.2), (0.05, 0, 0.2), 0.005, ORANGE, 4)
    lamp(-0.5, 0.3, 0.4)


def mine():
    """Iron headframe with its winding wheel, a brick winding house behind."""
    slab(0.86)
    for s in (-1, 1):
        a = [Vector((s * 0.27, 0.3, 0.05)), Vector((s * 0.1, 0.02, 1.02))]
        b = [Vector((s * 0.27, -0.5, 0.05)), Vector((s * 0.1, -0.1, 1.02))]
        for p, q in (a, b):
            beam(p, q, 0.03, BLACK, 4)
            box((0.14, 0.14, 0.07), (p.x, p.y, 0.04), ASH, bevel=0.008)
        for i in range(5):
            p, q = a[0].lerp(a[1], i / 5), b[0].lerp(b[1], i / 5)
            p1, q1 = a[0].lerp(a[1], (i + 1) / 5), b[0].lerp(b[1], (i + 1) / 5)
            beam(p1, q1, 0.013, BLACK, 4); beam(p, q1, 0.008, BLACK, 4); beam(q, p1, 0.008, BLACK, 4)
    for k in (0.3, 0.6, 0.9):
        for y0, y1 in ((0.3, 0.02), (-0.5, -0.1)):
            x, y, z = 0.27 - 0.17 * k, y0 + (y1 - y0) * k, 0.05 + 0.97 * k
            beam((-x, y, z), (x, y, z), 0.013, BLACK, 4)
    box((0.32, 0.3, 0.035), (0, -0.04, 1.0), IRON, bevel=0.005)
    with at((0, -0.04, 1.035)):
        railing([(-.16, -.15), (.16, -.15), (.16, .15), (-.16, .15), (-.16, -.15)], 0, 0.08, BLACK)
        for s in (-1, 1):
            poly([(-.1, 0), (.1, 0), (.02, .17), (-.02, .17)], 0.02, (s * 0.05, 0, 0), IRON, (0, 0, R(90)), bevel=0)
        torus(0.13, 0.014, (0, 0, 0.15), BLACK, (0, R(90), 0), 28)
        for k in range(4):
            a = math.pi * k / 4
            beam((0, -0.13 * math.cos(a), 0.15 - 0.13 * math.sin(a)), (0, 0.13 * math.cos(a), 0.15 + 0.13 * math.sin(a)), 0.006, BLACK, 4)
        with at((0.12, -0.1, 0)):
            finial(0.3)
    beam((0, 0.09, 1.18), (0, 0.09, 0.1), 0.005, "soot", 5)
    beam((0, -0.16, 1.2), (0, -0.44, 0.38), 0.005, "soot", 5)
    prism(rect(0.34, 0.34, 0.09), 0.08, (0, 0.09, 0.04), ASH, bevel=0.01); prism(rect(0.22, 0.22, 0.05), 0.004, (0, 0.09, 0.12), "soot", bevel=0)
    with at((0, -0.5, 0.05), 90):                                          # winding house
        gabled(0.3, 0.5, 0.24, 0.22)
        for s in (-1, 1):
            with at((0, s * 0.25, 0.05), 0 if s > 0 else 180):
                lancet(0.12, 0.26, AMBER)
    for s in (-1, 1):                                                       # tubs on rails
        beam((0.47 + s * 0.055, -0.35, 0.07), (0.47 + s * 0.055, 0.42, 0.07), 0.008, BLACK, 4)
    for k in range(9):
        box((0.18, 0.03, 0.014), (0.47, -0.33 + 0.09 * k, 0.05), WOOD, bevel=0)
    for y in (0.22, -0.08):
        with at((0.47, y, 0.1)):
            prism(rect(0.13, 0.2, 0.02), 0.12, (0, 0, 0), "worn", rect(0.18, 0.24, 0.02), bevel=0.004)
            ore_pile(0.09, 0.06, (0, 0, 0.09), 8)
            for sx in (-1, 1):
                for sy in (-0.06, 0.06):
                    cyl(0.03, 0.016, (sx * 0.055, sy, 0), BLACK, (0, R(90), 0), seg=10, bevel=0)
    ore_pile(0.2, 0.16, (-0.48, 0.2, 0.05), 5); lamp(-0.42, -0.2, 0.4)


def steelworks():
    """Casting hall with a lantern roof, an iron furnace on a stone foot, a rank of chimneys."""
    slab(2.3)
    with at((1.0, -0.3, 0.05)):
        box((1.16, 2.2, 0.1), (0, 0, 0), ROCK, bevel=0.012)
        gabled(1.08, 2.12, 0.72, 0.58)
        box((0.3, 1.7, 0.2), (0, 0, 1.14), BLACK, bevel=0.005)              # lantern, glowing from below
        for s in (-1, 1):
            box((0.012, 1.6, 0.11), (s * 0.152, 0, 1.19), "furnace", bevel=0)
            for i in range(9):
                box((0.02, 0.03, 0.14), (s * 0.155, -0.8 + 0.2 * i, 1.18), BLACK, bevel=0)
        with at((0, 0, 1.34)):
            for s in (-1, 1):
                with at((s * 0.2, 0, 0), -90 * s):
                    slates(1.76, 0.14, 0.2)
            beam((0, -0.88, 0.15), (0, 0.88, 0.15), 0.013, "soot", 6)
        for s in (-1, 1):
            for i, y in enumerate((-1.0, -0.6, -0.2, 0.2, 0.6, 1.0)):
                with at((s * 0.54, y, 0), -90 * s):
                    buttress(0.7, 0.17, 0.1, 0.26 if i in (0, 5) else None)
                if i < 5:
                    with at((s * 0.54, y + 0.2, 0.18), -90 * s):
                        lancet(0.17, 0.42, "furnace" if i % 2 else GLASS)
        with at((0, 1.06, 0)):
            armoured_gate(0.46, 0.5)
            with at((0, 0, 0.7)):
                lancet(0.22, 0.38, AMBER)
            for s in (-1, 1):
                with at((s * 0.38, 0, 0.72)):
                    hanging(0.13, 0.42)
    f = (-0.5, 0.1)
    with at((*f, 0.05)):                                                    # furnace
        plan = lambda r: [(r * math.cos(R(45 * k + 22.5)), r * math.sin(R(45 * k + 22.5))) for k in range(8)]
        prism(plan(0.66), 0.4, (0, 0, 0), ROCK, plan(0.6), bevel=0.012)
        prism(plan(0.645), 0.04, (0, 0, 0.4), ASH, bevel=0.008)
        for k in range(8):
            with at((0, 0, 0), 45 * k):
                with at((0, 0.575, 0.04)):
                    if k % 2 == 0:
                        arch_frame(0.2, 0.28, 0.035, 0.06); poly(pointed(0.2, 0.28), 0.02, (0, 0.01, 0), "furnace", bevel=0)
            with at((0, 0, 0), 45 * k + 22.5):
                with at((0, 0.6, 0)):
                    buttress(0.62, 0.14, 0.09, mat=ASH)
        lathe([(0.47, 0), (0.5, 0.12), (0.5, 0.2), (0.38, 0.75), (0.34, 0.85), (0.34, 1.0), (0.25, 1.08)], (0, 0, 0.44), IRON, seg=24)
        for z, r in ((0.6, 0.51), (0.82, 0.465), (1.04, 0.412), (1.28, 0.355)):
            cyl(r + 0.012, 0.03, (0, 0, z), BLACK, seg=24, bevel=0.004)
            for j in range(20):
                a = math.tau * j / 20
                box((0.014, 0.014, 0.014), ((r + 0.014) * math.cos(a), (r + 0.014) * math.sin(a), z + 0.008), BLACK, (0, 0, a), bevel=0)
        ring = [(0.52 * math.cos(R(45 * k)), 0.52 * math.sin(R(45 * k))) for k in range(9)]
        walkway(ring, 1.12, 0.12, BLACK, BLACK, sides=(-1,))
        for k in range(4):
            a = R(90 * k + 45)
            beam((0.52 * math.cos(a), 0.52 * math.sin(a), 0.44), (0.52 * math.cos(a), 0.52 * math.sin(a), 1.1), 0.016, BLACK, 5)
        cyl(0.22, 0.02, (0, 0, 1.51), "furnace", seg=18, bevel=0)
        pipe([(0, 0, 1.5), (0, 0, 1.78), (-0.4, -0.65, 1.78), (-0.4, -0.95, 1.4), (-0.4, -0.95, 0.4)], 0.075, "worn", 14)
        torus(0.62, 0.04, (0, 0, 0.6), "worn", seg=32)
        with at((0.42, 0.45, 0)):
            ladder(1.1, 0.08, BLACK, True)
    for x, y, h in ((-1.4, -0.72, 2.3), (-1.05, -1.25, 2.1), (-0.5, -1.5, 1.85)):
        with at((x, y, 0.05)):
            stack(0.13, h)
    a, b = Vector((-1.6, 0.95, 0.2)), Vector((-0.75, 0.3, 1.45))              # skip hoist
    d = b - a
    with at(a, math.degrees(math.atan2(d.y, d.x)), lean=-math.degrees(math.atan2(d.z, math.hypot(d.x, d.y)))):
        lattice((0, 0, 0), (d.length, 0, 0), 0.17, BLACK, 9, 0.012)
        prism(rect(0.24, 0.16), 0.13, (d.length * 0.45, 0, 0.06), ORANGE, bevel=0.006)
    box((0.42, 0.42, 0.16), (-1.6, 0.95, 0.05), ROCK, bevel=0.01)
    ore_pile(0.24, 0.16, (-1.6, 0.95, 0.18), 3); ore_pile(0.28, 0.2, (-1.12, 1.25, 0.05), 4)
    for i in range(3):
        for j in range(3 - i):
            box((0.075, 0.6, 0.07), (0.1 + 0.09 * j + 0.045 * i, 1.2, 0.05 + 0.074 * i), IRON, bevel=0.005)
    lamp(0.4, 1.6); lamp(1.62, 1.0)


def relay_post():
    """Lantern on an iron shaft; its lens is at z = 1.2 (LENS in relay.rs)."""
    cyl(0.1, 0.22, (0, 0, -0.17), ROCK, seg=8, bevel=0.01)
    cyl(0.075, 0.06, (0, 0, 0.05), ASH, seg=8, r2=0.05, bevel=0.005)
    cyl(0.03, 0.98, (0, 0, 0.1), BLACK, seg=8, r2=0.02, bevel=0)
    for z in (0.14, 0.42, 0.72, 1.0):
        cyl(0.036, 0.022, (0, 0, z), BLACK, seg=8, bevel=0.004)
    for k in range(4):
        with at((0, 0, 0.1), 90 * k):
            side([(.02, 0), (.075, 0), (.03, .16), (.02, .16)], 0.01, (0, 0, 0), BLACK, bevel=0)
            side([(.015, .92), (.06, 1.0), (.06, 1.01), (.015, .97)], 0.008, (0, 0, 0), BLACK, bevel=0)
    pipe([(0.033, 0.0, 0.1), (0.03, 0.0, 1.05)], 0.006, "brass", 6)
    cyl(0.07, 0.02, (0, 0, 1.105), BLACK, seg=6, bevel=0.003)
    ball(0.045, (0, 0, 1.2), "relay", 14)
    for k in range(6):
        a = R(60 * k)
        beam((0.06 * math.cos(a), 0.06 * math.sin(a), 1.12), (0.06 * math.cos(a), 0.06 * math.sin(a), 1.275), 0.005, BLACK, 4)
    cyl(0.078, 0.09, (0, 0, 1.275), BLACK, seg=6, r2=0.008, bevel=0)
    cyl(0.006, 0.07, (0, 0, 1.355), BLACK, seg=4, r2=0.001, bevel=0)


def relay():
    """Iron lattice on stone feet, carrying a lantern; its lens is at z = 1.92."""
    cyl(0.5, 0.36, (0, 0, -0.3), ROCK, (0, 0, R(30)), seg=6, bevel=0.015)
    cyl(0.47, 0.03, (0, 0, 0.05), ASH, (0, 0, R(30)), seg=6, bevel=0.006)
    for k in range(4):
        with at((0, 0, 0.07), 90 * k + 45):
            side([(.14, 0), (.34, 0), (.34, .06), (.27, .14), (.25, .3), (.19, .36), (.14, .36)], 0.09, (0, 0, 0), ASH, bevel=0.007)
    legs = [(R(90 * k + 45), 0.26) for k in range(4)]
    levels = [(0.3, .74), (0.62, 0.56), (0.95, 0.42), (1.3, 0.31), (1.7, 0.24)]
    for (z0, k0), (z1, k1) in zip(levels, levels[1:]):
        for i, (a, r) in enumerate(legs):
            b = legs[(i + 1) % 4][0]
            p, q = Vector((r * k0 * math.cos(a), r * k0 * math.sin(a), z0)), Vector((r * k1 * math.cos(a), r * k1 * math.sin(a), z1))
            p2, q2 = Vector((r * k0 * math.cos(b), r * k0 * math.sin(b), z0)), Vector((r * k1 * math.cos(b), r * k1 * math.sin(b), z1))
            beam(p, q, 0.02, BLACK, 4); beam(p, q2, 0.008, BLACK, 4); beam(p2, q, 0.008, BLACK, 4); beam(q, q2, 0.011, BLACK, 4)
    pipe([(0.0, 0, 0.07), (0.0, 0, 1.7)], 0.018, "worn", 8)
    for k in range(4):
        with at((0, 0, 0.1), 90 * k):
            with at((0, 0.1, 0.72)):
                box((0.12, 0.012, 0.09), (0, 0, 0), ORANGE if k % 2 == 0 else IRON, bevel=0.003)
    cyl(0.15, 0.045, (0, 0, 1.69), ASH, seg=8, bevel=0.008)
    ball(0.085, (0, 0, 1.92), "relay", 18)
    for k in range(8):
        a = R(45 * k + 22.5)
        beam((0.125 * math.cos(a), 0.125 * math.sin(a), 1.73), (0.125 * math.cos(a), 0.125 * math.sin(a), 2.05), 0.009, BLACK, 4)
    for k in range(4):
        with at((0.1 * math.cos(R(90 * k)), 0.1 * math.sin(R(90 * k)), 2.05)):
            cyl(0.01, 0.07, (0, 0, 0), BLACK, seg=4, r2=0.001, bevel=0)
    cyl(0.155, 0.03, (0, 0, 2.04), BLACK, (0, 0, R(22.5)), seg=8, bevel=0.004)
    cyl(0.15, 0.24, (0, 0, 2.07), GREEN, (0, 0, R(22.5)), seg=8, r2=0.01, bevel=0)
    with at((0, 0, 2.29)):
        finial(0.16)


def barracks():
    """Drill hall: buttressed, steep-roofed, with an armoured porch and bag walls."""
    slab(0.86)
    with at((0, -0.28, 0.05), 90):
        gabled(0.6, 1.16, 0.38, 0.4)
        for y in (-0.36, 0.36):
            with at((0.3, y, 0.1), -90):
                lancet(0.14, 0.25)
        for y in (-0.54, -0.2, 0.2, 0.54):
            for s in (-1, 1):
                with at((s * 0.3, y, 0), -90 * s):
                    buttress(0.36, 0.1, 0.07)
        for s in (-1, 1):
            with at((0, s * 0.58, 0.14), 0 if s > 0 else 180):
                lancet(0.2, 0.42, AMBER)
    with at((0, -0.02, 0.05)):                                              # porch
        gabled(0.36, 0.3, 0.32, 0.24, crest=False)
        with at((0, 0.15, 0)):
            armoured_gate(0.19, 0.27)
    with at((0.42, -0.5, 0.42)):
        box((0.12, 0.1, 0.42), (0, 0, 0), BRICK, bevel=0.004); box((0.15, 0.13, 0.03), (0, 0, 0.42), ASH, bevel=0.005)
        for x in (-0.03, 0.03):
            cyl(0.022, 0.07, (x, 0, 0.45), ORANGE, seg=8, r2=0.017, bevel=0)
    sandbags([(-0.62, 0.22), (-0.42, 0.44), (-0.2, 0.52)]); sandbags([(0.62, 0.22), (0.42, 0.44), (0.2, 0.52)])
    for s in (-1, 1):
        lamp(s * 0.26, 0.24, 0.34)
    flag(-0.44, 0.1, 0.05, 0.95, 20)


def factory():
    """Three gabled halls side by side behind an armoured front with two gates."""
    slab(2.3)
    with at((0, -0.62, 0.05)):
        box((2.94, 1.74, 0.1), (0, 0, 0), ROCK, bevel=0.012)
        for i, x in enumerate((-0.96, 0, 0.96)):
            with at((x, 0, 0)):
                gabled(0.96, 1.64, 0.78, 0.5)
                with at((0, -0.35, 1.2)):                                       # ridge vent
                    box((0.17, 0.5, 0.13), (0, 0, 0), IRON, bevel=0.006)
                    for s in (-1, 1):
                        with at((s * 0.085, 0, 0.02), -90 * s):
                            louvre(0.42, 0.08, 3, IRON, BLACK)
                with at((0, 0.82, 0.74)):
                    lancet(0.2, 0.36, AMBER if i != 1 else GLASS)
        for s in (-1, 1):
            for y in (-0.72, -0.36, 0.0, 0.36, 0.72):
                with at((s * 1.44, y, 0), -90 * s):
                    buttress(0.76, 0.17, 0.1, 0.26 if abs(y) > 0.7 else None)
            for y in (-0.54, -0.18, 0.18, 0.54):
                with at((s * 1.44, y, 0.2), -90 * s):
                    lancet(0.16, 0.4)
        for x in (-0.48, 0.48):                                              # gates
            with at((x, 0.83, 0)):
                box((0.8, 0.12, 0.66), (0, 0.02, 0), ASH, bevel=0.012)
                box((0.62, 0.05, 0.54), (0, 0.075, 0), "soot", bevel=0)
                for s in (-1, 1):
                    box((0.305, 0.03, 0.52), (s * 0.156, 0.09, 0), IRON, bevel=0.004)
                    for z in (0.05, 0.24, 0.43):
                        box((0.305, 0.045, 0.024), (s * 0.156, 0.09, z), BLACK, bevel=0)
                        rivets((s * 0.03, 0.114, z + 0.012), (s * 0.28, 0.114, z + 0.012), 7, 0.007, BLACK)
                    beam((s * 0.02, 0.11, 0.07), (s * 0.29, 0.11, 0.42), 0.011, BLACK, 4)
                course(0.8, 0.12, 0.64, 0.04)
                box((0.5, 0.03, 0.1), (0, 0.075, 0.545), ORANGE, bevel=0.004)
                stencil("I" if x < 0 else "II", 0.075, "marking", (0, 0.092, 0.595))
        for x in (-1.42, -0.0, 1.42):
            with at((x, 0.82, 0)):
                buttress(0.98, 0.26, 0.15, 0.42)
        for s in (-1, 1):
            with at((s * 1.13, 0.82, 0.72)):
                hanging(0.16, 0.5)
    for x, y, h in ((-1.0, -1.62, 2.0), (-0.55, -1.68, 1.8)):
        with at((x, y, 0.05)):
            stack(0.12, h)
    for x in (-0.48, 0.48):                                                 # rails out of the gates
        for s in (-1, 1):
            beam((x + s * 0.2, 0.3, 0.06), (x + s * 0.2, 1.45, 0.06), 0.012, BLACK, 4)
        box((0.7, 0.5, 0.006), (x, 0.55, 0.05), "tread", bevel=0)
    with at((-1.5, 0.7, 0.05)):                                              # jib crane
        box((0.26, 0.26, 0.14), (0, 0, 0), ASH, bevel=0.01)
        lattice((0, 0, 0.1), (0, 0, 1.1), 0.13, BLACK, 6, 0.012)
        with at((0, 0, 1.12), -62):
            lattice((0, -0.25, 0), (0, 0.8, 0.12), 0.1, BLACK, 7, 0.009)
            box((0.15, 0.16, 0.15), (0, -0.24, -0.06), IRON, bevel=0.008)
            beam((0, 0.78, 0.1), (0, 0.78, -0.35), 0.005, "soot", 4); box((0.05, 0.04, 0.06), (0, 0.78, -0.4), ORANGE, bevel=0.005)
            beam((0, -0.2, 0.05), (0, 0.0, 0.32), 0.008, BLACK, 4); beam((0, 0.0, 0.32), (0, 0.76, 0.13), 0.004, BLACK, 4); beam((0, 0.0, 0.0), (0, 0.0, 0.32), 0.01, BLACK, 4)
    with at((1.5, 0.2, 0.28)):
        vessel(0.16, 0.85, "worn")
        for y in (0.2, 0.62):
            box((0.26, 0.07, 0.16), (0, y, -0.23), ASH, bevel=0.008)
    pipe([(1.5, 0.35, 0.44), (1.5, 0.35, 0.6), (1.5, 0.05, 0.6)], 0.028, IRON, 10)
    lamp(0, 1.5); lamp(-1.15, 1.2)
    for i, (x, y) in enumerate(((1.0, 1.15), (1.13, 1.08), (1.05, 1.02))):
        drum(x, y, mat=("worn", ORANGE, IRON)[i])


def aircraft_factory():
    """Hangar vaulted to a point, on iron ribs, and a stone watch tower."""
    slab(2.3)
    c = (-0.35, -0.65)

    big = lambda k: [(x * k, z * k) for x, z in pointed(2.1, 1.82)]
    outer, inner = big(1.0), big(0.945)
    with at((*c, 0.05)):
        poly(outer + inner[::-1], 1.9, (0, 0, 0), SLATE, bevel=0)
        poly(big(0.95), 0.05, (0, -0.92, 0), BRICK, bevel=0)
        for i, y in enumerate((-0.94, -0.47, 0.0, 0.47, 0.94)):                 # ribs
            a, b = big(1.03), big(0.93)
            poly(a + b[::-1], 0.07 if i < 4 else 0.12, (0, y, 0), BLACK if i < 4 else ASH, bevel=0.006)
            for s in (-1, 1):
                with at((s * 1.03, y, 0), -90 * s):
                    buttress(0.55, 0.17, 0.12, 0.3 if i in (0, 4) else None)
        beam((0, -0.96, 1.84), (0, 0.96, 1.84), 0.022, "soot", 6)
        for s in (-1, 1):
            for y in (-0.7, -0.235, 0.235, 0.7):                                  # lights low in the vault
                with at((s * 1.045, y, 0.14), -90 * s, tilt=0):
                    lancet(0.18, 0.34)
        with at((0, 1.0, 1.84)):
            finial(0.26)
        with at((0, 1.0, 1.42)):
            box((0.5, 0.03, 0.1), (0, 0, 0), IRON, bevel=0.004); poly(star(0.12), 0.03, (0, 0.012, 0.2), ORANGE, bevel=0)
            stencil("VII", 0.075, "marking", (0, 0.017, 0.05))
        box((1.9, 1.86, 0.012), (0, 0, 0.0), WOOD, bevel=0)
        for y in (-0.5, 0.0, 0.5):                                              # tie beams and lamps
            beam((-0.86, y, 0.86), (0.86, y, 0.86), 0.018, BLACK, 5)
            beam((0, y, 0.86), (0, y, 1.6), 0.01, BLACK, 4)
            box((0.24, 0.06, 0.03), (0, y, 0.8), AMBER, bevel=0)
        for s in (-1, 1):
            box((0.2, 0.6, 0.13), (s * 0.78, -0.2, 0), WOOD, bevel=0.006); box((0.12, 0.2, 0.08), (s * 0.78, -0.1, 0.13), "worn", bevel=0.005)
        facet([(-0.75, [(.02, .2), (.03, .26), (.02, .3)]), (-0.2, [(.06, .14), (.1, .24), (.05, .33)]), (0.2, [(.1, .1), (.14, .22), (.09, .34)]), (0.45, [(.06, .12), (.09, .2), (.05, .28)])], IRON, 0)
    platform(-0.35, 1.18, 0.6)
    with at((1.32, -0.2, 0.05)):                                                # watch tower
        box((0.56, 0.56, 0.12), (0, 0, 0), ROCK, bevel=0.012)
        box((0.42, 0.42, 1.18), (0, 0, 0), BRICK, bevel=0)
        quoins(0.42, 0.42, 1.12, 0.06)
        course(0.42, 0.42, 0.62)
        for k in range(4):
            with at((0, 0, 0), 90 * k):
                with at((0, 0.21, 0.72)):
                    lancet(0.12, 0.3)
                for s in (-1, 1):
                    with at((s * 0.17, 0.21, 0)):
                        buttress(0.58, 0.12, 0.07)
        with at((0, 0.21, 0.1)):
            armoured_gate(0.14, 0.26)
        corbels(0.42, 0.42, 1.13); course(0.42, 0.42, 1.16, 0.035, 0.05)
        battlements(0.52, 0.52, 1.195, 0.09, 0.04, 0.12)
        box((0.32, 0.32, 0.2), (0, 0, 1.2), IRON, bevel=0.006)
        for k in range(4):
            with at((0, 0, 1.27), 90 * k):
                box((0.24, 0.012, 0.08), (0, 0.16, 0), AMBER, bevel=0)
                for x in (-0.04, 0.04):
                    box((0.01, 0.02, 0.08), (x, 0.16, 0), BLACK, bevel=0)
        cyl(0.3, 0.26, (0, 0, 1.4), SLATE, (0, 0, R(45)), seg=4, r2=0.02, bevel=0)
        with at((0, 0, 1.63)):
            mast(0.5, 0.01, BLACK, 2)
        with at((0.2, 0.2, 1.24)):
            searchlight(-20)
    for i, y in enumerate((0.42, 0.86)):
        with at((1.12, y, 0.24), -90):
            vessel(0.14, 0.62, ("worn", ORANGE)[i], 3)
            for q in (0.14, 0.48):
                box((0.22, 0.06, 0.12), (0, q, -0.19), ASH, bevel=0.006)
    lamp(0.5, 1.6); lamp(-1.6, 0.8)
    ammo_box(0.72, 0.62, 0.05, 0.2, 12, WOOD, BLACK); ammo_box(0.72, 0.62, 0.15, 0.18, 35, WOOD, BLACK)


def shipyard():
    slab(2.3)
    import alliance
    alliance.slip(BLACK, WOOD, WOOD, BLACK)
    with at((0, -1.2, 0.05), 90):
        gabled(0.92, 2.5, 0.62, 0.5)
        for y in (-1.15, -0.72, 0.72, 1.15):
            with at((0.46, y, 0), -90):
                buttress(0.6, 0.15, 0.1, 0.24 if abs(y) > 1 else None)
        for y in (-0.94, -0.56, 0.56, 0.94):
            with at((0.46, y, 0.16), -90):
                lancet(0.17, 0.38)
        for s in (-1, 1):
            with at((0, s * 1.25, 0.2), 0 if s > 0 else 180):
                lancet(0.28, 0.62, AMBER, 3)
    with at((0, -0.8, 0.05)):                                                  # gabled gatehouse over the slip
        gabled(0.92, 0.3, 0.72, 0.5)
        with at((0, 0.15, 0)):
            armoured_gate(0.56, 0.58)
            with at((0, 0, 0.74)):
                lancet(0.2, 0.34, AMBER)
            for s in (-1, 1):
                with at((s * 0.43, 0, 0)):
                    buttress(0.8, 0.14, 0.1, 0.3)
    with at((-0.95, -1.5, 0.05)):
        stack(0.11, 1.75)
    for s in (-1, 1):                                                            # travelling gantry
        x = s * 1.0
        for y in (0.12, 0.88):
            beam((x, y, 0.08), (x, 0.5 + (y - 0.5) * 0.4, 1.42), 0.03, BLACK, 4)
            box((0.12, 0.16, 0.08), (x, y, 0.05), IRON, bevel=0.008)
        for k in range(4):
            t, u = k / 4, (k + 1) / 4
            p = lambda q, z: Vector((x, 0.5 + q * (0.38 - 0.228 * z), 0.08 + 1.34 * z))
            beam(p(-1, t), p(1, u), 0.01, BLACK, 4); beam(p(1, t), p(-1, u), 0.01, BLACK, 4); beam(p(-1, u), p(1, u), 0.012, BLACK, 4)
        beam((x, -0.6, 0.075), (x, 1.5, 0.075), 0.018, BLACK, 4)
    lattice((-1.2, 0.5, 1.5), (1.2, 0.5, 1.5), 0.18, BLACK, 14, 0.015)
    with at((0.28, 0.5, 1.58)):
        box((0.28, 0.28, 0.16), (0, 0, 0), ORANGE, bevel=0.01)
        with at((0, 0.14, 0.05)):
            box((0.18, 0.012, 0.07), (0, 0, 0), GLASS, bevel=0)
        cyl(0.2, 0.09, (0, 0, 0.16), BLACK, (0, 0, R(45)), seg=4, r2=0.03, bevel=0)
        for q in (-0.03, 0.03):
            beam((q, 0, 0), (q, 0, -0.72), 0.004, "soot", 4)
        box((0.1, 0.05, 0.06), (0, 0, -0.78), IRON, bevel=0.006)
    facet([(-.55, [(.1, .24), (.2, .32), (.22, .46)]), (-.1, [(.12, .21), (.24, .32), (.25, .47)]), (.45, [(.1, .21), (.21, .32), (.22, .48)]), (.95, [(.03, .24), (.09, .34), (.1, .5)]), (1.12, [(.004, .3), (.008, .4), (.01, .53)])], IRON, 0)
    for y in (-0.3, 0.1, 0.5):
        box((0.56, 0.06, 0.14), (0, y, 0.1), WOOD, bevel=0.005)
        for s in (-1, 1):
            beam((s * 0.38, y, 0.08), (s * 0.23, y, 0.42), 0.015, WOOD, 4)
    for i in range(4):
        box((0.1, 0.8, 0.05), (1.5 + 0.11 * (i % 3), 0.3, 0.05 + 0.055 * (i // 3)), WOOD, bevel=0.004)
    ammo_box(-1.5, 0.45, 0.05, 0.22, 10, WOOD, BLACK); ammo_box(-1.62, 0.15, 0.05, 0.2, -12, WOOD, BLACK); drum(-1.4, 0.2, mat=ORANGE)
    for s in (-1, 1):
        lamp(s * 0.88, 3.3, 0.42)
    lamp(-1.35, 0.95); lamp(1.35, 0.95)


def depot():
    """Stone magazine under slates, shells and crates in the yard, a hand crane."""
    slab(0.86)
    with at((-0.3, -0.26, 0.05), 90):
        gabled(0.5, 0.62, 0.32, 0.3, ROCK)
        for y in (-0.28, 0.0, 0.28):
            with at((0.25, y, 0), -90):
                buttress(0.3, 0.09, 0.07, mat=ASH)
        with at((0, -0.31, 0), 180):
            armoured_gate(0.22, 0.3)
    with at((-0.3, -0.01, 0.05)):
        with at((-0.14, 0, 0.0)):
            armoured_gate(0.14, 0.2)
    with at((0.36, -0.32, 0.05)):                                               # shells, standing on a rack
        box((0.52, 0.3, 0.035), (0, 0, 0), WOOD, bevel=0.004)
        for k in range(5):
            for j in range(3):
                x, y = -0.2 + 0.1 * k, -0.095 + 0.095 * j
                cyl(0.038, 0.17, (x, y, 0.035), "brass", seg=12, bevel=0)
                lathe([(0.038, 0), (0.03, 0.07), (0, 0.13)], (x, y, 0.205), ORANGE if (k + j) % 4 == 0 else BLACK, seg=12)
        for z in (0.08, 0.17):
            railing([(-.26, .15), (.26, .15)], z - 0.12, 0.12, BLACK)
    for x, y, z, s, t in ((-0.52, 0.28, 0.05, 0.24, 10), (-0.26, 0.34, 0.05, 0.24, -8), (-0.4, 0.31, 0.17, 0.22, 25)):
        ammo_box(x, y, z, s, t, WOOD, BLACK)
    with at((0.14, 0.42, 0.05), -60):
        box((0.2, 0.2, 0.09), (0, 0, 0), ASH, bevel=0.008)
        lattice((0, 0, 0.08), (0, 0, 0.62), 0.09, BLACK, 5, 0.008)
        lattice((0, -0.1, 0.62), (0, 0.42, 0.74), 0.07, BLACK, 5, 0.007)
        beam((0, 0.4, 0.72), (0, 0.4, 0.34), 0.004, "soot", 4)
        ammo_box(0, 0.4, 0.23, 0.17, 0, WOOD, BLACK)
    for i, (x, y) in enumerate(((0.5, 0.14), (0.58, 0.02), (0.42, 0.04))):
        drum(x, y, mat=(ORANGE, "worn", IRON)[i])
    lamp(-0.62, -0.05, 0.42)


def academy():
    """Eight-sided hall of study under a tall roof, with a library wing and a signal mast."""
    slab(2.3)
    c = (-0.42, -0.45)
    with at((*c, 0.05)):
        plan = lambda r: [(r * math.cos(R(45 * k + 22.5)), r * math.sin(R(45 * k + 22.5))) for k in range(8)]
        prism(plan(1.14), 0.12, (0, 0, 0), ROCK, bevel=0.014)
        prism(plan(1.04), 0.52, (0, 0, 0), BRICK, bevel=0)                         # ambulatory
        prism(plan(1.08), 0.04, (0, 0, 0.5), ASH, bevel=0.008)
        prism(plan(1.03), 0.2, (0, 0, 0.54), SLATE, plan(0.72), bevel=0)
        prism(plan(0.72), 0.62, (0, 0, 0.5), BRICK, bevel=0)                       # upper stage
        prism(plan(0.77), 0.045, (0, 0, 1.08), ASH, bevel=0.008)
        ap, up = 1.04 * math.cos(R(22.5)), 0.72 * math.cos(R(22.5))
        for k in range(8):
            with at((0, 0, 0), 45 * k):
                if k != 0:
                    for x in (-0.2, 0.2):
                        with at((x, ap, 0.14)):
                            lancet(0.17, 0.32)
                with at((0, up, 0.76)):
                    lancet(0.24, 0.3, AMBER if k in (0, 3, 6) else GLASS)
            with at((0, 0, 0), 45 * k + 22.5):
                with at((0, 1.02, 0)):
                    buttress(0.62, 0.2, 0.11, 0.4)
                beam((0, 1.06, 0.66), (0, 0.72, 0.98), 0.026, ASH, 4)              # flyers
                with at((0, 0.7, 1.1)):
                    pinnacle(0.075, 0.32)
        cyl(0.74, 0.95, (0, 0, 1.12), SLATE, (0, 0, R(22.5)), seg=8, r2=0.13, bevel=0)
        for k in range(8):
            a = R(45 * k + 22.5)
            beam((0.74 * math.cos(a), 0.74 * math.sin(a), 1.12), (0.13 * math.cos(a), 0.13 * math.sin(a), 2.07), 0.016, GREEN, 5)
        cyl(0.17, 0.03, (0, 0, 2.05), ASH, (0, 0, R(22.5)), seg=8, bevel=0.005)      # lantern
        cyl(0.1, 0.17, (0, 0, 2.08), AMBER, (0, 0, R(22.5)), seg=8, bevel=0)
        for k in range(8):
            a = R(45 * k + 22.5)
            beam((0.115 * math.cos(a), 0.115 * math.sin(a), 2.08), (0.115 * math.cos(a), 0.115 * math.sin(a), 2.26), 0.012, BLACK, 4)
        cyl(0.17, 0.32, (0, 0, 2.25), GREEN, (0, 0, R(22.5)), seg=8, r2=0.008, bevel=0)
        with at((0, 0, 2.54)):
            finial(0.24)
        with at((0, ap + 0.1, 0)):                                                 # porch
            gabled(0.46, 0.34, 0.42, 0.34, crest=False)
            with at((0, 0.17, 0)):
                portal(0.22, 0.36)
    with at((1.25, -0.68, 0.05)):                                                 # library
        gabled(0.7, 1.24, 0.52, 0.5)
        for y in (-0.6, -0.2, 0.2, 0.6):
            with at((0.35, y, 0), -90):
                buttress(0.5, 0.14, 0.09)
        for y in (-0.4, 0.0, 0.4):
            with at((0.35, y, 0.14), -90):
                lancet(0.17, 0.33)
        with at((0, 0.62, 0.16)):
            lancet(0.3, 0.6, AMBER, 3)
        with at((0.0, -0.4, 0.94)):
            box((0.13, 0.13, 0.4), (0, 0, 0), BRICK, bevel=0.004); box((0.17, 0.17, 0.03), (0, 0, 0.4), ASH, bevel=0.005); cyl(0.035, 0.09, (0, 0, 0.43), ORANGE, seg=8, r2=0.028, bevel=0)
    with at((1.12, 0.78, 0.05)):                                                   # signal mast on a stone foot
        prism(rect(0.44, 0.44, 0.1), 0.14, (0, 0, 0), ROCK, bevel=0.012); prism(rect(0.38, 0.38, 0.09), 0.05, (0, 0, 0.14), ASH, bevel=0.008)
        lattice((0, 0, 0.19), (0, 0, 1.25), 0.17, BLACK, 7, 0.012)
        for z in (0.75, 1.0, 1.25):
            torus(0.19, 0.012, (0, 0, z), "brass", seg=24)
            for k in range(4):
                a = R(90 * k + 45)
                beam((0.05 * math.cos(a), 0.05 * math.sin(a), z), (0.19 * math.cos(a), 0.19 * math.sin(a), z), 0.007, BLACK, 4)
        with at((0, 0, 1.25)):
            mast(0.5, 0.01, BLACK, 2)
        with at((0.26, 0.1, 0.0)):
            box((0.16, 0.12, 0.24), (0, 0, 0), IRON, bevel=0.006)
    cable((1.12, 0.78, 1.25), (1.25, -0.1, 1.06), 0.006, 0.1, BLACK)
    fence([(0.35, 1.45), (1.0, 1.4), (1.62, 0.85)])
    lamp(-0.75, 1.0); lamp(-0.08, 1.0); lamp(-1.75, 0.3)
    with at((-1.25, 0.98, 0.05)):
        flag(0, 0, 0, 0.9, 15)


# --- units ----------------------------------------------------------------------------

def lantern(r=0.036):
    """Round headlamp in a cage."""
    cyl(r, 0.05, (0, -0.02, 0), BLACK, FWD, seg=14, bevel=0.004)
    cyl(r * 0.8, 0.034, (0, 0, 0), "light", FWD, seg=12, bevel=0)
    for k in range(2):
        a = R(90 * k + 45)
        beam((-r * math.cos(a), 0.037, -r * math.sin(a)), (r * math.cos(a), 0.037, r * math.sin(a)), 0.003, BLACK, 4)


def vision(w):
    """Slit behind a riveted visor."""
    box((w + 0.03, 0.03, 0.05), (0, 0, 0), IRON, bevel=0.005)
    box((w, 0.034, 0.014), (0, 0, 0.018), AMBER, bevel=0)


def grille(w, h, n=4):
    """Air intake with pointed openings."""
    box((w, 0.016, h), (0, 0, 0), IRON, bevel=0.004)
    for i in range(n):
        with at((-w / 2 + w * (i + 0.5) / n, 0.009, h * 0.12)):
            poly(pointed(w / n * 0.62, h * 0.78), 0.004, (0, 0, 0), "soot", bevel=0)


def riveted(w, h, nx=4, nz=1, mat=OXIDE, seed=1, alt=None):
    plating(w, h, nx, nz, mat, seed=seed, t=0.016, gap=0.006, alt=alt, bolt=BLACK)


def mcv():
    """Armoured crawler with a works on its back: gun-metal cab, steep roof, two funnels."""
    side([(-.86, .17), (.82, .17), (.9, .26), (.84, .34), (-.86, .34)], 0.46, (0, 0, 0), IRON, bevel=0.01)
    track(0.19, -0.64, 0.62, 0.34, 0.17, 0.35, 7, BLACK, IRON)
    for s in (-1, 1):
        box((0.21, 1.62, 0.025), (s * 0.35, -0.02, 0.365), OXIDE, bevel=0.006)
        for y in (-0.6, -0.2, 0.2, 0.6):
            side([(.0, 0), (.09, .0), (0, -.09)], 0.02, (s * 0.445, y - 0.04, 0.366), BLACK, bevel=0)
        with at((s * 0.17, 0.9, 0.29)):
            lantern(0.042)
        box((0.045, 0.02, 0.045), (s * 0.32, -0.88, 0.38), "beacon", bevel=0.003)
    # cab
    side([(.24, .34), (.84, .34), (.88, .42), (.8, .5), (.68, .72), (.24, .74)], 0.5, (0, 0, 0), OXIDE, bevel=0.01)
    side([(.2, .73), (.72, .71), (.7, .75), (.2, .775)], 0.56, (0, 0, 0), IRON, bevel=0.006)
    with at((0, 0.742, 0.585), tilt=28):
        box((0.44, 0.02, 0.12), (0, 0, 0), IRON, bevel=0.005)
        for x in (-0.145, 0, 0.145):
            box((0.115, 0.024, 0.075), (x, 0, 0.022), GLASS, bevel=0)
    with at((0, 0.868, 0.36)):
        grille(0.24, 0.09, 6)
    for s in (-1, 1):
        with at((s * 0.25, 0.5, 0.4), -90 * s):
            riveted(0.44, 0.13, 3, 1, OXIDE, 3 + s, ORANGE)
        with at((s * 0.251, 0.5, 0.57), -90 * s):
            box((0.17, 0.02, 0.1), (0, 0, 0), IRON, bevel=0.004); box((0.14, 0.024, 0.07), (0, 0, 0.015), GLASS, bevel=0)
    poly(star(0.09), 0.006, (0, 0.46, 0.765), "marking", (R(-92), 0, 0), bevel=0)
    # the works
    with at((0, -0.34, 0.34)):
        gabled(0.52, 1.0, 0.3, 0.2, OXIDE, coping=False, crest=False, mat=IRON)
        for s in (-1, 1):
            for y in (-0.33, 0, 0.33):
                with at((s * 0.262, y, 0.03), -90 * s):
                    arch_frame(0.17, 0.23, 0.02, 0.022, BLACK)
                    poly(pointed(0.17, 0.23), 0.01, (0, 0.003, 0), "soot" if y else GLASS, bevel=0)
            for y in (-0.485, -0.165, 0.165, 0.485):
                with at((s * 0.26, y, 0), -90 * s):
                    side([(0, 0), (.055, 0), (.055, .05), (.02, .29), (0, .3)], 0.035, (0, 0, 0), BLACK, bevel=0.003)
        with at((0, -0.5, 0.02), 180):
            box((0.26, 0.02, 0.26), (0, 0.004, 0), IRON, bevel=0.004); rivets((-0.11, 0.016, 0.03), (0.11, 0.016, 0.03), 5, 0.007, BLACK); rivets((-0.11, 0.016, 0.23), (0.11, 0.016, 0.23), 5, 0.007, BLACK)
        for x in (-0.12, 0.12):
            with at((x, 0.37, 0.36)):
                funnel(0.04, 0.36)
        lattice((0.0, -0.45, 0.55), (0.0, 0.2, 0.6), 0.09, BLACK, 6, 0.008)                       # folded crane
        box((0.13, 0.14, 0.1), (0, -0.42, 0.5), ORANGE, bevel=0.006)


def drone():
    """Riveted iron body under four hooped rotors."""
    facet([(-.24, [(.05, -.05), (.075, .0), (.05, .06)]), (-.1, [(.09, -.085), (.115, .0), (.07, .09)]), (.12, [(.09, -.085), (.115, .0), (.07, .09)]), (.24, [(.05, -.06), (.07, .0), (.045, .05)])], OXIDE, 0.006)
    for y in (-0.1, 0.12):
        facet([(y - .012, [(.095, -.09), (.121, .0), (.075, .095)]), (y + .012, [(.095, -.09), (.121, .0), (.075, .095)])], BLACK, 0)
    with at((0, 0.245, 0)):
        lantern(0.034)
    poly(star(0.05), 0.004, (0, 0.01, 0.092), "marking", (R(-90), 0, 0), bevel=0)
    for s in (-1, 1):
        with at((s * 0.105, 0.01, -0.03), -90 * s, tilt=10):
            grille(0.13, 0.06, 4)
        cyl(0.026, 0.2, (s * 0.07, -0.24, 0.085), IRON, FWD, seg=10, bevel=0.005)
        for y in (0.14, -0.14):
            beam((s * 0.08, y, -0.07), (s * 0.15, y, -0.2), 0.009, BLACK, 5)
        beam((s * 0.15, 0.22, -0.205), (s * 0.15, -0.2, -0.205), 0.011, BLACK, 6)
    with at((0, -0.17, 0.08)):
        funnel(0.018, 0.1)
    for x in (-0.34, 0.34):
        for y in (-0.31, 0.31):
            for dz in (0.03, -0.045):
                beam((x * 0.22, y * 0.36, dz), (x * 0.98, y * 0.98, 0.03), 0.011, BLACK, 5)
            torus(0.208, 0.014, (x, y, 0.05), BLACK, seg=22)
            torus(0.208, 0.007, (x, y, 0.078), ORANGE if y > 0 else IRON, seg=22)
            for k in range(4):
                a = R(90 * k + 45)
                beam((x, y, 0.035), (x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 0.045), 0.006, BLACK, 4)
            cyl(0.032, 0.05, (x, y, 0.012), IRON, seg=10, bevel=0.004)
    beam((0, 0.12, -0.08), (0, 0.17, -0.17), 0.018, IRON, 8); cyl(0.017, 0.045, (0, 0.17, -0.215), AMBER, seg=8, r2=0.025, bevel=0)


def drone_rotor():
    cyl(0.022, 0.032, (0, 0, -0.01), BLACK, seg=10, bevel=0.003)
    for k in range(4):
        a = R(90 * k)
        box((0.165, 0.04, 0.006), (0.099 * math.cos(a), 0.099 * math.sin(a), 0.003), WOOD, (R(15), 0, a), bevel=0)


def trooper(launcher):
    remap.update(camo="leather", cloth="greatcoat", glass=AMBER, metal=BLACK, hazard=ORANGE, skin="leather", dark=BLACK)
    rifleman(launcher)
    remap.clear()
    prism(rect(0.13, 0.115, 0.03), 0.13, (0, -0.002, 0.105), "greatcoat", rect(0.1, 0.09, 0.024), bevel=0.004)              # coat skirts
    side([(-.043, .262), (-.05, .35), (.03, .362), (.062, .325), (.056, .255)], 0.088, (0, 0, 0), IRON, bevel=0.007)         # breastplate
    poly(star(0.02), 0.004, (0.0, 0.066, 0.31), ORANGE, bevel=0)
    for s in (-1, 1):
        for i in range(3):                                                      # lames over the shoulders
            with at((s * (0.068 + 0.009 * i), -0.004, 0.362 - 0.017 * i), lean=s * (24 + 14 * i)):
                box((0.042, 0.06, 0.013), (0, 0, 0), IRON if i else OXIDE, bevel=0.003)
    lathe([(0.066, 0.0), (0.064, 0.008), (0.046, 0.018), (0.043, 0.034), (0.03, 0.05), (0.0, 0.058)], (0, 0, 0.427), IRON, seg=16)     # kettle hat
    box((0.006, 0.075, 0.012), (0, 0, 0.476), BLACK, bevel=0)
    cyl(0.016, 0.026, (0, 0.03, 0.392), BLACK, FWD, seg=8, bevel=0.002)                                                    # respirator
    for s in (-1, 1):
        box((0.016, 0.01, 0.012), (s * 0.015, 0.035, 0.415), AMBER, bevel=0)
    if not launcher:
        box((0.09, 0.05, 0.1), (0, -0.108, 0.25), "leather", bevel=0.007)
        cyl(0.02, 0.1, (-0.05, -0.108, 0.37), "greatcoat", (0, R(90), 0), seg=8, bevel=0.004)


def rifleman_sf():
    trooper(False)


def rocketeer_sf():
    trooper(True)


def leg():
    remap.update(camo=IRON, cloth="greatcoat", rubber="leather")
    rifleman_leg()
    remap.clear()


def apc():
    """Slab-sided half-track."""
    side([(-.76, .17), (.3, .17), (.34, .3), (.34, .49), (-.7, .49), (-.78, .36)], 0.46, (0, 0, 0), OXIDE, bevel=0.01)
    side([(.3, .16), (.72, .16), (.78, .24), (.76, .36), (.4, .42), (.3, .42)], 0.32, (0, 0, 0), OXIDE, bevel=0.01)            # bonnet
    for s in (-1, 1):
        tyre(s * 0.27, 0.56, 0.16, 0.11, IRON)
        side([(.36, .27), (.42, .355), (.7, .355), (.77, .26), (.74, .26), (.68, .33), (.44, .33), (.39, .27)], 0.12, (s * 0.265, 0, 0), IRON, bevel=0.004)     # wings
        with at((s * 0.235, -0.18, 0.31), -90 * s):
            riveted(1.0, 0.16, 5, 1, OXIDE, 5 + s, ORANGE)
        for y in (-0.5, -0.15, 0.2):
            with at((s * 0.255, y, 0.375), -90 * s):
                box((0.07, 0.012, 0.02), (0, 0, 0), "soot", bevel=0)
        box((0.14, 1.0, 0.02), (s * 0.3, -0.24, 0.29), IRON, bevel=0.004)
        with at((s * 0.12, 0.775, 0.3)):
            lantern(0.032)
        with at((s * 0.162, 0.55, 0.27), -90 * s):
            grille(0.2, 0.09, 5)
        with at((s * 0.1, 0.335, 0.43)):
            vision(0.11)
        box((0.04, 0.02, 0.04), (s * 0.18, -0.755, 0.42), "beacon", bevel=0)
        rivets((s * 0.2, -0.66, 0.492), (s * 0.2, 0.3, 0.492), 15, 0.007, BLACK)
        ammo_box(s * 0.13, -0.56, 0.488, 0.15, 90, WOOD, BLACK)
    track(0.14, -0.58, 0.1, 0.27, 0.13, 0.3, 5, BLACK, IRON, 0.05)
    with at((0, 0.782, 0.19)):
        grille(0.2, 0.14, 5)
    box((0.52, 0.04, 0.05), (0, 0.8, 0.14), BLACK, bevel=0.006)
    for x in (-0.18, 0.18):
        with at((x, -0.68, 0.45)):
            funnel(0.022, 0.24)
    cyl(0.2, 0.02, (0, -0.02, 0.482), BLACK, seg=20, bevel=0.004)
    with at((0, -0.768, 0.2), 180, tilt=5):
        box((0.3, 0.02, 0.2), (0, 0, 0), IRON, bevel=0.005); rivets((-0.12, 0.013, 0.03), (0.12, 0.013, 0.03), 6, 0.007, BLACK); rivets((-0.12, 0.013, 0.17), (0.12, 0.013, 0.17), 6, 0.007, BLACK)
    poly(star(0.075), 0.006, (0, 0.55, 0.402), "marking", (R(-81), 0, 0), bevel=0)


def apc_turret():
    """Eight-sided turret with a heavy machine cannon; muzzle 0.77 forward at z = 0.08."""
    plan = lambda r: [(r * math.cos(R(45 * k + 22.5)), -0.02 + r * math.sin(R(45 * k + 22.5))) for k in range(8)]
    prism(plan(0.175), 0.13, (0, 0, 0), OXIDE, plan(0.15), bevel=0.007)
    prism(plan(0.182), 0.02, (0, 0, 0.0), BLACK, bevel=0)
    for k in range(8):
        with at((0, -0.02, 0), 45 * k):
            rivets((-0.045, 0.158, 0.03), (0.045, 0.158, 0.03), 3, 0.006, BLACK); rivets((-0.04, 0.148, 0.108), (0.04, 0.148, 0.108), 3, 0.006, BLACK)
    prism([(0.055 * math.cos(R(60 * k)) - 0.04, 0.055 * math.sin(R(60 * k)) - 0.06) for k in range(6)], 0.03, (0, 0, 0.13), IRON, bevel=0.004)
    box((0.11, 0.07, 0.11), (0, 0.14, 0.025), IRON, bevel=0.008)
    cyl(0.026, 0.3, (0, 0.17, 0.08), BLACK, FWD, seg=10, bevel=0.003)
    for y in (0.22, 0.28, 0.34, 0.4):
        cyl(0.031, 0.012, (0, y, 0.08), BLACK, FWD, seg=10, bevel=0)
    cyl(0.014, 0.3, (0, 0.46, 0.08), IRON, FWD, seg=8, bevel=0); cyl(0.022, 0.05, (0, 0.72, 0.08), BLACK, FWD, seg=8, bevel=0.003)
    box((0.05, 0.12, 0.09), (0.15, 0.06, 0.05), WOOD, bevel=0.004)
    with at((-0.09, 0.1, 0.13)):
        with at((0, 0, 0.035)):
            lantern(0.026)
    poly(star(0.045), 0.006, (0.05, -0.05, 0.133), "marking", (R(-90), 0, 0), bevel=0)


def tank():
    """High-tracked breakthrough tank, sponsons over the runs, twin exhausts."""
    side([(-.82, .12), (-.86, .3), (-.76, .4), (.36, .4), (.62, .33), (.8, .22), (.74, .12)], 0.52, (0, 0, 0), OXIDE, bevel=0.012)
    track(0.23, -0.64, 0.64, 0.4, 0.2, 0.37, 7, BLACK, IRON)
    for s in (-1, 1):
        side([(-.84, .395), (.74, .395), (.92, .33), (.95, .35), (.76, .425), (-.84, .425)], 0.23, (s * 0.375, 0, 0), IRON, bevel=0.005)
        for i in range(5):                                                       # side plates, with pointed cut-outs
            y = -0.6 + 0.3 * i
            with at((s * 0.482, y, 0.2), -90 * s):
                box((0.285, 0.024, 0.2), (0, 0, 0), (OXIDE, IRON, ORANGE, OXIDE, OXIDE)[i], bevel=0.005)
                rivets((-0.12, 0.014, 0.025), (0.12, 0.014, 0.025), 6, 0.007, BLACK); rivets((-0.12, 0.014, 0.175), (0.12, 0.014, 0.175), 6, 0.007, BLACK)
                if i in (1, 3):
                    with at((0, 0.01, 0.045)):
                        poly(pointed(0.05, 0.1), 0.006, (0, 0, 0), "soot", bevel=0); arch_frame(0.05, 0.1, 0.012, 0.012, BLACK)
        with at((s * 0.2, 0.79, 0.31)):
            lantern(0.036)
        with at((s * 0.15, -0.62, 0.38), 0):
            funnel(0.036, 0.26)
        cyl(0.05, 0.3, (s * 0.2, -0.84, 0.35), IRON, FWD, seg=12, bevel=0.008)
        box((0.04, 0.02, 0.04), (s * 0.36, -0.86, 0.4), "beacon", bevel=0)
        ammo_box(s * 0.38, -0.55, 0.425, 0.2, 90, WOOD, BLACK)
    with at((0, 0.5, 0.375), tilt=-15):
        box((0.44, 0.24, 0.02), (0, 0, 0), IRON, bevel=0.005); rivets((-0.19, 0.1, 0.022), (0.19, 0.1, 0.022), 8, 0.008, BLACK); rivets((-0.19, -0.1, 0.022), (0.19, -0.1, 0.022), 8, 0.008, BLACK)
        poly(star(0.075), 0.006, (0, 0, 0.024), "marking", (R(-90), 0, 0), bevel=0)
    for k in range(6):                                                           # engine deck
        box((0.3, 0.018, 0.016), (0, -0.36 - 0.035 * k, 0.4), BLACK, (R(28), 0, 0), bevel=0)
    for i in range(3):
        box((0.12, 0.05, 0.05), (-0.15 + 0.15 * i, 0.775, 0.18), BLACK, (R(-40), 0, 0), bevel=0.004)             # spare links
    cyl(0.29, 0.02, (0, -0.06, 0.375), BLACK, seg=24, bevel=0)


def tank_turret():
    """Slab turret with a bustle; muzzle 1.1 forward at z = 0.11."""
    body = [(0.17, 0.22), (-0.17, 0.22), (-0.28, 0.02), (-0.26, -0.26), (-0.16, -0.42), (0.16, -0.42), (0.26, -0.26), (0.28, 0.02)]
    prism(body, 0.2, (0, 0, 0.0), OXIDE, [(x * 0.88, y * 0.92) for x, y in body], bevel=0.01)
    for a, b in zip(body, body[1:] + body[:1]):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        d = b - a
        with at((a + b) / 2, math.degrees(math.atan2(d.y, d.x)) + 180, tilt=8):
            n = max(3, int(d.length / 0.045))
            rivets((-d.length * 0.42, 0.004, 0.03), (d.length * 0.42, 0.004, 0.03), n, 0.007, BLACK)
            rivets((-d.length * 0.38, 0.004, 0.17), (d.length * 0.38, 0.004, 0.17), n, 0.007, BLACK)
    prism([(x * 0.6, y * 0.6 - 0.02) for x, y in body], 0.02, (0, 0, 0.195), IRON, bevel=0.005)
    side([(.18, .02), (.27, .03), (.31, .08), (.31, .14), (.27, .185), (.18, .19)], 0.24, (0, 0, 0), IRON, bevel=0.01)       # mantlet
    cyl(0.055, 0.2, (0, 0.28, 0.11), BLACK, FWD, seg=14, r2=0.046, bevel=0.004)
    cyl(0.036, 0.56, (0, 0.44, 0.11), IRON, FWD, seg=14, bevel=0)
    for y in (0.5, 0.74):
        cyl(0.045, 0.03, (0, y, 0.11), BLACK, FWD, seg=14, bevel=0.003)
    cyl(0.055, 0.12, (0, 0.98, 0.11), BLACK, FWD, seg=8, bevel=0.006)                                                        # brake
    for y in (1.015, 1.055):
        box((0.116, 0.016, 0.05), (0, y, 0.085), "soot", bevel=0)
    with at((-0.1, -0.12, 0.21)):                                                 # cupola
        prism([(0.08 * math.cos(R(45 * k + 22)), 0.08 * math.sin(R(45 * k + 22))) for k in range(8)], 0.07, (0, 0, 0), IRON, bevel=0.005)
        for k in range(8):
            with at((0, 0, 0.032), 45 * k):
                box((0.035, 0.008, 0.016), (0, 0.074, 0), AMBER, bevel=0)
        cyl(0.06, 0.016, (0, 0, 0.07), OXIDE, seg=12, bevel=0.004)
    for s in (-1, 1):
        with at((s * 0.245, -0.12, 0.07), -90 * s, tilt=8):
            box((0.14, 0.022, 0.07), (0, 0, 0), ORANGE, bevel=0.004)
        for k in range(3):
            beam((s * 0.2, 0.1 + 0.035 * k, 0.17), (s * 0.27, 0.13 + 0.035 * k, 0.215), 0.012, BLACK, 7)
    with at((0.13, 0.12, 0.225)):
        lantern(0.032)
    box((0.3, 0.09, 0.11), (0, -0.44, 0.04), WOOD, bevel=0.006)
    for x in (-0.09, 0.09):
        box((0.02, 0.095, 0.115), (x, -0.44, 0.038), BLACK, bevel=0)
    flag(0.15, -0.34, 0.18, 0.42, -90)


def gunboat():
    """Ironclad: ram bow, armoured casemate, one tall funnel."""
    import alliance
    alliance.boat_hull([(-1.12, .2, .14, -.08, .15), (-.95, .26, .2, -.14, .15), (-.3, .29, .2, -.18, .15), (.4, .27, .15, -.18, .16), (.8, .19, .08, -.17, .18), (1.1, .08, .03, -.16, .2), (1.24, .012, .01, -.12, .2)], OXIDE)
    side([(1.05, -.13), (1.34, -.07), (1.3, .02), (1.1, .1)], 0.05, (0, 0, 0), BLACK, bevel=0.006)
    box((0.42, 1.66, 0.012), (0, -0.2, 0.152), WOOD, bevel=0)
    for s in (-1, 1):
        for (y0, w0), (y1, w1) in (((-1.0, .25), (-.3, .29)), ((-.3, .29), (.4, .27)), ((.4, .27), (.8, .19)), ((.8, .19), (1.1, .08))):
            a, b = Vector((s * w0, y0, 0.14)), Vector((s * w1, y1, 0.15 + max(0, y1 - .4) * .06))
            beam(a, b, 0.018, BLACK, 5); beam(a - Vector((s * 0.008, 0, 0.05)), b - Vector((s * 0.012, 0, 0.05)), 0.011, ORANGE, 4)
        rivets((s * 0.27, -0.9, 0.06), (s * 0.275, 0.35, 0.06), 22, 0.007, BLACK)
        railing([(s * 0.2, -1.05), (s * 0.24, -0.62)], 0.155, 0.09, BLACK)
        cyl(0.035, 0.03, (s * 0.12, 0.98, 0.1), BLACK, (0, R(90 * s), 0), seg=10)
    side([(-.62, .15), (.2, .16), (.1, .36), (-.54, .36)], 0.36, (0, 0, 0), OXIDE, bevel=0.01)                                # casemate
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.18, .19), (.24, .06), (.24, -.5), (.18, -.61))][::s], 0.205, (0, 0, 0.153), IRON, [(s * a, b) for a, b in ((.18, .1), (.2, .03), (.2, -.46), (.18, -.54))][::s], bevel=0.005)
        for y in (-0.42, -0.22, -0.02):
            with at((s * 0.232, y, 0.185), -90 * s, tilt=11):
                poly(pointed(0.075, 0.12), 0.012, (0, 0, 0), "soot", bevel=0); arch_frame(0.075, 0.12, 0.014, 0.018, BLACK)
        with at((s * 0.236, -0.22, 0.17), -90 * s, tilt=11):
            rivets((-0.27, 0.004, 0.16), (0.27, 0.004, 0.16), 12, 0.006, BLACK)
    prism([(-.13, .06), (-.13, -.1), (.13, -.1), (.13, .06), (.06, .12), (-.06, .12)][::1], 0.16, (0, 0, 0.36), OXIDE, bevel=0.006)   # bridge
    with at((0, 0.121, 0.43)):
        box((0.1, 0.01, 0.045), (0, 0, 0), AMBER, bevel=0)
    for s in (-1, 1):
        with at((s * 0.097, 0.09, 0.43), -41 * s):
            box((0.07, 0.01, 0.045), (0, 0, 0), AMBER, bevel=0)
        with at((s * 0.131, -0.02, 0.43), -90 * s):
            box((0.1, 0.01, 0.045), (0, 0, 0), AMBER, bevel=0)
    box((0.34, 0.28, 0.02), (0, 0.0, 0.52), IRON, bevel=0.005)
    with at((0, 0.03, 0.54)):
        searchlight(0)
    with at((0, -0.3, 0.35)):
        funnel(0.075, 0.5)
        cyl(0.079, 0.06, (0, 0, 0.36), ORANGE, seg=16, bevel=0)
    for s in (-1, 1):
        cable((s * 0.05, -0.3, 0.78), (s * 0.2, -0.5, 0.37), 0.003, 0, BLACK, 2)
        with at((s * 0.13, -0.42, 0.355)):
            lathe([(0.018, 0), (0.018, 0.08), (0.03, 0.12), (0.034, 0.13), (0.02, 0.13)], (0, 0, 0), IRON, seg=10)
    beam((0, -0.12, 0.52), (0, -0.14, 1.0), 0.009, BLACK, 6); beam((-0.1, -0.13, 0.86), (0.1, -0.13, 0.86), 0.005, BLACK, 4)
    ammo_box(0.1, -0.8, 0.158, 0.16, 90, WOOD, BLACK); ammo_box(-0.1, -0.78, 0.158, 0.16, 80, WOOD, BLACK)
    flag(0, -1.08, 0.15, 0.42, -90)


def gunboat_turret():
    """Drum turret with twin guns; muzzles 0.65 forward at z = 0.12."""
    cyl(0.16, 0.11, (0, 0, -0.02), OXIDE, seg=16, r2=0.145, bevel=0.006)
    cyl(0.166, 0.018, (0, 0, -0.012), BLACK, seg=20, bevel=0)
    cyl(0.14, 0.022, (0, 0, 0.09), IRON, seg=16, r2=0.1, bevel=0)
    for k in range(14):
        a = R(360 / 14 * k)
        ball(0.007, (0.151 * math.cos(a), 0.151 * math.sin(a), 0.066), BLACK, 6)
    box((0.17, 0.06, 0.09), (0, 0.13, 0.0), IRON, bevel=0.008)
    for s in (-1, 1):
        with at((s * 0.045, 0.12, 0.075), tilt=4):
            cyl(0.028, 0.2, (0, 0, 0), BLACK, FWD, seg=12, r2=0.024, bevel=0.003); cyl(0.017, 0.33, (0, 0.18, 0), IRON, FWD, seg=10, bevel=0); cyl(0.024, 0.04, (0, 0.49, 0), BLACK, FWD, seg=10, bevel=0.003)
    cyl(0.04, 0.03, (-0.05, -0.05, 0.108), BLACK, seg=10, bevel=0.004)
    poly(star(0.04), 0.006, (0.05, -0.04, 0.114), "marking", (R(-90), 0, 0), bevel=0)


def helicopter():
    """Heavy riveted gunship: framed glasshouse nose, twin engines, a braced tail."""
    facet([(.36, [(.08, -.17), (.14, -.07), (.09, .1)]), (.1, [(.1, -.19), (.165, -.04), (.11, .15)]), (-.2, [(.1, -.17), (.16, -.02), (.11, .16)]), (-.42, [(.055, -.09), (.095, .03), (.07, .15)]), (-1.12, [(.02, .1), (.038, .16), (.025, .22)]), (-1.22, [(.015, .13), (.025, .17), (.015, .21)])], OXIDE, 0.008)
    nose = [(.36, [(.078, -.165), (.136, -.07), (.088, .096)]), (.55, [(.062, -.14), (.11, -.07), (.066, .035)]), (.68, [(.03, -.1), (.055, -.07), (.032, -.03)])]
    facet(nose, GLASS, 0)
    for s in (-1, 1):                                                            # glazing bars
        for i in range(3):
            for (ya, ra), (yb, rb) in zip(nose, nose[1:]):
                beam((s * ra[i][0], ya, ra[i][1]), (s * rb[i][0], yb, rb[i][1]), 0.007, BLACK, 4)
        for y, r in nose:
            beam((s * r[0][0], y, r[0][1]), (s * r[1][0], y, r[1][1]), 0.007, BLACK, 4); beam((s * r[1][0], y, r[1][1]), (s * r[2][0], y, r[2][1]), 0.007, BLACK, 4)
    for y, r in nose:
        beam((-r[2][0], y, r[2][1]), (r[2][0], y, r[2][1]), 0.007, BLACK, 4)
    side([(-.32, .12), (.14, .13), (.1, .2), (-.04, .235), (-.28, .19)], 0.13, (0, 0, 0), IRON, bevel=0.008)
    cyl(0.032, 0.1, (0, 0, 0.21), BLACK, seg=10, r2=0.022)
    for s in (-1, 1):
        cyl(0.055, 0.34, (s * 0.135, -0.27, 0.15), IRON, FWD, seg=12, bevel=0.01)
        for y in (-0.2, -0.05):
            cyl(0.059, 0.016, (s * 0.135, y, 0.15), BLACK, FWD, seg=12, bevel=0)
        cyl(0.04, 0.005, (s * 0.135, 0.069, 0.15), "soot", FWD, seg=12, bevel=0)
        pipe([(s * 0.135, -0.27, 0.15), (s * 0.14, -0.35, 0.15), (s * 0.2, -0.4, 0.17)], 0.024, BLACK, 8)
        for y in (-0.14, 0.04, 0.22):
            with at((s * 0.158, y, -0.03), -90 * s, tilt=6):
                box((0.15, 0.014, 0.09), (0, 0, -0.02), ORANGE if y == 0.04 else OXIDE, bevel=0.003); rivets((-0.06, 0.009, -0.008), (0.06, 0.009, -0.008), 4, 0.006, BLACK); rivets((-0.06, 0.009, 0.056), (0.06, 0.009, 0.056), 4, 0.006, BLACK)
        box((0.32, 0.14, 0.02), (s * 0.3, -0.02, -0.045), IRON, (0, R(4 * s), 0), bevel=0.004)                    # stub wing on struts
        beam((s * 0.14, -0.02, 0.09), (s * 0.42, -0.02, -0.035), 0.009, BLACK, 5)
        for x in (0.26, 0.4):
            cyl(0.04, 0.26, (s * x, -0.17, -0.1), BLACK, FWD, seg=12, bevel=0.004)
            for k in range(5):
                a = R(72 * k)
                lathe([(0.01, 0), (0.008, 0.02), (0, 0.035)], (s * x + 0.022 * math.cos(a), 0.088, -0.1 + 0.022 * math.sin(a)), ORANGE, FWD, 6)
        beam((s * 0.09, 0.24, -0.15), (s * 0.17, 0.26, -0.22), 0.011, BLACK, 6); cyl(0.03, 0.024, (s * 0.17 - 0.012, 0.26, -0.225), "rubber", (0, R(90), 0), seg=12)
        beam((s * 0.06, -0.42, 0.03), (s * 0.028, -1.05, 0.105), 0.008, BLACK, 4)
    beam((0, -0.95, 0.12), (0, -1.0, 0.0), 0.009, BLACK, 5); cyl(0.022, 0.018, (-0.009, -1.0, 0.0), "rubber", (0, R(90), 0), seg=10)
    side([(-1.02, .2), (-1.16, .18), (-1.26, .32), (-1.24, .52), (-1.13, .5), (-1.04, .32)], 0.026, (0, 0, 0), ORANGE, bevel=0.005)
    poly(star(0.05), 0.032, (0, -1.15, 0.38), "marking", (0, 0, R(90)), bevel=0)
    box((0.44, 0.12, 0.014), (0, -0.98, 0.17), OXIDE, bevel=0.003)
    cyl(0.018, 0.07, (0, -1.13, 0.3), BLACK, (0, R(90), 0), seg=10)
    cyl(0.045, 0.09, (0, 0.36, -0.185), BLACK, FWD, seg=12, bevel=0.005); cyl(0.014, 0.32, (0, 0.43, -0.185), IRON, FWD, seg=8, bevel=0)
    for y in (0.5, 0.56, 0.62):
        cyl(0.02, 0.01, (0, y, -0.185), BLACK, FWD, seg=8, bevel=0)
    cyl(0.021, 0.04, (0, 0.72, -0.185), BLACK, FWD, seg=8, bevel=0)


def helicopter_rotor():
    cyl(0.05, 0.03, (0, 0, -0.01), BLACK, seg=12, bevel=0.004); cyl(0.028, 0.035, (0, 0, 0.02), IRON, seg=10, r2=0.016, bevel=0)
    for k in range(4):
        with at((0, 0, 0.003), 90 * k + 20):
            beam((0, 0, 0), (0.26, 0, 0), 0.013, BLACK, 6)
            box((0.64, 0.078, 0.01), (0.54, 0, -0.005), IRON, (R(4), 0, 0), bevel=0)
            box((0.09, 0.08, 0.012), (0.76, 0, -0.006), ORANGE, (R(4), 0, 0), bevel=0)


def helicopter_tail_rotor():
    cyl(0.02, 0.022, (-0.011, 0, 0), BLACK, (0, R(90), 0), seg=10, bevel=0)
    for k in range(4):
        a = R(90 * k)
        box((0.006, 0.034, 0.165), (0, 0.015 * -math.sin(a), 0.015 * math.cos(a)), IRON, (a, 0, 0), bevel=0)


def gatling():
    """Stone bastion; the gun turns on top of it at z = 0.42."""
    slab(0.86)
    plan = lambda r: [(r * math.cos(R(45 * k + 22.5)), r * math.sin(R(45 * k + 22.5))) for k in range(8)]
    prism(plan(0.52), 0.1, (0, 0, 0.05), ROCK, plan(0.48), bevel=0.012)
    prism(plan(0.42), 0.26, (0, 0, 0.13), BRICK, plan(0.37), bevel=0)
    prism(plan(0.41), 0.035, (0, 0, 0.35), ASH, bevel=0.007)
    cyl(0.27, 0.05, (0, 0, 0.375), IRON, seg=20, bevel=0.006)
    for k in range(8):
        with at((0, 0, 0.12), 45 * k + 22.5):
            with at((0, 0.38, 0)):
                buttress(0.25, 0.12, 0.08)
        with at((0, 0, 0.16), 45 * k):
            with at((0, 0.372, 0)):
                if k % 2:
                    poly(pointed(0.09, 0.14), 0.012, (0, 0.0, 0), "soot", bevel=0); arch_frame(0.09, 0.14, 0.018, 0.022)
                else:
                    box((0.16, 0.02, 0.13), (0, 0.004, 0.01), IRON, bevel=0.004); rivets((-0.06, 0.016, 0.03), (0.06, 0.016, 0.03), 4, 0.007, BLACK); rivets((-0.06, 0.016, 0.12), (0.06, 0.016, 0.12), 4, 0.007, BLACK)
    ammo_box(0.5, 0.3, 0.05, 0.2, 40, WOOD, BLACK); ammo_box(-0.5, 0.32, 0.05, 0.2, -30, WOOD, BLACK)
    bag_wall((-0.3, -0.6), (0.3, -0.6), 2, 0.05); lamp(-0.62, -0.1, 0.36)


def gatling_turret():
    """Armoured shield and a rotary gun; muzzle 0.8 forward at z = 0.2."""
    cyl(0.25, 0.05, (0, 0, 0), BLACK, seg=20, bevel=0.006)
    for s in (-1, 1):
        side([(-.2, .04), (.14, .04), (.18, .2), (.1, .3), (-.1, .3)], 0.035, (s * 0.12, 0, 0), IRON, bevel=0.006)
        prism([(s * a, b) for a, b in ((.075, .2), (.24, .1), (.25, .125), (.08, .235))][::s], 0.34, (0, 0, 0.05), OXIDE, bevel=0.005)        # shield wings
        with at((s * 0.164, 0.165, 0.05), -31 * s):
            rivets((-0.07, 0.022, 0.03), (0.07, 0.022, 0.03), 4, 0.008, BLACK); rivets((-0.07, 0.022, 0.31), (0.07, 0.022, 0.31), 4, 0.008, BLACK)
            box((0.12, 0.012, 0.05), (0, 0.019, 0.16), ORANGE, bevel=0)
    box((0.17, 0.03, 0.09), (0, 0.215, 0.3), OXIDE, bevel=0.005)
    cyl(0.095, 0.3, (0, -0.16, 0.2), IRON, FWD, seg=16, bevel=0.01)
    for y in (-0.12, 0.08):
        cyl(0.101, 0.025, (0, y, 0.2), BLACK, FWD, seg=16, bevel=0)
    for k in range(6):
        a = R(60 * k)
        cyl(0.018, 0.62, (0.048 * math.cos(a), 0.15, 0.2 + 0.048 * math.sin(a)), IRON, FWD, seg=8, bevel=0)
    for y in (0.3, 0.52, 0.74):
        cyl(0.075, 0.028, (0, y, 0.2), BLACK, FWD, seg=14, bevel=0.003)
    box((0.12, 0.13, 0.13), (0, -0.04, 0.28), WOOD, bevel=0.006)
    for y in (-0.08, 0.0):
        box((0.125, 0.018, 0.135), (0, y, 0.278), BLACK, bevel=0)
    with at((0.17, -0.02, 0.3)):
        lantern(0.034)


def nest():
    """Ring of bags between timber posts, iron plates to the front. No slab: soldiers stand on the ground."""
    for a, b, m, t in nest_sides(0.66):
        bag_wall(a, b, 5)
        for p in (a, b):
            box((0.07, 0.07, 0.42), (p.x * 1.06, p.y * 1.06, -0.06), WOOD, (0, 0, t), bevel=0.006)
            cyl(0.045, 0.03, (p.x * 1.06, p.y * 1.06, 0.36), BLACK, (0, 0, t + R(45)), seg=4, r2=0.01, bevel=0)
    for a, b, m, t in list(nest_sides(0.745))[1:3]:
        with at((m.x, m.y, -0.02), math.degrees(t) + 180):
            riveted((b - a).length * 0.86, 0.27, 3, 1, IRON, 4, ORANGE)
    ammo_box(0.0, 0.42, 0.0, 0.17, 20, WOOD, BLACK); ammo_box(0.19, 0.36, 0.0, 0.16, -25, WOOD, BLACK)
    flag(0.62, -0.42, 0.0, 0.85)


MODELS = {
    "hq": hq, "solar": solar, "battery": battery, "pump": pump, "mine": mine, "steelworks": steelworks, "relay_post":
    relay_post, "relay": relay, "barracks": barracks, "factory": factory, "aircraft_factory": aircraft_factory,
    "shipyard": shipyard, "academy": academy, "supply_depot": depot, "mcv": mcv, "drone": drone, "drone_rotor":
    drone_rotor, "rifleman": rifleman_sf, "rifleman_leg": leg, "rocketeer": rocketeer_sf, "apc": apc, "apc_turret":
    apc_turret, "tank": tank, "tank_turret": tank_turret, "gunboat": gunboat, "gunboat_turret": gunboat_turret,
    "helicopter": helicopter, "helicopter_rotor": helicopter_rotor, "helicopter_tail_rotor": helicopter_tail_rotor,
    "gatling": gatling, "gatling_turret": gatling_turret, "nest": nest,
}
