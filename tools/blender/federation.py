"""StarFederation models: riveted iron, brass, brick, boilers and smokestacks.

Doors, pads, turret mounts and muzzles sit where `exit` in tech.ron, `attachments`
in units.rs and `muzzle` in tech.ron expect them; both factions share those.
"""
from kit import *

IRON, RUST, BRASS, COPPER, BRICK, WOOD = "iron", "patina", "brass", "copper", "brick", "timber"
ROOF = "rust"              # corrugated sheet
AMBER, GLASS, ORANGE = "glow_amber", "glass_sf", "orange"
FWD = (R(-90), 0, 0)      # turns local +Z to the front


def slab(r):
    """Stone slab in a riveted iron hoop."""
    turn = 0 if r > 1 else 30
    cyl(r - 0.05, 0.42, (0, 0, -0.36), "cobble", (0, 0, R(turn)), seg=6, bevel=0.02)
    cyl(r, 0.4, (0, 0, -0.375), RUST, (0, 0, R(turn)), seg=6, bevel=0.012)
    for k in range(6):
        a, b = R(turn + 60 * k + 30), R(turn + 60 * k + 90)
        p, q = Vector((math.cos(a), math.sin(a), 0)) * (r - 0.025), Vector((math.cos(b), math.sin(b), 0)) * (r - 0.025)
        rivets(p.lerp(q, 0.04) + Vector((0, 0, 0.026)), p.lerp(q, 0.96) + Vector((0, 0, 0.026)), int(r * 11), 0.012, IRON)


def gear(r, loc, mat=BRASS, rot=(0, 0, 0), depth=0.05, teeth=14, spokes=5):
    """Spoked cog facing the front."""
    bm = bmesh.new()
    n = teeth * 4
    ro = [r if k % 4 < 2 else r * 0.87 for k in range(n)]
    pt = lambda q, k, y: bm.verts.new((q * math.cos(math.tau * k / n), y, q * math.sin(math.tau * k / n)))
    rows = [[pt(ro[k], k, -depth / 2), pt(ro[k], k, depth / 2), pt(r * 0.68, k, depth / 2), pt(r * 0.68, k, -depth / 2)] for k in range(n)]
    for k in range(n):
        a, b = rows[k], rows[(k + 1) % n]
        for i in range(4):
            bm.faces.new((a[i], a[(i + 1) % 4], b[(i + 1) % 4], b[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, mat, loc, rot, smooth=25)
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    for k in range(spokes):
        a = math.tau * k / spokes
        beam(m.translation, m @ Vector((r * 0.72 * math.cos(a), 0, r * 0.72 * math.sin(a))), r * 0.07, mat, 8)
    d = (m.to_3x3() @ Vector((0, 1, 0)))
    beam(m.translation - d * depth * 0.8, m.translation + d * depth * 0.8, r * 0.2, IRON, 16)


def boiler(r, length, loc, rot=FWD, mat=COPPER, hoops=4, band=BRASS):
    """Riveted pressure vessel with domed ends, along local Z from loc."""
    k = r * 0.35
    lathe([(0, 0), (r * 0.6, k * 0.3), (r * 0.92, k * 0.75), (r, k), (r, length - k), (r * 0.92, length - k * 0.75), (r * 0.6, length - k * 0.3), (0, length)],
          loc, mat, rot, 32, 45)
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    for i in range(hoops):
        z = k + (length - 2 * k) * i / max(1, hoops - 1)
        cyl(r * 1.03, 0.03, m @ Vector((0, 0, z - 0.015)), band, rot, seg=32, bevel=0.004)
        bm = bmesh.new()
        for j in range(18):
            a = math.tau * j / 18
            bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.009, matrix=Matrix.Translation(m @ Vector((r * 1.035 * math.cos(a), r * 1.035 * math.sin(a), z))))
        add(bm, IRON)


def stack(x, y, z, r, h, mat=RUST):
    """Smokestack with a flared crown."""
    lathe([(r * 1.35, 0), (r * 1.3, 0.06), (r, 0.12), (r * 0.86, h * 0.9), (r * 1.12, h * 0.94), (r * 1.2, h), (r * 0.9, h)], (x, y, z), mat, seg=24)
    cyl(r * 0.88, 0.012, (x, y, z + h - 0.004), "soot", seg=20, bevel=0)
    for k in (0.3, 0.62):
        cyl(r * (1.03 - 0.14 * k), 0.035, (x, y, z + h * k), BRASS, seg=24, bevel=0.004)


def brick_stack(x, y, r, h, z=0.05):
    lathe([(r * 1.35, 0), (r * 1.35, 0.14), (r * 1.1, 0.2), (r * 0.8, h * 0.9), (r * 0.98, h * 0.93), (r * 0.98, h), (r * 0.7, h)], (x, y, z), BRICK, seg=20, smooth=30)
    cyl(r * 0.7, 0.012, (x, y, z + h - 0.004), "soot", seg=20, bevel=0)
    for k in (0.35, 0.6, 0.82):
        cyl(r * (1.12 - 0.36 * k), 0.03, (x, y, z + h * k), IRON, seg=20, bevel=0.004)


def arch(w, h, loc, rot=(0, 0, 0), mat=AMBER, bars=True):
    """Round-headed window facing local +Y; loc is the middle of the sill."""
    def out(w, h):
        r = w / 2
        return [(-r, 0), (r, 0)] + [(r * math.cos(R(18 * k)), h - r + r * math.sin(R(18 * k))) for k in range(11)]
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    poly(out(w + 0.05, h + 0.025), 0.04, loc, IRON, rot, bevel=0.004)
    poly(out(w, h), 0.05, m @ Vector((0, 0.002, 0.004)), mat, rot, bevel=0)
    if bars:
        beam(m @ Vector((0, 0.028, 0)), m @ Vector((0, 0.028, h)), 0.006, IRON, 4)
        for k in (0.33, 0.66):
            beam(m @ Vector((-w / 2, 0.028, h * k)), m @ Vector((w / 2, 0.028, h * k)), 0.005, IRON, 4)
    box((w + 0.08, 0.07, 0.02), m @ Vector((0, 0.01, -0.02)), "cobble", rot, bevel=0.004)


def gauge(r, loc, rot=(0, 0, 0)):
    """Pressure dial facing local +Y."""
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    q = (m.to_quaternion() @ Euler(FWD).to_quaternion()).to_euler()
    cyl(r, 0.03, loc, BRASS, q, seg=24, bevel=0.004)
    cyl(r * 0.8, 0.034, loc, "marking", q, seg=24, bevel=0)
    beam(m @ Vector((0, 0.037, 0)), m @ Vector((r * 0.45, 0.037, r * 0.45)), r * 0.05, "soot", 4)


def gaslamp(x, y, h=0.62):
    cyl(0.035, 0.05, (x, y, 0.05), IRON, seg=10)
    beam((x, y, 0.05), (x, y, h), 0.014, IRON, 8)
    cyl(0.03, 0.09, (x, y, h), AMBER, seg=6, r2=0.045, bevel=0)
    cyl(0.055, 0.05, (x, y, h + 0.09), BRASS, seg=6, r2=0.008, bevel=0)


def banner(x, y, z, h=0.5, turn=0.0):
    """Orange pennant on a brass pole."""
    beam((x, y, z), (x, y, z + h), 0.011, BRASS, 8)
    ball(0.022, (x, y, z + h), BRASS, 10)
    poly([(0.01, 0.0), (0.32, 0.05), (0.24, 0.1), (0.32, 0.16), (0.01, 0.2)], 0.008, (x, y, z + h - 0.24), ORANGE, (0, 0, turn), bevel=0)


def plates(w, h, loc, rot=(0, 0, 0), nx=4, nz=2, mats=(RUST, IRON, RUST, ORANGE)):
    """Patchwork of riveted plates facing local +Y."""
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    rng = random.Random(f"{w}{h}{loc}")
    for i in range(nx):
        for j in range(nz):
            cx, z = -w / 2 + w * (i + 0.5) / nx, h * j / nz
            pw, ph = w / nx * 0.98, h / nz * 0.98
            box((pw, 0.02 + rng.uniform(0, 0.012), ph), m @ Vector((cx, 0, z)), rng.choice(mats), rot, bevel=0.004)
            for zz in (0.02, ph - 0.02):
                rivets(m @ Vector((cx - pw / 2 + 0.02, 0.018, z + zz)), m @ Vector((cx + pw / 2 - 0.02, 0.018, z + zz)), max(2, int(pw / 0.07)), 0.007, BRASS)


def hoop_pad(x, y, r):
    """Timber landing stage with an orange star, as on the federation's flag."""
    cyl(r, 0.03, (x, y, 0.045), WOOD, seg=40, bevel=0.004)
    torus(r, 0.022, (x, y, 0.07), BRASS, seg=40)
    pts = [((0.62 if k % 2 == 0 else 0.26) * r * math.sin(math.pi * k / 5), (0.62 if k % 2 == 0 else 0.26) * r * math.cos(math.pi * k / 5)) for k in range(10)]
    poly(pts, 0.008, (x, y, 0.08), ORANGE, (R(-90), 0, 0), bevel=0)


# --- buildings ------------------------------------------------------------------------

def hq():
    slab(2.3)
    # keep: brick base, iron drum over it
    box((1.9, 1.35, 0.85), (0.5, -0.65, 0.05), BRICK, bevel=0.02)
    box((2.0, 1.45, 0.07), (0.5, -0.65, 0.9), IRON, bevel=0.012)
    for s in (-1, 1):
        box((0.5, 1.2, 0.02), (0.5 + s * 0.66, -0.65, 0.965), ORANGE, bevel=0.004)
    rivets((-0.46, 0.08, 0.935), (1.46, 0.08, 0.935), 24, 0.012, BRASS)
    for x in (-0.12, 0.2, 0.8, 1.12):
        arch(0.18, 0.42, (x, 0.03, 0.3))
    for s in (-1, 1):
        for y in (-1.0, -0.6, -0.2):
            arch(0.18, 0.42, (0.5 + s * 0.955, y, 0.3), (0, 0, R(-90 * s)))
        for y in (0.02, -1.32):                                    # buttresses
            box((0.16, 0.16, 1.0), (0.5 + s * 0.93, y, 0.05), "cobble", bevel=0.012)
            cyl(0.1, 0.12, (0.5 + s * 0.93, y, 1.05), BRASS, seg=4, r2=0.01, rot=(0, 0, R(45)), bevel=0)
    box((0.36, 0.12, 0.5), (0.5, 0.05, 0.05), IRON, bevel=0.01)      # gate
    box((0.27, 0.03, 0.42), (0.5, 0.112, 0.05), WOOD, bevel=0.004)
    for z in (0.14, 0.36):
        box((0.27, 0.036, 0.03), (0.5, 0.113, z), BRASS, bevel=0)
    # clock tower
    t = (0.5, -0.55)
    box((0.72, 0.72, 0.75), (*t, 0.95), BRICK, bevel=0.015)
    box((0.8, 0.8, 0.06), (*t, 1.68), IRON, bevel=0.01)
    box((0.62, 0.62, 0.55), (*t, 1.74), RUST, bevel=0.015)
    for a in range(4):
        q = R(90 * a)
        d = Vector((-math.sin(q), math.cos(q), 0))
        c = Vector((*t, 0)) + d * 0.31
        cyl(0.225, 0.04, c + Vector((0, 0, 2.02)), BRASS, (Euler((0, 0, q)).to_quaternion() @ Euler(FWD).to_quaternion()).to_euler(), seg=32)
        cyl(0.185, 0.046, c + Vector((0, 0, 2.02)), AMBER, (Euler((0, 0, q)).to_quaternion() @ Euler(FWD).to_quaternion()).to_euler(), seg=32, bevel=0)
        f = c + d * 0.052 + Vector((0, 0, 2.02))
        side_ = Vector((d.y, -d.x, 0))
        beam(f, f + Vector((0, 0, 0.14)), 0.009, "soot", 5)
        beam(f, f + side_ * 0.1 + Vector((0, 0, 0.03)), 0.011, "soot", 5)
        rivets(c + side_ * -0.27 + Vector((0, 0, 1.78)) + d * 0.004, c + side_ * 0.27 + Vector((0, 0, 1.78)) + d * 0.004, 9, 0.01, BRASS)
        arch(0.2, 0.4, Vector((*t, 1.12)) + d * 0.365, (0, 0, q))
    box((0.74, 0.74, 0.05), (*t, 2.29), BRASS, bevel=0.01)
    cyl(0.48, 0.5, (*t, 2.34), COPPER, (0, 0, R(45)), seg=4, r2=0.05, bevel=0.01)
    banner(*t, 2.8, 0.55)
    # boiler house beside it
    for y in (-1.1, -0.62):
        boiler(0.24, 1.1, (-1.65, y, 0.36), (0, R(90), 0), hoops=4)
        for x in (-1.4, -0.85):
            box((0.09, 0.4, 0.16), (x, y, 0.05), IRON)
    stack(-1.3, -1.12, 0.55, 0.11, 1.55); stack(-0.95, -0.62, 0.55, 0.09, 1.15)
    pipe([(-1.1, -0.38, 0.4), (-0.75, -0.3, 0.4), (-0.75, -0.3, 0.75), (-0.45, -0.3, 0.75)], 0.05, COPPER)
    gauge(0.09, (-1.66, -0.62, 0.62), (0, 0, R(90)))
    gear(0.34, (1.1, 0.13, 1.18), BRASS, depth=0.07, teeth=16); gear(0.21, (0.65, 0.13, 1.06), RUST, (0, R(8), 0), depth=0.06, teeth=11, spokes=4)
    hoop_pad(-0.95, 1.08, 0.6)
    gaslamp(0.12, 0.85); gaslamp(0.9, 0.85); gaslamp(-1.85, 0.25)
    for i, (x, y) in enumerate(((1.45, 0.75), (1.62, 0.5), (1.3, 0.95))):
        cyl(0.09, 0.2, (x, y, 0.05), RUST if i else ORANGE, seg=16)


def solar():
    """Sun engine: a rack of cells tilted by a cog, heating a small boiler."""
    slab(0.86)
    c, tilt = Vector((0.05, -0.12, 0.52)), R(-36)
    m = Matrix.Translation(c) @ Matrix.Rotation(tilt, 4, "X")
    for i in range(3):
        for j in range(2):
            p = m @ Vector((-0.4 + 0.4 * i, -0.23 + 0.46 * j, 0))
            box((0.37, 0.43, 0.02), p, "solar", (tilt, 0, 0), bevel=0, uv=2.0)
    for x in (-0.6, -0.2, 0.2, 0.6):
        beam(m @ Vector((x, -0.47, 0.012)), m @ Vector((x, 0.47, 0.012)), 0.018, BRASS, 6)
    for y in (-0.47, 0, 0.47):
        beam(m @ Vector((-0.6, y, 0.012)), m @ Vector((0.6, y, 0.012)), 0.018, BRASS, 6)
    for s in (-1, 1):
        x = 0.05 + s * 0.34
        beam((x, 0.15, 0.05), (x, -0.12, 0.5), 0.028, RUST, 6); beam((x, -0.42, 0.05), (x, -0.12, 0.5), 0.028, RUST, 6)
    beam((-0.6, -0.12, 0.47), (0.7, -0.12, 0.47), 0.026, IRON, 10)
    gear(0.21, (0.71, -0.12, 0.47), BRASS, (0, 0, R(-90)), teeth=14)
    gear(0.1, (0.71, -0.02, 0.2), IRON, (0, 0, R(-90)), teeth=9, spokes=3)
    boiler(0.13, 0.5, (-0.62, 0.3, 0.2), (0, R(90), 0), hoops=3)
    for x in (-0.5, -0.25):
        box((0.05, 0.2, 0.09), (x, 0.3, 0.05), IRON)
    stack(-0.52, 0.3, 0.3, 0.035, 0.32)
    pipe([(-0.16, 0.3, 0.2), (0.05, 0.3, 0.2), (0.05, 0.12, 0.3)], 0.022, COPPER, 8)
    gauge(0.05, (-0.37, 0.42, 0.24))


def battery():
    """Great glass jars with copper coils round them."""
    slab(0.86)
    for x, y in ((-0.36, -0.22), (0.34, -0.22), (0.0, 0.3)):
        cyl(0.25, 0.1, (x, y, 0.05), IRON, seg=8, bevel=0.012)
        cyl(0.18, 0.42, (x, y, 0.15), GLASS, seg=28)
        cyl(0.055, 0.44, (x, y, 0.15), AMBER, seg=12, bevel=0)
        for k in range(6):
            torus(0.188, 0.012, (x, y, 0.2 + 0.062 * k), COPPER, (R(4), 0, 0), 28)
        lathe([(0.22, 0), (0.22, 0.05), (0.12, 0.1), (0.05, 0.13)], (x, y, 0.57), BRASS, seg=28)
        beam((x, y, 0.68), (x, y, 0.86), 0.018, IRON, 10)
        for k in range(3):
            cyl(0.045, 0.014, (x, y, 0.71 + 0.04 * k), "marking", seg=16, bevel=0.003)
        ball(0.062, (x, y, 0.9), COPPER, 18)
        for k in range(8):
            a = R(45 * k + 22)
            beam((x + 0.215 * math.cos(a), y + 0.215 * math.sin(a), 0.13), (x + 0.215 * math.cos(a), y + 0.215 * math.sin(a), 0.6), 0.008, BRASS, 5)
    for a, b in (((-0.36, -0.22), (0.34, -0.22)), ((0.34, -0.22), (0, 0.3)), ((0, 0.3), (-0.36, -0.22))):
        m = (Vector((*a, 0)) + Vector((*b, 0))) / 2
        pipe([(*a, 0.9), (m.x, m.y, 0.82), (*b, 0.9)], 0.011, COPPER, 6)
    box((0.2, 0.12, 0.3), (0.52, 0.22, 0.05), WOOD); gauge(0.055, (0.52, 0.28, 0.26))
    box((0.07, 0.02, 0.05), (0.52, 0.285, 0.11), BRASS)


def pump():
    """Beam engine: a nodding beam over a brick engine house, drawing from the shore."""
    slab(0.86)
    box((0.62, 0.5, 0.62), (-0.24, -0.34, 0.05), BRICK, bevel=0.012)
    poly([(-.37, 0), (.37, 0), (0, .24)], 0.6, (-0.24, -0.34, 0.67), ROOF)
    arch(0.15, 0.32, (-0.36, -0.085, 0.24)); arch(0.15, 0.32, (-0.12, -0.085, 0.24))
    stack(-0.45, -0.5, 0.6, 0.06, 0.8)
    for s in (-1, 1):                                              # A-frame and beam
        beam((0.33 + s * 0.09, -0.3, 0.05), (0.33 + s * 0.05, -0.05, 0.92), 0.028, IRON, 6)
        beam((0.33 + s * 0.09, 0.22, 0.05), (0.33 + s * 0.05, -0.05, 0.92), 0.028, IRON, 6)
    tilt = 0.16
    side([(-.62, .02), (-.05, .09), (.05, .09), (.62, .02), (.62, -.03), (.05, -.09), (-.05, -.09), (-.62, -.03)], 0.06, (0.33, -0.05, 0.95), RUST).rotation_euler = (0, -tilt, R(90))
    gear(0.09, (0.375, -0.05, 0.95), BRASS, (0, 0, R(-90)), depth=0.03, teeth=10, spokes=3)
    beam((0.33, 0.55, 1.03), (0.33, 0.55, 0.3), 0.018, BRASS, 10)
    beam((0.33, -0.64, 0.85), (0.33, -0.6, 0.24), 0.018, BRASS, 10)
    gear(0.2, (0.38, -0.58, 0.27), IRON, (0, 0, R(-90)), depth=0.045, teeth=18)
    lathe([(0.13, 0), (0.13, 0.05), (0.09, 0.07), (0.09, 0.28), (0.11, 0.3), (0.03, 0.34)], (0.33, 0.55, 0.05), COPPER, seg=24)
    for x in (0.33, 0.02):
        pipe([(x, 0.5, 0.14), (x, 0.95, 0.14), (x, 1.5, -0.45)], 0.065, RUST, 14)
        for y in (0.68, 0.9):
            cyl(0.085, 0.025, (x, y, 0.14), IRON, FWD, seg=16, bevel=0.003)
    pipe([(0.02, 0.5, 0.14), (0.02, 0.0, 0.14)], 0.05, COPPER)
    torus(0.06, 0.011, (0.02, 0.32, 0.27), ORANGE, seg=20); beam((0.02, 0.32, 0.14), (0.02, 0.32, 0.27), 0.01, IRON, 6)


def mine():
    """Timber and iron headframe with a winding wheel."""
    slab(0.86)
    top = [Vector((s * 0.11, y, 1.02)) for s in (-1, 1) for y in (-0.1, 0.1)]
    for i, (s, y) in enumerate(((-1, -1), (-1, 1), (1, -1), (1, 1))):
        foot = Vector((s * 0.32, y * 0.3, 0.05))
        beam(foot, top[i], 0.034, WOOD, 4)
        cyl(0.055, 0.05, foot, IRON, seg=8)
    for z, k in ((0.35, 0.31), (0.7, 0.66)):
        w, d = 0.32 - 0.21 * k, 0.3 - 0.2 * k
        q = [(-w, -d), (w, -d), (w, d), (-w, d)]
        for a, b in zip(q, q[1:] + q[:1]):
            beam((*a, z), (*b, z), 0.02, WOOD, 4)
            beam((*a, z), (b[0] * 1.32, b[1] * 1.32, z - 0.3), 0.012, IRON, 5)
    box((0.34, 0.32, 0.04), (0, 0, 1.0), IRON)
    gear(0.23, (0, 0, 1.2), RUST, (0, 0, R(90)), depth=0.04, teeth=20, spokes=6)
    for s in (-1, 1):
        beam((s * 0.06, -0.12, 1.02), (s * 0.05, 0, 1.2), 0.018, BRASS, 6); beam((s * 0.06, 0.12, 1.02), (s * 0.05, 0, 1.2), 0.018, BRASS, 6)
    beam((0, 0.22, 1.2), (0, 0.04, 0.1), 0.006, "soot", 5)
    beam((0, -0.2, 1.24), (0.0, -0.56, 0.32), 0.006, "soot", 5)
    box((0.5, 0.3, 0.3), (0, -0.55, 0.05), RUST, bevel=0.01)          # winding house
    poly([(-.28, 0), (.28, 0), (0, .13)], 0.34, (0, -0.55, 0.35), ORANGE)
    stack(0.18, -0.6, 0.38, 0.04, 0.5)
    cyl(0.18, 0.05, (0, 0, 0.05), "soot", seg=16); torus(0.18, 0.03, (0, 0, 0.08), IRON, seg=20)
    for s in (-1, 1):                                              # rails and a tub of ore
        beam((0.42 + s * 0.06, -0.4, 0.07), (0.42 + s * 0.06, 0.45, 0.07), 0.01, IRON, 4)
    for k in range(7):
        box((0.2, 0.035, 0.015), (0.42, -0.36 + 0.13 * k, 0.05), WOOD, bevel=0)
    poly([(-.09, 0), (.09, 0), (.13, .15), (-.13, .15)], 0.26, (0.42, 0.18, 0.11), RUST)
    ore_pile(0.11, 0.09, (0.42, 0.18, 0.24), 8)
    for s in (-1, 1):
        for y in (0.1, 0.26):
            cyl(0.035, 0.02, (0.42 + s * 0.06, y, 0.1), IRON, (0, R(90), 0), seg=12, bevel=0)
    ore_pile(0.2, 0.16, (-0.48, 0.3, 0.05), 5); gaslamp(-0.52, -0.2, 0.45)


def steelworks():
    slab(2.3)
    # brick blast furnace in iron hoops
    f = (-0.55, 0.15)
    lathe([(0.72, 0), (0.7, 0.3), (0.62, 0.36), (0.66, 0.6), (0.48, 1.25), (0.4, 1.35), (0.4, 1.55), (0.28, 1.6)], (*f, 0.05), BRICK, seg=28, smooth=25)
    for z, r in ((0.35, 0.67), (0.66, 0.665), (0.95, 0.585), (1.22, 0.51)):
        torus(r, 0.028, (*f, z), IRON, seg=32)
    cyl(0.33, 0.05, (*f, 1.64), "furnace", seg=20, bevel=0)
    torus(0.36, 0.045, (*f, 1.62), BRASS, seg=28)
    for k in range(6):
        a = R(60 * k + 30)
        arch(0.17, 0.24, (f[0] + 0.7 * math.cos(a), f[1] + 0.7 * math.sin(a), 0.1), (0, 0, a - R(90)), "furnace", False)
        pipe([(f[0] + 0.62 * math.cos(a + .5), f[1] + 0.62 * math.sin(a + .5), 0.45), (f[0] + 0.82 * math.cos(a + .5), f[1] + 0.82 * math.sin(a + .5), 0.5)], 0.035, COPPER, 10)
    torus(0.83, 0.05, (*f, 0.52), COPPER, seg=40)
    # casting hall
    box((1.25, 2.3, 0.75), (1.05, -0.25, 0.05), BRICK, bevel=0.015)
    poly([(-.7, 0), (.7, 0), (.32, .36), (-.32, .36)], 2.42, (1.05, -0.25, 0.8), ROOF)
    box((0.5, 2.1, 0.13), (1.05, -0.25, 1.14), "soot", bevel=0)
    box((0.52, 1.9, 0.05), (1.05, -0.25, 1.17), "furnace", bevel=0)
    box((0.62, 2.2, 0.035), (1.05, -0.25, 1.27), ORANGE)
    for y in (-1.1, -0.7, -0.3, 0.1, 0.5):
        arch(0.2, 0.44, (1.685, y, 0.2), (0, 0, R(-90)))
    box((0.62, 0.05, 0.58), (1.05, 0.9, 0.05), IRON); box((0.5, 0.06, 0.5), (1.05, 0.91, 0.05), "furnace", bevel=0)
    for x in (-0.2, 0.0, 0.2):
        beam((1.05 + x, 0.95, 0.05), (1.05 + x, 0.95, 0.55), 0.012, IRON, 5)
    brick_stack(-1.35, -0.9, 0.19, 2.1); brick_stack(-0.75, -1.3, 0.19, 1.85); brick_stack(-0.1, -1.4, 0.17, 1.6)
    pipe([(*f, 1.6), (-0.55, -0.45, 1.75), (-0.9, -0.85, 1.35), (-0.9, -0.95, 0.4)], 0.085, COPPER, 16)
    lattice((-1.75, 1.0, 0.05), (-0.75, 0.25, 1.62), 0.2, RUST, 9, 0.014)                          # skip hoist
    box((0.2, 0.2, 0.16), (-1.3, 0.66, 0.82), ORANGE, (0, 0, R(-37)), bevel=0.012)
    for i in range(3):
        cyl(0.05, 0.75, (0.1 + 0.11 * i, 0.92, 0.1), IRON, FWD, seg=12)
    ore_pile(0.34, 0.27, (-1.5, 0.72, 0.05), 3); gaslamp(0.28, 1.65); gaslamp(1.75, 1.0)
    gear(0.24, (0.4, 0.42, 0.55), BRASS, (0, 0, R(90)), teeth=14)


def relay_post():
    cyl(0.095, 0.24, (0, 0, -0.17), "cobble", seg=8, bevel=0.01)
    lathe([(0.06, 0.07), (0.06, 0.13), (0.03, 0.17), (0.026, 1.06), (0.05, 1.1)], (0, 0, 0), IRON, seg=12)
    for z in (0.3, 0.6, 0.9):
        cyl(0.036, 0.03, (0, 0, z), BRASS, seg=12, bevel=0.004)
    pipe([(0.05, 0, 0.1), (0.05, 0, 1.05)], 0.008, COPPER, 6)
    cyl(0.065, 0.025, (0, 0, 1.1), BRASS, seg=6, bevel=0.004)
    ball(0.045, (0, 0, 1.2), "relay", 14)
    for k in range(6):                                            # lantern cage
        a = R(60 * k)
        beam((0.056 * math.cos(a), 0.056 * math.sin(a), 1.12), (0.056 * math.cos(a), 0.056 * math.sin(a), 1.27), 0.005, BRASS, 4)
    cyl(0.072, 0.06, (0, 0, 1.27), COPPER, seg=6, r2=0.01, bevel=0)


def relay():
    cyl(0.5, 0.36, (0, 0, -0.3), "cobble", (0, 0, R(30)), seg=6, bevel=0.015)
    legs = [(R(90 * k + 45), 0.26) for k in range(4)]
    levels = [(0.05, 1.0), (0.45, 0.66), (0.85, 0.45), (1.25, 0.32), (1.7, 0.24)]
    for (z0, k0), (z1, k1) in zip(levels, levels[1:]):
        for i, (a, r) in enumerate(legs):
            b = legs[(i + 1) % 4][0]
            p, q = Vector((r * k0 * math.cos(a), r * k0 * math.sin(a), z0)), Vector((r * k1 * math.cos(a), r * k1 * math.sin(a), z1))
            p2, q2 = Vector((r * k0 * math.cos(b), r * k0 * math.sin(b), z0)), Vector((r * k1 * math.cos(b), r * k1 * math.sin(b), z1))
            beam(p, q, 0.02, RUST, 4); beam(p, q2, 0.009, IRON, 4); beam(p2, q, 0.009, IRON, 4); beam(q, q2, 0.012, BRASS, 4)
    boiler(0.1, 0.34, (0.3, -0.18, 0.08), (0, 0, 0), hoops=2); stack(0.3, -0.18, 0.4, 0.022, 0.25)
    pipe([(0.2, -0.14, 0.2), (0.05, -0.05, 0.25), (0.02, 0, 1.7)], 0.014, COPPER, 8)
    cyl(0.14, 0.04, (0, 0, 1.7), BRASS, seg=8)
    ball(0.085, (0, 0, 1.92), "relay", 18)
    for k in range(8):
        a = R(45 * k)
        beam((0.115 * math.cos(a), 0.115 * math.sin(a), 1.73), (0.115 * math.cos(a), 0.115 * math.sin(a), 2.05), 0.008, BRASS, 4)
    lathe([(0.15, 0), (0.12, 0.05), (0.04, 0.12), (0.012, 0.26)], (0, 0, 2.05), COPPER, seg=16)


def barracks():
    slab(0.86)
    n = 14                                                           # riveted barrel-vault hut
    pts = [(0.31 * math.cos(math.pi * k / n), 0.44 * math.sin(math.pi * k / n)) for k in range(n + 1)]
    poly(pts, 1.16, (0, -0.3, 0.05), ROOF, (0, 0, R(90)), bevel=0.006)
    for x in (-0.57, -0.29, 0.0, 0.29, 0.57):
        for a, b in zip(pts, pts[1:]):
            beam((x, -0.3 + a[0] * 1.02, 0.05 + a[1] * 1.02), (x, -0.3 + b[0] * 1.02, 0.05 + b[1] * 1.02), 0.013, IRON, 5)
    for x in (-0.43, -0.15, 0.15, 0.43):
        rivets((x, -0.3 + 0.31 * 0.72, 0.05 + 0.445 * 0.72), (x, -0.3 - 0.31 * 0.72, 0.05 + 0.445 * 0.72), 2, 0.012, BRASS)
    box((0.34, 0.28, 0.36), (0, -0.02, 0.05), BRICK, bevel=0.012)     # porch
    poly([(-.21, 0), (.21, 0), (0, .15)], 0.34, (0, -0.02, 0.41), ORANGE)
    arch(0.17, 0.3, (0, 0.125, 0.05), mat=WOOD, bars=False)
    for s in (-1, 1):
        arch(0.12, 0.17, (s * 0.4, 0.0, 0.12)); gaslamp(s * 0.27, 0.28, 0.38)
    stack(0.42, -0.42, 0.38, 0.045, 0.5)
    sandbags([(-0.62, 0.22), (-0.42, 0.44), (-0.2, 0.5)]); sandbags([(0.62, 0.22), (0.42, 0.44), (0.2, 0.5)])
    banner(-0.42, -0.42, 0.42, 0.6)


def factory():
    slab(2.3)
    box((2.9, 1.7, 0.85), (0, -0.6, 0.05), BRICK, bevel=0.015)
    for i in range(4):                                             # sawtooth roof lit through its steep sides
        x = -1.45 + 0.725 * i
        poly([(0, 0), (.725, 0), (.725, .42)], 1.74, (x, -0.6, 0.9), ORANGE if i == 1 else ROOF, bevel=0.008)
        box((0.02, 1.6, 0.27), (x + 0.735, -0.6, 0.97), AMBER, bevel=0)
        for y in (-1.38, -0.99, -0.6, -0.21, 0.18):
            box((0.03, 0.03, 0.34), (x + 0.74, y, 0.93), IRON, bevel=0)
    for x in (-0.525, 0.525):
        box((0.92, 0.09, 0.78), (x, 0.27, 0.05), IRON, bevel=0.012)
        plates(0.8, 0.68, (x, 0.32, 0.05), nx=2, nz=3, mats=(RUST, IRON, RUST))
        box((0.7, 1.1, 0.012), (x, 0.95, 0.05), WOOD, bevel=0)
        for s in (-1, 1):
            beam((x + s * 0.24, 0.35, 0.07), (x + s * 0.24, 1.5, 0.07), 0.014, IRON, 4)
    gear(0.32, (0, 0.33, 1.02), BRASS, depth=0.08, teeth=16, spokes=6)
    gear(0.2, (-0.47, 0.33, 0.98), RUST, depth=0.07, teeth=11, spokes=4); gear(0.2, (0.47, 0.33, 0.98), RUST, depth=0.07, teeth=11, spokes=4)
    for s in (-1, 1):
        for y in (-1.15, -0.75, -0.35):
            arch(0.2, 0.42, (s * 1.455, y, 0.28), (0, 0, R(-90 * s)))
    brick_stack(-1.0, -1.62, 0.16, 1.9); brick_stack(0.15, -1.65, 0.16, 1.7)
    boiler(0.22, 1.0, (1.45, 0.3, 0.32)); box((0.36, 0.1, 0.14), (1.45, 0.5, 0.05), IRON); box((0.36, 0.1, 0.14), (1.45, 1.05, 0.05), IRON)
    stack(1.45, 0.55, 0.5, 0.07, 0.8); gauge(0.08, (1.45, 1.27, 0.38))
    lattice((-1.5, 0.75, 0.05), (-1.5, 0.75, 1.05), 0.14, RUST, 5)      # jib crane
    lattice((-1.62, 0.72, 1.05), (-0.75, 0.98, 1.2), 0.1, RUST, 6, 0.009)
    beam((-0.8, 0.96, 1.18), (-0.8, 0.96, 0.75), 0.006, "soot", 4); torus(0.035, 0.01, (-0.8, 0.96, 0.72), BRASS, (R(90), 0, 0), 14)
    cyl(0.11, 0.05, (-1.5, 0.75, 1.03), BRASS, seg=16)
    gaslamp(0, 1.6)


def aircraft_factory():
    """Airship shed: riveted ribs and patched sheeting, open to the front."""
    slab(2.3)
    c, n = (-0.35, -0.65), 16
    sect = lambda r, h, y: [Vector((c[0] + r * math.cos(math.pi * k / n), y, 0.05 + h * math.sin(math.pi * k / n) ** 0.8)) for k in range(n + 1)]
    bm = bmesh.new()
    o0, o1, i0, i1 = ([bm.verts.new(p) for p in sect(r, h, y)] for r, h, y in ((1.1, 1.18, -1.6), (1.1, 1.18, 0.35), (1.05, 1.12, -1.55), (1.05, 1.12, 0.35)))
    for k in range(n):
        for q in ((o0[k], o0[k + 1], o1[k + 1], o1[k]), (i0[k], i1[k], i1[k + 1], i0[k + 1]), (o1[k], o1[k + 1], i1[k + 1], i1[k])):
            bm.faces.new(q)
    bm.faces.new(o0); bm.faces.new(i0)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, ROOF, smooth=20)
    for i, y in enumerate((-1.6, -1.11, -0.62, -0.13, 0.35)):
        s = sect(1.12, 1.2, y)
        for a, b in zip(s, s[1:]):
            beam(a, b, 0.03, IRON if i < 4 else BRASS, 6)
        rivets(s[4] + Vector((0, 0.05, 0)), s[4] + Vector((0, 0.38, 0)), 5, 0.012, BRASS) if i < 4 else None
    rng = random.Random(4)
    for _ in range(9):                                             # patches
        k, y = rng.randrange(3, 13), rng.uniform(-1.4, 0.0)
        a, b = sect(1.115, 1.195, y)[k], sect(1.115, 1.195, y)[k + 1]
        box(((b - a).length * 0.95, 0.3, 0.012), (a + b) / 2, rng.choice((ORANGE, IRON, COPPER)), (0, -math.atan2(b.z - a.z, b.x - a.x), 0), bevel=0)
    box((1.9, 1.8, 0.012), (c[0], c[1], 0.055), WOOD, bevel=0)
    loft([(.5, .03, .1, .2), (.3, .13, .02, .28), (-.1, .15, .0, .32), (-.4, .06, .12, .28), (-.8, .03, .18, .26)], COPPER, power=2.2, loc=(c[0], -0.55, 0.2))
    for x in (-0.95, 0.25):
        box((0.06, 1.3, 0.03), (x, -0.6, 0.72), AMBER, bevel=0)
    hoop_pad(-0.35, 1.18, 0.6)
    # signal tower
    t = (1.3, -0.2)
    for s, d in ((-1, -1), (-1, 1), (1, -1), (1, 1)):
        beam((t[0] + s * 0.26, t[1] + d * 0.26, 0.05), (t[0] + s * 0.17, t[1] + d * 0.17, 1.15), 0.03, WOOD, 4)
        for z in (0.1, 0.62):
            beam((t[0] + s * 0.25, t[1] + d * 0.25, z), (t[0] - s * 0.2, t[1] + d * 0.2, z + 0.5), 0.012, IRON, 4)
    cyl(0.36, 0.05, (*t, 1.15), IRON, seg=8); cyl(0.28, 0.32, (*t, 1.2), RUST, seg=8)
    cyl(0.285, 0.14, (*t, 1.31), AMBER, seg=8, bevel=0)
    for k in range(8):
        a = R(45 * k)
        beam((t[0] + 0.285 * math.cos(a), t[1] + 0.285 * math.sin(a), 1.2), (t[0] + 0.285 * math.cos(a), t[1] + 0.285 * math.sin(a), 1.52), 0.014, BRASS, 5)
    cyl(0.36, 0.26, (*t, 1.52), COPPER, seg=8, r2=0.03, bevel=0.006); banner(*t, 1.74, 0.42)
    for i, y in enumerate((0.55, 0.95)):                            # gas holders
        boiler(0.17, 0.5, (1.35, y, 0.05), (0, 0, 0), mat=(ORANGE, COPPER)[i], hoops=3)
    pipe([(1.35, 0.55, 0.53), (1.35, 0.75, 0.62), (1.35, 0.95, 0.53)], 0.022, BRASS, 8)
    gaslamp(0.55, 1.5); gaslamp(-1.6, 0.85)


def shipyard():
    slab(2.3)
    import alliance
    alliance.slip(IRON, WOOD, WOOD, BRASS)
    box((2.5, 0.95, 0.72), (0, -1.25, 0.05), BRICK, bevel=0.015)
    poly([(-1.32, 0), (1.32, 0), (1.05, .34), (-1.05, .34)], 1.02, (0, -1.25, 0.77), ROOF)
    box((0.9, 0.08, 0.6), (0, -0.79, 0.05), IRON); plates(0.76, 0.52, (0, -0.74, 0.05), nx=2, nz=2, mats=(WOOD,))
    for x in (-1.0, -0.7, 0.7, 1.0):
        arch(0.18, 0.4, (x, -0.77, 0.22))
    brick_stack(-0.85, -1.45, 0.14, 1.75); stack(0.75, -1.35, 1.0, 0.08, 0.75)
    for s in (-1, 1):                                              # travelling gantry
        x = s * 1.0
        for y in (0.15, 0.85):
            beam((x, y, 0.05), (x, 0.5, 1.45), 0.04, RUST, 4)
            cyl(0.07, 0.05, (x - 0.025, y, 0.1), IRON, (0, R(90), 0), seg=14)
        beam((x, 0.25, 0.45), (x, 0.75, 0.45), 0.022, RUST, 4); beam((x, 0.36, 0.9), (x, 0.64, 0.9), 0.02, RUST, 4)
        beam((x, -0.5, 0.075), (x, 1.5, 0.075), 0.02, IRON, 4)
    lattice((-1.2, 0.5, 1.5), (1.2, 0.5, 1.5), 0.17, RUST, 12, 0.016)
    box((0.3, 0.32, 0.17), (0.25, 0.5, 1.56), ORANGE, bevel=0.015); gear(0.12, (0.25, 0.68, 1.65), BRASS, teeth=10, spokes=4)
    beam((0.25, 0.5, 1.5), (0.25, 0.5, 0.85), 0.008, "soot", 5); torus(0.045, 0.013, (0.25, 0.5, 0.81), BRASS, (R(90), 0, 0), 14)
    loft([(-.55, .2, .24, .45), (-.2, .25, .2, .45), (.45, .22, .2, .47), (.95, .1, .24, .5), (1.12, .015, .3, .53)], RUST, power=3.5, smooth=30)
    for y in (-0.3, 0.1, 0.5):
        box((0.52, 0.05, 0.16), (0, y, 0.1), WOOD)
    for i, (x, y) in enumerate(((1.5, 0.5), (1.68, 0.25), (1.45, 0.05), (-1.55, 0.6), (-1.6, 0.3))):
        cyl(0.095, 0.21, (x, y, 0.05), (RUST, ORANGE, COPPER)[i % 3], seg=16)
        for z in (0.1, 0.19):
            cyl(0.099, 0.015, (x, y, z), IRON, seg=16, bevel=0)
    for s in (-1, 1):
        cyl(0.03, 0.09, (s * 0.88, 3.3, 0.45), AMBER, seg=6, r2=0.045, bevel=0); beam((s * 0.88, 3.3, 0.05), (s * 0.88, 3.3, 0.45), 0.014, IRON, 6)
        cyl(0.055, 0.05, (s * 0.88, 3.3, 0.54), BRASS, seg=6, r2=0.008, bevel=0)


def crate(x, y, z, s, turn=0.0):
    box((s, s, s * 0.85), (x, y, z), WOOD, (0, 0, turn), bevel=0.004)
    m = Matrix.LocRotScale(Vector((x, y, z)), Euler((0, 0, turn)), None)
    for sx in (-1, 1):
        for sy in (-1, 1):
            box((s * 0.14, s * 0.14, s * 0.87), m @ Vector((sx * s * 0.46, sy * s * 0.46, 0)), IRON, (0, 0, turn), bevel=0)


def depot():
    slab(0.86)
    for x, y, z, s, t in ((-0.52, -0.3, 0.05, 0.27, 0.05), (-0.22, -0.38, 0.05, 0.27, -0.06), (-0.38, -0.34, 0.28, 0.25, 0.2), (-0.55, 0.06, 0.05, 0.24, 0.12)):
        crate(x, y, z, s, t)
    for k in range(5):                                            # brass shells, standing
        for j in range(2):
            x, y = 0.12 + 0.105 * k, -0.42 + 0.11 * j
            cyl(0.043, 0.2, (x, y, 0.05), BRASS, seg=14, bevel=0)
            lathe([(0.043, 0), (0.032, 0.08), (0, 0.14)], (x, y, 0.25), IRON, seg=14)
    box((0.62, 0.3, 0.04), (0.33, -0.365, 0.12), WOOD, bevel=0.004)
    for i, (x, y, z) in enumerate(((0.5, 0.02, 0.05), (0.32, 0.0, 0.05), (0.5, 0.2, 0.05))):
        cyl(0.085, 0.2, (x, y, z), (ORANGE, RUST, RUST)[i], seg=16)
        for h in (0.05, 0.13):
            cyl(0.089, 0.014, (x, y, z + h), IRON, seg=16, bevel=0)
    # steam crane
    cyl(0.15, 0.06, (-0.24, 0.36, 0.05), IRON, seg=16)
    boiler(0.095, 0.3, (-0.33, 0.36, 0.1), (0, 0, 0), hoops=2); stack(-0.33, 0.36, 0.37, 0.026, 0.28)
    lattice((-0.2, 0.36, 0.1), (0.14, 0.42, 0.92), 0.07, RUST, 7, 0.009)
    beam((0.14, 0.42, 0.92), (-0.33, 0.36, 0.42), 0.006, "soot", 4); beam((0.14, 0.42, 0.92), (0.14, 0.42, 0.5), 0.006, "soot", 4)
    gear(0.075, (-0.2, 0.43, 0.17), BRASS, teeth=10, spokes=3, depth=0.03)
    crate(0.14, 0.42, 0.34, 0.17, 0.3)
    gaslamp(0.62, -0.12, 0.5)


def academy():
    slab(2.3)
    c = (-0.4, -0.45)
    cyl(1.05, 0.75, (*c, 0.05), BRICK, seg=16, bevel=0.015)
    cyl(1.13, 0.06, (*c, 0.8), IRON, seg=16); cyl(0.96, 0.2, (*c, 0.86), RUST, seg=32)
    for k in range(16):
        a = R(22.5 * k + 11.25)
        if k not in (3, 4):
            arch(0.2, 0.44, (c[0] + 1.035 * math.cos(a), c[1] + 1.035 * math.sin(a), 0.22), (0, 0, a - R(90)))
        cyl(0.045, 0.75, (c[0] + 1.05 * math.cos(a + R(11.25)), c[1] + 1.05 * math.sin(a + R(11.25)), 0.05), "cobble", seg=8)
    dome(0.92, 0.82, (*c, 1.06), COPPER, seg=40)                      # observatory dome
    for k in range(10):
        a = R(36 * k + 8)
        p = [(c[0] + 0.93 * math.cos(t) * math.cos(a), c[1] + 0.93 * math.cos(t) * math.sin(a), 1.06 + 0.83 * math.sin(t)) for t in (R(15 * j) for j in range(7))]
        for u, v in zip(p, p[1:]):
            beam(u, v, 0.018, BRASS, 5)
    torus(0.95, 0.035, (*c, 1.07), BRASS, seg=40)
    d = Vector((0.45, 0.72, 0.62)).normalized()                      # telescope out of its slit
    o = Vector((*c, 1.25))
    beam(o + d * 0.35, o + d * 1.0, 0.17, "soot", 20)
    beam(o + d * 0.5, o + d * 1.25, 0.12, BRASS, 24); beam(o + d * 1.2, o + d * 1.5, 0.095, COPPER, 24)
    beam(o + d * 1.47, o + d * 1.53, 0.115, BRASS, 24); beam(o + d * 1.53, o + d * 1.535, 0.09, GLASS, 24)
    box((0.42, 0.2, 0.55), (c[0], 0.62, 0.05), IRON, bevel=0.012); arch(0.24, 0.42, (c[0], 0.72, 0.06), mat=WOOD, bars=False)
    for i in range(3):
        box((0.6 - 0.05 * i, 0.12, 0.05), (c[0], 0.98 - 0.12 * i, 0.03 + 0.035 * i), "cobble", bevel=0.004)
    # library wing
    box((0.8, 1.15, 0.6), (1.3, -0.65, 0.05), BRICK, bevel=0.012)
    poly([(-.46, 0), (.46, 0), (0, .4)], 1.25, (1.3, -0.65, 0.65), ROOF)
    for y in (-0.95, -0.65, -0.35):
        arch(0.17, 0.36, (1.705, y, 0.18), (0, 0, R(-90)))
    arch(0.24, 0.42, (1.3, -0.07, 0.15)); stack(1.15, -1.0, 0.85, 0.06, 0.65)
    # armillary sphere
    s = Vector((1.15, 0.8, 0.5))
    lathe([(0.2, 0), (0.18, 0.05), (0.06, 0.1), (0.05, 0.2)], (s.x, s.y, 0.05), "cobble", seg=16)
    for rot in ((0, 0, 0), (R(90), 0, 0), (R(90), 0, R(90)), (R(23), R(20), 0)):
        torus(0.27 if rot != (0, 0, 0) else 0.3, 0.013, s, BRASS, rot, 36)
    ball(0.085, s, AMBER, 18); ball(0.03, s + Vector((0.2, 0.05, 0.08)), COPPER, 12)
    beam(s - Vector((0, 0, 0.3)), s + Vector((0, 0, 0.32)), 0.01, IRON, 6)
    banner(1.3, -0.1, 0.95, 0.5); gaslamp(0.2, 1.15); gaslamp(-1.0, 1.25)


# --- units ----------------------------------------------------------------------------

def spoked(x, y, r, w, mat=IRON, n=8):
    """Traction-engine wheel with cleats."""
    s = 1 if x > 0 else -1
    q = (0, R(90), 0)
    bm = bmesh.new()
    k_ = 32
    rows = [[bm.verts.new((dx, a * math.cos(math.tau * k / k_), a * math.sin(math.tau * k / k_))) for a, dx in ((r, -w / 2), (r, w / 2), (r * 0.84, w / 2), (r * 0.84, -w / 2))] for k in range(k_)]
    for a, b in zip(rows, rows[1:] + rows[:1]):
        for i in range(4):
            bm.faces.new((a[i], b[i], b[(i + 1) % 4], a[(i + 1) % 4]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, mat, (x, y, r), smooth=25)
    for k in range(n):
        a = math.tau * k / n
        beam((x + s * w * 0.2, y, r), (x + s * w * 0.2, y + r * 0.86 * math.cos(a), r + r * 0.86 * math.sin(a)), r * 0.055, ORANGE, 6)
    for k in range(18):
        a = math.tau * k / 18
        box((w * 1.02, 0.012, r * 0.05), (x, y + r * math.cos(a), r + r * math.sin(a)), mat, (a - R(90), 0, 0), bevel=0)
    cyl(r * 0.22, w * 1.25, (x - w * 0.625, y, r), BRASS, q, seg=16)


def mcv():
    """Land train: a traction engine carrying its own machine shop."""
    side([(-.84, .16), (.7, .16), (.78, .24), (.7, .3), (-.84, .3)], 0.5, (0, 0, 0), IRON)
    boiler(0.2, 0.85, (0, 0.05, 0.47), hoops=5)
    cyl(0.14, 0.03, (0, 0.88, 0.47), IRON, FWD, seg=24); gauge(0.07, (0, 0.905, 0.47))
    stack(0, 0.72, 0.62, 0.055, 0.46); lathe([(0.07, 0), (0.075, 0.05), (0.03, 0.1)], (0, 0.42, 0.66), BRASS, seg=20)
    box((0.6, 0.3, 0.44), (0, -0.08, 0.3), RUST, bevel=0.01)           # cab
    box((0.5, 0.02, 0.16), (0, 0.075, 0.53), AMBER, bevel=0)
    box((0.68, 0.4, 0.035), (0, -0.07, 0.75), ORANGE, bevel=0.01)
    for s in (-1, 1):
        box((0.02, 0.17, 0.15), (s * 0.3, -0.08, 0.54), AMBER, bevel=0)
        spoked(s * 0.38, -0.5, 0.24, 0.12); spoked(s * 0.36, 0.02, 0.2, 0.1); spoked(s * 0.36, 0.52, 0.2, 0.1)
        cyl(0.045, 0.05, (s * 0.24, 0.78, 0.36), BRASS, FWD, seg=16); cyl(0.036, 0.055, (s * 0.24, 0.78, 0.36), "light", FWD, seg=14, bevel=0)
        beam((s * 0.43, 0.02, 0.24), (s * 0.43, 0.52, 0.24), 0.014, BRASS, 6)        # coupling rod
        box((0.05, 0.02, 0.05), (s * 0.24, -0.86, 0.34), "beacon", bevel=0.003)
    box((0.58, 0.56, 0.3), (0, -0.56, 0.3), RUST, bevel=0.01)          # workshop
    for s in (-1, 1):
        plates(0.54, 0.28, (s * 0.295, -0.56, 0.31), (0, 0, R(-90 * s)), nx=3, nz=2)
    lattice((0, -0.72, 0.6), (0.0, -0.2, 0.98), 0.11, RUST, 5, 0.01)       # folded crane
    gear(0.12, (0.07, -0.7, 0.68), BRASS, (0, 0, R(-90)), teeth=11, spokes=4, depth=0.03); gear(0.12, (-0.07, -0.7, 0.68), BRASS, (0, 0, R(90)), teeth=11, spokes=4, depth=0.03)
    beam((0, -0.21, 0.96), (0, -0.21, 0.82), 0.005, "soot", 4)


def drone():
    """Brass diving-bell body slung between four copper rotors."""
    ball(0.15, (0, 0, 0.0), BRASS, 26, (0.9, 1.35, 0.8))
    torus(0.137, 0.013, (0, 0, 0.0), IRON, (R(90), 0, 0), 28)
    cyl(0.085, 0.05, (0, 0.165, 0.0), IRON, FWD, seg=20); cyl(0.066, 0.056, (0, 0.165, 0.0), AMBER, FWD, seg=20, bevel=0)
    for k in range(8):
        a = R(45 * k)
        beam((0.076 * math.cos(a), 0.21, 0.076 * math.sin(a)), (0.076 * math.cos(a), 0.222, 0.076 * math.sin(a)), 0.007, BRASS, 6)
    for s in (-1, 1):
        cyl(0.03, 0.2, (s * 0.1, -0.24, 0.09), COPPER, FWD, seg=14)
    stack(0, -0.1, 0.09, 0.024, 0.13); gear(0.08, (0, -0.215, 0.0), COPPER, teeth=10, spokes=3, depth=0.02)
    for x in (-0.34, 0.34):
        for y in (-0.31, 0.31):
            beam((x * 0.2, y * 0.35, 0.0), (x, y, 0.05), 0.019, IRON, 6); beam((x * 0.2, y * 0.35, -0.07), (x * 0.95, y * 0.95, 0.03), 0.009, BRASS, 5)
            torus(0.2, 0.016, (x, y, 0.05), RUST, seg=26)
            for k in range(3):
                a = R(120 * k + 40)
                beam((x, y, 0.045), (x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 0.05), 0.007, IRON, 5)
            cyl(0.03, 0.045, (x, y, 0.025), BRASS, seg=12)
    box((0.13, 0.05, 0.015), (0, 0.02, 0.117), ORANGE, bevel=0.003)
    beam((0, 0.12, -0.08), (0, 0.16, -0.17), 0.018, COPPER, 10); cyl(0.018, 0.045, (0, 0.16, -0.21), AMBER, seg=10, r2=0.026, bevel=0)
    for s in (-1, 1):
        beam((s * 0.07, 0.05, -0.08), (s * 0.14, 0.05, -0.2), 0.008, IRON, 5); beam((s * 0.14, 0.2, -0.2), (s * 0.14, -0.2, -0.2), 0.011, IRON, 6); beam((s * 0.07, -0.12, -0.08), (s * 0.14, -0.12, -0.2), 0.008, IRON, 5)


def drone_rotor():
    cyl(0.024, 0.035, (0, 0, -0.012), BRASS, seg=12)
    for k in range(4):
        a = R(90 * k)
        box((0.16, 0.045, 0.006), (0.098 * math.cos(a), 0.098 * math.sin(a), 0.003), WOOD, (R(16), 0, a), bevel=0.001)


def trooper(launcher):
    remap.update(camo="leather", cloth="greatcoat", glass=AMBER, metal=BRASS, hazard=ORANGE, skin="leather", dark=IRON)
    rifleman(launcher)
    remap.clear()
    lathe([(0.07, 0.115), (0.062, 0.2), (0.05, 0.24)], (0, -0.002, 0), "greatcoat", seg=16)    # coat skirts
    for s in (-1, 1):                                             # iron pauldrons, goggles
        ball(0.034, (s * 0.069, -0.004, 0.364), IRON, 14, (1, 1, 0.7))
        cyl(0.014, 0.014, (s * 0.016, 0.034, 0.418), BRASS, FWD, seg=12, bevel=0); cyl(0.01, 0.016, (s * 0.016, 0.034, 0.418), AMBER, FWD, seg=10, bevel=0)
    ball(0.046, (0, 0, 0.428), IRON, 18, (1, 1.05, 0.85)); torus(0.046, 0.007, (0, 0.002, 0.424), BRASS, seg=20)
    box((0.014, 0.08, 0.016), (0, -0.004, 0.458), BRASS, bevel=0.004)                         # comb
    cyl(0.014, 0.02, (0, 0.034, 0.392), COPPER, FWD, seg=10, bevel=0)                          # respirator
    if not launcher:                                              # steam pack
        for s in (-1, 1):
            boiler(0.024, 0.14, (s * 0.027, -0.108, 0.24), (0, 0, 0), hoops=2)
    box((0.115, 0.012, 0.03), (0, 0.062, 0.33), ORANGE, (0, R(28), 0), bevel=0)


def rifleman_sf():
    trooper(False)


def rocketeer_sf():
    trooper(True)


def leg():
    remap.update(camo=BRASS, cloth="greatcoat", rubber="leather")
    rifleman_leg()
    remap.clear()


def apc():
    """Riveted armoured car with a boiler at the back."""
    side([(-.7, .16), (-.74, .4), (-.62, .49), (.3, .49), (.42, .42), (.7, .36), (.74, .22), (.62, .14)], 0.46, (0, 0, 0), RUST, bevel=0.012)
    for s in (-1, 1):
        for y, r in ((-0.48, 0.17), (0.48, 0.17)):
            spoked(s * 0.31, y, r, 0.09, n=6)
        spoked(s * 0.31, 0.0, 0.17, 0.09, n=6)
        plates(0.95, 0.14, (s * 0.235, -0.18, 0.34), (0, 0, R(-90 * s)), nx=4, nz=1, mats=(RUST, IRON, ORANGE))
        for y in (-0.48, 0.0, 0.48):                               # mudguards
            torus(0.195, 0.016, (s * 0.31, y, 0.17), ORANGE if y else IRON, (R(90), 0, R(90)), 20, 0.5)
        cyl(0.042, 0.05, (s * 0.16, 0.71, 0.3), BRASS, FWD, seg=14); cyl(0.033, 0.055, (s * 0.16, 0.71, 0.3), "light", FWD, seg=12, bevel=0)
        rivets((s * 0.2, -0.55, 0.493), (s * 0.2, 0.26, 0.493), 13, 0.009, BRASS)
        box((0.1, 0.02, 0.03), (s * 0.1, 0.505, 0.405), AMBER, (R(-14), 0, 0), bevel=0)
        box((0.04, 0.02, 0.04), (s * 0.17, -0.74, 0.34), "beacon", bevel=0)
    boiler(0.11, 0.4, (-0.2, -0.56, 0.5), (0, R(90), 0), hoops=3)
    stack(0.13, -0.56, 0.56, 0.032, 0.26); stack(-0.13, -0.56, 0.56, 0.032, 0.26)
    cyl(0.19, 0.02, (0, -0.02, 0.485), IRON, seg=24); side([(.7, .1), (.86, .06), (.74, .24)], 0.44, (0, 0, 0), IRON)   # ram


def apc_turret():
    cyl(0.175, 0.14, (0, -0.02, 0), RUST, seg=12, r2=0.155, bevel=0.008)
    cyl(0.182, 0.025, (0, -0.02, 0.01), BRASS, seg=24); dome(0.15, 0.06, (0, -0.02, 0.135), RUST)
    for k in range(12):
        a = R(30 * k)
        ball(0.009, (0.165 * math.cos(a), -0.02 + 0.165 * math.sin(a), 0.115), BRASS, 6)
    cyl(0.055, 0.05, (0.04, -0.06, 0.17), BRASS, seg=16)
    box((0.12, 0.05, 0.1), (0, 0.15, 0.03), IRON, bevel=0.01)
    for k in range(6):                                            # gatling barrels
        a = R(60 * k)
        cyl(0.0095, 0.56, (0.026 * math.cos(a), 0.18, 0.08 + 0.026 * math.sin(a)), IRON, FWD, seg=8, bevel=0)
    for y in (0.3, 0.52, 0.7):
        cyl(0.043, 0.022, (0, y, 0.08), BRASS, FWD, seg=18, bevel=0.003)
    cyl(0.055, 0.08, (-0.1, 0.05, 0.1), COPPER, (0, R(-90), 0), seg=16)


def tank():
    """Lozenge-tracked land ironclad."""
    side([(-.78, .12), (-.8, .34), (-.66, .39), (.42, .39), (.72, .28), (.68, .12)], 0.56, (0, 0, 0), RUST, bevel=0.012)
    out = [(-.72, .0), (-.92, .13), (-.86, .33), (-.6, .43), (.45, .43), (.84, .4), (.96, .26), (.72, .04), (.5, .0)]
    for s in (-1, 1):
        side([(y * .93, .022 + z * .92) for y, z in out], 0.17, (s * 0.38, 0, 0), RUST, bevel=0.008)
        for a, b in zip(out, out[1:] + out[:1]):
            a, b = Vector((0, *a)), Vector((0, *b))
            n = max(1, round((b - a).length / 0.075))
            for k in range(n):
                p = a.lerp(b, (k + 0.5) / n)
                box((0.2, 0.066, 0.022), (s * 0.38, p.y, p.z - 0.011), IRON, (math.atan2(b.z - a.z, b.y - a.y), 0, 0), bevel=0.003)
        for y in (-0.6, -0.36, -0.12, 0.12, 0.36, 0.6):
            cyl(0.055, 0.02, (s * 0.462, y, 0.1), BRASS, (0, R(90 * s), 0), seg=14)
        plates(1.1, 0.14, (s * 0.47, -0.08, 0.21), (0, 0, R(-90 * s)), nx=5, nz=1, mats=(RUST, IRON, ORANGE))
        cyl(0.045, 0.05, (s * 0.2, 0.68, 0.29), BRASS, FWD, seg=14); cyl(0.036, 0.055, (s * 0.2, 0.68, 0.29), "light", FWD, seg=12, bevel=0)
        stack(s * 0.14, -0.68, 0.37, 0.036, 0.3)
        cyl(0.07, 0.36, (s * 0.12, -0.8, 0.27), COPPER, (0, R(-90 * s), 0), seg=18) if s > 0 else None
    boiler(0.095, 0.42, (-0.21, -0.55, 0.42), (0, R(90), 0), hoops=3)
    cyl(0.29, 0.02, (0, -0.06, 0.37), IRON, seg=28); rivets((-0.24, 0.42, 0.395), (0.24, 0.42, 0.395), 9, 0.011, BRASS)
    box((0.2, 0.02, 0.035), (0, 0.52, 0.345), AMBER, (R(-20), 0, 0), bevel=0)


def tank_turret():
    cyl(0.29, 0.17, (0, -0.06, 0.0), RUST, seg=10, r2=0.245, bevel=0.01)
    dome(0.24, 0.07, (0, -0.06, 0.165), RUST, 20); cyl(0.297, 0.03, (0, -0.06, 0.012), BRASS, seg=28)
    for k in range(20):
        a = R(18 * k)
        ball(0.011, (0.258 * math.cos(a), -0.06 + 0.258 * math.sin(a), 0.145), BRASS, 6)
    lathe([(0.12, 0), (0.115, 0.05), (0.075, 0.1)], (0, 0.17, 0.11), IRON, FWD, 20)
    lathe([(0.062, 0), (0.058, 0.35), (0.045, 0.36), (0.04, 0.78), (0.056, 0.79), (0.056, 0.88), (0.036, 0.885)], (0, 0.2, 0.11), IRON, FWD, 20)
    for y in (0.3, 0.42, 0.54):
        cyl(0.067, 0.028, (0, y, 0.11), BRASS, FWD, seg=20, bevel=0.004)
    cyl(0.028, 0.6, (0, 0.18, 0.2), COPPER, FWD, seg=12)                                     # recoil cylinder
    cyl(0.085, 0.07, (-0.09, -0.12, 0.21), BRASS, seg=18); cyl(0.09, 0.014, (-0.09, -0.12, 0.28), IRON, seg=18)
    pipe([(0.1, -0.16, 0.2), (0.1, -0.16, 0.34), (0.1, -0.1, 0.34)], 0.016, BRASS, 8)
    banner(0.05, -0.27, 0.15, 0.36, R(-90))
    box((0.26, 0.12, 0.12), (0, -0.34, 0.03), WOOD, bevel=0.008)


def gunboat():
    """Paddle ironclad with a tall funnel."""
    import alliance
    alliance.boat_hull([(-1.12, .2, .14, -.08, .15), (-.95, .27, .2, -.14, .15), (-.3, .3, .2, -.18, .15), (.4, .28, .15, -.18, .16), (.8, .2, .08, -.17, .18), (1.1, .09, .03, -.16, .2), (1.24, .015, .01, -.12, .2)], RUST)
    side([(1.05, -.13), (1.34, -.07), (1.3, .02), (1.1, .1)], 0.05, (0, 0, 0), IRON)     # ram bow
    box((0.44, 1.7, 0.012), (0, -0.2, 0.155), WOOD, bevel=0)
    for s in (-1, 1):
        rivets((s * 0.292, -0.95, 0.1), (s * 0.292, 0.35, 0.1), 22, 0.01, BRASS)
        beam((s * 0.275, -1.0, 0.135), (s * 0.29, 0.4, 0.145), 0.02, ORANGE, 6); beam((s * 0.29, 0.4, 0.145), (s * 0.1, 1.08, 0.19), 0.02, ORANGE, 6)
        n = 14                                                    # paddle box and wheel
        pts = [(0.27 * math.cos(math.pi * k / n), 0.27 * math.sin(math.pi * k / n)) for k in range(n + 1)]
        poly(pts, 0.17, (s * 0.38, -0.3, 0.05), RUST, (0, 0, R(90)), bevel=0.008)
        torus(0.27, 0.016, (s * 0.465, -0.3, 0.05), BRASS, (R(90), 0, R(90)), 28, 0.5)
        ball(0.055, (s * 0.46, -0.3, 0.16), ORANGE, 14, (0.4, 1, 1))
        for k in range(12):
            a = R(30 * k + 8)
            box((0.13, 0.012, 0.09), (s * 0.38, -0.3 + 0.2 * math.cos(a), 0.05 + 0.2 * math.sin(a) - 0.045), WOOD, (a, 0, 0), bevel=0)
    box((0.32, 0.5, 0.18), (0, -0.28, 0.16), RUST, bevel=0.012); plates(0.42, 0.14, (0.165, -0.28, 0.18), (0, 0, R(-90)), nx=3, nz=1); plates(0.42, 0.14, (-0.165, -0.28, 0.18), (0, 0, R(90)), nx=3, nz=1)
    box((0.26, 0.2, 0.16), (0, 0.0, 0.34), WOOD, bevel=0.008); box((0.22, 0.02, 0.07), (0, 0.1, 0.4), AMBER, bevel=0)
    for s in (-1, 1):
        box((0.02, 0.13, 0.07), (s * 0.13, 0.0, 0.4), AMBER, bevel=0)
    box((0.32, 0.27, 0.025), (0, 0, 0.5), ORANGE, bevel=0.006)
    stack(0, -0.32, 0.33, 0.075, 0.62); stack(0, -0.55, 0.16, 0.045, 0.45)
    boiler(0.12, 0.42, (0, -0.98, 0.27), hoops=3); beam((0, -1.05, 0.16), (0, -1.12, 0.6), 0.01, WOOD, 6)
    poly([(0.0, 0), (0.2, 0.04), (0.2, 0.15), (0, 0.13)], 0.006, (0, -1.11, 0.44), ORANGE, (0, 0, R(-90)), bevel=0)
    beam((0, 0.05, 0.5), (0, 0.05, 0.92), 0.01, WOOD, 6)


def gunboat_turret():
    cyl(0.16, 0.12, (0, 0, -0.02), RUST, seg=14, r2=0.145, bevel=0.006); dome(0.14, 0.05, (0, 0, 0.1), RUST)
    cyl(0.166, 0.02, (0, 0, -0.01), BRASS, seg=24)
    for k in range(12):
        ball(0.008, (0.15 * math.cos(R(30 * k)), 0.15 * math.sin(R(30 * k)), 0.08), BRASS, 6)
    for s in (-1, 1):
        lathe([(0.034, 0), (0.03, 0.2), (0.02, 0.21), (0.017, 0.5), (0.026, 0.505), (0.026, 0.54)], (s * 0.045, 0.1, 0.075), IRON, (R(-87), 0, 0), 14)
        cyl(0.036, 0.018, (s * 0.045, 0.22, 0.081), BRASS, (R(-87), 0, 0), seg=14)


def helicopter():
    """Iron dragonfly: bubble cockpit, exposed boiler and an open tail frame."""
    loft([(.42, .12, -.15, .1), (.2, .15, -.16, .15), (-.12, .15, -.14, .16), (-.3, .1, -.08, .14)], RUST, power=3, seg=20, smooth=30)
    ball(0.165, (0, 0.46, -0.02), GLASS, 26, (0.86, 1.25, 0.92))
    for k in range(6):                                            # canopy ribs
        a = R(30 * k)
        d = Vector((math.cos(a), 0, math.sin(a)))
        p = [Vector((0, 0.46, -0.02)) + Vector((d.x * 0.145 * math.cos(t), 0.209 * math.sin(t), d.z * 0.155 * math.cos(t))) for t in (R(22.5 * j) for j in range(9))]
        for u, v in zip(p, p[1:]):
            if u.y > 0.44 and v.y > 0.44:
                beam(u, v, 0.007, BRASS, 5)
    torus(0.142, 0.014, (0, 0.44, -0.02), BRASS, (R(90), 0, 0), 26)
    lattice((0, -0.25, 0.06), (0, -1.12, 0.2), 0.13, RUST, 8, 0.011)
    boiler(0.085, 0.34, (0, -0.32, 0.2), hoops=3)
    for s in (-1, 1):
        pipe([(s * 0.06, -0.24, 0.2), (s * 0.17, -0.28, 0.2), (s * 0.17, -0.42, 0.29)], 0.022, COPPER, 10)
        box((0.36, 0.15, 0.016), (s * 0.31, 0.0, -0.03), WOOD, (0, R(4 * s), 0), bevel=0.003)
        beam((s * 0.14, 0.02, 0.1), (s * 0.44, 0.02, -0.03), 0.008, BRASS, 5)
        for x in (0.28, 0.42):                                     # rockets
            cyl(0.038, 0.32, (s * x, -0.18, -0.09), BRASS, FWD, seg=14, bevel=0); lathe([(0.038, 0), (0.028, 0.05), (0, 0.1)], (s * x, 0.14, -0.09), ORANGE, FWD, 14)
        box((0.02, 0.4, 0.07), (s * 0.152, 0.03, 0.02), ORANGE, bevel=0.004); rivets((s * 0.156, -0.15, -0.06), (s * 0.156, 0.3, -0.06), 9, 0.008, BRASS)
        beam((s * 0.09, 0.22, -0.13), (s * 0.19, 0.22, -0.24), 0.012, IRON, 6); beam((s * 0.09, -0.12, -0.12), (s * 0.19, -0.12, -0.24), 0.012, IRON, 6)
        beam((s * 0.19, 0.4, -0.23), (s * 0.19, 0.3, -0.255), 0.014, WOOD, 6); beam((s * 0.19, 0.3, -0.255), (s * 0.19, -0.3, -0.255), 0.014, WOOD, 6)
    cyl(0.05, 0.12, (0, 0, 0.14), IRON, seg=16, r2=0.03); gear(0.09, (0, 0, 0.2), BRASS, (R(90), 0, 0), teeth=12, spokes=4, depth=0.025)
    side([(-1.24, .3), (-1.2, .5), (-1.08, .46), (-1.0, .22), (-1.1, .14)], 0.025, (0, 0, 0), ORANGE); box((0.44, 0.12, 0.014), (0, -0.98, 0.2), WOOD)
    cyl(0.022, 0.07, (0, -1.13, 0.3), BRASS, (0, R(90), 0), seg=12)
    cyl(0.045, 0.1, (0, 0.38, -0.185), IRON, FWD, seg=14); cyl(0.02, 0.36, (0, 0.4, -0.185), IRON, FWD, seg=12, bevel=0); cyl(0.03, 0.03, (0, 0.72, -0.185), BRASS, FWD, seg=12)


def helicopter_rotor():
    cyl(0.055, 0.03, (0, 0, -0.01), BRASS, seg=16); ball(0.03, (0, 0, 0.03), COPPER, 12)
    for k in range(4):
        a = R(90 * k + 20)
        c, s = math.cos(a), math.sin(a)
        beam((0, 0, 0.003), (0.3 * c, 0.3 * s, 0.003), 0.012, IRON, 6)
        box((0.6, 0.075, 0.009), (0.53 * c, 0.53 * s, 0.003), WOOD, (R(5), 0, a), bevel=0.002)
        box((0.08, 0.077, 0.011), (0.8 * c, 0.8 * s, 0.003), BRASS, (R(5), 0, a), bevel=0)


def helicopter_tail_rotor():
    cyl(0.022, 0.025, (-0.0125, 0, 0), BRASS, (0, R(90), 0), seg=12, bevel=0)
    for k in range(4):
        a = R(90 * k)
        box((0.007, 0.036, 0.17), (0, 0.015 * -math.sin(a), 0.015 * math.cos(a)), WOOD, (a, 0, 0), bevel=0)


def gatling():
    """Riveted drum; the gun turns on top of it at z = 0.42."""
    slab(0.86)
    cyl(0.36, 0.2, (0, 0, 0.05), BRICK, seg=12, bevel=0.012)
    cyl(0.29, 0.17, (0, 0, 0.24), RUST, seg=12, r2=0.26, bevel=0.01)
    for z in (0.25, 0.385):
        cyl(0.297 if z < 0.3 else 0.272, 0.028, (0, 0, z), BRASS, seg=28)
    for k in range(12):
        a = R(30 * k + 15)
        ball(0.013, (0.283 * math.cos(a), 0.283 * math.sin(a), 0.33), BRASS, 6)
    boiler(0.1, 0.34, (-0.46, 0.26, 0.08), (0, 0, 0), hoops=2)
    pipe([(-0.46, 0.26, 0.46), (-0.46, 0.26, 0.52), (-0.3, 0.17, 0.34)], 0.018, COPPER, 8)
    crate(0.4, 0.34, 0.05, 0.2, 0.3)
    bag_wall((-0.3, -0.52), (0.3, -0.52), 2, 0.05)


def gatling_turret():
    cyl(0.25, 0.06, (0, 0, 0), IRON, seg=20, bevel=0.008)
    gear(0.27, (0, 0, 0.02), BRASS, depth=0.03, teeth=22, spokes=0)
    for s in (-1, 1):                                             # cheeks
        poly([(-.2, 0), (.2, 0), (.12, .28), (-.1, .28)], 0.03, (s * 0.13, 0.0, 0.05), RUST, (0, 0, R(90)), bevel=0.006)
        cyl(0.045, 0.035, (s * 0.145, 0.0, 0.2), BRASS, (0, R(90 * s), 0), seg=16)
    cyl(0.1, 0.32, (0, -0.16, 0.2), BRASS, FWD, seg=24, bevel=0.012)
    cyl(0.107, 0.03, (0, 0.1, 0.2), IRON, FWD, seg=24)
    for k in range(6):
        a = R(60 * k)
        cyl(0.019, 0.62, (0.05 * math.cos(a), 0.15, 0.2 + 0.05 * math.sin(a)), IRON, FWD, seg=10, bevel=0)
    for y in (0.28, 0.5, 0.72):
        cyl(0.08, 0.03, (0, y, 0.2), BRASS, FWD, seg=22, bevel=0.004)
    cyl(0.075, 0.1, (0, -0.02, 0.29), COPPER, seg=20)              # drum magazine
    cyl(0.08, 0.015, (0, -0.02, 0.385), IRON, seg=20)
    pipe([(0.1, -0.13, 0.2), (0.2, -0.13, 0.2), (0.2, -0.13, 0.1)], 0.012, BRASS, 8)   # crank
    ball(0.022, (0.2, -0.13, 0.09), WOOD, 10)


def nest():
    """Ring of sandbags between timber posts. No slab: soldiers stand on the ground."""
    for a, b, m, t in nest_sides(0.66):
        bag_wall(a, b, 5)
        for p in (a, b):
            box((0.06, 0.06, 0.4), (p.x * 1.06, p.y * 1.06, -0.06), WOOD, (0, 0, t), bevel=0.008)
    for a, b, m, t in list(nest_sides(0.745))[1:3]:                # iron plates to the front
        plates((b - a).length * 0.86, 0.25, (m.x, m.y, -0.02), (0, 0, t + R(180)), nx=3, nz=1)
    crate(0.0, 0.44, 0.0, 0.15, 0.4)
    banner(0.62, -0.42, 0.0, 0.85)


MODELS = {
    "gatling": gatling, "gatling_turret": gatling_turret, "nest": nest,
    "hq": hq, "solar": solar, "battery": battery, "pump": pump, "mine": mine, "steelworks": steelworks,
    "relay_post": relay_post, "relay": relay, "barracks": barracks, "factory": factory,
    "aircraft_factory": aircraft_factory, "shipyard": shipyard, "supply_depot": depot, "academy": academy,
    "mcv": mcv, "drone": drone, "drone_rotor": drone_rotor, "rifleman": rifleman_sf, "rifleman_leg": leg,
    "rocketeer": rocketeer_sf, "apc": apc, "apc_turret": apc_turret, "tank": tank, "tank_turret": tank_turret,
    "gunboat": gunboat, "gunboat_turret": gunboat_turret, "helicopter": helicopter,
    "helicopter_rotor": helicopter_rotor, "helicopter_tail_rotor": helicopter_tail_rotor,
}
