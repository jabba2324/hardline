"""NeoAlliance defences and ships: the emplacements on their aprons, the walls, and a
navy of faceted hulls. The parts are alliance.py's, which takes these into its set.

Turrets turn on the height given in `details.MOUNTS`. Ships have their waterline at 0.
"""
from alliance import *
from details import scaled

VIOLET = "glow_violet"


def hexagon(r, turn=0):
    return [(r * math.cos(R(60 * k + turn)), r * math.sin(R(60 * k + turn))) for k in range(6)]


# --- defences ---------------------------------------------------------------------

def emplacement(mount, r=0.52, stone=0.6):
    """Six-sided concrete base with armoured cheeks, its ring at `mount`."""
    deck(0.86)
    h = mount - 0.05
    prism(hexagon(r), h * stone, (0, 0, 0.05), STONE, hexagon(r * 0.86), bevel=0.014)
    prism(hexagon(r * 0.76), h * (1 - stone), (0, 0, 0.05 + h * stone), GREY, hexagon(r * 0.62), bevel=0.008)


def launcher():
    """Pad for the rocket launcher, with walls to turn its blast upwards."""
    emplacement(0.4, 0.5)
    for k in range(6):
        with at((0, 0, 0.05), 60 * k + 30):
            with at((0, 0.6, 0)):
                side([(-.03, 0), (.1, 0), (.03, .2), (-.02, .2)], 0.36, (0, 0, 0), ARMOUR if k % 2 else STONE, bevel=0.008)
                if k % 2:
                    box((0.2, 0.012, 0.03), (0, 0.073, 0.05), BLUE, (R(20), 0, 0), bevel=0)
    for s in (-1, 1):
        with at((s * 0.42, -0.42, 0.05), s * 40):
            box((0.2, 0.22, 0.15), (0, 0, 0), GREY, bevel=0.008)
            for i in range(3):                                                  # reloads
                cyl(0.028, 0.3, (-0.06 + 0.06 * i, -0.15, 0.18), "metal", FWD, seg=10, bevel=0)
                lathe([(0.028, 0), (0.018, 0.05), (0, 0.09)], (-0.06 + 0.06 * i, 0.15, 0.18), BLUE, FWD, 10)
    cable((0.4, -0.3, 0.12), (0.22, -0.12, 0.3), 0.012, 0.03)
    tee(0.0, 0.62, 180)


def tube(x, z, length=0.66, w=0.17):
    """One launching box, its rocket looking out of the front."""
    with at((x, 0, z)):
        prism(rect(w, w, 0.022), length, (0, -length * 0.52, 0), ARMOUR, None, FWD, bevel=0.006)
        for y in (-0.24, 0.16):
            prism(rect(w + 0.016, w + 0.016, 0.026), 0.045, (0, y, 0), GREY, None, FWD, bevel=0.003)
        prism(rect(w + 0.006, w + 0.006, 0.024), 0.05, (0, 0.04, 0), BLUE, None, FWD, bevel=0)
        y = length * 0.48
        cyl(w * 0.38, 0.004, (0, y - 0.002, 0), "soot", FWD, seg=16, bevel=0)
        lathe([(w * 0.27, -0.02), (w * 0.27, 0.01), (w * 0.16, 0.05), (0, 0.085)], (0, y, 0), "marking", FWD, 14)
        torus(w * 0.28, 0.005, (0, y + 0.004, 0), GLOW, (R(90), 0, 0), 16)
        cyl(w * 0.34, 0.012, (0, -length * 0.52 - 0.01, 0), "soot", FWD, seg=14, bevel=0)


def launcher_turret():
    """A platform with four launching boxes in two pairs; they look up a little.
    Muzzles about 0.5 forward at z = 0.42."""
    prism(hexagon(0.34, 30), 0.05, (0, 0, 0), "dark", bevel=0.005)
    prism(hexagon(0.31, 30), 0.03, (0, 0, 0.05), ARMOUR, bevel=0.005)
    side([(-.2, .06), (.16, .06), (.1, .34), (.02, .5), (-.14, .5), (-.2, .3)], 0.15, (0, 0, 0), ARMOUR, bevel=0.01)          # pillar
    side([(-.17, .36), (.1, .36), (.085, .4), (-.165, .4)], 0.156, (0, 0, 0), BLUE, bevel=0)
    with at((0, 0.13, 0.24), tilt=14):
        box((0.1, 0.03, 0.08), (0, 0, 0), GREY, bevel=0.005); box((0.07, 0.036, 0.022), (0, 0.001, 0.036), GLOW, bevel=0)
    for s in (-1, 1):
        cyl(0.045, 0.1, (s * 0.07, -0.02, 0.34), "metal", (0, R(90 * s), 0), seg=12, bevel=0.003)
        beam((s * 0.12, 0.16, 0.08), (s * 0.24, 0.14, 0.26), 0.014, "metal", 6)
        beam((s * 0.12, 0.13, 0.08), (s * 0.18, 0.13, 0.16), 0.022, "dark", 6)
        with at((s * 0.235, -0.02, 0.34), tilt=10):
            box((0.04, 0.3, 0.36), (-s * 0.09, 0, -0.18), GREY, bevel=0.006)
            tube(0, 0.096); tube(0, -0.096)
            box((0.03, 0.4, 0.02), (s * 0.095, -0.02, -0.01), "dark", bevel=0.003)


def autocannon_post():
    """Low base with a sloped shield on every other side, and magazines behind it."""
    emplacement(0.42, 0.5)
    for k in range(6):
        with at((0, 0, 0.05), 60 * k + 30):
            with at((0, 0.53, 0)):
                if k % 2:
                    side([(-.05, 0), (.13, 0), (.02, .26), (-.04, .26)], 0.4, (0, 0, 0), ARMOUR, bevel=0.009)
                    with at((0, 0.085, 0.12), tilt=23):
                        box((0.24, 0.012, 0.028), (0, 0, 0), BLUE, bevel=0)
                        bolts((-0.15, 0, 0.07), (0.15, 0, 0.07), 4, 0.008)
                else:
                    box((0.26, 0.1, 0.09), (0, 0, 0), GREY, bevel=0.008)
                    for i in range(3):
                        box((0.05, 0.106, 0.03), (-0.08 + 0.08 * i, 0, 0.03), "dark", bevel=0.003)
    for s in (-1, 1):
        ammo_box(s * 0.3, -0.62, 0.05, 0.17, 90, ARMOUR, "dark")
    cable((0.3, -0.6, 0.14), (0.14, -0.2, 0.36), 0.013, 0.03)
    tee(0.0, 0.62, 180)


def autocannon_post_turret():
    """A wedge of armour with one long gun; muzzle 1.0 forward at z = 0.26."""
    prism(hexagon(0.3, 30), 0.045, (0, 0, 0), "dark", bevel=0.005)
    prism(hexagon(0.27, 30), 0.03, (0, 0, 0.045), GREY, bevel=0.005)
    facet([(-.34, [(.1, .12), (.15, .25), (.1, .36)]), (-.08, [(.17, .07), (.235, .23), (.15, .43)]), (.16, [(.15, .07), (.2, .22), (.12, .38)]), (.3, [(.06, .15), (.09, .23), (.06, .31)])], ARMOUR, 0.011)
    for s in (-1, 1):                                                          # cheeks that stand off the armour
        prism([(s * a, b) for a, b in ((.1, .37), (.28, .1), (.3, -.18), (.255, -.18), (.24, .06), (.08, .3))][::s], 0.17, (0, 0, 0.13), GREY, bevel=0.007)
        with at((s * 0.291, -0.05, 0.19), -90 * s):
            box((0.17, 0.016, 0.03), (0, 0, 0), BLUE, bevel=0)
        cyl(0.055, 0.15, (s * 0.12, -0.42, 0.2), GREY, FWD, seg=14, bevel=0.005)      # recoil dampers
        cyl(0.03, 0.02, (s * 0.12, -0.435, 0.2), GLOW, FWD, seg=12, bevel=0)
    autocannon(1.0, 0.26, 0.105, 0.26)
    side([(-.24, .4), (-.04, .43), (-.07, .52), (-.2, .5)], 0.13, (0.05, 0, 0), GREY, bevel=0.007)                    # drum
    pipe([(0.12, -0.12, 0.44), (0.2, -0.02, 0.42), (0.17, 0.14, 0.34)], 0.022, "dark", 8)
    with at((-0.1, 0.02, 0.4)):                                                 # sight
        box((0.09, 0.1, 0.09), (0, 0, 0), GREY, bevel=0.006); box((0.055, 0.014, 0.045), (0, 0.05, 0.025), GLOW, bevel=0)
    with at((-0.1, -0.22, 0.38)):
        mast(0.4, 0.005, bars=0, tip=None)


def plasma():
    """Reactor base: a ring of accumulators round a glowing well."""
    emplacement(0.46, 0.5, 0.7)
    for k in range(6):
        with at((0, 0, 0.05), 60 * k + 30):
            with at((0, 0.56, 0)):
                prism(rect(0.2, 0.2, 0.05), 0.05, (0, 0, 0), "dark", bevel=0.006)
                cyl(0.065, 0.34, (0, 0, 0.05), GREY, seg=14, bevel=0.006)
                for z in (0.12, 0.2, 0.28):
                    cyl(0.07, 0.022, (0, 0, z), VIOLET, seg=14, bevel=0)
                cyl(0.075, 0.03, (0, 0, 0.37), ARMOUR, seg=14, bevel=0.005)
                pipe([(0, -0.03, 0.39), (0, -0.05, 0.43), (0, -0.2, 0.4), (0, -0.25, 0.36)], 0.014, "metal", 8)
        with at((0, 0, 0.05), 60 * k):
            with at((0, 0.42, 0.04), tilt=8):
                box((0.24, 0.05, 0.2), (0, 0.01, 0), ARMOUR, bevel=0.008)
                box((0.12, 0.012, 0.018), (0, 0.04, 0.1), VIOLET if k % 2 else BLUE, bevel=0)
    torus(0.3, 0.016, (0, 0, 0.452), VIOLET, seg=36)


def plasma_turret():
    """A long gun of two split rails with the plasma between them; muzzle 1.0 forward at z = 0.35."""
    prism(hexagon(0.32, 30), 0.06, (0, 0, 0), "dark", bevel=0.006)
    facet([(-.5, [(.08, .14), (.13, .24), (.1, .42)]), (-.3, [(.18, .07), (.25, .26), (.17, .5)]), (.12, [(.19, .06), (.27, .27), (.16, .52)]), (.32, [(.1, .16), (.16, .3), (.1, .45)])], ARMOUR, 0.012)
    side([(-.4, .5), (.02, .535), (-.05, .59), (-.32, .57)], 0.16, (0, 0, 0), BLUE, bevel=0.006)
    for s in (-1, 1):
        with at((s * 0.245, -0.1, 0.18), -90 * s, tilt=5):
            louvre(0.28, 0.14, 5)
        with at((s * 0.25, 0.1, 0.36), -90 * s, tilt=-22):
            box((0.12, 0.01, 0.03), (0, 0, 0), VIOLET, bevel=0)
        side([(.24, .25), (.98, .3), (1.04, .35), (.98, .4), (.24, .45)], 0.05, (s * 0.085, 0, 0), GREY, bevel=0.008)            # rails
        side([(.3, .33), (.9, .345), (.9, .355), (.3, .37)], 0.054, (s * 0.085, 0, 0), BLUE, bevel=0)
        pipe([(s * 0.12, -0.38, 0.46), (s * 0.18, -0.2, 0.55), (s * 0.13, 0.12, 0.52), (s * 0.1, 0.32, 0.44)], 0.018, "metal", 8)
    cyl(0.035, 0.7, (0, 0.26, 0.35), VIOLET, FWD, seg=12, bevel=0)                                                          # what is in between
    for i, y in enumerate((0.34, 0.5, 0.66, 0.82)):
        prism(rect(0.27 - 0.02 * i, 0.25 - 0.02 * i, 0.05), 0.05, (0, y, 0.35), "dark", None, FWD, bevel=0.005)
        prism(rect(0.285 - 0.02 * i, 0.265 - 0.02 * i, 0.055), 0.014, (0, y + 0.018, 0.35), VIOLET, None, FWD, bevel=0)
    for k in range(3):                                                                                                      # cooling fins
        box((0.3, 0.02, 0.14), (0, -0.42 - 0.05 * k, 0.2 + 0.015 * k), "dark", bevel=0.003)


def wall():
    """Where the arms of a wall meet: a blunt six-sided post with a lamp."""
    prism(hexagon(0.17, 0), 0.66, (0, 0, -0.06), STONE, hexagon(0.12, 0), bevel=0.012)
    prism(hexagon(0.15, 0), 0.05, (0, 0, 0.58), ARMOUR, hexagon(0.115, 0), bevel=0.008)
    prism(hexagon(0.13, 0), 0.016, (0, 0, 0.55), GLOW, bevel=0)
    for k in range(3):
        with at((0, 0, 0), 120 * k + 30):
            box((0.09, 0.02, 0.26), (0, 0.135, 0.12), ARMOUR, (R(5), 0, 0), bevel=0.005)


def wall_arm():
    """From the post to the edge of the tile, to the front: leaning slabs in a steel frame."""
    n = 0.872
    # Seen from the end: wide at the foot, both faces leaning in.
    def slab_(y0, y1, w0, w1, h, mat, z=-0.08, bevel=0.01):
        prism([(w0, y0), (w0, y1), (-w0, y1), (-w0, y0)], h, (0, 0, z), mat, [(w1, y0), (w1, y1), (-w1, y1), (-w1, y0)], bevel=bevel)
    slab_(0.08, n, 0.13, 0.055, 0.56, STONE)
    slab_(0.08, n, 0.15, 0.135, 0.14, GREY)
    slab_(0.08, n, 0.072, 0.05, 0.045, ARMOUR, 0.47, 0.006)
    for y in (0.3, 0.62):
        for s in (-1, 1):
            with at((s * 0.103, y, 0.06), -90 * s, tilt=7.5):
                box((0.24, 0.02, 0.3), (0, 0, 0.04), ARMOUR, bevel=0.006)
                box((0.16, 0.008, 0.022), (0, 0.012, 0.27), BLUE, bevel=0)
                bolts((-0.1, 0.01, 0.07), (0.1, 0.01, 0.07), 4)
    for y in (0.46, 0.845):
        slab_(y - 0.03, y + 0.03, 0.155, 0.075, 0.6, "dark", -0.08, 0.008)
        for s in (-1, 1):
            with at((s * 0.112, y, 0.2), -90 * s, tilt=8):
                box((0.014, 0.012, 0.16), (0, 0, 0), GLOW, bevel=0)


# --- ships ------------------------------------------------------------------------

def wake_line(st, mat=BLUE, r=0.013):
    """A line along the side of a hull, from (y, half beam, height)."""
    for s in (-1, 1):
        for (y0, w0, z0), (y1, w1, z1) in zip(st, st[1:]):
            beam((s * w0, y0, z0), (s * w1, y1, z1), r, mat, 5)


def torpedo_tubes(x, y, z, turn):
    with at((x, y, z), turn):
        cyl(0.07, 0.03, (0, 0, 0), "dark", seg=12, bevel=0.003)
        for i in (-1, 0, 1):
            cyl(0.03, 0.34, (i * 0.062, -0.18, 0.06), GREY, FWD, seg=10, bevel=0.003)
            cyl(0.024, 0.006, (i * 0.062, 0.158, 0.06), "soot", FWD, seg=10, bevel=0)
        for q in (-0.1, 0.08):
            box((0.2, 0.025, 0.05), (0, q, 0.035), ARMOUR, bevel=0.004)


def frigate():
    """Fast and narrow, with an armoured well amidships for infantry, who fire through its ports."""
    facet([(-1.4, [(.02, -.12), (.17, -.08), (.31, .07), (.26, .19)]), (-.5, [(.02, -.2), (.16, -.15), (.34, .07), (.29, .2)]), (.45, [(.02, -.21), (.12, -.16), (.29, .09), (.24, .22)]), (1.15, [(.006, -.16), (.04, -.11), (.15, .14), (.12, .25)]), (1.58, [(.001, .0), (.003, .05), (.01, .21), (.007, .28)])], ARMOUR, 0.007)
    wake_line([(-1.38, .312, .072), (-.5, .342, .072), (.45, .293, .092), (1.15, .154, .142)])
    stencil("F-31", 0.1, "marking", (0.235, 0.62, 0.165), (R(68), 0, R(78)))
    box((0.5, 0.95, 0.008), (0, -0.92, 0.193), "tread", bevel=0, uv=2)
    # The well: walls that lean in, ports, benches.
    for s in (-1, 1):
        side([(-1.24, .19), (-.34, .19), (-.38, .36), (-1.2, .36)], 0.035, (s * 0.235, 0, 0), CLAD, bevel=0.006)
        box((0.05, 0.9, 0.02), (s * 0.235, -0.79, 0.355), GREY, bevel=0.004)
        for y in (-1.08, -0.79, -0.5):
            with at((s * 0.253, y, 0.27), -90 * s):
                box((0.15, 0.012, 0.06), (0, 0, 0), "dark", bevel=0.003); box((0.11, 0.016, 0.022), (0, 0, 0.02), "soot", bevel=0)
        box((0.07, 0.8, 0.05), (s * 0.18, -0.79, 0.196), GREY, bevel=0.005)
    box((0.44, 0.03, 0.17), (0, -1.235, 0.19), CLAD, bevel=0.006)
    with at((0, -1.25, 0.2), 180):
        shutter(0.24, 0.11, n=4, lamp=None)
    side([(-.34, .19), (.36, .21), (.26, .44), (.12, .54), (-.24, .54), (-.32, .42)], 0.34, (0, 0, 0), CLAD, bevel=0.01)         # bridge
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.17, .34), (.24, .18), (.24, -.27), (.17, -.33))][::s], 0.24, (0, 0, 0.19), ARMOUR, [(s * a, b) for a, b in ((.17, .24), (.19, .14), (.19, -.23), (.17, -.28))][::s], bevel=0.005)
        with at((s * 0.173, 0.02, 0.46), -90 * s):
            slit(0.26, 0.04, hood=False, mullions=2)
        torpedo_tubes(s * 0.13, 0.55, 0.215, -14 * s)
    with at((0, 0.205, 0.475), tilt=30):
        slit(0.28, 0.04, mullions=4)
    box((0.36, 0.1, 0.02), (0, 0.06, 0.538), BLUE, bevel=0.004)
    side([(-.22, .53), (.04, .53), (-.06, .98), (-.14, .98)], 0.08, (0, 0, 0), ARMOUR, bevel=0.008)                              # mast
    box((0.3, 0.05, 0.02), (0, -0.1, 0.8), "dark", bevel=0.004)
    box((0.22, 0.04, 0.06), (0, -0.09, 0.98), GREY, bevel=0.005); box((0.18, 0.044, 0.02), (0, -0.088, 1.0), GLOW, bevel=0)
    with at((0, -0.12, 1.03)):
        mast(0.26, 0.006, bars=1)
    ball(0.07, (0, -0.27, 0.58), "marking", 14)                                                                                 # radome
    for s in (-1, 1):                                                                                                           # sonar arms, engines
        beam((s * 0.27, 0.1, 0.12), (s * 0.36, 0.1, -0.06), 0.014, "metal", 6); lathe([(0, -0.1), (0.03, -0.07), (0.03, 0.06), (0, 0.1)], (s * 0.36, 0.1, -0.07), GLOW, FWD, 10)
        cyl(0.055, 0.06, (s * 0.12, -1.38, 0.0), "dark", (R(90), 0, 0), seg=14); cyl(0.04, 0.064, (s * 0.12, -1.38, 0.0), GLOW, (R(90), 0, 0), seg=12, bevel=0)
    railing([(-0.18, 0.95), (0, 1.42), (0.18, 0.95)], 0.24, 0.07, "metal")


def frigate_turret():
    """Muzzle 0.5 forward at z = 0.08."""
    prism(rect(0.22, 0.22, 0.05), 0.03, (0, 0, -0.02), "dark", bevel=0.004)
    facet([(-.13, [(.07, .0), (.09, .05), (.05, .12)]), (.02, [(.1, .0), (.12, .05), (.07, .15)]), (.15, [(.03, .02), (.055, .06), (.03, .1)])], ARMOUR, 0.006)
    box((0.05, 0.12, 0.004), (0, -0.05, 0.142), BLUE, bevel=0)
    autocannon(0.5, 0.08, 0.055, 0.12)


def destroyer():
    """A hull that leans in all the way up, one block of a superstructure, the launcher before it."""
    facet([(-1.55, [(.02, -.14), (.2, -.1), (.33, .06), (.25, .22)]), (-.5, [(.02, -.23), (.2, -.17), (.38, .06), (.29, .24)]), (.55, [(.02, -.24), (.15, -.18), (.33, .08), (.25, .26)]), (1.25, [(.006, -.19), (.05, -.13), (.18, .13), (.13, .29)]), (1.78, [(.001, -.04), (.003, .03), (.01, .16), (.006, .31)])], ARMOUR, 0.008)
    wake_line([(-1.53, .333, .062), (-.5, .383, .062), (.55, .333, .082), (1.25, .184, .132)])
    stencil("D-07", 0.12, "marking", (0.255, 0.75, 0.17), (R(66), 0, R(78)))
    prism(hexagon(0.24, 30), 0.05, (0, 0.62, 0.25), GREY, hexagon(0.22, 30), bevel=0.006)
    # The block.
    prism([(.27, -.95), (.27, .1), (.12, .3), (-.12, .3), (-.27, .1), (-.27, -.95)], 0.34, (0, 0, 0.22), CLAD, [(.2, -.85), (.2, .04), (.08, .17), (-.08, .17), (-.2, .04), (-.2, -.85)], bevel=0.01)
    prism([(.2, -.4), (.2, .04), (.08, .17), (-.08, .17), (-.2, .04), (-.2, -.4)], 0.22, (0, 0, 0.56), ARMOUR, [(.14, -.32), (.14, -.0), (.05, .08), (-.05, .08), (-.14, -.0), (-.14, -.32)], bevel=0.008)
    for s in (-1, 1):
        with at((s * 0.137, 0.105, 0.6), -48 * s, tilt=16):
            slit(0.15, 0.045, hood=False, mullions=1)
        with at((s * 0.238, -0.45, 0.36), -90 * s, tilt=12):
            slit(0.5, 0.035, mullions=5)
            with at((0, 0, -0.05)):
                strip(0.6)
        with at((s * 0.182, -0.16, 0.62), -90 * s, tilt=15):
            box((0.2, 0.014, 0.1), (0, 0, 0), GREY, bevel=0.004)                    # flat radar
        cyl(0.06, 0.06, (s * 0.13, -1.53, 0.0), "dark", (R(90), 0, 0), seg=14); cyl(0.044, 0.064, (s * 0.13, -1.53, 0.0), GLOW, (R(90), 0, 0), seg=12, bevel=0)
        railing([(s * 0.23, -1.5), (s * 0.27, -1.0)], 0.225, 0.08, "metal")
    with at((0, 0.128, 0.6), tilt=20):
        slit(0.12, 0.045, hood=False)
    box((0.3, 0.3, 0.014), (0, -0.16, 0.777), BLUE, bevel=0.003)
    side([(-.3, .77), (-.02, .77), (-.12, 1.2), (-.2, 1.2)], 0.09, (0, 0, 0), ARMOUR, bevel=0.008)
    for z, w in ((0.92, 0.3), (1.08, 0.22)):
        box((w, 0.05, 0.02), (0, -0.15, z), "dark", bevel=0.004)
    with at((0, -0.16, 1.2)):
        mast(0.28, 0.007, bars=2)
    prism(rect(0.24, 0.3, 0.04), 0.16, (0, -0.64, 0.56), GREY, rect(0.17, 0.22, 0.03), bevel=0.008)                              # funnel
    box((0.13, 0.17, 0.006), (0, -0.64, 0.718), "soot", bevel=0)
    landing_pad = [(.2, -1.0), (.2, -1.46), (-.2, -1.46), (-.2, -1.0)]
    prism(landing_pad[::-1], 0.006, (0, 0, 0.226), "tread", bevel=0, uv=2)
    torus(0.13, 0.008, (0, -1.23, 0.234), "marking", seg=28)


def destroyer_turret():
    """The rocket launcher of the defences, a little smaller."""
    with scaled(0.72):
        launcher_turret()


def carrier():
    """A flat deck from end to end, longer on one side, and a slim island."""
    facet([(-1.7, [(.03, -.18), (.27, -.13), (.4, .08), (.42, .3)]), (-.6, [(.03, -.27), (.28, -.2), (.44, .1), (.5, .32)]), (.6, [(.03, -.28), (.22, -.21), (.4, .12), (.5, .34)]), (1.35, [(.008, -.22), (.07, -.15), (.24, .18), (.36, .36)]), (1.8, [(.002, -.06), (.01, .02), (.06, .2), (.2, .38)])], ARMOUR, 0.008)
    plan = [(.56, -1.62), (.56, .7), (.36, 1.55), (.22, 1.86), (-.22, 1.86), (-.4, 1.5), (-.66, .95), (-.66, -1.0), (-.5, -1.3), (-.5, -1.62)]
    prism(plan, 0.05, (0, 0, 0.36), GREY, [(x * 1.02, y * 1.01) for x, y in plan], bevel=0.008)
    prism([(x * 0.985, y * 0.99) for x, y in plan], 0.008, (0, 0, 0.408), "tread", bevel=0, uv=1.5)
    with at((-0.18, -0.2, 0.417), 9):                                                 # the angled runway
        for k in range(7):
            box((0.018, 0.15, 0.003), (0, -1.0 + 0.32 * k, 0), "marking", bevel=0)
        for s in (-1, 1):
            box((0.014, 2.3, 0.003), (s * 0.17, 0, 0), "marking", bevel=0)
    for k in range(10):
        box((0.014, 0.014, 0.006), (0.45, -1.5 + 0.22 * k, 0.418), GLOW, bevel=0)
    for x, y in ((0.3, -1.2), (0.3, 1.0)):                                           # lifts
        prism(rect(0.34, 0.4, 0.03), 0.004, (x, y, 0.415), BLUE, bevel=0)
        prism(rect(0.3, 0.36, 0.03), 0.005, (x, y, 0.416), GREY, bevel=0)
    stencil("DC1", 0.2, "marking", (-0.06, 1.36, 0.418), (0, 0, 0))
    wake_line([(-1.68, .405, .085), (-.6, .445, .105), (.6, .405, .125), (1.35, .245, .185)])
    for s in (-1, 1):
        for y in (-1.2, -0.7, -0.2, 0.3):                                            # galleries under the deck
            with at((s * 0.45, y, 0.2), -90 * s, tilt=-12):
                box((0.36, 0.02, 0.09), (0, 0, 0), "dark", bevel=0.004); box((0.3, 0.026, 0.05), (0, 0, 0.02), "soot", bevel=0)
        cyl(0.07, 0.07, (s * 0.18, -1.68, -0.02), "dark", (R(90), 0, 0), seg=14); cyl(0.052, 0.074, (s * 0.18, -1.68, -0.02), GLOW, (R(90), 0, 0), seg=12, bevel=0)
    with at((0.46, 0.12, 0.41)):                                                     # island
        prism([(.1, -.42), (.1, .3), (.02, .42), (-.1, .34), (-.1, -.42)], 0.3, (0, 0, 0), CLAD, [(.09, -.36), (.09, .24), (.02, .33), (-.075, .26), (-.075, -.36)], bevel=0.008)
        prism([(.11, -.1), (.11, .2), (.02, .33), (-.11, .26), (-.11, -.1)], 0.13, (0, 0, 0.3), ARMOUR, [(.09, -.08), (.09, .17), (.02, .27), (-.09, .21), (-.09, -.08)], bevel=0.006)
        with at((-0.103, 0.08, 0.34), 90, tilt=8):
            slit(0.26, 0.04, hood=False, mullions=3)
        with at((-0.04, 0.28, 0.345), 36, tilt=14):
            slit(0.1, 0.04, hood=False)
        with at((-0.094, -0.2, 0.1), 90, tilt=5):
            strip(0.3)
        side([(-.3, .3), (-.1, .3), (-.15, .74), (-.24, .74)], 0.07, (0, 0, 0), ARMOUR, bevel=0.006)
        box((0.24, 0.05, 0.02), (0, -0.2, 0.52), "dark", bevel=0.004); box((0.2, 0.03, 0.07), (0, -0.19, 0.64), GREY, bevel=0.004)
        with at((0, -0.2, 0.74)):
            mast(0.26, 0.007, bars=2)
        box((0.19, 0.26, 0.012), (0, 0.06, 0.43), BLUE, bevel=0.003)


def hornet():
    """A small armed wing, driven by two fans in it; the gun is under its nose."""
    prism([(0, .34), (-.08, .2), (-.36, -.08), (-.38, -.2), (-.12, -.16), (0, -.22), (.12, -.16), (.38, -.2), (.36, -.08), (.08, .2)], 0.035, (0, 0, -0.01), ARMOUR, [(0, .28), (-.05, .16), (-.33, -.1), (-.35, -.18), (-.1, -.14), (0, -.18), (.1, -.14), (.35, -.18), (.33, -.1), (.05, .16)], bevel=0.005)
    side([(.3, .0), (.18, .075), (-.05, .085), (-.2, .03), (-.2, -.02), (.2, -.05)], 0.09, (0, 0, 0), GREY, bevel=0.01)
    box((0.05, 0.03, 0.02), (0, 0.2, 0.052), GLOW, (R(-30), 0, 0), bevel=0)
    for s in (-1, 1):
        cyl(0.075, 0.05, (s * 0.17, -0.04, -0.015), "dark", seg=18, bevel=0.004)
        cyl(0.062, 0.052, (s * 0.17, -0.04, -0.016), "soot", seg=18, bevel=0)
        torus(0.066, 0.006, (s * 0.17, -0.04, 0.036), GLOW, seg=22)
        for k in range(3):
            a = R(120 * k)
            beam((s * 0.17, -0.04, 0.03), (s * 0.17 + 0.06 * math.cos(a), -0.04 + 0.06 * math.sin(a), 0.03), 0.004, "metal", 4)
        prism([(s * a, b) for a, b in ((.31, -.1), (.36, -.09), (.375, -.2), (.33, -.2))][::s], 0.04, (0, 0, -0.012), BLUE, bevel=0)
        side([(-.12, 0), (-.22, 0), (-.27, .11), (-.22, .11)], 0.012, (s * 0.09, 0, 0.03), ARMOUR, bevel=0.002)
        cyl(0.012, 0.16, (s * 0.24, -0.06, -0.035), "metal", FWD, seg=8, bevel=0)
    box((0.045, 0.09, 0.04), (0, 0.13, -0.09), "dark", bevel=0.005)
    cyl(0.009, 0.16, (0, 0.17, -0.075), "metal", FWD, seg=8, bevel=0)


def petal_dish(r, tilt_mat=ARMOUR, n=12):
    """A faceted dish that opens along +Z, dark inside, ribbed outside."""
    shape = [(.12, .0), (.5, .1), (.84, .27), (1.0, .42)]
    for off, mat, k in ((0.0, GREY, 1.0), (-.045, tilt_mat, 1.02)):
        lathe([(r * a * k, r * z + off) for a, z in shape], (0, 0, 0), mat, seg=n, smooth=0)
    lathe([(r * 1.0, r * .42), (r * 1.045, r * .42), (r * 1.045, r * .42 - .07), (r * 1.0, r * .42 - .07)], (0, 0, 0), STONE, seg=n, smooth=0)
    for k in range(n):
        with at(turn=360 / n * k):
            pts = [(0, r * a * 1.03, r * z - .05) for a, z in shape]
            for a, b in zip(pts, pts[1:]):
                beam(a, b, .022, "dark", 4)
            if k % 2 == 0:                                                          # petals of light inside
                a, b = (0, r * .5, r * .1 + .03), (0, r * .84, r * .27 + .03)
                beam(a, b, .014, "glow_violet", 4)
            with at((0, r * 1.045 * math.cos(math.pi / n), r * .42 - .055), 180 / n):
                box((r * .3, .012, .03), (0, .004, 0), BLUE if k % 3 else "dark", bevel=0)


def uplink():
    """Orbital plasma cannon uplink: a drum on raking buttresses, capacitors full of
    plasma round it, and a control block. The dish on top is a part of its own."""
    deck(2.3, "09")
    with at((0, 0, .05)):
        for r, h, z, k, m in ((1.32, .22, 0, .95, STONE), (1.12, .5, .22, .86, CLAD), (.98, .12, .72, .97, STONE)):
            plan = [(r * math.cos(R(45 * i + 22.5)), r * math.sin(R(45 * i + 22.5))) for i in range(8)]
            prism(plan, h, (0, 0, z), m, [(x * k, y * k) for x, y in plan], bevel=.016)
        cyl(.62, .1, (0, 0, .84), "dark", seg=24, bevel=.012); cyl(.56, .05, (0, 0, .93), "metal", seg=24, bevel=.006)
        torus(.6, .018, (0, 0, .93), "glow_violet", seg=32)
        for i in range(8):
            with at(turn=45 * i):
                with at((0, 1.03, .22), tilt=9):
                    if i % 2:
                        slit(.5, .07, mullions=4)
                    else:
                        louvre(.42, .26, 5)
            if i % 2 == 0:                                                          # buttresses with the plasma in them
                with at(turn=45 * i + 22.5):
                    side([(.86, 0), (1.72, 0), (1.72, .1), (1.42, .3), (1.2, 1.0), (.9, 1.0)], .2, (0, 0, 0), ARMOUR, bevel=.014)
                    side([(1.3, .28), (1.46, .28), (1.24, 1.02), (1.1, 1.02)], .23, (0, 0, 0), BLUE, bevel=.006)
                    with at((0, 1.62, .1)):
                        cyl(.1, .06, (0, 0, 0), "dark", seg=12, bevel=.006)
                        cyl(.072, .5, (0, 0, .05), "glow_violet", seg=12, bevel=0)
                        for z in (.17, .32, .47):
                            cyl(.088, .025, (0, 0, z), "metal", seg=12, bevel=.003)
                        cyl(.1, .09, (0, 0, .55), GREY, seg=12, r2=.07, bevel=.006)
                    pipe([(0, 1.62, .66), (0, 1.62, .8), (0, 1.1, .92), (0, .66, .92)], .03, "metal", 8)
    with at((1.35, -.98, .05), -28):                                                # control block under the relay mast
        taper(.78, .62, .5, (0, 0, 0), STONE, (.93, .9), c=.07, bevel=.014)
        with at((0, .3, .2), tilt=3):
            slit(.56, .1, mullions=4)
        with at((-.385, 0, .2), 90, tilt=2):
            slit(.36, .06, mullions=2)
        with at((0, 0, .5)):
            roofscape(.6, .44, 5, 3)
    with at((-1.42, -.98, .05), 25):
        cooler(.5, .34, .34, ARMOUR)
        with at((0, .34, 0)):
            cooler(.5, .3, .28, GREY)
    trunk([(-1.1, -.8, .3), (-.7, -.55, .3)], .16, .16)
    with at((-1.5, .75, .05), 60):
        aerial(.3)
    for x in (-.32, 0, .32):
        with at((x, -1.72, .05), 180):
            riser(.5, 3, .024, .07)
    with at((0, 1.33, .05)):
        shutter(.4, .3, GREY, n=3)


def uplink_dish():
    """Turns slowly round the drum at z = 0.98, the dish looking up."""
    cyl(.5, .1, (0, 0, 0), GREY, seg=20, bevel=.012)
    for s in (-1, 1):
        side([(-.34, .08), (.34, .08), (.16, .62), (-.1, .7)], .12, (s * .44, 0, 0), ARMOUR, bevel=.012)
        side([(-.2, .1), (.2, .1), (.08, .5), (-.04, .52)], .135, (s * .44, 0, 0), BLUE, bevel=.006)
        cyl(.1, .1, (s * .5 - .05, 0, .6), "dark", (0, R(90), 0), seg=14, bevel=.008)
    box((.74, .3, .16), (0, -.12, .1), "dark", bevel=.014)
    with at((0, 0, .62), tilt=-24):
        cyl(.26, .3, (0, 0, -.2), GREY, seg=16, r2=.34, bevel=.012)
        cyl(.18, .12, (0, 0, -.32), "dark", seg=14, bevel=.008)
        with at((0, 0, .06)):
            petal_dish(1.28)
            cyl(.15, .1, (0, 0, 0), "metal", seg=14, r2=.1, bevel=.006)
            cyl(.05, .62, (0, 0, .08), "glow_violet", seg=12, bevel=0)              # what it is all about
            for z in (.2, .36, .52):
                torus(.1, .016, (0, 0, z), "chrome", seg=20)
            for k in range(3):
                a = R(120 * k + 30)
                beam((1.12 * math.cos(a), 1.12 * math.sin(a), .47), (.09 * math.cos(a), .09 * math.sin(a), .95), .02, ARMOUR, 6)
            prism([(.12 * math.cos(R(60 * k)), .12 * math.sin(R(60 * k))) for k in range(6)], .12, (0, 0, .9), GREY, bevel=.01)
            ball(.075, (0, 0, .86), "glow_violet", 16)


ARMS = {
    "uplink": uplink, "uplink_dish": uplink_dish,
    "launcher": launcher, "launcher_turret": launcher_turret, "autocannon_post": autocannon_post, "autocannon_post_turret": autocannon_post_turret, "plasma": plasma, "plasma_turret": plasma_turret, "wall": wall, "wall_arm": wall_arm,
    "frigate": frigate, "frigate_turret": frigate_turret, "destroyer": destroyer, "destroyer_turret": destroyer_turret, "carrier": carrier, "hornet": hornet,
}
