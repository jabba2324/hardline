"""StarFederation models: steam-driven war works. Squat battered blocks of stone and
riveted iron, raked fins in the faction's orange, boilers, kilns and pipework in the
open, and iron spikes and needle spires on top. No pitched roofs, no house windows.

Doors, pads, turret mounts and muzzles sit where `exit` in tech.ron, `attachments`
in units.rs and `muzzle` in tech.ron expect them; both factions share those.
"""
from contextlib import contextmanager

from details import *

BRICK, ASH, ROCK = "brick", "ashlar", "rockface"
IRON, BLACK, OXIDE, ORANGE, WOOD, COPPER, BRASS = "iron", "wrought", "oxide", "orange", "timber", "copper", "brass"
AMBER, GLASS = "glow_amber", "glass_sf"


def octagon(r):
    return [(r * math.cos(R(45 * k + 22.5)), r * math.sin(R(45 * k + 22.5))) for k in range(8)]


def spike(h, r=0.018, mat=BLACK):
    """Iron point on a collar."""
    cyl(r * 1.7, r, (0, 0, 0), mat, seg=8, bevel=0)
    cyl(r, h, (0, 0, 0), mat, seg=6, r2=0.001, bevel=0)


def needle(h, r=0.06, mat=BLACK):
    """Slender spire of stacked iron, a brass knop two thirds of the way up."""
    lathe([(r, 0), (r, h * .04), (r * .62, h * .09), (r * .5, h * .28), (r * .8, h * .3), (r * .8, h * .34), (r * .36, h * .39), (r * .24, h * .62), (r * .1, h * .7), (0, h)], (0, 0, 0), mat, seg=8, smooth=25)
    ball(r * .46, (0, 0, h * .64), BRASS, 10)
    for k in range(4):
        with at((0, 0, h * .34), 90 * k):
            beam((0, r * .5, 0), (0, r * 1.0, h * .13), r * .1, mat, 4)


def slab(r):
    """Works yard: setts inside a riveted iron kerb on rough stone, a spiked block at each corner."""
    turn = 0 if r > 1 else 30
    cyl(r - 0.05, 0.42, (0, 0, -0.372), "cobble", (0, 0, R(turn)), seg=6, bevel=0)
    w = r * math.sqrt(3) / 2
    for k in range(6):
        with at(turn=turn + 60 * k):
            box((0.12, r * 0.97, 0.36), (w - 0.06, 0, -0.372), ROCK, bevel=0.012)
            n = 5 if r > 1 else 2
            for i in range(n):                                        # kerb plates
                y, l = r * 0.97 * ((i + 0.5) / n - 0.5), r * 0.97 / n
                box((0.14, l - 0.01, 0.075), (w - 0.066, y, -0.012), IRON if (i + k) % n else ORANGE, bevel=0.006)
                with at((w + 0.004, y, 0.03), -90):
                    bolts((-l * 0.4, 0, 0), (l * 0.4, 0, 0), 6 if r > 1 else 4, 0.008, BLACK)
        with at(turn=turn + 60 * k):
            a = R(30)
            with at((r * 0.955 * math.cos(a), r * 0.955 * math.sin(a), 0), 30):
                s = 0.2 if r > 1 else 0.12
                taper(s, s, s * 0.75, (0, 0, 0), ASH, 0.72, bevel=0.008)
                with at((0, 0, s * 0.74)):
                    spike(s * 1.15, s * 0.13)


def batter(w, d, h, b, mat=ASH, c=0.0, foot=True, cap=True):
    """Block whose four walls lean in by `b`, on a rough foot and bound with iron at the top."""
    taper(w, d, h, (0, 0, 0), mat, ((w - 2 * b) / w, (d - 2 * b) / d), c=c)
    if foot:
        taper(w + 0.09, d + 0.09, 0.09, (0, 0, 0), ROCK, ((w + 0.03) / (w + .09), (d + 0.03) / (d + .09)), c=c)
    if cap:
        u, v = w - 2 * b, d - 2 * b
        prism(rect(u + 0.05, v + 0.05, c * 0.9), 0.055, (0, 0, h - 0.03), BLACK, bevel=0.008)
        if u > .1 and v > .1:                                         # plated roof inside the rim
            n, m = max(1, round(u / .3)), max(1, round(v / .3))
            q, s = u - .03 - c * .7, v - .03 - c * .7
            for i in range(n):
                for j in range(m):
                    box((q / n - .012, s / m - .012, .018), (q * ((i + .5) / n - .5), s * ((j + .5) / m - .5), h + .018), OXIDE if (i * 2 + j) % 5 == 1 and mat != OXIDE else IRON, bevel=.005)
        for k in range(4):
            a, e = ((u, v), (v, u))[k % 2]
            with at((0, 0, h - 0.002), 90 * k):
                bolts((-a / 2 + c + .03, e / 2 + 0.025, 0), (a / 2 - c - .03, e / 2 + 0.025, 0), max(3, int(a / 0.09)), 0.007, IRON)


@contextmanager
def wall(w, d, h, b, k=0, x=0.0, z=0.0):
    """On a leaning wall of a `batter`: 0 front, 1 left, 2 back, 3 right. Local +Y is outwards."""
    with at(turn=90 * k):
        with at((x, (d if k % 2 == 0 else w) / 2, 0), tilt=math.degrees(math.atan2(b, h))):
            with at((0, 0, z)):
                yield


def fin(h, d=0.26, w=0.12, up=0.24, b=0.1, mat=ORANGE):
    """Raking buttress of iron, armoured in the faction's colour, ending in a spike over the roof."""
    side([(-b - .03, 0), (d, 0), (d * .95, h * .16), (d * .3, h), (d * .26, h + .07), (-b - .03, h + .07)], w, (0, 0, 0), BLACK, bevel=0.007)
    side([(d * .93, h * .2), (d * .93 + .03, h * .2), (d * .3 + .03, h * .98), (d * .3, h)], w * 0.78, (0, 0, 0), mat, bevel=0.004)
    a, e = Vector((0, d * .93 + .03, h * .2)), Vector((0, d * .3 + .03, h * .98))
    for t in (.07, .5, .93):
        p = a.lerp(e, t)
        box((w * 1.14, 0.03, 0.03), (0, p.y - .008, p.z - .015), BLACK, bevel=0.004)
    side([(-.02, 0), (d + .05, 0), (d + .05, h * .06), (d * .97, h * .17), (-.02, h * .17)], w + 0.05, (0, 0, 0), ASH, bevel=0.008)
    box((w + 0.03, d * .3 + b + .05, 0.03), (0, (d * .3 - b) / 2, h + 0.055), BLACK, bevel=0.005)
    if up:
        with at((0, d * .1, h + 0.08), tilt=-7):
            spike(up * 1.25, w * 0.27)


def slit(w, h=0.045, mat=AMBER, hood=True):
    """Glowing slot behind bars, in an armoured frame."""
    box((w + 0.06, 0.03, h + 0.05), (0, 0.006, -0.025), BLACK, bevel=0.005)
    box((w, 0.034, h), (0, 0.007, 0), mat, bevel=0)
    for i in range(1, max(2, round(w / 0.06))):
        box((0.009, 0.045, h), (-w / 2 + w * i / max(2, round(w / 0.06)), 0.007, 0), BLACK, bevel=0)
    if hood:
        side([(0, .012), (.055, -.012), (.055, .0), (0, .035)], w + 0.08, (0, 0, h + 0.012), IRON, bevel=0.003)


def porthole(r, mat=AMBER, rim=BRASS):
    cyl(r, 0.012, (0, 0, 0), mat, FWD, seg=18, bevel=0)
    torus(r, r * 0.2, (0, 0.01, 0), rim, (R(90), 0, 0), 20)
    for k in range(2):
        a = R(90 * k + 45)
        beam((-r * math.cos(a), 0.016, -r * math.sin(a)), (r * math.cos(a), 0.016, r * math.sin(a)), r * 0.06, BLACK, 4)


def vault(w, l, rise, mat=OXIDE, ribs=4, spikes=0.14, rib=BLACK, alt=None):
    """Low armoured roof bent from flat plates, its ridge along Y, clasped by ribs."""
    arc = lambda k, n=6: [(w / 2 * k * math.cos(math.pi * i / n), rise * k * math.sin(math.pi * i / n)) for i in range(n + 1)]
    poly(arc(1), l, (0, 0, 0), mat, bevel=0)
    out, inner = arc(1.05), arc(0.94)
    for i in range(ribs):
        y = -l / 2 + 0.03 + (l - 0.06) * i / max(1, ribs - 1)
        poly(out + inner[::-1], 0.05, (0, y, 0.004), rib, bevel=0.005)
        if spikes:
            for x, t in ((0, 1.0),) + (((-w / 2 * .866, .5), (w / 2 * .866, .5)) if w > 0.7 else ()):
                with at((x * 1.04, y, rise * 1.04 * (1 if x == 0 else .5))):
                    spike(spikes * (1 if x == 0 else .7), 0.014)
    pts = arc(1)
    for i in range(ribs - 1):                                          # seams and rivets of the plates
        y0 = -l / 2 + 0.03 + (l - 0.06) * i / (ribs - 1)
        s = (l - 0.06) / (ribs - 1)
        for j, (p, q) in enumerate(zip(pts, pts[1:])):
            a, e = Vector((p[0], y0 + s / 2, p[1])), Vector((q[0], y0 + s / 2, q[1]))
            n = Vector((-(q[1] - p[1]), 0, q[0] - p[0])).normalized() * -1
            m = (a + e) / 2
            ang = math.atan2(n.x, n.z)
            box(((e - a).length * 0.86, s - 0.09, 0.014), m, alt if alt and (i + j) % 5 == 2 else mat, (0, ang, 0), bevel=0.004)


def star(r, k=0.42):
    return [((r if i % 2 == 0 else r * k) * math.sin(math.pi * i / 5), (r if i % 2 == 0 else r * k) * math.cos(math.pi * i / 5)) for i in range(10)]


def emblem(r):
    """Star on an iron plate."""
    cyl(r, 0.035, (0, 0, 0), BLACK, (R(-90), 0, 0), seg=8, bevel=0.005)
    cyl(r * 0.9, 0.012, (0, 0.03, 0), IRON, (R(-90), 0, 0), seg=8, bevel=0)
    poly(star(r * 0.72), 0.03, (0, 0.045, 0), ORANGE, bevel=0.004)


def pointed(w, h):
    """Outline of a pointed arch, anticlockwise from the lower right."""
    z = h - w * 0.866
    right = [(-w / 2 + w * math.cos(R(a)), z + w * math.sin(R(a))) for a in (0, 15, 30, 45, 60)]
    return [(w / 2, 0)] + right + [(-x, y) for x, y in right[-2::-1]] + [(-w / 2, 0)]


def gate(w, h, mat=IRON):
    """Iron leaves strapped and riveted, deep in a frame with cut corners, a lit hood over it."""
    c = w * 0.22
    frame = lambda t: [(w / 2 + t, 0), (w / 2 + t, h - c + t * .6), (w / 2 - c + t * .6, h + t), (-w / 2 + c - t * .6, h + t), (-w / 2 - t, h - c + t * .6), (-w / 2 - t, 0)]
    poly(frame(0.06), 0.14, (0, 0.03, 0), BLACK, bevel=0.01)
    poly(frame(0.0), 0.02, (0, 0.105, 0), "soot", bevel=0)
    for s in (-1, 1):
        poly([(s * x, z) for x, z in ((.006, 0), (w / 2 - .008, 0), (w / 2 - .008, h - c), (w / 2 - c, h - .008), (.006, h - .008))][::s], 0.03, (0, 0.115, 0), mat, bevel=0.004)
        for z in (0.1, 0.45, 0.78):
            box((w * 0.46 - (.0 if z < .7 else c * .3), 0.045, 0.026), (s * w * 0.245 - s * (0 if z < .7 else c * .15), 0.12, h * z), BLACK, bevel=0)
            rivets((s * w * 0.07, 0.146, h * z + 0.013), (s * w * 0.4, 0.146, h * z + 0.013), 5, 0.007, IRON)
        beam((s * w * .05, .138, h * .13), (s * w * .44, .138, h * .44), 0.009, BLACK, 4)
    side([(0, .03), (.2, -.03), (.2, -.01), (0, .07)], w + 0.16, (0, 0.03, h + 0.06), ORANGE, bevel=0.005)
    box((w * 0.6, 0.02, 0.018), (0, 0.17, h + 0.022), AMBER, bevel=0)


def kiln(r, h, mat=BRICK, mouths=4, turn=0.0, smoke=True):
    """Bell-shaped furnace drawn up into a banded chimney, iron straps down its shoulders."""
    prof = [(r, 0), (r, h * .26), (r * .95, h * .33), (r * .8, h * .42), (r * .58, h * .5), (r * .4, h * .56), (r * .31, h * .62)]
    lathe(prof, (0, 0, 0), mat, seg=28, smooth=30)
    lathe([(r * .33, h * .6), (r * .28, h * .7), (r * .26, h * .9), (r * .36, h * .93), (r * .36, h * .97), (r * .3, h), (r * .22, h)], (0, 0, 0), mat, seg=20, smooth=30)
    cyl(r * .21, 0.006, (0, 0, h), "soot", seg=16, bevel=0)
    taper(r * 2.15, r * 2.15, 0.1, (0, 0, 0), ROCK, 0.94, c=r * 0.6)
    for z, q, t, m in ((.25, 1.03, .05, BLACK), (.41, .845, .035, BLACK), (.6, .36, .05, BLACK), (.74, .3, .06, ORANGE), (.9, .32, .03, BLACK)):
        cyl(r * q, t, (0, 0, h * z), m, seg=28, bevel=0.005)
    for k in range(8):
        a = R(45 * k + 22.5 + turn)
        pts = [(q * 1.012 * math.cos(a), q * 1.012 * math.sin(a), z) for q, z in prof]
        for p, e in zip(pts, pts[1:]):
            beam(p, e, r * 0.035, BLACK, 5)
        with at(turn=45 * k + 22.5 + turn - 90):
            with at((0, r * 0.99, 0)):
                fin(h * 0.25, r * 0.3, r * 0.17, 0.12, 0.02, IRON if k % 2 else ORANGE)
    for k in range(mouths):
        with at(turn=360 / mouths * k + turn):
            with at((0, r * 0.985, 0.03)):
                poly(pointed(r * .42, h * .19), 0.05, (0, 0, 0), BLACK, bevel=0.005)
                poly(pointed(r * .31, h * .155), 0.02, (0, 0.022, 0), "furnace", bevel=0)
                for i in (-1, 0, 1):
                    beam((r * .08 * i, .036, 0), (r * .08 * i, .036, h * .12), 0.006, BLACK, 4)


def smokestack(r, h, mat=OXIDE, band=ORANGE):
    """Riveted iron chimney, flared at the foot, with a crown of spikes."""
    taper(r * 3.2, r * 3.2, 0.2, (0, 0, 0), ASH, 0.8, c=r * .8)
    lathe([(r * 1.35, .18), (r * 1.3, .24), (r * 1.02, .42), (r * .88, h * .93), (r * 1.2, h * .955), (r * 1.2, h * .99), (r * .95, h), (r * .75, h)], (0, 0, 0), mat, seg=20, smooth=30)
    cyl(r * .74, 0.006, (0, 0, h), "soot", seg=14, bevel=0)
    n = max(3, int(h / 0.3))
    for i in range(n):
        z = 0.42 + (h * .9 - .42) * i / (n - 1)
        q = r * (1.02 - .14 * (z - .42) / (h * .93 - .42))
        cyl(q * 1.07, 0.028, (0, 0, z), BLACK, seg=20, bevel=0)
    z = h * .78
    cyl(r * 1.0, h * .07, (0, 0, z), band, seg=20, bevel=0.004)
    for k in range(6):
        a = R(60 * k)
        with at((r * 1.14 * math.cos(a), r * 1.14 * math.sin(a), h * .985)):
            spike(r * .75, r * .1)


def vessel(r, length, mat=COPPER, hoops=4, band=BLACK):
    """Riveted pressure vessel lying along +Y from the origin."""
    k = r * 0.35
    lathe([(0, 0), (r * 0.6, k * 0.3), (r * 0.92, k * 0.75), (r, k), (r, length - k), (r * 0.92, length - k * 0.75), (r * 0.6, length - k * 0.3), (0, length)], (0, 0, 0), mat, FWD, 24, 45)
    for i in range(hoops):
        y = k + (length - 2 * k) * i / max(1, hoops - 1)
        cyl(r * 1.03, 0.024, (0, y - 0.012, 0), band, FWD, seg=24, bevel=0)
        bm = bmesh.new()
        for j in range(14):
            a = math.tau * j / 14
            bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.007, matrix=Matrix.Translation((r * 1.03 * math.cos(a), y, r * 1.03 * math.sin(a))))
        add(bm, band, uv=0)


def boiler(r, length, mat=COPPER, hoops=5):
    """Vessel in stone cradles, a fire door at its front, a steam dome and valves on top."""
    z = r * 1.35
    for y in (length * .2, length * .78):
        side([(-.05, 0), (.05, 0), (.04, z), (-.04, z)], r * 1.9, (0, y, 0), ASH, bevel=0.008)
    with at((0, 0, z)):
        vessel(r, length, mat, hoops)
        cyl(r * .72, 0.03, (0, length - .035, 0), BLACK, FWD, seg=20, bevel=0.005)
        for k in range(10):
            a = math.tau * k / 10
            ball(.009, (r * .64 * math.cos(a), length - .003, r * .64 * math.sin(a)), IRON, 6)
        box((r * .7, .02, r * .3), (0, length + .002, -r * .3), "furnace", bevel=0)
        for i in (-1, 0, 1):
            box((.012, .03, r * .34), (r * .2 * i, length + .002, -r * .32), BLACK, bevel=0)
        lathe([(r * .36, 0), (r * .36, r * .4), (r * .3, r * .55), (r * .12, r * .66), (0, r * .68)], (0, length * .5, r * .85), mat, seg=16)
        cyl(r * .39, .02, (0, length * .5, r * 1.05), BLACK, seg=16, bevel=0)
        for y in (length * .28, length * .7):
            cyl(.018, r * .35, (0, y, r * .95), BRASS, seg=8, bevel=0)
            torus(r * .16, .007, (0, y, r * 1.32), ORANGE, seg=12)


def vat(r, h, mat=COPPER, legs=0.1, bands=3, top=True):
    """Upright pressure vessel on a riveted skirt."""
    cyl(r * 1.06, legs, (0, 0, 0), BLACK, seg=20, bevel=0.005)
    lathe([(r * .9, legs * .8), (r, legs + r * .15), (r, h - r * .5), (r * .9, h - r * .25), (r * .62, h - r * .08), (r * .25, h), (0, h)], (0, 0, 0), mat, seg=22, smooth=40)
    for i in range(bands):
        cyl(r * 1.045, 0.024, (0, 0, legs + r * .15 + (h - legs - r * .8) * i / max(1, bands - 1)), BLACK, seg=22, bevel=0)
    if top:
        cyl(r * .28, .03, (0, 0, h - .012), BLACK, seg=12, bevel=0)
        cyl(r * .13, r * .5, (0, 0, h), BRASS, seg=10, bevel=0)
        ball(r * .18, (0, 0, h + r * .5), BRASS, 10)


def spire(r, h, mat=IRON, ribs=BLACK, tip=0.3, barbs=True):
    """Eight-sided iron spire, ribbed and barbed."""
    cyl(r * 1.08, 0.045, (0, 0, -0.01), BLACK, (0, 0, R(22.5)), seg=8, bevel=0.006)
    cyl(r, h, (0, 0, 0), mat, (0, 0, R(22.5)), seg=8, r2=r * .12, bevel=0)
    for k in range(8):
        a = R(45 * k + 22.5)
        beam((r * math.cos(a), r * math.sin(a), 0), (r * .12 * math.cos(a), r * .12 * math.sin(a), h), max(.008, r * .045), ribs, 5)
        if barbs:
            for t in (0.12, 0.4, 0.68):
                q = r * (1 - .88 * t)
                beam((q * math.cos(a), q * math.sin(a), h * t), ((q + r * .2) * math.cos(a), (q + r * .2) * math.sin(a), h * t + r * .24), r * .03, ribs, 4)
    for t in (.3, .58):
        cyl(r * (1 - .88 * t) * 1.05, 0.022, (0, 0, h * t), ribs, (0, 0, R(22.5)), seg=8, bevel=0)
    if tip:
        with at((0, 0, h - .02)):
            needle(tip, r * .2)


def lamp(x, y, h=0.5):
    """Bulkhead lamp in a cage, on a girder."""
    with at((x, y, 0.05)):
        taper(0.09, 0.09, 0.06, (0, 0, 0), ASH, 0.75, bevel=0.005)
        box((0.02, 0.028, h), (0, 0, 0), BLACK, bevel=0)
        for s in (-1, 1):
            box((0.034, 0.006, h), (0, s * 0.014, 0), BLACK, bevel=0)
        side([(0, 0), (.09, .03), (.09, .042), (0, .03)], 0.02, (0, 0, h - .03), BLACK, bevel=0)
        cyl(0.034, 0.02, (0, .085, h), BLACK, seg=10, r2=.02, bevel=0)
        cyl(0.021, 0.045, (0, .085, h - .045), AMBER, seg=8, bevel=0)


def barricade(a, b, h=0.2):
    """Iron spikes raked outwards from a low stone kerb, as along a wall."""
    a, b = Vector((*a, 0.05)), Vector((*b, 0.05))
    d = b - a
    with at((a + b) / 2, math.degrees(math.atan2(d.y, d.x))):
        n = max(2, round(d.length / 0.11))
        side([(-.05, 0), (.05, 0), (.03, .08), (-.03, .08)], d.length, (0, 0, 0), ASH, bevel=0.006)
        box((d.length, .025, .016), (0, 0, .076), BLACK, bevel=0)
        for i in range(n):
            with at((d.length * ((i + .5) / n - .5), 0, .07), tilt=22 if i % 2 else 12):
                spike(h * 1.3, .021, BLACK if i % 4 else ORANGE)


def hanging(w, h):
    """Long banner down a wall, from a bracket."""
    beam((-w * 0.6, 0.035, 0), (w * 0.6, 0.035, 0), 0.007, BLACK, 6)
    for s in (-1, 1):
        beam((s * w * 0.4, 0, 0), (s * w * 0.4, 0.035, 0), 0.005, BLACK, 4)
    poly([(w / 2, 0), (-w / 2, 0), (-w / 2, -h), (0, -h + w * 0.45), (w / 2, -h)][::-1], 0.006, (0, 0.035, 0), "banner", bevel=0)
    poly(star(w * 0.3), 0.01, (0, 0.035, -h * 0.35), "marking", bevel=0)


def flag(x, y, z, h=0.5, turn=0.0):
    with at((x, y, z), turn):
        beam((0, 0, 0), (0, 0, h), 0.009, BLACK, 6)
        cyl(0.014, 0.05, (0, 0, h), BLACK, seg=4, r2=0.001, bevel=0)
        poly([(0.01, 0.0), (0.32, 0.04), (0.23, 0.09), (0.32, 0.15), (0.01, 0.19)], 0.006, (0, 0, h - 0.22), "banner", bevel=0)


def funnel(r, h, mat=BLACK):
    """Plain riveted smoke pipe with a collar."""
    lathe([(r * 1.3, 0), (r * 1.25, 0.03), (r, 0.05), (r, h * 0.9), (r * 1.18, h * 0.92), (r * 1.18, h), (r * 0.85, h)], (0, 0, 0), mat, seg=16)
    cyl(r * 0.84, 0.008, (0, 0, h - 0.004), "soot", seg=14, bevel=0)
    for z in (0.35, 0.65):
        cyl(r * 1.06, 0.014, (0, 0, h * z), mat, seg=16, bevel=0)


def platform(x, y, r):
    """Iron landing stage with the federation's star."""
    with at((x, y, 0)):
        cyl(r, 0.04, (0, 0, 0.045), BLACK, (0, 0, R(22.5)), seg=8, bevel=0.006)
        cyl(r * 0.92, 0.008, (0, 0, 0.082), "tread", (0, 0, R(22.5)), seg=8, bevel=0)
        for k in range(8):
            a, b = R(45 * k + 22.5), R(45 * k + 67.5)
            p, q = Vector((r * .9 * math.cos(a), r * .9 * math.sin(a), .092)), Vector((r * .9 * math.cos(b), r * .9 * math.sin(b), .092))
            if k % 2:
                beam(p.lerp(q, .12), p.lerp(q, .88), 0.013, ORANGE, 4)
            cyl(0.024, 0.045, (p.x, p.y, 0.085), BLACK, seg=8, bevel=0)
            cyl(0.015, 0.016, (p.x, p.y, 0.13), AMBER, seg=6, bevel=0)
        poly(star(r * 0.55), 0.006, (0, 0, 0.093), "banner", (R(-90), 0, 0), bevel=0)


def searchlight(turn=0.0):
    """Lamp on a yoke, aimed a little up."""
    cyl(0.05, 0.05, (0, 0, 0), BLACK, seg=10)
    with at((0, 0, 0.05), turn):
        for s in (-1, 1):
            box((0.012, 0.03, 0.1), (s * 0.062, 0, 0), BLACK, bevel=0)
        with at((0, 0, 0.09), tilt=16):
            lathe([(0.03, -0.05), (0.055, -0.03), (0.056, 0.05), (0.05, 0.05)], (0, 0, 0), IRON, FWD, 14)
            cyl(0.05, 0.006, (0, 0.046, 0), "light", FWD, seg=14, bevel=0)


def jib(h, reach, turn, mat=BLACK, cab=ORANGE):
    """Slewing crane: lattice post, cab, arm with a hook."""
    taper(0.34, 0.34, 0.16, (0, 0, 0), ASH, 0.8, c=.05)
    lattice((0, 0, 0.14), (0, 0, h), 0.14, mat, 6, 0.013)
    with at((0, 0, h), turn):
        box((0.24, 0.3, 0.17), (0, -.03, 0), cab, bevel=0.01)
        with at((0, .12, .06)):
            slit(0.13, 0.05, GLASS, False)
        box((0.18, 0.2, 0.15), (0, -0.33, 0.0), IRON, bevel=0.01)
        lattice((0, 0.05, 0.22), (0, reach, 0.34), 0.1, mat, 8, 0.01)
        beam((0, -.05, .17), (0, -.05, .52), .013, mat, 4)
        for y in (-.36, reach * .5, reach * .98):
            beam((0, -.05, .52), (0, y, .15 if y < 0 else .25 + .12 * y / reach), .005, mat, 4)
        beam((0, reach * .95, .32), (0, reach * .95, -.2), .005, "soot", 4)
        box((.06, .05, .08), (0, reach * .95, -.26), ORANGE, bevel=.006)


# --- buildings ------------------------------------------------------------------------

def hq():
    """Command keep in three battered stages under an iron spire, with its boilers and a yard crane."""
    slab(2.3)
    with at((0.5, -0.62, 0.05)):
        W, D, H, B = 1.95, 1.75, 0.74, 0.13
        batter(W, D, H, B, ASH, 0.22)
        with wall(W, D, H, B, 0):                                         # gate between two great fins
            gate(0.52, 0.5)
            for s in (-1, 1):
                with at((s * 0.62, 0, 0.3)):
                    slit(0.24)
        for s in (-1, 1):
            with at((s * 0.41, D / 2, 0)):
                fin(1.12, 0.36, 0.17, 0.4, 0.3)
            for y in (-0.52, 0.0, 0.5):
                with at((s * W / 2, y, 0), -90 * s):
                    fin(0.8, 0.27, 0.15, 0.26, 0.16)
            for x, y in ((-.26, .4), (.24, .4)):
                with wall(W, D, H, B, 1 if s < 0 else 3, x, y):
                    slit(0.2)
        with at((0, 0, H)):                                               # riveted second stage
            batter(1.36, 1.2, 0.5, 0.09, OXIDE, 0.18, foot=False)
            for k, wd in ((0, .62), (1, .56), (2, .62), (3, .56)):
                with wall(1.36, 1.2, 0.5, 0.09, k, 0, 0.06):
                    plating(wd * 1.5, 0.36, 4, 2, OXIDE, seed=k, t=0.018, gap=0.01, alt=IRON, bolt=BLACK)
                    if k:
                        for x in (-.2, .2):
                            with at((x, .02, .2)):
                                porthole(0.062)
            with wall(1.36, 1.2, 0.5, 0.09, 0, 0, 0.27):
                with at((0, 0.03, 0)):
                    emblem(0.17)
            for sx in (-1, 1):
                for sy in (-1, 1):
                    with at((sx * 0.72, sy * 0.65, 0)):
                        taper(0.23, 0.23, 0.2, (0, 0, 0), ASH, 0.8, bevel=.008)
                        with at((0, 0, .19)):
                            needle(0.78, 0.09, IRON)
            with at((0, 0, 0.5)):                                         # bridge and spire
                prism(octagon(.5), 0.09, (0, 0, 0), BLACK, octagon(.54), bevel=.008)
                prism(octagon(.44), 0.2, (0, 0, .09), IRON, octagon(.46), bevel=.006)
                for k in range(8):
                    with at((0, 0, .15), 45 * k):
                        with at((0, .44 * math.cos(R(22.5)) + .012, 0)):
                            slit(.22, .055, hood=False)
                    with at((0, 0, .02), 45 * k + 22.5):
                        with at((0, .5, 0)):
                            side([(-.05, 0), (.03, .02), (.09, .3), (.06, .32), (-.05, .28)], .035, (0, 0, 0), ORANGE if k % 2 else BLACK, bevel=.004)
                prism(octagon(.55), 0.045, (0, 0, .28), BLACK, bevel=.008)
                with at((0, 0, .32)):
                    spire(.45, .98, OXIDE, tip=0)
    for x, l in ((-1.32, .92), (-.8, .92)):                              # boilers, piped to the keep
        with at((x, -1.32, 0.05)):
            boiler(.2, l)
        pipe([(x, -.9, .62), (x, -.9, .86), (-.3, -.9, .86)] if x > -1 else [(x, -.72, .62), (x, -.72, .98), (-.3, -.72, .98)], .035, BRASS, 10)
    for x, y, h in ((-1.05, -1.62, 2.1), (-0.52, -1.62, 1.8)):
        with at((x, y, 0.05)):
            smokestack(.105, h)
    with at((1.74, .35, .05)):
        jib(.85, .85, 35)
    platform(-0.95, 1.08, 0.6)
    lamp(0.05, 0.98); lamp(0.95, 0.98); lamp(-1.8, 0.25)
    barricade((-1.95, -.1), (-1.68, -.6)); barricade((1.2, 1.4), (1.62, 0.85))
    for i, (x, y) in enumerate(((1.28, 0.85), (1.4, 0.72), (1.25, 0.68))):
        drum(x, y, mat=("worn", ORANGE, IRON)[i])
    ammo_box(-1.72, 0.0, 0.05, 0.2, 20, WOOD, BLACK)


def solar():
    """Cells on a riveted frame between two battered piers."""
    slab(0.86)
    with at((0.02, -0.04, 0.05)):
        for s in (-1, 1):
            with at((s * 0.6, -0.06, 0)):
                batter(0.2, 0.32, 0.38, 0.035)
                with at((0, .16, 0)):
                    fin(.36, .1, .1, 0, .04)
                with at((0, 0, .4)):
                    spike(.24, .022)
        beam((-0.55, -0.06, 0.4), (0.55, -0.06, 0.4), 0.026, BRASS, 10)
        with at((0, -0.06, 0.45), tilt=-35):
            for i in range(3):
                for j in range(2):
                    x, y = -0.33 + 0.33 * i, -0.235 + 0.47 * j
                    box((0.31, 0.45, 0.014), (x, y, 0), IRON, bevel=0)
                    box((0.285, 0.425, 0.004), (x, y, 0.013), "solar", bevel=0, uv=2.2)
            for x in (-0.495, -0.165, 0.165, 0.495):
                box((0.026, 0.98, 0.032), (x, 0, -0.008), OXIDE if abs(x) > .3 else BLACK, bevel=0.003)
                rivets((x, -0.45, 0.024), (x, 0.45, 0.024), 12, 0.006, BLACK)
            for y in (-0.48, 0, 0.48):
                box((1.01, 0.024, 0.03), (0, y, -0.008), BLACK, bevel=0.003)
        for x in (-0.3, 0.3):
            beam((x, -0.4, 0), (x, -0.32, 0.6), 0.014, BLACK, 5)
    with at((-0.4, 0.46, 0.05)):
        vat(.085, .26)
    pipe([(-0.31, 0.46, 0.09), (0.2, 0.46, 0.09), (0.2, 0.1, 0.09)], 0.016, BRASS, 8)
    ammo_box(0.4, 0.42, 0.05, 0.17, -20, WOOD, BLACK)


def insulator(h, r=.035):
    lathe([(r, 0), (r * 1.5, h * .1), (r * .7, h * .2), (r * 1.4, h * .32), (r * .6, h * .42), (r * 1.25, h * .54), (r * .5, h * .64), (r * 1.1, h * .75), (r * .4, h * .85), (r * .4, h)], (0, 0, 0), "marking", seg=12)
    ball(r * .8, (0, 0, h), BRASS, 10)


def battery():
    """Accumulators: two rows of copper cells clamped between battered end blocks."""
    slab(0.86)
    with at((0, -0.16, 0.05)):
        box((1.0, 0.56, 0.1), (0, 0, 0), BLACK, bevel=0.01)
        for s in (-1, 1):
            with at((s * .56, 0, 0)):
                batter(.24, .72, .56, .04)
                for y in (-.2, .2):
                    with at((s * .12, y, 0), -90 * s):
                        fin(.52, .14, .1, .16, .05)
        for i in range(3):
            x = -0.27 + 0.27 * i
            for y in (-0.14, 0.14):
                with at((x, y, 0.1)):
                    vat(.118, .46, COPPER if (i + (y > 0)) % 2 else IRON, .04, 3, False)
                    with at((0, 0, .45)):
                        insulator(.2)
            cable((x, -0.14, 0.75), (x, 0.14, 0.75), 0.008, -0.04, BLACK)
            if i < 2:
                cable((x, 0.14, 0.75), (x + 0.27, -0.14, 0.75), 0.008, 0.03, BLACK)
        for z in (.22, .42):                                              # clamps along the front
            box((.9, .025, .035), (0, .28, z), BLACK, bevel=.004)
            bolts((-.4, .292, z + .017), (.4, .292, z + .017), 9, .009, IRON)
        for x in (-.135, .135):
            box((.04, .03, .5), (x, .285, 0), ORANGE, bevel=.005)
    with at((-0.3, 0.48, 0.05)):
        batter(.22, .16, .24, .02, OXIDE, foot=False)
        with wall(.22, .16, .24, .02, 0, 0, .12):
            slit(.1)
    pipe([(-.18, .48, .1), (.1, .48, .1), (.1, .2, .1)], .015, BRASS, 8)
    drum(0.32, 0.44, mat=ORANGE)


def pump():
    """Steam pumps: a boiler and its chimney by a squat engine block, mains running out from the shore."""
    slab(0.86)
    with at((-0.26, -0.26, 0.05)):
        batter(.56, .6, .42, .06, ASH, .06)
        with at((0, 0, .42)):
            with at(turn=0):
                vault(.42, .46, .16, OXIDE, 3, .1)
        for s in (-1, 1):
            with at((s * .17, .3, 0)):
                fin(.4, .13, .09, .16, .07)
        with wall(.56, .6, .42, .06, 0, 0, .2):
            slit(.12)
        for y in (-.12, .12):
            with at((-.28, y, 0), 90):
                fin(.4, .13, .09, .14, .07)
    with at((.3, -.62, .05)):
        boiler(.14, .62, hoops=4)
    with at((0.02, -0.6, 0.05)):
        smokestack(0.075, 1.25)
    for x in (0.02, 0.36):                                              # pumps and mains
        box((0.22, 0.26, 0.06), (x, 0.28, 0.05), ASH, bevel=0.008)
        lathe([(0.03, 0), (0.09, 0.015), (0.09, 0.05), (0.075, 0.06), (0.075, 0.17), (0.09, 0.18), (0.09, 0.21), (0.03, 0.23)], (x, 0.15, 0.2), ORANGE if x > 0.1 else COPPER, FWD, 18)
        for k in range(8):
            a = R(45 * k)
            cyl(0.009, 0.25, (x + 0.08 * math.cos(a), 0.14, 0.2 + 0.08 * math.sin(a)), BLACK, FWD, seg=6, bevel=0)
        pipe([(x, 0.36, 0.18), (x, 0.95, 0.14), (x, 1.5, -0.45)], 0.062, "worn", 14)
        for y in (0.56, 0.84):
            box((0.17, 0.06, 0.11), (x, y, 0.04), ASH, bevel=0.006)
            cyl(0.08, 0.02, (x, y + 0.08, 0.15), BLACK, FWD, seg=14, bevel=0)
        pipe([(x, 0.16, 0.2), (x, 0.06, 0.2), (x, 0.06, 0.42), (.1, 0.02, 0.42), (.05, -.1, .42)] if x < .1 else [(x, .16, .2), (x, .08, .2)], 0.034, BRASS, 10)
    with at((0.19, 0.58, 0.05)):                                          # valve
        beam((0, 0, 0), (0, 0, 0.2), 0.01, BLACK, 6); torus(0.05, 0.008, (0, 0, 0.2), ORANGE, seg=14); beam((-0.05, 0, 0.2), (0.05, 0, 0.2), 0.005, ORANGE, 4)
    lamp(-0.5, 0.3, 0.4)


def mine():
    """Iron headframe over the shaft, a steam winch in a battered block behind."""
    slab(0.86)
    for s in (-1, 1):
        a = [Vector((s * 0.27, 0.3, 0.05)), Vector((s * 0.1, 0.02, 1.02))]
        b = [Vector((s * 0.27, -0.5, 0.05)), Vector((s * 0.1, -0.1, 1.02))]
        for p, q in (a, b):
            beam(p, q, 0.034, OXIDE, 4)
            with at((p.x, p.y, 0.03)):
                taper(0.17, 0.17, 0.12, (0, 0, 0), ASH, .75, bevel=0.008)
        for i in range(5):
            p, q = a[0].lerp(a[1], i / 5), b[0].lerp(b[1], i / 5)
            p1, q1 = a[0].lerp(a[1], (i + 1) / 5), b[0].lerp(b[1], (i + 1) / 5)
            beam(p1, q1, 0.013, BLACK, 4); beam(p, q1, 0.008, BLACK, 4); beam(q, p1, 0.008, BLACK, 4)
    for k in (0.3, 0.6, 0.9):
        for y0, y1 in ((0.3, 0.02), (-0.5, -0.1)):
            x, y, z = 0.27 - 0.17 * k, y0 + (y1 - y0) * k, 0.05 + 0.97 * k
            beam((-x, y, z), (x, y, z), 0.013, BLACK, 4)
    box((0.34, 0.32, 0.05), (0, -0.04, 0.99), ORANGE, bevel=0.006)
    with at((0, -0.04, 1.04)):
        for s in (-1, 1):
            poly([(-.1, 0), (.1, 0), (.02, .17), (-.02, .17)], 0.02, (s * 0.05, 0, 0), IRON, (0, 0, R(90)), bevel=0)
            for y in (-.14, .14):
                with at((s * .15, y, 0)):
                    spike(.24, .016)
        torus(0.13, 0.014, (0, 0, 0.15), BLACK, (0, R(90), 0), 28)
        for k in range(4):
            a = math.pi * k / 4
            beam((0, -0.13 * math.cos(a), 0.15 - 0.13 * math.sin(a)), (0, 0.13 * math.cos(a), 0.15 + 0.13 * math.sin(a)), 0.006, BLACK, 4)
    beam((0, 0.09, 1.18), (0, 0.09, 0.1), 0.005, "soot", 5)
    beam((0, -0.16, 1.2), (0, -0.44, 0.38), 0.005, "soot", 5)
    prism(rect(0.34, 0.34, 0.09), 0.08, (0, 0.09, 0.04), BLACK, bevel=0.01); prism(rect(0.24, 0.24, 0.05), 0.004, (0, 0.09, 0.12), "soot", bevel=0)
    with at((-.08, -0.56, 0.05)):                                          # winch block
        batter(.44, .26, .26, .03, ASH)
        with at((0, 0, .26), 90):
            vault(.2, .36, .1, OXIDE, 3, .07)
        for s in (-1, 1):
            with at((s * .22, 0, 0), -90 * s):
                fin(.24, .09, .09, .12, .04)
    with at((.33, -.5, .05)):
        vat(.11, .44)
        with at((.0, -.16, 0)):
            funnel(.035, .72)
    pipe([(.33, -.5, .53), (.33, -.5, .6), (.1, -.52, .6), (.1, -.52, .34)], .018, BRASS, 8)
    for s in (-1, 1):                                                       # tubs on rails
        beam((0.47 + s * 0.055, -0.3, 0.07), (0.47 + s * 0.055, 0.42, 0.07), 0.008, BLACK, 4)
    for k in range(8):
        box((0.18, 0.03, 0.014), (0.47, -0.27 + 0.09 * k, 0.05), WOOD, bevel=0)
    for y in (0.24, -0.06):
        with at((0.47, y, 0.1)):
            prism(rect(0.13, 0.2, 0.02), 0.12, (0, 0, 0), "worn", rect(0.18, 0.24, 0.02), bevel=0.004)
            ore_pile(0.09, 0.06, (0, 0, 0.09), 8)
            for sx in (-1, 1):
                for sy in (-0.06, 0.06):
                    cyl(0.03, 0.016, (sx * 0.055, sy, 0), BLACK, (0, R(90), 0), seg=10, bevel=0)
    ore_pile(0.2, 0.16, (-0.48, 0.2, 0.05), 5); lamp(-0.46, -0.2, 0.4)


def steelworks():
    """Two bell furnaces and a rank of chimneys beside a low, armoured casting hall."""
    slab(2.3)
    with at((1.0, -0.35, 0.05)):
        W, D, H, B = 1.2, 2.1, .5, .08
        batter(W, D, H, B, ASH, .08)
        with at((0, 0, H + .02)):
            vault(W - 2 * B, D - 2 * B, .36, OXIDE, 6, .16, alt=IRON)
            for y in (-.55, 0, .55):                                       # glowing roof vents
                with at((0, y, .33)):
                    box((.34, .3, .1), (0, 0, 0), BLACK, bevel=.006)
                    for s in (-1, 1):
                        box((.01, .24, .05), (s * .172, 0, .025), "furnace", bevel=0)
                    taper(.42, .38, .06, (0, 0, .1), IRON, .7, bevel=.005)
        for s in (-1, 1):
            for i, y in enumerate((-.88, -.44, 0, .44, .88)):
                with at((s * W / 2, y, 0), -90 * s):
                    fin(.62, .24, .14, .24, .1)
                if i < 4:
                    with wall(W, D, H, B, 1 if s < 0 else 3, (y + .22) * (1 if s < 0 else -1), .2):
                        slit(.2, .09, "furnace")
        with wall(W, D, H, B, 0):
            gate(.5, .4)
        for s in (-1, 1):
            with at((s * .42, D / 2, 0)):
                fin(.78, .28, .16, .3, .12)
    with at((-.45, .12, .05)):
        kiln(.6, 2.2, BRICK, 4, 0)
        ring = [(.5 * math.cos(R(45 * k)), .5 * math.sin(R(45 * k))) for k in range(9)]
        walkway(ring, 1.02, .11, BLACK, BLACK, sides=(-1,))
        with at((.42, .5, 0)):
            ladder(1.0, .08, BLACK, True)
    with at((-1.32, -.72, .05)):
        kiln(.42, 1.75, ASH, 4, 45)
    pipe([(-.45, .12, 1.8), (-.45, -.5, 1.55), (-.45, -1.1, 1.55), (-.45, -1.1, .3)], .07, COPPER, 14)
    pipe([(-1.32, -.72, 1.35), (-1.0, -1.1, 1.2), (-.45, -1.1, 1.2)], .05, COPPER, 12)
    with at((-.45, -1.1, .05)):
        vat(.2, .62, IRON)
    for x, y, h in ((-.05, -1.55, 2.05), (-.5, -1.62, 1.85), (-.95, -1.55, 1.65)):
        with at((x, y, 0.05)):
            smokestack(.1, h)
    pipe([(.1, -.15, .5), (.3, -.15, .5), (.3, -.35, .5), (.5, -.35, .5)], .045, BRASS, 10)
    a, b = Vector((-1.6, 0.95, 0.2)), Vector((-0.8, 0.42, 1.12))              # skip hoist
    d = b - a
    with at(a, math.degrees(math.atan2(d.y, d.x)), lean=-math.degrees(math.atan2(d.z, math.hypot(d.x, d.y)))):
        lattice((0, 0, 0), (d.length, 0, 0), 0.17, BLACK, 9, 0.012)
        prism(rect(0.24, 0.16), 0.13, (d.length * 0.45, 0, 0.06), ORANGE, bevel=0.006)
    with at((-1.6, .95, .05)):
        batter(.46, .46, .18, .03, ASH)
    ore_pile(0.2, 0.16, (-1.6, 0.95, 0.22), 3); ore_pile(0.28, 0.2, (-1.12, 1.25, 0.05), 4)
    for i in range(3):
        for j in range(3 - i):
            box((0.075, 0.6, 0.07), (0.1 + 0.09 * j + 0.045 * i, 1.2, 0.05 + 0.074 * i), IRON, bevel=0.005)
    lamp(0.4, 1.55); lamp(1.62, .98)
    barricade((-1.98, .3), (-1.98, -.3))


def relay_mast(h, s):
    """Riveted iron mast on raking stays, claws like thorns round the lens."""
    k = 0.1 * s
    if h > k + 0.06:
        cyl(0.095 * s, 0.045 * s, (0, 0, -h - 0.015), BLACK, seg=8, bevel=0.006)
        n = h - k
        cyl(0.046 * s, n, (0, 0, -h), OXIDE, seg=10, r2=0.026 * s, bevel=0)
        for t in (.3, .62, .95):
            cyl((0.046 - .02 * t) * s * 1.25, 0.024 * s, (0, 0, -h + n * t), BRASS if t < .9 else BLACK, seg=10, bevel=0)
        pipe([(0.052 * s, 0, -h), (0.034 * s, 0, -k - .02)], 0.008 * s, COPPER, 6)
        for j in range(4):
            with at((0, 0, -h), 90 * j + 45):
                side([(.03 * s, 0), (.115 * s, -.03), (.105 * s, .03 * s), (.045 * s, min(.24 * s, n * .55)), (.03 * s, min(.24 * s, n * .55))], 0.02 * s, (0, 0, 0), ORANGE, bevel=0.002)
    cyl(0.045 * s, 0.035 * s, (0, 0, -k - 0.015 * s), BLACK, seg=8, r2=0.07 * s, bevel=0.003)
    ball(0.055 * s, (0, 0, 0), "relay", 16)
    for j in range(4):
        with at((0, 0, -k), 90 * j + 45):
            side([(.05 * s, 0), (.074 * s, 0), (.1 * s, .09 * s), (.086 * s, .17 * s), (.03 * s, .3 * s), (.07 * s, .165 * s), (.08 * s, .09 * s)], 0.018 * s, (0, 0, 0), BLACK, bevel=0)


def relay():
    """Iron pylon on battered feet, its lens held in a claw at z = 1.92."""
    cyl(0.5, 0.36, (0, 0, -0.3), ROCK, (0, 0, R(30)), seg=6, bevel=0.015)
    cyl(0.47, 0.03, (0, 0, 0.05), BLACK, (0, 0, R(30)), seg=6, bevel=0.006)
    for k in range(4):
        with at((0, 0, .07), 90 * k + 45):
            with at((0, .17, 0)):
                fin(.42, .17, .11, 0, .08)
    legs = [(R(90 * k + 45), 0.26) for k in range(4)]
    levels = [(0.3, .74), (0.62, 0.56), (0.95, 0.42), (1.3, 0.31), (1.7, 0.24)]
    for (z0, k0), (z1, k1) in zip(levels, levels[1:]):
        for i, (a, r) in enumerate(legs):
            b = legs[(i + 1) % 4][0]
            p, q = Vector((r * k0 * math.cos(a), r * k0 * math.sin(a), z0)), Vector((r * k1 * math.cos(a), r * k1 * math.sin(a), z1))
            p2, q2 = Vector((r * k0 * math.cos(b), r * k0 * math.sin(b), z0)), Vector((r * k1 * math.cos(b), r * k1 * math.sin(b), z1))
            beam(p, q, 0.022, OXIDE, 4); beam(p, q2, 0.008, BLACK, 4); beam(p2, q, 0.008, BLACK, 4); beam(q, q2, 0.011, BLACK, 4)
    pipe([(0.0, 0, 0.07), (0.0, 0, 1.7)], 0.024, COPPER, 8)
    for z in (.7, 1.0, 1.3, 1.55):
        cyl(.038, .025, (0, 0, z), BLACK, seg=10, bevel=0)
    prism(octagon(.11), 0.07, (0, 0, 1.67), BLACK, octagon(.16), bevel=0.008)
    ball(0.085, (0, 0, 1.92), "relay", 18)
    torus(.115, .012, (0, 0, 1.78), BRASS, seg=20)
    for k in range(4):
        with at((0, 0, 1.72), 90 * k):
            side([(.1, 0), (.15, 0), (.19, .14), (.17, .27), (.07, .5), (.125, .27), (.14, .15)], .024, (0, 0, 0), BLACK, bevel=.003)
        with at((0, 0, 1.72), 90 * k + 45):
            with at((0, .14, 0), tilt=-25):
                spike(.2, .014, ORANGE)


def barracks():
    """Bunker for a company: battered walls, an armoured vault and a watch turret."""
    slab(0.86)
    with at((-.04, -0.3, 0.05)):
        W, D, H, B = 1.1, .58, .34, .06
        batter(W, D, H, B, ASH, .06)
        with at((.12, 0, H + .02), 90):
            vault(D - 2 * B, .74, .2, OXIDE, 5, .1, alt=IRON)
        with wall(W, D, H, B, 0, .12):
            gate(.24, .26)
        for x in (-.09, .33):
            with at((x, D / 2, 0)):
                fin(.42, .15, .1, .2, .08)
        with wall(W, D, H, B, 0, .44, .17):
            slit(.09)
        for y in (-.14, .14):
            with at((W / 2, y, 0), -90):
                fin(.36, .13, .1, .16, .08)
        with at((-.36, 0, 0)):                                            # turret
            batter(.4, .42, .62, .045, OXIDE, .05, foot=False)
            with wall(.4, .42, .62, .045, 0, 0, .4):
                emblem(.085)
            for k in (0, 1, 2):
                with wall(.4, .42, .62, .045, k, 0, .55):
                    slit(.16, .035, hood=False)
            for s in (-1, 1):
                with at((s * .13, .21, 0)):
                    fin(.5, .12, .08, .14, .05)
            with at((0, 0, .64)):
                spire(.19, .36, OXIDE, tip=.36, barbs=False)
    with at((.42, -.6, .05)):
        funnel(.045, .82, OXIDE)
    sandbags([(-0.62, 0.22), (-0.42, 0.44), (-0.2, 0.52)]); sandbags([(0.62, 0.22), (0.42, 0.44), (0.2, 0.52)])
    for s in (-1, 1):
        lamp(s * 0.3, 0.3, 0.34)
    flag(-0.6, 0.0, 0.05, 0.95, 20)


def factory():
    """Vehicle works: one great armoured door in a battered front, fins and copper vats down the flanks."""
    slab(2.3)
    with at((0, -0.62, 0.05)):
        W, D, H, B = 2.7, 1.66, .8, .12
        batter(W, D, H, B, ASH, .12)
        with at((0, 0, H + .02)):                                         # roof: a broad vault between two gangways
            vault(1.62, D - 2 * B - .04, .42, OXIDE, 5, .2, alt=IRON)
            for s in (-1, 1):
                with at((s * 1.0, 0, 0)):
                    for y in (-.45, -.05, .35):
                        with at((0, y, 0)):
                            taper(.2, .26, .14, (0, 0, 0), IRON, .8)
                            with at((0, 0, .14)):
                                fan(.075, BLACK)
        with at((0, D / 2 - .1, 0)):                                      # portal
            prism(rect(1.62, .5, .05), .96, (0, -.05, 0), IRON, [(x * .97, y * .8 - .03) for x, y in rect(1.62, .5, .05)], bevel=.012)
            with at((0, .2, 0), tilt=1.5):
                w, h = 1.2, .72
                poly([(w / 2 + .07, 0), (w / 2 + .07, h - .12), (w / 2 - .1, h + .07), (-w / 2 + .1, h + .07), (-w / 2 - .07, h - .12), (-w / 2 - .07, 0)], .1, (0, 0, 0), BLACK, bevel=.012)
                poly([(w / 2, 0), (w / 2, h - .14), (w / 2 - .12, h), (-w / 2 + .12, h), (-w / 2, h - .14), (-w / 2, 0)], .03, (0, .045, 0), "soot", bevel=0)
                for i in range(6):                                       # the door: heavy riveted leaves, lifting
                    z, q = .008 + .115 * i, w - .03 - (.2 if i == 5 else 0)
                    box((q, .04, .105), (0, .062, z), OXIDE if i % 5 else ORANGE, bevel=.005)
                    bolts((-q / 2 + .04, .082, z + .052), (q / 2 - .04, .082, z + .052), 13, .009, BLACK)
                for x in (-.4, 0, .4):
                    box((.05, .055, .56), (x, .066, 0), BLACK, bevel=.005)
                for x in (-.3, .3):
                    with at((x, .085, .5)):
                        slit(.14, .035, hood=False)
            with at((0, .165, .84)):
                emblem(.13)
                for s in (-1, 1):
                    with at((s * .42, .0, -.01)):
                        box((.4, .03, .035), (0, .02, 0), AMBER, bevel=0)
                        side([(0, 0), (.09, -.02), (.09, 0), (0, .05)], .46, (0, 0, .045), BLACK, bevel=.004)
        for s in (-1, 1):
            with at((s * .84, D / 2 + .0, 0)):
                fin(1.12, .36, .2, .42, .2)
            with at((s * 1.12, D / 2, 0)):
                with at(tilt=8):
                    with at((0, .0, .28)):
                        slit(.18, .06)
                    with at((0, .01, .7)):
                        hanging(.15, .32)
            for y in (-.62, -.12, .38):                                   # flanks
                with at((s * W / 2, y, 0), -90 * s):
                    fin(.86, .28, .16, .3, .14)
            for y in (-.37, .13):
                with at((s * (W / 2 + .1), y, 0)):
                    vat(.13, .6)
                    pipe([(0, 0, .66), (0, 0, .78), (-s * .3, 0, .78)], .022, BRASS, 8)
    for x, h in ((-.75, 2.05), (-.4, 1.85), (.75, 1.7)):
        with at((x, -1.66, 0.05)):
            smokestack(.11, h)
    for s in (-1, 1):                                                     # rails out of the door
        beam((s * 0.3, 0.3, 0.06), (s * 0.3, 1.6, 0.06), 0.014, BLACK, 4)
    box((1.15, 0.9, 0.008), (0, 0.72, 0.05), "tread", bevel=0)
    for s in (-1, 1):
        box((.05, .9, .01), (s * .6, .72, .05), ORANGE, bevel=0)
    with at((-1.5, 0.75, 0.05)):
        jib(.8, .8, -55)
    with at((1.42, .42, .05)):
        boiler(.15, .7, hoops=4)
    lamp(-.8, 1.45); lamp(.8, 1.45)
    for i, (x, y) in enumerate(((-1.05, 1.2), (-1.18, 1.1), (-1.02, 1.05))):
        drum(x, y, mat=("worn", ORANGE, IRON)[i])


def aircraft_factory():
    """Armoured hangar bent from plate over iron ribs, with a battered control tower."""
    slab(2.3)
    c = (-0.35, -0.65)
    pts = [(1.06, 0), (1.03, .42), (.86, .86), (.5, 1.2), (0, 1.34), (-.5, 1.2), (-.86, .86), (-1.03, .42), (-1.06, 0)]
    big = lambda k: [(x * k, z * k) for x, z in pts]
    with at((*c, 0.05)):
        poly(big(1.0) + big(0.945)[::-1], 1.9, (0, 0, 0), OXIDE, bevel=0)
        poly(big(0.95), 0.05, (0, -0.92, 0), IRON, bevel=0)
        for i, y in enumerate((-0.94, -0.47, 0.0, 0.47, 0.94)):                 # ribs, spiked at their joints
            poly(big(1.05) + big(0.92)[::-1], 0.08 if i < 4 else 0.16, (0, y, 0), BLACK, bevel=0.008)
            for j, (x, z) in enumerate(pts[1:-1]):
                a = math.degrees(math.atan2(x, z * .8))
                if j != 0 and j != 6:
                    with at((x * 1.04, y, z * 1.04), lean=a):
                        spike(.24 if j == 3 else .14, .018 if j == 3 else .014)
            for s in (-1, 1):
                with at((s * 1.06, y, 0), -90 * s):
                    fin(.52, .26, .15, 0, .06)
        for i, y in enumerate((-.705, -.235, .235, .705)):                    # plates between
            for j, (p, q) in enumerate(zip(pts, pts[1:])):
                p, q = Vector((p[0], y, p[1])), Vector((q[0], y, q[1]))
                m, e = (p + q) / 2, q - p
                n = Vector((m.x, 0, m.z)).normalized()
                n = (n - e.normalized() * n.dot(e.normalized())).normalized()
                box((e.length * .88, .34, .022), m - n * .002, (IRON if (i * 3 + j) % 7 == 2 else OXIDE), (0, math.atan2(n.x, n.z), 0), bevel=.005)
        with at((0, 1.03, 1.16)):
            emblem(.17)
        for s in (-1, 1):                                                       # door leaves run back at the sides
            poly([(s * x, z) for x, z in ((1.0, 0), (.99, .4), (.84, .82), (.68, .98), (.68, 0))][::s], .04, (0, .84, 0), IRON, bevel=.006)
            box((.05, .05, .96), (s * .69, .85, 0), ORANGE, bevel=.005)
        box((1.9, 1.86, 0.012), (0, 0, 0.0), "tread", bevel=0)
        for y in (-0.5, 0.0, 0.5):
            beam((-0.86, y, 0.86), (0.86, y, 0.86), 0.02, BLACK, 5)
            box((0.3, 0.06, 0.03), (0, y, 0.8), AMBER, bevel=0)
        for s in (-1, 1):
            box((0.2, 0.6, 0.13), (s * 0.78, -0.2, 0), WOOD, bevel=0.006); box((0.12, 0.2, 0.08), (s * 0.78, -0.1, 0.13), "worn", bevel=0.005)
        facet([(-0.75, [(.02, .2), (.03, .26), (.02, .3)]), (-0.2, [(.06, .14), (.1, .24), (.05, .33)]), (0.2, [(.1, .1), (.14, .22), (.09, .34)]), (0.45, [(.06, .12), (.09, .2), (.05, .28)])], IRON, 0)
    platform(-0.35, 1.18, 0.6)
    with at((1.34, -0.25, 0.05)):                                                # control tower
        W, H, B = .56, 1.05, .1
        batter(W, W, H, B, ASH, .06)
        for k in range(4):
            with at(turn=90 * k):
                with at((0, W / 2, 0)):
                    fin(.8, .2, .12, 0, .1) if k != 0 else None
        with wall(W, W, H, B, 0):
            gate(.2, .28)
            for z in (.55, .78):
                with at((0, 0, z)):
                    slit(.16)
        with at((0, 0, H)):
            prism(octagon(.24), .1, (0, 0, 0), BLACK, octagon(.34), bevel=.008)
            prism(octagon(.29), .17, (0, 0, .1), IRON, octagon(.32), bevel=.006)
            for k in range(8):
                with at((0, 0, .145), 45 * k):
                    with at((0, .285, 0), tilt=-8):
                        slit(.15, .07, hood=False)
            prism(octagon(.37), .04, (0, 0, .27), ORANGE, octagon(.35), bevel=.008)
            with at((0, 0, .31)):
                spire(.27, .42, OXIDE, tip=.55, barbs=False)
    with at((1.34, -1.0, .05)):                                                    # wireless dish
        batter(.4, .4, .3, .05, ASH)
        with at((0, 0, .32)):
            aerial(.24, COPPER)
    for i, y in enumerate((0.42, 0.86)):
        with at((1.12, y, 0.24), -90):
            vessel(0.14, 0.62, (COPPER, ORANGE)[i], 3)
            for q in (0.14, 0.48):
                box((0.22, 0.06, 0.12), (0, q, -0.19), ASH, bevel=0.006)
    lamp(0.5, 1.6); lamp(-1.6, 0.8)
    ammo_box(0.72, 0.62, 0.05, 0.2, 12, WOOD, BLACK); ammo_box(0.72, 0.62, 0.15, 0.18, 35, WOOD, BLACK)


def shipyard():
    """Battered blocks either side of the slip, plate shop behind, an iron gantry over all."""
    slab(2.3)
    import alliance
    alliance.slip(BLACK, WOOD, WOOD, BLACK)
    with at((0, -1.2, 0.05)):
        W, D, H, B = 2.4, .84, .52, .09
        batter(W, D, H, B, ASH, .1)
        with at((0, 0, H + .02), 90):
            vault(D - 2 * B, W - .5, .3, OXIDE, 7, .16, alt=IRON)
        with wall(W, D, H, B, 0):
            gate(.62, .44)
        for s in (-1, 1):
            with at((s * .5, D / 2, 0)):
                fin(.86, .3, .18, .34, .14)
            with at((s * 1.0, D / 2, 0)):
                fin(.62, .22, .14, .22, .1)
            with wall(W, D, H, B, 0, s * .76, .24):
                slit(.2)
            with at((s * W / 2, 0, 0), -90 * s):
                fin(.62, .24, .16, .24, .12)
    for x, h in ((-.62, 1.8), (.62, 1.6)):
        with at((x, -1.72, 0.05)):
            smokestack(.1, h)
    for s in (-1, 1):                                                            # travelling gantry
        x = s * 1.0
        for y in (0.12, 0.88):
            beam((x, y, 0.08), (x, 0.5 + (y - 0.5) * 0.4, 1.42), 0.034, OXIDE, 4)
            box((0.13, 0.18, 0.09), (x, y, 0.05), IRON, bevel=0.008)
        for k in range(4):
            t, u = k / 4, (k + 1) / 4
            p = lambda q, z: Vector((x, 0.5 + q * (0.38 - 0.228 * z), 0.08 + 1.34 * z))
            beam(p(-1, t), p(1, u), 0.01, BLACK, 4); beam(p(1, t), p(-1, u), 0.01, BLACK, 4); beam(p(-1, u), p(1, u), 0.012, BLACK, 4)
        beam((x, -0.6, 0.075), (x, 1.5, 0.075), 0.018, BLACK, 4)
        for y in (.37, .63):
            with at((x, y, 1.6)):
                spike(.3, .02)
        with at((s * 1.55, .15, .05)):                                           # store blocks, coloured hatches on top
            batter(.46, .7, .42, .05, ASH, .04)
            taper(.32, .54, .05, (0, 0, .44), ORANGE, .85, bevel=.006)
            with at((s * .23, 0, 0), -90 * s):
                fin(.42, .14, .13, .18, .06)
            with wall(.46, .7, .42, .05, 0, 0, .2):
                slit(.18)
    lattice((-1.2, 0.5, 1.5), (1.2, 0.5, 1.5), 0.18, BLACK, 14, 0.015)
    with at((0.28, 0.5, 1.58)):
        box((0.28, 0.28, 0.16), (0, 0, 0), ORANGE, bevel=0.01)
        with at((0, 0.14, 0.05)):
            slit(.17, .05, GLASS, False)
        taper(.32, .32, .06, (0, 0, .16), BLACK, .6)
        for q in (-0.03, 0.03):
            beam((q, 0, 0), (q, 0, -0.72), 0.004, "soot", 4)
        box((0.1, 0.05, 0.06), (0, 0, -0.78), IRON, bevel=0.006)
    facet([(-.55, [(.1, .24), (.2, .32), (.22, .46)]), (-.1, [(.12, .21), (.24, .32), (.25, .47)]), (.45, [(.1, .21), (.21, .32), (.22, .48)]), (.95, [(.03, .24), (.09, .34), (.1, .5)]), (1.12, [(.004, .3), (.008, .4), (.01, .53)])], IRON, 0)
    for y in (-0.3, 0.1, 0.5):
        box((0.56, 0.06, 0.14), (0, y, 0.1), WOOD, bevel=0.005)
        for s in (-1, 1):
            beam((s * 0.38, y, 0.08), (s * 0.23, y, 0.42), 0.015, WOOD, 4)
    ammo_box(-1.3, 0.75, 0.05, 0.22, 10, WOOD, BLACK); drum(-1.5, 0.72, mat=ORANGE); drum(1.35, .8, mat=COPPER)
    for s in (-1, 1):
        lamp(s * 0.88, 3.3, 0.42)
    lamp(-1.35, 1.1); lamp(1.35, 1.1)


def depot():
    """Magazine under an armoured lid, shells and crates in the yard, a hand crane."""
    slab(0.86)
    with at((-0.3, -0.26, 0.05)):
        W, D, H, B = .62, .52, .34, .06
        batter(W, D, H, B, ASH, .05)
        with at((0, 0, H + .02), 90):
            vault(D - 2 * B, W - 2 * B, .16, OXIDE, 4, .12)
        with wall(W, D, H, B, 0):
            gate(.24, .24)
        for s in (-1, 1):
            with at((s * .21, D / 2, 0)):
                fin(.4, .14, .1, .18, .07)
            with at((s * W / 2, -.04, 0), -90 * s):
                fin(.34, .12, .1, .14, .07)
    with at((0.36, -0.32, 0.05)):                                               # shells, standing on a rack
        box((0.52, 0.3, 0.035), (0, 0, 0), BLACK, bevel=0.004)
        for k in range(5):
            for j in range(3):
                x, y = -0.2 + 0.1 * k, -0.095 + 0.095 * j
                cyl(0.038, 0.17, (x, y, 0.035), BRASS, seg=12, bevel=0)
                lathe([(0.038, 0), (0.03, 0.07), (0, 0.13)], (x, y, 0.205), ORANGE if (k + j) % 4 == 0 else BLACK, seg=12)
        for z in (0.08, 0.17):
            railing([(-.26, .15), (.26, .15)], z - 0.12, 0.12, BLACK)
    for x, y, z, s, t in ((-0.52, 0.28, 0.05, 0.24, 10), (-0.26, 0.34, 0.05, 0.24, -8), (-0.4, 0.31, 0.17, 0.22, 25)):
        ammo_box(x, y, z, s, t, WOOD, BLACK)
    with at((0.14, 0.42, 0.05), -60):
        taper(0.22, 0.22, 0.1, (0, 0, 0), ASH, .8, bevel=0.008)
        lattice((0, 0, 0.08), (0, 0, 0.62), 0.09, OXIDE, 5, 0.009)
        lattice((0, -0.1, 0.62), (0, 0.42, 0.74), 0.07, BLACK, 5, 0.007)
        beam((0, 0.4, 0.72), (0, 0.4, 0.34), 0.004, "soot", 4)
        ammo_box(0, 0.4, 0.23, 0.17, 0, WOOD, BLACK)
    for i, (x, y) in enumerate(((0.5, 0.14), (0.58, 0.02), (0.42, 0.04))):
        drum(x, y, mat=(ORANGE, "worn", IRON)[i])
    lamp(-0.62, 0.08, 0.42)


def academy():
    """Laboratory tower in tiers, ringed with needles; culture vats, a coil mast and their boiler."""
    slab(2.3)
    with at((-0.42, -0.45, 0.05)):
        tier = lambda r, h, z, b, m: prism(octagon(r), h, (0, 0, z), m, octagon(r - b), bevel=.014)
        tier(1.16, .1, 0, .03, ROCK); tier(1.1, .5, 0, .1, ASH)
        prism(octagon(1.03), .055, (0, 0, .48), BLACK, bevel=.008)
        prism(octagon(.98), .02, (0, 0, .525), IRON, bevel=.004)
        tier(.8, .5, .53, .08, OXIDE)
        prism(octagon(.75), .05, (0, 0, 1.01), BLACK, bevel=.008)
        prism(octagon(.71), .02, (0, 0, 1.05), IRON, bevel=.004)
        tier(.54, .34, 1.05, .05, IRON)
        prism(octagon(.55), .05, (0, 0, 1.37), BLACK, octagon(.58), bevel=.008)
        cs = math.cos(R(22.5))
        for k in range(8):
            with at(turn=45 * k):
                with at((0, 1.1 * cs, 0), tilt=10.5):
                    if k == 0:
                        gate(.34, .38)
                    else:
                        for x in (-.2, .2):
                            with at((x, 0, .26)):
                                slit(.17)
                with at((0, .8 * cs, .53), tilt=8.5):
                    if k % 2:
                        with at((0, 0, .1)):
                            plating(.42, .3, 2, 2, OXIDE, seed=k, alt=IRON, bolt=BLACK)
                    elif k == 0:
                        with at((0, .004, .27)):
                            emblem(.13)
                    else:
                        with at((0, 0, .22)):
                            slit(.3, .07)
                with at((0, .54 * cs, 1.05), tilt=7.5):
                    with at((0, 0, .14)):
                        slit(.24, .1, hood=False)
            with at(turn=45 * k + 22.5):
                with at((0, 1.06, 0)):
                    fin(.56, .22, .13, 0, .1, ORANGE if k % 2 else IRON)
                with at((0, .98, .58)):
                    needle(.86 if k % 2 else .66, .085, IRON)
                side([(0, .52), (1.0, .52), (.98, .57), (.86, .62), (.74, .8), (.72, .98), (.6, .98)], .04, (0, 0, 0), BLACK, bevel=.005)      # flying braces
                with at((0, .7, 1.05)):
                    spike(.26, .02)
        lathe([(.5, 0), (.53, .08), (.51, .2), (.42, .34), (.27, .46), (.16, .54), (.12, .6)], (0, 0, 1.41), COPPER, seg=32)       # copper cap, under the relay
        for k in range(8):
            a = R(45 * k + 22.5)
            q = [(.5, 0), (.53, .08), (.51, .2), (.42, .34), (.27, .46), (.16, .54), (.12, .6)]
            for p, e in zip(q, q[1:]):
                beam((p[0] * 1.01 * math.cos(a), p[0] * 1.01 * math.sin(a), 1.41 + p[1]), (e[0] * 1.01 * math.cos(a), e[0] * 1.01 * math.sin(a), 1.41 + e[1]), .015, BLACK, 5)
    for i, y in enumerate((-1.05, -.6, -.15)):                                     # culture vats
        with at((1.35, y, .05)):
            taper(.4, .4, .16, (0, 0, 0), ASH, .85, c=.06)
            cyl(.13, .36, (0, 0, .2), AMBER, seg=18, bevel=0)
            for z in (.16, .54):
                cyl(.16, .06, (0, 0, z), BLACK, seg=18, bevel=.006)
            for k in range(6):
                a = R(60 * k)
                beam((.145 * math.cos(a), .145 * math.sin(a), .2), (.145 * math.cos(a), .145 * math.sin(a), .56), .01, BRASS, 6)
            lathe([(.15, 0), (.14, .05), (.08, .1), (0, .12)], (0, 0, .6), COPPER, seg=16)
            pipe([(0, 0, .7), (0, 0, .82), (-.42, 0, .82), (-.42, 0, 0)], .022, BRASS, 8)
    with at((1.12, 0.78, 0.05)):                                                   # coil mast
        batter(.5, .5, .24, .05, ASH, .08)
        for k in range(4):
            with at(turn=90 * k + 45):
                with at((0, .22, 0)):
                    fin(.26, .13, .08, .12, .06)
        lattice((0, 0, 0.24), (0, 0, 1.25), 0.17, BLACK, 7, 0.013)
        for z, r in ((0.7, .2), (0.86, .19), (1.02, .18), (1.18, .17)):
            torus(r, 0.018, (0, 0, z), COPPER, seg=24)
            for k in range(4):
                a = R(90 * k + 45)
                beam((0.05 * math.cos(a), 0.05 * math.sin(a), z), (r * math.cos(a), r * math.sin(a), z), 0.007, BLACK, 4)
        with at((0, 0, 1.25)):
            needle(.45, .08)
    cable((1.12, 0.78, 1.22), (.1, 0.1, 1.1), 0.007, 0.1, BLACK)
    for s, x, y in ((1, -1.55, -1.05), (1, -1.25, -1.45)):
        with at((x, y, .05)):
            smokestack(.075, 1.25 if y < -1.2 else 1.05)
    lamp(-0.85, 0.95); lamp(0.02, 0.95); lamp(-1.75, 0.3)
    barricade((.45, 1.62), (1.05, 1.45))
    with at((-1.25, 0.98, 0.05)):
        flag(0, 0, 0, 0.9, 15)


# --- units ----------------------------------------------------------------------------

def lantern(r=0.036):
    """Round headlamp in a cage."""
    cyl(r, 0.05, (0, -0.02, 0), BLACK, FWD, seg=14, bevel=0.004)
    cyl(r * 0.8, 0.034, (0, 0, 0), "light", FWD, seg=12, bevel=0)
    for k in range(2):
        a = R(90 * k + 45)
        beam((-r * math.cos(a), 0.037, -r * math.sin(a)), (r * math.cos(a), 0.037, r * math.sin(a)), 0.003, BLACK, 4)


def port(w, h):
    """Small pointed opening with an iron rim."""
    poly(pointed(w * 1.35, h * 1.16), 0.02, (0, 0, -h * 0.03), BLACK, bevel=0)
    poly(pointed(w, h), 0.03, (0, 0, 0), "soot", bevel=0)


def vision(w):
    """Slit behind a riveted visor."""
    box((w + 0.03, 0.03, 0.05), (0, 0, 0), IRON, bevel=0.005)
    box((w, 0.034, 0.014), (0, 0, 0.018), AMBER, bevel=0)


def grille(w, h, n=4):
    """Air intake with pointed openings."""
    box((w, 0.016, h), (0, 0, 0), IRON, bevel=0.004)
    for i in range(n):
        with at((-w / 2 + w * (i + 0.5) / n, 0.009, h * 0.12)):
            poly(pointed(w / n * 0.62, h * 0.78), 0.004, (0, 0, 0), "soot", bevel=0)


def riveted(w, h, nx=4, nz=1, mat=OXIDE, seed=1, alt=None):
    plating(w, h, nx, nz, mat, seed=seed, t=0.016, gap=0.006, alt=alt, bolt=BLACK)


def mcv():
    """Armoured crawler with a works on its back: gun-metal cab, steep roof, two funnels."""
    side([(-.86, .17), (.82, .17), (.9, .26), (.84, .34), (-.86, .34)], 0.46, (0, 0, 0), IRON, bevel=0.01)
    track(0.19, -0.64, 0.62, 0.34, 0.17, 0.35, 7, BLACK, IRON)
    for s in (-1, 1):
        box((0.21, 1.62, 0.025), (s * 0.35, -0.02, 0.365), OXIDE, bevel=0.006)
        for y in (-0.6, -0.2, 0.2, 0.6):
            side([(.0, 0), (.09, .0), (0, -.09)], 0.02, (s * 0.445, y - 0.04, 0.366), BLACK, bevel=0)
        with at((s * 0.17, 0.9, 0.29)):
            lantern(0.042)
        box((0.045, 0.02, 0.045), (s * 0.32, -0.88, 0.38), "beacon", bevel=0.003)
    # cab
    side([(.24, .34), (.84, .34), (.88, .42), (.8, .5), (.68, .72), (.24, .74)], 0.5, (0, 0, 0), OXIDE, bevel=0.01)
    side([(.2, .73), (.72, .71), (.7, .75), (.2, .775)], 0.56, (0, 0, 0), IRON, bevel=0.006)
    with at((0, 0.742, 0.585), tilt=28):
        box((0.44, 0.02, 0.12), (0, 0, 0), IRON, bevel=0.005)
        for x in (-0.145, 0, 0.145):
            box((0.115, 0.024, 0.075), (x, 0, 0.022), GLASS, bevel=0)
    with at((0, 0.868, 0.36)):
        grille(0.24, 0.09, 6)
    for s in (-1, 1):
        with at((s * 0.25, 0.5, 0.4), -90 * s):
            riveted(0.44, 0.13, 3, 1, OXIDE, 3 + s, ORANGE)
        with at((s * 0.251, 0.5, 0.57), -90 * s):
            box((0.17, 0.02, 0.1), (0, 0, 0), IRON, bevel=0.004); box((0.14, 0.024, 0.07), (0, 0, 0.015), GLASS, bevel=0)
    poly(star(0.09), 0.006, (0, 0.46, 0.765), "marking", (R(-92), 0, 0), bevel=0)
    # the works
    with at((0, -0.34, 0.34)):
        box((0.52, 1.0, 0.2), (0, 0, 0), OXIDE, bevel=0.008)
        for s in (-1, 1):
            with at((s * 0.26, 0, 0.02), -90 * s):
                riveted(0.98, 0.17, 5, 1, OXIDE, 6 + s, IRON)
            for y in (-0.485, -0.165, 0.165, 0.485):
                with at((s * 0.26, y, 0), -90 * s):
                    side([(0, 0), (.06, 0), (.06, .05), (.02, .24), (-.03, .25), (-.03, 0)], 0.04, (0, 0, 0), ORANGE if abs(y) > .4 else BLACK, bevel=0.003)
            with at((s * 0.215, 0.44, 0.22)):
                spike(0.16, 0.012)
        for y in (-.4, .1):                                                  # boiler lying along the back
            side([(-.03, 0), (.03, 0), (.03, .12), (-.03, .12)], 0.36, (0, y, 0.19), BLACK, bevel=0.004)
        with at((0, -0.49, 0.36)):
            vessel(0.165, 0.76, COPPER, 5)
        with at((0, -0.5, 0.36), 180):
            cyl(0.1, 0.02, (0, 0, 0), BLACK, FWD, seg=16, bevel=0.003)
            box((0.09, 0.03, 0.045), (0, 0.004, -0.03), "furnace", bevel=0)
        lathe([(.06, 0), (.06, .05), (.035, .08), (0, .09)], (0, -0.2, 0.51), BRASS, seg=14)
        for s in (-1, 1):
            pipe([(s * 0.05, 0.0, 0.5), (s * 0.05, 0.0, 0.56), (s * 0.05, 0.36, 0.56), (s * 0.12, 0.4, 0.4)], 0.013, BRASS, 8)
            with at((s * 0.12, 0.42, 0.2)):
                funnel(0.042, 0.52)


def drone():
    """Riveted iron body under four hooped rotors."""
    facet([(-.24, [(.05, -.05), (.075, .0), (.05, .06)]), (-.1, [(.09, -.085), (.115, .0), (.07, .09)]), (.12, [(.09, -.085), (.115, .0), (.07, .09)]), (.24, [(.05, -.06), (.07, .0), (.045, .05)])], OXIDE, 0.006)
    for y in (-0.1, 0.12):
        facet([(y - .012, [(.095, -.09), (.121, .0), (.075, .095)]), (y + .012, [(.095, -.09), (.121, .0), (.075, .095)])], BLACK, 0)
    with at((0, 0.245, 0)):
        lantern(0.034)
    poly(star(0.05), 0.004, (0, 0.01, 0.092), "marking", (R(-90), 0, 0), bevel=0)
    for s in (-1, 1):
        with at((s * 0.105, 0.01, -0.03), -90 * s, tilt=10):
            grille(0.13, 0.06, 4)
        cyl(0.026, 0.2, (s * 0.07, -0.24, 0.085), IRON, FWD, seg=10, bevel=0.005)
        for y in (0.14, -0.14):
            beam((s * 0.08, y, -0.07), (s * 0.15, y, -0.2), 0.009, BLACK, 5)
        beam((s * 0.15, 0.22, -0.205), (s * 0.15, -0.2, -0.205), 0.011, BLACK, 6)
    with at((0, -0.17, 0.08)):
        funnel(0.018, 0.1)
    for x in (-0.34, 0.34):
        for y in (-0.31, 0.31):
            for dz in (0.03, -0.045):
                beam((x * 0.22, y * 0.36, dz), (x * 0.98, y * 0.98, 0.03), 0.011, BLACK, 5)
            torus(0.208, 0.014, (x, y, 0.05), BLACK, seg=22)
            torus(0.208, 0.007, (x, y, 0.078), ORANGE if y > 0 else IRON, seg=22)
            for k in range(4):
                a = R(90 * k + 45)
                beam((x, y, 0.035), (x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), 0.045), 0.006, BLACK, 4)
            cyl(0.032, 0.05, (x, y, 0.012), IRON, seg=10, bevel=0.004)
    beam((0, 0.12, -0.08), (0, 0.17, -0.17), 0.018, IRON, 8); cyl(0.017, 0.045, (0, 0.17, -0.215), AMBER, seg=8, r2=0.025, bevel=0)


def drone_rotor():
    cyl(0.022, 0.032, (0, 0, -0.01), BLACK, seg=10, bevel=0.003)
    for k in range(4):
        a = R(90 * k)
        box((0.165, 0.04, 0.006), (0.099 * math.cos(a), 0.099 * math.sin(a), 0.003), WOOD, (R(15), 0, a), bevel=0)


def trooper(launcher):
    remap.update(camo="leather", cloth="greatcoat", glass=AMBER, metal=BLACK, hazard=ORANGE, skin="leather", dark=BLACK)
    rifleman(launcher)
    remap.clear()
    prism(rect(0.13, 0.115, 0.03), 0.13, (0, -0.002, 0.105), "greatcoat", rect(0.1, 0.09, 0.024), bevel=0.004)              # coat skirts
    side([(-.043, .262), (-.05, .35), (.03, .362), (.062, .325), (.056, .255)], 0.088, (0, 0, 0), IRON, bevel=0.007)         # breastplate
    poly(star(0.02), 0.004, (0.0, 0.066, 0.31), ORANGE, bevel=0)
    for s in (-1, 1):
        for i in range(3):                                                      # lames over the shoulders
            with at((s * (0.068 + 0.009 * i), -0.004, 0.362 - 0.017 * i), lean=s * (24 + 14 * i)):
                box((0.042, 0.06, 0.013), (0, 0, 0), IRON if i else OXIDE, bevel=0.003)
    lathe([(0.066, 0.0), (0.064, 0.008), (0.046, 0.018), (0.043, 0.034), (0.03, 0.05), (0.0, 0.058)], (0, 0, 0.427), IRON, seg=16)     # kettle hat
    box((0.006, 0.075, 0.012), (0, 0, 0.476), BLACK, bevel=0)
    cyl(0.016, 0.026, (0, 0.03, 0.392), BLACK, FWD, seg=8, bevel=0.002)                                                    # respirator
    for s in (-1, 1):
        box((0.016, 0.01, 0.012), (s * 0.015, 0.035, 0.415), AMBER, bevel=0)
    if not launcher:
        box((0.09, 0.05, 0.1), (0, -0.108, 0.25), "leather", bevel=0.007)
        cyl(0.02, 0.1, (-0.05, -0.108, 0.37), "greatcoat", (0, R(90), 0), seg=8, bevel=0.004)


def rifleman_sf():
    trooper(False)


def rocketeer_sf():
    trooper(True)


def leg():
    remap.update(camo=IRON, cloth="greatcoat", rubber="leather")
    rifleman_leg()
    remap.clear()


def apc():
    """Slab-sided half-track."""
    side([(-.76, .17), (.3, .17), (.34, .3), (.34, .49), (-.7, .49), (-.78, .36)], 0.46, (0, 0, 0), OXIDE, bevel=0.01)
    side([(.3, .16), (.72, .16), (.78, .24), (.76, .36), (.4, .42), (.3, .42)], 0.32, (0, 0, 0), OXIDE, bevel=0.01)            # bonnet
    for s in (-1, 1):
        tyre(s * 0.27, 0.56, 0.16, 0.11, IRON)
        side([(.36, .27), (.42, .355), (.7, .355), (.77, .26), (.74, .26), (.68, .33), (.44, .33), (.39, .27)], 0.12, (s * 0.265, 0, 0), IRON, bevel=0.004)     # wings
        with at((s * 0.235, -0.18, 0.31), -90 * s):
            riveted(1.0, 0.16, 5, 1, OXIDE, 5 + s, ORANGE)
        for y in (-0.5, -0.15, 0.2):
            with at((s * 0.255, y, 0.375), -90 * s):
                box((0.07, 0.012, 0.02), (0, 0, 0), "soot", bevel=0)
        box((0.14, 1.0, 0.02), (s * 0.3, -0.24, 0.29), IRON, bevel=0.004)
        with at((s * 0.12, 0.775, 0.3)):
            lantern(0.032)
        with at((s * 0.162, 0.55, 0.27), -90 * s):
            grille(0.2, 0.09, 5)
        with at((s * 0.1, 0.335, 0.43)):
            vision(0.11)
        box((0.04, 0.02, 0.04), (s * 0.18, -0.755, 0.42), "beacon", bevel=0)
        rivets((s * 0.2, -0.66, 0.492), (s * 0.2, 0.3, 0.492), 15, 0.007, BLACK)
        ammo_box(s * 0.13, -0.56, 0.488, 0.15, 90, WOOD, BLACK)
    track(0.14, -0.58, 0.1, 0.27, 0.13, 0.3, 5, BLACK, IRON, 0.05)
    with at((0, 0.782, 0.19)):
        grille(0.2, 0.14, 5)
    box((0.52, 0.04, 0.05), (0, 0.8, 0.14), BLACK, bevel=0.006)
    for x in (-0.18, 0.18):
        with at((x, -0.68, 0.45)):
            funnel(0.022, 0.24)
    cyl(0.2, 0.02, (0, -0.02, 0.482), BLACK, seg=20, bevel=0.004)
    with at((0, -0.768, 0.2), 180, tilt=5):
        box((0.3, 0.02, 0.2), (0, 0, 0), IRON, bevel=0.005); rivets((-0.12, 0.013, 0.03), (0.12, 0.013, 0.03), 6, 0.007, BLACK); rivets((-0.12, 0.013, 0.17), (0.12, 0.013, 0.17), 6, 0.007, BLACK)
    poly(star(0.075), 0.006, (0, 0.55, 0.402), "marking", (R(-81), 0, 0), bevel=0)


def apc_turret():
    """Eight-sided turret with a heavy machine cannon; muzzle 0.77 forward at z = 0.08."""
    plan = lambda r: [(r * math.cos(R(45 * k + 22.5)), -0.02 + r * math.sin(R(45 * k + 22.5))) for k in range(8)]
    prism(plan(0.175), 0.13, (0, 0, 0), OXIDE, plan(0.15), bevel=0.007)
    prism(plan(0.182), 0.02, (0, 0, 0.0), BLACK, bevel=0)
    for k in range(8):
        with at((0, -0.02, 0), 45 * k):
            rivets((-0.045, 0.158, 0.03), (0.045, 0.158, 0.03), 3, 0.006, BLACK); rivets((-0.04, 0.148, 0.108), (0.04, 0.148, 0.108), 3, 0.006, BLACK)
    prism([(0.055 * math.cos(R(60 * k)) - 0.04, 0.055 * math.sin(R(60 * k)) - 0.06) for k in range(6)], 0.03, (0, 0, 0.13), IRON, bevel=0.004)
    box((0.11, 0.07, 0.11), (0, 0.14, 0.025), IRON, bevel=0.008)
    cyl(0.026, 0.3, (0, 0.17, 0.08), BLACK, FWD, seg=10, bevel=0.003)
    for y in (0.22, 0.28, 0.34, 0.4):
        cyl(0.031, 0.012, (0, y, 0.08), BLACK, FWD, seg=10, bevel=0)
    cyl(0.014, 0.3, (0, 0.46, 0.08), IRON, FWD, seg=8, bevel=0); cyl(0.022, 0.05, (0, 0.72, 0.08), BLACK, FWD, seg=8, bevel=0.003)
    box((0.05, 0.12, 0.09), (0.15, 0.06, 0.05), WOOD, bevel=0.004)
    with at((-0.09, 0.1, 0.13)):
        with at((0, 0, 0.035)):
            lantern(0.026)
    poly(star(0.045), 0.006, (0.05, -0.05, 0.133), "marking", (R(-90), 0, 0), bevel=0)


def tank():
    """High-tracked breakthrough tank, sponsons over the runs, twin exhausts."""
    side([(-.82, .12), (-.86, .3), (-.76, .4), (.36, .4), (.62, .33), (.8, .22), (.74, .12)], 0.52, (0, 0, 0), OXIDE, bevel=0.012)
    track(0.23, -0.64, 0.64, 0.4, 0.2, 0.37, 7, BLACK, IRON)
    for s in (-1, 1):
        side([(-.84, .395), (.74, .395), (.92, .33), (.95, .35), (.76, .425), (-.84, .425)], 0.23, (s * 0.375, 0, 0), IRON, bevel=0.005)
        for i in range(5):                                                       # side plates, with pointed cut-outs
            y = -0.6 + 0.3 * i
            with at((s * 0.482, y, 0.2), -90 * s):
                box((0.285, 0.024, 0.2), (0, 0, 0), (OXIDE, IRON, ORANGE, OXIDE, OXIDE)[i], bevel=0.005)
                rivets((-0.12, 0.014, 0.025), (0.12, 0.014, 0.025), 6, 0.007, BLACK); rivets((-0.12, 0.014, 0.175), (0.12, 0.014, 0.175), 6, 0.007, BLACK)
                if i in (1, 3):
                    with at((0, 0.01, 0.045)):
                        port(0.05, 0.1)
        with at((s * 0.2, 0.79, 0.31)):
            lantern(0.036)
        with at((s * 0.15, -0.62, 0.38), 0):
            funnel(0.036, 0.26)
        cyl(0.05, 0.3, (s * 0.2, -0.84, 0.35), IRON, FWD, seg=12, bevel=0.008)
        box((0.04, 0.02, 0.04), (s * 0.36, -0.86, 0.4), "beacon", bevel=0)
        ammo_box(s * 0.38, -0.55, 0.425, 0.2, 90, WOOD, BLACK)
    with at((0, 0.5, 0.375), tilt=-15):
        box((0.44, 0.24, 0.02), (0, 0, 0), IRON, bevel=0.005); rivets((-0.19, 0.1, 0.022), (0.19, 0.1, 0.022), 8, 0.008, BLACK); rivets((-0.19, -0.1, 0.022), (0.19, -0.1, 0.022), 8, 0.008, BLACK)
        poly(star(0.075), 0.006, (0, 0, 0.024), "marking", (R(-90), 0, 0), bevel=0)
    for k in range(6):                                                           # engine deck
        box((0.3, 0.018, 0.016), (0, -0.36 - 0.035 * k, 0.4), BLACK, (R(28), 0, 0), bevel=0)
    for i in range(3):
        box((0.12, 0.05, 0.05), (-0.15 + 0.15 * i, 0.775, 0.18), BLACK, (R(-40), 0, 0), bevel=0.004)             # spare links
    cyl(0.29, 0.02, (0, -0.06, 0.375), BLACK, seg=24, bevel=0)


def tank_turret():
    """Slab turret with a bustle; muzzle 1.1 forward at z = 0.11."""
    body = [(0.17, 0.22), (-0.17, 0.22), (-0.28, 0.02), (-0.26, -0.26), (-0.16, -0.42), (0.16, -0.42), (0.26, -0.26), (0.28, 0.02)]
    prism(body, 0.2, (0, 0, 0.0), OXIDE, [(x * 0.88, y * 0.92) for x, y in body], bevel=0.01)
    for a, b in zip(body, body[1:] + body[:1]):
        a, b = Vector((*a, 0)), Vector((*b, 0))
        d = b - a
        with at((a + b) / 2, math.degrees(math.atan2(d.y, d.x)) + 180, tilt=8):
            n = max(3, int(d.length / 0.045))
            rivets((-d.length * 0.42, 0.004, 0.03), (d.length * 0.42, 0.004, 0.03), n, 0.007, BLACK)
            rivets((-d.length * 0.38, 0.004, 0.17), (d.length * 0.38, 0.004, 0.17), n, 0.007, BLACK)
    prism([(x * 0.6, y * 0.6 - 0.02) for x, y in body], 0.02, (0, 0, 0.195), IRON, bevel=0.005)
    side([(.18, .02), (.27, .03), (.31, .08), (.31, .14), (.27, .185), (.18, .19)], 0.24, (0, 0, 0), IRON, bevel=0.01)       # mantlet
    cyl(0.055, 0.2, (0, 0.28, 0.11), BLACK, FWD, seg=14, r2=0.046, bevel=0.004)
    cyl(0.036, 0.56, (0, 0.44, 0.11), IRON, FWD, seg=14, bevel=0)
    for y in (0.5, 0.74):
        cyl(0.045, 0.03, (0, y, 0.11), BLACK, FWD, seg=14, bevel=0.003)
    cyl(0.055, 0.12, (0, 0.98, 0.11), BLACK, FWD, seg=8, bevel=0.006)                                                        # brake
    for y in (1.015, 1.055):
        box((0.116, 0.016, 0.05), (0, y, 0.085), "soot", bevel=0)
    with at((-0.1, -0.12, 0.21)):                                                 # cupola
        prism([(0.08 * math.cos(R(45 * k + 22)), 0.08 * math.sin(R(45 * k + 22))) for k in range(8)], 0.07, (0, 0, 0), IRON, bevel=0.005)
        for k in range(8):
            with at((0, 0, 0.032), 45 * k):
                box((0.035, 0.008, 0.016), (0, 0.074, 0), AMBER, bevel=0)
        cyl(0.06, 0.016, (0, 0, 0.07), OXIDE, seg=12, bevel=0.004)
    for s in (-1, 1):
        with at((s * 0.245, -0.12, 0.07), -90 * s, tilt=8):
            box((0.14, 0.022, 0.07), (0, 0, 0), ORANGE, bevel=0.004)
        for k in range(3):
            beam((s * 0.2, 0.1 + 0.035 * k, 0.17), (s * 0.27, 0.13 + 0.035 * k, 0.215), 0.012, BLACK, 7)
    with at((0.13, 0.12, 0.225)):
        lantern(0.032)
    box((0.3, 0.09, 0.11), (0, -0.44, 0.04), WOOD, bevel=0.006)
    for x in (-0.09, 0.09):
        box((0.02, 0.095, 0.115), (x, -0.44, 0.038), BLACK, bevel=0)
    flag(0.15, -0.34, 0.18, 0.42, -90)


def gunboat():
    """Ironclad: ram bow, armoured casemate, one tall funnel."""
    import alliance
    alliance.boat_hull([(-1.12, .2, .14, -.08, .15), (-.95, .26, .2, -.14, .15), (-.3, .29, .2, -.18, .15), (.4, .27, .15, -.18, .16), (.8, .19, .08, -.17, .18), (1.1, .08, .03, -.16, .2), (1.24, .012, .01, -.12, .2)], OXIDE)
    side([(1.05, -.13), (1.34, -.07), (1.3, .02), (1.1, .1)], 0.05, (0, 0, 0), BLACK, bevel=0.006)
    box((0.42, 1.66, 0.012), (0, -0.2, 0.152), WOOD, bevel=0)
    for s in (-1, 1):
        for (y0, w0), (y1, w1) in (((-1.0, .25), (-.3, .29)), ((-.3, .29), (.4, .27)), ((.4, .27), (.8, .19)), ((.8, .19), (1.1, .08))):
            a, b = Vector((s * w0, y0, 0.14)), Vector((s * w1, y1, 0.15 + max(0, y1 - .4) * .06))
            beam(a, b, 0.018, BLACK, 5); beam(a - Vector((s * 0.008, 0, 0.05)), b - Vector((s * 0.012, 0, 0.05)), 0.011, ORANGE, 4)
        rivets((s * 0.27, -0.9, 0.06), (s * 0.275, 0.35, 0.06), 22, 0.007, BLACK)
        railing([(s * 0.2, -1.05), (s * 0.24, -0.62)], 0.155, 0.09, BLACK)
        cyl(0.035, 0.03, (s * 0.12, 0.98, 0.1), BLACK, (0, R(90 * s), 0), seg=10)
    side([(-.62, .15), (.2, .16), (.1, .36), (-.54, .36)], 0.36, (0, 0, 0), OXIDE, bevel=0.01)                                # casemate
    for s in (-1, 1):
        prism([(s * a, b) for a, b in ((.18, .19), (.24, .06), (.24, -.5), (.18, -.61))][::s], 0.205, (0, 0, 0.153), IRON, [(s * a, b) for a, b in ((.18, .1), (.2, .03), (.2, -.46), (.18, -.54))][::s], bevel=0.005)
        for y in (-0.42, -0.22, -0.02):
            with at((s * 0.232, y, 0.185), -90 * s, tilt=11):
                port(0.075, 0.12)
        with at((s * 0.236, -0.22, 0.17), -90 * s, tilt=11):
            rivets((-0.27, 0.004, 0.16), (0.27, 0.004, 0.16), 12, 0.006, BLACK)
    prism([(-.13, .06), (-.13, -.1), (.13, -.1), (.13, .06), (.06, .12), (-.06, .12)][::1], 0.16, (0, 0, 0.36), OXIDE, bevel=0.006)   # bridge
    with at((0, 0.121, 0.43)):
        box((0.1, 0.01, 0.045), (0, 0, 0), AMBER, bevel=0)
    for s in (-1, 1):
        with at((s * 0.097, 0.09, 0.43), -41 * s):
            box((0.07, 0.01, 0.045), (0, 0, 0), AMBER, bevel=0)
        with at((s * 0.131, -0.02, 0.43), -90 * s):
            box((0.1, 0.01, 0.045), (0, 0, 0), AMBER, bevel=0)
    box((0.34, 0.28, 0.02), (0, 0.0, 0.52), IRON, bevel=0.005)
    with at((0, 0.03, 0.54)):
        searchlight(0)
    with at((0, -0.3, 0.35)):
        funnel(0.075, 0.5)
        cyl(0.079, 0.06, (0, 0, 0.36), ORANGE, seg=16, bevel=0)
    for s in (-1, 1):
        cable((s * 0.05, -0.3, 0.78), (s * 0.2, -0.5, 0.37), 0.003, 0, BLACK, 2)
        with at((s * 0.13, -0.42, 0.355)):
            lathe([(0.018, 0), (0.018, 0.08), (0.03, 0.12), (0.034, 0.13), (0.02, 0.13)], (0, 0, 0), IRON, seg=10)
    beam((0, -0.12, 0.52), (0, -0.14, 1.0), 0.009, BLACK, 6); beam((-0.1, -0.13, 0.86), (0.1, -0.13, 0.86), 0.005, BLACK, 4)
    ammo_box(0.1, -0.8, 0.158, 0.16, 90, WOOD, BLACK); ammo_box(-0.1, -0.78, 0.158, 0.16, 80, WOOD, BLACK)
    flag(0, -1.08, 0.15, 0.42, -90)


def gunboat_turret():
    """Drum turret with twin guns; muzzles 0.65 forward at z = 0.12."""
    cyl(0.16, 0.11, (0, 0, -0.02), OXIDE, seg=16, r2=0.145, bevel=0.006)
    cyl(0.166, 0.018, (0, 0, -0.012), BLACK, seg=20, bevel=0)
    cyl(0.14, 0.022, (0, 0, 0.09), IRON, seg=16, r2=0.1, bevel=0)
    for k in range(14):
        a = R(360 / 14 * k)
        ball(0.007, (0.151 * math.cos(a), 0.151 * math.sin(a), 0.066), BLACK, 6)
    box((0.17, 0.06, 0.09), (0, 0.13, 0.0), IRON, bevel=0.008)
    for s in (-1, 1):
        with at((s * 0.045, 0.12, 0.075), tilt=4):
            cyl(0.028, 0.2, (0, 0, 0), BLACK, FWD, seg=12, r2=0.024, bevel=0.003); cyl(0.017, 0.33, (0, 0.18, 0), IRON, FWD, seg=10, bevel=0); cyl(0.024, 0.04, (0, 0.49, 0), BLACK, FWD, seg=10, bevel=0.003)
    cyl(0.04, 0.03, (-0.05, -0.05, 0.108), BLACK, seg=10, bevel=0.004)
    poly(star(0.04), 0.006, (0.05, -0.04, 0.114), "marking", (R(-90), 0, 0), bevel=0)


def helicopter():
    """Heavy riveted gunship: framed glasshouse nose, twin engines, a braced tail."""
    facet([(.36, [(.08, -.17), (.14, -.07), (.09, .1)]), (.1, [(.1, -.19), (.165, -.04), (.11, .15)]), (-.2, [(.1, -.17), (.16, -.02), (.11, .16)]), (-.42, [(.055, -.09), (.095, .03), (.07, .15)]), (-1.12, [(.02, .1), (.038, .16), (.025, .22)]), (-1.22, [(.015, .13), (.025, .17), (.015, .21)])], OXIDE, 0.008)
    nose = [(.36, [(.078, -.165), (.136, -.07), (.088, .096)]), (.55, [(.062, -.14), (.11, -.07), (.066, .035)]), (.68, [(.03, -.1), (.055, -.07), (.032, -.03)])]
    facet(nose, GLASS, 0)
    for s in (-1, 1):                                                            # glazing bars
        for i in range(3):
            for (ya, ra), (yb, rb) in zip(nose, nose[1:]):
                beam((s * ra[i][0], ya, ra[i][1]), (s * rb[i][0], yb, rb[i][1]), 0.007, BLACK, 4)
        for y, r in nose:
            beam((s * r[0][0], y, r[0][1]), (s * r[1][0], y, r[1][1]), 0.007, BLACK, 4); beam((s * r[1][0], y, r[1][1]), (s * r[2][0], y, r[2][1]), 0.007, BLACK, 4)
    for y, r in nose:
        beam((-r[2][0], y, r[2][1]), (r[2][0], y, r[2][1]), 0.007, BLACK, 4)
    side([(-.32, .12), (.14, .13), (.1, .2), (-.04, .235), (-.28, .19)], 0.13, (0, 0, 0), IRON, bevel=0.008)
    cyl(0.032, 0.1, (0, 0, 0.21), BLACK, seg=10, r2=0.022)
    for s in (-1, 1):
        cyl(0.055, 0.34, (s * 0.135, -0.27, 0.15), IRON, FWD, seg=12, bevel=0.01)
        for y in (-0.2, -0.05):
            cyl(0.059, 0.016, (s * 0.135, y, 0.15), BLACK, FWD, seg=12, bevel=0)
        cyl(0.04, 0.005, (s * 0.135, 0.069, 0.15), "soot", FWD, seg=12, bevel=0)
        pipe([(s * 0.135, -0.27, 0.15), (s * 0.14, -0.35, 0.15), (s * 0.2, -0.4, 0.17)], 0.024, BLACK, 8)
        for y in (-0.14, 0.04, 0.22):
            with at((s * 0.158, y, -0.03), -90 * s, tilt=6):
                box((0.15, 0.014, 0.09), (0, 0, -0.02), ORANGE if y == 0.04 else OXIDE, bevel=0.003); rivets((-0.06, 0.009, -0.008), (0.06, 0.009, -0.008), 4, 0.006, BLACK); rivets((-0.06, 0.009, 0.056), (0.06, 0.009, 0.056), 4, 0.006, BLACK)
        box((0.32, 0.14, 0.02), (s * 0.3, -0.02, -0.045), IRON, (0, R(4 * s), 0), bevel=0.004)                    # stub wing on struts
        beam((s * 0.14, -0.02, 0.09), (s * 0.42, -0.02, -0.035), 0.009, BLACK, 5)
        for x in (0.26, 0.4):
            cyl(0.04, 0.26, (s * x, -0.17, -0.1), BLACK, FWD, seg=12, bevel=0.004)
            for k in range(5):
                a = R(72 * k)
                lathe([(0.01, 0), (0.008, 0.02), (0, 0.035)], (s * x + 0.022 * math.cos(a), 0.088, -0.1 + 0.022 * math.sin(a)), ORANGE, FWD, 6)
        beam((s * 0.09, 0.24, -0.15), (s * 0.17, 0.26, -0.22), 0.011, BLACK, 6); cyl(0.03, 0.024, (s * 0.17 - 0.012, 0.26, -0.225), "rubber", (0, R(90), 0), seg=12)
        beam((s * 0.06, -0.42, 0.03), (s * 0.028, -1.05, 0.105), 0.008, BLACK, 4)
    beam((0, -0.95, 0.12), (0, -1.0, 0.0), 0.009, BLACK, 5); cyl(0.022, 0.018, (-0.009, -1.0, 0.0), "rubber", (0, R(90), 0), seg=10)
    side([(-1.02, .2), (-1.16, .18), (-1.26, .32), (-1.24, .52), (-1.13, .5), (-1.04, .32)], 0.026, (0, 0, 0), ORANGE, bevel=0.005)
    poly(star(0.05), 0.032, (0, -1.15, 0.38), "marking", (0, 0, R(90)), bevel=0)
    box((0.44, 0.12, 0.014), (0, -0.98, 0.17), OXIDE, bevel=0.003)
    cyl(0.018, 0.07, (0, -1.13, 0.3), BLACK, (0, R(90), 0), seg=10)
    cyl(0.045, 0.09, (0, 0.36, -0.185), BLACK, FWD, seg=12, bevel=0.005); cyl(0.014, 0.32, (0, 0.43, -0.185), IRON, FWD, seg=8, bevel=0)
    for y in (0.5, 0.56, 0.62):
        cyl(0.02, 0.01, (0, y, -0.185), BLACK, FWD, seg=8, bevel=0)
    cyl(0.021, 0.04, (0, 0.72, -0.185), BLACK, FWD, seg=8, bevel=0)


def helicopter_rotor():
    cyl(0.05, 0.03, (0, 0, -0.01), BLACK, seg=12, bevel=0.004); cyl(0.028, 0.035, (0, 0, 0.02), IRON, seg=10, r2=0.016, bevel=0)
    for k in range(4):
        with at((0, 0, 0.003), 90 * k + 20):
            beam((0, 0, 0), (0.26, 0, 0), 0.013, BLACK, 6)
            box((0.64, 0.078, 0.01), (0.54, 0, -0.005), IRON, (R(4), 0, 0), bevel=0)
            box((0.09, 0.08, 0.012), (0.76, 0, -0.006), ORANGE, (R(4), 0, 0), bevel=0)


def helicopter_tail_rotor():
    cyl(0.02, 0.022, (-0.011, 0, 0), BLACK, (0, R(90), 0), seg=10, bevel=0)
    for k in range(4):
        a = R(90 * k)
        box((0.006, 0.034, 0.165), (0, 0.015 * -math.sin(a), 0.015 * math.cos(a)), IRON, (a, 0, 0), bevel=0)


def gatling():
    """Battered bastion; the gun turns on top of it at z = 0.42."""
    slab(0.86)
    prism(octagon(0.56), 0.09, (0, 0, 0.04), ROCK, octagon(0.52), bevel=0.012)
    prism(octagon(0.5), 0.29, (0, 0, 0.08), ASH, octagon(0.37), bevel=0.01)
    prism(octagon(0.4), 0.05, (0, 0, 0.345), IRON, bevel=0.008)
    cyl(0.28, 0.035, (0, 0, 0.39), IRON, seg=20, bevel=0.006)
    for k in range(4):
        with at((0, 0, 0.05), 90 * k + 45):
            with at((0, 0.42, 0)):
                fin(0.3, 0.18, 0.13, 0.2, 0.1)
        with at(turn=90 * k):
            with at((0, 0.462, 0.08), tilt=22):
                with at((0, 0, 0.11)):
                    slit(0.15, 0.04, hood=False)
    with at((-0.5, -0.34, 0.05)):
        vat(0.085, 0.32)
    pipe([(-0.5, -0.34, 0.1), (-0.34, -0.26, 0.1), (-0.3, -0.2, 0.2)], 0.016, BRASS, 8)
    ammo_box(0.52, 0.28, 0.05, 0.2, 40, WOOD, BLACK); ammo_box(-0.5, 0.32, 0.05, 0.2, -30, WOOD, BLACK)
    bag_wall((0.1, -0.62), (0.5, -0.45), 2, 0.05)


def gatling_turret():
    """Armoured shield and a rotary gun; muzzle 0.8 forward at z = 0.2."""
    cyl(0.25, 0.05, (0, 0, 0), BLACK, seg=20, bevel=0.006)
    for s in (-1, 1):
        side([(-.2, .04), (.14, .04), (.18, .2), (.1, .3), (-.1, .3)], 0.035, (s * 0.12, 0, 0), IRON, bevel=0.006)
        prism([(s * a, b) for a, b in ((.075, .2), (.24, .1), (.25, .125), (.08, .235))][::s], 0.34, (0, 0, 0.05), OXIDE, bevel=0.005)        # shield wings
        with at((s * 0.164, 0.165, 0.05), -31 * s):
            rivets((-0.07, 0.022, 0.03), (0.07, 0.022, 0.03), 4, 0.008, BLACK); rivets((-0.07, 0.022, 0.31), (0.07, 0.022, 0.31), 4, 0.008, BLACK)
            box((0.12, 0.012, 0.05), (0, 0.019, 0.16), ORANGE, bevel=0)
    box((0.17, 0.03, 0.09), (0, 0.215, 0.3), OXIDE, bevel=0.005)
    cyl(0.095, 0.3, (0, -0.16, 0.2), IRON, FWD, seg=16, bevel=0.01)
    for y in (-0.12, 0.08):
        cyl(0.101, 0.025, (0, y, 0.2), BLACK, FWD, seg=16, bevel=0)
    for k in range(6):
        a = R(60 * k)
        cyl(0.018, 0.62, (0.048 * math.cos(a), 0.15, 0.2 + 0.048 * math.sin(a)), IRON, FWD, seg=8, bevel=0)
    for y in (0.3, 0.52, 0.74):
        cyl(0.075, 0.028, (0, y, 0.2), BLACK, FWD, seg=14, bevel=0.003)
    box((0.12, 0.13, 0.13), (0, -0.04, 0.28), WOOD, bevel=0.006)
    for y in (-0.08, 0.0):
        box((0.125, 0.018, 0.135), (0, y, 0.278), BLACK, bevel=0)
    with at((0.17, -0.02, 0.3)):
        lantern(0.034)


def nest():
    """Ring of bags between timber posts, iron plates to the front. No slab: soldiers stand on the ground."""
    for a, b, m, t in nest_sides(0.66):
        bag_wall(a, b, 5)
        for p in (a, b):
            box((0.07, 0.07, 0.42), (p.x * 1.06, p.y * 1.06, -0.06), WOOD, (0, 0, t), bevel=0.006)
            cyl(0.03, 0.16, (p.x * 1.06, p.y * 1.06, 0.355), BLACK, (0, 0, t + R(45)), seg=4, r2=0.001, bevel=0)
    for a, b, m, t in list(nest_sides(0.745))[1:3]:
        with at((m.x, m.y, -0.02), math.degrees(t) + 180):
            riveted((b - a).length * 0.86, 0.27, 3, 1, IRON, 4, ORANGE)
    ammo_box(0.0, 0.42, 0.0, 0.17, 20, WOOD, BLACK); ammo_box(0.19, 0.36, 0.0, 0.16, -25, WOOD, BLACK)
    flag(0.62, -0.42, 0.0, 0.85)


MODELS = {
    "hq": hq, "solar": solar, "battery": battery, "pump": pump, "mine": mine, "steelworks": steelworks, "relay": relay, "barracks": barracks, "factory": factory, "aircraft_factory": aircraft_factory,
    "shipyard": shipyard, "academy": academy, "supply_depot": depot, "mcv": mcv, "drone": drone, "drone_rotor":
    drone_rotor, "rifleman": rifleman_sf, "rifleman_leg": leg, "rocketeer": rocketeer_sf, "apc": apc, "apc_turret":
    apc_turret, "tank": tank, "tank_turret": tank_turret, "gunboat": gunboat, "gunboat_turret": gunboat_turret,
    "helicopter": helicopter, "helicopter_rotor": helicopter_rotor, "helicopter_tail_rotor": helicopter_tail_rotor,
    "gatling": gatling, "gatling_turret": gatling_turret, "nest": nest,
}
MODELS = masted(MODELS, relay_mast)
