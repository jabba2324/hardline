"""NeoAlliance models: raw concrete, dark cladding, off-white armour, cold light.

Hard angles, tapering masses and overhangs, with the services on the outside:
ducts, pipes, coolers, gangways. Blue marks what is theirs; light strips are few.
Doors, pads, turret mounts and muzzles sit where `exit` in tech.ron, `attachments`
in units.rs and `muzzle` in tech.ron expect them; both factions share those.
"""
from details import *

STONE, CLAD, ARMOUR, BLUE, GREY = "concrete", "facade", "armour", "azure", "graphite"
GLOW, GLASS = "glow_blue", "glass_na"


def deck(r, number=None):
    """Asphalt apron in a concrete kerb, with drains and markings."""
    turn = 0 if r > 1 else 30
    cyl(r - 0.03, 0.42, (0, 0, -0.372), "apron", (0, 0, R(turn)), seg=6, bevel=0)
    w = r * math.sqrt(3) / 2
    for k in range(6):
        with at(turn=turn + 60 * k):
            box((0.09, r * 0.985, 0.43), (w - 0.045, 0, -0.372), STONE, bevel=0.012)
            box((0.094, r * 0.34, 0.03), (w - 0.045, 0, 0.032), BLUE, bevel=0.004)
            if r > 1:
                for y in (-0.72, 0.72):
                    box((0.06, 0.3, 0.008), (w - 0.17, y, 0.048), "tread", bevel=0, uv=2.0)
                box((0.018, r * 0.86, 0.003), (w - 0.25, 0, 0.048), "marking", bevel=0)
    if number:
        stencil(number, 0.3, loc=(-w + 0.55, 0.55, 0.05), rot=(0, 0, R(150)))


def slit(w, h=0.05, mat=GLASS, hood=True, mullions=0):
    """A long narrow window, set deep."""
    box((w + 0.03, 0.026, h + 0.03), (0, 0, -0.015), "dark", bevel=0.004)
    box((w, 0.03, h), (0, 0.001, 0), mat, bevel=0)
    if hood:
        box((w + 0.05, 0.06, 0.016), (0, 0.016, h + 0.014), "dark", bevel=0.003)
    for i in range(mullions):
        box((0.012, 0.042, h), (-w / 2 + w * (i + 1) / (mullions + 1), 0, 0), "dark", bevel=0)


def strip(length, upright=False, mat=GLOW, w=0.014):
    """Light strip in a metal channel."""
    a, b = (w * 2.6, length + 0.03) if upright else (length + 0.03, w * 2.6)
    box((a, 0.016, b), (0, 0, -0.015 if upright else -w * 1.3), "dark", bevel=0)
    a, b = (w, length) if upright else (length, w)
    box((a, 0.022, b), (0, 0, 0 if upright else -w / 2), mat, bevel=0)


def blade(h, d, w, mat=STONE, lean=0.35):
    """Fin against a wall, wide at the foot and cut away at the top."""
    side([(-0.02, 0), (d, 0), (d, h * 0.12), (d * lean, h * 0.9), (d * lean, h), (-0.02, h)], w, (0, 0, 0), mat, bevel=0.01)


def landing(x, y, r, number="H"):
    with at((x, y, 0)):
        plan = [(r * math.cos(R(45 * k + 22.5)), r * math.sin(R(45 * k + 22.5))) for k in range(8)]
        prism(plan, 0.05, (0, 0, 0.035), STONE, [(a * 0.97, b * 0.97) for a, b in plan], bevel=0.008)
        inner = [(a * 0.86, b * 0.86) for a, b in plan]
        prism(inner, 0.006, (0, 0, 0.084), "tread", bevel=0, uv=1.5)
        for a, b in zip(inner, inner[1:] + inner[:1]):
            a, b = Vector((*a, 0.091)), Vector((*b, 0.091))
            beam(a.lerp(b, 0.02), a.lerp(b, 0.98), 0.012, "marking", 4)
        for k in range(8):
            a = R(45 * k + 22.5)
            box((0.035, 0.035, 0.02), (r * 0.91 * math.cos(a), r * 0.91 * math.sin(a), 0.08), GLOW, (0, 0, a), bevel=0)
        for k in range(4):
            with at(turn=90 * k + 45):
                poly([(-0.05, 0.0), (0.05, 0.0), (0, 0.09)], 0.004, (0, r * 0.62, 0.092), BLUE, (R(-90), 0, 0), bevel=0)
        stencil(number, r * 0.75, loc=(0, 0, 0.092), rot=(0, 0, R(180)))


def riser(h, n=3, r=0.022, gap=0.06, mat="metal"):
    """Pipes climbing a wall, held by brackets, turning in at the top."""
    for i in range(n):
        x = (i - (n - 1) / 2) * gap
        pipe([(x, 0.045, 0), (x, 0.045, h - 0.05 * i), (x, -0.04, h - 0.05 * i)], r * (1, 0.7, 0.85)[i % 3], (mat, "dark", BLUE)[i % 3] if i < 3 else mat, 8)
    for k in range(max(1, int(h / 0.3))):
        box((gap * n + 0.03, 0.03, 0.014), (0, 0.02, 0.12 + 0.3 * k), "dark", bevel=0)


def roofscape(w, d, seed, n=6):
    """Hatches, coolers, vents and conduit on a flat roof."""
    rng = random.Random(seed)
    spots = [(i, j) for i in range(max(1, int(w / 0.3))) for j in range(max(1, int(d / 0.28)))]
    rng.shuffle(spots)
    nx, ny = max(1, int(w / 0.3)), max(1, int(d / 0.28))
    for k, (i, j) in enumerate(spots[:n]):
        x, y = -w / 2 + w * (i + 0.5) / nx, -d / 2 + d * (j + 0.5) / ny
        with at((x, y, 0), rng.choice((0, 90, 180))):
            kind = k % 5
            if kind == 0:
                cooler(0.22, 0.16, 0.12)
            elif kind == 1:
                box((0.13, 0.13, 0.05), (0, 0, 0), "dark", bevel=0.006)
                box((0.11, 0.11, 0.02), (0, 0, 0.05), GREY, bevel=0.004)
            elif kind == 2:
                with at((0, 0, 0)):
                    fan(0.075)
            elif kind == 3:
                for a in (-0.04, 0.04):
                    pipe([(a, 0, 0), (a, 0, 0.12), (a, 0.06, 0.12)], 0.016, "metal", 8)
            else:
                box((0.16, 0.08, 0.09), (0, 0, 0), ARMOUR, bevel=0.006)
                cable((0.08, 0, 0.02), (0.22, 0.06, 0.005), 0.006, 0)


def kerb(plan, h=0.05, t=0.035, mat=STONE):
    """Upstand along the edge of a flat roof of any outline."""
    for a, b in zip(plan, plan[1:] + plan[:1]):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        d = b - a
        with at(a, math.degrees(math.atan2(d.y, d.x))):
            box((d.length, t, h), (d.length / 2, t / 2, 0), mat, bevel=0.005)


def block(w, d, h, mat=STONE, k=0.95, c=0.08, roof=4, seed=1):
    """Building of one storey: battered walls, a kerbed roof and what stands on it."""
    kx, ky = k if isinstance(k, tuple) else (k, k)
    taper(w, d, h, (0, 0, 0), mat, (kx, ky), c=c, bevel=0.014)
    with at((0, 0, h)):
        kerb([(x * kx, y * ky) for x, y in rect(w, d, c)])
        if roof:
            roofscape(w * kx - 0.12, d * ky - 0.12, seed, roof)


def tee(x, y, turn=0.0, z=0.05):
    """Precast concrete barrier."""
    with at((x, y, z), turn):
        poly([(-.045, 0), (.045, 0), (.045, .03), (.016, .06), (.012, .16), (-.012, .16), (-.016, .06), (-.045, .03)], 0.24, (0, 0, 0), STONE, (0, 0, R(90)), bevel=0.003)


def gantry(a, b, h, w=0.1, mat="dark"):
    """Pipe bridge from a to b at height h, on trestles."""
    a, b = Vector((*a, h)), Vector((*b, h))
    d = b - a
    with at(a, math.degrees(math.atan2(d.y, d.x))):
        n = d.length
        for x in (0.05, n - 0.05):
            for s in (-1, 1):
                beam((x, s * w * 0.8, 0), (x, s * w * 1.1, -h + 0.05), 0.012, mat, 4)
            beam((x, -w, 0), (x, w, 0), 0.014, mat, 4)
        for i, (r, m) in enumerate(((0.026, "metal"), (0.018, BLUE), (0.022, "dark"))):
            pipe([(0, (i - 1) * w * 0.62, 0.035), (n, (i - 1) * w * 0.62, 0.035)], r, m, 8)


def parapet(w, d, h=0.05, t=0.035, mat=STONE):
    for s in (-1, 1):
        box((w, t, h), (0, s * (d / 2 - t / 2), 0), mat, bevel=0.006)
        box((t, d, h), (s * (w / 2 - t / 2), 0, 0), mat, bevel=0.006)


# --- buildings ------------------------------------------------------------------------

def hq():
    deck(2.3, "01")
    with at((0.45, -0.52, 0.05)):
        taper(2.1, 1.75, 0.5, (0, 0, 0), STONE, (0.93, 0.92), c=(0.2, 0.2, 0.3, 0.3), bevel=0.02)               # battered plinth
        taper(1.72, 1.36, 0.72, (0, -0.04, 0.5), CLAD, (0.98, 0.98), c=0.08)                              # body
        for s in (-1, 1):
            for y in (-0.52, -0.18, 0.16, 0.5):                                                     # fins down the sides
                with at((s * 0.85, y - 0.04, 0.3), -90 * s):
                    blade(0.95, 0.22, 0.07)
                    side([(.2, .02), (.232, .02), (.232, .11), (.095, .8), (.065, .8)], 0.05, (0, 0, 0), BLUE, bevel=0)
            for y in (-0.35, 0.0, 0.33):
                with at((s * 0.862, y - 0.04, 0.6), -90 * s):
                    slit(0.2, 0.045)
                with at((s * 0.857, y - 0.04, 0.82), -90 * s):
                    slit(0.2, 0.045)
                with at((s * 0.852, y - 0.04, 1.0), -90 * s):
                    louvre(0.2, 0.12, 5)
        # the overhanging command level
        side([(-.70, 0), (.66, 0), (1.0, .2), (1.0, .44), (.78, .56), (-.62, .56), (-.78, .4), (-.78, .12)], 1.5, (0, -0.02, 1.22), STONE, bevel=0.02)
        side([(-.6, .0), (.7, 0), (.9, .14), (.9, .4), (-.6, .4)], 1.62, (0, -0.06, 1.28), CLAD, bevel=0.012)
        with at((0, 0.985, 1.5)):
            slit(1.28, 0.085, mullions=11)
            with at((0, 0.0, -0.045)):
                strip(1.3)
        for s in (-1, 1):
            with at((s * 0.81, 0.2, 1.46), -90 * s):
                slit(0.85, 0.075, mullions=7)
            with at((s * 0.81, -0.46, 1.36), -90 * s):
                louvre(0.28, 0.24, 8)
            with at((s * 0.42, 0.875, 1.22), tilt=0):                                                # struts under the overhang
                beam((0, -0.27, -0.42), (0, 0.0, 0.1), 0.028, "dark", 6)
        with at((0, 0.0, 1.78)):
            with at((0.12, 0.36, 0)):
                side([(-.3, 0), (.34, 0), (.26, .13), (-.24, .13)], 0.9, (0, 0, 0), BLUE, bevel=0.01)       # armoured cap
                for s in (-1, 1):
                    side([(-.31, 0), (.35, 0), (.265, .137), (-.245, .137)], 0.1, (s * 0.42, 0, 0), ARMOUR, bevel=0.006)
            with at((0.15, -0.3, 0)):
                roofscape(1.0, 0.6, 5, 6)
            with at((0.55, 0.0, 0)):
                aerial(0.17)
        # front: armour each side of a deep door
        for s in (-1, 1):
            with at((s * 0.55, 0.635, 0.52)):
                plating(0.52, 0.62, 3, 2, ARMOUR, seed=s + 3, bolt="metal", alt=GREY)
            with at((s * 0.33, 0.66, 0.0)):
                blade(1.2, 0.3, 0.1, lean=0.75)
        box((0.56, 0.2, 0.5), (0, 0.84, 0), "dark", bevel=0.01)
        with at((0, 0.945, 0)):
            shutter(0.34, 0.36, number="1")
        with at((0, 0.66, 0.58)):
            slit(0.42, 0.05)
        with at((0, 0.665, 0.74)):
            box((0.4, 0.02, 0.32), (0, 0, 0), GREY, bevel=0.004)
            poly([(0, .3), (.15, .19), (.15, .1), (0, .21), (-.15, .1), (-.15, .19)], 0.03, (0, 0.012, 0.0), GLOW, bevel=0)       # the alliance's chevron
            poly([(0, .18), (.11, .1), (.11, .03), (0, .11), (-.11, .03), (-.11, .1)], 0.03, (0, 0.012, 0.0), "marking", bevel=0)
        # the tower: two concrete slabs with the services between them
        with at((-0.72, -0.5, 0)):
            taper(0.24, 0.66, 2.75, (-0.14, 0, 0), STONE, (0.8, 0.72), (0.02, -0.06), bevel=0.018)
            taper(0.2, 0.56, 2.38, (0.17, 0.0, 0), STONE, (0.85, 0.75), (-0.01, -0.04), bevel=0.018)
            box((0.2, 0.44, 2.2), (0.02, -0.02, 0), "dark", bevel=0)
            for i in range(9):
                box((0.18, 0.5, 0.022), (0.02, -0.02, 0.6 + 0.18 * i), "metal", bevel=0)
            with at((0.02, 0.21, 0.55)):
                strip(1.5, True)
            with at((0.06, -0.25, 0.2), 180):
                riser(2.0, 2, 0.02, 0.05)
            with at((-0.255, 0.05, 0.3), 90, tilt=0):
                ladder(2.3, cage=True)
            with at((-0.12, -0.06, 2.75)):
                mast(0.85, 0.016, bars=3)
                with at((0, 0.14, 0)):
                    mast(0.45, 0.01, bars=1, tip=None)
            with at((0.15, -0.04, 2.38)):
                box((0.12, 0.3, 0.07), (0, 0, 0), GREY)
                aerial(0.13)
            for z, k in ((2.3, 0.2), (2.42, 0.185)):
                box((0.235, 0.55, 0.07), (-0.125, -0.052, z), BLUE, bevel=0.004)
            with at((-0.14, 0.327, 0.45), tilt=1.0):
                stencil("HX-01", 0.09, loc=(0, 0.0, 1.35), turn=90)
        for a, b, g in (((-0.5, -0.3, 2.3), (0.4, -0.5, 1.86), .12), ((-0.5, -0.45, 2.1), (0.6, 0.1, 1.95), .16)):
            cable(a, b, 0.006, g)
        with at((0.3, -0.72, 0.1), 180):                                                             # behind
            riser(1.5, 5, 0.03, 0.09)
        with at((-0.25, -0.73, 0.55), 180):
            louvre(0.4, 0.4, 10)
    # annexe with its plant, and the duct across
    with at((-1.28, -0.62, 0.05), 6):
        taper(0.72, 1.05, 0.46, (0, 0, 0), STONE, (0.92, 0.95), c=(0, 0.12, 0.12, 0), bevel=0.016)
        with at((0, 0, 0.46)):
            parapet(0.66, 0.99)
            roofscape(0.55, 0.85, 11, 5)
        with at((-0.355, 0.1, 0.24), 90, tilt=3.5):
            slit(0.6, 0.05, mullions=3)
        with at((0, 0.522, 0)):
            shutter(0.3, 0.3, n=7)
    trunk([(-0.98, -0.85, 0.42), (-0.6, -0.85, 0.42)], 0.16, 0.14)
    trunk([(-0.92, -0.5, 0.56), (-0.5, -0.5, 0.56)], 0.1, 0.1)
    # power and fuel by the gate
    with at((1.5, 0.52, 0.05), -30):
        for i in range(2):
            with at((0, i * 0.34 - 0.17, 0)):
                box((0.42, 0.28, 0.34), (0, 0, 0), ARMOUR if i else GREY, bevel=0.012)
                with at((0.21, 0, 0.06), -90):
                    louvre(0.2, 0.2, 6)
                with at((0, 0, 0.34)):
                    fan(0.09)
        with at((-0.05, 0.36, 0.1)):
            strip(0.26)
    for i, (x, y) in enumerate(((0.95, 1.0), (1.09, 0.95), (1.0, 1.13))):
        drum(x, y, mat=(BLUE, GREY, "worn")[i])
    landing(-0.95, 1.08, 0.6)
    walkway([(-1.72, 0.45), (-1.72, -0.1)], 0.2, 0.14, legs=0.15)
    for x, y in ((0.02, 0.86), (0.88, 0.86)):
        box((0.05, 0.05, 0.16), (x, y, 0.05), STONE, bevel=0.006)
        box((0.052, 0.052, 0.012), (x, y, 0.17), GLOW, bevel=0)


def solar():
    """Two rows of panels on a tilting steel frame, with an inverter beside them."""
    deck(0.86)
    with at((0.04, -0.02, 0.05)):
        for x in (-0.42, 0.42):
            box((0.13, 0.2, 0.05), (x, -0.06, 0), STONE, bevel=0.008)
            side([(-.075, 0), (.075, 0), (.03, .4), (-.03, .4)], 0.05, (x, -0.06, 0.04), "dark", bevel=0.005)
            beam((x, -0.34, 0.0), (x, -0.26, 0.5), 0.012, "metal", 6)
            beam((x, -0.34, 0.0), (x, -0.3, 0.25), 0.018, "dark", 8)
        beam((-0.6, -0.06, 0.45), (0.6, -0.06, 0.45), 0.024, "metal", 10)
        with at((0, -0.06, 0.48), tilt=-33):
            for i in range(4):
                for j in range(2):
                    x, y = -0.468 + 0.312 * i, -0.235 + 0.47 * j
                    box((0.3, 0.45, 0.018), (x, y, 0), "metal", bevel=0.004)
                    box((0.282, 0.432, 0.004), (x, y, 0.017), "solar", bevel=0, uv=2.2)
            for y in (-0.33, -0.12, 0.12, 0.33):
                box((1.24, 0.022, 0.022), (0, y, -0.022), "dark", bevel=0)
            for s in (-1, 1):
                box((0.012, 0.95, 0.04), (s * 0.632, 0, -0.012), BLUE, bevel=0.003)
    with at((-0.42, 0.46, 0.05)):
        box((0.3, 0.17, 0.26), (0, 0, 0), ARMOUR, bevel=0.01)
        with at((-0.06, 0.085, 0.05)):
            louvre(0.13, 0.14, 5)
        with at((0.09, 0.087, 0.19)):
            strip(0.06)
        box((0.32, 0.19, 0.02), (0, 0, 0.26), GREY, bevel=0.005)
    for x in (-0.3, -0.24):
        cable((x, 0.4, 0.1), (x + 0.16, 0.0, 0.42), 0.008, 0.05)
    pipe([(0.0, 0.52, 0.07), (0.35, 0.52, 0.07), (0.46, 0.2, 0.07)], 0.014, "dark", 6)


def battery():
    """Racks of storage modules in a steel frame, busbars over them, a transformer in front."""
    deck(0.86)
    if True:
        with at((0, -0.3, 0.05)):
            box((1.08, 0.4, 0.05), (0, 0, 0), STONE, bevel=0.008)
            box((1.0, 0.3, 0.66), (0, -0.01, 0.05), "dark", bevel=0)
            for i in range(5):
                x = -0.4 + 0.2 * i
                for j in range(4):
                    z = 0.075 + 0.158 * j
                    box((0.172, 0.05, 0.138), (x, 0.155, z), ARMOUR if (i * 3 + j) % 7 else GREY, bevel=0.006)
                    box((0.07, 0.02, 0.012), (x - 0.03, 0.186, z + 0.03), "dark", bevel=0)
                    box((0.02, 0.012, 0.012), (x + 0.06, 0.181, z + 0.1), GLOW if (i + j) % 3 else "beacon_ok", bevel=0)
                    for q in range(3):
                        box((0.05, 0.006, 0.005), (x + 0.045, 0.181, z + 0.03 + 0.016 * q), "soot", bevel=0)
            for i in range(6):
                box((0.022, 0.42, 0.74), (-0.5 + 0.2 * i, 0, 0.04), "metal", bevel=0.004)
            box((1.1, 0.44, 0.03), (0, 0, 0.74), BLUE, bevel=0.006)
            for i in range(3):
                with at((-0.34 + 0.34 * i, -0.05, 0.77)):
                    fan(0.1)
            for i, yy in enumerate((0.11, 0.15, 0.19)):                # busbars on insulators
                beam((-0.5, yy, 0.85), (0.5, yy, 0.85), 0.008, "brass", 4)
            for x in (-0.45, 0, 0.45):
                for yy in (0.11, 0.15, 0.19):
                    cyl(0.012, 0.07, (x, yy, 0.77), "marking", seg=8, bevel=0)
    with at((0.12, 0.33, 0.05)):                                       # transformer with cooling ribs
        box((0.4, 0.28, 0.05), (0, 0, 0), STONE, bevel=0.006)
        box((0.26, 0.2, 0.25), (0, 0, 0.05), GREY, bevel=0.01)
        for s in (-1, 1):
            for k in range(6):
                box((0.05, 0.01, 0.2), (s * 0.155, -0.08 + 0.032 * k, 0.07), "metal", bevel=0)
        for x in (-0.08, 0, 0.08):
            lathe([(0.02, 0), (0.026, 0.012), (0.016, 0.02), (0.024, 0.032), (0.015, 0.04), (0.022, 0.052), (0.012, 0.06), (0.012, 0.085)], (x, 0, 0.3), "marking", seg=10)
            cable((x, 0, 0.385), (x, -0.45, 0.85), 0.006, 0.06)
        with at((0, 0.1, 0.12)):
            stencil("HV", 0.09, "hazard", (0, 0.003, 0.04))
    with at((-0.42, 0.36, 0.05), 25):
        box((0.2, 0.14, 0.3), (0, 0, 0), ARMOUR, bevel=0.008)
        with at((0, 0.07, 0.2)):
            strip(0.12)
        with at((0, 0.07, 0.05)):
            louvre(0.13, 0.1, 4)


def pump():
    """Pump house of concrete, its intakes running out from the shore."""
    deck(0.86)
    with at((-0.18, -0.3, 0.05)):
        block(0.86, 0.56, 0.5, k=(0.9, 0.86), c=(0.06, 0.06, 0.14, 0.14), roof=0)
        with at((0, 0.268, 0.24), tilt=4):
            slit(0.5, 0.06, mullions=3)
        with at((-0.16, 0.05, 0.5)):
            cooler()
        with at((0.2, -0.02, 0.5)):
            fan(0.12)
        with at((-0.42, 0, 0.12), 90, tilt=5):
            louvre(0.26, 0.22, 7)
    with at((0.5, -0.28, 0.05)):                                       # settling tank
        prism(rect(0.3, 0.52, 0.08), 0.62, (0, 0, 0), ARMOUR, bevel=0.008)
        for z in (0.12, 0.36, 0.56):
            prism(rect(0.325, 0.545, 0.085), 0.025, (0, 0, z), "dark", bevel=0)
        with at((0.15, 0.05, 0), -90):
            ladder(0.6, 0.08)
        with at((0, 0.262, 0.42)):
            strip(0.14)
        box((0.302, 0.522, 0.06), (0, 0, 0.44), BLUE, bevel=0)
    for x in (-0.02, 0.33):                                            # pumps, and pipes to the water
        box((0.22, 0.3, 0.05), (x, 0.3, 0.05), STONE, bevel=0.006)
        cyl(0.075, 0.2, (x, 0.18, 0.18), GREY, FWD, seg=16)
        for k in range(8):
            a = R(45 * k)
            box((0.006, 0.18, 0.02), (x + 0.08 * math.cos(a), 0.28, 0.17 + 0.08 * math.sin(a)), GREY, (0, -a, 0), bevel=0)
        lathe([(0.05, 0), (0.1, 0.01), (0.1, 0.08), (0.05, 0.1)], (x, 0.39, 0.18), BLUE, FWD, 18)
        pipe([(x, 0.45, 0.16), (x, 0.95, 0.14), (x, 1.5, -0.45)], 0.062, "metal", 14)
        for y in (0.6, 0.86):
            box((0.17, 0.05, 0.12), (x, y, 0.04), STONE, bevel=0.005)
        pipe([(x, 0.18, 0.18), (x, 0.06, 0.18), (x, 0.0, 0.3), (x, -0.1, 0.3)], 0.04, "metal", 10)
    walkway([(-0.34, 0.12), (-0.34, 0.62)], 0.2, 0.13, legs=0.15)
    for k in range(2):
        with at((0.155 + 0.0 * k, 0.62 + 0.24 * k, 0.12)):
            torus(0.045, 0.007, (0, 0, 0.1), "hazard", seg=14)
            beam((0, 0, 0), (0, 0, 0.1), 0.008, "dark", 6)


def mine():
    """Raked steel headframe over the shaft, and a boxed conveyor down to the hopper."""
    deck(0.86)
    top = Vector((0, -0.08, 1.12))
    for s in (-1, 1):
        for a, b, w in (((s * 0.3, 0.34, 0.05), (s * 0.09, 0.0, 1.1), 0.05), ((s * 0.3, -0.62, 0.05), (s * 0.09, -0.14, 1.1), 0.042)):
            beam(a, b, w * 0.8, ARMOUR if w == 0.05 else "dark", 4)
            box((0.13, 0.13, 0.05), (a[0], a[1], 0.05), STONE, bevel=0.006)
        for k in (0.25, 0.5, 0.75):
            p, q = Vector((s * 0.3, 0.34, 0.05)).lerp(Vector((s * 0.09, 0, 1.1)), k), Vector((s * 0.3, -0.62, 0.05)).lerp(Vector((s * 0.09, -0.14, 1.1)), k)
            beam(p, q, 0.014, "metal", 4)
            p2 = Vector((s * 0.3, 0.34, 0.05)).lerp(Vector((s * 0.09, 0, 1.1)), k - 0.22)
            beam(p2, q, 0.01, "metal", 4)
    for k in (0.3, 0.6, 0.9):
        for y0, y1 in ((0.34, 0.0), (-0.62, -0.14)):
            x, y, z = 0.3 + (0.09 - 0.3) * k, y0 + (y1 - y0) * k, 0.05 + 1.05 * k
            beam((-x, y, z), (x, y, z), 0.014, "metal", 4)
    box((0.3, 0.32, 0.03), (0, -0.07, 1.08), "tread", bevel=0.004)
    with at((0, -0.07, 1.11)):
        railing([(-.15, -.16), (.15, -.16), (.15, .16), (-.15, .16), (-.15, -.16)], 0, 0.09, "hazard")
        for s in (-1, 1):
            side([(-.09, 0), (.09, 0), (.03, .16), (-.03, .16)], 0.025, (s * 0.07, 0, 0), BLUE, bevel=0.004)
        cyl(0.125, 0.04, (-0.02, 0, 0.13), "dark", (0, R(90), 0), seg=24, bevel=0.004)                  # sheave
        cyl(0.09, 0.05, (-0.025, 0, 0.13), GREY, (0, R(90), 0), seg=20, bevel=0)
        with at((0.1, -0.1, 0)):
            mast(0.34, 0.007, bars=1)
    beam((0, 0.05, 1.22), (0, 0.05, 0.1), 0.006, "soot", 5)
    beam((0, -0.2, 1.2), (0, -0.52, 0.3), 0.006, "soot", 5)
    prism(rect(0.36, 0.36, 0.09), 0.09, (0, 0.05, 0.04), STONE, bevel=0.008)
    prism(rect(0.24, 0.24, 0.06), 0.004, (0, 0.05, 0.13), "soot", bevel=0)
    with at((0, -0.52, 0.05)):                                         # winder
        block(0.44, 0.24, 0.24, CLAD, 0.95, 0.03, 0)
        with at((0, 0.12, 0.1)):
            slit(0.26, 0.04, GLOW)
    with at((-0.46, 0.2, 0.05), 0):                                     # hopper with ore
        for x in (-0.1, 0.1):
            for y in (-0.12, 0.12):
                beam((x, y, 0), (x, y, 0.2), 0.013, "dark", 4)
        prism(rect(0.12, 0.14), 0.17, (0, 0, 0.14), ARMOUR, rect(0.27, 0.32), bevel=0.006)
        ore_pile(0.12, 0.08, (0, 0, 0.29), 4)
    a, b = Vector((-0.42, 0.14, 0.44)), Vector((-0.07, -0.02, 0.84))
    d = b - a
    with at(a, math.degrees(math.atan2(d.y, d.x)), lean=-math.degrees(math.atan2(d.z, math.hypot(d.x, d.y)))):
        box((d.length, 0.11, 0.09), (d.length / 2, 0, -0.045), "corrugated", bevel=0.004)
        box((d.length, 0.13, 0.012), (d.length / 2, 0, 0.045), GREY, bevel=0)
    ore_pile(0.17, 0.13, (0.42, -0.02, 0.05), 5)
    with at((0.46, 0.36, 0.05), -35):
        box((0.2, 0.14, 0.22), (0, 0, 0), GREY, bevel=0.008)
        with at((0, 0.07, 0.15)):
            strip(0.12)


def steelworks():
    """Furnace in its scaffold, gas mains, a casting hall with a glowing seam, square stacks."""
    deck(2.3, "05")
    with at((1.02, -0.3, 0.05)):                                       # casting hall
        taper(1.25, 2.2, 0.5, (0, 0, 0), STONE, (0.97, 0.98), c=0.06, bevel=0.014)
        taper(1.14, 2.08, 0.42, (0, 0, 0.5), CLAD, (0.96, 0.98), c=0.04)
        for s in (-1, 1):                                              # roof split by a glowing slot
            poly([(s * 0.57, 0), (s * 0.57, 0.05), (s * 0.13, 0.26), (s * 0.13, 0)][::s], 2.12, (0, 0, 0.92), "corrugated", bevel=0.006)
        box((0.26, 1.96, 0.13), (0, 0, 0.94), "soot", bevel=0)
        box((0.22, 1.9, 0.02), (0, 0, 1.07), "furnace", bevel=0)
        for y in (-0.8, -0.4, 0.0, 0.4, 0.8):
            box((0.34, 0.05, 0.06), (0, y, 1.15), "dark", bevel=0.005)
        box((0.4, 2.0, 0.03), (0, 0, 1.24), BLUE, bevel=0.005)
        for i, y in enumerate((-0.86, -0.43, 0.0, 0.43, 0.86)):
            with at((0.6, y, 0), -90):
                blade(0.92, 0.14, 0.07, lean=0.3)
            if i < 4:
                with at((0.61, y + 0.215, 0.14), -90):
                    slit(0.24, 0.1, "furnace" if i % 2 else GLASS, mullions=2)
                with at((0.565, y + 0.215, 0.6), -90):
                    louvre(0.24, 0.2, 7)
        with at((0, 1.1, 0)):
            shutter(0.52, 0.5, number="5")
            box((0.3, 0.02, 0.1), (0, 0.02, 0), "furnace", bevel=0)
        with at((0.35, 0.94, 0.55)):
            strip(0.28, True)
    f = (-0.5, 0.05)                                                    # furnace
    with at((*f, 0.05)):
        prism(rect(1.15, 1.15, 0.22), 0.22, (0, 0, 0), STONE, rect(1.08, 1.08, 0.2), bevel=0.014)
        plan = lambda r: [(r * math.cos(R(45 * k + 22.5)), r * math.sin(R(45 * k + 22.5))) for k in range(8)]
        for z, h, r0, r1, m in ((0.22, 0.32, 0.44, 0.47, GREY), (0.54, 0.6, 0.47, 0.32, "worn"), (1.14, 0.24, 0.32, 0.32, GREY), (1.38, 0.16, 0.36, 0.2, "dark")):
            prism(plan(r0), h, (0, 0, z), m, plan(r1), bevel=0.01)
        for z, r in ((0.54, 0.5), (0.84, 0.42), (1.14, 0.35)):
            prism(plan(r), 0.035, (0, 0, z), "metal", bevel=0.004)
        for k in range(8):                                              # tuyeres off a ring main
            a = R(45 * k + 22.5)
            pipe([(0.6 * math.cos(a), 0.6 * math.sin(a), 0.62), (0.6 * math.cos(a), 0.6 * math.sin(a), 0.42), (0.43 * math.cos(a), 0.43 * math.sin(a), 0.36)], 0.024, "metal", 8)
            b = R(45 * k + 67.5)
            beam((0.6 * math.cos(a), 0.6 * math.sin(a), 0.62), (0.6 * math.cos(b), 0.6 * math.sin(b), 0.62), 0.04, "metal", 10)
            with at((0.45 * math.cos(R(45 * k)), 0.45 * math.sin(R(45 * k)), 0.3), 45 * k - 90):
                box((0.16, 0.02, 0.09), (0, -0.02, 0), "furnace", bevel=0)
        for x in (-0.52, 0.52):                                         # scaffold
            for y in (-0.52, 0.52):
                beam((x, y, 0), (x, y, 1.36), 0.022, "dark", 4)
        for z in (0.78, 1.3):
            walkway([(-0.52, -0.52), (0.52, -0.52), (0.52, 0.52), (-0.52, 0.52), (-0.52, -0.52)], z, 0.12, "dark", "hazard", sides=(-1,))
        for s in (-1, 1):
            beam((-0.52, s * 0.52, 0.2), (0.52, s * 0.52, 0.78), 0.01, "dark", 4)
            beam((s * 0.52, -0.52, 0.78), (s * 0.52, 0.52, 0.2), 0.01, "dark", 4)
        with at((0.3, 0.56, 0)):
            ladder(1.3, cage=True)
        prism(plan(0.18), 0.04, (0, 0, 1.53), "furnace", bevel=0)
        pipe([(0.0, 0, 1.5), (0.0, 0, 1.78), (-0.35, -0.6, 1.78), (-0.35, -0.95, 1.3), (-0.35, -0.95, 0.5)], 0.075, "worn", 14)
    for i, (x, y, h) in enumerate(((-1.42, -0.72, 2.25), (-1.12, -1.2, 1.95))):       # square stacks
        with at((x, y, 0.05)):
            taper(0.36, 0.36, 0.4, (0, 0, 0), STONE, 0.86, c=0.05)
            taper(0.28, 0.28, h, (0, 0, 0.0), STONE, 0.72, c=0.04)
            for z in (0.8, 0.9):
                k = 0.28 * (1 - 0.28 * z) + 0.012
                prism(rect(k, k, 0.04), h * 0.05, (0, 0, h * z), BLUE, bevel=0)
            prism(rect(0.24, 0.24, 0.04), 0.05, (0, 0, h), "dark", bevel=0.006)
            prism(rect(0.17, 0.17, 0.03), 0.006, (0, 0, h + 0.05), "soot", bevel=0)
            ball(0.018, (0.1, 0.1, h + 0.06), "beacon", 8)
            with at((0, 0.135, 0.1), tilt=1.0):
                ladder(h - 0.2, 0.08, cage=True)
    with at((-0.85, -0.93, 0.05)):                                       # gas cleaner
        prism(rect(0.36, 0.36, 0.1), 0.7, (0, 0, 0.12), GREY, bevel=0.01)
        for z in (0.2, 0.45, 0.7):
            prism(rect(0.38, 0.38, 0.105), 0.025, (0, 0, z), "metal", bevel=0)
    a, b = Vector((-1.6, 0.98, 0.2)), Vector((-0.62, 0.22, 1.5))             # skip hoist
    d = b - a
    with at(a, math.degrees(math.atan2(d.y, d.x)), lean=-math.degrees(math.atan2(d.z, math.hypot(d.x, d.y)))):
        lattice((0, 0, 0), (d.length, 0, 0), 0.17, "dark", 9, 0.013)
        box((0.24, 0.16, 0.13), (d.length * 0.45, 0, 0.06), BLUE, bevel=0.008)
    prism(rect(0.3, 0.3), 0.2, (-1.6, 0.98, 0.06), ARMOUR, rect(0.42, 0.42), bevel=0.008)
    ore_pile(0.2, 0.12, (-1.6, 0.98, 0.24), 3); ore_pile(0.26, 0.2, (-1.15, 1.3, 0.05), 4)
    gantry((0.02, 0.35), (0.45, 0.35), 0.72)
    for i in range(3):                                                  # billets
        for j in range(3 - i):
            box((0.075, 0.7, 0.07), (0.05 + 0.09 * j + 0.045 * i, 1.35, 0.05 + 0.074 * i), "dark" if i else "worn", bevel=0.005)
    with at((0.55, 1.5, 0.05), 20):
        cooler(0.3, 0.2, 0.2, ARMOUR)


def relay_mast(h, s):
    """Tapered blade of a mast, a light strip up its front, claws round the lens."""
    k = 0.1 * s
    if h > k + 0.06:
        prism(rect(0.17 * s, 0.17 * s, 0.03 * s), 0.05 * s, (0, 0, -h - 0.01), "dark", bevel=0.006)
        n = h - k
        side([(-.052 * s, 0), (.052 * s, 0), (.026 * s, n), (-.026 * s, n)], 0.05 * s, (0, 0, -h), ARMOUR, bevel=0.005)
        side([(-.06 * s, 0), (.06 * s, 0), (.04 * s, n * .55), (-.04 * s, n * .55)], 0.062 * s, (0, 0, -h), GREY, bevel=0.005)
        box((0.064 * s, 0.085 * s, 0.05 * s), (0, 0, -h + n * .56), BLUE, bevel=0.004)
        box((0.012 * s, 0.1 * s, n * .3), (0, 0, -h + n * .14), GLOW, bevel=0)
        for q in (-1, 1):
            pipe([(q * 0.036 * s, -0.01, -h), (q * 0.03 * s, -0.01, -k)], 0.006 * s, "metal", 6)
    prism(rect(0.11 * s, 0.11 * s, 0.025 * s), 0.035 * s, (0, 0, -k - 0.02 * s), "dark", bevel=0.005)
    ball(0.055 * s, (0, 0, 0), "relay", 16)
    for j in range(4):
        with at((0, 0, -k), 90 * j + 45):
            side([(.05 * s, 0), (.072 * s, 0), (.095 * s, .11 * s), (.06 * s, .22 * s), (.052 * s, .21 * s), (.074 * s, .11 * s)], 0.018 * s, (0, 0, 0), ARMOUR, bevel=0.002)


def relay():
    """Three-legged mast; its lens is at z = 1.92."""
    cyl(0.5, 0.36, (0, 0, -0.3), STONE, (0, 0, R(30)), seg=6, bevel=0.015)
    for k in range(3):
        with at((0, 0, 0.06), 120 * k + 30):
            side([(.2, 0), (.37, 0), (.15, .72), (.075, 1.66), (.03, 1.66), (.06, .72)], 0.075, (0, 0, 0), STONE, bevel=0.01)
            side([(.355, .08), (.38, .08), (.165, .74), (.15, .7)], 0.045, (0, 0, 0), BLUE, bevel=0)
            box((0.13, 0.2, 0.05), (0, 0.29, -0.005), "dark", bevel=0.006)
            with at((0, 0.115, 0.85), tilt=5):
                strip(0.5, True, w=0.012)
    cyl(0.05, 1.6, (0, 0, 0.06), "dark", seg=8)
    for z in (0.35, 0.7, 1.05, 1.4):
        prism([(0.17 * (1.35 - z * 0.6) * math.cos(R(120 * k)), 0.17 * (1.35 - z * 0.6) * math.sin(R(120 * k))) for k in range(3)], 0.02, (0, 0, z), "metal", bevel=0)
    with at((0, 0, 0.06), 90):
        with at((0, 0.22, 0)):
            box((0.18, 0.14, 0.24), (0, 0, 0), ARMOUR, bevel=0.008)
            with at((0, 0.07, 0.06)):
                louvre(0.12, 0.12, 5)
    prism(rect(0.24, 0.24, 0.07), 0.05, (0, 0, 1.7), GREY, bevel=0.008)
    with at((0.1, -0.02, 1.4), -70):
        aerial(0.09)
    ball(0.085, (0, 0, 1.92), "relay", 18)
    for k in range(4):
        with at((0, 0, 1.75), 90 * k + 45):
            side([(.08, 0), (.115, 0), (.145, .18), (.09, .36), (.08, .34), (.118, .18)], 0.022, (0, 0, 0), ARMOUR, bevel=0.003)
    with at((0.0, 0.0, 1.98)):
        beam((0, 0, 0.0), (0, 0, 0.3), 0.007, "metal", 5)


def barracks():
    """Two bunkhouse modules, the upper pushed out over the door."""
    deck(0.86)
    with at((0, -0.27, 0.05)):
        taper(1.12, 0.62, 0.32, (0, 0, 0), STONE, (0.95, 0.93), c=(0.05, 0.05, 0.12, 0.12), bevel=0.012)
        side([(-.3, 0), (.32, 0), (.44, .08), (.44, .25), (.36, .31), (-.24, .31), (-.3, .22)], 0.94, (0, 0, 0.32), CLAD, bevel=0.01)
        for s in (-1, 1):
            side([(-.31, 0), (.33, 0), (.455, .08), (.455, .26), (.37, .325), (-.25, .325), (-.31, .22)], 0.045, (s * 0.47, 0, 0.32), ARMOUR, bevel=0.006)
        with at((0, 0.44, 0.44)):
            slit(0.82, 0.06, mullions=7)
        with at((0, 0.445, 0.405)):
            strip(0.8, w=0.01)
        with at((0, 0.292, 0)):
            box((0.32, 0.1, 0.29), (0, 0.03, 0), "dark", bevel=0.008)
            with at((0, 0.082, 0)):
                shutter(0.17, 0.22, GREY, n=2)
        for s in (-1, 1):
            with at((s * 0.36, 0.3, 0.13), tilt=3):
                slit(0.2, 0.045)
            with at((s * 0.21, 0.31, 0.0)):
                blade(0.33, 0.1, 0.045, lean=0.9)
        with at((0, 0.03, 0.63)):
            box((0.3, 0.42, 0.004), (0.22, 0, 0), BLUE, bevel=0)
            with at((-0.22, 0, 0)):
                cooler(0.24, 0.17, 0.12)
            with at((-0.02, 0.05, 0)):
                fan(0.07)
            with at((0.38, -0.14, 0)):
                mast(0.5, 0.009, bars=2)
        with at((-0.56, 0, 0.08), 90, tilt=3):
            riser(0.4, 3, 0.016, 0.04)
        with at((0.55, 0.0, 0.08), -90, tilt=3):
            louvre(0.24, 0.16, 5)
    for x, y, t in ((-0.5, 0.36, 28), (-0.29, 0.5, 12), (0.5, 0.36, -28), (0.29, 0.5, -12)):
        tee(x, y, t)
    stencil("07", 0.16, loc=(0, 0.42, 0.05), rot=(0, 0, R(180)))


def factory():
    """Heavy assembly hall, one great door under a cantilevered front."""
    deck(2.3, "09")
    with at((0, -0.62, 0.05)):
        taper(2.9, 1.7, 0.46, (0, 0, 0), STONE, (0.98, 0.97), c=(0.06, 0.06, 0.24, 0.24), bevel=0.016)
        taper(2.74, 1.56, 0.42, (0, 0, 0.46), CLAD, (0.98, 0.96), c=(0.04, 0.04, 0.2, 0.2))
        side([(.45, 0), (.9, 0), (1.16, .16), (1.16, .32), (1.02, .4), (.45, .4)], 2.5, (0, 0, 0.66), STONE, bevel=0.016)      # front beam
        side([(.99, .335), (1.17, .27), (1.17, .33), (1.03, .413), (.8, .413), (.8, .405)], 2.4, (0, 0, 0.66), BLUE, bevel=0)
        with at((0, 1.16, 0.84)):
            for s in (-1, 1):
                with at((s * 0.84, 0, 0)):
                    slit(0.6, 0.08, mullions=4)
            box((0.72, 0.02, 0.15), (0, 0.004, -0.015), GREY, bevel=0.003)
            stencil("FAB 9", 0.12, GLOW, (0, 0.016, 0.055))
        for i in range(3):                                              # angled roof lights
            with at((0, 0.22 - 0.4 * i, 0.88)):
                side([(-.17, 0), (.17, 0), (.17, .06), (-.05, .24), (-.17, .24)], 2.2, (0, 0, 0), "corrugated", bevel=0.008)
                for k in range(6):
                    with at((-0.9 + 0.36 * k, 0.06, 0.15), tilt=39):
                        box((0.28, 0.012, 0.15), (0, 0, -0.07), "dark", bevel=0)
                        box((0.25, 0.018, 0.12), (0, 0, -0.055), GLASS, bevel=0)
        for s in (-1, 1):
            for y in (-0.6, -0.2, 0.2, 0.6):
                with at((s * 1.42, y, 0), -90 * s):
                    blade(0.86, 0.17, 0.08)
            for y in (-0.4, 0.0, 0.4):
                with at((s * 1.36, y, 0.56), -90 * s):
                    louvre(0.24, 0.2, 7)
                with at((s * 1.437, y, 0.16), -90 * s, tilt=1.5):
                    slit(0.24, 0.05)
        with at((0, 0.87, 0)):
            shutter(1.5, 0.6, n=9, lamp=None)
            for s in (-1, 1):
                box((0.62, 0.012, 0.02), (s * 0.38, 0.108, 0.62), "light", bevel=0)
                box((0.05, 0.05, 0.6), (s * 0.375, 0.012, 0), "dark", bevel=0.005)
                with at((s * 0.83, 0.03, 0.06)):
                    strip(0.48, True)
            box((1.5, 0.05, 0.07), (0, 0.006, 0), "hazard", bevel=0.004)
        for x in (-1.12, 1.12):
            with at((x, 0.84, 0)):
                blade(0.72, 0.34, 0.12, lean=0.95)
        with at((1.12, -0.05, 0.9)):
            for i in range(2):
                with at((-0.0, -0.3 * i, 0)):
                    taper(0.18, 0.18, 0.62, (0, 0, 0), "dark", 0.8, c=0.03)
                    prism(rect(0.17, 0.17, 0.03), 0.04, (0, 0, 0.6), "metal", bevel=0.004)
                    prism(rect(0.11, 0.11, 0.02), 0.004, (0, 0, 0.64), "soot", bevel=0)
        with at((-1.1, -0.35, 0.88)):
            roofscape(0.32, 1.0, 21, 3)
    for x in (-0.3, 0.3):                                              # lanes
        box((0.02, 1.0, 0.004), (x / 0.3 * 0.72, 0.92, 0.048), "hazard", bevel=0)
        for k in range(4):
            poly([(-.12, 0), (0, .09), (.12, 0), (.12, .05), (0, .14), (-.12, .05)][::-1], 0.004, (x, 0.5 + 0.22 * k, 0.05), "marking", (R(-90), 0, 0), bevel=0)
    with at((-1.5, 0.72, 0.05)):                                       # slewing crane
        prism(rect(0.24, 0.24, 0.05), 0.1, (0, 0, 0), STONE, bevel=0.008)
        side([(-.05, 0), (.05, 0), (.04, 1.0), (-.04, 1.0)], 0.1, (0, 0, 0.08), ARMOUR, bevel=0.008)
        with at((0, 0, 1.08), -65):
            box((0.16, 0.16, 0.09), (0, 0, 0), "dark", bevel=0.008)
            side([(-.28, .02), (.8, .05), (.8, .09), (.0, .15), (-.28, .14)], 0.075, (0, 0, 0.03), BLUE, bevel=0.006)
            box((0.13, 0.14, 0.13), (0, -0.24, 0.02), STONE, bevel=0.006)
            beam((0, 0.74, 0.08), (0, 0.74, -0.35), 0.005, "soot", 4)
            box((0.05, 0.03, 0.05), (0, 0.74, -0.4), "hazard", bevel=0.004)
    with at((1.52, 0.62, 0.05), -28):
        container((0, 0, 0), BLUE); container((0.0, -0.02, 0.36), GREY, 0.08)
    drum(1.1, 1.1, mat="worn"); drum(1.23, 1.03, mat=GREY); ammo_box(0.98, 1.24, 0.05, 0.2, 30, ARMOUR, BLUE)
    with at((-0.6, -1.5, 0.12), 180):
        riser(0.7, 5, 0.03, 0.09)


def aircraft_factory():
    """Hangar of folded plates, open to its pad, and a control tower."""
    deck(2.3, "12")
    c = (-0.35, -0.65)
    outer, inner = [(1.12, 0), (1.12, .3), (.78, .92), (-.78, .92), (-1.12, .3), (-1.12, 0)], [(-1.03, 0), (-1.03, .27), (-.73, .82), (.73, .82), (1.03, .27), (1.03, 0)]
    with at((*c, 0.05)):
        for y in (-0.95, -0.43, 0.09, 0.61, 0.97):                     # portal frames
            grow = 1.0 if y < 0.9 else 1.05
            poly([(x * grow, z * grow) for x, z in outer] + inner, 0.1, (0, y, 0), STONE if y < 0.9 else ARMOUR, bevel=0.01)
        poly([(x * .965, z * .97) for x, z in outer] + inner, 1.92, (0, 0.0, 0), "corrugated", bevel=0)
        poly([(x * .96, z * .96) for x, z in outer], 0.06, (0, -0.93, 0), CLAD, bevel=0)
        for s in (-1, 1):
            for y in (-0.69, -0.17, 0.35):
                m = math.degrees(math.atan2(.34, .62))
                with at((s * 0.93, y, 0.6), -90 * s, tilt=m):
                    box((0.36, 0.02, 0.3), (0, 0, -0.12), GREY, bevel=0.004)
                    slit(0.3, 0.09, mullions=2)
                with at((s * 1.09, y, 0.06), -90 * s):
                    louvre(0.3, 0.17, 5)
        box((2.0, 1.86, 0.012), (0, 0.02, 0.0), "tread", bevel=0)
        for y in (-0.5, 0.0, 0.5):
            box((0.7, 0.05, 0.02), (0, y, 0.795), "light", bevel=0)
        with at((0, 1.03, 0.89)):
            box((0.62, 0.02, 0.13), (0, 0, 0), GREY, bevel=0.003)
            stencil("AIR 12", 0.1, GLOW, (0, 0.012, 0.06))
        for s in (-1, 1):
            with at((s * 1.12, 1.03, 0.04)):
                strip(0.24, True)
            with at((s * 0.5, -0.3, 0)):                                   # benches and a half-built airframe
                box((0.18, 0.6, 0.12), (s * 0.28, 0, 0), GREY, bevel=0.006)
                box((0.06, 0.3, 0.05), (s * 0.28, 0.05, 0.12), "worn", bevel=0)
        facet([(-0.75, [(.02, .2), (.03, .26), (.02, .3)]), (-0.2, [(.05, .14), (.09, .24), (.04, .33)]), (0.2, [(.09, .1), (.14, .22), (.08, .33)]), (0.5, [(.03, .12), (.06, .18), (.03, .22)])], "metal", 0)
        with at((0, 0, 0.92)):
            with at((0.42, -0.5, 0)):
                cooler(0.3, 0.2, 0.14)
            with at((-0.3, -0.45, 0)):
                fan(0.13)
            with at((-0.3, 0.0, 0)):
                fan(0.13)
            box((1.52, 0.3, 0.006), (0, 0.32, 0.002), BLUE, bevel=0)
            trunk([(0.42, 0.45, 0.06), (0.42, -0.25, 0.06)], 0.12, 0.1)
    landing(-0.35, 1.18, 0.6)
    with at((1.32, -0.2, 0.05)):                                        # control tower
        taper(0.62, 0.62, 0.3, (0, 0, 0), STONE, 0.9, c=0.08)
        taper(0.42, 0.42, 1.25, (0, 0, 0), STONE, (0.72, 0.8), c=0.06, bevel=0.012)
        with at((0, 0.2, 0.42), tilt=2):
            strip(0.6, True)
        with at((-0.2, 0, 0.3), 90, tilt=2.5):
            ladder(0.9, cage=True)
        prism(rect(0.4, 0.4, 0.08), 0.12, (0, 0, 1.2), "dark", rect(0.6, 0.6, 0.14), bevel=0.008)
        prism(rect(0.56, 0.56, 0.13), 0.15, (0, 0, 1.32), GLASS, rect(0.64, 0.64, 0.15), bevel=0)
        for x, y in rect(0.6, 0.6, 0.14):
            beam((x * .97, y * .97, 1.31), (x * 1.08, y * 1.08, 1.48), 0.012, "dark", 4)
        prism(rect(0.7, 0.7, 0.16), 0.07, (0, 0, 1.47), ARMOUR, rect(0.6, 0.6, 0.14), bevel=0.008)
        prism(rect(0.704, 0.704, 0.16), 0.02, (0, 0, 1.475), BLUE, bevel=0)
        with at((0.1, 0.02, 1.54)):
            aerial(0.12)
        with at((-0.14, -0.1, 1.54)):
            mast(0.55, 0.01, bars=3)
    for i, y in enumerate((0.5, 0.9)):                                   # fuel
        with at((1.42, y, 0.05), 90):
            for x in (-0.18, 0.18):
                box((0.06, 0.26, 0.1), (x, 0, 0), STONE, bevel=0.005)
            cyl(0.13, 0.56, (-0.28, 0, 0.2), (ARMOUR, GREY)[i], (0, R(90), 0), seg=16, bevel=0.03)
            for x in (-0.14, 0.14):
                cyl(0.134, 0.02, (x, 0, 0.2), "metal", (0, R(90), 0), seg=16, bevel=0)
    pipe([(1.42, 0.5, 0.33), (1.42, 0.5, 0.42), (1.42, 0.9, 0.42), (1.42, 0.9, 0.33)], 0.02, BLUE, 8)
    ammo_box(0.72, 0.75, 0.05, 0.2, 15); ammo_box(0.75, 0.95, 0.05, 0.18, -10, ARMOUR, BLUE)


def slip(rail, pier, post, bollard):
    """The slipway and piers out over the water, shared by both shipyards."""
    side([(-.55, .05), (-.55, .13), (1.75, .07), (3.5, -.62), (3.5, -.9), (1.75, -.3)], 0.98, (0, 0, 0), "concrete", bevel=0)
    for s in (-1, 1):
        for a, b in (((-.5, .14), (1.75, .085)), ((1.75, .085), (3.45, -.59))):
            beam((s * 0.27, a[0], a[1]), (s * 0.27, b[0], b[1]), 0.022, rail, 6)
        box((0.3, 1.7, 0.05), (s * 0.78, 2.55, 0.02), pier, bevel=0.01)
        for y in (1.72, 3.38):
            box((0.32, 0.05, 0.07), (s * 0.78, y, 0.01), "dark", bevel=0.004)
        for y in (1.9, 2.4, 2.9, 3.3):
            for x in (0.66, 0.9):
                cyl(0.03, 0.9, (s * x, y, -0.84), post, seg=12, bevel=0)
            beam((s * 0.66, y, -0.02), (s * 0.9, y, -0.35), 0.012, post, 5)
        for y in (2.1, 2.7, 3.25):
            cyl(0.024, 0.06, (s * 0.67, y, 0.07), bollard, seg=12, r2=0.03, bevel=0)
            torus(0.045, 0.016, (s * 0.61, y, 0.0), "rubber", (0, R(90), 0), seg=12)


def shipyard():
    deck(2.3, "15")
    slip("metal", STONE, "dark", "hazard")
    with at((0, -1.2, 0.05)):
        taper(2.5, 0.95, 0.4, (0, 0, 0), STONE, (0.97, 0.95), c=(0.05, 0.05, 0.3, 0.3), bevel=0.014)
        side([(-.42, 0), (.44, 0), (.56, .1), (.56, .3), (.2, .52), (-.42, .4)], 2.2, (0, 0, 0.4), CLAD, bevel=0.012)
        for x in (-1.12, 1.12):
            side([(-.43, 0), (.45, 0), (.575, .1), (.575, .31), (.21, .535), (-.43, .41)], 0.07, (x, 0, 0.4), ARMOUR, bevel=0.006)
        for s in (-1, 1):
            with at((s * 0.75, 0.56, 0.56)):
                slit(0.56, 0.08, mullions=4)
                with at((0, 0, -0.045)):
                    strip(0.56)
            with at((s * 0.9, 0.46, 0.13), tilt=3):
                slit(0.3, 0.05)
            with at((s * 0.6, 0.44, 0)):
                blade(0.42, 0.18, 0.09, lean=0.9)
        with at((0, 0.455, 0)):
            shutter(0.8, 0.52, n=9, number="15")
        side([(.0, .455), (.2, .535), (.56, .315), (.56, .3), (.2, .52), (0, .45)], 0.9, (0, 0, 0.4), BLUE, bevel=0)
        with at((0.62, -0.1, 0.84)):
            cooler(0.3, 0.2, 0.15)
        with at((-0.7, -0.1, 0.83)):
            mast(0.7, 0.012)
    for s in (-1, 1):                                                 # portal crane over the slip
        x = s * 1.0
        for y in (0.12, 0.88):
            beam((x, y, 0.1), (x * 0.96, 0.5 + (y - 0.5) * 0.35, 1.42), 0.045, ARMOUR, 4)
            box((0.12, 0.2, 0.08), (x, y, 0.06), "dark", bevel=0.01)
            for q in (-0.05, 0.05):
                cyl(0.035, 0.05, (x - 0.025, y + q, 0.085), "metal", (0, R(90), 0), seg=10, bevel=0)
        beam((x, 0.25, 0.55), (x, 0.75, 0.55), 0.026, "dark", 4)
        beam((x, 0.18, 0.3), (x, 0.7, 0.85), 0.014, "dark", 4)
        beam((x, -0.6, 0.075), (x, 1.5, 0.075), 0.02, "metal", 4)
    for y in (0.4, 0.6):
        box((2.3, 0.05, 0.13), (0, y, 1.4), BLUE, bevel=0.008)
        for i in range(14):
            box((0.012, 0.056, 0.1), (-1.0 + 0.154 * i, y, 1.415), BLUE, bevel=0)
    with at((0.28, 0.5, 1.53)):
        box((0.26, 0.3, 0.13), (0, 0, 0), GREY, bevel=0.01)
        with at((0, 0.15, 0.05)):
            slit(0.16, 0.05)
        for q in (-0.04, 0.04):
            beam((q, 0, 0), (q, 0, -0.62), 0.004, "soot", 4)
        box((0.12, 0.05, 0.05), (0, 0, -0.67), "hazard", bevel=0.006)
    stencil("40T", 0.09, loc=(-0.45, 0.627, 1.465))
    facet([(-.55, [(.12, .24), (.2, .34), (.22, .46)]), (-.1, [(.1, .21), (.2, .33), (.24, .47)]), (.45, [(.07, .21), (.15, .33), (.2, .48)]), (.92, [(.02, .25), (.06, .36), (.09, .5)]), (1.12, [(.004, .36), (.006, .42), (.008, .52)])], "worn", 0.004)
    for y in (-0.3, 0.1, 0.5):
        box((0.56, 0.06, 0.14), (0, y, 0.1), "dark", bevel=0.005)
        for s in (-1, 1):
            beam((s * 0.36, y, 0.08), (s * 0.22, y, 0.4), 0.014, "metal", 5)
    with at((1.55, 0.3, 0.05)):
        container((0, 0, 0), GREY, 0.05); container((0, 0, 0.36), ARMOUR, -0.04)
    with at((-1.55, 0.35, 0.05)):
        block(0.42, 0.7, 0.34, ARMOUR, 0.96, 0.04, 2, 4)
        with at((0.2, 0, 0.18), -90):
            strip(0.4)
    for s in (-1, 1):
        with at((s * 0.88, 3.3, 0.07)):
            mast(0.42, 0.012, bars=0)


def depot():
    """Stacked containers and shelves of rounds under a loading arm."""
    deck(0.86)
    with at((-0.36, -0.26, 0.05), 90):
        container((0, 0, 0), ARMOUR); container((0.0, 0.03, 0.36), BLUE, 0.05)
        stencil("AMMO", 0.13, "marking", (0, 0.45, 0.2))
    with at((0.38, -0.34, 0.05)):                                       # open rack
        for x in (-0.24, 0.0, 0.24):
            for y in (-0.13, 0.13):
                box((0.022, 0.022, 0.6), (x, y, 0), "dark", bevel=0)
        for z in (0.03, 0.22, 0.41):
            box((0.52, 0.3, 0.014), (0, 0, z), "tread", bevel=0)
        for i in range(5):
            for z in (0.045, 0.235):
                cyl(0.032, 0.24, (-0.19 + 0.095 * i, -0.12, z + 0.032), ("brass", "metal")[z > 0.1], FWD, seg=10, bevel=0)
                lathe([(0.032, 0), (0.022, 0.05), (0, 0.09)], (-0.19 + 0.095 * i, 0.12, z + 0.032), GREY, FWD, 10)
        ammo_box(-0.12, 0, 0.425, 0.2); ammo_box(0.12, 0, 0.425, 0.2, 4, ARMOUR, BLUE)
        box((0.58, 0.38, 0.025), (0, 0.02, 0.6), GREY, bevel=0.005)
        with at((0, 0.21, 0.605)):
            strip(0.4)
    with at((-0.3, 0.3, 0.05)):                                          # arm
        prism(rect(0.26, 0.26, 0.06), 0.1, (0, 0, 0), STONE, bevel=0.008)
        cyl(0.09, 0.08, (0, 0, 0.1), "dark", seg=16)
        with at((0, 0, 0.18), -50):
            side([(-.06, 0), (.06, 0), (.03, .5), (-.05, .5)], 0.09, (0, 0, 0), ARMOUR, bevel=0.008)
            side([(-.09, .46), (.0, .42), (.5, .5), (.5, .54), (-.02, .56), (-.09, .54)], 0.06, (0, 0, 0), BLUE, bevel=0.006)
            beam((0.0, 0.07, 0.15), (0.0, 0.2, 0.46), 0.016, "metal", 8)
            beam((0, 0.48, 0.5), (0, 0.48, 0.22), 0.004, "soot", 4)
            ammo_box(0, 0.48, 0.13, 0.17)
    for x, y, m in ((0.36, 0.2, BLUE), (0.5, 0.14, "worn"), (0.46, 0.3, GREY)):
        drum(x, y, mat=m)
    ammo_box(0.16, 0.46, 0.05, 0.18, 12); ammo_box(0.16, 0.46, 0.14, 0.16, 30, ARMOUR, BLUE)


def academy():
    """Research blocks: a slab set across another, a phased array, plant everywhere."""
    deck(2.3, "18")
    with at((-0.35, -0.5, 0.05)):
        taper(2.0, 1.5, 0.52, (0, 0, 0), STONE, (0.96, 0.95), c=(0.12, 0.12, 0.3, 0.3), bevel=0.018)
        for s in (-1, 1):
            for y in (-0.38, 0.0, 0.38):
                with at((s * 0.985, y, 0.18), -90 * s, tilt=2):
                    slit(0.28, 0.06, mullions=2)
        with at((0, 0.745, 0)):
            shutter(0.34, 0.34, GREY, n=3)
            for s in (-1, 1):
                with at((s * 0.6, -0.01, 0.2), tilt=4):
                    slit(0.5, 0.07, mullions=4)
                with at((s * 0.26, -0.03, 0)):
                    blade(0.5, 0.2, 0.08, lean=0.9)
        with at((0.1, -0.05, 0.52), 12):                                  # upper slab, turned and overhanging
            taper(1.1, 1.95, 0.5, (0, 0, 0), CLAD, (1.0, 1.0), c=0.05, bevel=0.012)
            for s in (-1, 1):
                box((0.08, 1.97, 0.52), (s * 0.53, 0, -0.01), STONE, bevel=0.012)
                with at((s * 0.572, 0, 0.27), -90 * s):
                    slit(1.6, 0.09, mullions=13)
                    with at((0, 0.0, -0.06)):
                        strip(1.6, w=0.01)
            with at((0, 0.977, 0)):
                box((0.9, 0.02, 0.42), (0, 0, 0.04), GREY, bevel=0.004)
                for i in range(6):
                    with at((-0.36 + 0.144 * i, 0.012, 0.08)):
                        strip(0.34 - 0.05 * (i % 3), True, GLOW if i != 3 else "light", 0.012)
            box((0.9, 0.42, 0.008), (0, 0.72, 0.5), BLUE, bevel=0)
            with at((0, 0, 0.5)):
                parapet(1.1, 1.95)
                with at((0, 0.5, 0)):                                     # phased array
                    for s in (-1, 1):
                        side([(-.1, 0), (.12, 0), (.02, .3), (-.06, .3)], 0.05, (s * 0.24, -0.04, 0), "dark", bevel=0.005)
                    with at((0, 0.03, 0.16), tilt=26):
                        box((0.84, 0.07, 0.56), (0, 0, 0), ARMOUR, bevel=0.012)
                        for i in range(7):
                            for j in range(4):
                                box((0.095, 0.014, 0.105), (-0.33 + 0.11 * i, 0.038, 0.05 + 0.12 * j), GREY, bevel=0)
                        with at((0, 0.037, 0.03)):
                            strip(0.7, w=0.01)
                with at((0, -0.45, 0)):
                    roofscape(0.8, 0.8, 7, 6)
                with at((-0.36, 0.05, 0)):
                    mast(0.95, 0.014)
                with at((-0.24, 0.02, 0)):
                    mast(0.6, 0.01, bars=2, tip=None)
        with at((-0.78, 0.35, 0.52)):
            roofscape(0.3, 0.5, 3, 2)
        with at((0.3, -0.74, 0.05), 180):
            riser(0.75, 5, 0.03, 0.09)
    with at((1.32, -0.62, 0.05)):                                       # test cell: a coil in a cage
        prism(rect(0.72, 0.86, 0.16), 0.16, (0, 0, 0), STONE, bevel=0.012)
        for z in range(6):
            prism([(0.2 * math.cos(R(45 * k + 22)), 0.2 * math.sin(R(45 * k + 22))) for k in range(8)], 0.045, (0, 0, 0.2 + 0.09 * z), "dark" if z % 2 else "metal", bevel=0.006)
        prism(rect(0.16, 0.16, 0.04), 0.56, (0, 0, 0.18), GLOW, bevel=0)
        for sx in (-1, 1):
            for sy in (-1, 1):
                side([(-.03, 0), (.05, 0), (.0, .74), (-.03, .74)], 0.05, (sx * 0.27, sy * 0.3, 0.16), ARMOUR, bevel=0.005)
        prism(rect(0.66, 0.74, 0.14), 0.06, (0, 0, 0.88), GREY, bevel=0.01)
        with at((0, 0, 0.94)):
            fan(0.17)
    trunk([(0.62, -0.62, 0.36), (1.0, -0.62, 0.36)], 0.15, 0.14)
    gantry((0.62, -0.95), (1.02, -0.95), 0.52)
    with at((1.2, 0.62, 0.05), -20):
        aerial(0.42)
        prism(rect(0.4, 0.4, 0.1), 0.08, (0, 0, 0), STONE, bevel=0.01)
    walkway([(0.32, 0.92), (0.32, 1.35)], 0.2, 0.14, legs=0.15)
    with at((-1.42, 0.72, 0.05), 30):
        cooler(0.34, 0.22, 0.24, ARMOUR)
    for x in (-0.65, -0.05):
        box((0.05, 0.05, 0.16), (x, 0.82, 0.05), STONE, bevel=0.006); box((0.052, 0.052, 0.012), (x, 0.82, 0.17), GLOW, bevel=0)


# --- units ----------------------------------------------------------------------------

def headlamp(w=0.07, h=0.022):
    box((w + 0.016, 0.024, h + 0.016), (0, 0, -0.008), "dark", bevel=0.003)
    box((w, 0.03, h), (0, 0, 0), "light", bevel=0)


def mcv():
    """Eight-wheeled hauler with the hub's core folded on its back."""
    side([(-.88, .2), (.8, .2), (.86, .28), (.8, .32), (-.88, .32)], 0.36, (0, 0, 0), "dark", bevel=0.008)
    for s in (-1, 1):
        for y in (-0.66, -0.3, 0.32, 0.66):
            tyre(s * 0.31, y, 0.165, 0.13, GREY)
        side([(-.84, .3), (-.8, .37), (-.16, .37), (-.12, .3)], 0.17, (s * 0.3, 0, 0), GREY, bevel=0.005)      # guards
        side([(.14, .3), (.18, .37), (.8, .37), (.87, .3)], 0.17, (s * 0.3, 0, 0), GREY, bevel=0.005)
        with at((s * 0.21, 0.01, 0.13), -90 * s):
            box((0.24, 0.13, 0.16), (0, 0.06, 0), GREY, bevel=0.008)
            with at((0, 0.125, 0.04)):
                louvre(0.16, 0.09, 4)
    # cab: a faceted wedge
    facet([(.36, [(.29, .33), (.31, .5), (.23, .72)]), (.62, [(.29, .33), (.31, .5), (.23, .7)]), (.84, [(.27, .33), (.28, .46), (.2, .52)]), (.92, [(.24, .33), (.25, .4), (.18, .42)])], ARMOUR, 0.01)
    with at((0, 0.737, 0.606), tilt=51):
        box((0.4, 0.012, 0.2), (0, 0.0, -0.07), "dark", bevel=0.003)
        box((0.37, 0.02, 0.17), (0, 0.0, -0.055), GLASS, bevel=0)
        box((0.012, 0.026, 0.17), (0, 0, -0.055), "dark", bevel=0)
    for s in (-1, 1):
        with at((s * 0.302, 0.5, 0.525), -90 * s, tilt=20):
            box((0.2, 0.012, 0.12), (0, 0, 0), "dark", bevel=0.003); box((0.17, 0.018, 0.09), (0, 0, 0.015), GLASS, bevel=0)
        with at((s * 0.16, 0.925, 0.35)):
            headlamp()
        with at((s * 0.302, 0.6, 0.41), -90 * s):
            box((0.3, 0.01, 0.045), (0, 0, 0), BLUE, bevel=0)
        box((0.05, 0.02, 0.022), (s * 0.24, -0.89, 0.26), "beacon", bevel=0)
    box((0.5, 0.05, 0.07), (0, 0.93, 0.24), "dark", bevel=0.008)
    box((0.3, 0.05, 0.014), (0, 0.5, 0.715), GLOW, bevel=0)
    # the folded hub
    side([(-.86, .33), (.24, .33), (.28, .42), (.16, .74), (-.74, .8), (-.86, .68)], 0.5, (0, 0, 0), CLAD, bevel=0.012)
    for s in (-1, 1):
        side([(-.8, .36), (-.34, .36), (-.34, .73), (-.74, .755), (-.8, .67)], 0.05, (s * 0.262, 0, 0), ARMOUR, bevel=0.006)
        side([(-.3, .36), (.2, .36), (.23, .43), (.13, .69), (-.3, .725)], 0.05, (s * 0.262, 0, 0), ARMOUR, bevel=0.006)
        with at((s * 0.29, -0.57, 0.5), -90 * s):
            stencil("HX", 0.13, loc=(0, 0.0, 0.04))
        with at((s * 0.288, -0.05, 0.42), -90 * s):
            strip(0.3)
        for y in (-0.62, -0.05):
            beam((s * 0.3, y, 0.34), (s * 0.3, y + 0.12, 0.62), 0.013, "metal", 8)
    with at((0, -0.3, 0.765), tilt=-3.8):
        box((0.36, 0.7, 0.03), (0, 0, 0), GREY, bevel=0.006)
        box((0.09, 0.6, 0.004), (0.1, 0, 0.03), BLUE, bevel=0)
        with at((-0.08, 0.16, 0.03)):
            fan(0.08)
        with at((-0.08, -0.14, 0.03), 90):
            cooler(0.2, 0.14, 0.07)
    with at((-0.17, 0.3, 0.7)):
        mast(0.35, 0.007, bars=1)
    with at((0, -0.865, 0.36), 180):
        shutter(0.3, 0.28, n=6, lamp=None)
    pipe([(0.2, 0.31, 0.34), (0.2, 0.31, 0.78)], 0.02, "metal", 8)


def drone():
    """Flat faceted body between four guarded rotors."""
    facet([(-.24, [(.05, -.03), (.08, .02), (.05, .06)]), (-.12, [(.09, -.07), (.13, .0), (.08, .085)]), (.1, [(.09, -.075), (.13, -.0), (.07, .08)]), (.26, [(.04, -.045), (.07, -.01), (.035, .03)])], ARMOUR, 0.006)
    box((0.1, 0.16, 0.02), (0, -0.05, 0.078), GREY, bevel=0.004)
    box((0.05, 0.1, 0.006), (0.0, -0.05, 0.098), BLUE, bevel=0)
    with at((0, 0.262, -0.02)):
        box((0.075, 0.02, 0.035), (0, -0.01, -0.01), "dark", bevel=0.003); box((0.05, 0.012, 0.012), (0, 0.002, 0.003), GLOW, bevel=0)
    for x in (-0.34, 0.34):
        for y in (-0.31, 0.31):
            a, b = Vector((x * 0.25, y * 0.4, 0.0)), Vector((x, y, 0.035))
            d = b - a
            with at(a, math.degrees(math.atan2(d.y, d.x))):
                side([(-.02, -.02), (.02, -.02), (.014, .022), (-.014, .022)], d.length, (d.length / 2, 0, 0.0), GREY, bevel=0.003).matrix_world
            plan = [(0.215 * math.cos(R(45 * k + 22.5)), 0.215 * math.sin(R(45 * k + 22.5))) for k in range(8)]
            for i, (p, q) in enumerate(zip(plan, plan[1:] + plan[:1])):                             # eight-sided guard
                p, q = Vector((x + p[0], y + p[1], 0.05)), Vector((x + q[0], y + q[1], 0.05))
                e = q - p
                with at((p + q) / 2, math.degrees(math.atan2(e.y, e.x))):
                    box((e.length + 0.008, 0.014, 0.06), (0, 0, -0.03), BLUE if y > 0 and i in (1, 2) else ARMOUR, bevel=0.003)
            for k in range(4):
                t = R(90 * k + 45)
                beam((x, y, 0.03), (x + 0.2 * math.cos(t), y + 0.2 * math.sin(t), 0.035), 0.006, "dark", 4)
            cyl(0.032, 0.05, (x, y, 0.015), "dark", seg=12, bevel=0.004)
            box((0.03, 0.016, 0.012), (x, y + (0.215 if y > 0 else -0.215) * 0.93, 0.082), "beacon_ok" if x > 0 else "beacon", bevel=0)
    for s in (-1, 1):                                                       # skids and tanks
        for y in (0.12, -0.14):
            beam((s * 0.09, y, -0.05), (s * 0.15, y, -0.2), 0.009, "metal", 6)
        box((0.02, 0.4, 0.014), (s * 0.15, -0.01, -0.21), "dark", bevel=0.003)
        cyl(0.034, 0.22, (s * 0.045, -0.14, -0.095), "metal", FWD, seg=12)
    beam((0, 0.13, -0.07), (0, 0.17, -0.17), 0.02, "metal", 8)                # construction head
    box((0.05, 0.05, 0.04), (0, 0.13, -0.11), "dark", bevel=0.004)
    cyl(0.016, 0.045, (0, 0.17, -0.215), GLOW, seg=8, r2=0.024, bevel=0)
    for x in (-0.03, 0.03):
        beam((x, -0.2, 0.05), (x * 1.6, -0.24, 0.2), 0.003, "dark", 4)


def drone_rotor():
    cyl(0.022, 0.03, (0, 0, -0.01), "dark", seg=10, bevel=0.003)
    for k in range(3):
        a = R(120 * k)
        box((0.17, 0.034, 0.006), (0.1 * math.cos(a), 0.1 * math.sin(a), 0.003), "dark", (R(14), 0, a), bevel=0)


def trooper(launcher):
    remap.update(camo=GREY, cloth="fatigue", skin="rubber", glass=GLOW, metal="metal", hazard=BLUE)
    rifleman(launcher)
    remap.clear()
    side([(-.045, .27), (-.05, .35), (.03, .362), (.066, .325), (.058, .262)], 0.1, (0, 0, 0), ARMOUR, bevel=0.007)         # cuirass
    box((0.07, 0.008, 0.012), (0, 0.066, 0.315), BLUE, bevel=0)
    for s in (-1, 1):
        with at((s * 0.074, -0.004, 0.352), lean=22 * s):                      # square pauldrons
            box((0.046, 0.062, 0.03), (0, 0, 0), ARMOUR, bevel=0.006)
            box((0.047, 0.02, 0.031), (0, 0, 0), BLUE, bevel=0)
        side([(-.026, .15), (.03, .15), (.036, .215), (-.03, .215)], 0.02, (s * 0.056, 0, 0), GREY, bevel=0.003)           # hip plates
    facet([(-.05, [(.026, .395), (.034, .43), (.02, .462)]), (.0, [(.036, .39), (.045, .43), (.028, .474)]), (.034, [(.034, .392), (.042, .43), (.024, .463)]), (.052, [(.018, .392), (.026, .418), (.018, .44)])], ARMOUR, 0.004)
    box((0.05, 0.02, 0.013), (0, 0.047, 0.417), GLOW, bevel=0)                 # visor
    box((0.075, 0.04, 0.13), (0, -0.108, 0.245), GREY, bevel=0.007)
    box((0.03, 0.008, 0.012), (0, -0.13, 0.33), GLOW, bevel=0)
    if not launcher:
        beam((-0.03, -0.11, 0.37), (-0.03, -0.115, 0.5), 0.0025, "dark", 4)


def rifleman_na():
    trooper(False)


def rocketeer_na():
    trooper(True)


def leg():
    remap.update(camo=ARMOUR, cloth="fatigue")
    rifleman_leg()
    remap.clear()
    side([(.014, -.19), (.034, -.19), (.036, -.13), (.02, -.12)], 0.034, (0, 0, 0), GREY, bevel=0.003)


def apc():
    """Eight-wheeled wedge with slab armour."""
    facet([(-.74, [(.17, .15), (.26, .3), (.23, .48)]), (.3, [(.17, .15), (.26, .3), (.22, .49)]), (.62, [(.15, .17), (.24, .3), (.19, .38)]), (.78, [(.1, .22), (.2, .29), (.15, .32)])], ARMOUR, 0.01)
    for s in (-1, 1):
        for y in (-0.54, -0.2, 0.18, 0.52):
            tyre(s * 0.265, y, 0.15, 0.11, GREY)
        for i in range(4):                                                  # add-on plates
            with at((s * 0.246, -0.56 + 0.29 * i, 0.315), -90 * s, tilt=10):
                box((0.27, 0.03, 0.14), (0, 0.004, 0), GREY if i == 2 else ARMOUR, bevel=0.005)
                bolts((-0.11, 0.02, 0.02), (0.11, 0.02, 0.02), 3, 0.006); bolts((-0.11, 0.02, 0.12), (0.11, 0.02, 0.12), 3, 0.006)
        with at((s * 0.236, -0.27, 0.445), -90 * s, tilt=9):
            box((0.8, 0.012, 0.022), (0, 0.004, 0), BLUE, bevel=0)
        with at((s * 0.14, 0.765, 0.27)):
            headlamp(0.05, 0.02)
        with at((s * 0.1, 0.49, 0.455), tilt=19):                              # periscopes
            box((0.09, 0.05, 0.03), (0, 0, 0), "dark", bevel=0.004); box((0.07, 0.054, 0.014), (0, 0, 0.01), GLASS, bevel=0)
        box((0.035, 0.02, 0.03), (s * 0.19, -0.745, 0.36), "beacon", bevel=0)
        for i in range(2):
            ammo_box(s * 0.13, -0.6 + 0.16 * i, 0.482, 0.13, 90, GREY, "dark")
        for k in range(4):                                                    # smoke dischargers
            beam((s * (0.12 + 0.025 * k), 0.36, 0.47), (s * (0.13 + 0.03 * k), 0.41, 0.52), 0.011, "dark", 8)
    with at((0, -0.742, 0.2), 180):                                           # ramp
        box((0.3, 0.02, 0.24), (0, 0, 0), GREY, bevel=0.005)
        bolts((-0.12, 0.012, 0.03), (0.12, 0.012, 0.03), 4); bolts((-0.12, 0.012, 0.21), (0.12, 0.012, 0.21), 4)
    prism(rect(0.38, 0.38, 0.1), 0.02, (0, -0.02, 0.482), GREY, bevel=0.004)
    with at((0.0, 0.68, 0.345), tilt=-22):
        stencil("22", 0.09, "marking", (0, 0.0, 0.006), (0, 0, R(180)))
    side([(.72, .2), (.86, .2), (.88, .24), (.76, .28)], 0.3, (0, 0, 0), "dark", bevel=0.006)
    pipe([(0.24, -0.3, 0.49), (0.24, -0.66, 0.49), (0.24, -0.72, 0.56)], 0.016, "metal", 8)
    with at((-0.18, -0.68, 0.48)):
        mast(0.42, 0.005, bars=0, tip=None)


def apc_turret():
    """Remote gun mount; muzzle 0.77 forward at z = 0.08."""
    prism(rect(0.26, 0.26, 0.07), 0.04, (0, -0.02, 0), "dark", bevel=0.005)
    facet([(-.2, [(.08, .04), (.1, .09), (.07, .15)]), (.0, [(.12, .03), (.14, .09), (.1, .17)]), (.14, [(.07, .03), (.09, .08), (.06, .12)])], ARMOUR, 0.007)
    box((0.02, 0.2, 0.004), (0.045, -0.06, 0.166), BLUE, bevel=0)
    box((0.07, 0.12, 0.07), (0, 0.17, 0.045), "dark", bevel=0.006)
    cyl(0.02, 0.24, (0, 0.2, 0.08), GREY, FWD, seg=8, bevel=0.003)
    cyl(0.012, 0.36, (0, 0.4, 0.08), "dark", FWD, seg=8, bevel=0)
    box((0.036, 0.07, 0.036), (0, 0.735, 0.062), "dark", bevel=0.004)
    with at((-0.075, 0.03, 0.16)):                                              # sight
        box((0.06, 0.08, 0.06), (0, 0, 0), GREY, bevel=0.005); box((0.035, 0.012, 0.03), (0, 0.04, 0.018), GLOW, bevel=0)
    box((0.05, 0.16, 0.08), (0.145, 0.02, 0.05), GREY, bevel=0.006)
    for z in (0.07, 0.11):
        cyl(0.014, 0.17, (0.145, -0.06, z), "dark", FWD, seg=8, bevel=0)


def tank():
    """Low hull, long glacis, skirts over the tracks."""
    facet([(-.8, [(.24, .12), (.27, .24), (.27, .36)]), (-.3, [(.26, .08), (.28, .24), (.27, .385)]), (.4, [(.26, .08), (.28, .24), (.26, .385)]), (.86, [(.2, .16), (.27, .235), (.24, .265)]), (.92, [(.18, .18), (.24, .22), (.22, .24)])], ARMOUR, 0.01)
    track(0.2, -0.62, 0.62, 0.34, 0.17, 0.375, 6)
    for s in (-1, 1):
        side([(-.9, .335), (.72, .335), (.92, .24), (.95, .26), (.74, .372), (-.9, .372)], 0.22, (s * 0.375, 0, 0), ARMOUR, bevel=0.006)
        for i in range(5):                                                   # skirts, one plate short of the end
            y = -0.62 + 0.29 * i
            side([(-.137, .2), (-.11, .165), (.11, .165), (.137, .2), (.137, .345), (-.137, .345)], 0.026, (s * 0.478, y, 0), (ARMOUR, GREY, ARMOUR, ARMOUR, BLUE)[i], bevel=0.005)
            with at((s * 0.491, y, 0), -90 * s):
                bolts((-0.1, 0, 0.31), (0.1, 0, 0.31), 3, 0.007)
        with at((s * 0.2, 0.895, 0.215)):
            headlamp(0.06, 0.02)
        box((0.05, 0.02, 0.022), (s * 0.3, -0.905, 0.34), "beacon", bevel=0)
        for y in (-0.42, -0.62):                                               # engine grilles
            box((0.2, 0.15, 0.012), (s * 0.14, y, 0.375), "dark", bevel=0.003)
            for k in range(5):
                box((0.18, 0.01, 0.014), (s * 0.14, y - 0.055 + 0.027 * k, 0.383), "metal", (R(30), 0, 0), bevel=0)
        cyl(0.035, 0.1, (s * 0.14, -0.86, 0.29), "dark", FWD, seg=12)
        ammo_box(s * 0.38, -0.72, 0.372, 0.2, 90, GREY, "dark")
    with at((0, 0.62, 0.325), tilt=-14.5):
        for i in range(3):
            box((0.14, 0.24, 0.022), (-0.15 + 0.15 * i, 0, -0.004), GREY, bevel=0.005)
        stencil("T-4", 0.1, "marking", (0, 0.0, 0.02), (0, 0, R(180)))
    box((0.2, 0.05, 0.03), (0, 0.42, 0.385), "dark", bevel=0.005); box((0.16, 0.054, 0.012), (0, 0.42, 0.397), GLASS, bevel=0)
    prism([(0.26 * math.cos(R(30 * k)), -0.06 + 0.26 * math.sin(R(30 * k))) for k in range(12)], 0.02, (0, 0, 0.37), "dark", bevel=0)
    box((0.3, 0.05, 0.05), (0, -0.83, 0.13), "dark", bevel=0.006)


def tank_turret():
    """Arrow-shaped turret; muzzle 1.1 forward at z = 0.11."""
    facet([(-.42, [(.14, .05), (.19, .1), (.15, .17)]), (-.18, [(.2, .015), (.29, .09), (.22, .2)]), (.08, [(.2, .015), (.3, .085), (.2, .195)]), (.3, [(.08, .04), (.13, .09), (.09, .135)])], ARMOUR, 0.01)
    for s in (-1, 1):                                                        # spaced armour cheeks
        prism([(s * a, b) for a, b in ((.07, .36), (.29, .1), (.31, -.14), (.27, -.14), (.25, .07), (.06, .3))][::s], 0.115, (0, 0, 0.035), GREY, bevel=0.006)
        for k in range(3):
            beam((s * 0.25, -0.2 - 0.045 * k, 0.12), (s * 0.31, -0.18 - 0.045 * k, 0.17), 0.015, "dark", 8)
        with at((s * 0.292, -0.05, 0.06), -90 * s):
            box((0.12, 0.024, 0.05), (0, 0.004, 0), BLUE, bevel=0)
    box((0.12, 0.1, 0.1), (0, 0.29, 0.06), "dark", bevel=0.01)
    prism(rect(0.1, 0.09, 0.02), 0.26, (0, 0.33, 0.11), GREY, rect(0.075, 0.07, 0.02), FWD, bevel=0.003)
    cyl(0.03, 0.5, (0, 0.56, 0.11), "metal", FWD, seg=14, bevel=0)
    cyl(0.043, 0.12, (0, 0.74, 0.11), GREY, FWD, seg=14, bevel=0.005)
    box((0.09, 0.09, 0.07), (0, 1.045, 0.075), "dark", bevel=0.008)            # brake
    for y in (1.025, 1.06):
        box((0.094, 0.014, 0.045), (0, y, 0.088), "soot", bevel=0)
    with at((-0.1, -0.05, 0.2)):
        prism(rect(0.15, 0.15, 0.045), 0.03, (0, 0, 0), GREY, bevel=0.005)
        prism(rect(0.11, 0.11, 0.03), 0.018, (0, 0, 0.03), ARMOUR, bevel=0.004)
    with at((0.11, 0.02, 0.195)):                                              # panoramic sight
        box((0.07, 0.07, 0.03), (0, 0, 0), "dark", bevel=0.004); box((0.06, 0.06, 0.06), (0, 0, 0.03), GREY, bevel=0.005)
        box((0.04, 0.012, 0.03), (0, 0.028, 0.045), GLOW, bevel=0)
    box((0.3, 0.1, 0.1), (0, -0.45, 0.06), "dark", bevel=0.006)
    railing([(-.16, -.4), (-.16, -.51), (.16, -.51), (.16, -.4)], 0.08, 0.08, "metal")
    with at((0.16, -0.33, 0.17)):
        mast(0.5, 0.005, bars=0, tip=None)
    with at((-0.16, -0.34, 0.17)):
        mast(0.36, 0.005, bars=0, tip=None)
    box((0.1, 0.16, 0.004), (0.02, -0.2, 0.199), BLUE, bevel=0)


def boat_hull(st, mat, keel=None):
    """Hull from (y, half beam at deck, half beam at keel, keel z, deck z)."""
    return facet([(y, [(0.001, z0), (wk, z0 + 0.03), (wd * 0.6 + wk * 0.4, (z0 + z1) / 2), (wd, z1)]) for y, wd, wk, z0, z1 in st], mat, 0, smooth=25)


def gunboat():
    """Faceted hull that leans in above a hard chine; mast like a blade."""
    facet([(-1.12, [(.02, -.1), (.15, -.07), (.27, .06), (.22, .17)]), (-.3, [(.02, -.17), (.14, -.13), (.29, .06), (.24, .18)]), (.4, [(.02, -.18), (.1, -.14), (.24, .08), (.19, .2)]), (.95, [(.006, -.14), (.03, -.1), (.12, .12), (.09, .22)]), (1.3, [(.001, .0), (.003, .04), (.008, .18), (.006, .24)])], ARMOUR, 0.006)
    for s in (-1, 1):
        for (y0, w0, z0), (y1, w1, z1) in (((-1.1, .272, .062), (-.3, .292, .062)), ((-.3, .292, .062), (.4, .243, .082)), ((.4, .243, .082), (.95, .124, .122))):
            beam((s * w0, y0, z0), (s * w1, y1, z1), 0.013, BLUE, 5)
        with at((s * 0.262, -0.62, 0.105), -90 * s, tilt=24):
            louvre(0.26, 0.05, 3)
        railing([(s * 0.21, -1.08), (s * 0.23, -0.45)], 0.172, 0.08, "metal")
    stencil("PB-7", 0.09, "marking", (0.196, 0.55, 0.14), (R(68), 0, R(76)))
    box((0.4, 0.62, 0.008), (0, -0.78, 0.168), "tread", bevel=0, uv=2)
    side([(-.52, .17), (.2, .18), (.08, .42), (-.02, .47), (-.4, .47), (-.5, .4)], 0.3, (0, 0, 0), CLAD, bevel=0.01)                 # deckhouse
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.15, .2), (.2, .06), (.2, -.46), (.15, -.52))][::s], 0.2, (0, 0, 0.17), ARMOUR, [(s * a, b) for a, b in ((.15, .13), (.165, .04), (.165, -.42), (.15, -.46))][::s], bevel=0.005)
        with at((s * 0.153, -0.1, 0.4), -90 * s):
            slit(0.2, 0.035, hood=False, mullions=2)
    with at((0, 0.075, 0.41), tilt=26):
        slit(0.26, 0.04, mullions=4)
    box((0.32, 0.1, 0.02), (0, 0.0, 0.468), GREY, bevel=0.004)
    side([(-.36, .46), (-.1, .46), (-.2, .84), (-.28, .84)], 0.07, (0, 0, 0), ARMOUR, bevel=0.008)                      # mast
    side([(-.33, .6), (-.14, .6), (-.16, .64), (-.32, .64)], 0.075, (0, 0, 0), BLUE, bevel=0)
    box((0.26, 0.05, 0.02), (0, -0.23, 0.7), "dark", bevel=0.004)
    box((0.2, 0.035, 0.05), (0, -0.23, 0.85), GREY, bevel=0.005)
    with at((0, -0.25, 0.86)):
        mast(0.26, 0.006, bars=1)
    with at((0.0, -0.45, 0.47)):
        fan(0.05)
    for s in (-1, 1):                                                          # launch tubes, engines
        for k in range(2):
            with at((s * 0.1, -0.68 - 0.02 * k, 0.18 + 0.07 * k), tilt=14):
                box((0.07, 0.24, 0.06), (0, 0, 0), GREY, bevel=0.005); box((0.045, 0.008, 0.04), (0, 0.12, 0.01), "soot", bevel=0)
        cyl(0.05, 0.05, (s * 0.1, -1.1, 0.02), "dark", (R(90), 0, 0), seg=14); cyl(0.036, 0.054, (s * 0.1, -1.1, 0.02), GLOW, (R(90), 0, 0), seg=12, bevel=0)
    ammo_box(0, -1.0, 0.176, 0.16, 0, GREY, "dark")


def gunboat_turret():
    """Muzzle 0.65 forward at z = 0.12."""
    prism(rect(0.24, 0.24, 0.06), 0.03, (0, 0, -0.025), "dark", bevel=0.004)
    facet([(-.13, [(.07, .0), (.09, .05), (.06, .12)]), (.02, [(.1, .0), (.12, .05), (.075, .15)]), (.16, [(.03, .02), (.055, .06), (.03, .1)])], ARMOUR, 0.006)
    box((0.05, 0.12, 0.004), (0, -0.05, 0.142), BLUE, bevel=0)
    with at((0, 0.1, 0.075), tilt=4.5):
        cyl(0.03, 0.2, (0, 0, 0), GREY, FWD, seg=8, bevel=0.003)
        cyl(0.016, 0.45, (0, 0.08, 0), "dark", FWD, seg=10, bevel=0)
        cyl(0.025, 0.05, (0, 0.5, 0), "dark", FWD, seg=8, bevel=0.003)


def helicopter():
    """Angular gunship: stepped canopies, stub wings, a boxed-in tail rotor."""
    facet([(.68, [(.03, -.1), (.05, -.07), (.03, -.04)]), (.48, [(.08, -.16), (.115, -.07), (.06, .02)]), (.2, [(.1, -.18), (.15, -.04), (.09, .13)]), (-.15, [(.1, -.17), (.15, -.02), (.1, .15)]), (-.42, [(.05, -.09), (.09, .03), (.06, .13)]), (-1.1, [(.02, .1), (.04, .15), (.02, .2)]), (-1.22, [(.012, .12), (.022, .15), (.012, .19)])], ARMOUR, 0.008)
    for y0, z0, y1, z1, w0, w1 in ((.56, -.02, .36, .115, .05, .07), (.33, .06, .1, .19, .066, .078)):                             # canopies
        facet([(y0, [(w0, z0 - .06), (w0 * .75, z0)]), (y1, [(w1 * 1.2, z1 - .12), (w1 * .72, z1)]), (y1 - .1, [(w1 * 1.2, z1 - .13), (w1 * .6, z1 - .015)])], GLASS, 0)
        for s in (-1, 1):
            beam((s * w0 * .75, y0, z0), (s * w1 * .72, y1, z1), 0.007, "dark", 4)
        beam((-w1 * .72, y1, z1), (w1 * .72, y1, z1), 0.007, "dark", 4)
    side([(-.3, .1), (.08, .13), (.06, .22), (-.06, .245), (-.26, .2)], 0.15, (0, 0, 0), GREY, bevel=0.008)                        # engine deck
    cyl(0.032, 0.09, (0, 0, 0.215), "dark", seg=10, r2=0.022)
    for s in (-1, 1):
        facet_at = [(.1, [(.03, -.03), (.045, .0), (.03, .035)]), (-.05, [(.04, -.04), (.055, .0), (.04, .045)]), (-.32, [(.03, -.03), (.045, .0), (.03, .035)])]
        facet(facet_at, GREY, 0.005, (s * 0.135, 0, 0.125))
        box((0.05, 0.012, 0.04), (s * 0.135, 0.1, 0.105), "soot", bevel=0)
        with at((s * 0.135, -0.32, 0.125), 180 - 18 * s):
            box((0.05, 0.03, 0.045), (0, 0, -0.022), "soot", bevel=0)
        prism([(s * a, b) for a, b in ((.12, .1), (.45, .0), (.45, -.13), (.12, -.16))][::s], 0.022, (0, 0, -0.045), ARMOUR, bevel=0.004)      # wing
        prism([(s * a, b) for a, b in ((.36, .03), (.452, .002), (.452, -.13), (.36, -.14))][::s], 0.026, (0, 0, -0.047), BLUE, bevel=0)
        prism(rect(0.09, 0.09, 0.02), 0.26, (s * 0.26, -0.16, -0.1), GREY, None, FWD, bevel=0.004)                                    # pods
        for k in range(4):
            cyl(0.014, 0.008, (s * 0.26 + (-.02, .02)[k % 2], 0.098, -0.1 + (-.02, .02)[k // 2]), "soot", FWD, seg=8, bevel=0)
        for z in (-0.075, -0.12):
            cyl(0.02, 0.28, (s * 0.41, -0.18, z), "metal", FWD, seg=8, bevel=0); lathe([(0.02, 0), (0.014, 0.03), (0, 0.06)], (s * 0.41, 0.1, z), GREY, FWD, 8)
        beam((s * 0.09, 0.22, -0.14), (s * 0.15, 0.24, -0.23), 0.011, "metal", 6); box((0.025, 0.06, 0.045), (s * 0.15, 0.24, -0.255), "rubber", bevel=0.005)
        with at((s * 0.152, -0.02, -0.06), -90 * s, tilt=8):
            box((0.2, 0.01, 0.06), (0, 0, 0), GREY, bevel=0.003)
    beam((0, -1.0, 0.1), (0, -1.02, -0.02), 0.008, "metal", 5)
    side([(-1.02, .18), (-1.14, .19), (-1.3, .5), (-1.2, .5), (-.96, .22)], 0.03, (0, 0, 0), ARMOUR, bevel=0.005)
    side([(-1.235, .4), (-1.255, .4), (-1.3, .5), (-1.2, .5), (-1.15, .42)], 0.034, (0, 0, 0), BLUE, bevel=0)
    prism([(-.24, -.98), (-.2, -1.07), (.2, -1.07), (.24, -.98), (.05, -.92), (-.05, -.92)], 0.016, (0, 0, 0.17), ARMOUR, bevel=0.003)
    cyl(0.018, 0.07, (0, -1.13, 0.3), "dark", (0, R(90), 0), seg=10)
    box((0.07, 0.09, 0.05), (0, 0.4, -0.215), "dark", bevel=0.006)              # chin gun: muzzle 0.76 forward, z = -0.185
    cyl(0.013, 0.32, (0, 0.43, -0.185), "metal", FWD, seg=8, bevel=0); cyl(0.02, 0.05, (0, 0.71, -0.185), "dark", FWD, seg=8, bevel=0)
    box((0.05, 0.04, 0.04), (0, 0.66, -0.1), "dark", bevel=0.005); box((0.03, 0.01, 0.02), (0, 0.682, -0.09), GLOW, bevel=0)
    box((0.014, 0.014, 0.014), (0.452, -0.06, -0.04), "beacon_ok", bevel=0); box((0.014, 0.014, 0.014), (-0.452, -0.06, -0.04), "beacon", bevel=0)


def helicopter_rotor():
    prism(rect(0.09, 0.09, 0.025), 0.03, (0, 0, -0.01), "dark", bevel=0.004)
    cyl(0.03, 0.03, (0, 0, 0.02), GREY, seg=10, r2=0.018, bevel=0.003)
    for k in range(5):
        a = R(72 * k + 20)
        with at((0, 0, 0.003), math.degrees(a)):
            beam((0, 0, 0), (0.22, 0, 0), 0.012, "metal", 6)
            prism([(.18, -.03), (.8, -.034), (.86, .0), (.84, .034), (.18, .03)], 0.008, (0, 0, -0.004), "dark", bevel=0)
            prism([(.74, -.0345), (.8, -.0345), (.8, .0345), (.74, .0345)], 0.01, (0, 0, -0.005), "marking", bevel=0)


def helicopter_tail_rotor():
    cyl(0.02, 0.022, (-0.011, 0, 0), "metal", (0, R(90), 0), seg=10, bevel=0)
    for k in range(4):
        a = R(90 * k)
        box((0.006, 0.03, 0.165), (0, 0.015 * -math.sin(a), 0.015 * math.cos(a)), "dark", (a, 0, 0), bevel=0)


def gatling():
    """Concrete emplacement; the gun turns on top of it at z = 0.42."""
    deck(0.86)
    plan = lambda r: [(r * math.cos(R(60 * k)), r * math.sin(R(60 * k))) for k in range(6)]
    prism(plan(0.5), 0.24, (0, 0, 0.05), STONE, plan(0.4), bevel=0.014)
    prism(plan(0.33), 0.13, (0, 0, 0.29), GREY, plan(0.27), bevel=0.008)
    for k in range(6):
        with at((0, 0, 0.05), 60 * k):
            with at((0, 0.36, 0.0)):
                box((0.17, 0.11, 0.17), (0, 0.045, 0), ARMOUR if k % 2 else GREY, bevel=0.008)
                if k % 2:
                    with at((0, 0.1, 0.1)):
                        strip(0.1, w=0.012)
    box((0.14, 0.4, 0.004), (0, 0.5, 0.05), "tread", bevel=0)
    with at((-0.5, 0.3, 0.05), 40):
        box((0.2, 0.15, 0.24), (0, 0, 0), ARMOUR, bevel=0.008)
        with at((0, 0.075, 0.06)):
            louvre(0.13, 0.12, 4)
    cable((-0.42, 0.24, 0.12), (-0.25, 0.12, 0.33), 0.012, 0.03); cable((-0.44, 0.2, 0.12), (-0.27, 0.06, 0.33), 0.009, 0.04)
    ammo_box(0.44, 0.32, 0.05, 0.2, -30); ammo_box(0.44, 0.32, 0.15, 0.18, -10, ARMOUR, BLUE)
    tee(0.0, -0.6, 90 * 0); tee(0.48, -0.3, 60); tee(-0.48, -0.3, -60)


def gatling_turret():
    """Two cheeks and a rotary gun; muzzle 0.8 forward at z = 0.2."""
    prism([(0.24 * math.cos(R(45 * k + 22)), 0.24 * math.sin(R(45 * k + 22))) for k in range(8)], 0.05, (0, 0, 0), "dark", bevel=0.005)
    for s in (-1, 1):
        side([(-.24, .04), (.2, .04), (.26, .14), (.12, .33), (-.14, .36), (-.27, .24)], 0.06, (s * 0.145, 0, 0), ARMOUR, bevel=0.008)
        side([(-.2, .27), (.13, .245), (.11, .275), (-.18, .3)], 0.066, (s * 0.145, 0, 0), BLUE, bevel=0)
        with at((s * 0.176, 0.0, 0.1), -90 * s):
            box((0.16, 0.012, 0.1), (0, 0, 0), GREY, bevel=0.003); bolts((-0.06, 0.006, 0.015), (0.06, 0.006, 0.015), 3); bolts((-0.06, 0.006, 0.085), (0.06, 0.006, 0.085), 3)
    box((0.2, 0.3, 0.14), (0, -0.06, 0.13), GREY, bevel=0.01)
    box((0.13, 0.13, 0.09), (0, -0.05, 0.27), "dark", bevel=0.008)
    prism([(0.085 * math.cos(R(60 * k)), 0.085 * math.sin(R(60 * k))) for k in range(6)], 0.12, (0, 0.08, 0.2), "dark", None, FWD, bevel=0.005)
    for k in range(6):
        a = R(60 * k)
        cyl(0.016, 0.6, (0.045 * math.cos(a), 0.18, 0.2 + 0.045 * math.sin(a)), "metal", FWD, seg=8, bevel=0)
    for y in (0.34, 0.56, 0.74):
        cyl(0.07, 0.024, (0, y, 0.2), "dark", FWD, seg=12, bevel=0.003)
    with at((0, 0.04, 0.36)):                                              # sensor head
        box((0.12, 0.09, 0.07), (0, 0, 0), ARMOUR, bevel=0.006); box((0.08, 0.012, 0.025), (0, 0.045, 0.022), GLOW, bevel=0)
    with at((-0.09, -0.12, 0.35)):
        mast(0.3, 0.005, bars=0)


def nest():
    """Ring of precast barriers with steel posts. No slab: soldiers stand on the ground."""
    for i, (a, b, m, t) in enumerate(nest_sides(0.66)):
        n = (b - a).length
        with at((m.x, m.y, -0.1), math.degrees(t)):
            side([(-.09, 0), (.09, 0), (.08, .12), (.045, .33), (-.045, .33), (-.08, .12)], n * 0.94, (0, 0, 0), STONE, bevel=0.01)
            box((n * 0.8, 0.1, 0.02), (0, 0, 0.33), "dark", bevel=0.004)
            for sg in (-1, 1):
                box((n * 0.5, 0.012, 0.03), (0, sg * 0.071, 0.17), BLUE, (R(-9 * sg), 0, 0), bevel=0)
        box((0.07, 0.07, 0.44), (a.x * 1.03, a.y * 1.03, -0.1), "dark", (0, 0, t), bevel=0.008)
        box((0.075, 0.075, 0.02), (a.x * 1.03, a.y * 1.03, 0.29), GLOW if i % 2 else "metal", (0, 0, t), bevel=0)
    ammo_box(0.0, 0.42, 0.0, 0.17, 20); ammo_box(0.2, 0.38, 0.0, 0.15, -20, ARMOUR, BLUE)
    with at((0.6, -0.4, 0.2)):
        mast(0.55, 0.008, bars=2)


MODELS = {
    "hq": hq, "solar": solar, "battery": battery, "pump": pump, "mine": mine, "steelworks": steelworks, "relay": relay, "barracks": barracks, "factory": factory, "aircraft_factory": aircraft_factory,
    "shipyard": shipyard, "academy": academy, "supply_depot": depot, "mcv": mcv, "drone": drone, "drone_rotor":
    drone_rotor, "rifleman": rifleman_na, "rifleman_leg": leg, "rocketeer": rocketeer_na, "apc": apc, "apc_turret":
    apc_turret, "tank": tank, "tank_turret": tank_turret, "gunboat": gunboat, "gunboat_turret": gunboat_turret,
    "helicopter": helicopter, "helicopter_rotor": helicopter_rotor, "helicopter_tail_rotor": helicopter_tail_rotor,
    "gatling": gatling, "gatling_turret": gatling_turret, "nest": nest,
}
MODELS = masted(MODELS, relay_mast)
