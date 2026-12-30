"""NeoAlliance vehicles besides the APC, the Medium Tank and the MCV: buggies, drones
on wheels, and the two big machines on tracks. Also the turret that suppresses. The
parts are alliance.py's, which takes these into its set.

Turrets are placed by `attachments` in units.rs and `PARTS` in make_icons.py; how far
their muzzles are out is in tech.ron.
"""
from alliance import *
from details import scaled

VIOLET = "glow_violet"


def hexagon(r, turn=0):
    return [(r * math.cos(R(60 * k + turn)), r * math.sin(R(60 * k + turn))) for k in range(6)]


def driver(loc, mat="fatigue", shell_=ARMOUR, visor=GLASS, lean=14, reach=(0.1, 0.2, 0.1)):
    """Someone at the wheel, sitting on `loc`; the hands are at `reach` in front."""
    with at(loc):
        with at(tilt=-lean):
            prism(rect(0.11, 0.08, 0.02), 0.13, (0, 0, 0.01), mat, rect(0.14, 0.085, 0.025), bevel=0.006)
            prism(rect(0.125, 0.1, 0.02), 0.075, (0, 0, 0.065), shell_, rect(0.13, 0.095, 0.02), bevel=0.006)
            cyl(0.02, 0.03, (0, 0, 0.135), mat, seg=10, bevel=0)
            ball(0.05, (0, 0.006, 0.19), shell_, 14, (0.92, 1.08, 1.0))
            box((0.07, 0.025, 0.026), (0, 0.045, 0.176), visor, bevel=0.004)
        for s in (-1, 1):
            up = Vector((s * 0.075, 0.03, 0.125))
            hand = Vector((s * reach[0], reach[1], reach[2]))
            elbow = (up + hand) / 2 + Vector((s * 0.035, -0.02, -0.03))
            beam(up, elbow, 0.022, mat, 8); beam(elbow, hand, 0.018, mat, 8)
            ball(0.026, up, shell_, 10); ball(0.019, elbow, mat, 8); ball(0.021, hand, "rubber", 8)
            sweep([(s * 0.04, 0, 0.02), (s * 0.07, 0.13, 0.045), (s * 0.06, 0.2, -0.05)], 0.028, mat, 8)


# --- light ------------------------------------------------------------------------

def atv():
    """Rocket ATV: four big wheels on long arms, an open cockpit inside a roll cage."""
    facet([(-.5, [(.07, .16), (.1, .24), (.08, .31)]), (-.2, [(.1, .13), (.15, .22), (.12, .3)]), (.2, [(.1, .13), (.15, .2), (.12, .25)]), (.52, [(.06, .17), (.11, .215), (.07, .255)]), (.62, [(.03, .19), (.06, .21), (.03, .225)])], ARMOUR, 0.008)
    for s in (-1, 1):
        for y in (-.4, .42):
            tyre(s * .32, y, .17, .13, GREY)
            for z in (.2, .27):
                beam((s * .1, y - .07, z - .01), (s * .26, y, z - .06), .012, "dark", 6); beam((s * .1, y + .07, z - .01), (s * .26, y, z - .06), .012, "dark", 6)
            cyl(.024, .13, (s * .2, y, .22), BLUE, (0, R(-32 * s), 0), seg=10, bevel=0)                        # springs
            for k in range(4):
                torus(.026, .005, (s * (.2 - .0175 * k), y, .235 + .028 * k), "metal", (0, R(-32 * s), 0), 12)
            side([(-.17, .33), (-.1, .375), (.1, .375), (.18, .315), (.17, .3), (.095, .355), (-.095, .355), (-.16, .315)], .13, (s * .32, y, 0), ARMOUR, bevel=0.004)      # mudguards
        side([(-.24, .19), (.26, .17), (.26, .2), (-.24, .26)], .03, (s * .175, 0, 0), GREY, bevel=0.005)
        side([(-.2, .215), (.22, .195), (.22, .215), (-.2, .24)], .012, (s * .194, 0, 0), BLUE, bevel=0)
        pipe([(s * .13, .24, .24), (s * .13, .12, .5), (s * .13, -.2, .52), (s * .13, -.46, .3)], .013, "dark", 8)   # cage
        with at((s * .065, .6, .235)):
            headlamp(.05, .022)
        box((.03, .016, .02), (s * .08, -.505, .25), "beacon", bevel=0)
    for y, z in ((.12, .5), (-.2, .52)):
        beam((-.13, y, z), (.13, y, z), .012, "dark", 8)
    box((.2, .1, .03), (0, .06, .245), "soot", bevel=0)
    box((.15, .05, .2), (0, -.13, .24), GREY, (R(-10), 0, 0), bevel=0.01)                                            # seat
    driver((0, -.05, .235), reach=(.07, .17, .12))
    torus(.05, .008, (0, .13, .35), "rubber", (R(60), 0, 0), 16)
    with at((0, .4, .243), tilt=-8):
        stencil("9", .11, "marking", (0, 0, .01), (0, 0, R(180)))
    side([(.6, .13), (.68, .16), (.68, .19), (.58, .2)], .3, (0, 0, 0), "dark", bevel=0.005)
    with at((-.11, -.44, .3)):
        mast(.46, .005, bars=0, tip=None)
    ammo_box(.0, -.44, .3, .15, 0, GREY, BLUE)


def atv_turret():
    """Rack of two times three rockets over the cage; muzzles 0.35 forward at z = 0.12."""
    cyl(.06, .03, (0, 0, 0), "dark", seg=14, bevel=0.003)
    side([(-.05, .02), (.05, .02), (.03, .14), (-.03, .14)], .1, (0, 0, 0), GREY, bevel=0.006)
    for s in (-1, 1):
        with at((s * .12, 0, .12)):
            prism(rect(.12, .17, .02), .46, (0, -.2, 0), ARMOUR, None, FWD, bevel=0.005)
            prism(rect(.126, .176, .022), .04, (0, .1, 0), BLUE, None, FWD, bevel=0)
            for x in (-.026, .026):
                for z in (-.052, 0, .052):
                    cyl(.022, .008, (x, .255, z), "soot", FWD, seg=12, bevel=0)
                    lathe([(.016, 0), (.012, .014), (0, .028)], (x, .256, z), "marking", FWD, 10)
                    cyl(.02, .008, (x, -.207, z), "soot", FWD, seg=10, bevel=0)
    box((.05, .07, .05), (0, .03, .14), "dark", bevel=0.005); box((.03, .01, .02), (0, .067, .155), GLOW, bevel=0)


def supply_drone():
    """Six wheels, no cab: a flat robot with racks of rounds, an arm, and a pair of coils
    in front that look for mines."""
    facet([(-.56, [(.14, .14), (.2, .22), (.17, .3)]), (.3, [(.14, .14), (.2, .22), (.17, .3)]), (.52, [(.1, .17), (.15, .22), (.1, .27)])], ARMOUR, 0.008)
    for s in (-1, 1):
        for y in (-.42, -.04, .34):
            tyre(s * .245, y, .13, .1, GREY)
        side([(-.56, .27), (-.5, .32), (.4, .32), (.47, .27)], .11, (s * .245, 0, 0), GREY, bevel=0.005)
        with at((s * .305, -.06, .29), -90 * s):
            box((.7, .008, .016), (0, 0, 0), BLUE, bevel=0)
        for k in range(3):                                                                                            # racks of shells
            y = -.42 + .2 * k
            box((.13, .16, .035), (s * .09, y, .3), "dark", bevel=0.004)
            for i in range(3):
                x = s * .09 - .04 + .04 * i
                cyl(.017, .14, (x, y, .33), "marking" if k == 1 else GREY, seg=10, bevel=0); lathe([(.017, 0), (.013, .03), (0, .055)], (x, y, .47), BLUE if k != 1 else "hazard", seg=10)
            box((.14, .17, .014), (s * .09, y, .345), "metal", bevel=0)
        beam((s * .1, .48, .22), (s * .13, .72, .09), .012, "metal", 6)                                                # coils
        torus(.09, .012, (s * .13, .76, .07), "hazard", seg=20); torus(.05, .006, (s * .13, .76, .07), GLOW, seg=16)
        beam((s * .06, .76, .07), (s * .2, .76, .07), .006, "dark", 5)
        with at((s * .06, .525, .22)):
            headlamp(.04, .018)
        box((.03, .016, .02), (s * .13, -.565, .24), "beacon", bevel=0)
    cyl(.06, .05, (0, .24, .3), GREY, seg=14, bevel=0.005)                                                            # head
    box((.05, .05, .08), (0, .24, .34), "dark", bevel=0.005)
    facet([(.17, [(.05, .42), (.065, .45), (.045, .48)]), (.31, [(.05, .42), (.06, .445), (.04, .47)])], ARMOUR, 0.005)
    for x in (-.025, .025):
        cyl(.017, .012, (x, .308, .445), GLOW, FWD, seg=12, bevel=0)
    beam((-.12, .16, .32), (-.15, .3, .5), .016, GREY, 8); beam((-.15, .3, .5), (-.1, .52, .4), .012, GREY, 8)          # arm
    ball(.022, (-.15, .3, .5), "dark", 10); ball(.018, (-.1, .52, .4), "dark", 10)
    for dx in (-.018, .018):
        beam((-.1 + dx, .52, .4), (-.1 + dx * .6, .58, .37), .005, "metal", 5)
    with at((.13, .2, .32)):
        mast(.34, .005, bars=0)


# --- the suppressor ---------------------------------------------------------------

def horn(r, n=4):
    """A dish of flat petals with rings inside, looking to the front from the origin."""
    for k in range(8):
        with at(tilt=-90):
            with at(turn=45 * k):
                a, b = r * .3, r
                w0, w1 = a * .4142, b * .4142
                bm = bmesh.new()
                lo = [bm.verts.new(p) for p in ((-w0, a, 0), (w0, a, 0), (w1, b, r * .42), (-w1, b, r * .42))]
                hi = [bm.verts.new(v.co + Vector((0, .02, -.03))) for v in lo]
                bm.faces.new(lo); bm.faces.new(hi[::-1])
                for i in range(4):
                    bm.faces.new((lo[i], hi[i], hi[(i + 1) % 4], lo[(i + 1) % 4]))
                bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
                add(bm, ARMOUR if k % 2 else GREY, bevel=0.004)
                beam((0, a, -.03), (0, b * .98, r * .4 - .02), .012, "dark", 5)
    cyl(r * .33, .1, (0, -.09, 0), "dark", FWD, seg=16, bevel=0.006)
    cyl(r * .3, .02, (0, .005, 0), "soot", FWD, seg=16, bevel=0)
    for i in range(n):
        q = (i + 1) / n
        torus(r * (.18 + .72 * q), .008 if i % 2 else .013, (0, r * (.02 + .4 * q) + .012, 0), GLOW if i % 2 else BLUE, (R(90), 0, 0), 24)
    lathe([(r * .1, 0), (r * .14, .05), (r * .07, r * .5), (0, r * .62)], (0, .02, 0), GREY, FWD, 12)
    ball(r * .09, (0, r * .64, 0), GLOW, 12)


def suppressor():
    """Low hull on tracks with a bank of condensers behind the dish."""
    facet([(-.74, [(.22, .12), (.26, .24), (.24, .34)]), (.36, [(.24, .09), (.27, .22), (.24, .34)]), (.72, [(.18, .16), (.25, .22), (.2, .26)])], ARMOUR, 0.01)
    track(.18, -.56, .52, .31, .16, .35, 6)
    for s in (-1, 1):
        side([(-.78, .31), (.6, .31), (.78, .23), (.81, .25), (.62, .345), (-.78, .345)], .2, (s * .35, 0, 0), ARMOUR, bevel=0.005)
        for i in range(4):
            y = -.52 + .31 * i
            side([(-.145, .19), (-.11, .155), (.11, .155), (.145, .19), (.145, .315), (-.145, .315)], .024, (s * .445, y, 0), BLUE if i == 3 else GREY if i == 1 else ARMOUR, bevel=0.005)
        with at((s * .19, .705, .22)):
            headlamp(.055, .02)
        for k in range(3):                                                                                            # condensers
            y = -.62 + .14 * k
            cyl(.052, .2, (s * .16, y, .33), GREY, seg=14, bevel=0.005)
            for z in (.38, .43, .48):
                torus(.054, .007, (s * .16, y, z), GLOW, seg=16)
            cyl(.035, .03, (s * .16, y, .53), "metal", seg=12, bevel=0.003)
        pipe([(s * .16, -.62, .55), (s * .16, -.62, .6), (s * .16, -.34, .6), (s * .07, -.22, .4)], .013, "dark", 8)
        box((.045, .02, .022), (s * .3, -.785, .31), "beacon", bevel=0)
    with at((0, .55, .302), tilt=-13):
        box((.3, .18, .02), (0, 0, 0), GREY, bevel=0.005); stencil("dB", .09, "marking", (0, 0, .022), (0, 0, R(180)))
    box((.18, .05, .03), (0, .34, .335), "dark", bevel=0.005); box((.14, .054, .012), (0, .34, .347), GLASS, bevel=0)
    cyl(.2, .02, (0, .02, .335), "dark", seg=22, bevel=0)
    with at((0, -.742, .15), 180):
        louvre(.3, .15, 5)


def suppressor_turret():
    """Fork that carries the dish, its middle at z = 0.36."""
    prism(hexagon(.2, 30), .05, (0, 0, 0), GREY, bevel=0.005)
    for s in (-1, 1):
        side([(-.12, .04), (.08, .04), (.05, .4), (-.05, .4)], .04, (s * .13, -.04, 0), ARMOUR, bevel=0.007)
        side([(-.08, .12), (.045, .12), (.03, .3), (-.045, .3)], .046, (s * .13, -.04, 0), BLUE, bevel=0)
        cyl(.03, .05, (s * .11, -.05, .36), "metal", (0, R(90 * s), 0), seg=12, bevel=0.003)
    box((.2, .14, .16), (0, -.09, .28), GREY, bevel=0.01)
    with at((0, -.165, .29), 180):
        louvre(.14, .12, 4)
    with at((0, .04, .36), tilt=4):
        horn(.36)


def suppressor_post():
    """Six-sided base on its apron, with condensers at the corners; the dish turns on
    top of it at z = 0.46."""
    deck(.86)
    prism(hexagon(.5), .24, (0, 0, .05), STONE, hexagon(.42), bevel=0.014)
    prism(hexagon(.38), .17, (0, 0, .29), GREY, hexagon(.3), bevel=0.008)
    for k in range(6):
        with at((0, 0, .05), 60 * k + 30):
            with at((0, .55, 0)):
                prism(rect(.17, .17, .04), .04, (0, 0, 0), "dark", bevel=0.005)
                cyl(.055, .24, (0, 0, .04), ARMOUR, seg=14, bevel=0.005)
                for z in (.1, .16, .22):
                    torus(.058, .008, (0, 0, z), GLOW, seg=16)
                pipe([(0, -.02, .27), (0, -.02, .32), (0, -.2, .3)], .014, "metal", 8)
        with at((0, 0, .05), 60 * k):
            with at((0, .41, .03), tilt=9):
                box((.22, .05, .18), (0, .01, 0), ARMOUR, bevel=0.008); box((.12, .012, .02), (0, .04, .09), BLUE, bevel=0)


def suppressor_post_turret():
    """The dish of the vehicle, larger, on a fork."""
    with scaled(1.32):
        suppressor_turret()


# --- heavy ------------------------------------------------------------------------

def plasma_tank():
    """Wide hull on four short tracks, with vents that glow."""
    facet([(-.86, [(.24, .14), (.3, .28), (.27, .42)]), (-.3, [(.27, .1), (.31, .27), (.28, .45)]), (.45, [(.27, .1), (.31, .26), (.26, .43)]), (.88, [(.2, .18), (.28, .26), (.23, .3)]), (.95, [(.17, .2), (.24, .245), (.2, .27)])], ARMOUR, 0.012)
    with at((0, .5, 0)):
        track(.17, -.2, .2, .35, .2, .43, 3)
    with at((0, -.47, 0)):
        track(.17, -.2, .2, .35, .2, .43, 3)
    for s in (-1, 1):
        for y0 in (.5, -.47):                                                                                          # a hood over each track
            side([(-.38, .36), (-.33, .24), (-.29, .24), (-.25, .34), (.25, .34), (.31, .23), (.35, .23), (.39, .33), (.28, .41), (-.3, .41)], .24, (s * .43, y0, 0), ARMOUR, bevel=0.007)
            side([(-.2, .2), (.2, .2), (.24, .34), (-.24, .34)], .026, (s * .55, y0, 0), GREY, bevel=0.005)
            side([(-.17, .29), (.17, .29), (.185, .315), (-.185, .315)], .032, (s * .55, y0, 0), BLUE if y0 > 0 else VIOLET, bevel=0)
            with at((s * .562, y0, 0), -90 * s):
                bolts((-.14, 0, .23), (.14, 0, .23), 4, 0.007)
        with at((s * .2, .925, .245)):
            headlamp(.06, .02)
        for y in (-.42, -.6):                                                                                          # cooling: the reactor under it glows
            with at((s * .13, y, .44)):
                box((.17, .13, .012), (0, 0, 0), VIOLET, bevel=0)
                for k in range(4):
                    box((.18, .014, .024), (0, -.052 + .035 * k, .004), "dark", (R(35), 0, 0), bevel=0)
        cyl(.045, .1, (s * .16, -.93, .33), "dark", FWD, seg=6, bevel=0.004); cyl(.03, .006, (s * .16, -.935, .33), VIOLET, FWD, seg=6, bevel=0)
        box((.05, .02, .022), (s * .27, -.87, .39), "beacon", bevel=0)
    with at((0, .67, .372), tilt=-17):
        for i in range(3):
            box((.15, .26, .026), (-.16 + .16 * i, 0, -.004), GREY, bevel=0.005)
        stencil("P-9", .1, "marking", (0, 0, .024), (0, 0, R(180)))
    prism(hexagon(.3, 0), .025, (0, -.02, .43), "dark", bevel=0)


def plasma_tank_turret():
    """Split rails out of an arrowhead; muzzle 1.15 forward at z = 0.14."""
    facet([(-.46, [(.13, .05), (.19, .13), (.13, .24)]), (-.2, [(.22, .015), (.31, .12), (.2, .28)]), (.1, [(.22, .015), (.31, .115), (.19, .275)]), (.34, [(.1, .05), (.17, .12), (.11, .2)])], ARMOUR, 0.012)
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.1, .42), (.31, .12), (.345, -.16), (.29, -.16), (.27, .08), (.08, .35))][::s], .13, (0, 0, .05), GREY, bevel=0.007)
        side([(.3, .06), (1.1, .1), (1.17, .14), (1.1, .18), (.3, .22)], .045, (s * .068, 0, 0), GREY, bevel=0.007)
        side([(.36, .125), (1.04, .13), (1.04, .15), (.36, .155)], .05, (s * .068, 0, 0), BLUE, bevel=0)
        pipe([(s * .1, -.34, .235), (s * .16, -.14, .315), (s * .12, .14, .29), (s * .08, .34, .2)], .017, "metal", 8)
        cyl(.05, .17, (s * .1, -.42, .2), GREY, seg=14, bevel=0.005)
        for z in (.25, .31):
            torus(.052, .008, (s * .1, -.42, z), VIOLET, seg=16)
        with at((s * .318, -.02, .1), -90 * s):
            box((.16, .012, .03), (0, 0, 0), VIOLET, bevel=0)
    cyl(.027, .84, (0, .28, .14), VIOLET, FWD, seg=12, bevel=0)
    for i, y in enumerate((.4, .6, .8, 1.0)):
        prism(rect(.22 - .012 * i, .19 - .012 * i, .04), .045, (0, y, .14), "dark", None, FWD, bevel=0.004)
        prism(rect(.23 - .012 * i, .2 - .012 * i, .044), .012, (0, y + .016, .14), VIOLET, None, FWD, bevel=0)
    with at((-.1, -.06, .275)):
        prism(hexagon(.075, 0), .03, (0, 0, 0), GREY, bevel=0.004)
    with at((.12, .02, .275)):
        box((.07, .07, .06), (0, 0, 0), "dark", bevel=0.005); box((.045, .012, .03), (0, .034, .018), GLOW, bevel=0)
    with at((.17, -.3, .22)):
        mast(.42, .005, bars=0, tip=None)


def missile_platform():
    """Eight-wheeled hauler with a low cab in front, its jacks folded up at the sides."""
    side([(-.92, .2), (.86, .2), (.9, .27), (.84, .33), (-.92, .33)], .34, (0, 0, 0), "dark", bevel=0.008)
    for s in (-1, 1):
        for y in (-.7, -.36, .28, .64):
            tyre(s * .31, y, .165, .13, GREY)
        side([(-.9, .3), (-.86, .37), (-.2, .37), (-.16, .3)], .17, (s * .3, 0, 0), GREY, bevel=0.005)
        side([(.1, .3), (.14, .37), (.78, .37), (.85, .3)], .17, (s * .3, 0, 0), GREY, bevel=0.005)
        with at((s * .33, -.04, .1)):                                                                                   # jacks
            box((.09, .1, .34), (0, 0, .05), ARMOUR, bevel=0.007); cyl(.026, .06, (0, 0, -.005), "metal", seg=10, bevel=0); cyl(.06, .016, (0, 0, -.02), "dark", seg=12, bevel=0.003)
            box((.096, .104, .03), (0, 0, .3), "hazard", bevel=0)
        with at((s * .2, .895, .27)):
            headlamp(.06, .022)
        box((.05, .02, .024), (s * .27, -.93, .28), "beacon", bevel=0)
    facet([(.5, [(.27, .33), (.29, .44), (.22, .58)]), (.72, [(.27, .33), (.29, .44), (.22, .56)]), (.88, [(.25, .33), (.26, .4), (.2, .44)])], ARMOUR, 0.01)
    with at((0, .805, .512), tilt=52):
        box((.4, .012, .16), (0, 0, -.06), "dark", bevel=0.003); box((.37, .02, .13), (0, 0, -.045), GLASS, bevel=0)
    for s in (-1, 1):
        with at((s * .276, .64, .475), -90 * s, tilt=22):
            box((.18, .012, .07), (0, 0, 0), GLASS, bevel=0)
        with at((s * .285, .62, .37), -90 * s):
            box((.24, .01, .025), (0, 0, 0), BLUE, bevel=0)
    box((.4, .16, .2), (0, .38, .33), GREY, bevel=0.008)                                                                # generator
    with at((0, .38, .53)):
        for k in range(4):
            box((.34, .012, .012), (0, -.05 + .033 * k, 0), "metal", (R(30), 0, 0), bevel=0)
    with at((-.15, .33, .53)):
        mast(.4, .006, bars=2)
    prism(rect(.5, .86, .05), .03, (0, -.42, .33), GREY, bevel=0.005)
    cyl(.2, .02, (0, -.34, .355), "dark", seg=22, bevel=0)


def missile_platform_turret():
    """Two rows of three launching boxes, raised to 38 degrees. The mouths are about
    0.1 behind the middle at z = 0.45 at their lowest and look forward."""
    cyl(.19, .03, (0, 0, 0), "dark", seg=22, bevel=0.004)
    for s in (-1, 1):
        side([(-.34, .02), (.16, .02), (.1, .12), (-.2, .24), (-.34, .24)], .05, (s * .2, 0, 0), ARMOUR, bevel=0.008)
        beam((s * .2, .12, .06), (s * .2, .16, .54), .02, "metal", 8); beam((s * .2, .12, .06), (s * .2, .14, .3), .03, "dark", 8)
    with at((0, -.28, .2), tilt=36):
        for i in (-1, 0, 1):
            for j in (0, 1):
                with at((i * .165, 0, .085 + .17 * j)):
                    prism(rect(.155, .155, .02), .86, (0, -.08, 0), ARMOUR if (i + j) % 2 else CLAD, None, FWD, bevel=0.006)
                    cyl(.058, .006, (0, .782, 0), "soot", FWD, seg=16, bevel=0)
                    lathe([(.044, 0), (.036, .03), (0, .075)], (0, .775, 0), "marking", FWD, 14)
                    torus(.05, .005, (0, .787, 0), GLOW, (R(90), 0, 0), 16)
                    cyl(.05, .01, (0, -.088, 0), "soot", FWD, seg=12, bevel=0)
        for y in (.08, .42, .7):
            prism(rect(.53, .37, .03), .04, (0, y, .17), BLUE if y == .42 else GREY, None, FWD, bevel=0.004)
        for s in (-1, 1):
            with at((s * .262, .24, .1), -90 * s):
                stencil("CRUISE", .06, "marking", (0, .004, .07))


WHEELS = {
    "atv": atv, "atv_turret": atv_turret, "supply_drone": supply_drone, "suppressor": suppressor, "suppressor_turret": suppressor_turret,
    "suppressor_post": suppressor_post, "suppressor_post_turret": suppressor_post_turret, "plasma_tank": plasma_tank, "plasma_tank_turret": plasma_tank_turret,
    "missile_platform": missile_platform, "missile_platform_turret": missile_platform_turret,
}
