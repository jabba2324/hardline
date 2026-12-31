"""StarFederation defences and ships: battered bastions with iron guns on top, spiked
walls, and riveted hulls with funnels. The parts are federation.py's, which takes
these into its set.

Turrets turn on the height given in `details.MOUNTS`. Ships have their waterline at 0.
"""
from alliance import boat_hull
from federation import *
from details import scaled

EMBER = "furnace"


# --- defences ---------------------------------------------------------------------

def bastion(mount, r=0.54, fins=4, mat=ASH):
    """Stone stump on a rough foot, clasped by fins, with an iron ring at `mount`."""
    slab(0.86)
    prism(octagon(r + 0.06), 0.09, (0, 0, 0.04), ROCK, octagon(r + 0.02), bevel=0.012)
    prism(octagon(r), mount - 0.13, (0, 0, 0.08), mat, octagon(r * 0.76), bevel=0.01)
    prism(octagon(r * 0.8), 0.05, (0, 0, mount - 0.07), IRON, bevel=0.008)
    cyl(r * 0.56, 0.03, (0, 0, mount - 0.03), BLACK, seg=20, bevel=0.005)
    for k in range(fins):
        with at((0, 0, 0.05), 360 / fins * k + 45):
            with at((0, r * 0.84, 0)):
                fin(mount - 0.12, 0.18, 0.13, 0.18, 0.1)


def flame():
    """Fuel vats round a low bastion, a grate of embers in front."""
    bastion(0.36, 0.48)
    for x, y, h in ((-0.5, -0.36, 0.42), (-0.24, -0.6, 0.36), (0.52, -0.34, 0.34)):
        with at((x, y, 0.05)):
            vat(0.1, h, ORANGE if h > 0.4 else COPPER)
    pipe([(-0.5, -0.36, 0.12), (-0.32, -0.24, 0.12), (-0.2, -0.14, 0.33)], 0.02, BRASS, 8)
    pipe([(-0.24, -0.6, 0.12), (-0.12, -0.4, 0.12), (-0.08, -0.18, 0.33)], 0.02, BRASS, 8)
    pipe([(0.52, -0.34, 0.12), (0.3, -0.24, 0.12), (0.18, -0.12, 0.33)], 0.02, BRASS, 8)
    for k in (0, 1, 3):
        with at(turn=90 * k):
            with at((0, 0.41, 0.12), tilt=16):
                box((0.2, 0.03, 0.12), (0, 0, 0), BLACK, bevel=0.005); box((0.16, 0.036, 0.08), (0, 0, 0.02), EMBER, bevel=0)
                for i in range(4):
                    box((0.012, 0.05, 0.1), (-0.06 + 0.04 * i, 0, 0.01), BLACK, bevel=0)
    ammo_box(0.5, 0.4, 0.05, 0.18, 35, WOOD, BLACK)


def flame_turret():
    """A boiler on a turntable with a nozzle like a dragon's; muzzle 0.75 forward at z = 0.3."""
    cyl(0.27, 0.05, (0, 0, 0), BLACK, seg=20, bevel=0.006)
    side([(-.2, .04), (.16, .04), (.2, .14), (.12, .26), (-.16, .26)], 0.3, (0, 0, 0), IRON, bevel=0.01)
    cyl(0.16, 0.42, (0, -0.24, 0.27), OXIDE, FWD, seg=18, bevel=0.02)                                            # boiler
    for y in (-0.2, -0.04, 0.12):
        cyl(0.168, 0.026, (0, y, 0.27), BLACK, FWD, seg=18, bevel=0)
    for k in range(10):
        a = R(36 * k)
        ball(0.009, (0.12 * math.cos(a), 0.184, 0.27 + 0.12 * math.sin(a)), BLACK, 6)
    lathe([(0.13, 0), (0.12, 0.06), (0.06, 0.12), (0.045, 0.3), (0.05, 0.4), (0.09, 0.5), (0.1, 0.55), (0.085, 0.55), (0.05, 0.47)], (0, 0.17, 0.29), BLACK, FWD, 16)     # nozzle
    cyl(0.055, 0.01, (0, 0.62, 0.29), EMBER, FWD, seg=14, bevel=0)
    for y in (0.33, 0.42):
        cyl(0.06, 0.016, (0, y, 0.29), BRASS, FWD, seg=14, bevel=0)
    pipe([(0.02, 0.22, 0.42), (0.0, 0.4, 0.42), (0, 0.66, 0.41)], 0.01, COPPER, 6)                                                                                       # pilot
    ball(0.02, (0, 0.67, 0.41), EMBER, 8)
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.16, .15), (.3, .04), (.31, .07), (.17, .19))][::s], 0.32, (0, 0, 0.05), ORANGE, bevel=0.005)                                    # shield
        with at((s * 0.236, 0.115, 0.05), -38 * s):
            rivets((-0.06, 0.028, 0.03), (0.06, 0.028, 0.03), 4, 0.008, BLACK); rivets((-0.06, 0.028, 0.29), (0.06, 0.028, 0.29), 4, 0.008, BLACK)
        with at((s * 0.11, -0.2, 0.36)):
            funnel(0.028, 0.24)
        pipe([(s * 0.14, -0.2, 0.2), (s * 0.24, -0.1, 0.18), (s * 0.2, 0.12, 0.2), (s * 0.08, 0.24, 0.26)], 0.016, BRASS, 8)
    with at((0, -0.255, 0.27), 180):
        porthole(0.06, EMBER)


def flakgun():
    """Bastion among sandbags, with crates of shells."""
    bastion(0.4, 0.5)
    bag_wall((0.12, 0.66), (0.58, 0.36), 2, 0.05); bag_wall((-0.58, 0.36), (-0.12, 0.66), 2, 0.05)
    for x, y, t in ((0.54, -0.24, 50), (0.4, -0.5, 20), (-0.52, -0.28, -40)):
        ammo_box(x, y, 0.05, 0.22, t, WOOD, BLACK)
    ammo_box(0.5, -0.32, 0.17, 0.2, 10, WOOD, BLACK)
    for i in range(4):
        cyl(0.024, 0.15, (-0.42 + 0.06 * i, -0.56, 0.05), BRASS, seg=8, bevel=0); cyl(0.024, 0.05, (-0.42 + 0.06 * i, -0.56, 0.2), BLACK, seg=8, r2=0.002, bevel=0)


def flakgun_turret():
    """Four long barrels that look up at the sky; muzzles 0.8 forward at z = 0.45 and more."""
    cyl(0.29, 0.05, (0, 0, 0), BLACK, seg=20, bevel=0.006)
    for s in (-1, 1):
        side([(-.22, .04), (.16, .04), (.12, .26), (.04, .38), (-.1, .38), (-.2, .24)], 0.04, (s * 0.2, 0, 0), OXIDE, bevel=0.008)
        rivets((s * 0.222, -0.16, 0.08), (s * 0.222, 0.1, 0.08), 6, 0.008, BLACK)
        cyl(0.05, 0.05, (s * 0.2, -0.02, 0.3), BLACK, (0, R(90 * s), 0), seg=14, bevel=0.004)
        prism([(s * a, b) for a, b in ((.08, .2), (.34, .08), (.35, .11), (.09, .235))][::s], 0.3, (0, 0, 0.06), IRON, bevel=0.005)
        box((0.09, 0.012, 0.07), (s * 0.22, 0.165, 0.16), ORANGE, (0, 0, R(-25 * s)), bevel=0)
        box((0.1, 0.1, 0.02), (s * 0.29, -0.16, 0.12), WOOD, bevel=0.004); box((0.1, 0.02, 0.12), (s * 0.29, -0.215, 0.13), WOOD, bevel=0.004)       # gunners' seats
        torus(0.05, 0.007, (s * 0.27, 0.04, 0.27), BRASS, (0, R(90), 0), 14)
    with at((0, -0.02, 0.3), tilt=24):
        box((0.3, 0.32, 0.17), (0, -0.05, -0.085), IRON, bevel=0.01)
        for s in (-1, 1):
            for z in (-0.045, 0.045):
                x = s * 0.085
                cyl(0.032, 0.24, (x, 0.08, z), BLACK, FWD, seg=12, bevel=0.003)
                cyl(0.019, 0.62, (x, 0.28, z), IRON, FWD, seg=10, bevel=0)
                for y in (0.4, 0.52):
                    cyl(0.024, 0.012, (x, y, z), BLACK, FWD, seg=10, bevel=0)
                lathe([(0.02, 0), (0.036, 0.05), (0.036, 0.07), (0.026, 0.07)], (x, 0.86, z), BLACK, FWD, 12)
            box((0.07, 0.12, 0.12), (s * 0.085, -0.06, 0.08), BRASS, bevel=0.005)                                                                        # clips
        for i in range(4):
            box((0.32, 0.014, 0.02), (0, -0.17 + 0.04 * i, 0.086), BLACK, bevel=0)
        torus(0.055, 0.005, (0, 0.2, 0.15), BRASS, (R(90), 0, 0), 18); torus(0.03, 0.004, (0, 0.2, 0.15), BRASS, (R(90), 0, 0), 14); beam((0, 0.2, 0.08), (0, 0.2, 0.2), 0.004, BLACK, 4)


def artillery():
    """Gun platform on spades dug into the yard, shells stacked behind."""
    bastion(0.38, 0.56, 4)
    for k in range(4):
        with at(turn=90 * k):
            side([(.4, .05), (.78, .05), (.8, .1), (.52, .24), (.4, .26)], 0.12, (0, 0, 0), IRON, bevel=0.008)
            box((0.2, 0.05, 0.12), (0, 0.76, 0.04), BLACK, bevel=0.006)
            rivets((-0.045, 0.5, 0.25), (0.045, 0.5, 0.25), 3, 0.009, BLACK)
    for i in range(3):
        for j in range(3 - i):
            with at((0.42 + 0.085 * j + 0.042 * i, -0.52, 0.05 + 0.072 * i)):
                cyl(0.04, 0.2, (0, -0.1, 0.04), BRASS, FWD, seg=12, bevel=0); lathe([(0.04, 0), (0.036, 0.05), (0, 0.13)], (0, 0.1, 0.04), BLACK, FWD, 12)
    with at((-0.55, -0.46, 0.05)):
        jib_ = 0.62
        beam((0, 0, 0), (0, 0, jib_), 0.022, BLACK, 8); beam((0, 0, jib_), (0.24, 0.2, jib_ + 0.05), 0.016, BLACK, 6); beam((0, 0, jib_ * 0.5), (0.14, 0.12, jib_ + 0.02), 0.009, BLACK, 4)
        beam((0.24, 0.2, jib_ + 0.05), (0.24, 0.2, 0.42), 0.004, "soot", 4); cyl(0.02, 0.04, (0.24, 0.2, 0.38), BRASS, seg=8)


def artillery_turret():
    """A howitzer as long as a house is wide, looking up; muzzle 1.2 forward at z = 0.6."""
    cyl(0.34, 0.05, (0, 0, 0), BLACK, seg=24, bevel=0.006)
    cyl(0.31, 0.02, (0, 0, 0.05), IRON, seg=24, bevel=0)
    for s in (-1, 1):
        side([(-.42, .06), (.2, .06), (.16, .2), (.05, .4), (-.08, .4), (-.36, .2)], 0.05, (s * 0.19, 0, 0), OXIDE, bevel=0.01)
        side([(-.38, .1), (.1, .1), (.08, .16), (-.34, .16)], 0.056, (s * 0.19, 0, 0), ORANGE, bevel=0)
        rivets((s * 0.218, -0.34, 0.08), (s * 0.218, 0.16, 0.08), 9, 0.009, BLACK); rivets((s * 0.218, -0.26, 0.19), (s * 0.218, 0.1, 0.19), 6, 0.009, BLACK)
        cyl(0.07, 0.06, (s * 0.19, -0.01, 0.31), BLACK, (0, R(90 * s), 0), seg=16, bevel=0.005); cyl(0.035, 0.07, (s * 0.19, -0.01, 0.31), BRASS, (0, R(90 * s), 0), seg=12, bevel=0.003)
        prism([(s * a, b) for a, b in ((.1, .24), (.36, .12), (.37, .155), (.11, .28))][::s], 0.42, (0, 0, 0.05), IRON, bevel=0.006)              # shield
        with at((s * 0.235, 0.215, 0.05), -25 * s):
            for z in (0.03, 0.38):
                rivets((-0.11, 0.022, z), (0.11, 0.022, z), 6, 0.009, BLACK)
            box((0.12, 0.012, 0.09), (0, 0.02, 0.17), ORANGE, bevel=0)
        torus(0.07, 0.008, (s * 0.26, -0.14, 0.26), BRASS, (0, R(90), 0), 18)
    with at((0, -0.01, 0.31), tilt=15):
        box((0.21, 0.24, 0.21), (0, -0.28, -0.105), BLACK, bevel=0.012)                                                                               # breech
        cyl(0.03, 0.16, (0.1, -0.28, 0.02), BRASS, (0, R(90), 0), seg=8, bevel=0.003)
        cyl(0.1, 0.5, (0, -0.1, 0), IRON, FWD, seg=20, r2=0.082, bevel=0.005)
        cyl(0.066, 0.86, (0, 0.38, 0), BLACK, FWD, seg=18, r2=0.054, bevel=0)
        for y, r in ((0.06, .104), (0.36, .09), (0.42, .09), (0.8, .066)):
            cyl(r, 0.03, (0, y, 0), OXIDE, FWD, seg=20, bevel=0.003)
        prism(octagon(0.09), 0.16, (0, 1.12, 0), BLACK, None, FWD, bevel=0.008)                                                                        # brake
        for y in (1.17, 1.225):
            box((0.19, 0.02, 0.09), (0, y, -0.045), "soot", bevel=0)
        for s in (-1, 1):
            cyl(0.03, 0.62, (s * 0.055, -0.14, 0.115), BRASS, FWD, seg=12, bevel=0.004)                                                                # recoil
            cyl(0.016, 0.3, (s * 0.055, 0.4, 0.115), "metal", FWD, seg=8, bevel=0)
        cyl(0.036, 0.6, (0, -0.1, -0.12), BLACK, FWD, seg=12, bevel=0.004)


def wall():
    """Where the arms of a wall meet: a stone stump with an iron spike."""
    prism(octagon(0.19), 0.6, (0, 0, -0.08), ASH, octagon(0.14), bevel=0.01)
    prism(octagon(0.21), 0.1, (0, 0, -0.06), ROCK, octagon(0.195), bevel=0.01)
    prism(octagon(0.16), 0.045, (0, 0, 0.5), BLACK, bevel=0.006)
    prism(octagon(0.145), 0.05, (0, 0, 0.545), IRON, octagon(0.06), bevel=0.005)
    with at((0, 0, 0.58)):
        spike(0.24, 0.028)
    for k in range(4):
        with at(turn=90 * k + 45):
            box((0.05, 0.02, 0.3), (0, 0.155, 0.1), ORANGE, (R(5), 0, 0), bevel=0.004)


def wall_arm():
    """From the post to the edge of the tile, to the front: iron plates on a stone foot, spikes along the top."""
    n = 0.872
    def bar(y0, y1, w0, w1, z, h, mat, bevel=0.008):
        prism([(w0, y0), (w0, y1), (-w0, y1), (-w0, y0)], h, (0, 0, z), mat, [(w1, y0), (w1, y1), (-w1, y1), (-w1, y0)], bevel=bevel)
    bar(0.1, n, 0.15, 0.12, -0.08, 0.18, ROCK, 0.012)
    bar(0.1, n, 0.085, 0.05, 0.09, 0.36, IRON)
    bar(0.1, n, 0.07, 0.062, 0.43, 0.035, BLACK, 0.005)
    for y, mat in ((0.24, OXIDE), (0.475, IRON), (0.71, OXIDE)):
        for s in (-1, 1):
            with at((s * 0.084, y, 0.11), -90 * s, tilt=5.6):
                box((0.21, 0.02, 0.29), (0, 0, 0), mat, bevel=0.006)
                for z in (0.03, 0.26):
                    rivets((-0.085, 0.012, z), (0.085, 0.012, z), 4, 0.009, BLACK)
                if mat == IRON:
                    box((0.14, 0.008, 0.05), (0, 0.012, 0.12), ORANGE, bevel=0)
    for y in (0.36, 0.59, 0.845):
        for s in (-1, 1):
            beam((s * 0.17, y, 0.02), (s * 0.055, y, 0.4), 0.02, BLACK, 4)
    for i in range(5):
        with at((0, 0.2 + 0.15 * i, 0.46)):
            spike(0.13, 0.014)


# --- ships ------------------------------------------------------------------------

def strakes(st, z=0.15):
    """Rubbing strake, an orange line and rivets along both sides, from (y, half beam)."""
    for s in (-1, 1):
        for (y0, w0), (y1, w1) in zip(st, st[1:]):
            a, b = Vector((s * w0, y0, z)), Vector((s * w1, y1, z))
            beam(a, b, 0.018, BLACK, 5)
            beam(a - Vector((s * 0.008, 0, 0.055)), b - Vector((s * 0.01, 0, 0.055)), 0.011, ORANGE, 4)
            rivets(a + Vector((-s * 0.012, 0.03, -0.09)), b + Vector((-s * 0.012, -0.03, -0.09)), max(3, int((b - a).length / 0.08)), 0.007, BLACK)


def flak_boat():
    """A broad landing ship: a ramp for a bow, an iron hold for infantry, the flak gun over it."""
    boat_hull([(-1.36, .28, .2, -.1, .17), (-1.1, .36, .26, -.16, .17), (-.2, .39, .27, -.2, .17), (.7, .38, .24, -.19, .18), (1.15, .32, .2, -.12, .22), (1.32, .27, .2, .0, .25)], OXIDE)
    strakes([(-1.34, .28), (-1.1, .355), (-.2, .388), (.7, .378), (1.15, .318)], 0.155)
    with at((0, 1.31, 0.0), tilt=-20):                                                              # ramp
        box((0.5, 0.05, 0.36), (0, 0, 0), IRON, bevel=0.008)
        for i in range(5):
            box((0.44, 0.02, 0.02), (0, 0.032, 0.04 + 0.065 * i), BLACK, bevel=0)
        for s in (-1, 1):
            rivets((s * 0.23, 0.027, 0.03), (s * 0.23, 0.027, 0.33), 6, 0.009, BLACK)
        poly(star(0.09), 0.012, (0, 0.045, 0.18), "marking", (0, 0, 0), bevel=0)
    for s in (-1, 1):
        beam((s * 0.27, 0.9, 0.34), (s * 0.25, 1.36, 0.34), 0.008, BLACK, 5); cyl(0.03, 0.04, (s * 0.27 - 0.02, 0.88, 0.33), BLACK, (0, R(90), 0), seg=10)
    box((0.56, 0.5, 0.012), (0, 0.98, 0.186), WOOD, bevel=0)
    # The hold: iron walls that lean in under a low roof.
    prism([(.33, -.52), (.33, .74), (-.33, .74), (-.33, -.52)], 0.2, (0, 0, 0.17), OXIDE, [(.27, -.46), (.27, .66), (-.27, .66), (-.27, -.46)], bevel=0.01)
    prism([(.29, -.48), (.29, .68), (-.29, .68), (-.29, -.48)], 0.03, (0, 0, 0.365), BLACK, bevel=0.006)
    prism([(.27, -.46), (.27, .66), (-.27, .66), (-.27, -.46)], 0.05, (0, 0, 0.39), IRON, [(.2, -.4), (.2, .58), (-.2, .58), (-.2, -.4)], bevel=0.008)
    for s in (-1, 1):
        for y in (-0.34, -0.06, 0.22, 0.5):
            with at((s * 0.308, y, 0.2), -90 * s, tilt=16):
                box((0.2, 0.014, 0.14), (0, 0, 0), IRON if y < 0.2 else ORANGE, bevel=0.004)
                for z in (0.02, 0.12):
                    rivets((-0.08, 0.009, z), (0.08, 0.009, z), 4, 0.007, BLACK)
    with at((0, 0.72, 0.18), tilt=12):
        box((0.3, 0.02, 0.16), (0, 0, 0), BLACK, bevel=0.005)
        for s in (-1, 1):
            box((0.13, 0.03, 0.14), (s * 0.07, 0, 0.005), IRON, bevel=0.004)
    cyl(0.17, 0.03, (0, 0.28, 0.42), BLACK, seg=20, bevel=0.005)
    # Bridge and funnels aft.
    prism([(.2, -1.0), (.2, -.62), (.1, -.52), (-.1, -.52), (-.2, -.62), (-.2, -1.0)], 0.4, (0, 0, 0.17), OXIDE, [(.17, -.97), (.17, -.63), (.08, -.55), (-.08, -.55), (-.17, -.63), (-.17, -.97)], bevel=0.008)
    with at((0, -0.545, 0.47)):
        box((0.13, 0.012, 0.05), (0, 0, 0), AMBER, bevel=0)
    for s in (-1, 1):
        with at((s * 0.128, -0.59, 0.47), -41 * s):
            box((0.09, 0.012, 0.05), (0, 0, 0), AMBER, bevel=0)
        with at((s * 0.175, -0.8, 0.47), -90 * s):
            box((0.16, 0.012, 0.05), (0, 0, 0), AMBER, bevel=0)
        with at((s * 0.12, -1.12, 0.17)):
            funnel(0.05, 0.58)
            cyl(0.054, 0.05, (0, 0, 0.42), ORANGE, seg=16, bevel=0)
        railing([(s * 0.24, -1.32), (s * 0.31, -1.05)], 0.175, 0.09, BLACK)
    prism([(.23, -1.02), (.23, -.6), (.12, -.49), (-.12, -.49), (-.23, -.6), (-.23, -1.02)], 0.03, (0, 0, 0.565), IRON, bevel=0.006)
    with at((0, -0.66, 0.595)):
        searchlight(0)
    beam((0, -0.88, 0.58), (0, -0.9, 1.12), 0.01, BLACK, 6); beam((-0.11, -0.89, 0.96), (0.11, -0.89, 0.96), 0.005, BLACK, 4)
    flag(0, -1.3, 0.17, 0.46, -90)


def flak_boat_turret():
    """The flak gun of the defences, on a ship."""
    with scaled(0.62):
        flakgun_turret()


def hull(length, r, sail):
    """A riveted cigar with a keel, planes and a propeller; its back is at z = 0.06."""
    c = 0.06 - r
    n = length / 2
    lathe([(0, 0), (r * .3, .03), (r * .62, .14), (r * .88, .36), (r, .62), (r, length - .95), (r * .9, length - .6), (r * .62, length - .28), (r * .24, length - .05), (0, length)], (0, -n, c), OXIDE, FWD, 24, 45)
    ys = [-n + 0.62 + i * (length - 1.57) / 5 for i in range(6)]
    for y in ys:
        cyl(r * 1.02, 0.026, (0, y - 0.013, c), BLACK, FWD, seg=24, bevel=0)
    for k in range(3):
        a = R(40 + 50 * k)
        rivets((r * 1.0 * math.cos(a), ys[0], c + r * 1.0 * math.sin(a)), (r * 1.0 * math.cos(a), ys[-1], c + r * 1.0 * math.sin(a)), 24, 0.008, BLACK)
    box((r * 0.5, length * 0.62, 0.05), (0, 0.05, 0.03), IRON, bevel=0.006)                                          # deck
    box((r * 0.42, length * 0.6, 0.006), (0, 0.05, 0.079), "tread", bevel=0, uv=2)
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((r * .7, n - .62), (r * 1.9, n - .78), (r * 1.9, n - .92), (r * .7, n - .95))][::s], 0.024, (0, 0, c), ORANGE, bevel=0.004)
        prism([(s * a, b) for a, b in ((r * .4, -n + .52), (r * 1.7, -n + .3), (r * 1.7, -n + .16), (r * .3, -n + .2))][::s], 0.024, (0, 0, c), ORANGE, bevel=0.004)
        for k in range(2):
            with at((s * r * 0.36, n - 0.27, c + (-.05, .07)[k])):
                cyl(0.036, 0.05, (0, 0, 0), BLACK, FWD, seg=12, bevel=0.003); cyl(0.026, 0.053, (0, 0, 0), "soot", FWD, seg=12, bevel=0)
    side([(-n + .5, c), (-n + .16, c), (-n + .08, c + r * 1.8), (-n + .22, c + r * 1.8)], 0.028, (0, 0, 0), ORANGE, bevel=0.005)
    side([(-n + .5, c), (-n + .16, c), (-n + .14, c - r * 1.3), (-n + .26, c - r * 1.3)], 0.028, (0, 0, 0), BLACK, bevel=0.005)
    for k in range(5):                                                                                             # propeller
        a = R(72 * k)
        beam((0, -n - 0.02, c), (0.17 * math.sin(a), -n - 0.04, c + 0.17 * math.cos(a)), 0.02, BRASS, 4)
    cyl(0.035, 0.09, (0, -n + 0.03, c), BRASS, (R(90), 0, 0), seg=12, r2=0.01, bevel=0)
    # Conning tower.
    y0, h = sail
    prism([(.09, y0 - .3), (.11, y0 + .02), (.05, y0 + .24), (-.05, y0 + .24), (-.11, y0 + .02), (-.09, y0 - .3)], h, (0, 0, 0.05), OXIDE, [(.07, y0 - .26), (.09, y0 + .02), (.035, y0 + .18), (-.035, y0 + .18), (-.09, y0 + .02), (-.07, y0 - .26)], bevel=0.008)
    prism([(.075, y0 - .27), (.095, y0 + .02), (.04, y0 + .19), (-.04, y0 + .19), (-.095, y0 + .02), (-.075, y0 - .27)], 0.03, (0, 0, 0.04 + h), BLACK, bevel=0.005)
    for s in (-1, 1):
        with at((s * 0.099, y0 - 0.02, 0.05 + h * 0.62), -90 * s, tilt=5):
            porthole(0.028)
        prism([(s * a, b) for a, b in ((.08, y0 + .08), (.26, y0 + .0), (.26, y0 - .07), (.08, y0 - .08))][::s], 0.018, (0, 0, 0.05 + h * 0.4), IRON, bevel=0.003)
        beam((s * 0.03, y0 + 0.2, 0.06 + h), (0, n - 0.5, 0.09), 0.004, BLACK, 4)
    for x, y, t in ((0.0, y0 + 0.02, 0.3), (0.035, y0 - 0.09, 0.22)):
        beam((x, y, 0.05 + h), (x, y, 0.05 + h + t), 0.011, IRON, 8); box((0.03, 0.05, 0.03), (x, y + 0.012, 0.05 + h + t), BLACK, bevel=0.003)
    side([(y0 + .13, .05), (y0 + .5, .05), (y0 + .16, .16)], 0.02, (0, 0, 0), ORANGE, bevel=0)
    return c


def submarine():
    """Riveted, with a ram of teeth for cutting nets."""
    hull(2.7, 0.21, (0.1, 0.26))
    for i in range(5):
        with at((0, 0.72 + 0.11 * i, 0.075 - 0.012 * i), tilt=-14):
            side([(-.045, 0), (.045, 0), (.03, .08)], 0.014, (0, 0, 0), BLACK, bevel=0)
    with at((0, 0.42, 0.075)):
        cyl(0.05, 0.05, (0, 0, 0), BLACK, seg=12, bevel=0.004); cyl(0.013, 0.34, (0, 0.03, 0.065), IRON, FWD, seg=8, bevel=0)


def missile_sub():
    """Longer and fatter, two rows of hatches behind the tower."""
    hull(3.3, 0.27, (0.42, 0.28))
    side([(-1.12, .04), (.12, .04), (.12, .13), (-1.0, .13)], 0.34, (0, 0, 0), IRON, bevel=0.012)
    for s in (-1, 1):
        rivets((s * 0.172, -0.98, 0.09), (s * 0.172, 0.08, 0.09), 16, 0.008, BLACK)
        for i in range(5):
            y = -0.9 + 0.215 * i
            cyl(0.07, 0.02, (s * 0.083, y, 0.125), BLACK, seg=16, bevel=0.003)
            cyl(0.058, 0.026, (s * 0.083, y, 0.125), "hazard" if (i + (s > 0)) % 2 else OXIDE, seg=16, bevel=0.003)
            box((0.03, 0.02, 0.02), (s * 0.15, y, 0.128), BRASS, bevel=0)


SHAFT = .66


def silo():
    """Nuclear missile silo: an iron shaft in a ring of stone, boilers and tanks that
    feed it, a gantry over it. The doors and the missile are parts of their own."""
    slab(2.3)
    with at((0, .12, .05)):
        prof = [(1.36, 0), (1.3, .2), (1.18, .24), (1.08, .62), (1.12, .66), (1.12, .74), (SHAFT + .06, .74), (SHAFT + .06, .7), (SHAFT, .7), (SHAFT, -.3)]
        lathe(prof[:4], (0, 0, 0), ASH, seg=40, smooth=30)
        lathe(prof[3:7], (0, 0, 0), IRON, seg=40, smooth=30)
        lathe(prof[6:], (0, 0, 0), BLACK, seg=40, smooth=30)
        cyl(SHAFT, .01, (0, 0, .02), "soot", seg=32, bevel=0)
        torus(SHAFT + .05, .02, (0, 0, .745), ORANGE, seg=40)
        for k in range(24):
            a = R(15 * k)
            ball(.018, (1.0 * math.cos(a), 1.0 * math.sin(a), .745), BLACK, 8)
        for k in range(8):
            with at(turn=45 * k + 22.5):
                with at((0, 1.12, 0)):
                    fin(.68, .3, .16, 0, .1, ORANGE if k % 2 else IRON)
                with at((0, 1.05, .72)):
                    spike(.2, .02)
            with at(turn=45 * k):
                with at((0, 1.13, .3), tilt=14):
                    if k == 0:
                        emblem(.13)
                    else:
                        slit(.24, .06)
        for k in range(6):                                                          # lamps down the shaft
            a = R(60 * k + 30)
            box((.05, .05, .1), (SHAFT * .97 * math.cos(a), SHAFT * .97 * math.sin(a), .5), "furnace", (0, 0, a), bevel=0)
        for s in (-1, 1):                                                           # rails for the doors
            for y in (-.5, .5):
                box((.95, .05, .04), (s * 1.0, y, .74), BLACK, bevel=.004)
            with at((s * 1.5, 0, 0)):
                taper(.2, 1.12, .72, (0, 0, 0), IRON, (.8, .96), bevel=.01)
                cyl(.05, .3, (-s * .02, -.3, .62), BRASS, (0, R(-90 * s), 0), seg=10, bevel=0); cyl(.05, .3, (-s * .02, .3, .62), BRASS, (0, R(-90 * s), 0), seg=10, bevel=0)
    with at((-1.15, -1.62, .05), -90):
        with at((0, .1, 0)):
            boiler(.2, 1.1, COPPER, 5)
    with at((1.42, -.98, .05)):
        for x, y in ((0, 0), (-.06, -.42)):
            with at((x, y, 0)):
                vat(.17, .62, "verdigris" if y else COPPER)
    pipe([(1.35, -.98, .85), (1.35, -.98, 1.0), (.9, -.7, 1.0), (.75, -.55, .8)], .035, BRASS, 8)
    pipe([(-.7, -1.6, .5), (-.7, -1.25, .5), (-.7, -.75, .45)], .045, COPPER, 8)
    with at((-1.42, -.98, .05)):
        smokestack(.11, 1.55)
    with at((.55, -1.5, .05)):                                                      # firing room, under the relay mast
        batter(.62, .5, .5, .06, BRICK, .05)
        with at((0, .22, .2), tilt=6):
            slit(.4, .08)
        with at((0, 0, .5)):
            cyl(.2, .05, (0, 0, 0), BLACK, seg=8, bevel=.006)
    with at((-1.35, 1.05, .05), 35):
        searchlight(20)
    with at((1.35, 1.05, .05), -35):
        searchlight(-20)


def silo_door():
    """The right half of the lid, closed: its edge is the middle of the shaft, which
    is at the origin."""
    n = 14
    arc = [((SHAFT + .13) * math.sin(math.pi * i / n), (SHAFT + .13) * math.cos(math.pi * i / n)) for i in range(n + 1)]
    prism([(x, y) for x, y in arc][::-1], .07, (0, 0, 0), IRON, bevel=.008)
    inner = [(x * .86 + .012, y * .86) for x, y in arc]
    prism(inner[::-1], .035, (0, 0, .07), OXIDE, bevel=.006)
    for y in (-.45, -.15, .15, .45):
        l = math.sqrt(max(0, (SHAFT + .06) ** 2 - y * y))
        box((l, .05, .05), (l / 2 + .01, y, .07), BLACK, bevel=.005)
        for i in range(3):
            ball(.014, (l * (.25 + .25 * i), y, .122), BRASS, 8)
    box((.035, 1.36, .1), (.02, 0, 0), ORANGE, bevel=.005)
    for i in range(7):                                                              # teeth that lock the halves
        box((.05, .07, .06), (-.005 if i % 2 else .03, -.54 + .18 * i, .06), BLACK, bevel=.004)


def nuke():
    """The missile, standing up from its nozzles at the origin."""
    r, h = .3, 2.0
    lathe([(r * .75, .1), (r, .16), (r, h * .62), (r * .96, h * .72), (r * .78, h * .84), (r * .45, h * .94), (r * .12, h * .99), (0, h)], (0, 0, 0), "marking", seg=28, smooth=40)
    for z, m, t in ((.18, BLACK, .05), (.62, ORANGE, .16), (1.08, BLACK, .04), (1.24, ORANGE, .06)):
        cyl(r * 1.015, t, (0, 0, z), m, seg=28, bevel=0)
    lathe([(r * .99, h * .71), (r * .8, h * .84), (r * .47, h * .94), (r * .14, h * .992), (0, h + .012)], (0, 0, .004), "hazard_red", seg=28, smooth=40)
    ball(.026, (0, 0, h + .01), BRASS, 10)
    for k in range(4):
        with at(turn=90 * k + 45):
            side([(r * .9, .04), (r * 1.95, -.06), (r * 1.95, .2), (r * .95, .66)], .035, (0, 0, 0), OXIDE, bevel=.004)
            box((.045, .02, .2), (0, r * 1.95, -.04), ORANGE, bevel=0)
        with at(turn=90 * k):
            rivets((-.12, r * .98, .5), (.12, r * .98, .5), 5, .01, BLACK)
    for x, y in ((.12, .12), (-.12, .12), (.12, -.12), (-.12, -.12)):
        lathe([(.045, .16), (.05, .08), (.085, -.04), (.075, -.04)], (x, y, 0), COPPER, seg=14)
    poly(star(.13), .012, (0, r * 1.0, .9), "hazard_red", bevel=0)


ARMS = {
    "silo": silo, "silo_door": silo_door, "nuke": nuke,
    "flame": flame, "flame_turret": flame_turret, "flakgun": flakgun, "flakgun_turret": flakgun_turret, "artillery": artillery, "artillery_turret": artillery_turret,
    "wall": wall, "wall_arm": wall_arm, "flak_boat": flak_boat, "flak_boat_turret": flak_boat_turret, "submarine": submarine, "missile_sub": missile_sub,
}
