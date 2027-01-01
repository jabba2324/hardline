"""What is worth holding on the map: the four buildings left over from before the war
that infantry captures, the objectives of a territory match, and the bomber of the
airfield with its bomb.

The buildings stand on seven tiles with their front to +Y, and belong to nobody: paint
that was bright once, patched sheet and concrete. Their storeys are as high as those
of the towns, for soldiers of 0.7.
"""
import random

import kit
from details import *
from mathutils import Matrix
from towns import door, pane, wall


def slab(marks=True):
    pad(2.3)
    rnd = random.Random(7)
    for _ in range(9):                                                   # where it was mended
        a, r = rnd.uniform(0, math.tau), rnd.uniform(.9, 2.0)
        box((rnd.uniform(.15, .4), rnd.uniform(.12, .35), .006), (r * math.cos(a), r * math.sin(a), .058), "soot" if rnd.random() < .4 else "dark", (0, 0, rnd.uniform(0, 3)), bevel=0)
    if marks:
        for k in range(6):
            a = R(60 * k)
            with at((2.06 * math.cos(a), 2.06 * math.sin(a), .05), 60 * k):
                box((.1, .1, .16), (0, 0, 0), "concrete", bevel=.02)
                box((.104, .104, .05), (0, 0, .07), "hazard", bevel=0)


def horn(r, mat="hull", turn=0.0, tilt=0.0, loc=(0, 0, 0)):
    """A loudspeaker that shouts to +Y."""
    with at(loc, turn, tilt):
        q = (R(-90), 0, 0)
        lathe([(r * .2, 0), (r * .24, r * .5), (r * .42, r * 1.0), (r * .8, r * 1.45), (r, r * 1.55), (r * 1.02, r * 1.5), (r * .82, r * 1.38), (r * .46, r * .9), (r * .3, r * .3), (r * .3, 0)], (0, 0, 0), mat, q, 20)
        cyl(r * .36, r * .42, (0, -r * .42, 0), "dark", q, seg=16, bevel=.006)
        ball(r * .2, (0, r * .95, 0), "dark", 10)


def stains(w, h, n, seed, mat="rust"):
    """Runs of rust down the wall being worked on."""
    rnd = random.Random(seed)
    for _ in range(n):
        l = rnd.uniform(.12, .4) * h
        box((rnd.uniform(.012, .03), .004, l), (rnd.uniform(-.46, .46) * w, .002, h - l - rnd.uniform(0, .2) * h), mat, bevel=0)


# --- propaganda centre -------------------------------------------------------------

def propaganda():
    slab()
    with at((0, -.35, .05)):
        box((2.5, 1.5, .92), (0, 0, 0), "plaster", bevel=.02)
        box((2.62, 1.62, .1), (0, 0, .9), "concrete", bevel=.015)
        for face, l in (("front", 2.5), ("back", 2.5), ("left", 1.5), ("right", 1.5)):
            with wall(2.5, 1.5, face):
                box((l + .02, .05, .16), (0, .0, 0), "concrete", bevel=.01)
                stains(l, .9, 7, face)
                n = round(l / .42)
                for i in range(n + 1):
                    box((.07, .1, .92), (-l / 2 + l * i / n, .02, 0), "concrete", bevel=.012)
                for i in range(n):
                    if face != "front" or i not in (2, 3):
                        pane(-l / 2 + l * (i + .5) / n, .36, .2, .34, "dark", i % 3 == 1)
        with wall(2.5, 1.5, "front"):
            box((.9, .3, .06), (0, .12, .78), "concrete", bevel=.01)
            for s in (-1, 1):
                door(s * .15, .27, .66, "hazard_red", "dark", .03)
                box((.05, .05, .78), (s * .4, .24, 0), "concrete", bevel=.01)
            for i in range(2):
                box((1.0 - .1 * i, .34 - .1 * i, .035), (0, .16, .035 * i - .01), "concrete", bevel=.006)
        # The screen on the roof, which is never switched off.
        with at((-.42, .42, 1.0)):
            for x in (-.62, 0, .62):
                beam((x, -.3, 0), (x, -.04, .95), .024, "dark", 6)
                beam((x, -.02, 0), (x, -.02, .3), .03, "dark", 6)
            box((1.56, .1, .92), (0, 0, .22), "dark", bevel=.012)
            box((1.44, .02, .8), (0, .052, .28), "glow_amber", bevel=0)
            stencil("STAND", .3, "soot", (0, .066, .86))
            stencil("FIRM", .3, "soot", (0, .066, .52))
            for i in range(9):
                box((1.44, .006, .008), (0, .07, .33 + .085 * i), "dark", bevel=0)
            for s in (-1, 1):
                box((.1, .16, .05), (s * .5, .1, .2), "metal", bevel=.004)
        for x, t in ((-.95, 0), (-.5, 1), (.1, 2)):
            with at((x, -.45, 1.0)):
                cooler()
        # The tower with its horns.
        with at((.82, -.12, 1.0)):
            prism(rect(.56, .56, .08), 1.25, (0, 0, 0), "plaster", [(x * .86, y * .86) for x, y in rect(.56, .56, .08)], bevel=.012)
            for z in (.42, .9):
                box((.6, .6, .035), (0, 0, z), "concrete", bevel=.006)
            box((.66, .66, .06), (0, 0, 1.25), "concrete", bevel=.01)
            for z, r, n, o in ((.66, .17, 4, 0), (1.1, .2, 4, 45)):
                for k in range(n):
                    horn(r, "hazard_red" if k % 2 else "hull", 90 * k + o, -6, tuple(.26 * v for v in (-math.sin(R(90 * k + o)), math.cos(R(90 * k + o)), 0))[:2] + (z,))
            railing([(-.3, -.3), (.3, -.3), (.3, .3), (-.3, .3), (-.3, -.3)], 1.31, .14, "metal")
            with at((0, 0, 1.31)):
                mast(.95)
        with wall(2.5, 1.5, "right", 0):
            with at((.42, 0, 0)):
                ladder(.95, cage=True)
    for s in (-1, 1):                                                      # banners beside the steps
        beam((s * 1.0, .95, .05), (s * 1.0, .95, 1.45), .018, "metal", 8)
        beam((s * 1.0 - .2, .95, 1.4), (s * 1.0 + .2, .95, 1.4), .01, "metal", 6)
        box((.36, .012, .82), (s * 1.0, .95, .56), "red_cloth", bevel=0)
        box((.37, .016, .07), (s * 1.0, .95, .66), "marking", bevel=0)
        poly([(0, .1), (.1, 0), (0, -.1), (-.1, 0)], .02, (s * 1.0, .95, 1.08), "marking", bevel=0)
    with at((-.1, 1.5, .05), 8):                                           # a loudspeaker van nobody came back for
        box((.34, .74, .2), (0, 0, .09), "paint", bevel=.03)
        box((.32, .46, .14), (0, -.12, .28), "paint", bevel=.03)
        box((.325, .3, .08), (0, -.1, .31), "pane", bevel=.01)
        for x in (-.15, .15):
            for y in (-.24, .24):
                cyl(.075, .06, (x - .03, y, .08), "rubber", (0, R(90), 0), seg=14, bevel=.005)
        horn(.085, "hull", 90, 0, (-.02, -.1, .5))
        horn(.085, "hull", -90, 0, (.02, -.1, .5))
    flood(1.55, .9)
    flood(-1.65, .75)


# --- scrap yard ----------------------------------------------------------------------

def heap(r, h, loc, seed, n=34):
    """Whatever was metal once."""
    rnd = random.Random(seed)
    with at(loc):
        kit.stone(seed, (r * .95, r * .95, h * .9), (0, 0, 0), "dark", 3)
        for _ in range(n * 3):
            a, k = rnd.uniform(0, math.tau), rnd.random() ** .6
            p = (r * k * math.cos(a), r * k * math.sin(a), h * math.sqrt(max(0, 1 - k * k)) * .92 + .01)
            rot = tuple(rnd.uniform(-1.2, 1.2) for _ in range(3))
            m = rnd.choice(("rust", "rust", "dark", "metal", "worn", "paint", "hazard", "hull", "camo"))
            what = rnd.random()
            if what < .45:
                box((rnd.uniform(.1, .34), rnd.uniform(.06, .22), rnd.uniform(.012, .05)), p, m, rot, bevel=.004)
            elif what < .7:
                beam(p, Vector(p) + Vector((rnd.uniform(-.3, .3), rnd.uniform(-.3, .3), rnd.uniform(.05, .3))), rnd.uniform(.01, .026), m, 6)
            elif what < .85:
                cyl(rnd.uniform(.05, .11), rnd.uniform(.04, .16), p, m, rot, seg=12, bevel=.004)
            else:
                torus(rnd.uniform(.06, .1), .026, p, "rubber", rot, 14)


def hulk(loc, turn, mat, seed, squash=1.0):
    """A car without glass, wheels or hope."""
    with at(loc, turn):
        box((.34, .76, .15 * squash), (0, 0, .04), mat, bevel=.03)
        box((.31, .38, .14 * squash), (0, -.05, .04 + .14 * squash), mat, bevel=.035)
        box((.315, .26, .075 * squash), (0, -.05, .07 + .14 * squash), "soot", bevel=.006)
        box((.26, .02, .05 * squash), (0, .38, .08 * squash), "dark", bevel=0)
        for x in (-.15, .15):
            for y in (-.25, .25):
                cyl(.06, .05, (x - .025, y, .06), "rust", (0, R(90), 0), seg=10, bevel=0)


def scrap_yard():
    slab(False)
    with at((-.85, -1.0, .05), 0):                                         # the shed
        box((1.5, .95, .8), (0, 0, 0), "corrugated", bevel=.008)
        for s in (-1, 1):
            box((1.6, .56, .025), (0, s * .24, .9), "rust", (R(-20 * s), 0, 0), bevel=0)
            with wall(1.5, .95, "left" if s < 0 else "right"):
                poly([(-.475, 0), (.475, 0), (0, .18)], .02, (0, 0, .8), "corrugated", bevel=0)
                stains(.9, .8, 6, s)
                pane(0, .34, .3, .2, "dark")
        with wall(1.5, .95, "front"):
            with at((-.3, 0, 0)):
                shutter(.66, .62, "corrugated", "dark", 9, "light")
            door(.45, .28, .68, "paint", "dark")
            box((1.0, .03, .16), (-.1, .04, .74), "hazard", bevel=.005)
            stencil("SCRAP", .13, "soot", (-.1, .058, .82))
            stains(1.4, .8, 9, 5)
    chimney(-1.5, -1.3, .06, 1.35)
    # The press.
    with at((.55, -1.15, .05)):
        box((1.0, .62, .14), (0, 0, 0), "concrete", bevel=.012)
        box((.94, .07, .42), (0, .25, .14), "hazard", bevel=.01)
        box((.94, .07, .42), (0, -.25, .14), "hazard", bevel=.01)
        for x in (-.4, .4):
            for y in (-.25, .25):
                box((.11, .11, 1.0), (x, y, .14), "dark", bevel=.012)
        box((.96, .64, .17), (0, 0, 1.06), "hazard", bevel=.015)
        box((.66, .4, .12), (0, 0, .62), "metal", bevel=.01)
        for x in (-.18, .18):
            cyl(.065, .36, (x, 0, .74), "chrome", seg=16, bevel=0)
            cyl(.1, .22, (x, 0, 1.2), "dark", seg=16)
        for i in range(8):
            box((.06, .004, .2), (-.42 + .12 * i, .287, .26), "soot", (0, R(28), 0), bevel=0)
        box((.44, .34, .2), (0, 0, .16), "rust", bevel=.03)
        pipe([(-.18, 0, 1.4), (-.18, -.25, 1.5), (-.7, -.25, 1.5), (-.7, -.25, .1)], .022, "dark")
        box((.22, .3, .34), (-.72, -.22, 0), "paint", bevel=.012)
    for i, (x, y, z) in enumerate(((1.32, -.8, 0), (1.32, -.5, 0), (1.34, -.64, .2), (1.6, -.62, 0))):      # what comes out of it
        box((.26, .24, .19), (x, y, .05 + z), ("rust", "paint", "worn", "hull")[i], (0, 0, .2 * i), bevel=.02)
    # Crane with its magnet.
    with at((.1, .28, .05)):
        box((.62, .62, .1), (0, 0, 0), "concrete", bevel=.01)
        lattice((0, 0, .1), (0, 0, 1.9), .26, "hazard", 9, .014)
        cyl(.2, .08, (0, 0, 1.9), "dark", seg=20)
        with at((0, 0, 1.98), -62):
            box((.3, .36, .3), (.0, -.02, 0), "hazard", bevel=.02)
            box((.26, .02, .16), (0, .165, .08), "pane", bevel=0)
            lattice((0, .1, .2), (0, 1.55, .62), .16, "hazard", 10, .011)
            lattice((0, -.1, .2), (0, -.62, .24), .16, "hazard", 4, .011)
            box((.3, .24, .22), (0, -.6, .1), "concrete", bevel=.012)
            beam((0, 0, .3), (0, 0, .85), .018, "dark", 6)
            for y, z in ((1.5, .62), (-.6, .3)):
                beam((0, 0, .85), (0, y, z), .006, "dark", 4)
            beam((0, 1.5, .6), (0, 1.5, -.72), .006, "dark", 4)
            cyl(.2, .09, (0, 1.5, -.84), "dark", seg=20)
            cyl(.14, .05, (0, 1.5, -.76), "hazard_red", seg=16)
            for i in range(5):
                box((.2, .1, .02), (.03 * math.cos(2.4 * i), 1.5 + .05 * math.sin(2.4 * i), -.9 - .022 * i), ("rust", "metal", "worn")[i % 3], (.3 * i, .5 - .2 * i, i), bevel=.003)
    heap(.72, .62, (1.3, .68, .05), 3, 46)
    heap(.6, .46, (-1.45, .15, .05), 8, 38)
    heap(.36, .26, (-.3, 1.72, .05), 11, 18)
    for i, (m, q) in enumerate((("paint", 1), ("hazard_red", .8), ("hull", .6))):                                 # cars on cars
        hulk((-.95, 1.2, .05 + .25 * i), 74 + 9 * i, m, i, q)
    hulk((-.55, .55, .05), 20, "camo", 9)
    container((1.72, -.1, .05), "rust", R(6))
    for k in range(6):                                                     # a fence of sheets round the back
        a = R(200 + 28 * k)
        with at((2.08 * math.cos(a), 2.08 * math.sin(a), .05), 200 + 28 * k - 90):
            if k not in (2,):
                box((.94, .025, .42 + .05 * (k % 3)), (0, 0, 0), ("corrugated", "rust", "worn")[k % 3], (R(2), 0, 0), bevel=0)
                for x in (-.45, .45):
                    beam((x, -.03, 0), (x, -.03, .55), .016, "dark", 6)
    flood(-1.75, .85); flood(.75, 1.85)


# --- communications centre --------------------------------------------------------------

def comms():
    slab()
    with at((-.55, -.5, .05)):                                             # the big dish on its drum
        cyl(1.05, .62, (0, 0, 0), "plaster", seg=40, bevel=.02)
        cyl(1.1, .07, (0, 0, .6), "concrete", seg=40, bevel=.01)
        cyl(1.07, .12, (0, 0, 0), "concrete", seg=40, bevel=.01)
        for k in range(16):
            a = 360 / 16 * k
            with at((-1.05 * math.sin(R(a)), 1.05 * math.cos(R(a)), 0), a):
                box((.06, .05, .6), (.2, 0, 0), "concrete", bevel=.008)
                if k % 2:
                    pane(0, .24, .2, .2, "dark", k % 4 == 1)
        railing([(1.05 * math.cos(R(18 * k)), 1.05 * math.sin(R(18 * k))) for k in range(21)], .67, .14, "metal")
        cyl(.42, .34, (0, 0, .67), "dark", seg=28)
        cyl(.46, .05, (0, 0, .99), "metal", seg=28)
        for s in (-1, 1):
            poly([(-.3, 0), (.3, 0), (.1, .62), (-.1, .62)], .09, (s * .33, 0, 1.03), "hull", (0, 0, R(90)), bevel=.012)
            cyl(.1, .14, (s * .33 - .07, 0, 1.58), "dark", (0, R(90), 0), seg=18)
        with at((0, .02, 1.6), -24, -38):                                 # its bowl, looking up and a little aside
            r = 1.18
            prof = [(.05, .02), (.35, .05), (.65, .14), (.92, .29), (r, .48), (r, .52), (.9, .33), (.62, .18), (.33, .09), (0, .07)]
            lathe([(0, .0)] + prof, (0, 0, .1), "hull", seg=48)
            for k in range(12):
                a = R(30 * k)
                pts = [Vector((q * math.cos(a), q * math.sin(a), z + .075)) for q, z in ((.1, .0), (.35, .03), (.65, .12), (.92, .27), (r, .45))]
                for p, q in zip(pts, pts[1:]):
                    beam(p, q, .014, "dark", 4)
            torus(.66, .016, (0, 0, .21), "dark", seg=32)
            cyl(.24, .22, (0, 0, -.1), "dark", seg=20)
            for k in range(3):
                a = R(120 * k + 30)
                beam((1.0 * math.cos(a), 1.0 * math.sin(a), .46), (0, 0, 1.18), .013, "metal", 6)
            cyl(.085, .2, (0, 0, 1.1), "hazard_red", seg=16)
            cyl(.13, .03, (0, 0, 1.08), "dark", seg=16)
        for s in (-1, 1):
            box((.1, .36, .16), (s * .2, -.34, 1.3), "concrete", (R(-20), 0, 0), bevel=.012)
    with at((1.05, .55, .05), -18):                                        # where the operators sit
        box((1.1, .9, .78), (0, 0, 0), "plaster", bevel=.015)
        box((1.2, 1.0, .07), (0, 0, .76), "concrete", bevel=.01)
        with wall(1.1, .9, "front"):
            door(-.3, .28, .68, "paint", "dark")
            windows((.5, .22), (.22, .012, .36), n=4)
            box((.5, .2, .03), (-.3, .1, .72), "dark", bevel=.004)
            stains(1, .76, 5, 2)
        for face in ("left", "right"):
            with wall(1.1, .9, face):
                windows((.62, .22), (0, .012, .36), n=5)
                stains(.8, .76, 5, face)
        with wall(1.1, .9, "back"):
            with at((.2, 0, .2)):
                louvre(.4, .3)
        for x, y, r in ((-.3, .2, .2), (.28, -.15, .15)):
            with at((x, y, .83), 30 * x):
                aerial(r, "hull")
        with at((.35, .28, .83)):
            cooler()
    with at((1.05, -1.2, .05)):                                            # the tower
        box((.62, .62, .12), (0, 0, 0), "concrete", bevel=.01)
        lattice((0, 0, .1), (0, 0, 2.5), .34, "hazard_red", 6, .018)
        lattice((0, 0, 1.2), (0, 0, 2.5), .33, "marking", 3, .019)
        box((.46, .46, .03), (0, 0, 2.5), "tread", bevel=0)
        railing([(-.22, -.22), (.22, -.22), (.22, .22), (-.22, .22), (-.22, -.22)], 2.53, .12, "metal")
        for k, z in ((0, 2.2), (1, 1.85), (2, 2.3), (3, 1.6)):
            with at((0, 0, z), 90 * k + 20):
                cyl(.13, .07, (0, .2, 0), "hull", (R(-90), 0, 0), seg=18)
                cyl(.11, .02, (0, .265, 0), "dark", (R(-90), 0, 0), seg=18, bevel=0)
        with at((0, 0, 2.53)):
            mast(.85)
    pipe([(1.05, -.9, .1), (1.05, -.5, .1), (.4, -.45, .1)], .04, "dark")
    pipe([(.7, .3, .09), (.35, .1, .09)], .04, "dark")
    for x, y in ((-1.3, 1.05), (-1.02, 1.1)):
        box((.24, .34, .36), (x, y, .05), "paint", (0, 0, .1), bevel=.012)
        with at((x, y + .17, .14), 6):
            louvre(.16, .18, 5)
    with at((-.35, 1.45, .05), 62):
        hulk((0, 0, 0), 0, "hull", 1)
    flood(1.9, .1); flood(-.1, 1.0)


# --- airfield ------------------------------------------------------------------------------

def airfield():
    slab(False)
    # The apron before the hangar, where the bomber stands; see `airfield_bomber` in posts.rs.
    box((2.9, 2.0, .012), (0, .62, .052), "apron", bevel=0)
    for s in (-1, 1):
        box((.04, 1.9, .004), (s * 1.38, .62, .064), "hazard", bevel=0)
    for i in range(6):
        box((.06, .2, .004), (0, -.2 + .34 * i, .064), "marking", bevel=0)
    for s in (-1, 1):
        for i in range(5):
            ball(.022, (s * 1.46, -.25 + .45 * i, .07), "light" if i % 2 else "glow_blue", 8)
    with at((-.1, -1.12, .05)):                                            # hangar with a round roof
        w, d, n = 2.9, 1.15, 14
        arch = [(w / 2 * math.cos(math.pi * k / n), .42 + .8 * math.sin(math.pi * k / n)) for k in range(n + 1)]
        outline = [(w / 2, 0)] + arch + [(-w / 2, 0)]
        inner = [(x * .95, z * .96) for x, z in outline]
        poly(outline, d * .96, (0, -.03, 0), "corrugated", bevel=0)
        for y in (-d / 2, -.19, .19, d / 2 - .03):
            for (x0, z0), (x1, z1) in zip(arch, arch[1:]):
                beam((x0 * 1.005, y, z0 * 1.005), (x1 * 1.005, y, z1 * 1.005), .03, "hull" if y > .3 else "rust", 6)
            for s in (-1, 1):
                box((.06, .06, .44), (s * w / 2, y, 0), "hull" if y > .3 else "rust", bevel=0)
        with at((0, d / 2 - .03, 0)):
            box((2.3, .03, .92), (0, 0, 0), "soot", bevel=0)
            for i, x in enumerate((-1.02, -.68, .68, 1.02)):               # doors, pushed aside
                box((.36, .035, .9), (x, .025 + .03 * (i % 2), 0), "paint", bevel=.004)
                for k in range(4):
                    box((.34, .012, .018), (x, .047 + .03 * (i % 2), .12 + .22 * k), "dark", bevel=0)
            for x in (-.3, 0, .3):
                box((.16, .02, .03), (x, .02, .72), "light", bevel=0)
            box((2.5, .07, .07), (0, .03, .9), "dark", bevel=.005)
            stencil("7", .28, "marking", (0, .005, 1.03))
        for s in (-1, 1):
            cyl(.11, .1, (s * .7, .1, 1.05), "metal", seg=14)
    with at((1.72, -.35, .05), 8):                                         # the tower
        prism(rect(.5, .5, .1), 1.5, (0, 0, 0), "plaster", [(x * .84, y * .84) for x, y in rect(.5, .5, .1)], bevel=.012)
        for z in (.5, 1.0):
            box((.52, .52, .03), (0, 0, z), "concrete", bevel=.005)
        with at((0, .25, 0)):
            door(0, .26, .66, "hazard_red", "dark")
        cyl(.44, .06, (0, 0, 1.5), "concrete", seg=8, bevel=.01)
        cyl(.33, .3, (0, 0, 1.56), "pane", r2=.4, seg=8, bevel=0)
        for k in range(8):
            a = R(45 * k)
            beam((.335 * math.cos(a), .335 * math.sin(a), 1.56), (.405 * math.cos(a), .405 * math.sin(a), 1.86), .014, "hull", 4)
        cyl(.47, .07, (0, 0, 1.86), "hazard", seg=8, bevel=.01)
        railing([(.43 * math.cos(R(45 * k)), .43 * math.sin(R(45 * k))) for k in range(9)], 1.56, .1, "metal")
        with at((.1, 0, 1.93)):
            mast(.55)
        cyl(.1, .08, (-.14, .05, 1.93), "dark", seg=12)
        box((.42, .05, .07), (-.14, .05, 2.02), "hull", (0, 0, .5), bevel=.006)                                     # radar
    with at((-1.82, .05, .05)):                                            # fuel
        for y in (-.32, .1):
            cyl(.17, .5, (-.02, y, .2), "hull", (0, 0, 0), seg=20)
            dome(.17, .07, (-.02, y, .7), "hull", 20)
            torus(.175, .01, (-.02, y, .5), "hazard_red", seg=20)
        box((.44, .9, .2), (0, -.1, 0), "concrete", bevel=.01)
        pipe([(.12, .1, .3), (.25, .1, .3), (.25, .6, .3), (.25, .6, .06)], .022, "metal")
    beam((-1.62, 1.02, .05), (-1.62, 1.02, .95), .014, "metal", 6)          # windsock
    with at((-1.62, 1.02, .9), 35):
        lathe([(.07, 0), (.06, .16), (.045, .3), (.03, .44), (.0, .44)], (0, .02, 0), "hazard", (R(-84), 0, 0), 12)
    with at((1.72, .72, .05), 12):                                         # the tug, and what it pulls
        box((.24, .4, .14), (0, 0, .06), "hazard", bevel=.02)
        box((.2, .12, .12), (0, -.1, .2), "dark", bevel=.012)
        for x in (-.11, .11):
            for y in (-.13, .13):
                cyl(.06, .05, (x - .025, y, .06), "rubber", (0, R(90), 0), seg=12, bevel=.004)
        box((.2, .4, .04), (0, -.5, .08), "dark", bevel=.005)
        with at((0, -.5, .17), 90):
            emp_shape(.07)
    flood(-1.3, 1.75); flood(1.3, 1.75)


# --- what flies from it --------------------------------------------------------------------

def stealth():
    """A black wing without a tail, with a saw-toothed edge behind."""
    half = [(0, .78), (.5, .36), (1.32, -.34), (1.34, -.46), (1.12, -.5), (.84, -.3), (.56, -.52), (.3, -.34), (0, -.56)]
    edge = half + [(-x, y) for x, y in half[::-1] if x]
    rim = [(x * .97, y * .95) for x, y in edge]
    prism(edge[::-1], .03, (0, 0, -.012), "graphite", rim[::-1], bevel=0)
    prism([(x, y) for x, y in rim[::-1]], .035, (0, 0, -.045), "graphite", edge[::-1], bevel=0)
    facet([(.74, [(.02, -.02), (.05, .01), (.02, .03)]), (.42, [(.14, -.085), (.24, .01), (.1, .12)]), (.05, [(.2, -.1), (.34, .01), (.13, .15)]), (-.3, [(.14, -.07), (.26, .01), (.1, .1)]), (-.52, [(.03, -.02), (.08, .01), (.03, .03)])], "graphite", .006)
    facet([(.56, [(.03, .07), (.02, .085)]), (.44, [(.085, .09), (.05, .135)]), (.26, [(.1, .12), (.055, .155)]), (.16, [(.06, .135), (.03, .15)])], "glass_na", 0)
    for s in (-1, 1):
        facet([(.2, [(.0, .03), (.075, .03), (.05, .09)]), (-.05, [(.0, .03), (.09, .03), (.06, .1)]), (-.32, [(.0, .02), (.07, .02), (.04, .05)])], "graphite", .004, (s * .46, 0, 0))
        box((.1, .014, .035), (s * .46, .2, .042), "soot", (R(-15), 0, 0), bevel=0)
        prism(rect(.1, .1), .008, (s * .46, -.33, .03), "glow_violet", bevel=0)
        for a, b in (((.2, .55), (1.25, -.3)), ((.62, -.42), (.84, -.26)), ((.84, -.26), (1.08, -.44))):           # seams
            beam((s * a[0], a[1], .02), (s * b[0], b[1], .018), .003, "dark", 4)
        prism([(s * a, b) for a, b in ((.9, -.34), (1.1, -.47), (1.28, -.44), (1.24, -.32))][::-s], .008, (0, 0, .015), "dark", bevel=0)
        ball(.014, (s * 1.3, -.38, .0), "beacon_ok" if s > 0 else "beacon", 6)
    box((.2, .46, .01), (0, .02, -.108), "soot", bevel=0)
    stencil("7", .13, "marking", (0, -.24, .12), (0, 0, 0), 180)


def emp_shape(r):
    """About its middle, nose to +Y."""
    lathe([(0, -2.1 * r), (.5 * r, -2.0 * r), (.9 * r, -1.2 * r), (r, -.4 * r), (r, .7 * r), (.7 * r, 1.5 * r), (.25 * r, 1.95 * r), (0, 2.0 * r)], (0, 0, 0), "graphite", (R(-90), 0, 0), 24)
    for y in (-.7, -.2, .3, .8):
        torus(1.02 * r, .13 * r, (0, y * r, 0), "glow_blue" if y in (-.2, .3) else "copper", (R(90), 0, 0), 24)
    for k in range(4):
        with at((0, 0, 0), 0, 0, 90 * k + 45):
            side([(-2.5 * r, .2 * r), (-1.4 * r, .2 * r), (-1.7 * r, 1.3 * r), (-2.5 * r, 1.3 * r)], .08 * r, (0, 0, 0), "hazard", bevel=0)


def emp_bomb():
    emp_shape(.11)


# --- objectives ------------------------------------------------------------------------------

def objective():
    """One tile that anybody can drive over: a plate in the ground, and lamps at three corners."""
    cyl(.93, .3, (0, 0, -.25), "concrete", (0, 0, R(30)), seg=6, bevel=.02)
    cyl(.8, .012, (0, 0, .05), "tread", (0, 0, R(30)), seg=6, bevel=0)
    torus(.5, .016, (0, 0, .06), "light", seg=36)
    torus(.24, .012, (0, 0, .06), "light", seg=28)
    for k in range(6):
        a = R(60 * k)
        with at((0, 0, .058), 60 * k):
            box((.05, .18, .008), (0, .66, 0), "hazard", bevel=0)
    for k in range(3):
        a = 120 * k + 30
        with at((-.84 * math.sin(R(a)), .84 * math.cos(R(a)), .04), a):
            prism(rect(.17, .17, .03), .34, (0, 0, 0), "concrete", [(x * .7, y * .7) for x, y in rect(.17, .17, .03)], bevel=.01)
            box((.126, .126, .05), (0, 0, .24), "hazard", bevel=0)
            cyl(.05, .09, (0, 0, .34), "light", seg=10, bevel=.006)
            cyl(.06, .02, (0, 0, .43), "dark", seg=10, bevel=.004)


MODELS = {
    "propaganda": propaganda, "scrap_yard": scrap_yard, "comms": comms, "airfield": airfield, "objective": objective, "stealth": stealth, "emp_bomb": emp_bomb,
}
