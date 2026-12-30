"""NeoAlliance aircraft: faceted armour, ducted fans and blue light. The parts are
alliance.py's, which takes these into its set.

Rotors are placed by `attachments` in units.rs and `PARTS` in make_icons.py.
"""
from alliance import *

VIOLET = "glow_violet"


def shroud(x, y, z, r, h, t=0.03, struts=3, mat=ARMOUR, lit=GLOW, turn=0):
    """A fan's ring, its hub held by struts; the rotor goes in at z + h * 0.6."""
    duct(r, h, t, (x, y, z), mat)
    torus(r - t * 0.45, 0.006, (x, y, z + h * 0.98), lit, seg=32)
    for k in range(struts):
        a = R(360 / struts * k + turn)
        beam((x, y, z + h * 0.3), (x + (r - t * 0.6) * math.cos(a), y + (r - t * 0.6) * math.sin(a), z + h * 0.3), 0.009, "metal", 5)
    cyl(r * 0.16, h * 0.4, (x, y, z + h * 0.1), "dark", seg=12, bevel=0.003)


def blades(r, n, w, mat="dark", tip=None, pitch=16):
    """A flat rotor of radius r about the origin."""
    cyl(r * 0.17, 0.03, (0, 0, -0.012), "metal", seg=12, bevel=0.003)
    for k in range(n):
        with at((0, 0, 0), 360 / n * k):
            box((r * 0.84, w, 0.007), (r * 0.55, 0, 0), mat, (R(pitch), 0, 0), bevel=0)
            if tip:
                box((r * 0.1, w * 1.02, 0.009), (r * 0.9, 0, 0), tip, (R(pitch), 0, 0), bevel=0)


# --- helix ------------------------------------------------------------------------

def helix():
    """Flying APC: a slab-sided hold with open doors, between four ducted fans. The
    chin gun's muzzle is 1.0 forward at z = -0.2."""
    hull = [(-.86, [(.1, -.08), (.17, .06), (.12, .18)]), (-.62, [(.17, -.17), (.25, .03), (.18, .25)]), (.42, [(.18, -.19), (.27, .02), (.19, .27)]), (.72, [(.14, -.17), (.21, -.01), (.13, .17)]), (.95, [(.06, -.12), (.1, -.05), (.06, .01)])]
    facet(hull, ARMOUR, 0.012)
    facet([(.955, [(.055, -.055), (.057, .0)]), (.73, [(.16, .02), (.12, .175)]), (.5, [(.2, .1), (.165, .262)])], GLASS, 0)                       # canopy
    for s in (-1, 1):
        beam((s * .055, .957, .0), (s * .125, .73, .177), 0.008, "dark", 4)
        beam((s * .125, .73, .177), (s * .168, .5, .265), 0.008, "dark", 4)
        beam((s * .165, .735, .02), (s * .205, .5, .1), 0.008, "dark", 4)
        with at((s * 0.232, -0.1, -0.13), -90 * s, tilt=1):                                                 # open door
            box((0.5, 0.03, 0.31), (0, 0, 0), "dark", bevel=0.004)
            box((0.44, 0.034, 0.25), (0, 0.0, 0.03), "soot", bevel=0)
            box((0.44, 0.036, 0.012), (0, 0.001, 0.272), GLOW, bevel=0)
            box((0.5, 0.06, 0.02), (0, 0.02, -0.012), "metal", bevel=0.003)
            for x in (-.12, .12):
                box((0.012, 0.04, 0.25), (x, 0, 0.03), "metal", bevel=0)
            box((0.24, 0.02, 0.3), (-0.4 * s, 0.03, 0.0), ARMOUR, bevel=0.006)                               # it slides back
            box((0.13, 0.022, 0.05), (-0.4 * s, 0.032, 0.16), GLASS, bevel=0)
        side([(-.62, .03), (.45, .02), (.5, .06), (-.6, .075)], 0.02, (s * 0.262, 0, 0), BLUE, bevel=0.002)
        for y in (.46, -.62):                                                                                # arms and fans
            prism([(s * a, b) for a, b in ((.18, y + .11), (.42, y + .06), (.42, y - .06), (.18, y - .11))][::s], 0.05, (0, 0, 0.1), GREY, bevel=0.006)
            shroud(s * 0.68, y, 0.03, 0.3, 0.17, 0.035, turn=30)
            for k in range(6):
                with at((s * 0.68, y, 0.04), 60 * k):
                    with at((0, 0.292, 0)):
                        box((0.16, 0.026, 0.13), (0, 0, 0), BLUE if (y > 0) == (k in (0, 1, 5)) else ARMOUR, bevel=0.005)
            box((0.03, 0.016, 0.016), (s * 0.975, y, 0.12), "beacon_ok" if s > 0 else "beacon", bevel=0)
        side([(.36, -.17), (.3, -.17), (.22, -.36), (.34, -.36)], 0.03, (s * 0.15, 0, 0), "metal", bevel=0.003)                     # legs
        side([(-.5, -.15), (-.56, -.15), (-.62, -.36), (-.5, -.36)], 0.03, (s * 0.15, 0, 0), "metal", bevel=0.003)
        for y in (.28, -.56):
            box((0.07, 0.17, 0.024), (s * 0.15, y, -0.378), "rubber", bevel=0.005)
        with at((s * 0.1, -0.35, 0.262)):
            box((0.13, 0.32, 0.05), (0, 0, -0.012), GREY, bevel=0.008)
            for i in range(4):
                box((0.1, 0.03, 0.01), (0, -0.11 + 0.07 * i, 0.038), "soot", bevel=0)
        side([(-.7, .16), (-.92, .15), (-1.06, .46), (-.94, .47)], 0.026, (s * 0.12, 0, 0), ARMOUR, bevel=0.004)                    # fins
        side([(-.945, .39), (-1.028, .39), (-1.06, .46), (-.94, .47)], 0.03, (s * 0.12, 0, 0), BLUE, bevel=0)
    box((0.16, 0.24, 0.05), (0, 0.16, 0.262), GREY, bevel=0.008)
    prism(rect(0.09, 0.14, 0.02), 0.012, (0, 0.16, 0.312), GLOW, bevel=0)
    with at((0, 0, 0.27)):
        with at((0.12, 0.02, 0)):
            beam((0, 0, 0), (0.01, -0.05, 0.2), 0.004, "dark", 4)
    with at((0, -0.862, -0.02)):                                                                              # ramp
        box((0.2, 0.02, 0.15), (0, 0, 0), GREY, (R(-10), 0, 0), bevel=0.004); box((0.14, 0.024, 0.014), (0, 0, 0.12), "beacon", bevel=0)
    ball(0.06, (0, 0.74, -0.17), "dark", 14)
    for x in (-.018, .018):
        cyl(0.011, 0.27, (x, 0.74, -0.2), "metal", FWD, seg=8, bevel=0)
    box((0.06, 0.03, 0.024), (0, 0.97, -0.212), "dark", bevel=0.003)


def helix_rotor():
    blades(0.255, 5, 0.075, "dark", BLUE)


# --- drones -----------------------------------------------------------------------

def rocket_drone():
    """A flat arrowhead with two fans in it and a box of rockets on either side; they
    leave 0.32 forward, 0.4 out, at z = -0.1."""
    facet([(.62, [(.02, -.03), (.035, -.01), (.02, .01)]), (.34, [(.07, -.09), (.12, -.01), (.07, .07)]), (-.12, [(.09, -.1), (.15, .0), (.09, .1)]), (-.44, [(.05, -.05), (.09, .01), (.05, .07)])], ARMOUR, 0.008)
    facet([(.58, [(.022, -.0), (.018, .014)]), (.38, [(.07, .03), (.045, .073)]), (.2, [(.07, .05), (.05, .083)])], BLUE, 0)
    box((0.05, 0.03, 0.024), (0, 0.52, -0.055), "dark", bevel=0.003); box((0.032, 0.012, 0.012), (0, 0.535, -0.05), GLOW, bevel=0)
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.1, .3), (.24, .2), (.5, .02), (.52, -.16), (.3, -.34), (.08, -.3))][::s], 0.05, (0, 0, -0.015), GREY, bevel=0.008)
        cyl(0.178, 0.054, (s * 0.31, -0.06, -0.017), "soot", seg=28, bevel=0)
        shroud(s * 0.31, -0.06, -0.025, 0.185, 0.1, 0.022, turn=90)
        prism([(s * a, b) for a, b in ((.44, .06), (.6, -.12), (.6, -.24), (.5, -.2))][::s], 0.03, (0, 0, 0.0), BLUE, bevel=0.004)
        with at((s * 0.4, 0.0, -0.1), tilt=2):                                                                                       # rockets
            prism(rect(0.17, 0.13, 0.02), 0.42, (0, -0.2, 0), ARMOUR, None, FWD, bevel=0.006)
            prism(rect(0.176, 0.136, 0.022), 0.03, (0, 0.1, 0), BLUE, None, FWD, bevel=0)
            for i in range(3):
                for j in range(2):
                    p = (-0.052 + 0.052 * i, 0.222, -0.028 + 0.056 * j)
                    cyl(0.021, 0.006, (p[0], 0.217, p[2]), "soot", FWD, seg=12, bevel=0)
                    lathe([(0.015, -0.02), (0.015, 0.012), (0.007, 0.036), (0, 0.044)], p, "marking" if j else BLUE, FWD, 10)
            for i in range(3):
                cyl(0.018, 0.01, (-0.052 + 0.052 * i, -0.208, 0), "soot", FWD, seg=10, bevel=0)
        side([(-.3, .06), (-.44, .05), (-.52, .25), (-.43, .26)], 0.02, (s * 0.075, 0, 0), ARMOUR, bevel=0.003)
        beam((s * 0.09, -0.3, 0.17), (s * 0.02, -0.3, 0.09), 0.006, "dark", 4)
        with at((s * 0.12, -0.42, 0.0)):
            prism(rect(0.07, 0.05, 0.012), 0.05, (0, 0.02, 0), "dark", None, (R(90), 0, 0), bevel=0.003); box((0.05, 0.008, 0.028), (0, -0.032, -0.014), GLOW, bevel=0)
    with at((0, -0.1, 0.1)):
        box((0.09, 0.2, 0.024), (0, 0, -0.01), GREY, bevel=0.005); box((0.02, 0.15, 0.008), (0, 0, 0.014), GLOW, bevel=0)


def rocket_drone_rotor():
    blades(0.155, 4, 0.06)


def recon_drone():
    """Long thin wings on a slim body that is mostly sensor."""
    facet([(.46, [(.03, -.035), (.05, .0), (.03, .03)]), (.26, [(.055, -.06), (.085, .01), (.05, .075)]), (-.1, [(.05, -.05), (.075, .01), (.045, .06)]), (-.5, [(.02, -.01), (.035, .015), (.02, .04)])], ARMOUR, 0.006)
    ball(0.062, (0, 0.34, -0.075), "dark", 18)
    with at((0, 0.34, -0.075), tilt=-28):
        cyl(0.036, 0.034, (0, 0.036, 0), "metal", FWD, seg=16, bevel=0.003); cyl(0.027, 0.006, (0, 0.068, 0), GLOW, FWD, seg=14, bevel=0)
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.05, .14), (.3, .1), (.92, -.04), (.94, -.1), (.3, -.04), (.05, -.06))][::s], 0.018, (0, 0, 0.055), ARMOUR, bevel=0.003)
        prism([(s * a, b) for a, b in ((.78, -.008), (.92, -.04), (.94, -.1), (.8, -.082))][::s], 0.022, (0, 0, 0.053), BLUE, bevel=0)
        prism([(s * a, b) for a, b in ((.16, .06), (.7, -.02), (.7, -.045), (.16, .02))][::s], 0.003, (0, 0, 0.074), "solar", bevel=0)
        side([(-.08, 0), (-.12, 0), (-.13, .09), (-.1, .09)], 0.01, (s * 0.928, 0, 0.06), ARMOUR, bevel=0)
        beam((s * 0.02, -0.46, 0.02), (s * 0.19, -0.56, 0.18), 0.014, ARMOUR, 4)                                                         # split tail
        box((0.014, 0.05, 0.016), (s * 0.193, -0.56, 0.182), "beacon_ok" if s > 0 else "beacon", bevel=0)
        beam((s * 0.03, 0.44, 0.0), (s * 0.05, 0.62, 0.01), 0.004, "metal", 4)
    with at((0, 0.02, 0.075)):                                                                                                         # turning eye on its back
        cyl(0.05, 0.02, (0, 0, 0), "dark", seg=14, bevel=0.002); dome(0.055, 0.045, (0, 0, 0.018), GREY, 16); torus(0.055, 0.005, (0, 0, 0.022), GLOW, seg=20)
    cyl(0.03, 0.03, (0, -0.53, 0.015), "dark", FWD, seg=12, bevel=0.003)


def recon_drone_rotor():
    """Pushes from behind, turning about the way it flies."""
    cyl(0.018, 0.04, (0, -0.02, 0), "metal", FWD, seg=10, bevel=0)
    for k in range(3):
        a = R(120 * k)
        beam((0, 0, 0), (0.16 * math.sin(a), 0, 0.16 * math.cos(a)), 0.012, "dark", 4)


def plasma_drone():
    """A cannon with a reactor behind it, hung between two big slanted fans. The muzzle
    is 0.62 forward at z = -0.16."""
    facet([(.36, [(.07, -.09), (.12, .0), (.07, .09)]), (.12, [(.12, -.15), (.19, .0), (.12, .16)]), (-.3, [(.12, -.14), (.18, .01), (.11, .17)]), (-.52, [(.06, -.06), (.1, .02), (.06, .1)])], ARMOUR, 0.01)
    side([(.36, .05), (.1, .15), (-.24, .16), (-.3, .2), (.1, .2), (.3, .1)], 0.08, (0, 0, 0), BLUE, bevel=0.004)
    with at((0, 0.355, 0.015)):
        box((0.12, 0.02, 0.05), (0, 0, 0), "dark", bevel=0.004); box((0.09, 0.024, 0.014), (0, 0.001, 0.018), GLOW, bevel=0)
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.14, .12), (.34, .06), (.34, -.14), (.14, -.24))][::s], 0.06, (0, 0, 0.02), GREY, bevel=0.007)
        with at((s * 0.54, -0.04, 0.0), lean=-9 * s):
            shroud(0, 0, 0, 0.25, 0.14, 0.03, 4, lit=VIOLET, turn=45)
            for k in range(8):
                with at((0, 0, 0.012), 45 * k):
                    with at((0, 0.244, 0)):
                        box((0.11, 0.024, 0.1), (0, 0, 0), BLUE if k in (0,) else ARMOUR, bevel=0.004)
        side([(.02, -.08), (.62, -.12), (.64, -.16), (.6, -.2), (.02, -.24)], 0.03, (s * 0.055, 0, 0), GREY, bevel=0.005)                     # rails
        with at((s * 0.12, -0.36, 0.02)):
            cyl(0.045, 0.2, (0, -0.02, 0), "dark", (R(90), 0, 0), seg=12, bevel=0.004)
            for y in (-0.06, -0.12, -0.18):
                cyl(0.048, 0.014, (0, y, 0), VIOLET, (R(90), 0, 0), seg=12, bevel=0)
        pipe([(s * 0.1, -0.2, -0.12), (s * 0.12, -0.05, -0.2), (s * 0.075, 0.08, -0.18)], 0.014, "metal", 8)
    cyl(0.026, 0.46, (0, 0.1, -0.16), VIOLET, FWD, seg=10, bevel=0)
    for y in (0.14, 0.28, 0.42):
        prism(rect(0.17, 0.14, 0.03), 0.035, (0, y, -0.16), "dark", None, FWD, bevel=0.004); prism(rect(0.178, 0.148, 0.032), 0.01, (0, y + 0.012, -0.16), VIOLET, None, FWD, bevel=0)
    ball(0.1, (0, -0.12, 0.13), VIOLET, 20)                                                                                              # what drives it all
    for k in range(3):
        torus(0.108, 0.01, (0, -0.12, 0.13), "dark", (R(90), 0, R(60 * k)), 24)


def plasma_drone_rotor():
    blades(0.21, 6, 0.06, "dark", VIOLET)


# --- bomber -----------------------------------------------------------------------

def bomber():
    """A long needle in a cranked delta, with four square jets under it."""
    facet([(1.5, [(.008, -.008), (.014, .0), (.008, .008)]), (1.02, [(.05, -.05), (.075, .0), (.045, .05)]), (.5, [(.075, -.08), (.12, .0), (.07, .1)]), (-.5, [(.085, -.08), (.14, .0), (.08, .1)]), (-1.05, [(.04, -.03), (.07, .01), (.035, .06)])], ARMOUR, 0.008)
    facet([(1.12, [(.045, .02), (.026, .044)]), (.94, [(.062, .035), (.042, .088)]), (.72, [(.075, .05), (.048, .098)]), (.5, [(.07, .07), (.04, .098)])], GLASS, 0)
    for s in (-1, 1):
        w = [(.06, 1.0), (.2, .35), (.52, -.12), (1.1, -.72), (1.13, -.92), (.7, -.86), (.42, -1.0), (.06, -.94)]
        in_ = [(.06, .92), (.17, .32), (.48, -.16), (1.08, -.74), (1.1, -.9), (.7, -.83), (.42, -.96), (.06, -.9)]
        prism([(s * a, b) for a, b in w][::s], 0.045, (0, 0, -0.035), ARMOUR, [(s * a, b) for a, b in in_][::s], bevel=0.005)
        prism([(s * a, b) for a, b in ((.9, -.5), (1.1, -.72), (1.13, -.92), (.94, -.89))][::s], 0.05, (0, 0, -0.0375), BLUE, bevel=0)
        prism([(s * a, b) for a, b in ((.21, .3), (.5, -.13), (.88, -.52), (.85, -.55), (.47, -.18), (.19, .23))][::s], 0.006, (0, 0, 0.008), BLUE, bevel=0)
        prism([(s * a, b) for a, b in ((.44, -.86), (.88, -.78), (.9, -.87), (.72, -.845), (.44, -.97))][::s], 0.012, (0, 0, 0.004), GREY, bevel=0)                 # flaps
        side([(-.6, .03), (-.98, .03), (-1.16, .34), (-1.0, .35)], 0.024, (s * 0.3, 0, 0), ARMOUR, bevel=0.004)
        side([(-.955, .25), (-1.11, .25), (-1.16, .34), (-1.0, .35)], 0.028, (s * 0.3, 0, 0), BLUE, bevel=0)
        box((0.012, 0.05, 0.012), (s * 0.3, -1.08, 0.355), "beacon", bevel=0)
        side([(-.02, -.03), (.06, -.13), (-.92, -.12), (-.98, -.03)], 0.24, (s * 0.24, 0, 0), GREY, bevel=0.008)                                                   # jets
        with at((s * 0.24, 0.03, -0.083), tilt=-40):
            box((0.2, 0.02, 0.085), (0, 0, -0.045), "soot", bevel=0)
        for x in (-.055, .055):
            with at((s * 0.24 + x, -0.94, -0.075)):
                prism(rect(0.095, 0.08, 0.018), 0.08, (0, 0, 0), "dark", rect(0.08, 0.064, 0.014), (R(90), 0, 0), bevel=0.003)
                prism(rect(0.07, 0.054, 0.012), 0.008, (0, -0.076, 0), GLOW, None, (R(90), 0, 0), bevel=0)
        for y in (.1, -.18, -.46):
            box((0.06, 0.012, 0.004), (s * 0.1, y, 0.098), "dark", bevel=0)
        box((0.02, 0.05, 0.016), (s * 1.125, -0.82, -0.015), "beacon_ok" if s > 0 else "beacon", bevel=0)
    with at((0, -0.12, -0.092)):                                                                                                         # bomb bay
        box((0.13, 0.7, 0.012), (0, 0, 0), "soot", bevel=0)
        for i in range(5):
            lathe([(0, -.05), (.03, -.03), (.034, .02), (.02, .05), (0, .06)], (0, -.27 + .135 * i, 0.0), "marking" if i % 2 else BLUE, FWD, 12)
        for s in (-1, 1):
            box((0.012, 0.7, 0.07), (s * 0.075, 0, -0.05), ARMOUR, (0, R(-16 * s), 0), bevel=0.002)
    stencil("07", 0.12, "marking", (0.0, -0.36, 0.104), (0, 0, 0), 180)


WINGS = {
    "helix": helix, "helix_rotor": helix_rotor, "rocket_drone": rocket_drone, "rocket_drone_rotor": rocket_drone_rotor, "recon_drone": recon_drone,
    "recon_drone_rotor": recon_drone_rotor, "plasma_drone": plasma_drone, "plasma_drone_rotor": plasma_drone_rotor, "bomber": bomber,
}
