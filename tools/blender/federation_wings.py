"""StarFederation aircraft: riveted iron, copper and smoke. The parts are
federation.py's, which takes these into its set.

Rotors are placed by `attachments` in units.rs and `PARTS` in make_icons.py.
"""
from federation import *


def hoop(x, y, z, r, struts=4, turn=45, mat=BLACK):
    """An open iron ring round a rotor, which goes in at z."""
    torus(r, 0.016, (x, y, z), mat, seg=28)
    torus(r, 0.008, (x, y, z + 0.034), ORANGE, seg=28)
    for k in range(struts):
        a = R(360 / struts * k + turn)
        beam((x, y, z - 0.04), (x + r * math.cos(a), y + r * math.sin(a), z - 0.005), 0.008, mat, 5)
    cyl(r * 0.15, 0.07, (x, y, z - 0.07), IRON, seg=10, bevel=0.004)


def screw(r, n, w, mat=WOOD, tip=None, pitch=16):
    """A flat propeller of radius r about the origin."""
    cyl(r * 0.16, 0.034, (0, 0, -0.014), BLACK, seg=10, bevel=0.003); lathe([(r * .1, 0), (0, r * .14)], (0, 0, 0.018), BRASS, seg=10)
    for k in range(n):
        with at((0, 0, 0), 360 / n * k):
            box((r * 0.86, w, 0.008), (r * 0.55, 0, 0), mat, (R(pitch), 0, 0), bevel=0)
            if tip:
                box((r * 0.12, w * 1.02, 0.01), (r * 0.9, 0, 0), tip, (R(pitch), 0, 0), bevel=0)


def ribbed(rows, ys, mat=BLACK, grow=1.03):
    """Flat hoops round a faceted hull with the given sections."""
    for y in ys:
        (ya, a), (yb, b) = next((p, q) for p, q in zip(rows, rows[1:]) if min(p[0], q[0]) <= y <= max(p[0], q[0]))
        t = (y - ya) / (yb - ya)
        half = [((xa + (xb - xa) * t) * grow, (za + (zb - za) * t) * grow) for (xa, za), (xb, zb) in zip(a, b)]
        facet([(y - .014, half), (y + .014, half)], mat, 0)


# --- gatling drone ----------------------------------------------------------------

def gatling_drone():
    """A hunched iron wasp under two hooped rotors, with six barrels under its chin;
    their mouths are 0.55 forward at z = -0.22."""
    body = [(-.44, [(.03, .02), (.05, .07), (.03, .11)]), (-.16, [(.08, -.07), (.12, .02), (.08, .12)]), (.12, [(.1, -.11), (.145, .0), (.09, .11)]), (.32, [(.07, -.1), (.1, -.02), (.055, .05)])]
    facet(body, OXIDE, 0.007)
    ribbed(body, (-.22, -.02, .16))
    for s in (-1, 1):
        with at((s * 0.045, 0.32, -0.02), -14 * s):
            lantern(0.032)
        for dz in (.03, -.05):
            beam((s * 0.1, -0.02, dz), (s * 0.44, -0.02, 0.05), 0.013, BLACK, 5)
        beam((s * 0.1, 0.14, 0.0), (s * 0.3, 0.05, 0.05), 0.01, BLACK, 5)
        hoop(s * 0.44, -0.02, 0.1, 0.27)
        with at((s * 0.115, -0.14, 0.03), -90 * s, tilt=12):
            grille(0.13, 0.07, 3)
        with at((s * 0.075, -0.26, 0.08)):
            funnel(0.024, 0.15)
        side([(.08, 0), (-.06, 0), (-.13, .13), (-.05, .1)], 0.02, (s * 0.44, -0.27, 0.08), ORANGE, bevel=0.003)
        beam((s * 0.07, 0.1, -0.1), (s * 0.17, 0.14, -0.31), 0.01, BLACK, 5); beam((s * 0.17, 0.26, -0.32), (s * 0.17, -0.16, -0.32), 0.012, BLACK, 6)
        beam((s * 0.06, -0.12, -0.08), (s * 0.17, -0.1, -0.31), 0.01, BLACK, 5)
    side([(-.4, .08), (-.52, .08), (-.62, .3), (-.52, .27)], 0.022, (0, 0, 0), ORANGE, bevel=0.004)
    prism([(-.17, -.44), (-.15, -.53), (.15, -.53), (.17, -.44)], 0.014, (0, 0, 0.07), OXIDE, bevel=0.003)
    poly(star(0.06), 0.006, (0, 0.03, 0.112), "marking", (R(-90), 0, 0), bevel=0)
    with at((0, 0.03, -0.22)):                                                                                       # the gun
        cyl(0.075, 0.2, (0, -0.1, 0), BLACK, FWD, seg=16, bevel=0.005); cyl(0.08, 0.03, (0, 0.05, 0), COPPER, FWD, seg=16, bevel=0)
        for k in range(6):
            a = R(60 * k)
            cyl(0.0125, 0.42, (0.042 * math.cos(a), 0.1, 0.042 * math.sin(a)), IRON, FWD, seg=8, bevel=0)
        for y in (.2, .34, .46):
            cyl(0.06, 0.016, (0, y, 0), BLACK, FWD, seg=14, bevel=0)
    beam((0, 0.0, -0.1), (0, 0.0, -0.2), 0.03, IRON, 8)
    cyl(0.075, 0.09, (0.045, -0.13, -0.15), WOOD, (0, R(90), 0), seg=16, bevel=0.005); sweep([(0.08, -0.08, -0.12), (0.1, -0.02, -0.13), (0.07, 0.02, -0.19)], 0.02, BRASS, 6)


def gatling_drone_rotor():
    screw(0.255, 3, 0.055, WOOD, ORANGE)


# --- chinnuk ----------------------------------------------------------------------

def chinnuk():
    """A long riveted hull between two pylons, each with a big rotor: 0.82 forward at
    z = 0.5 and 0.86 back at z = 0.68."""
    hull = [(1.02, [(.09, -.14), (.14, -.02), (.08, .1)]), (.8, [(.19, -.23), (.25, .02), (.17, .22)]), (.4, [(.21, -.25), (.275, .03), (.19, .27)]), (-.6, [(.21, -.25), (.275, .03), (.19, .28)]), (-.95, [(.15, -.08), (.22, .1), (.15, .28)])]
    facet(hull, OXIDE, 0.01)
    ribbed(hull, (.6, .32, .04, -.24, -.52))
    glass = [(1.026, [(.138, -.015), (.084, .106)]), (.79, [(.258, .05), (.178, .232)])]
    facet(glass, GLASS, 0)
    for x, z in ((.0, 0), (1, 0), (-1, 0), (.45, 0), (-.45, 0)):
        beam((x * .086, 1.03, .106), (x * .178, .79, .234), 0.009, BLACK, 4)
    beam((-.084, 1.03, .106), (.084, 1.03, .106), 0.009, BLACK, 4)
    for s in (-1, 1):
        beam((s * .139, 1.03, -.015), (s * .084, 1.03, .106), 0.009, BLACK, 4); beam((s * .139, 1.03, -.015), (s * .26, .79, .05), 0.009, BLACK, 4); beam((s * .2, .905, .02), (s * .132, .905, .17), 0.008, BLACK, 4)
    for s in (-1, 1):
        with at((s * 0.1, 1.0, -0.1), -12 * s):
            lantern(0.036)
        for i in range(5):                                                                                          # portholes
            with at((s * 0.258, 0.46 - 0.28 * i, 0.075), -90 * s, tilt=10):
                porthole(0.046, AMBER if i % 2 == 0 else GLASS)
        with at((s * 0.268, -0.1, -0.08), -90 * s, tilt=-8):
            riveted(1.1, 0.09, 6, 1, IRON, 3 + s)
        side([(-.72, -.2), (.5, -.22), (.42, -.08), (-.66, -.06)], 0.09, (s * 0.265, 0, 0), IRON, bevel=0.012)         # tanks along the side
        for y in (-.5, -.1, .3):
            side([(y - .02, -.225), (y + .02, -.225), (y + .02, -.055), (y - .02, -.055)], 0.096, (s * 0.265, 0, 0), BLACK, bevel=0)
        for y in (.55, -.6):                                                                                        # wheels
            beam((s * 0.18, y, -0.2), (s * 0.27, y - 0.03, -0.37), 0.018, BLACK, 6); cyl(0.075, 0.05, (s * 0.255, y - 0.03, -0.39), "rubber", (0, R(90), 0), seg=16); cyl(0.035, 0.056, (s * 0.252, y - 0.03, -0.39), ORANGE, (0, R(90), 0), seg=10, bevel=0)
        with at((s * 0.17, -0.78, 0.42)):                                                                           # engines by the tail
            cyl(0.08, 0.36, (0, -0.16, 0), COPPER, FWD, seg=16, bevel=0.012); cyl(0.084, 0.02, (0, -0.08, 0), BLACK, FWD, seg=16, bevel=0); cyl(0.084, 0.02, (0, 0.1, 0), BLACK, FWD, seg=16, bevel=0); cyl(0.06, 0.006, (0, 0.2, 0), "soot", FWD, seg=14, bevel=0)
            pipe([(0, -0.14, 0.03), (s * 0.03, -0.2, 0.08), (s * 0.05, -0.24, 0.2)], 0.034, BLACK, 10)
        with at((s * 0.24, -0.9, 0.2), 0):
            spike(0.16, 0.014)
    side([(1.0, .1), (.66, .2), (.68, .46), (.76, .5), (.9, .5), (.96, .4)], 0.17, (0, 0, 0), OXIDE, bevel=0.012)              # pylons
    side([(.99, .3), (.965, .4), (.9, .505), (.84, .505), (.91, .38), (.94, .28)], 0.176, (0, 0, 0), ORANGE, bevel=0)
    side([(-.5, .24), (-1.02, .2), (-1.14, .64), (-1.02, .7), (-.74, .7), (-.66, .6)], 0.17, (0, 0, 0), OXIDE, bevel=0.012)
    side([(-1.03, .26), (-1.145, .64), (-1.02, .705), (-.94, .705), (-1.04, .58), (-.96, .24)], 0.176, (0, 0, 0), ORANGE, bevel=0)
    for s in (-1, 1):
        with at((s * 0.089, -0.86, 0.48), -90 * s):
            poly(star(0.085), 0.006, (0, 0, 0), "marking", bevel=0)
    cyl(0.055, 0.06, (0, 0.82, 0.46), BLACK, seg=12, r2=0.035, bevel=0); cyl(0.055, 0.06, (0, -0.86, 0.64), BLACK, seg=12, r2=0.035, bevel=0)
    cyl(0.032, 0.9, (0, -0.42, 0.295), BLACK, FWD, seg=10, bevel=0)                                                       # shaft that couples them
    for y in (-.3, 0, .3):
        box((0.1, 0.05, 0.06), (0, y, 0.265), IRON, bevel=0.005)
    with at((0, -0.965, -0.07), tilt=0):                                                                                # loading ramp
        box((0.3, 0.02, 0.3), (0, 0.02, 0), IRON, (R(16), 0, 0), bevel=0.004)
        for x in (-.09, 0, .09):
            box((0.016, 0.026, 0.27), (x, 0.013, 0.01), BLACK, (R(16), 0, 0), bevel=0)
    box((0.07, 0.03, 0.03), (0, -1.0, 0.24), "beacon", bevel=0.003)


def chinnuk_rotor():
    cyl(0.06, 0.035, (0, 0, -0.01), BLACK, seg=12, bevel=0.004); cyl(0.034, 0.04, (0, 0, 0.022), IRON, seg=10, r2=0.018, bevel=0)
    for k in range(3):
        with at((0, 0, 0.004), 120 * k + 15):
            beam((0, 0, 0), (0.2, 0, 0), 0.015, BLACK, 6)
            box((0.72, 0.085, 0.01), (0.52, 0, -0.005), IRON, (R(5), 0, 0), bevel=0); box((0.09, 0.087, 0.012), (0.82, 0, -0.006), ORANGE, (R(5), 0, 0), bevel=0)


# --- suicide drone ----------------------------------------------------------------

def suicide_drone():
    """An aerial bomb that was given wings and a screw. Its nose is all fuses."""
    lathe([(0, -.44), (.05, -.42), (.09, -.3), (.125, -.05), (.13, .12), (.115, .26), (.07, .36), (.03, .4), (0, .41)], (0, 0, 0), OXIDE, FWD, 20, 30)
    for y, r in ((.2, .125), (-.02, .13), (-.24, .107)):
        cyl(r * 1.03, 0.024, (0, y - .012, 0), BLACK, FWD, seg=20, bevel=0)
    lathe([(.118, .0), (.108, .06), (.112, .062), (.123, .0)], (0, 0.255, 0), "hazard", FWD, 20)
    cyl(0.034, 0.05, (0, 0.39, 0), BRASS, FWD, seg=12, bevel=0.004)
    with at((0, 0.42, 0), tilt=-90):
        spike(0.13, 0.014, BRASS)
    for k in range(5):
        a = R(72 * k + 90)
        with at((0.075 * math.cos(a), 0.345, 0.075 * math.sin(a))):
            cyl(0.012, 0.075, (0, 0, 0), BRASS, FWD, seg=8, bevel=0); ball(0.016, (0, 0.08, 0), "furnace", 8)
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.1, .12), (.62, .0), (.64, -.12), (.1, -.1))][::s], 0.02, (0, 0, -0.01), OXIDE, bevel=0.003)
        prism([(s * a, b) for a, b in ((.5, .028), (.62, .0), (.64, -.12), (.5, -.115))][::s], 0.024, (0, 0, -0.012), ORANGE, bevel=0)
        for y in (.05, -.06):
            beam((s * 0.1, y, 0.085), (s * 0.42, y - 0.02, 0.008), 0.006, BLACK, 4)
        side([(.02, -.02), (-.13, -.02), (-.18, .1), (-.1, .09)], 0.014, (s * 0.635, 0, 0), BLACK, bevel=0.002)
        prism([(s * a, b) for a, b in ((.05, -.3), (.24, -.36), (.25, -.44), (.05, -.42))][::s], 0.014, (0, 0, -0.007), ORANGE, bevel=0.002)
        with at((s * 0.128, 0.06, 0.02), -90 * s, tilt=8):
            poly(star(0.055), 0.006, (0, 0, 0), "marking", bevel=0)
    side([(-.28, .06), (-.43, .04), (-.5, .22), (-.41, .22)], 0.014, (0, 0, 0), ORANGE, bevel=0.002)
    side([(-.28, -.06), (-.43, -.04), (-.47, -.17), (-.4, -.17)], 0.014, (0, 0, 0), ORANGE, bevel=0.002)
    with at((0, -0.02, 0.12)):                                                                                       # motor on its back
        box((0.09, 0.2, 0.05), (0, 0, 0), IRON, bevel=0.006)
        for k in range(4):
            cyl(0.012, 0.045, (0.035 if k % 2 else -0.035, -0.06 + 0.04 * k, 0.045), BLACK, seg=8, bevel=0)
        with at((0, 0.09, 0.02)):
            lantern(0.02)


def suicide_drone_rotor():
    """Pushes from behind, turning about the way it flies."""
    lathe([(.03, -.03), (.026, .01), (0, .04)], (0, 0, 0), BRASS, (R(90), 0, 0), 10)
    for k in range(4):
        a = R(90 * k)
        beam((0, 0, 0), (0.17 * math.sin(a), 0, 0.17 * math.cos(a)), 0.014, WOOD, 4)


# --- zeppelin ---------------------------------------------------------------------

def zeppelin():
    """A ribbed airship with an armoured keel; what it drops comes from z = -0.75."""
    out = [(-2.15, .02), (-2.05, .13), (-1.75, .3), (-1.2, .5), (-.5, .62), (.3, .64), (1.0, .56), (1.55, .4), (1.9, .22), (2.05, .1), (2.1, .02)]

    def r_at(y):
        (ya, ra), (yb, rb) = next((p, q) for p, q in zip(out, out[1:]) if p[0] <= y <= q[0])
        return ra + (rb - ra) * (y - ya) / (yb - ya)
    lathe([(r, y) for y, r in out], (0, 0, 0), "greatcoat", FWD, 16, 12)                                                      # doped cloth
    for y in (-1.75, -1.35, -.95, -.55, -.15, .25, .65, 1.05, 1.45, 1.75):
        cyl(r_at(y) * 1.012, 0.034, (0, y - .017, 0), BLACK if round(y * 100) % 20 else ORANGE, FWD, seg=16, bevel=0)
    for k in range(16):                                                                                                      # ribs along it
        a = R(22.5 * k)
        for (ya, ra), (yb, rb) in zip(out[1:], out[2:-1]):
            beam((ra * 1.006 * math.cos(a), ya, ra * 1.006 * math.sin(a)), (rb * 1.006 * math.cos(a), yb, rb * 1.006 * math.sin(a)), 0.011, BLACK, 4)
    lathe([(.24, 1.86), (.115, 2.06), (.06, 2.12), (0, 2.13)], (0, 0, 0), COPPER, FWD, 16)
    with at((0, 2.1, 0), tilt=-90):
        spike(0.34, 0.03)
    for s in (-1, 1):
        for i, y in enumerate((-.5, .05, .6)):                                                                                 # armour over its flanks
            for j, a in enumerate((28, -4)):
                with at((s * r_at(y) * math.cos(R(a)), y, r_at(y) * math.sin(R(a))), -90 * s, tilt=a):
                    box((0.5, 0.05, 0.24), (0, -0.012, 0), OXIDE, bevel=0.01); riveted(0.47, 0.23, 2, 1, OXIDE, 5 + i + 2 * j)
        with at((s * 0.6, 0.05, 0.32), -90 * s, tilt=30):
            poly(star(0.21), 0.04, (0, 0.02, 0), ORANGE, bevel=0.004); poly(star(0.12), 0.05, (0, 0.025, 0), "marking", bevel=0)
        beam((s * 0.56, -0.15, -0.3), (s * 0.94, -0.2, -0.4), 0.026, BLACK, 6); beam((s * 0.6, -0.15, -0.1), (s * 0.94, -0.2, -0.36), 0.018, BLACK, 6)            # engines
        with at((s * 0.95, -0.2, -0.4)):
            with at((0, -0.24, 0)):
                vessel(0.105, 0.46, COPPER, 3)
            torus(0.25, 0.017, (0, -0.31, 0), BLACK, (R(90), 0, 0), 26)
            for k in range(4):
                a = R(90 * k + 45)
                beam((0, -0.22, 0), (0.25 * math.cos(a), -0.31, 0.25 * math.sin(a)), 0.009, BLACK, 4)
            with at((0, 0.05, 0.08)):
                funnel(0.036, 0.2)
            with at((0, 0.23, 0)):
                lantern(0.04)
    for k in range(4):                                                                                                       # fins
        with at((0, 0, 0), lean=90 * k + 45):
            side([(-1.1, .46), (-1.75, .24), (-2.2, .2), (-2.4, .78), (-2.1, .86), (-1.72, .74)], 0.035, (0, 0, 0), OXIDE, bevel=0.006)
            side([(-2.02, .32), (-2.2, .28), (-2.4, .78), (-2.1, .86)], 0.042, (0, 0, 0), ORANGE, bevel=0)
            for y in (-1.45, -1.8):
                beam((0, y, .4), (0, y - .2, .79), 0.014, BLACK, 5)
            with at((0, -2.24, 0.8)):
                spike(0.2, 0.02)
    # The gondola under it.
    car = [(-.95, [(.06, -.72), (.12, -.62), (.12, -.52)]), (-.75, [(.12, -.79), (.19, -.66), (.17, -.5)]), (.75, [(.12, -.79), (.19, -.66), (.17, -.5)]), (1.05, [(.05, -.7), (.1, -.62), (.1, -.52)])]
    facet(car, IRON, 0.01)
    ribbed(car, (-.62, -.34, .34, .62), grow=1.015)
    for s in (-1, 1):
        for i in range(7):
            if i in (2, 3, 4):
                continue
            with at((s * 0.187, 0.66 - 0.22 * i, -0.645), -90 * s, tilt=0):
                box((0.12, 0.012, 0.085), (0, 0, 0), BLACK, bevel=0); box((0.095, 0.018, 0.06), (0, 0, 0.0125), AMBER, bevel=0)
        with at((s * 0.18, 0, -0.71), -90 * s, tilt=-12):
            riveted(0.62, 0.17, 3, 1, OXIDE, 11 + s)
        for y in (-.7, .7):
            beam((s * 0.16, y, -0.55), (s * 0.34, y, -0.38), 0.014, BLACK, 5)
    facet([(1.06, [(.045, -.685), (.085, -.62), (.08, -.56)]), (.88, [(.105, -.72), (.158, -.635), (.142, -.55)])], AMBER, 0)
    for x in (-.075, 0, .075):
        beam((x, 1.07, -.68 + abs(x)), (x * 1.6, .88, -.54), 0.008, BLACK, 4)
    box((0.2, 0.5, 0.02), (0, 0, -0.798), "soot", bevel=0)                                                                   # bomb hatch, three canisters showing
    for y in (-.16, 0, .16):
        cyl(0.05, 0.2, (-0.1, y, -0.79), COPPER, (0, R(90), 0), seg=14, bevel=0.01); cyl(0.052, 0.025, (-0.012, y, -0.79), "furnace", (0, R(90), 0), seg=14, bevel=0)
    for s in (-1, 1):
        box((0.02, 0.5, 0.12), (s * 0.13, 0, -0.9), OXIDE, (0, R(-14 * s), 0), bevel=0.003)
    for x, y in ((0, .5), (0, -.5)):
        with at((x, y, -0.79), tilt=180):
            spike(0.13, 0.016)
    with at((0, 0.98, -0.74)):
        lantern(0.05)
    for y in (-.9, .3, 1.1):
        with at((0, y, r_at(y) - 0.01)):
            spike(0.24, 0.022)


def zeppelin_rotor():
    """Pushes from behind the engine, turning about the way it flies."""
    lathe([(.045, -.04), (.04, .02), (0, .07)], (0, 0, 0), BRASS, (R(90), 0, 0), 12)
    for k in range(4):
        a = R(90 * k)
        beam((0, 0, 0), (0.235 * math.sin(a), 0, 0.235 * math.cos(a)), 0.022, WOOD, 4)


# --- jammer -----------------------------------------------------------------------

def jammer():
    """A coil in a cage under four small rotors, with a dish on every side of it."""
    prism(octagon(0.17), 0.07, (0, 0, -0.04), IRON, octagon(0.15), bevel=0.006)
    prism(octagon(0.2), 0.02, (0, 0, -0.05), BLACK, bevel=0.003); prism(octagon(0.15), 0.02, (0, 0, 0.03), ORANGE, bevel=0.003)
    for i in range(7):                                                                                                      # the coil
        torus(0.085 - 0.004 * i, 0.017, (0, 0, 0.075 + 0.036 * i), COPPER, seg=22)
    cyl(0.055, 0.28, (0, 0, 0.05), BLACK, seg=14, bevel=0)
    ball(0.085, (0, 0, 0.385), BRASS, 18); torus(0.115, 0.013, (0, 0, 0.36), AMBER, seg=26)
    with at((0, 0, 0.46)):
        spike(0.24, 0.018)
    for k in range(4):
        with at((0, 0, 0), 90 * k + 45):
            for dz in (.02, -.05):
                beam((0, 0.13, dz), (0, 0.46, 0.05), 0.012, BLACK, 5)
            hoop(0, 0.48, 0.07, 0.17, 3, 90)
        with at((0, 0, -0.1), 90 * k):                                                                                      # dishes below
            beam((0, 0.05, 0.02), (0, 0.19, -0.02), 0.014, BLACK, 5)
            lathe([(.015, .0), (.075, .02), (.118, .062), (.124, .06), (.08, .008), (.02, -.014)], (0, 0.19, -0.02), COPPER, (R(-100), 0, 0), 20)
            beam((0, 0.19, -0.02), (0, 0.28, -0.035), 0.006, BLACK, 4); ball(0.017, (0, 0.285, -0.036), AMBER, 8)
        with at((0, 0, 0), 90 * k):
            beam((0, 0.15, 0.03), (0, 0.13, 0.3), 0.008, BLACK, 4); beam((0, 0.13, 0.3), (0, 0.05, 0.38), 0.008, BLACK, 4)
    lathe([(.12, 0), (.1, -.09), (.05, -.16), (0, -.17)], (0, 0, -0.05), IRON, seg=16)
    cyl(0.04, 0.03, (0, 0, -0.235), "beacon", seg=12, bevel=0.004)


def jammer_rotor():
    screw(0.155, 3, 0.045, WOOD, ORANGE)


WINGS = {
    "gatling_drone": gatling_drone, "gatling_drone_rotor": gatling_drone_rotor, "chinnuk": chinnuk, "chinnuk_rotor": chinnuk_rotor, "suicide_drone": suicide_drone,
    "suicide_drone_rotor": suicide_drone_rotor, "zeppelin": zeppelin, "zeppelin_rotor": zeppelin_rotor, "jammer": jammer, "jammer_rotor": jammer_rotor,
}
