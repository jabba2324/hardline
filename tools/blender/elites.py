"""What an academy unlocks: the kit of the soldiers of the second and third tier, and
the two that are more machine than man. men.py dresses the others; the axes and lengths
are as there."""
import men
from men import AMBER, ARMOUR, BLACK, BLUE, BRASS, COPPER, FORWARD, GLOW, GREY, IRON, ORANGE, OXIDE, WOOD, between, limb, man, on, shell, star
from details import *

VIOLET, GREEN, RED = "glow_violet", "glow_green", "furnace"


def cross(size, thick, loc, mat, rot=(0, 0, 0)):
    a, b = size, size * 0.36
    poly([(-b, a), (b, a), (b, b), (a, b), (a, -b), (b, -b), (b, -a), (-b, -a), (-b, -b), (-a, -b), (-a, b), (-b, b)], thick, loc, mat, rot, bevel=0)


# --- NeoAlliance: weapons, from the grip ------------------------------------------

def rail_rifle():
    """As long as the man is tall: two rails with light between them."""
    side([(-.36, -.03), (-.36, .085), (-.24, .1), (-.06, .085), (-.06, .02), (-.2, .015), (-.27, -.03)], 0.046, (0, 0, 0), GREY, bevel=0.006)
    side([(-.1, .015), (-.1, .1), (.2, .11), (.32, .09), (.32, .035), (.1, .02)], 0.054, (0, 0, 0), ARMOUR, bevel=0.005)
    side([(-.02, .02), (.022, .02), (.006, -.085), (-.036, -.085)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    box((0.06, 0.12, 0.012), (0, 0.13, 0.058), GLOW, bevel=0)
    for z in (0.056, 0.094):
        side([(.3, z - .011), (.3, z + .011), (.93, z + .007), (.98, z), (.93, z - .007)], 0.022, (0, 0, 0), GREY, bevel=0.002)
    box((0.008, 0.6, 0.014), (0, 0.62, 0.068), GLOW, bevel=0)
    for y in (0.45, 0.62, 0.79):
        box((0.034, 0.03, 0.062), (0, y, 0.044), ARMOUR, bevel=0.004)
    cyl(0.027, 0.24, (0, -0.05, 0.142), GREY, FORWARD, seg=12, bevel=0.004)                       # sight
    cyl(0.037, 0.07, (0, 0.17, 0.142), "dark", FORWARD, seg=12, bevel=0.005)
    cyl(0.031, 0.004, (0, 0.239, 0.142), GLOW, FORWARD, seg=12, bevel=0)
    for y in (0.0, 0.14):
        box((0.02, 0.03, 0.03), (0, y, 0.1), "dark", bevel=0.003)
    for s in (-1, 1):                                                                              # legs, folded forwards
        beam((s * 0.02, 0.34, 0.03), (s * 0.03, 0.56, 0.012), 0.006, "dark", 5)


def machine_pistol():
    """The jet trooper's gun: short, with two barrels over each other and a drum."""
    side([(-.25, .0), (-.25, .085), (-.1, .105), (.14, .105), (.26, .08), (.26, .03), (.06, .012), (-.1, .012)], 0.06, (0, 0, 0), ARMOUR, bevel=0.006)
    side([(-.02, .02), (.022, .02), (.006, -.085), (-.036, -.085)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    cyl(0.055, 0.05, (-0.025, 0.12, -0.02), GREY, (0, R(90), 0), seg=8, bevel=0.005)
    cyl(0.03, 0.056, (-0.028, 0.12, -0.02), GLOW, (0, R(90), 0), seg=8, bevel=0)
    cyl(0.03, 0.18, (0, 0.24, 0.06), GREY, FORWARD, seg=8, bevel=0.004)
    for z in (0.056, 0.09):
        cyl(0.013, 0.26, (0, 0.38, z), "metal", FORWARD, seg=8, bevel=0)
    cyl(0.026, 0.05, (0, 0.61, 0.074), "dark", FORWARD, seg=8, bevel=0.004)
    box((0.066, 0.1, 0.012), (0, 0.04, 0.07), BLUE, bevel=0)
    box((0.03, 0.1, 0.03), (0, 0.02, 0.112), GREY, bevel=0.004)


def silenced():
    """The commando's: black, with a fat silencer."""
    side([(-.29, .0), (-.29, .08), (-.2, .095), (.12, .095), (.2, .08), (.2, .035), (.06, .012), (-.2, -.02)], 0.048, (0, 0, 0), "dark", bevel=0.005)
    side([(-.02, .02), (.022, .02), (.006, -.085), (-.036, -.085)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    side([(.03, .02), (.08, .02), (.11, -.13), (.055, -.13)], 0.026, (0, 0, 0), GREY, bevel=0.004)
    cyl(0.022, 0.16, (0, 0.2, 0.06), GREY, FORWARD, seg=8, bevel=0.003)
    cyl(0.03, 0.27, (0, 0.35, 0.075), "rubber", FORWARD, seg=12, bevel=0.005)
    box((0.036, 0.09, 0.04), (0, 0.03, 0.112), GREY, bevel=0.005)
    box((0.026, 0.006, 0.026), (0, 0.077, 0.118), "relay", bevel=0)


def missile_box():
    """A square launcher longer than a door, with the missile's nose looking out."""
    with at((-0.03, 0, 0.17)):
        box((0.19, 1.05, 0.19), (0, -0.0, -0.095), ARMOUR, bevel=0.02)
        for y in (-0.5, -0.2, 0.3, 0.5):
            box((0.215, 0.06, 0.215), (0, y, -0.1075), GREY, bevel=0.012)
        box((0.2, 0.16, 0.05), (0, 0.05, -0.025), BLUE, bevel=0)
        for s in (-1, 1):
            box((0.196, 0.03, 0.02), (0, -0.05 + 0.18 * s, 0.05), "hazard", bevel=0)
        cyl(0.066, 0.1, (0, 0.5, 0), GREY, FORWARD, seg=14, bevel=0)
        cyl(0.066, 0.13, (0, 0.59, 0), "marking", FORWARD, seg=14, r2=0.012, bevel=0)
        cyl(0.034, 0.066, (0, 0.655, 0), "hazard_red", FORWARD, seg=12, r2=0.008, bevel=0)
        cyl(0.075, 0.05, (0, -0.58, 0), "soot", FORWARD, seg=14, r2=0.06, bevel=0)
        box((0.07, 0.14, 0.09), (-0.13, 0.12, -0.02), GREY, bevel=0.008)                            # its eye
        box((0.05, 0.006, 0.05), (-0.13, 0.193, -0.0), GLOW, bevel=0)
        side([(.24, -.08), (.28, -.08), (.275, -.22), (.245, -.22)], 0.03, (-0.02, 0, 0), "rubber", bevel=0.005)
    side([(-.02, .09), (.022, .09), (.006, -.085), (-.036, -.085)], 0.032, (0, 0, 0), "rubber", bevel=0.005)


def injector():
    """A healing beam: a ring of green light on a white pistol."""
    side([(-.2, .0), (-.2, .07), (.12, .085), (.2, .055), (.2, .01), (.08, -.02), (-.12, -.02)], 0.07, (0, 0, 0), "marking", bevel=0.008)
    side([(-.02, .0), (.022, .0), (.006, -.09), (-.036, -.09)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    cyl(0.028, 0.16, (0, 0.16, 0.03), GREY, FORWARD, seg=10, bevel=0.004)
    cyl(0.022, 0.18, (0, 0.3, 0.03), GREEN, FORWARD, seg=10, r2=0.012, bevel=0)
    for y in (0.34, 0.42):
        torus(0.042, 0.008, (0, y, 0.03), "chrome", (R(90), 0, 0), seg=16)
    for x in (-0.05, 0.05):
        cyl(0.022, 0.13, (x, -0.09, 0.05), GREEN, FORWARD, seg=8, bevel=0)
        cyl(0.026, 0.02, (x, -0.1, 0.05), GREY, FORWARD, seg=8, bevel=0.003)
    cross(0.022, 0.074, (0, 0.05, 0.035), GREEN, (0, 0, R(90)))


# --- NeoAlliance: what is worn ----------------------------------------------------

def pack_sniper():
    with at((0.12, -0.24, 1.0), lean=14):                                                          # spare barrel in its case
        box((0.07, 0.06, 0.62), (0, 0, 0), "rubber", bevel=0.012)
        box((0.076, 0.066, 0.03), (0, 0, 0.44), BLUE, bevel=0)
    for z, w in ((1.42, .36), (1.34, .40), (1.24, .43), (1.12, .45)):                              # ragged half cloak
        taper(w, 0.035, 0.17, (0, -0.215 - (1.42 - z) * 0.12, z - 0.12), "net", (0.88, 0.7), (0, 0.02), bevel=0.004)


def pack_medic():
    for x in (-0.13, 0.13):
        cyl(0.05, 0.3, (x, -0.27, 1.08), GREEN, seg=12, bevel=0)
        for z in (1.06, 1.22, 1.36):
            cyl(0.056, 0.035, (x, -0.27, z), "marking", seg=12, bevel=0.005)
    box((0.17, 0.07, 0.25), (0, -0.265, 1.1), "marking", bevel=0.012)
    cross(0.066, 0.012, (0, -0.305, 1.23), GREEN)
    cross(0.032, 0.012, (0.085, 0.207, 1.33), GREEN)


def pack_jet():
    """Two turbines on short wings."""
    taper(0.2, 0.12, 0.34, (0, -0.21, 1.08), GREY, (0.8, 0.8), bevel=0.012)
    box((0.08, 0.02, 0.18), (0, -0.275, 1.16), GLOW, bevel=0)
    for s in (-1, 1):
        x = s * 0.235
        beam((s * 0.06, -0.22, 1.32), (x, -0.25, 1.32), 0.03, GREY, 6)
        lathe([(.05, -.27), (.075, -.18), (.088, 0), (.085, .14), (.07, .2), (.052, .215), (.045, .2)], (x, -0.255, 1.25), ARMOUR, seg=14)
        cyl(0.052, 0.012, (x, -0.255, 1.44), "soot", seg=12, bevel=0)
        cyl(0.045, 0.06, (x, -0.255, 0.94), GREY, seg=12, r2=0.055, bevel=0)
        cyl(0.036, 0.012, (x, -0.255, 0.93), GLOW, seg=12, bevel=0)
        torus(0.089, 0.009, (x, -0.255, 1.3), BLUE, seg=16)
        prism([(0, .03), (s * .2, -.05), (s * .2, -.11), (0, -.09)][::s], 0.014, (x + s * 0.07, -0.25, 1.26), ARMOUR, bevel=0.003)
        box((0.014, 0.07, 0.03), (x + s * 0.27, -0.33, 1.255), BLUE, bevel=0.002)
    for s in (-1, 1):                                                                              # harness
        sweep([(s * 0.1, 0.2, 1.2), (s * 0.12, 0.19, 1.38), (s * 0.12, 0.08, 1.5), (s * 0.12, -0.12, 1.45)], 0.014, "rubber", 6)


def pack_cruise():
    for x in (-0.075, 0.075):                                                                      # two more
        cyl(0.05, 0.42, (x, -0.24, 0.98), "marking", seg=12, bevel=0)
        cyl(0.05, 0.11, (x, -0.24, 1.4), "hazard_red", seg=12, r2=0.01, bevel=0)
        for a in range(4):
            with at((x, -0.24, 1.0), 45 + a * 90):
                poly([(.04, 0), (.1, -.03), (.1, .03), (.04, .11)], 0.008, (0, 0, 0), GREY, bevel=0)
    for z in (1.08, 1.28):
        box((0.27, 0.125, 0.03), (0, -0.235, z), GREY, bevel=0.006)


def carbine_seal():
    """As the commando's, without the silencer: a short barrel with a guard of light."""
    side([(-.29, .0), (-.29, .08), (-.2, .095), (.12, .095), (.24, .085), (.24, .03), (.06, .012), (-.2, -.02)], 0.052, (0, 0, 0), GREY, bevel=0.005)
    side([(-.02, .02), (.022, .02), (.006, -.085), (-.036, -.085)], 0.032, (0, 0, 0), "rubber", bevel=0.005)
    cyl(0.055, 0.05, (0, 0.1, -0.045), "dark", (0, R(90), 0), seg=14, bevel=0.005)
    side([(-.16, .05), (.18, .05), (.18, .066), (-.16, .066)], 0.056, (0, 0, 0), BLUE, bevel=0)
    cyl(0.02, 0.34, (0, 0.22, 0.062), "dark", FORWARD, seg=8, bevel=0.003)
    for y in (0.3, 0.38, 0.46):
        cyl(0.028, 0.02, (0, y, 0.062), GLOW if y == 0.38 else GREY, FORWARD, seg=8, bevel=0.002)
    box((0.036, 0.09, 0.04), (0, 0.03, 0.095), "dark", bevel=0.005)


def pack_commando():
    for s in (-1, 1):                                                                              # air, and what he is here for
        cyl(0.045, 0.3, (s * 0.06, -0.24, 1.08), "dark", seg=10, bevel=0.012)
        sweep([(s * 0.06, -0.22, 1.42), (s * 0.13, -0.12, 1.52), (s * 0.12, 0.05, 1.55), (s * 0.05, 0.14, 1.58)], 0.014, "rubber", 7)
    box((0.2, 0.05, 0.14), (0, -0.3, 1.12), "hazard", bevel=0.008)
    for x in (-0.055, 0.055):
        box((0.02, 0.056, 0.146), (x, -0.3, 1.117), "rubber", bevel=0)
    box((0.03, 0.01, 0.03), (0, -0.328, 1.2), "relay", bevel=0)
    with at((-0.09, 0.2, 1.24), lean=20):                                                          # a knife across the chest
        box((0.03, 0.022, 0.17), (0, 0, 0), "rubber", bevel=0.004)
        cyl(0.012, 0.075, (0, 0, 0.17), GREY, seg=8, bevel=0.002)


def belt_commando():
    for s in (-1, 1):
        with at((s * 0.19, 0.03, 0.86), s * 90):
            box((0.13, 0.05, 0.1), (0, 0, 0), "hazard", bevel=0.007)
            box((0.02, 0.054, 0.104), (0, 0, -0.002), "rubber", bevel=0)
            box((0.02, 0.01, 0.02), (0.035, 0.026, 0.06), "relay", bevel=0)


def flippers(mat, rib):
    """Short ones, as he runs with them too."""
    for s in ("L", "R"):
        with on(s + "Foot"):
            f = man().rest[s + "Foot"]
            with at((f.x, f.y + 0.1, 0.012)):
                prism([(-.045, -.08), (-.095, .19), (-.03, .215), (.03, .215), (.095, .19), (.045, -.08)][::-1], 0.014, (0, 0, 0), mat, bevel=0.003)
                for x in (-0.05, 0.05):
                    beam((x * 0.7, -0.06, 0.016), (x * 1.5, 0.18, 0.012), 0.007, rib, 5)


def pack_seal():
    """A flat breathing set on his back and its bag across the chest."""
    taper(0.27, 0.1, 0.36, (0, -0.24, 1.06), GREY, (0.8, 0.8), (0, 0.01), 0.03, bevel=0.012)
    box((0.03, 0.012, 0.24), (0, -0.292, 1.12), GLOW, bevel=0)
    for s in (-1, 1):
        cyl(0.034, 0.26, (s * 0.15, -0.2, 1.08), BLUE, seg=12, bevel=0.012)
        sweep([(s * 0.12, -0.2, 1.4), (s * 0.17, -0.08, 1.5), (s * 0.13, 0.07, 1.54), (s * 0.05, 0.14, 1.57)], 0.017, "rubber", 8)
    box((0.21, 0.055, 0.12), (0, 0.215, 1.14), "rubber", bevel=0.016)
    cyl(0.026, 0.012, (0.05, 0.243, 1.2), GLOW, FORWARD, seg=12, bevel=0)
    cyl(0.024, 0.02, (-0.05, 0.24, 1.2), GREY, FORWARD, seg=12, bevel=0.003)


def belt_seal():
    for s in (-1, 1):                                                                              # small torpedoes at his hips
        with at((s * 0.205, 0.0, 0.8)):
            cyl(0.03, 0.17, (0, 0, 0), GREY, seg=10, bevel=0.004)
            lathe([(.03, 0), (.022, .03), (0, .05)], (0, 0, 0.17), BLUE, seg=10)
            for k in range(2):
                box((0.075, 0.006, 0.04), (0, 0, 0.0), "dark", (0, 0, R(90 * k)), bevel=0)


def head_seal():
    """One wide glass, a breathing piece and a lamp."""
    facet([(.07, [(.09, -.025), (.108, .022), (.09, .065)]), (.135, [(.07, -.022), (.082, .02), (.07, .058)]), (.15, [(.055, -.012), (.064, .02), (.055, .048)])], "rubber", 0.004)
    facet([(.14, [(.058, -.008), (.066, .02), (.058, .044)]), (.157, [(.046, -.002), (.052, .02), (.046, .038)])], GLOW, 0)
    cyl(0.036, 0.045, (0, 0.115, -0.085), "dark", FORWARD, seg=12, bevel=0.005)
    cyl(0.02, 0.09, (0.115, -0.01, 0.095), "dark", FORWARD, seg=10, bevel=0.004)
    cyl(0.017, 0.005, (0.115, 0.079, 0.095), "light", FORWARD, seg=10, bevel=0)


def head_sniper():
    """One large eye."""
    cyl(0.034, 0.07, (0.036, 0.09, 0.024), GREY, FORWARD, seg=12, bevel=0.005)
    cyl(0.027, 0.006, (0.036, 0.158, 0.024), GLOW, FORWARD, seg=12, bevel=0)
    facet([(-.17, [(.09, -.13), (.13, .0), (.06, .12)]), (-.05, [(.115, -.14), (.142, .03), (.075, .155)]), (.05, [(.1, .0), (.13, .05), (.07, .16)])], "net", 0.004)


def head_medic():
    for s in (-1, 1):
        cross(0.03, 0.012, (s * 0.115, 0.0, 0.04), GREEN, (0, 0, R(90)))


def head_jet():
    for s in (-1, 1):                                                                              # swept-back fins
        side([(-.2, .07), (-.12, .12), (.04, .09), (.05, .05), (-.08, .04)], 0.012, (s * 0.1, 0, 0), BLUE, bevel=0.002)
        cyl(0.02, 0.05, (s * 0.08, -0.13, 0.02), "dark", (R(90), 0, 0), seg=8, bevel=0.003)


def head_commando():
    """Mask with two filters, and night eyes."""
    for s in (-1, 1):
        cyl(0.025, 0.05, (s * 0.034, 0.11, 0.05), "dark", (R(-80), 0, 0), seg=10, bevel=0.004)
        cyl(0.02, 0.005, (s * 0.034, 0.159, 0.058), "relay", (R(-80), 0, 0), seg=10, bevel=0)
        cyl(0.03, 0.045, (s * 0.05, 0.105, -0.09), "dark", (R(-90), 0, R(-34 * s)), seg=10, bevel=0.005)


# --- StarFederation: weapons, from the grip ---------------------------------------

def hose():
    """Flamethrower: a perforated copper shroud and a mouth with a pilot flame."""
    cyl(0.03, 0.4, (0, -0.2, 0.04), BLACK, FORWARD, seg=10, bevel=0.004)
    side([(-.2, .02), (-.2, .07), (.06, .08), (.1, .02), (-.05, .0)], 0.06, (0, 0, 0), IRON, bevel=0.006)
    side([(-.02, .02), (.022, .02), (.0, -.09), (-.036, -.085)], 0.032, (0, 0, 0), WOOD, bevel=0.006)
    cyl(0.031, 0.13, (0, 0.28, 0.04), WOOD, FORWARD, seg=10, bevel=0.005)
    cyl(0.04, 0.2, (0, 0.42, 0.05), COPPER, FORWARD, seg=14, bevel=0.004)
    for y in (0.45, 0.5, 0.55):
        for a in range(6):
            t = R(a * 60 + 30)
            ball(0.011, (0.036 * math.cos(t), y, 0.05 + 0.036 * math.sin(t)), "soot", seg=6)
    cyl(0.034, 0.1, (0, 0.62, 0.05), BRASS, FORWARD, seg=14, r2=0.056, bevel=0.004)
    cyl(0.047, 0.005, (0, 0.717, 0.05), "soot", FORWARD, seg=14, bevel=0)
    pipe([(0.02, 0.2, 0.1), (0.02, 0.4, 0.13), (0.01, 0.7, 0.12)], 0.007, BRASS, 6)
    cyl(0.006, 0.05, (0.01, 0.7, 0.12), RED, FORWARD, seg=6, r2=0.001, bevel=0)
    cyl(0.03, 0.016, (0.034, -0.1, 0.05), BRASS, (0, R(90), 0), seg=12, bevel=0.003)
    cyl(0.024, 0.004, (0.05, -0.1, 0.05), AMBER, (0, R(90), 0), seg=12, bevel=0)
    sweep([(0, -0.2, 0.03), (0.01, -0.27, -0.02), (0.02, -0.28, -0.12)], 0.02, "leather", 8)


def pistol():
    """Long-barrelled, with a box before the trigger."""
    side([(-.03, .02), (.02, .02), (-.01, -.1), (-.055, -.095)], 0.034, (0, 0, 0), WOOD, bevel=0.007)
    side([(-.06, .025), (-.05, .085), (.1, .09), (.12, .03)], 0.036, (0, 0, 0), BLACK, bevel=0.004)
    box((0.03, 0.05, 0.08), (0, 0.075, -0.045), BLACK, bevel=0.004)
    cyl(0.013, 0.2, (0, 0.1, 0.07), IRON, FORWARD, seg=8, bevel=0)
    cyl(0.02, 0.035, (0, 0.265, 0.07), BRASS, FORWARD, seg=8, bevel=0.003)
    box((0.04, 0.03, 0.012), (0, -0.03, 0.055), BRASS, bevel=0)


def spanner():
    """The mechanic's: as long as his arm, with a steam motor."""
    side([(-.22, .01), (-.22, .05), (.3, .055), (.3, .005)], 0.03, (0, 0, 0), IRON, bevel=0.006)
    side([(.28, -.02), (.27, .07), (.34, .13), (.44, .12), (.46, .08), (.385, .075), (.375, -.01), (.45, -.02), (.44, -.06), (.34, -.075)], 0.038, (0, 0, 0), IRON, bevel=0.006)
    side([(-.02, .0), (.022, .0), (.0, -.09), (-.036, -.085)], 0.032, (0, 0, 0), WOOD, bevel=0.006)
    cyl(0.034, 0.14, (0, 0.17, 0.03), WOOD, FORWARD, seg=10, bevel=0.006)
    cyl(0.05, 0.14, (0, -0.2, 0.035), COPPER, FORWARD, seg=14, bevel=0.01)
    cyl(0.054, 0.02, (0, -0.14, 0.035), BRASS, FORWARD, seg=14, bevel=0.003)
    cyl(0.022, 0.012, (0, 0.32, 0.03), AMBER, FORWARD, seg=10, bevel=0)
    pipe([(0.03, -0.1, 0.07), (0.03, 0.05, 0.08), (0.02, 0.26, 0.06)], 0.007, BRASS, 6)


def mortar():
    """The tube with its plate and its legs."""
    with at((-0.02, 0, 0.15)):
        cyl(0.052, 0.86, (0, -0.4, 0), IRON, FORWARD, seg=16, bevel=0.004)
        cyl(0.06, 0.06, (0, 0.44, 0), BRASS, FORWARD, seg=16, r2=0.068, bevel=0.004)
        cyl(0.052, 0.005, (0, 0.497, 0), "soot", FORWARD, seg=16, bevel=0)
        for y in (-0.3, 0.0, 0.3):
            cyl(0.058, 0.03, (0, y, 0), COPPER, FORWARD, seg=16, bevel=0.003)
        ball(0.05, (0, -0.42, 0), BLACK, seg=12)
        cyl(0.17, 0.026, (0, -0.5, 0), IRON, FORWARD, seg=8, bevel=0.006)
        for a in range(4):
            with at((0, -0.47, 0), tilt=0, lean=a * 45):
                box((0.3, 0.03, 0.016), (0, 0, -0.008), BLACK, bevel=0)
        for s in (-1, 1):                                                                          # legs
            beam((s * 0.02, 0.18, -0.05), (s * 0.13, 0.3, -0.42), 0.012, IRON, 6)
            box((0.05, 0.05, 0.014), (s * 0.13, 0.3, -0.43), BLACK, bevel=0.003)
        beam((-0.08, 0.255, -0.26), (0.08, 0.255, -0.26), 0.008, BRASS, 6)
        cyl(0.026, 0.05, (0.07, 0.17, -0.02), BRASS, (0, R(90), 0), seg=10, bevel=0.003)           # its wheel


def dynamite(n=7, h=0.2):
    for i in range(n):
        a, r = R(60 * i), 0.034 if i < n - 1 else 0
        cyl(0.0175, h, (r * math.cos(a), r * math.sin(a), 0), "red_cloth", seg=8, bevel=0.002)
        cyl(0.019, 0.012, (r * math.cos(a), r * math.sin(a), h), "sandbag", seg=8, bevel=0)
    for z in (0.045, h - 0.05):
        cyl(0.054, 0.022, (0, 0, z), BLACK, seg=12, bevel=0.002)


def bundle():
    """Above the fist, with its fuse burning."""
    cyl(0.013, 0.16, (0, 0, -0.08), WOOD, seg=8, bevel=0.002)
    with at((0, 0, 0.05)):
        dynamite()
        sweep([(0, 0, 0.2), (0.01, 0.01, 0.25), (0.035, 0.0, 0.28)], 0.006, "sandbag", 5)
        ball(0.016, (0.035, 0, 0.285), AMBER, seg=8)


def limpet():
    """A mine as large as his chest, horns all round, held by its handle."""
    cyl(0.014, 0.12, (0, 0, -0.05), BRASS, seg=8, bevel=0.002)
    with at((0, 0.02, 0.17)):
        ball(0.115, (0, 0, 0), IRON, 16)
        torus(0.115, 0.012, (0, 0, 0), "hazard_red", seg=22)
        for a, b in [(0, 90), (0, 38), (90, 38), (180, 38), (270, 38), (45, 0), (135, 0), (225, 0), (315, 0)]:
            d = Vector((math.cos(R(a)) * math.cos(R(b)), math.sin(R(a)) * math.cos(R(b)), math.sin(R(b))))
            beam(d * 0.1, d * 0.15, 0.012, BRASS, 7)
        ball(0.02, (0, 0.108, 0.04), RED, 8)


# --- StarFederation: what is worn --------------------------------------------------

def pack_scuba():
    """Two copper bottles, hoses to the helmet, and a charge on his chest."""
    for s in (-1, 1):
        cyl(0.075, 0.42, (s * 0.085, -0.25, 1.0), COPPER, seg=16, bevel=0.03)
        for z in (1.08, 1.3):
            cyl(0.08, 0.02, (s * 0.085, -0.25, z), BLACK, seg=16, bevel=0.002)
        cyl(0.02, 0.05, (s * 0.085, -0.25, 1.42), BRASS, seg=8, bevel=0.003)
        sweep([(s * 0.085, -0.25, 1.46), (s * 0.12, -0.24, 1.6), (s * 0.1, -0.16, 1.68)], 0.018, "rubber", 8)
    cyl(0.042, 0.014, (0, -0.33, 1.25), BRASS, FORWARD, seg=14, bevel=0.003)
    with at((0, 0.21, 1.2)):
        cyl(0.1, 0.05, (0, -0.02, 0), IRON, FORWARD, seg=16, bevel=0.01)
        torus(0.085, 0.01, (0, 0.035, 0), "hazard_red", (R(90), 0, 0), seg=20)
        ball(0.026, (0, 0.038, 0), RED, 10)
        for k in range(6):
            cyl(0.01, 0.02, (0.062 * math.cos(R(60 * k)), 0.03, 0.062 * math.sin(R(60 * k))), BRASS, FORWARD, seg=6, bevel=0)


def belt_scuba():
    for k in range(5):                                                                              # lead weights
        t = R(90 + (k - 2) * 38)
        with at((0.19 * math.cos(t), 0.028 + 0.16 * math.sin(t), 0.9), (k - 2) * 38):
            box((0.07, 0.04, 0.06), (0, 0, 0), IRON, bevel=0.008)


def head_scuba():
    """A copper diving helmet with barred windows."""
    ball(0.158, (0, -0.005, 0.015), COPPER, 20)
    lathe([(.17, -.17), (.185, -.15), (.15, -.115), (.13, -.09)], (0, -0.01, 0), BRASS, seg=24)
    for a in (0, 72, -72):
        with at((0, -0.005, 0.02), a):
            cyl(0.066 if a == 0 else 0.046, 0.03, (0, 0.13, 0), BRASS, FORWARD, seg=16, bevel=0.004)
            cyl(0.052 if a == 0 else 0.035, 0.004, (0, 0.16, 0), AMBER, FORWARD, seg=16, bevel=0)
            for x in (-0.02, 0.02) if a == 0 else (0,):
                beam((x, 0.165, -0.05 if a == 0 else -0.035), (x, 0.165, 0.05 if a == 0 else 0.035), 0.005, BLACK, 5)
    torus(0.159, 0.009, (0, -0.005, 0.015), BLACK, (0, R(90), 0), seg=26)
    side([(-.15, .09), (-.05, .16), (.06, .165), (.0, .24), (-.1, .2)], 0.014, (0, 0, 0), ORANGE, bevel=0.002)
    cyl(0.016, 0.03, (0, 0.0, 0.17), BRASS, seg=8, bevel=0.003)


def pack_mechanic():
    for s in (-1, 1):                                                                              # braces
        sweep([(s * 0.075, 0.165, 1.08), (s * 0.085, 0.187, 1.3), (s * 0.095, 0.12, 1.47), (s * 0.09, -0.02, 1.49), (s * 0.08, -0.14, 1.4)], 0.015, ORANGE, 6)
        cyl(0.018, 0.012, (s * 0.08, 0.186, 1.2), BRASS, FORWARD, seg=10, bevel=0.002)
    box((0.36, 0.13, 0.26), (0, -0.26, 1.06), OXIDE, bevel=0.012)                                  # tool chest
    for z in (1.13, 1.23):
        box((0.33, 0.02, 0.06), (0, -0.325, z - 0.02), IRON, bevel=0.004)
        box((0.09, 0.02, 0.016), (0, -0.338, z), BRASS, bevel=0.003)
    torus(0.13, 0.032, (0, -0.25, 1.44), "rubber", (R(78), 0, 0), seg=20)                         # and a tyre
    for x, z in ((-0.13, 1.42), (0.14, 1.46)):
        beam((x, -0.22, 1.3), (x * 1.2, -0.24, z + 0.16), 0.013, IRON, 6)
    side([(-.03, 1.6), (.0, 1.66), (.04, 1.62), (.02, 1.6), (.04, 1.57), (0, 1.55)], 0.02, (0.17, -0.245, 0), IRON, bevel=0.003)


def pack_commissar():
    for s in (-1, 1):                                                                              # medals, cords and a sash
        for i in range(3):
            cyl(0.014, 0.008, (0.05 + 0.034 * i, 0.206 - 0.005 * i, 1.33), BRASS, FORWARD, seg=10, bevel=0)
            box((0.018, 0.008, 0.03), (0.05 + 0.034 * i, 0.206 - 0.005 * i, 1.345), ORANGE if i % 2 else "red_cloth", bevel=0)
    sweep([(-0.17, 0.09, 1.45), (-0.09, 0.2, 1.36), (0.03, 0.222, 1.2), (0.16, 0.15, 1.03)], 0.026, "red_cloth", 8)
    for i in range(3):
        sweep([(0.17, 0.07, 1.46), (0.13, 0.18, 1.38 - .03 * i), (0.06, 0.205, 1.4 - .02 * i), (0.02, 0.2, 1.43)], 0.006, BRASS, 5)


def belt_commissar():
    with at((-0.215, -0.02, 0.98), tilt=22):                                                       # sabre
        side([(-.02, 0), (.02, 0), (.05, -.3), (.09, -.58), (.06, -.6), (.01, -.32)], 0.022, (0, 0, 0), BLACK, bevel=0.003)
        cyl(0.012, 0.11, (0, 0, 0.01), BRASS, seg=8, bevel=0.002)
        torus(0.045, 0.007, (0, 0.03, 0.06), BRASS, (0, R(90), 0), seg=14)


def pack_flamer():
    for s in (-1, 1):
        lathe([(0, -.23), (.07, -.21), (.092, -.15), (.092, .15), (.07, .21), (.03, .235), (.02, .27), (0, .27)], (s * 0.1, -0.27, 1.22), "hazard_red", seg=16)
        for z in (1.1, 1.34):
            cyl(0.097, 0.022, (s * 0.1, -0.27, z), BRASS, seg=16, bevel=0.003)
        pipe([(s * 0.1, -0.27, 1.48), (s * 0.1, -0.27, 1.56), (0, -0.27, 1.56)], 0.013, COPPER, 8)
    cyl(0.03, 0.02, (0, -0.24, 1.56), BRASS, (R(90), 0, 0), seg=12, bevel=0.003)
    cyl(0.024, 0.004, (0, -0.262, 1.56), AMBER, (R(90), 0, 0), seg=12, bevel=0)
    poly([(0, .06), (.055, -.04), (-.055, -.04)], 0.006, (0.1, -0.364, 1.22), AMBER, bevel=0)      # beware
    poly([(0, .06), (.055, -.04), (-.055, -.04)], 0.006, (-0.1, -0.364, 1.22), AMBER, bevel=0)
    sweep([(0.1, -0.3, 1.0), (0.2, -0.24, 0.94), (0.26, -0.08, 0.98), (0.24, 0.06, 1.04)], 0.018, "leather", 8)


def pack_mortar():
    box((0.34, 0.12, 0.28), (0, -0.26, 1.04), WOOD, bevel=0.01)                                     # a rack of bombs
    for z in (1.08, 1.26):
        box((0.35, 0.13, 0.02), (0, -0.26, z), IRON, bevel=0.003)
    for x in (-0.12, -0.04, 0.04, 0.12):
        bomb((x, -0.26, 1.3), 1.0)


def bomb(loc, k=1.0):
    with at(loc):
        lathe([(0, .13 * k), (.012 * k, .125 * k), (.034 * k, .07 * k), (.036 * k, .02 * k), (.016 * k, -.05 * k), (.014 * k, -.09 * k), (0, -.09 * k)], (0, 0, 0), IRON, seg=12)
        cyl(0.013 * k, 0.02 * k, (0, 0, 0.12 * k), "hazard_red", seg=8, r2=0.004, bevel=0)
        torus(0.036 * k, 0.004 * k, (0, 0, 0.05 * k), BRASS, seg=12)


def pack_fanatic():
    lathe([(0, -.25), (.1, -.22), (.16, -.1), (.17, .03), (.13, .16), (.05, .235), (.03, .27), (0, .27)], (0, -0.31, 1.22), IRON, seg=18)   # more bomb than man
    for z in (1.12, 1.26):
        torus(0.168, 0.012, (0, -0.31, z), "hazard_red", seg=22)
    poly(star(0.075), 0.02, (0, -0.475, 1.2), AMBER, bevel=0)
    for a in range(3):
        with at((0, -0.31, 1.0), a * 120 + 30):
            poly([(.05, 0), (.19, -.08), (.19, .0), (.1, .12)], 0.012, (0, 0, 0), BLACK, bevel=0)
    sweep([(0, -0.31, 1.48), (0.04, -0.3, 1.56), (0.1, -0.28, 1.55), (0.12, -0.26, 1.62)], 0.009, "sandbag", 6)
    ball(0.022, (0.12, -0.26, 1.63), AMBER, seg=8)
    for i in range(6):                                                                              # a waistcoat of dynamite
        x = -0.125 + 0.05 * i
        with at((x, 0.185 - abs(x) * 0.35, 1.13)):
            cyl(0.02, 0.2, (0, 0, 0), "red_cloth", seg=8, bevel=0.002)
            cyl(0.0215, 0.012, (0, 0, 0.2), "sandbag", seg=8, bevel=0)
    for z in (1.17, 1.28):
        sweep([(-0.17, 0.09, z), (-0.1, 0.18, z), (0, 0.213, z), (0.1, 0.18, z), (0.17, 0.09, z)], 0.012, "leather", 6)


def head_commissar():
    """A peaked cap, a stern jaw."""
    lathe([(.104, -.01), (.106, .045), (.112, .06), (.15, .085), (.155, .1), (.1, .125), (0, .128)], (0, -0.012, 0.03), "black_cloth", seg=24, smooth=50)
    torus(0.107, 0.01, (0, -0.012, 0.05), "red_cloth", seg=22)
    loft([(.085, .075, .012, .034), (.12, .07, -.002, .014), (.145, .045, -.014, -.004), (.155, .015, -.018, -.01)], BLACK, seg=12)
    poly(star(0.032), 0.012, (0, 0.118, 0.11), BRASS, (R(-20), 0, 0), bevel=0)
    box((0.07, 0.012, 0.012), (0, 0.112, -0.045), "leather", bevel=0.004)


def head_fanatic():
    """A cloth wound round his head, a brass mask and lamps for eyes."""
    lathe([(.112, -.1), (.12, -.05), (.122, .03), (.112, .09), (.085, .13), (.045, .15), (0, .156)], (0, -0.015, 0.0), "red_cloth", seg=18, smooth=60)
    for z, r in ((0.045, .118), (0.075, .113)):
        torus(r, 0.013, (0, -0.013, z), BLACK if z > .06 else "leather", (R(5), 0, 0), seg=20)
    cyl(0.026, 0.02, (0, 0.106, 0.066), BRASS, FORWARD, seg=12, bevel=0.004)
    cyl(0.02, 0.005, (0, 0.126, 0.066), RED, FORWARD, seg=12, bevel=0)
    for x in (-0.02, 0.025):                                                                        # its ends, down his back
        box((0.04, 0.012, 0.17), (x, -0.135, -0.13 - abs(x)), "red_cloth", bevel=0.003)
    loft([(.05, .078, -.1, .06), (.1, .066, -.095, .055), (.128, .035, -.08, .04)], BRASS, seg=12)
    for s in (-1, 1):
        cyl(0.02, 0.012, (s * 0.03, 0.12, 0.012), RED, (R(-90), 0, R(-14 * s)), seg=10, bevel=0)
    for i in range(4):
        box((0.045, 0.01, 0.005), (0, 0.126, -0.035 - 0.014 * i), "soot", bevel=0)


# --- The two machines -------------------------------------------------------------

def core(mat, out, tris=1100):
    """What shows between their plates."""
    m = man()
    hands = m.on("LHand", "RHand")
    shell(lambda v: (hands < 0.5) & (v[:, 2] > 0.06) & (m.on("Head", "Neck") < 0.4), out, mat, tris, rim=0)


def mech():
    core("rubber", 0.016)
    with on("Spine"):
        taper(0.36, 0.3, 0.17, (0, 0.0, 0.99), GREY, (1.15, 1.1), c=0.05, bevel=0.012)
        for x in (-0.1, 0.1):
            cyl(0.028, 0.2, (x, 0.16, 0.98), "chrome", seg=10, bevel=0.003)
    with on("Hips"):
        taper(0.38, 0.32, 0.17, (0, 0, 0.84), ARMOUR, (0.95, 1.0), c=0.06, bevel=0.014)
        side([(.12, .98), (.19, .96), (.18, .84), (.13, .74), (.1, .8)], 0.15, (0, 0, 0), BLUE, bevel=0.008)
        side([(-.12, .98), (-.2, .96), (-.19, .82), (-.13, .76)], 0.2, (0, 0, 0), GREY, bevel=0.008)
    with on("Chest"):
        facet([(-.3, [(.17, 1.14), (.3, 1.24), (.3, 1.52), (.2, 1.6)]), (-.1, [(.2, 1.1), (.37, 1.22), (.36, 1.6), (.22, 1.68)]), (.14, [(.19, 1.1), (.35, 1.22), (.33, 1.56), (.18, 1.62)]),
               (.3, [(.12, 1.16), (.2, 1.25), (.19, 1.42), (.11, 1.47)])], ARMOUR, 0.014)
        for s in (-1, 1):                                                                          # cheeks of the chest
            side([(.1, 1.2), (.3, 1.24), (.32, 1.36), (.22, 1.5), (.08, 1.54)], 0.09, (s * 0.235, 0, 0), BLUE, bevel=0.012)
            for i in range(3):
                box((0.1, 0.01, 0.014), (s * 0.235, 0.31 - 0.012 * i, 1.28 + 0.034 * i), GREY, bevel=0)
        cyl(0.075, 0.03, (0, 0.285, 1.3), GREY, FORWARD, seg=6, bevel=0.006)                        # reactor
        cyl(0.055, 0.012, (0, 0.312, 1.3), VIOLET, FORWARD, seg=6, bevel=0)
        # The operator, behind glass
        facet([(-.06, [(.13, 1.6), (.16, 1.7), (.1, 1.86)]), (.08, [(.13, 1.56), (.155, 1.68), (.095, 1.84)]), (.2, [(.1, 1.52), (.12, 1.62), (.06, 1.7)])], "glass_na", 0.006)
        for s in (-1, 1):
            side([(-.08, 1.6), (-.07, 1.88), (.08, 1.86), (.21, 1.7), (.22, 1.66), (.07, 1.82), (-.04, 1.84), (-.05, 1.6)], 0.018, (s * 0.09, 0, 0), ARMOUR, bevel=0.003)
        facet([(-.2, [(.15, 1.56), (.17, 1.7), (.09, 1.84)]), (-.05, [(.15, 1.58), (.175, 1.72), (.11, 1.9)])], ARMOUR, 0.01)
        box((0.16, 0.012, 0.03), (0, 0.168, 1.68), GLOW, bevel=0)
        taper(0.42, 0.18, 0.42, (0, -0.36, 1.14), GREY, (0.8, 0.75), (0, 0.03), 0.05, bevel=0.014)     # power plant
        for z in (1.22, 1.29, 1.36, 1.43):
            box((0.2, 0.012, 0.025), (0, -0.452 + (z - 1.22) * 0.12, z), VIOLET, bevel=0)
        for s in (-1, 1):
            cyl(0.05, 0.22, (s * 0.15, -0.36, 1.5), "dark", seg=8, r2=0.04, bevel=0.005)
            # Rocket pods
            with at((s * 0.36, -0.06, 1.78), tilt=6):
                beam((-s * 0.1, 0, -0.2), (0, 0, 0), 0.04, GREY, 8)
                box((0.23, 0.34, 0.2), (0, 0, -0.02), ARMOUR, bevel=0.016)
                box((0.236, 0.05, 0.206), (0, -0.1, -0.023), BLUE, bevel=0.01)
                box((0.2, 0.012, 0.17), (0, 0.17, -0.005), "soot", bevel=0)
                for x in (-0.052, 0.052):
                    for z in (0.04, 0.12):
                        cyl(0.036, 0.01, (x, 0.172, z), GREY, FORWARD, seg=10, bevel=0)
                        cyl(0.027, 0.05, (x, 0.16, z), "hazard_red", FORWARD, seg=10, r2=0.004, bevel=0)
    for s, k in (("L", -1), ("R", 1)):
        with limb(s + "Arm", s + "Fore") as l:
            with at((k * 0.05, 0, 0.0), lean=k * 4):
                facet([(-.17, [(.06, -.12), (.09, .02), (.04, .11)]), (0, [(.09, -.17), (.125, .02), (.06, .155)]), (.17, [(.06, -.12), (.09, .02), (.04, .11)])], ARMOUR, 0.012)
                side([(-.1, -.1), (.1, -.1), (.12, .03), (-.12, .03)], 0.03, (k * 0.115, 0, 0), BLUE, bevel=0.006)
            cyl(0.07, l * 0.7, (0, 0, -l * 0.95), GREY, seg=10, bevel=0.008)
        with limb(s + "Thigh", s + "Shin") as l:
            taper(0.16, 0.2, l * 0.72, (k * 0.045, 0.01, -l * 0.84), ARMOUR, (1.15, 1.2), c=0.04, bevel=0.014)
            side([(.1, -.3), (.14, -.27), (.15, -.1), (.11, -.06)], 0.1, (k * 0.045, 0, 0), BLUE, bevel=0.006)
        with limb(s + "Shin", s + "Foot") as l:
            cyl(0.082, 0.17, (k * 0.045 - 0.085, 0, 0), GREY, (0, R(90), 0), seg=12, bevel=0.012)
            side([(.05, -.07), (.13, -.03), (.13, .06), (.06, .1)], 0.13, (k * 0.045, 0, 0), ARMOUR, bevel=0.012)
            taper(0.24, 0.28, l * 0.78, (k * 0.045, -0.01, -l * 0.95), ARMOUR, (0.66, 0.6), (0, 0.02), 0.05, bevel=0.016)
            taper(0.12, 0.06, l * 0.5, (k * 0.045, 0.115, -l * 0.86), BLUE, (0.8, 0.7), (0, -0.035), bevel=0.008)
            for z in (-0.16, -0.21):
                box((0.12, 0.012, 0.018), (k * 0.045, -0.13 + z * 0.1, z), GLOW, bevel=0)
        x = man().rest[s + "Foot"].x + k * 0.045
        with on(s + "Foot"):
            taper(0.24, 0.42, 0.085, (x, 0.045, 0), GREY, (0.8, 0.72), (0, -0.03), 0.05, bevel=0.012)
            for t in (-1, 1):
                taper(0.09, 0.1, 0.06, (x + t * 0.058, 0.25, 0), ARMOUR, (0.8, 0.5), (0, -0.02), bevel=0.01)
    with limb("RFore", "RHand"):                                                                   # plasma gun
        prism(rect(0.19, 0.2, 0.05), 0.3, (0, 0, -0.28), ARMOUR, bevel=0.012)
        cyl(0.07, 0.05, (0, 0, -0.33), GREY, seg=12, bevel=0.006)
        cyl(0.045, 0.3, (0, 0, -0.62), VIOLET, seg=10, r2=0.05, bevel=0)
        for i in range(4):
            cyl(0.066, 0.022, (0, 0, -0.385 - 0.062 * i), GREY, seg=12, bevel=0.004)
        for a in range(3):
            with at((0, 0, 0), 90 + 120 * a):
                box((0.03, 0.036, 0.36), (0, 0.075, -0.68), ARMOUR, bevel=0.006)
        box((0.06, 0.05, 0.16), (0, 0.11, -0.22), GREY, bevel=0.008)
        box((0.03, 0.012, 0.12), (0, 0.136, -0.2), VIOLET, bevel=0)
        sweep([(0.09, -0.02, -0.03), (0.14, -0.05, -0.12), (0.1, -0.03, -0.24)], 0.018, "rubber", 7)
    with limb("LFore", "LHand"):                                                                   # and a claw behind a shield
        prism(rect(0.16, 0.17, 0.04), 0.27, (0, 0, -0.25), GREY, bevel=0.01)
        side([(.09, .06), (.13, .02), (.15, -.2), (.12, -.34), (.09, -.34)], 0.27, (0, 0, 0), ARMOUR, bevel=0.012)
        side([(.13, -.0), (.155, -.2), (.13, -.3), (.12, -.2)], 0.1, (0, 0, 0), BLUE, bevel=0.004)
        for a in (0, 130, 230):
            with at((0, 0, -0.27), a):
                side([(.02, 0), (.09, -.02), (.085, -.13), (.03, -.2), (.045, -.12), (.03, -.05)], 0.045, (0, 0, 0), "dark", bevel=0.006)


def cyborg():
    m = man()
    core(BLACK, 0.012)
    head = m.on("Head", "Neck")
    shell(lambda v: (head > 0.55) & (v[:, 2] > 1.48), 0.004, "skin", 520, rim=0)
    shell(between(1.12, 1.47, 0.2), 0.075, IRON, 260, rim=0.04, bone="Chest", smooth=45)
    shell(between(0.93, 1.03), 0.05, "leather", 150, rim=0.02, bone="Hips")
    for z in (1.02, 1.055, 1.09, 1.125):                                                             # ribs, and the fire behind them
        shell(between(z, z + 0.022), 0.05, COPPER, 90, rim=0.02, bone="Spine", smooth=50)
    with on("Spine"):
        box((0.17, 0.03, 0.12), (0, 0.13, 1.02), RED, bevel=0)
    with on("Chest"):
        cyl(0.085, 0.045, (0, 0.215, 1.3), BRASS, FORWARD, seg=20, bevel=0.008)                      # furnace door
        cyl(0.066, 0.01, (0, 0.255, 1.3), RED, FORWARD, seg=20, bevel=0)
        for x in (-0.034, 0, 0.034):
            box((0.011, 0.014, 0.13), (x, 0.262, 1.235), BLACK, bevel=0)
        for z in (1.17, 1.44):
            rivets((-0.15, 0.215 - 0.05 * (z > 1.3), z), (0.15, 0.215 - 0.05 * (z > 1.3), z), 8, 0.011, BRASS)
        poly(star(0.05), 0.014, (0.13, 0.235, 1.37), ORANGE, (R(8), 0, 0), bevel=0)
        cyl(0.15, 0.42, (0, -0.3, 1.02), COPPER, seg=20, bevel=0.035)                                # boiler
        for z in (1.08, 1.22, 1.36):
            cyl(0.156, 0.026, (0, -0.3, z), IRON, seg=20, bevel=0.004)
        for s in (-1, 1):
            cyl(0.04, 0.42, (s * 0.12, -0.34, 1.4), BLACK, seg=12, bevel=0)
            cyl(0.054, 0.06, (s * 0.12, -0.34, 1.8), BRASS, seg=12, r2=0.046, bevel=0.005)
            cyl(0.04, 0.006, (s * 0.12, -0.34, 1.857), RED, seg=12, bevel=0)
            pipe([(s * 0.13, -0.24, 1.3), (s * 0.24, -0.18, 1.42), (s * 0.24, -0.02, 1.5)], 0.02, COPPER, 8)
        cyl(0.04, 0.02, (0, -0.452, 1.29), BRASS, (R(90), 0, 0), seg=14, bevel=0.003)
        cyl(0.033, 0.005, (0, -0.472, 1.29), AMBER, (R(90), 0, 0), seg=14, bevel=0)
        torus(0.13, 0.034, (0, 0.0, 1.5), IRON, (R(-8), 0, 0), seg=22)                               # collar
    h = m.rest["Head"]
    with on("Head"), at((h.x, h.y + 0.028, h.z + 0.06)):                                             # half of it is his own
        lathe([(.11, .02), (.112, .045), (.104, .09), (.078, .128), (.04, .146), (0, .15)], (0, -0.012, 0), IRON, seg=20, smooth=50)
        side([(-.1, -.06), (-.09, .1), (.05, .12), (.095, .05), (.1, -.02), (.06, -.1)], 0.04, (-0.07, 0, 0), IRON, bevel=0.01)
        cyl(0.03, 0.04, (-0.038, 0.085, 0.012), BRASS, FORWARD, seg=12, bevel=0.005)
        cyl(0.022, 0.006, (-0.038, 0.122, 0.012), "relay", FORWARD, seg=12, bevel=0)
        loft([(.04, .062, -.12, -.05), (.09, .05, -.115, -.05), (.115, .03, -.1, -.06)], IRON, seg=12)
        box((0.02, 0.19, 0.03), (0, -0.01, 0.14), BRASS, bevel=0.005)
        for s in (-1, 1):
            pipe([(s * 0.07, 0.02, -0.08), (s * 0.12, -0.06, -0.1), (s * 0.11, -0.16, -0.16)], 0.011, COPPER, 6)
    for s, k in (("L", -1), ("R", 1)):
        with limb(s + "Arm", s + "Fore") as l:
            for i in range(3):                                                                       # great shoulders
                with at((k * (0.025 + 0.014 * i), 0, 0.075 - 0.055 * i), lean=k * (14 - 5 * i)):
                    loft([(-.13 + .006 * i, .03, -.045, .03), (-.1, .095, -.05, .04), (0, .118, -.052, .048), (.1, .095, -.05, .04), (.13 - .006 * i, .03, -.045, .03)], ORANGE if i == 0 else IRON, seg=14, power=2.6)
            cyl(0.056, l * 0.6, (0, 0, -l * 0.95), IRON, seg=12, bevel=0.006)
            for a in (-0.05, 0.05):
                cyl(0.015, l * 0.7, (k * 0.05, a, -l), BRASS, seg=8, bevel=0)
        with limb(s + "Thigh", s + "Shin") as l:
            loft([(-.1, .055, -l * .8, -l * .2), (0, .1, -l * .88, -l * .06), (.115, .055, -l * .8, -l * .2)], IRON, seg=14, power=3.2, loc=(k * 0.025, 0, 0))
            cyl(0.02, l * 0.7, (k * 0.13, 0, -l * 0.9), BRASS, seg=8, bevel=0.002)
        with limb(s + "Shin", s + "Foot") as l:
            cyl(0.07, 0.17, (k * 0.02 - 0.085, 0, 0), BRASS, (0, R(90), 0), seg=16, bevel=0.01)
            taper(0.18, 0.22, l * 0.66, (k * 0.02, 0, -l * 0.86), IRON, (0.72, 0.68), (0, 0.01), 0.03, bevel=0.014)
            for y in (-0.105, 0.115):
                cyl(0.017, l * 0.6, (k * 0.02, y, -l * 0.8), COPPER, seg=8, bevel=0)
            rivets((k * 0.02 - 0.06, 0.1, -l * 0.8), (k * 0.02 + 0.06, 0.1, -l * 0.8), 4, 0.009, BRASS)
        x = m.rest[s + "Foot"].x + k * 0.02
        with on(s + "Foot"):
            taper(0.18, 0.36, 0.1, (x, 0.04, 0), BLACK, (0.8, 0.62), (0, -0.05), 0.04, bevel=0.012)
            box((0.185, 0.07, 0.05), (x, 0.19, 0.005), BRASS, bevel=0.012)
    with limb("LFore", "LHand"):                                                                    # cannon
        cyl(0.098, 0.19, (0, 0, -0.18), IRON, seg=18, bevel=0.014)
        cyl(0.075, 0.42, (0, 0, -0.58), IRON, seg=18, r2=0.09, bevel=0.004)
        for z in (-0.26, -0.38, -0.5):
            cyl(0.092, 0.03, (0, 0, z), BRASS, seg=18, bevel=0.005)
        cyl(0.098, 0.08, (0, 0, -0.65), COPPER, seg=18, r2=0.08, bevel=0.008)
        cyl(0.066, 0.006, (0, 0, -0.653), "soot", seg=16, bevel=0)
        for x in (-0.045, 0.045):
            cyl(0.02, 0.26, (x, 0.1, -0.34), COPPER, seg=8, bevel=0.004)                               # recoil
        box((0.07, 0.07, 0.12), (0, 0.1, -0.12), BLACK, bevel=0.01)
    with limb("RFore", "RHand"):                                                                    # what turns the barrels
        cyl(0.094, 0.24, (0, 0, -0.24), IRON, seg=18, bevel=0.014)
        cyl(0.1, 0.03, (0, 0, -0.24), BRASS, seg=18, bevel=0.005)
        cyl(0.1, 0.12, (0.06, 0.0, -0.13), BLACK, (0, R(90), 0), seg=16, bevel=0.012)                  # drum
        cyl(0.07, 0.125, (0.06, 0.0, -0.13), BRASS, (0, R(90), 0), seg=16, bevel=0.004)
    with on("Gun"), at(m.rest["Gun"]), at((0.03, 0, 0)):                                            # they do turn: see men.rs
        for a in range(6):
            t = R(60 * a)
            cyl(0.0165, 0.44, (0.046 * math.cos(t), -0.02, 0.046 * math.sin(t)), "metal", FORWARD, seg=8, bevel=0)
        for y in (0.04, 0.2, 0.37):
            cyl(0.071, 0.022, (0, y, 0), BRASS if y != 0.2 else BLACK, FORWARD, seg=14, bevel=0.004)
        cyl(0.02, 0.42, (0, -0.02, 0), BLACK, FORWARD, seg=8, bevel=0)


GUNS = {"sniper": rail_rifle, "medic": injector, "jet": machine_pistol, "cruise": missile_box, "commando": silenced, "seal": carbine_seal, "scuba": limpet,
        "mechanic": spanner, "commissar": pistol, "flamer": hose, "mortar": mortar, "fanatic": bundle}
PACKS = {"sniper": pack_sniper, "medic": pack_medic, "jet": pack_jet, "cruise": pack_cruise, "commando": pack_commando, "seal": pack_seal, "scuba": pack_scuba,
         "mechanic": pack_mechanic, "commissar": pack_commissar, "flamer": pack_flamer, "mortar": pack_mortar, "fanatic": pack_fanatic}
HEADS = {"sniper": head_sniper, "medic": head_medic, "jet": head_jet, "commando": head_commando, "seal": head_seal, "scuba": head_scuba, "commissar": head_commissar, "fanatic": head_fanatic}
BOOTS = {"seal": lambda: flippers(BLUE, "rubber"), "scuba": lambda: flippers(BLACK, COPPER)}
BELTS = {"commando": belt_commando, "seal": belt_seal, "scuba": belt_scuba, "commissar": belt_commissar}


# --- What they fire, along +Y ------------------------------------------------------

def missile():
    cyl(0.024, 0.2, (0, -0.1, 0), "marking", FORWARD, seg=14, bevel=0)
    cyl(0.024, 0.06, (0, 0.1, 0), "hazard_red", FORWARD, seg=14, r2=0.003, bevel=0)
    cyl(0.026, 0.018, (0, 0.045, 0), GREY, FORWARD, seg=14, bevel=0)
    cyl(0.019, 0.02, (0, -0.118, 0), "soot", FORWARD, seg=12, r2=0.024, bevel=0)
    for a in range(4):
        with at((0, 0, 0), lean=45 + 90 * a):
            side([(-.1, .02), (-.035, .02), (-.075, .062), (-.108, .062)], 0.005, (0, 0, 0), GREY, bevel=0)
            side([(.035, .02), (.06, .02), (.04, .042), (.03, .042)], 0.004, (0, 0, 0), GREY, bevel=0)


def shell_bomb():
    with at((0, 0, 0), tilt=-90):
        bomb((0, 0, 0), 0.62)
        for a in range(4):
            with at((0, 0, 0), a * 90):
                poly([(.006, -.056), (.024, -.06), (.024, -.036), (.008, -.028)], 0.003, (0, 0, 0), BRASS, bevel=0)


def stick_grenade():
    with at((0, 0, -0.012), tilt=-90):
        cyl(0.006, 0.1, (0, 0, -0.05), WOOD, seg=8, bevel=0)
        cyl(0.0155, 0.042, (0, 0, 0.045), IRON, seg=12, bevel=0.002)
        cyl(0.0165, 0.006, (0, 0, 0.055), BRASS, seg=12, bevel=0)


def charge():
    """C4: a yellow block with a lamp."""
    box((0.15, 0.09, 0.085), (0, 0, 0.0), "hazard", bevel=0.008)
    for x in (-0.045, 0.045):
        box((0.014, 0.094, 0.089), (x, 0, -0.001), "rubber", bevel=0)
    box((0.05, 0.05, 0.02), (0, 0, 0.085), GREY, bevel=0.004)
    cyl(0.008, 0.02, (0, 0, 0.105), "relay", seg=8, bevel=0)


SHOTS = {"missile": missile, "bomb": shell_bomb, "grenade": stick_grenade, "charge": charge}
