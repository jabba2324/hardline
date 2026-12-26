"""NeoAlliance models: white composite shells, chrome, glass and light-blue light.

Doors, pads, turret mounts and muzzles sit where `exit` in tech.ron, `attachments`
in units.rs and `muzzle` in tech.ron expect them; both factions share those.
"""
from kit import *

BLUE, GLOW, SKIN, GLASS, SILVER = "azure", "glow_blue", "white", "glass_na", "silver"


def deck(r):
    """White slab with a chrome waist and light strips round the edge."""
    turn = 0 if r > 1 else 30
    cyl(r, 0.42, (0, 0, -0.36), SKIN, (0, 0, R(turn)), seg=6, bevel=0.035)
    cyl(r + 0.012, 0.05, (0, 0, -0.03), "chrome", (0, 0, R(turn)), seg=6, bevel=0.01)
    cyl(r * 0.86, 0.01, (0, 0, 0.055), "panel", (0, 0, R(turn)), seg=6, bevel=0)
    for k in range(6):
        a = R(turn + 60 * k)
        d = r * 0.866 * 0.93
        box((r * 0.42, 0.022, 0.012), (d * math.cos(a), d * math.sin(a), 0.057), GLOW, (0, 0, a + R(90)), bevel=0)


def pod(size, loc, mat=SKIN, p=4.0, turn=0.0, seg=28):
    """Building-sized pebble: a rounded box, flat underneath."""
    w, d, h = size
    st = []
    for i in range(13):
        t = math.sin(math.pi * (i / 12 - 0.5)) * 0.995
        k = (1 - abs(t) ** p) ** (1 / p)
        st.append((t * d / 2, w / 2 * (0.3 + 0.7 * k), -0.12 * h, h * (0.25 + 0.75 * k)))
    ob = loft(st, mat, seg=seg, power=p, loc=loc, smooth=50)
    ob.rotation_euler = (0, 0, turn)
    return ob


def glazing(w, h, loc, rot=(0, 0, 0)):
    """Seamless band of glass between two chrome lines."""
    m = Matrix.LocRotScale(Vector(loc), Euler(rot), None)
    box((w, 0.03, h), loc, GLASS, rot, bevel=0.008)
    for z in (-0.012, h):
        box((w + 0.03, 0.045, 0.012), m @ Vector((0, 0, z)), "chrome", rot, bevel=0.003)


def spire(x, y, z, h, r=0.03):
    lathe([(r, 0), (r * 0.6, h * 0.3), (r * 0.25, h * 0.92), (0, h)], (x, y, z), "chrome", seg=16)
    ball(r * 0.55, (x, y, z + h), GLOW, 10)


def light(x, y, h=0.75):
    """Curved lamp post."""
    pipe([(x, y, 0.05), (x, y, h * 0.8), (x, y + 0.06, h), (x, y + 0.18, h)], 0.011, "chrome", 8)
    box((0.05, 0.13, 0.012), (x, y + 0.17, h - 0.016), "light", bevel=0.003)


def landing(x, y, r):
    cyl(r, 0.022, (x, y, 0.055), "graphite", seg=56, bevel=0.006)
    torus(r * 0.97, 0.012, (x, y, 0.08), GLOW, seg=56)
    torus(r * 0.62, 0.006, (x, y, 0.08), "marking", seg=40)
    for s in (-1, 1):                                              # chevrons
        poly([(0, 0.0), (s * 0.2 * r / 0.6, 0.16), (s * 0.2 * r / 0.6, 0.24), (0, 0.08)], 0.006, (x, y - 0.1, 0.08), BLUE, (R(-90), 0, 0), bevel=0)


# --- buildings ------------------------------------------------------------------------

def hq():
    deck(2.3)
    c = (0.45, -0.5)
    lathe([(1.18, 0), (1.2, 0.1), (1.12, 0.34), (1.0, 0.42)], (*c, 0.05), SKIN, seg=56)
    lathe([(1.0, 0.0), (0.98, 0.17)], (*c, 0.47), GLASS, seg=56)
    lathe([(1.06, 0), (1.08, 0.05), (0.86, 0.2), (0.5, 0.27)], (*c, 0.63), SILVER, seg=56)
    torus(1.07, 0.014, (*c, 0.67), GLOW, seg=56)
    lathe([(0.34, 0), (0.2, 0.3), (0.16, 0.7), (0.2, 0.95), (0.3, 1.05)], (*c, 0.86), "chrome", seg=36)
    lathe([(0.3, 0), (0.62, 0.12), (0.66, 0.17)], (*c, 1.86), SILVER, seg=44)       # control saucer
    lathe([(0.63, 0), (0.55, 0.13)], (*c, 2.03), GLASS, seg=44)
    lathe([(0.59, 0), (0.58, 0.04), (0.3, 0.15), (0.05, 0.18)], (*c, 2.15), SILVER, seg=44)
    torus(0.665, 0.012, (*c, 2.03), GLOW, seg=44)
    spire(*c, 2.32, 0.75, 0.05)
    for k in range(3):                                             # buttress wings
        a = R(120 * k + 90)
        m = Vector((c[0] + 0.98 * math.cos(a), c[1] + 0.98 * math.sin(a), 0.05))
        ob = side([(-.34, 0), (.42, 0), (.3, .3), (-.2, 1.0), (-.42, 1.16), (-.3, .6)], 0.07, m, SKIN, bevel=0.02)
        ob.rotation_euler = (0, 0, a + R(0))
        ob = side([(.05, .02), (.36, .02), (.27, .27), (.0, .66)], 0.085, m, BLUE, bevel=0.01)
        ob.rotation_euler = (0, 0, a)
    pod((0.8, 1.15, 0.5), (-1.25, -0.55, 0.05), turn=R(8))                       # annexes
    pod((0.42, 0.7, 0.2), (-1.25, -0.5, 0.44), GLASS, turn=R(8))
    pod((0.62, 0.8, 0.42), (1.42, 0.62, 0.05), turn=R(-35))
    glazing(0.36, 0.13, (1.62, 0.92, 0.18), (0, 0, R(-35)))
    box((0.42, 0.2, 0.36), (0.45, 0.62, 0.05), "chrome", bevel=0.03)              # entrance
    box((0.32, 0.04, 0.28), (0.45, 0.72, 0.05), GLASS, bevel=0.006)
    landing(-0.95, 1.08, 0.6)
    dish(0.24, (-1.3, -1.12, 0.62), (R(48), 0, R(140)))
    beam((-1.3, -1.12, 0.05), (-1.3, -1.12, 0.64), 0.03, "chrome", 12)
    light(0.15, 1.55); light(-1.85, 0.25)


def solar():
    deck(0.86)
    beam((0, -0.05, 0.05), (0, -0.05, 0.42), 0.05, "chrome", 20)
    ball(0.085, (0, -0.05, 0.44), "chrome")
    tilt = Matrix.Translation((0, -0.05, 0.47)) @ Matrix.Rotation(R(-34), 4, "X")
    for k in range(7):                                             # a comb of seven hexagons
        a = R(60 * k + 30)
        x, y = (0.49 * math.cos(a), 0.49 * math.sin(a)) if k < 6 else (0, 0)
        for r, h, z, mat, u in ((0.272, 0.02, 0.0, SILVER, 1.0), (0.25, 0.006, 0.019, "solar", 2.0)):
            ob = cyl(r, h, (0, 0, 0), mat, seg=6, bevel=0.003, uv=u)
            ob.matrix_world = tilt @ Matrix.Translation((x, y, z))
        ob = beam((0, 0, -0.02), (x, y, -0.005), 0.016, "chrome", 8)
        ob.matrix_world = tilt @ ob.matrix_basis
    ob = torus(0.05, 0.01, (0, 0, 0), GLOW, seg=24)
    ob.matrix_world = tilt @ Matrix.Translation((0, 0, 0.03))
    pod((0.26, 0.2, 0.16), (-0.42, 0.42, 0.05))
    box((0.12, 0.01, 0.03), (-0.42, 0.52, 0.12), GLOW, bevel=0)


def battery():
    deck(0.86)
    for x, y in ((-0.36, -0.2), (0.36, -0.2), (0.0, 0.32)):
        lathe([(0.23, 0), (0.25, 0.04), (0.22, 0.12)], (x, y, 0.05), SKIN)
        lathe([(0.17, 0), (0.17, 0.5)], (x, y, 0.16), GLASS)
        for k in range(5):
            torus(0.172, 0.012, (x, y, 0.22 + 0.095 * k), GLOW, seg=28)
        lathe([(0.22, 0), (0.25, 0.05), (0.2, 0.13), (0.07, 0.17)], (x, y, 0.65), SILVER)
        lathe([(0.05, 0), (0.06, 0.03), (0.02, 0.1)], (x, y, 0.81), "chrome", seg=16)
        for k in range(3):
            a = R(120 * k)
            beam((x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 0.14), (x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 0.68), 0.012, "chrome", 8)
    for a, b in (((-0.36, -0.2), (0.36, -0.2)), ((0.36, -0.2), (0, 0.32)), ((0, 0.32), (-0.36, -0.2))):
        beam((*a, 0.1), (*b, 0.1), 0.03, "chrome", 12)


def pump():
    deck(0.86)
    pod((0.75, 0.62, 0.44), (-0.18, -0.3, 0.05), SILVER)
    glazing(0.36, 0.1, (-0.18, 0.0, 0.17))
    ball(0.25, (0.44, -0.22, 0.36), GLASS, 28)
    torus(0.252, 0.014, (0.44, -0.22, 0.36), "chrome", seg=32)
    lathe([(0.2, 0), (0.14, 0.12)], (0.44, -0.22, 0.05), "chrome")
    for x in (-0.3, 0.0, 0.3):                                     # intakes reaching into the water
        pipe([(x, -0.05, 0.16), (x, 0.55, 0.16), (x, 1.05, -0.1), (x, 1.5, -0.42)], 0.05, "chrome", 16)
        torus(0.056, 0.012, (x, 0.42, 0.16), GLOW, (R(90), 0, 0), 20)
        lathe([(0.055, 0), (0.09, 0.08), (0.09, 0.13)], (x, 1.46, -0.38), BLUE, (R(-128), 0, 0), 20)
    spire(-0.45, -0.45, 0.36, 0.5, 0.02)


def mine():
    deck(0.86)
    for k in range(3):                                             # curved legs over the bore
        a = R(120 * k + 30)
        pts = [Vector((r * math.cos(a), r * math.sin(a), z)) for r, z in ((0.66, 0.05), (0.6, 0.45), (0.42, 0.85), (0.14, 1.12))]
        for p, q, w in zip(pts, pts[1:], (0.062, 0.055, 0.045)):
            beam(p, q, w, SKIN, 14)
            ball(w * 1.02, q, SKIN, 14)
        beam(pts[1] * 1.06, pts[2] * 1.06 , 0.02, BLUE, 8)
        lathe([(0.13, 0), (0.09, 0.07)], (pts[0].x, pts[0].y, 0.05), "chrome", seg=20)
    lathe([(0.17, 0), (0.2, 0.08), (0.14, 0.2), (0.04, 0.24)], (0, 0, 1.04), SILVER)
    lathe([(0.02, -0.02), (0.1, 0.12), (0.1, 0.95)], (0, 0, 0.1), "chrome")
    for k in range(9):                                             # drill flights
        torus(0.115, 0.018, (0, 0, 0.2 + 0.07 * k), "graphite", (R(12), 0, 0), 24)
    for z in (0.86, 0.95):
        torus(0.13, 0.014, (0, 0, z), GLOW, seg=28)
    lathe([(0.3, 0), (0.32, 0.03), (0.24, 0.06)], (0, 0, 0.05), "graphite")
    pod((0.34, 0.44, 0.3), (0.42, -0.42, 0.05), turn=R(35))
    ore_pile(0.2, 0.17, (-0.48, 0.32, 0.05), 5)
    ore_pile(0.13, 0.1, (-0.24, 0.56, 0.05), 6)


def steelworks():
    deck(2.3)
    # foundry hall: a long smooth shell with a glowing seam
    pod((1.5, 2.9, 0.95), (0.95, -0.15, 0.05), SILVER, p=3.4)
    for y in (-1.05, -0.6, -0.15, 0.3, 0.75):
        torus(0.79, 0.022, (0.95, y, 0.03), SKIN, (R(90), 0, 0), 48, 0.5)
    box((0.09, 2.0, 0.05), (0.95, -0.15, 0.965), "furnace", bevel=0.01)
    box((0.7, 0.05, 0.42), (0.95, 1.22, 0.05), "graphite", bevel=0.01)
    box((0.58, 0.06, 0.05), (0.95, 1.235, 0.1), "furnace", bevel=0)
    # arc furnace
    lathe([(0.62, 0), (0.66, 0.1), (0.62, 0.5), (0.5, 0.7), (0.46, 0.75)], (-0.55, 0.15, 0.05), SKIN, seg=44)
    lathe([(0.47, 0), (0.45, 0.1)], (-0.55, 0.15, 0.79), "furnace", seg=40)
    lathe([(0.5, 0), (0.52, 0.05), (0.3, 0.2), (0.1, 0.24)], (-0.55, 0.15, 0.89), "chrome", seg=40)
    for k in range(3):                                             # electrodes
        a = R(120 * k + 30)
        x, y = -0.55 + 0.16 * math.cos(a), 0.15 + 0.16 * math.sin(a)
        cyl(0.04, 0.55, (x, y, 1.0), "graphite", seg=16)
        torus(0.045, 0.012, (x, y, 1.42), GLOW, seg=20)
    torus(0.665, 0.014, (-0.55, 0.15, 0.2), GLOW, seg=48)
    pipe([(-0.1, 0.15, 0.85), (0.35, 0.15, 0.85), (0.45, 0.05, 0.7)], 0.07, "chrome", 18)
    # cooling towers
    for x, y in ((-1.2, -0.95), (-0.35, -1.25)):
        lathe([(0.42, 0), (0.33, 0.4), (0.27, 0.85), (0.29, 1.2), (0.33, 1.4)], (x, y, 0.05), SKIN, seg=44)
        lathe([(0.31, 0), (0.3, 0.012)], (x, y, 1.445), "graphite", seg=40)
        torus(0.335, 0.014, (x, y, 1.45), "chrome", seg=44)
        torus(0.275, 0.012, (x, y, 0.9), GLOW, seg=44)
    for i in range(3):
        cyl(0.1, 0.62, (-1.55 + 0.27 * i, 1.05, 0.17), "chrome", (R(-90), 0, 0), seg=24)
    ore_pile(0.3, 0.24, (-1.55, 0.35, 0.05), 3)
    light(-0.55, 1.5); light(1.75, 0.85)


def relay_post():
    lathe([(0.1, -0.17), (0.1, 0.05), (0.06, 0.1), (0.028, 0.3), (0.02, 1.1)], (0, 0, 0), SKIN, seg=20)
    torus(0.05, 0.01, (0, 0, 0.13), GLOW, seg=20)
    lathe([(0.02, 0), (0.05, 0.04), (0.052, 0.06)], (0, 0, 1.09), "chrome", seg=20)
    ball(0.048, (0, 0, 1.2), "relay", 16)
    for k in range(3):
        a = R(120 * k)
        pipe([(0.045 * math.cos(a), 0.045 * math.sin(a), 1.13), (0.068 * math.cos(a), 0.068 * math.sin(a), 1.2), (0.03 * math.cos(a), 0.03 * math.sin(a), 1.27)], 0.006, "chrome", 6)
    ball(0.03, (0, 0, 1.275), "chrome", 12)


def relay():
    cyl(0.5, 0.36, (0, 0, -0.3), SKIN, (0, 0, R(30)), seg=6, bevel=0.03)
    torus(0.36, 0.012, (0, 0, 0.065), GLOW, seg=36)
    lathe([(0.27, 0), (0.17, 0.12), (0.075, 0.5), (0.05, 1.2), (0.07, 1.68)], (0, 0, 0.05), SKIN, seg=28)
    for z in (0.62, 0.95, 1.28):
        torus(0.075, 0.011, (0, 0, z), "chrome", seg=24)
    for k in range(3):
        a = R(120 * k + 30)
        beam((0.3 * math.cos(a), 0.3 * math.sin(a), 0.05), (0.06 * math.cos(a), 0.06 * math.sin(a), 0.8), 0.018, "chrome", 10)
    lathe([(0.07, 0), (0.15, 0.06), (0.155, 0.08), (0.07, 0.11)], (0, 0, 1.7), "chrome", seg=28)
    ball(0.095, (0, 0, 1.92), "relay", 20)
    torus(0.135, 0.012, (0, 0, 1.92), SKIN, (R(90), 0, 0), 28)
    torus(0.135, 0.012, (0, 0, 1.92), SKIN, (R(90), 0, R(90)), 28)


def barracks():
    deck(0.86)
    pod((1.15, 0.62, 0.52), (0, -0.28, 0.05), SILVER, p=3.2)
    for x in (-0.42, 0.42):
        box((0.07, 0.6, 0.5), (x, -0.28, 0.05), BLUE, bevel=0.03)
    glazing(0.26, 0.1, (-0.24, 0.02, 0.24)); glazing(0.26, 0.1, (0.24, 0.02, 0.24))
    box((0.22, 0.2, 0.34), (0, 0.02, 0.05), "chrome", bevel=0.035)
    box((0.15, 0.03, 0.26), (0, 0.115, 0.05), GLASS, bevel=0.006)
    box((0.12, 0.012, 0.018), (0, 0.128, 0.335), GLOW, bevel=0)
    box((0.3, 0.44, 0.01), (0, 0.36, 0.057), "graphite", bevel=0)
    for s in (-1, 1):
        box((0.014, 0.44, 0.014), (s * 0.15, 0.36, 0.057), GLOW, bevel=0)
        for y in (0.24, 0.42):                                     # low shield walls
            pod((0.2, 0.09, 0.12), (s * 0.4, y, 0.05))
    spire(-0.38, -0.42, 0.45, 0.6, 0.022)
    dish(0.1, (0.36, -0.4, 0.58), (R(48), 0, R(150)))


def factory():
    deck(2.3)
    pod((3.0, 1.95, 1.1), (0, -0.55, 0.05), SILVER, p=4.5)
    box((2.0, 0.5, 0.86), (0.0, 0.2, 0.05), SKIN, bevel=0.06)
    for x in (-0.75 + 0.225, 0.15 + 0.375):                        # twin portals
        box((0.88, 0.06, 0.76), (x, 0.44, 0.05), "chrome", bevel=0.03)
        box((0.78, 0.06, 0.68), (x, 0.455, 0.05), "graphite", bevel=0.01)
        for i in range(4):
            box((0.72, 0.012, 0.012), (x, 0.49, 0.18 + i * 0.14), GLOW, bevel=0)
        box((0.6, 1.0, 0.01), (x, 1.0, 0.057), "graphite", bevel=0)
        for s in (-1, 1):
            box((0.025, 1.0, 0.014), (x + s * 0.32, 1.0, 0.057), BLUE, bevel=0)
    box((2.1, 0.1, 0.09), (0, 0.42, 0.88), BLUE, bevel=0.02)
    for x in (-0.9, -0.3, 0.3, 0.9):                               # roof lights
        pod((0.3, 1.05, 0.16), (x, -0.65, 1.0), GLASS)
    for s in (-1, 1):
        glazing(1.1, 0.16, (s * 1.47, -0.55, 0.42), (0, 0, R(-90 * s)))
        # robot arms by the doors
        x = s * 1.42
        lathe([(0.15, 0), (0.12, 0.12)], (x, 0.95, 0.05), "graphite")
        beam((x, 0.95, 0.15), (x - s * 0.08, 0.92, 0.62), 0.05, SKIN, 14)
        ball(0.07, (x - s * 0.08, 0.92, 0.64), BLUE, 16)
        beam((x - s * 0.08, 0.92, 0.64), (x - s * 0.42, 1.1, 0.52), 0.036, SKIN, 12)
        ball(0.045, (x - s * 0.42, 1.1, 0.52), "chrome", 12)
        beam((x - s * 0.42, 1.1, 0.52), (x - s * 0.46, 1.13, 0.4), 0.016, "chrome", 8)
    spire(1.0, -1.2, 1.0, 0.7, 0.035); spire(-1.0, -1.2, 1.0, 0.45, 0.03)
    light(-0.35, 1.55); light(1.0, 1.5)


def aircraft_factory():
    deck(2.3)
    # hangar: a sweeping shell, higher at the open front
    n = 18
    bm = bmesh.new()
    for r_in, flip in ((0, 0), (0.06, 1)):
        rows = []
        for i in range(9):
            t = i / 8
            y = -1.6 + 1.95 * t
            rr, hh = 0.95 + 0.25 * t - r_in, 0.75 + 0.4 * t * t - r_in
            rows.append([bm.verts.new((-0.35 + rr * math.cos(math.pi * k / n), y, 0.05 + hh * max(0, math.sin(math.pi * k / n)) ** 0.75)) for k in range(n + 1)])
        for a, b in zip(rows, rows[1:]):
            for k in range(n):
                f = (a[k], a[k + 1], b[k + 1], b[k])
                bm.faces.new(f[::-1] if flip else f)
        ends = rows[-1] if not flip else ends_ + rows[-1]
        ends_ = rows[-1]
        if not flip:
            outer = rows[-1]
        else:
            for k in range(n):
                bm.faces.new((outer[k], outer[k + 1], rows[-1][k + 1], rows[-1][k]))
            bm.faces.new(rows[0])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, SILVER, smooth=50)
    front = [(-0.35 + 1.21 * math.cos(math.pi * k / 24), 0.36, 0.05 + 1.16 * math.sin(math.pi * k / 24) ** 0.75) for k in range(25)]
    for a, b in zip(front, front[1:]):
        beam(a, b, 0.022, "chrome", 8)
    front = [(-0.35 + 1.13 * math.cos(math.pi * k / 24), 0.36, 0.05 + 1.07 * math.sin(math.pi * k / 24) ** 0.75) for k in range(25)]
    for a, b in zip(front, front[1:]):
        beam(a, b, 0.012, GLOW, 6)
    box((1.9, 1.6, 0.012), (-0.35, -0.6, 0.055), "graphite", bevel=0)
    loft([(.55, .02, .1, .16), (.3, .12, .02, .24), (-.1, .14, .0, .3), (-.35, .07, .1, .28), (-.8, .03, .18, .26)], SKIN, power=2.4, loc=(-0.35, -0.5, 0.2))
    for x in (-0.95, 0.25):
        box((0.05, 1.2, 0.03), (x, -0.6, 0.75), "light", bevel=0)
    landing(-0.35, 1.18, 0.6)
    # control tower
    lathe([(0.3, 0), (0.2, 0.25), (0.15, 0.8), (0.22, 1.1)], (1.3, -0.2, 0.05), SKIN, seg=32)
    lathe([(0.22, 0), (0.4, 0.09)], (1.3, -0.2, 1.14), "chrome", seg=36)
    lathe([(0.39, 0), (0.34, 0.16)], (1.3, -0.2, 1.23), GLASS, seg=36)
    lathe([(0.42, 0), (0.41, 0.04), (0.1, 0.12)], (1.3, -0.2, 1.39), SILVER, seg=36)
    torus(0.415, 0.011, (1.3, -0.2, 1.4), GLOW, seg=36)
    spire(1.3, -0.2, 1.5, 0.5, 0.025)
    for y in (0.62, 0.98):                                         # fuel
        ball(0.17, (1.4, y, 0.24), "chrome", 24)
        torus(0.175, 0.012, (1.4, y, 0.24), BLUE, seg=28)
        lathe([(0.12, 0), (0.09, 0.08)], (1.4, y, 0.05), "graphite")
    light(0.6, 1.45); light(-1.6, 0.8)


def slip(rail, pier, post, bollard):
    """The slipway and piers out over the water, shared by both shipyards."""
    side([(-.55, .05), (-.55, .13), (1.75, .07), (3.5, -.62), (3.5, -.9), (1.75, -.3)], 0.98, (0, 0, 0), "concrete", bevel=0)
    for s in (-1, 1):
        for a, b in (((-.5, .14), (1.75, .085)), ((1.75, .085), (3.45, -.59))):
            beam((s * 0.27, a[0], a[1]), (s * 0.27, b[0], b[1]), 0.022, rail, 6)
        box((0.3, 1.7, 0.05), (s * 0.78, 2.55, 0.02), pier, bevel=0.01)
        for y in (1.9, 2.4, 2.9, 3.3):
            for x in (0.66, 0.9):
                cyl(0.03, 0.9, (s * x, y, -0.84), post, seg=12, bevel=0)
        for y in (2.1, 2.7, 3.25):
            cyl(0.024, 0.06, (s * 0.67, y, 0.07), bollard, seg=12, r2=0.03, bevel=0)


def shipyard():
    deck(2.3)
    slip("chrome", SKIN, "chrome", "graphite")
    pod((2.6, 1.0, 0.8), (0, -1.25, 0.05), SILVER)
    glazing(0.6, 0.16, (-0.85, -0.76, 0.38)); glazing(0.6, 0.16, (0.85, -0.76, 0.38))
    box((0.95, 0.1, 0.62), (0, -0.78, 0.05), "graphite", bevel=0.02)
    for y in (-0.45, 0.1, 0.65, 1.2):                               # ribs arching over the slip
        pts = [(1.08 * math.cos(math.pi * k / 16), y, 0.05 + 1.35 * math.sin(math.pi * k / 16) ** 0.7) for k in range(17)]
        for a, b in zip(pts, pts[1:]):
            beam(a, b, 0.04, SKIN, 10)
        for a, b in zip(pts[4:12], pts[5:13]):
            beam((a[0] * .95, y, a[2] * .96), (b[0] * .95, y, b[2] * .96), 0.012, GLOW, 6)
    beam((0, -0.75, 1.4), (0, 1.3, 1.4), 0.05, "chrome", 12)
    box((0.26, 0.24, 0.13), (0, 0.4, 1.2), BLUE, bevel=0.03)
    beam((0, 0.4, 1.2), (0, 0.4, 0.75), 0.008, "graphite", 6)
    loft([(-.55, .2, .24, .46), (-.2, .24, .2, .46), (.5, .2, .2, .47), (.95, .09, .26, .5), (1.12, .012, .4, .52)], SKIN, power=3, smooth=40)
    for s in (-1, 1):
        for y in (1.9, 2.5, 3.1):
            box((0.02, 0.3, 0.014), (s * 0.9, y, 0.07), GLOW, bevel=0)
        spire(s * 0.88, 3.32, 0.06, 0.5, 0.018)
    pod((0.5, 0.8, 0.34), (1.6, 0.35, 0.05)); pod((0.5, 0.8, 0.34), (-1.6, 0.35, 0.05))
    box((0.3, 0.02, 0.05), (1.6, 0.755, 0.15), GLOW, bevel=0); box((0.3, 0.02, 0.05), (-1.6, 0.755, 0.15), GLOW, bevel=0)


def depot():
    deck(0.86)
    for x, y, n in ((-0.5, -0.34, 2), (-0.5, 0.06, 1), (-0.12, -0.38, 3), (0.24, -0.4, 2)):
        for k in range(n):
            pod((0.3, 0.3, 0.17), (x, y, 0.06 + 0.17 * k), SILVER if k % 2 else SKIN, p=6)
            box((0.31, 0.03, 0.035), (x, y, 0.12 + 0.17 * k), BLUE if (n + k) % 2 else GLOW, bevel=0.004)
    for row in range(2):                                          # shells
        for k in range(4 - row):
            x, z = 0.3 + 0.085 * k + 0.042 * row, 0.1 + 0.075 * row
            cyl(0.036, 0.24, (x, -0.06, z), "chrome", (R(-90), 0, 0), seg=16, bevel=0)
            lathe([(0.036, 0), (0.025, 0.06), (0, 0.1)], (x, 0.18, z), BLUE, (R(-90), 0, 0), 16)
    lathe([(0.17, 0), (0.12, 0.1)], (-0.3, 0.42, 0.05), "graphite")              # loader arm
    beam((-0.3, 0.42, 0.12), (-0.24, 0.32, 0.6), 0.045, SKIN, 14)
    ball(0.062, (-0.24, 0.32, 0.62), "chrome", 16)
    beam((-0.24, 0.32, 0.62), (0.12, 0.42, 0.7), 0.032, SKIN, 12)
    beam((0.12, 0.42, 0.7), (0.12, 0.42, 0.42), 0.012, "chrome", 8)
    pod((0.18, 0.18, 0.12), (0.12, 0.42, 0.31), p=6)
    cyl(0.2, 0.012, (0.12, 0.42, 0.055), "graphite", seg=32, bevel=0)
    torus(0.2, 0.01, (0.12, 0.42, 0.066), GLOW, seg=32)


def academy():
    deck(2.3)
    c = (-0.35, -0.45)
    lathe([(1.2, 0), (1.22, 0.08), (1.1, 0.4)], (*c, 0.05), SILVER, seg=56)
    lathe([(1.12, 0), (1.1, 0.03)], (*c, 0.44), "chrome", seg=56)
    dome(1.06, 0.86, (*c, 0.46), GLASS, seg=40)
    for k in range(8):                                             # ribs of the dome
        a = R(45 * k)
        pts = [(c[0] + 1.07 * math.cos(t) * math.cos(a), c[1] + 1.07 * math.cos(t) * math.sin(a), 0.46 + 0.87 * math.sin(t)) for t in (R(15 * j) for j in range(7))]
        for p, q in zip(pts, pts[1:]):
            beam(p, q, 0.016, "chrome", 6)
    lathe([(0.2, 0), (0.12, 0.1), (0.1, 0.22)], (*c, 1.3), SKIN, seg=28)
    ball(0.11, (*c, 1.72), GLOW, 20)                                # atom over it
    for t in ((R(90), 0, 0), (R(90), R(0), R(60)), (R(90), 0, R(120))):
        torus(0.36, 0.014, (*c, 1.72), "chrome", (t[0] - R(24), 0, t[2]), 40)
    beam((*c, 1.5), (*c, 1.66), 0.02, "chrome", 8)
    torus(1.225, 0.014, (*c, 0.16), GLOW, seg=56)
    glazing(0.5, 0.2, (c[0], c[1] + 1.18, 0.12))
    box((0.4, 0.62, 0.01), (c[0], 1.1, 0.057), "graphite", bevel=0)
    pod((0.85, 1.25, 0.55), (1.35, -0.65, 0.05), SILVER)                   # laboratory wing
    pod((0.5, 0.8, 0.2), (1.35, -0.6, 0.5), GLASS)
    pipe([(0.75, -0.55, 0.3), (1.1, -0.6, 0.3)], 0.14, GLASS, 20)
    for i, (x, y) in enumerate(((1.15, 0.72), (1.6, 0.55), (1.35, 1.12))):
        beam((x, y, 0.05), (x, y, 0.32 + 0.05 * i), 0.025, "chrome", 12)
        dish(0.2, (x, y, 0.34 + 0.05 * i), (R(48), 0, R(-150)))
    spire(1.4, -1.15, 0.5, 1.0, 0.035)
    light(-1.5, 0.95); light(0.55, 1.45)


# --- units ----------------------------------------------------------------------------

def shell_wheel(x, y, z, r, w):
    s = 1 if x > 0 else -1
    cyl(r, w, (x - s * w / 2, y, z), "rubber", (0, R(90 * s), 0), seg=28, bevel=0.02)
    cyl(r * 0.66, w + 0.01, (x - s * w / 2, y, z), "chrome", (0, R(90 * s), 0), seg=20)
    cyl(r * 0.36, w + 0.02, (x - s * w / 2, y, z), GLOW, (0, R(90 * s), 0), seg=16, bevel=0)


def mcv():
    loft([(-.86, .3, .24, .62), (-.8, .37, .2, .74), (-.2, .39, .18, .8), (.28, .37, .18, .74), (.62, .33, .18, .56), (.84, .26, .2, .36), (.9, .2, .22, .3)], SKIN, power=5, seg=32, smooth=40)
    loft([(.3, .3, .5, .765), (.55, .28, .4, .625), (.76, .22, .3, .46)], GLASS, power=5, seg=28)
    for s in (-1, 1):
        for y in (-0.58, -0.02, 0.54):
            shell_wheel(s * 0.4, y, 0.15, 0.15, 0.14)
            torus(0.18, 0.024, (s * 0.37, y, 0.15), SILVER, (0, R(90), 0), 28)
        box((0.012, 0.86, 0.05), (s * 0.392, -0.32, 0.5), GLOW, bevel=0)
        box((0.02, 0.9, 0.1), (s * 0.385, -0.32, 0.56), BLUE, bevel=0.006)
        box((0.08, 0.03, 0.03), (s * 0.2, 0.87, 0.27), "light", bevel=0.004)
        box((0.09, 0.02, 0.03), (s * 0.22, -0.855, 0.4), "beacon", bevel=0)
    pod((0.5, 0.75, 0.13), (0, -0.4, 0.76), "chrome", p=5)
    lathe([(0.17, 0), (0.18, 0.04), (0.06, 0.1)], (0, -0.4, 0.88), SKIN)
    dish(0.17, (0, -0.4, 0.96), (R(48), 0, R(160)))
    spire(-0.24, -0.74, 0.74, 0.4, 0.014)


def drone():
    loft([(.34, .03, -.04, .02), (.26, .1, -.08, .06), (.05, .14, -.09, .09), (-.2, .11, -.07, .08), (-.33, .05, -.02, .05)], SKIN, power=2.6, seg=24)
    loft([(.31, .05, -.02, .035), (.22, .09, .0, .075), (.08, .08, .04, .1)], GLASS, power=2.4)
    for x in (-0.34, 0.34):
        for y in (-0.31, 0.31):
            beam((x * 0.25, y * 0.4, 0.02), (x * 0.68, y * 0.7, 0.05), 0.024, "chrome", 10)
            duct(0.2, 0.07, 0.022, (x, y, 0.035), SILVER)
            torus(0.2, 0.009, (x, y, 0.04), GLOW, seg=30)
            beam((x - 0.19, y, 0.045), (x + 0.19, y, 0.045), 0.008, "chrome", 6)
    lathe([(0.03, 0), (0.065, 0.05), (0.06, 0.1)], (0, 0.14, -0.17), "chrome", seg=20)
    ball(0.032, (0, 0.14, -0.175), GLOW, 12)
    box((0.1, 0.1, 0.012), (0, -0.1, 0.083), BLUE, bevel=0.003)


def drone_rotor():
    cyl(0.024, 0.03, (0, 0, -0.01), "chrome", seg=16)
    for k in range(7):
        a = R(360 / 7 * k)
        box((0.145, 0.036, 0.005), (0.095 * math.cos(a), 0.095 * math.sin(a), 0), "graphite", (R(24), 0, a), bevel=0)


def soldier(launcher):
    remap.update(camo=BLUE, cloth="panel", hazard=SKIN, glass=GLOW, skin="panel", rubber="graphite")
    rifleman(launcher)
    remap.clear()
    for s in (-1, 1):                                             # swept shoulder plates
        loft([(-.045, .012, .355, .375), (-.01, .034, .345, .4), (.035, .012, .345, .37)], "chrome", loc=(s * 0.075, 0, 0))
    ball(0.042, (0, 0.03, 0.318), "chrome", 16, (1.15, 0.8, 1))
    cyl(0.013, 0.01, (0, 0.062, 0.325), GLOW, (R(-90), 0, 0), seg=14, bevel=0)
    loft([(-.075, .012, .43, .45), (-.045, .04, .395, .468), (0, .05, .385, .476), (.03, .043, .388, .462), (.05, .02, .395, .435)], "chrome", loc=(0, 0, 0))
    loft([(.005, .0515, .402, .45), (.034, .044, .4, .444), (.0535, .022, .405, .43)], GLASS)     # wrap-round visor
    box((0.007, 0.09, 0.02), (0, -0.015, 0.47), BLUE, (R(4), 0, 0), bevel=0.002)


def rifleman_na():
    soldier(False)


def rocketeer_na():
    soldier(True)


def leg():
    remap.update(camo="chrome", cloth="panel", rubber="graphite")
    rifleman_leg()
    remap.clear()
    ball(0.024, (0, 0.012, -0.11), BLUE, 12)


def apc():
    loft([(-.74, .26, .2, .44), (-.66, .33, .15, .5), (.2, .35, .13, .5), (.5, .31, .14, .4), (.74, .2, .18, .27)], SKIN, power=4.5, seg=32, smooth=40)
    loft([(.24, .24, .3, .505), (.44, .22, .3, .445), (.6, .16, .24, .36)], GLASS, power=4)
    for s in (-1, 1):
        for y in (-0.5, -0.17, 0.17, 0.49):
            shell_wheel(s * 0.33, y, 0.125, 0.125, 0.1)
        side([(-.7, .2), (-.66, .36), (.5, .36), (.68, .24), (.6, .2)], 0.06, (s * 0.335, 0, 0), SILVER, bevel=0.02)
        box((0.012, 1.0, 0.03), (s * 0.368, -0.1, 0.27), GLOW, bevel=0)
        box((0.014, 0.42, 0.06), (s * 0.366, -0.4, 0.31), BLUE, bevel=0)
        box((0.07, 0.03, 0.025), (s * 0.17, 0.7, 0.23), "light", bevel=0.003)
        box((0.08, 0.02, 0.025), (s * 0.18, -0.735, 0.34), "beacon", bevel=0)
    cyl(0.19, 0.02, (0, -0.02, 0.485), "chrome", seg=32)


def apc_turret():
    lathe([(0.17, 0), (0.18, 0.03), (0.14, 0.11), (0.05, 0.15)], (0, -0.03, 0), SILVER, seg=32)
    torus(0.178, 0.009, (0, -0.03, 0.035), GLOW, seg=32)
    box((0.12, 0.14, 0.08), (0, 0.12, 0.04), "chrome", bevel=0.02)
    for s in (-1, 1):
        cyl(0.017, 0.52, (s * 0.034, 0.18, 0.08), "chrome", (R(-90), 0, 0), seg=14, bevel=0)
        cyl(0.023, 0.07, (s * 0.034, 0.69, 0.08), "graphite", (R(-90), 0, 0), seg=14, bevel=0.003)
        pod((0.07, 0.2, 0.09), (s * 0.19, -0.02, 0.03), BLUE)
    ball(0.035, (0.05, -0.08, 0.14), GLASS, 14)


def tank():
    loft([(-.86, .3, .2, .34), (-.74, .4, .14, .385), (.3, .42, .12, .39), (.66, .36, .13, .3), (.92, .22, .17, .22)], SKIN, power=5, seg=32, smooth=40)
    for s in (-1, 1):
        out = [(-.8, .03), (-.9, .15), (-.82, .27), (.62, .27), (.88, .2), (.76, .05), (.56, .0), (-.62, .0)]
        side(out, 0.16, (s * 0.4, 0, 0), "rubber", bevel=0.01)
        for a, b in zip(out, out[1:] + out[:1]):
            a, b = Vector((0, *a)), Vector((0, *b))
            for k in range(max(1, int((b - a).length / 0.07))):
                p = a.lerp(b, (k + 0.5) / max(1, int((b - a).length / 0.07)))
                box((0.168, 0.042, 0.012), (s * 0.4, p.y, p.z - 0.006), "graphite", (math.atan2(b.z - a.z, b.y - a.y), 0, 0), bevel=0)
        loft([(-.92, .06, .16, .28), (-.8, .1, .09, .33), (.5, .1, .09, .33), (.82, .08, .13, .26), (.96, .04, .17, .21)], SILVER, power=5, loc=(s * 0.43, 0, 0))
        box((0.012, 1.2, 0.03), (s * 0.532, -0.12, 0.2), GLOW, bevel=0)
        box((0.012, 0.5, 0.05), (s * 0.531, -0.45, 0.24), BLUE, bevel=0)
        box((0.09, 0.03, 0.025), (s * 0.27, 0.86, 0.2), "light", bevel=0.003)
        cyl(0.05, 0.05, (s * 0.18, -0.85, 0.27), GLOW, (R(90), 0, 0), seg=20)
    cyl(0.29, 0.02, (0, -0.06, 0.37), "chrome", seg=36)


def tank_turret():
    loft([(-.44, .15, .05, .17), (-.32, .25, .02, .21), (0, .29, .01, .23), (.22, .2, .02, .19), (.38, .08, .05, .15)], SILVER, power=3.4, seg=30, smooth=45)
    box((0.13, 0.16, 0.12), (0, 0.32, 0.05), "chrome", bevel=0.03)
    for s in (-1, 1):                                             # rail gun
        box((0.022, 0.74, 0.06), (s * 0.03, 0.72, 0.08), "chrome", bevel=0.006)
        box((0.012, 0.4, 0.05), (s * 0.25, -0.12, 0.1), BLUE, bevel=0.003)
    box((0.03, 0.7, 0.02), (0, 0.7, 0.1), GLOW, bevel=0)
    for y in (0.5, 0.68, 0.86, 1.03):
        box((0.11, 0.04, 0.09), (0, y, 0.065), "graphite", bevel=0.01)
    ball(0.075, (0.09, -0.12, 0.2), GLASS, 20)
    spire(-0.15, -0.34, 0.16, 0.35, 0.01)


def boat_hull(st, mat, keel=None):
    """Hull from (y, half beam at deck, half beam at keel, keel z, deck z)."""
    bm = bmesh.new()
    rows = []
    for y, wd, wk, z0, z1 in st:
        pts = [(-wd, z1), (-(wd * 0.6 + wk * 0.4), (z0 + z1) / 2), (-wk, z0 + 0.03), (0, z0), (wk, z0 + 0.03), (wd * 0.6 + wk * 0.4, (z0 + z1) / 2), (wd, z1)]
        rows.append([bm.verts.new((x, y, z)) for x, z in pts])
    for a, b in zip(rows, rows[1:]):
        for k in range(7):
            bm.faces.new((a[k], a[(k + 1) % 7], b[(k + 1) % 7], b[k]))
    bm.faces.new(rows[0]); bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, mat, smooth=25)


def gunboat():
    boat_hull([(-1.12, .24, .16, -.12, .16), (-.6, .27, .15, -.17, .17), (.2, .25, .12, -.18, .18), (.75, .19, .07, -.16, .2), (1.08, .09, .02, -.12, .22), (1.28, .01, .005, -.02, .24)], SKIN)
    for s in (-1, 1):                                             # outriggers
        boat_hull_at = [(-1.0, .06, .03, -.12, .08), (-.5, .075, .03, -.14, .1), (.1, .05, .02, -.12, .1), (.4, .01, .005, -.04, .1)]
        ob = boat_hull(boat_hull_at, SKIN)
        ob.location = (s * 0.43, 0, 0)
        for y in (-0.75, -0.2):
            box((0.24, 0.2, 0.03), (s * 0.33, y, 0.115), SKIN, (0, R(6 * s), 0), bevel=0.01)
        box((0.012, 0.8, 0.02), (s * 0.5, -0.55, 0.06), GLOW, bevel=0)
        for (y0, w0, z0), (y1, w1, z1) in (((-1.1, .245, .1), (.2, .255, .12)), ((.2, .255, .12), (.75, .195, .14)), ((.75, .195, .14), (1.08, .1, .16))):
            beam((s * w0, y0, z0), (s * w1, y1, z1), 0.014, BLUE, 6)
    box((0.4, 0.85, 0.01), (0, -0.62, 0.168), "graphite", bevel=0)
    loft([(-.52, .15, .15, .4), (-.4, .2, .15, .46), (-.02, .19, .15, .47), (.2, .15, .16, .33), (.34, .1, .16, .2)], SILVER, power=4, seg=28, smooth=40)
    loft([(-.1, .15, .3, .5), (.08, .14, .28, .455), (.21, .1, .24, .36)], GLASS, power=4)
    lathe([(0.1, 0), (0.05, 0.18), (0.035, 0.36)], (0, -0.28, 0.44), SKIN, seg=20)
    ball(0.085, (0, -0.28, 0.86), "chrome", 20)
    torus(0.088, 0.009, (0, -0.28, 0.86), GLOW, seg=24)
    beam((0, -0.28, 0.9), (0, -0.28, 1.05), 0.006, "chrome", 6)
    pod((0.24, 0.3, 0.1), (0, -0.82, 0.16))
    for x in (-0.09, 0.09):
        cyl(0.045, 0.03, (x, -1.12, 0.06), GLOW, (R(90), 0, 0), seg=16)


def gunboat_turret():
    lathe([(0.15, -0.02), (0.155, 0.03), (0.12, 0.12), (0.04, 0.16)], (0, 0, 0), SILVER, seg=28)
    torus(0.152, 0.008, (0, 0, 0.03), GLOW, seg=28)
    box((0.09, 0.12, 0.08), (0, 0.12, 0.05), "chrome", bevel=0.018)
    for s in (-1, 1):
        box((0.014, 0.5, 0.04), (s * 0.02, 0.4, 0.085), "chrome", (R(3), 0, 0), bevel=0.004)
    box((0.02, 0.48, 0.014), (0, 0.4, 0.1), GLOW, (R(3), 0, 0), bevel=0)
    for y in (0.3, 0.45, 0.61):
        box((0.07, 0.03, 0.06), (0, y, 0.08 + (y - 0.3) * 0.05), "graphite", bevel=0.006)


def gatling():
    """Pedestal; the gun turns on top of it at z = 0.42."""
    deck(0.86)
    lathe([(0.4, 0), (0.38, 0.05), (0.25, 0.13), (0.21, 0.3), (0.27, 0.36), (0.27, 0.37)], (0, 0, 0.05), SKIN, seg=36)
    torus(0.225, 0.012, (0, 0, 0.27), GLOW, seg=36)
    cyl(0.25, 0.02, (0, 0, 0.405), "chrome", seg=36)
    for k in range(3):
        a = R(120 * k + 90)
        pod((0.13, 0.26, 0.15), (0.42 * math.cos(a), 0.42 * math.sin(a), 0.05), SILVER, turn=a - R(90))
    pod((0.2, 0.26, 0.24), (-0.42, 0.32, 0.05), BLUE)


def gatling_turret():
    lathe([(0.22, 0), (0.23, 0.03), (0.2, 0.09), (0.12, 0.12)], (0, 0, 0), SILVER, seg=32)
    torus(0.226, 0.009, (0, 0, 0.035), GLOW, seg=32)
    loft([(-.3, .1, .07, .24), (-.22, .15, .05, .32), (.06, .16, .05, .34), (.2, .1, .09, .3)], SKIN, power=4, seg=28, smooth=45)
    for s in (-1, 1):
        pod((0.1, 0.3, 0.2), (s * 0.2, -0.06, 0.08), BLUE)
        box((0.008, 0.2, 0.014), (s * 0.254, -0.06, 0.18), GLOW, bevel=0)
    cyl(0.085, 0.1, (0, 0.17, 0.2), "chrome", (R(-90), 0, 0), seg=28)
    for k in range(6):
        a = R(60 * k)
        cyl(0.017, 0.54, (0.045 * math.cos(a), 0.24, 0.2 + 0.045 * math.sin(a)), "chrome", (R(-90), 0, 0), seg=10, bevel=0)
    for y in (0.38, 0.72):
        cyl(0.072, 0.035, (0, y, 0.2), "graphite", (R(-90), 0, 0), seg=24, bevel=0.005)
    ball(0.045, (0, 0.02, 0.35), GLASS, 16)


def nest():
    """Ring of composite shields backed with sandbags. No slab: soldiers stand on the ground."""
    for a, b, m, t in nest_sides(0.7):
        w = (b - a).length
        box((w, 0.07, 0.3), (m.x, m.y, -0.05), SKIN, (0, 0, t), bevel=0.028)
        box((w * 0.92, 0.085, 0.025), (m.x, m.y, 0.235), "chrome", (0, 0, t), bevel=0.008)
        box((w * 0.7, 0.078, 0.018), (m.x, m.y, 0.13), GLOW, (0, 0, t), bevel=0)
    for a, b, m, t in nest_sides(0.59):
        bag_wall(a, b, 3)
    for s in (-1, 1):
        lathe([(0.05, -0.05), (0.05, 0.3), (0.035, 0.34)], (s * 0.27, -0.66, 0), SILVER, seg=16)
        ball(0.03, (s * 0.27, -0.66, 0.36), GLOW, 12)
    pod((0.17, 0.12, 0.1), (0.0, 0.42, 0.0), BLUE)


def helicopter():
    loft([(.78, .015, -.07, -.04), (.68, .07, -.13, .0), (.45, .12, -.16, .08), (.15, .15, -.16, .15), (-.15, .15, -.13, .17), (-.42, .08, -.03, .15), (-.75, .045, .04, .13), (-1.05, .03, .08, .13)], SKIN, power=2.3, seg=28, smooth=60)
    loft([(.68, .045, -.06, .012), (.52, .1, -.05, .085), (.3, .115, .0, .16), (.1, .09, .07, .2), (-.02, .04, .12, .19)], GLASS, power=2.2, seg=24)
    for s in (-1, 1):
        loft([(.14, .03, .09, .16), (.05, .055, .06, .19), (-.25, .05, .07, .19), (-.4, .025, .1, .16)], "chrome", power=2.4, loc=(s * 0.12, 0, 0))
        cyl(0.03, 0.03, (s * 0.12, -0.38, 0.13), GLOW, (R(90), 0, 0), seg=16, bevel=0)
        ob = side([(-.14, -.01), (-.1, .012), (.1, .012), (.16, -.004)], 0.34, (s * 0.29, -0.02, -0.03), SKIN, bevel=0.005)
        for x in (0.3, 0.42):
            lathe([(0.012, -0.02), (0.042, 0.02), (0.042, 0.24), (0.02, 0.33), (0, 0.36)], (s * x, -0.18, -0.08), "chrome", (R(-90), 0, 0), 18)
            torus(0.043, 0.006, (s * x, -0.05, -0.08), BLUE, (R(90), 0, 0), 18)
        box((0.01, 0.12, 0.05), (s * 0.465, -0.02, -0.035), BLUE, bevel=0.002)
        pipe([(s * 0.08, 0.3, -0.14), (s * 0.18, 0.32, -0.24), (s * 0.18, -0.26, -0.255), (s * 0.08, -0.22, -0.11)], 0.011, "chrome", 8)
        box((0.012, 0.62, 0.02), (s * 0.147, -0.02, 0.0), GLOW, bevel=0)
    lathe([(0.1, 0), (0.06, 0.08), (0.025, 0.13)], (0, 0, 0.16), "chrome", seg=20)
    # ducted tail
    torus(0.2, 0.026, (0.045, -1.13, 0.3), SKIN, (0, R(90), 0), 32)
    torus(0.178, 0.008, (0.062, -1.13, 0.3), GLOW, (0, R(90), 0), 32)
    side([(-1.08, .1), (-1.0, .16), (-.86, .12), (-.92, .07)], 0.04, (0.01, 0, 0), SKIN, bevel=0.008)
    side([(-1.34, .52), (-1.24, .5), (-1.12, .46), (-1.2, .44)], 0.03, (0.04, 0, 0), BLUE, bevel=0.006)
    box((0.42, 0.09, 0.014), (0, -0.88, 0.1), SKIN, bevel=0.005)
    ball(0.045, (0, 0.46, -0.17), "chrome", 16)
    cyl(0.013, 0.3, (0, 0.47, -0.178), "chrome", (R(-91), 0, 0), seg=12, bevel=0)


def helicopter_rotor():
    lathe([(0.055, -0.01), (0.05, 0.02), (0.015, 0.045)], (0, 0, 0), "chrome", seg=20)
    for k in range(5):
        a = R(72 * k + 10)
        c, s = math.cos(a), math.sin(a)
        box((0.7, 0.05, 0.007), (0.42 * c, 0.42 * s, 0.003), SKIN, (R(4), 0, a), bevel=0.002)
        box((0.1, 0.05, 0.0075), (0.8 * c, 0.8 * s, 0.003), BLUE, (R(4), 0, a), bevel=0)


def helicopter_tail_rotor():
    cyl(0.022, 0.02, (-0.01, 0, 0), "chrome", (0, R(90), 0), seg=14, bevel=0)
    for k in range(8):
        a = R(45 * k)
        box((0.006, 0.026, 0.15), (0, 0.02 * -math.sin(a), 0.02 * math.cos(a)), "graphite", (a, 0, 0), bevel=0)


MODELS = {
    "gatling": gatling, "gatling_turret": gatling_turret, "nest": nest,
    "hq": hq, "solar": solar, "battery": battery, "pump": pump, "mine": mine, "steelworks": steelworks,
    "relay_post": relay_post, "relay": relay, "barracks": barracks, "factory": factory,
    "aircraft_factory": aircraft_factory, "shipyard": shipyard, "supply_depot": depot, "academy": academy,
    "mcv": mcv, "drone": drone, "drone_rotor": drone_rotor, "rifleman": rifleman_na, "rifleman_leg": leg,
    "rocketeer": rocketeer_na, "apc": apc, "apc_turret": apc_turret, "tank": tank, "tank_turret": tank_turret,
    "gunboat": gunboat, "gunboat_turret": gunboat_turret, "helicopter": helicopter,
    "helicopter_rotor": helicopter_rotor, "helicopter_tail_rotor": helicopter_tail_rotor,
}
