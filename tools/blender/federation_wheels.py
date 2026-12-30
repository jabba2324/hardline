"""StarFederation vehicles besides the MCV: riveted trucks and tanks with funnels, a
tracked box that lays mines, and a motorbike nobody comes back on. The parts are
federation.py's, which takes these into its set.

Turrets are placed by `attachments` in units.rs and `PARTS` in make_icons.py; how far
their muzzles are out is in tech.ron.
"""
from federation import *
from details import scaled

EMBER = "furnace"


def seam(size, loc, turn, mat=OXIDE, n=5, tilt=0):
    """A riveted plate on a wall."""
    w, h = size
    with at(loc, turn, tilt=tilt):
        box((w, .022, h), (0, 0, 0), mat, bevel=0.005)
        for z in (.022, h - .022):
            rivets((-w / 2 + .025, .013, z), (w / 2 - .025, .013, z), n, 0.007, BLACK)


def gun(y0, y1, r, z=0.0, x=0.0, mat=IRON, bands=2, brake=True):
    """A barrel to the front with iron hoops and a slotted brake."""
    cyl(r, y1 - y0, (x, y0, z), mat, FWD, seg=14, bevel=0)
    for k in range(bands):
        cyl(r * 1.25, r * .8, (x, y0 + (y1 - y0) * (.12 + .5 * k / max(1, bands - 1)), z), BLACK, FWD, seg=14, bevel=0.002)
    if brake:
        cyl(r * 1.55, r * 3.2, (x, y1 - r * 3.2, z), BLACK, FWD, seg=8, bevel=0.004)
        for k in (.9, 2.1):
            box((r * 3.2, r * .4, r * 1.3), (x, y1 - r * k, z - r * .65), "soot", bevel=0)


# --- light ------------------------------------------------------------------------

def gatling_tank():
    """Short tank with a boiler behind and a plough in front."""
    side([(-.6, .13), (-.64, .3), (-.56, .37), (.34, .37), (.54, .28), (.58, .2), (.52, .12)], .4, (0, 0, 0), OXIDE, bevel=0.01)
    track(.19, -.46, .44, .34, .15, .29, 5, BLACK, IRON)
    for s in (-1, 1):
        side([(-.64, .335), (.5, .335), (.68, .27), (.7, .29), (.52, .36), (-.64, .36)], .18, (s * .29, 0, 0), IRON, bevel=0.005)
        for i in range(3):
            seam((.27, .15), (s * .372, -.33 + .29 * i, .18), -90 * s, ORANGE if i == 1 else OXIDE, 5)
        with at((s * .15, .56, .27)):
            lantern(.032)
        with at((s * .15, -.5, .36)):
            funnel(.03, .24)
        box((.04, .02, .035), (s * .27, -.655, .32), "beacon", bevel=0)
        ammo_box(s * .29, -.42, .36, .16, 90, WOOD, BLACK)
    with at((0, -.62, .3)):
        vessel(.1, .28, COPPER, 3)
    with at((0, .43, .34), tilt=-24):
        box((.3, .16, .02), (0, 0, 0), IRON, bevel=0.005); rivets((-.12, .06, .02), (.12, .06, .02), 6, .007, BLACK)
        poly(star(.055), .006, (0, -.01, .023), "marking", (R(-90), 0, 0), bevel=0)
    for s in (-1, 1):                                                                                                  # plough
        prism([(s * a, b) for a, b in ((0, .74), (.32, .58), (.32, .55), (0, .7))][::s], .16, (0, 0, .05), IRON, bevel=0.005)
        beam((s * .16, .5, .15), (s * .16, .65, .13), .018, BLACK, 6)
        for k in range(3):
            with at((s * (.06 + .1 * k), .725 - .05 * k, .2)):
                spike(.07, .01)


def gatling_tank_turret():
    """Drum with a rotary gun on either side; muzzles 0.75 forward at z = 0.1."""
    plan = octagon(.17)
    prism(plan, .19, (0, 0, 0), OXIDE, octagon(.14), bevel=0.008)
    prism(octagon(.18), .02, (0, 0, 0), BLACK, bevel=0)
    prism(octagon(.09), .035, (0, -.03, .19), IRON, bevel=0.004)
    for k in range(8):
        with at((0, 0, 0), 45 * k + 22.5):
            rivets((-.04, .16, .03), (.04, .16, .03), 3, .006, BLACK)
    with at((0, .16, .08)):
        vision(.12)
    for s in (-1, 1):
        x = s * .19
        box((.08, .1, .1), (s * .15, .02, .05), IRON, bevel=0.007)
        cyl(.058, .2, (x, -.06, .1), IRON, FWD, seg=14, bevel=0.006)
        for k in range(6):
            a = R(60 * k)
            cyl(.0115, .58, (x + .031 * math.cos(a), .14, .1 + .031 * math.sin(a)), IRON, FWD, seg=6, bevel=0)
        for y in (.22, .42, .64):
            cyl(.047, .02, (x, y, .1), BLACK, FWD, seg=12, bevel=0.002)
        cyl(.07, .05, (x, -.02, .1), ORANGE, FWD, seg=14, bevel=0.003)
        cyl(.075, .09, (x, -.04, .15), WOOD, seg=14, bevel=0.004)               # ammunition drums
        cyl(.077, .015, (x, -.04, .2), BLACK, seg=14, bevel=0)
    with at((0, .08, .235)):
        lantern(.026)


def flak_truck():
    """Six-wheeled lorry: a long bonnet, a slab cab, and benches behind stakes and plates."""
    side([(-.84, .2), (.8, .2), (.84, .26), (-.84, .27)], .3, (0, 0, 0), BLACK, bevel=0.006)
    for s in (-1, 1):
        for y in (-.62, -.3, .58):
            tyre(s * .275, y, .165, .12, IRON)
        side([(.36, .28), (.44, .375), (.72, .375), (.81, .27), (.78, .26), (.7, .345), (.46, .345), (.39, .26)], .13, (s * .275, 0, 0), ORANGE, bevel=0.004)
        with at((s * .14, .835, .3)):
            lantern(.034)
        with at((s * .148, .6, .29), -90 * s):
            grille(.24, .1, 6)
        box((.09, .16, .025), (s * .27, .28, .2), IRON, bevel=0.004)                                                    # step
        with at((s * .232, .28, .5), -90 * s):
            box((.15, .02, .09), (0, 0, 0), IRON, bevel=0.004); box((.12, .024, .06), (0, 0, .015), GLASS, bevel=0)
        with at((s * .2, .12, .42)):
            funnel(.026, .34)
        # the bed: plated sides with stakes
        box((.03, .84, .13), (s * .275, -.39, .33), OXIDE, bevel=0.005)
        for i in range(4):
            seam((.19, .12), (s * .292, -.71 + .215 * i, .335), -90 * s, IRON if i % 2 else OXIDE, 4)
        for i in range(5):
            box((.026, .03, .26), (s * .275, -.8 + .205 * i, .33), BLACK, bevel=0.003)
        box((.02, .84, .035), (s * .275, -.39, .52), WOOD, bevel=0.004)
        box((.09, .78, .02), (s * .2, -.4, .4), WOOD, bevel=0.004)                                                      # benches
        for y in (-.68, -.12):
            box((.07, .03, .08), (s * .2, y, .33), BLACK, bevel=0)
        box((.04, .02, .035), (s * .24, -.845, .24), "beacon", bevel=0)
    box((.56, .86, .03), (0, -.39, .3), WOOD, bevel=0.005)
    side([(.38, .24), (.8, .24), (.82, .3), (.79, .4), (.4, .46), (.36, .46)], .28, (0, 0, 0), OXIDE, bevel=0.012)        # bonnet
    side([(.08, .3), (.42, .3), (.42, .47), (.36, .64), (.08, .65)], .45, (0, 0, 0), OXIDE, bevel=0.01)                   # cab
    side([(.05, .64), (.42, .625), (.42, .65), (.05, .675)], .5, (0, 0, 0), IRON, bevel=0.005)
    with at((0, .395, .505), tilt=19):
        box((.4, .016, .1), (0, 0, 0), IRON, bevel=0.004)
        for x in (-.1, .1):
            box((.17, .022, .07), (x, 0, .015), GLASS, bevel=0)
    with at((0, .83, .27)):
        grille(.2, .13, 5)
    box((.56, .04, .05), (0, .87, .2), BLACK, bevel=0.006)
    poly(star(.06), .006, (0, .6, .444), "marking", (R(-81), 0, 0), bevel=0)
    for x in (-.12, 0, .12):
        with at((x, .24, .665)):
            spike(.07, .01)


def flak_truck_turret():
    """Twin flak gun on a post, above the heads of those on the bed; it looks up a
    little. Muzzles 0.5 forward at z = 0.3."""
    beam((0, 0, -.2), (0, 0, .13), .045, BLACK, 10)
    for k in range(3):
        a = R(120 * k + 90)
        beam((.15 * math.cos(a), .15 * math.sin(a), -.19), (0, 0, -.02), .016, BLACK, 6)
    cyl(.09, .03, (0, 0, .1), IRON, seg=14, bevel=0.004)
    for s in (-1, 1):
        side([(-.07, .12), (.05, .12), (.03, .28), (-.04, .28)], .025, (s * .08, 0, 0), OXIDE, bevel=0.004)
        prism([(s * a, b) for a, b in ((.03, .13), (.2, .06), (.21, .08), (.035, .155))][::s], .2, (0, 0, .13), IRON, bevel=0.005)
        with at((s * .12, .105, .13), -22 * s):
            rivets((-.05, .02, .025), (.05, .02, .025), 4, .007, BLACK); rivets((-.05, .02, .175), (.05, .02, .175), 4, .007, BLACK); box((.1, .014, .035), (0, .012, .08), ORANGE, bevel=0)
    with at((0, 0, .22), tilt=11):
        box((.13, .2, .1), (0, -.04, -.05), IRON, bevel=0.008)
        for s in (-1, 1):
            cyl(.022, .14, (s * .042, .06, 0), BLACK, FWD, seg=10, bevel=0.002)
            cyl(.013, .34, (s * .042, .16, 0), IRON, FWD, seg=8, bevel=0)
            lathe([(.014, 0), (.026, .035), (.026, .05), (.018, .05)], (s * .042, .46, 0), BLACK, FWD, 10)
            box((.04, .07, .08), (s * .042, -.03, .05), BRASS, bevel=0.004)
        torus(.04, .004, (0, .1, .09), BRASS, (R(90), 0, 0), 14)
    box((.09, .09, .02), (0, -.17, .1), WOOD, bevel=0.004); beam((0, -.17, .1), (0, -.04, .08), .014, BLACK, 6)            # seat


def landmine():
    """A pot of iron with horns, mostly in the ground."""
    lathe([(0, .075), (.05, .07), (.1, .05), (.13, .02), (.135, -.03), (0, -.03)], (0, 0, 0), IRON, seg=20, smooth=30)
    torus(.108, .01, (0, 0, .042), BLACK, seg=20)
    cyl(.035, .016, (0, 0, .07), EMBER, seg=12, bevel=0)
    for k in range(5):
        a = R(72 * k)
        beam((.08 * math.cos(a), .08 * math.sin(a), .055), (.1 * math.cos(a), .1 * math.sin(a), .098), .008, BRASS, 6)
        ball(.0115, (.1 * math.cos(a), .1 * math.sin(a), .1), ORANGE, 8)


def mine_drone():
    """Tracked box without a crew: mines stacked on a slide that reaches out behind,
    a bundle of charges on an arm in front."""
    side([(-.44, .13), (-.46, .27), (.34, .27), (.46, .21), (.44, .12)], .28, (0, 0, 0), OXIDE, bevel=0.008)
    track(.13, -.32, .32, .24, .11, .2, 4, BLACK, IRON, 0.05)
    for s in (-1, 1):
        side([(-.44, .235), (.4, .235), (.48, .2), (.49, .215), (.41, .255), (-.44, .255)], .13, (s * .2, 0, 0), IRON, bevel=0.004)
        seam((.6, .09), (s * .262, -.02, .135), -90 * s, ORANGE, 9)
        side([(-.62, .1), (-.58, .1), (-.02, .4), (-.06, .4)], .018, (s * .135, 0, 0), BLACK, bevel=0.002)               # slide
        beam((s * .135, -.1, .26), (s * .135, -.12, .35), .012, BLACK, 6)
        with at((s * .1, .455, .2)):
            lantern(.024)
        box((.03, .016, .03), (s * .16, -.47, .2), "beacon", bevel=0)
    side([(-.6, .105), (-.57, .105), (-.03, .395), (-.06, .395)], .27, (0, 0, -.012), IRON, bevel=0)
    for k in range(3):
        y = -.13 - .19 * k
        with at((0, y, .35 - .54 * (.13 + .19 * k - .06) + .01), tilt=28):
            with scaled(.72):
                landmine()
    for k in range(2):
        with at((0, .02, .29 + .0 * k)):
            box((.24, .16, .02), (0, 0, 0), IRON, bevel=0.003)
    with at((-.07, .16, .27)):                                                                                       # periscope
        cyl(.022, .19, (0, 0, 0), BLACK, seg=10, bevel=0.002); box((.06, .06, .05), (0, .01, .18), IRON, bevel=0.005); cyl(.018, .01, (0, .042, .205), AMBER, FWD, seg=10, bevel=0)
    beam((.07, .18, .27), (.07, .32, .42), .02, BLACK, 8); beam((.07, .32, .42), (.02, .52, .32), .016, BLACK, 8); ball(.026, (.07, .32, .42), BRASS, 10)
    with at((.0, .53, .24)):                                                                                         # dynamite
        for i in range(-1, 2):
            for j in (0, 1):
                cyl(.022, .15, (i * .042, 0, j * .042), "hazard_red", FWD, seg=10, bevel=0.002)
        for y in (.03, .11):
            box((.14, .018, .1), (0, y, -.028), BLACK, bevel=0)
        ball(.018, (0, .06, .08), EMBER, 8)
    with at((0, -.36, .25)):
        funnel(.02, .13)
    for s in (-1, 1):                                                                                                # what finds mines
        beam((s * .1, .43, .16), (s * .15, .62, .07), .009, BLACK, 5); torus(.05, .009, (s * .15, .65, .055), BRASS, seg=14)


# --- tanks ------------------------------------------------------------------------

def heavy_tank():
    """High-tracked breakthrough tank, broader than a road, with four exhausts."""
    side([(-.9, .13), (-.94, .34), (-.84, .45), (.38, .45), (.66, .37), (.88, .24), (.8, .13)], .56, (0, 0, 0), OXIDE, bevel=0.012)
    track(.26, -.68, .68, .45, .24, .41, 7, BLACK, IRON)
    for s in (-1, 1):
        side([(-.92, .445), (.8, .445), (1.0, .37), (1.03, .39), (.82, .475), (-.92, .475)], .27, (s * .415, 0, 0), IRON, bevel=0.005)
        for i in range(5):
            y = -.64 + .32 * i
            with at((s * .54, y, .2), -90 * s):
                box((.305, .028, .25), (0, 0, 0), (OXIDE, IRON, ORANGE, IRON, OXIDE)[i], bevel=0.006)
                for z in (.028, .222):
                    rivets((-.13, .016, z), (.13, .016, z), 6, .008, BLACK)
                if i in (1, 3):
                    with at((0, .012, .06)):
                        port(.06, .13)
        for y in (-.55, -.74):
            with at((s * .17, y, .43)):
                funnel(.036, .28)
        with at((s * .22, .85, .36)):
            lantern(.04)
        cyl(.06, .34, (s * .22, -.96, .4), IRON, FWD, seg=12, bevel=0.008)
        box((.045, .02, .045), (s * .4, -.94, .44), "beacon", bevel=0)
        ammo_box(s * .42, -.62, .475, .22, 90, WOOD, BLACK)
        with at((s * .42, .62, .47)):
            spike(.12, .014)
    with at((0, .54, .42), tilt=-16):
        box((.48, .26, .026), (0, 0, 0), IRON, bevel=0.006)
        for y in (-.105, .105):
            rivets((-.21, y, .028), (.21, y, .028), 9, .009, BLACK)
        poly(star(.085), .006, (0, 0, .03), "marking", (R(-90), 0, 0), bevel=0)
    for k in range(6):
        box((.3, .02, .018), (0, -.44 - .04 * k, .45), BLACK, (R(28), 0, 0), bevel=0)
    for i in range(4):
        box((.11, .05, .055), (-.18 + .12 * i, .85, .2), BLACK, (R(-40), 0, 0), bevel=0.004)
    cyl(.32, .02, (0, -.06, .425), BLACK, seg=26, bevel=0)


def heavy_tank_turret():
    """Slab turret with two long guns side by side; muzzles 1.1 forward at z = 0.11."""
    body = [(.24, .24), (-.24, .24), (-.34, .02), (-.32, -.28), (-.2, -.46), (.2, -.46), (.32, -.28), (.34, .02)]
    prism(body, .23, (0, 0, 0), OXIDE, [(x * .88, y * .92) for x, y in body], bevel=0.012)
    for a, b in zip(body, body[1:] + body[:1]):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        d = b - a
        with at((a + b) / 2, math.degrees(math.atan2(d.y, d.x)) + 180, tilt=8):
            n = max(3, int(d.length / .05))
            for z in (.03, .2):
                rivets((-d.length * .4, .004, z), (d.length * .4, .004, z), n, .008, BLACK)
    prism([(x * .6, y * .6 - .02) for x, y in body], .022, (0, 0, .225), IRON, bevel=0.005)
    side([(.2, .015), (.3, .03), (.35, .08), (.35, .15), (.3, .2), (.2, .215)], .42, (0, 0, 0), IRON, bevel=0.012)            # mantlet
    rivets((-.17, .352, .055), (.17, .352, .055), 8, .008, BLACK); rivets((-.17, .352, .175), (.17, .352, .175), 8, .008, BLACK)
    for s in (-1, 1):
        cyl(.062, .16, (s * .13, .34, .11), BLACK, FWD, seg=14, r2=.05, bevel=0.004)
        gun(.46, 1.1, .034, .11, s * .13)
        with at((s * .3, -.13, .08), -90 * s, tilt=8):
            box((.16, .024, .08), (0, 0, 0), ORANGE, bevel=0.004)
        for k in range(3):
            beam((s * .25, .12 + .035 * k, .2), (s * .32, .15 + .035 * k, .25), .013, BLACK, 7)
        with at((s * .24, -.36, .21)):
            spike(.13, .013)
    for x, y, r in ((-.13, -.14, .085), (.14, -.1, .065)):                                                                      # cupolas
        with at((x, y, .24)):
            prism([(r * math.cos(R(45 * k + 22)), r * math.sin(R(45 * k + 22))) for k in range(8)], .07, (0, 0, 0), IRON, bevel=0.005)
            for k in range(8):
                with at((0, 0, .032), 45 * k):
                    box((r * .42, .008, .016), (0, r * .925, 0), AMBER, bevel=0)
            cyl(r * .75, .016, (0, 0, .07), OXIDE, seg=12, bevel=0.004)
    with at((0, .13, .26)):
        lantern(.034)
    box((.36, .1, .13), (0, -.48, .04), WOOD, bevel=0.006)
    for x in (-.11, .11):
        box((.022, .105, .135), (x, -.48, .038), BLACK, bevel=0)
    flag(.2, -.4, .2, .42, -90)


def flame_tank():
    """Low hull carrying its fuel in the open, a furnace door in front."""
    side([(-.76, .12), (-.8, .28), (-.72, .36), (.4, .36), (.66, .29), (.76, .2), (.7, .12)], .46, (0, 0, 0), IRON, bevel=0.01)
    track(.2, -.56, .58, .36, .18, .34, 6, BLACK, IRON)
    for s in (-1, 1):
        side([(-.78, .355), (.66, .355), (.84, .29), (.86, .31), (.68, .385), (-.78, .385)], .21, (s * .34, 0, 0), OXIDE, bevel=0.005)
        for i in range(4):
            seam((.29, .17), (s * .437, -.48 + .31 * i, .18), -90 * s, ORANGE if i in (0, 3) else OXIDE, 6)
        with at((s * .13, -.62, .47)):                                                                                       # fuel
            vessel(.105, .46, ORANGE if s > 0 else COPPER, 4)
        for y in (-.5, -.28):
            side([(-.02, .35), (.02, .35), (.02, .42), (-.02, .42)], .22, (s * .13, y, 0), BLACK, bevel=0)
        pipe([(s * .13, -.2, .47), (s * .13, -.12, .47), (s * .1, -.06, .4)], .018, BRASS, 8)
        with at((s * .2, .73, .27)):
            lantern(.036)
        box((.04, .02, .04), (s * .33, -.8, .36), "beacon", bevel=0)
        with at((s * .29, -.68, .38)):
            funnel(.03, .28)
    with at((0, .7, .2), tilt=-55):                                                                                          # grate over the embers
        box((.26, .02, .13), (0, 0, 0), BLACK, bevel=0.004); box((.21, .026, .09), (0, 0, .02), EMBER, bevel=0)
        for i in range(5):
            box((.012, .04, .12), (-.085 + .0425 * i, 0, .005), BLACK, bevel=0)
    for s in (-1, 1):
        for k in range(2):
            with at((s * (.1 + .12 * k), .5 - .02 * k, .345)):
                spike(.12, .013)
    cyl(.24, .02, (0, .14, .355), BLACK, seg=22, bevel=0)


def flame_tank_turret():
    """Casemate with a nozzle like a dragon's; muzzle 0.8 forward at z = 0.08."""
    prism(octagon(.23), .17, (0, -.02, 0), OXIDE, octagon(.18), bevel=0.01)
    prism(octagon(.24), .022, (0, -.02, 0), BLACK, bevel=0)
    for k in range(8):
        with at((0, -.02, 0), 45 * k + 22.5, tilt=0):
            rivets((-.06, .216, .045), (.06, .216, .045), 4, .007, BLACK)
    lathe([(.11, 0), (.1, .05), (.055, .12), (.042, .3), (.046, .42), (.075, .52), (.092, .57), (.078, .575), (.045, .5)], (0, .2, .08), BLACK, FWD, 16)
    cyl(.05, .01, (0, .69, .08), EMBER, FWD, seg=14, bevel=0)
    for y in (.36, .46, .56):
        cyl(.056, .016, (0, y, .08), BRASS, FWD, seg=14, bevel=0)
    pipe([(.03, .24, .2), (.0, .42, .18), (0, .72, .18)], .009, COPPER, 6); ball(.018, (0, .73, .18), EMBER, 8)                   # pilot flame
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.07, .26), (.25, .14), (.26, .17), (.08, .3))][::s], .2, (0, 0, .01), ORANGE, bevel=0.005)
        with at((s * .17, .225, .01), -34 * s):
            rivets((-.07, .02, .025), (.07, .02, .025), 4, .008, BLACK); rivets((-.07, .02, .175), (.07, .02, .175), 4, .008, BLACK)
        pipe([(s * .1, -.2, .14), (s * .18, -.12, .22), (s * .1, .04, .21)], .014, BRASS, 8)
    with at((0, -.04, .17)):
        cyl(.075, .03, (0, 0, 0), IRON, seg=12, bevel=0.004)
        with at((0, .06, .01)):
            vision(.08)


def artillery_tank():
    """A flat chassis with spades behind and room for shells; the howitzer lies over it."""
    side([(-.84, .13), (-.86, .28), (-.8, .34), (.42, .34), (.7, .29), (.84, .2), (.78, .13)], .48, (0, 0, 0), OXIDE, bevel=0.01)
    track(.2, -.62, .62, .34, .19, .355, 7, BLACK, IRON)
    for s in (-1, 1):
        side([(-.82, .335), (.72, .335), (.9, .27), (.92, .29), (.74, .365), (-.82, .365)], .22, (s * .355, 0, 0), IRON, bevel=0.005)
        for i in (0, 1, 2, 3, 4):
            if i != 2:
                seam((.25, .13), (s * .462, -.56 + .28 * i, .2), -90 * s, OXIDE if i % 2 else ORANGE, 5)
        side([(-.84, .24), (-.8, .3), (-1.06, .2), (-1.16, .06), (-1.1, .05), (-1.02, .15)], .05, (s * .17, 0, 0), BLACK, bevel=0.005)      # spade
        with at((s * .2, .82, .25)):
            lantern(.034)
        with at((s * .19, .4, .33)):
            funnel(.03, .22)
        box((.04, .02, .035), (s * .38, -.83, .31), "beacon", bevel=0)
        for i in range(3):                                                                                                                 # shells
            cyl(.03, .16, (s * (.3 + .068 * i), .2, .365), BRASS, seg=12, bevel=0); lathe([(.03, 0), (.026, .05), (0, .11)], (s * (.3 + .068 * i), .2, .525), BLACK, seg=12)
        box((.22, .08, .05), (s * .365, .2, .37), WOOD, bevel=0.004)
    box((.56, .04, .16), (0, -1.12, .03), IRON, bevel=0.006); rivets((-.24, -1.142, .1), (.24, -1.142, .1), 9, .009, BLACK)
    side([(.38, .33), (.7, .28), (.68, .36), (.6, .47), (.38, .48)], .34, (0, 0, 0), OXIDE, bevel=0.01)                                      # driver
    with at((0, .655, .385), tilt=38):
        vision(.2)
    poly(star(.065), .006, (0, .49, .485), "marking", (R(-90), 0, 0), bevel=0)
    cyl(.27, .06, (0, -.3, .34), BLACK, seg=24, bevel=0.005)


def artillery_tank_turret():
    """Howitzer behind a shield, looking up 18 degrees; muzzle 1.1 forward at z = 0.5."""
    cyl(.26, .03, (0, 0, 0), IRON, seg=24, bevel=0)
    for s in (-1, 1):
        side([(-.4, .02), (.18, .02), (.14, .14), (.05, .3), (-.08, .3), (-.34, .14)], .045, (s * .16, 0, 0), OXIDE, bevel=0.008)
        side([(-.34, .05), (.08, .05), (.06, .1), (-.3, .1)], .051, (s * .16, 0, 0), ORANGE, bevel=0)
        rivets((s * .185, -.3, .035), (s * .185, .12, .035), 8, .008, BLACK)
        cyl(.055, .05, (s * .16, -.01, .22), BLACK, (0, R(90 * s), 0), seg=14, bevel=0.004); cyl(.028, .06, (s * .16, -.01, .22), BRASS, (0, R(90 * s), 0), seg=10, bevel=0)
        prism([(s * a, b) for a, b in ((.08, .22), (.32, .1), (.33, .13), (.085, .255))][::s], .36, (0, 0, .02), IRON, bevel=0.006)              # shield
        with at((s * .205, .19, .02), -27 * s):
            for z in (.03, .33):
                rivets((-.1, .022, z), (.1, .022, z), 6, .008, BLACK)
            box((.15, .014, .05), (0, .012, .2), ORANGE, bevel=0)
        with at((s * .3, .1, .38)):
            spike(.12, .012)
    with at((0, -.01, .22), tilt=14):
        box((.17, .4, .16), (0, -.12, -.08), IRON, bevel=0.01)
        cyl(.085, .1, (0, -.42, 0), BLACK, FWD, seg=8, bevel=0.006)                                                                              # breech
        for x in (-.05, .05):
            cyl(.026, .62, (x, -.05, .1), COPPER, FWD, seg=12, bevel=0.004)                                                                     # recoil
        cyl(.075, .3, (0, .06, 0), IRON, FWD, seg=16, r2=.058, bevel=0.005)
        gun(.34, 1.16, .05, 0, 0, IRON, 3)
    box((.1, .1, .02), (-.24, -.24, .1), WOOD, bevel=0.004); beam((-.24, -.24, .1), (-.17, -.2, .06), .016, BLACK, 6)                               # gunner's seat
    torus(.05, .007, (-.23, -.06, .22), BRASS, (0, R(90), 0), 14)


URANIUM = "glow_green"


def trefoil(r, loc, turn, tilt=0.0):
    """The sign for radiation, on a yellow plate."""
    with at(loc, turn, tilt=tilt):
        cyl(r, .012, (0, 0, 0), "hazard", FWD, seg=20, bevel=0.002)
        cyl(r * .18, .008, (0, .01, 0), BLACK, FWD, seg=10, bevel=0)
        for k in range(3):
            a = [R(90 + 120 * k + d) for d in (-28, -10, 10, 28)]
            ring = [(r * .3 * math.cos(t), r * .3 * math.sin(t)) for t in a] + [(r * .86 * math.cos(t), r * .86 * math.sin(t)) for t in reversed(a)]
            poly([(x, z) for x, z in ring], .008, (0, .014, 0), BLACK, bevel=0)


def nuclear_tank():
    """The heaviest hull of all, with a reactor in the back that shows through its ribs."""
    side([(-1.0, .13), (-1.05, .36), (-.96, .47), (.5, .47), (.8, .38), (1.0, .25), (.92, .13)], .58, (0, 0, 0), IRON, bevel=0.014)
    track(.29, -.78, .78, .465, .25, .43, 8, BLACK, IRON)
    for s in (-1, 1):
        side([(-1.03, .465), (.92, .465), (1.12, .38), (1.15, .4), (.94, .497), (-1.03, .497)], .3, (s * .445, 0, 0), OXIDE, bevel=0.006)
        for i in range(6):
            y = -.78 + .31 * i
            with at((s * .59, y, .2), -90 * s):
                box((.296, .032, .27), (0, 0, 0), (OXIDE, ORANGE, IRON, OXIDE, IRON, OXIDE)[i], bevel=0.007)
                for z in (.03, .24):
                    rivets((-.125, .018, z), (.125, .018, z), 6, .008, BLACK)
        trefoil(.095, (s * .612, .15, .335), -90 * s)
        with at((s * .24, .96, .37)):
            lantern(.04)
        for y in (.5, .72):
            with at((s * .45, y, .49)):
                spike(.13, .015)
        # Steam from the cooling.
        with at((s * .41, -.86, .48)):
            funnel(.045, .3)
        pipe([(s * .41, -.7, .52), (s * .36, -.62, .62), (s * .24, -.6, .6)], .026, COPPER, 10)
        pipe([(s * .41, -.36, .5), (s * .37, -.44, .58), (s * .24, -.5, .56)], .02, BRASS, 10)
        box((.045, .02, .045), (s * .43, -1.075, .44), "beacon", bevel=0)
        cyl(.07, .3, (s * .2, -1.1, .32), IRON, FWD, seg=12, bevel=0.008)
    # The reactor: what glows sits inside a cage of ribs under a low dome.
    cyl(.3, .06, (0, -.6, .46), BLACK, seg=28, bevel=0.006)
    rivets_round = 16
    for k in range(rivets_round):
        a = math.tau * k / rivets_round
        ball(.011, (.28 * math.cos(a), -.6 + .28 * math.sin(a), .525), BRASS, 6)
    cyl(.215, .1, (0, -.6, .515), URANIUM, seg=28, bevel=0)
    for k in range(12):
        with at((0, -.6, .515), 30 * k):
            box((.034, .05, .105), (0, .222, 0), IRON, bevel=0.004)
    lathe([(.255, 0), (.25, .03), (.19, .075), (.09, .105), (0, .112)], (0, -.6, .615), COPPER, seg=28, smooth=40)
    torus(.25, .013, (0, -.6, .62), BLACK, seg=28)
    cyl(.05, .05, (0, -.6, .715), BLACK, seg=12, bevel=0.004)
    with at((0, .68, .435), tilt=-17):
        box((.5, .25, .028), (0, 0, 0), IRON, bevel=0.006)
        for y in (-.1, .1):
            rivets((-.22, y, .03), (.22, y, .03), 9, .009, BLACK)
        poly(star(.08), .006, (0, 0, .032), "marking", (R(-90), 0, 0), bevel=0)
    for i in range(4):
        box((.12, .055, .06), (-.195 + .13 * i, .965, .2), BLACK, (R(-40), 0, 0), bevel=0.004)
    cyl(.34, .022, (0, .12, .445), BLACK, seg=28, bevel=0)


def nuclear_tank_turret():
    """A cast block with one short, very thick gun; muzzle 1.12 forward at z = 0.15. The
    gatling gun stands on its middle at z = 0.29."""
    body = [(.24, .3), (-.24, .3), (-.36, .08), (-.36, -.22), (-.22, -.36), (.22, -.36), (.36, -.22), (.36, .08)]
    prism(body, .27, (0, 0, 0), OXIDE, [(x * .84, y * .88) for x, y in body], bevel=0.018)
    prism([(x * 1.03, y * 1.03) for x, y in body], .03, (0, 0, 0), BLACK, bevel=0.004)
    for a, b in zip(body, body[1:] + body[:1]):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        d = b - a
        with at((a + b) / 2, math.degrees(math.atan2(d.y, d.x)) + 180, tilt=10):
            for z in (.055, .235):
                rivets((-d.length * .38, .004, z), (d.length * .38, .004, z), max(3, int(d.length / .055)), .009, BLACK)
    side([(.24, .02), (.36, .035), (.42, .09), (.42, .21), (.36, .265), (.24, .27)], .4, (0, 0, 0), IRON, bevel=0.014)
    rivets((-.16, .425, .055), (.16, .425, .055), 7, .009, BLACK); rivets((-.16, .425, .245), (.16, .425, .245), 7, .009, BLACK)
    cyl(.125, .16, (0, .4, .15), BLACK, FWD, seg=18, r2=.1, bevel=0.005)
    cyl(.082, .5, (0, .5, .15), IRON, FWD, seg=20, bevel=0)
    for y, r in ((.56, .104), (.7, .1), (.84, .096)):
        cyl(r, .045, (0, y, .15), COPPER if y == .7 else BLACK, FWD, seg=20, bevel=0.004)
    # Between the hoops it glows.
    for y in (.62, .76):
        cyl(.0845, .03, (0, y, .15), URANIUM, FWD, seg=20, bevel=0)
    lathe([(.06, 0), (.125, .0), (.13, .03), (.13, .14), (.115, .16), (.062, .16)], (0, .97, .15), BLACK, FWD, 20)
    cyl(.06, .01, (0, 1.09, .15), URANIUM, FWD, seg=16, bevel=0)
    for s in (-1, 1):
        for k in (.03, .1):
            box((.03, .035, .12), (s * .128, 1.0 + k, .09), "soot", bevel=0)
        trefoil(.07, (s * .335, -.07, .15), -90 * s, 10)
        for k in range(3):                                                                                                      # shells in their racks
            cyl(.034, .13, (s * (.09 + .085 * k) - s * .02, -.4, .05), "hazard", seg=12, bevel=0.002)
            lathe([(.034, 0), (.029, .04), (0, .095)], (s * (.09 + .085 * k) - s * .02, -.4, .18), URANIUM if k == 1 else BLACK, seg=12)
        with at((s * .24, .19, .265)):
            spike(.12, .013)
    box((.56, .1, .05), (0, -.4, .03), WOOD, bevel=0.005); box((.56, .012, .07), (0, -.455, .06), BLACK, bevel=0)
    cyl(.15, .025, (0, 0, .265), BLACK, seg=22, bevel=0.003)
    flag(-.22, -.3, .24, .4, -90)


def nuclear_tank_gatling():
    """The gun on its roof, which looks for targets of its own; muzzle 0.52 forward at z = 0.13."""
    cyl(.1, .03, (0, 0, 0), IRON, seg=18, bevel=0.004)
    cyl(.045, .08, (0, 0, .02), BLACK, seg=12, bevel=0)
    box((.1, .2, .09), (0, -.02, .085), IRON, bevel=0.008)
    cyl(.058, .14, (0, .02, .13), IRON, FWD, seg=14, bevel=0.005)
    for k in range(6):
        a = R(60 * k)
        cyl(.0115, .36, (.03 * math.cos(a), .16, .13 + .03 * math.sin(a)), IRON, FWD, seg=6, bevel=0)
    for y in (.22, .36, .47):
        cyl(.046, .018, (0, y, .13), BLACK, FWD, seg=12, bevel=0.002)
    cyl(.068, .04, (0, .05, .13), ORANGE, FWD, seg=14, bevel=0.003)
    with at((.105, -.03, .05)):
        cyl(.06, .12, (0, 0, 0), WOOD, seg=14, bevel=0.004); cyl(.062, .014, (0, 0, .1), BLACK, seg=14, bevel=0)
    for s in (-1, 1):                                                                                                            # shield
        prism([(s * a, b) for a, b in ((.055, .12), (.2, .04), (.205, .055), (.055, .14))][::s], .2, (0, 0, .04), OXIDE, bevel=0.004)
        with at((s * .13, .09, .04), -29 * s):
            rivets((-.055, .012, .025), (.055, .012, .025), 4, .006, BLACK); rivets((-.055, .012, .175), (.055, .012, .175), 4, .006, BLACK)
    for s in (-1, 1):
        beam((s * .035, -.12, .12), (s * .05, -.19, .1), .01, BLACK, 6)


# --- the fanatic ------------------------------------------------------------------

def biker():
    """A long motorbike with a drum-fed grenade launcher on the bars, boxes of grenades on
    either side, and somebody in a gas mask bent over it with a banner behind."""
    for y, w in ((-.34, .1), (.4, .075)):                                                                                                     # wheels
        with at((0, y, .15)):
            q = (0, R(90), 0)
            lathe([(.1, -w / 2), (.135, -w / 2), (.15, -w * .3), (.15, w * .3), (.135, w / 2), (.1, w / 2)], (0, 0, 0), "rubber", q, 26)
            for k in range(18):
                a = math.tau * k / 18
                box((w * .8, .022, .012), (0, .149 * math.cos(a), .149 * math.sin(a) - .006), "rubber", (a - R(90), 0, 0), bevel=0)
            torus(.098, .009, (0, 0, 0), BLACK, q, 22); cyl(.026, w * .9, (-w * .45, 0, 0), BRASS, q, seg=10, bevel=0.002)
            for k in range(9):
                a = math.tau * k / 9
                beam((0, 0, 0), (0, .098 * math.cos(a), .098 * math.sin(a)), .005, IRON, 4)
    for s in (-1, 1):
        beam((s * .055, .4, .15), (s * .05, .25, .4), .013, IRON, 8); beam((s * .06, -.34, .15), (s * .06, .05, .13), .012, BLACK, 6)
        beam((s * .05, -.36, .3), (s * .06, -.34, .15), .01, BLACK, 6)
        pipe([(s * .05, .06, .2), (s * .1, .04, .12), (s * .1, -.3, .12), (s * .1, -.56, .2)], .02, BRASS, 8); cyl(.028, .09, (s * .1, -.6, .2), BLACK, FWD, seg=10, bevel=0)
        box((.09, .25, .13), (s * .15, -.29, .22), OXIDE, bevel=0.008); box((.1, .26, .022), (s * .15, -.29, .3), IRON, bevel=0.005)               # boxes of grenades
        for y in (-.37, -.21):
            box((.096, .018, .15), (s * .15, y, .222), BLACK, bevel=0.002)
        for k in range(4):
            ball(.026, (s * .15, -.38 + .06 * k, .322), IRON, 10)
            cyl(.009, .02, (s * .15, -.38 + .06 * k, .342), BRASS, seg=6, bevel=0)
        beam((s * .035, .25, .42), (s * .16, .2, .45), .009, BLACK, 6); cyl(.013, .05, (s * .155, .2, .45), "leather", (0, R(90 * s), 0), seg=8, bevel=0)
    beam((0, .27, .4), (0, -.12, .26), .02, BLACK, 8)
    box((.1, .2, .13), (0, -.02, .1), IRON, bevel=0.012)                                                                                       # engine
    for x in (-.03, .03):
        for k in range(5):
            cyl(.034 - .001 * k, .008, (x, .02, .22 + .014 * k), IRON, seg=12, bevel=0)
    lathe([(0, -.14), (.045, -.11), (.065, -.02), (.06, .08), (.03, .13), (0, .14)], (0, .1, .345), ORANGE, FWD, 14)                              # tank
    poly(star(.03), .134, (0, .1, .35), "marking", (0, 0, R(90)), bevel=0)
    box((.09, .24, .035), (0, -.14, .315), "leather", bevel=0.012)
    side([(.24, .33), (.3, .31), (.58, .3), (.6, .285), (.54, .275), (.28, .28)], .07, (0, 0, 0), ORANGE, bevel=0.004)                             # mudguard
    with at((0, .32, .4)):
        lantern(.04)
    beam((0, .24, .4), (0, .24, .47), .016, BLACK, 8)                                                                                          # the launcher
    box((.05, .16, .05), (0, .24, .475), IRON, bevel=0.006)
    cyl(.062, .075, (0, .27, .5), IRON, FWD, seg=18, bevel=0.005); torus(.062, .007, (0, .31, .5), BRASS, (R(90), 0, 0), 18)
    for k in range(6):
        a = math.tau * k / 6
        cyl(.016, .012, (.038 * math.cos(a), .344, .5 + .038 * math.sin(a)), BLACK, FWD, seg=8, bevel=0)
    cyl(.034, .24, (0, .35, .5), BLACK, FWD, seg=14, bevel=0.003); cyl(.042, .04, (0, .57, .5), BRASS, FWD, seg=14, bevel=0.003); cyl(.027, .006, (0, .608, .5), "black_cloth", FWD, seg=12, bevel=0)
    for k in range(3):                                                                                                                          # spikes in front
        beam(((k - 1) * .05, .28, .47), ((k - 1) * .06, .4, .55), .006, BLACK, 5)
    # the rider
    with at((0, -.13, .335)):
        with at(tilt=-34):
            prism(rect(.12, .09, .025), .2, (0, 0, 0), "greatcoat", rect(.155, .1, .03), bevel=0.01)
            for z in (.05, .15):
                box((.13, .11, .02), (0, .004, z), "leather", bevel=0.003)
            for i in range(4):                                                                                                                  # more of them in his belt
                ball(.018, (-.045 + .03 * i, .06, .1), IRON, 8)
            cyl(.025, .04, (0, .01, .19), "black_cloth", seg=10, bevel=0)
        ball(.052, (0, .155, .235), "black_cloth", 14, (.94, 1.08, 1.05))
        for s in (-1, 1):
            cyl(.017, .02, (s * .022, .197, .245), AMBER, FWD, seg=12, bevel=0); torus(.018, .004, (s * .022, .214, .245), BRASS, (R(90), 0, 0), 12)
        cyl(.022, .04, (0, .195, .212), BLACK, (R(-110), 0, 0), seg=10, bevel=0.002)
        lathe([(.06, 0), (.055, .025), (.03, .05), (0, .06)], (0, .148, .25), IRON, (R(-8), 0, 0), 16); spike_at = (0, .143, .3)
        with at(spike_at, tilt=-8):
            spike(.06, .008)
        for s in (-1, 1):
            up, hand = Vector((s * .08, .1, .165)), Vector((s * .15, .33, .115))
            elbow = Vector((s * .16, .19, .115))
            beam(up, elbow, .024, "greatcoat", 8); beam(elbow, hand, .02, "greatcoat", 8); ball(.029, up, "greatcoat", 10); ball(.021, elbow, "greatcoat", 8); ball(.022, hand, "leather", 8)
            sweep([(s * .045, 0, .02), (s * .1, .15, .015), (s * .095, .1, -.12), (s * .09, .06, -.19)], .032, "black_cloth", 8)
            box((.045, .1, .04), (s * .095, .09, -.225), "leather", bevel=0.008)
        for i, (w, z) in enumerate(((.13, .0), (.17, -.03), (.2, -.05))):                                                                         # tails of his coat
            box((w, .1, .012), (0, -.07 - .08 * i, z), "greatcoat", (R(14), 0, 0), bevel=0)
    beam((0, -.33, .3), (0, -.42, .8), .008, BLACK, 6)                                                                                         # banner
    with at((0, -.42, .62), 90):
        poly([(0, 0), (-.0, .15), (-.24, .13), (-.18, .075), (-.25, .01)], .006, (0, 0, 0), "banner", bevel=0)
    poly(star(.04), .012, (0, -.52, .69), "marking", (0, 0, R(90)), bevel=0)


def scrapper():
    """Steam lorry that eats wrecks: a cowcatcher and a cutting torch in front, a
    boiler behind the cab, and a bed of scrap. The crane stands on a part of its own."""
    side([(-.84, .2), (.76, .2), (.8, .26), (-.84, .27)], .32, (0, 0, 0), BLACK, bevel=.006)
    for s in (-1, 1):
        for y in (-.6, -.26, .54):
            tyre(s * .285, y, .175, .13, IRON)
        side([(.3, .28), (.38, .385), (.68, .385), (.78, .27), (.75, .26), (.66, .355), (.4, .355), (.33, .26)], .14, (s * .285, 0, 0), ORANGE, bevel=.004)
        with at((s * .15, .8, .32)):
            lantern(.034)
        with at((s * .235, .32, .5), -90 * s):
            box((.16, .02, .1), (0, 0, 0), IRON, bevel=.004); box((.13, .024, .07), (0, 0, .015), GLASS, bevel=0)
        # the bed: plates hung over stakes, dented and patched
        for i in range(3):
            seam((.2, .2), (s * .3, -.72 + .215 * i, .32), -90 * s, IRON if i % 2 else OXIDE, 4, tilt=-8)
        for i in range(4):
            box((.028, .03, .3), (s * .285, -.82 + .215 * i, .3), BLACK, bevel=.003)
        with at((s * .285, -.5, .6)):
            box((.05, .7, .03), (0, 0, -.02), ORANGE, bevel=.005)
        box((.04, .02, .035), (s * .24, -.845, .24), "beacon", bevel=0)
    box((.58, .7, .04), (0, -.49, .28), IRON, bevel=.005)
    box((.56, .03, .26), (0, -.83, .3), OXIDE, bevel=.005)
    rnd = random.Random(4)                                                          # what it has found so far
    for i in range(34):
        x, y = rnd.uniform(-.2, .2), rnd.uniform(-.76, -.24)
        z = .34 + .16 * (1 - (x / .26) ** 2) * (1 - ((y + .5) / .32) ** 2) * rnd.uniform(.6, 1.2)
        turned = tuple(rnd.uniform(-1.2, 1.2) for _ in range(3))
        what = rnd.choice(("plate", "plate", "bar", "pipe", "wheel"))
        mat = rnd.choice(("rust", "rust", OXIDE, IRON, "metal", "azure" if i % 9 == 0 else "dark"))
        if what == "plate":
            box((rnd.uniform(.08, .18), rnd.uniform(.06, .14), .012), (x, y, z), mat, turned, bevel=.002)
        elif what == "wheel":
            torus(rnd.uniform(.04, .07), .016, (x, y, z), "rubber" if i % 2 else BLACK, turned, 14)
        else:
            cyl(.012 if what == "bar" else .022, rnd.uniform(.12, .26), (x, y, z), mat, turned, seg=8, bevel=0)
    side([(.3, .24), (.74, .24), (.78, .3), (.75, .41), (.34, .47), (.3, .47)], .3, (0, 0, 0), OXIDE, bevel=.012)      # bonnet
    side([(.12, .3), (.46, .3), (.46, .48), (.4, .66), (.12, .67)], .46, (0, 0, 0), OXIDE, bevel=.01)                  # cab
    side([(.09, .66), (.46, .645), (.46, .67), (.09, .695)], .52, (0, 0, 0), IRON, bevel=.005)
    with at((0, .435, .52), tilt=18):
        box((.4, .016, .1), (0, 0, 0), IRON, bevel=.004)
        for x in (-.1, .1):
            box((.17, .022, .07), (x, 0, .015), GLASS, bevel=0)
    with at((0, .78, .28)):
        grille(.2, .12, 5)
    side([(.8, .06), (.98, .05), (.99, .08), (.86, .2), (.8, .3), (.78, .3)], .6, (0, 0, 0), IRON, bevel=.006)          # plough
    for i in range(7):
        side([(.86, .03), (1.03, .03), (1.03, .05), (.89, .17)], .022, (-.27 + .09 * i, 0, 0), ORANGE if i % 2 else BLACK, bevel=.002)
    for x in (-.17, .17):
        cyl(.055, .4, (x, .015, .3), COPPER, seg=14, bevel=.006)                    # steam bottles between cab and bed
        for z in (.36, .5, .64):
            cyl(.059, .02, (x, .015, z), BLACK, seg=14, bevel=0)
        with at((x, .015, .7)):
            funnel(.03, .2)
    box((.4, .12, .06), (0, .02, .28), BLACK, bevel=.006)


def scrapper_turret():
    """Crane on a post over the bed: an arm of iron, and a claw that hangs 0.95 in front."""
    cyl(.085, .1, (0, 0, -.12), BLACK, seg=14, bevel=.006); cyl(.05, .26, (0, 0, -.04), IRON, seg=12, bevel=.004)
    box((.17, .2, .14), (0, -.08, .1), ORANGE, bevel=.01); box((.14, .1, .1), (0, -.2, .12), IRON, bevel=.008)
    with at((0, .025, .13)):
        slit(.1, .05, GLASS, False)
    for s in (-1, 1):
        beam((s * .05, 0, .2), (s * .035, .46, .56), .017, OXIDE, 6); beam((s * .05, -.08, .22), (s * .035, .46, .47), .012, BLACK, 6)
        beam((s * .035, .46, .54), (s * .02, .93, .4), .014, OXIDE, 6)
        for k in range(3):
            t = .2 + .28 * k
            beam((s * .05, .46 * t, .2 + .36 * t), (-s * .045, .46 * (t + .14), .2 + .36 * (t + .14)), .008, BLACK, 4)
    cyl(.03, .1, (-.05, .46, .54), BRASS, (0, R(90), 0), seg=10, bevel=.003)
    cyl(.025, .3, (0, .06, .26), BRASS, (R(-52), 0, 0), seg=10, bevel=0); cyl(.012, .22, (0, .26, .42), "chrome", (R(-52), 0, 0), seg=8, bevel=0)
    beam((0, .95, .41), (0, .95, .24), .008, "soot", 6)
    cyl(.045, .05, (0, .95, .2), BLACK, seg=12, bevel=.004); torus(.04, .008, (0, .95, .25), ORANGE, seg=14)
    for k in range(4):
        with at((0, .95, .2), 90 * k + 45):
            side([(.02, 0), (.05, .01), (.12, -.07), (.1, -.17), (.03, -.21), (.075, -.15), (.085, -.08)], .03, (0, 0, 0), IRON, bevel=.003)
    with at((.075, .03, .27)):
        lantern(.026)


WHEELS = {
    "scrapper": scrapper, "scrapper_turret": scrapper_turret,
    "gatling_tank": gatling_tank, "gatling_tank_turret": gatling_tank_turret, "flak_truck": flak_truck, "flak_truck_turret": flak_truck_turret,
    "mine_drone": mine_drone, "landmine": landmine, "heavy_tank": heavy_tank, "heavy_tank_turret": heavy_tank_turret, "flame_tank": flame_tank,
    "flame_tank_turret": flame_tank_turret, "artillery_tank": artillery_tank, "artillery_tank_turret": artillery_tank_turret, "biker": biker,
    "nuclear_tank": nuclear_tank, "nuclear_tank_turret": nuclear_tank_turret, "nuclear_tank_gatling": nuclear_tank_gatling,
}
