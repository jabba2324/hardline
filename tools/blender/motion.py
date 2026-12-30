"""The infantry's body and how it moves: motion capture put on a human body, with
both hands on a weapon. Writes assets/data/men.bin, which src/men.rs plays.

    python3 tools/blender/motion.py          # after tools/blender/fetch_sources.sh

Only numpy. In here lengths are metres, Y is up, the man faces +Z and his left is
+X; `write` turns him to face -Z and shrinks him to the game's units.
"""
import gzip
import json
import os
import struct
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mocap import Take

SOURCES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sources")
SCALE = 0.2644               # metres to the game's units (infantry is drawn 1.6 times that)
FPS = 30

# Name, parent, the joints in the capture that it stands for: the first one leads.
JOINTS = [
    ("Hips", None, "Hips LHipJoint RHipJoint"), ("Spine", "Hips", "Spine LowerBack"), ("Chest", "Spine", "Spine1"), ("Neck", "Chest", "Neck Neck1"),
    ("Head", "Neck", "Head"),
    ("LClav", "Chest", "LeftShoulder"), ("LArm", "LClav", "LeftArm"), ("LFore", "LArm", "LeftForeArm"),
    ("LHand", "LFore", "LeftHand LeftFingerBase LeftHandFinger1 LThumb"),
    ("RClav", "Chest", "RightShoulder"), ("RArm", "RClav", "RightArm"), ("RFore", "RArm", "RightForeArm"),
    ("RHand", "RFore", "RightHand RightFingerBase RightHandFinger1 RThumb"),
    ("LThigh", "Hips", "LeftUpLeg"), ("LShin", "LThigh", "LeftLeg"), ("LFoot", "LShin", "LeftFoot LeftToeBase"),
    ("RThigh", "Hips", "RightUpLeg"), ("RShin", "RThigh", "RightLeg"), ("RFoot", "RShin", "RightFoot RightToeBase"),
    ("Gun", "RHand", ""),
]
NAMES = [j[0] for j in JOINTS]
J = {n: i for i, n in enumerate(NAMES)}
PARENT = [-1 if p is None else J[p] for _, p, _ in JOINTS]
GRIP = 0.075                 # from the wrist to the middle of the fist

# Where the left hand and the muzzle are on each weapon, from the pistol grip, and
# where it rests on the shoulder. `right` and `left` are which way the fingers go
# from the wrist and which way the palm faces; `men.glove` bends the fingers round
# what is there.
PISTOL = ((0.15, -0.45, 0.9), (1.0, 0.0, 0.0))
UNDER = ((-0.95, 0.3, 0.2), (0.3, 0.95, 0.0))
UPRIGHT = ((-0.1, -0.1, 0.98), (-1.0, 0.0, 0.0))
WEAPONS = {
    "rifle": dict(right=PISTOL, left=UNDER, fore=(0.0, 0.052, 0.3), butt=(0.0, 0.035, -0.29), muzzle=(0.0, 0.075, 0.66)),
    "launcher": dict(right=PISTOL, left=UPRIGHT, fore=(0.05, 0.02, 0.26), butt=(0.02, 0.075, -0.16), muzzle=(0.02, 0.15, 0.68)),
    # Held low before the body, and worked rather than fired.
    "tool": dict(right=PISTOL, left=UNDER, fore=(0.0, 0.03, 0.22), butt=(0.0, 0.03, -0.2), muzzle=(0.0, 0.03, 0.5)),
    # In the right fist only; it is thrown.
    "grenade": dict(right=((0.0, 0.0, 1.0), (1.0, 0.0, 0.0)), left=UNDER, fore=(0.0, 0.0, 0.0), butt=(0.0, 0.0, 0.0), muzzle=(0.0, 0.12, 0.0)),
    # Fired from the hip.
    "hose": dict(right=PISTOL, left=UNDER, fore=(0.0, 0.04, 0.34), butt=(0.0, 0.03, -0.2), muzzle=(0.0, 0.05, 0.74)),
    "pistol": dict(right=PISTOL, left=UNDER, fore=(0.0, 0.0, 0.0), butt=(0.0, 0.0, 0.0), muzzle=(0.0, 0.07, 0.3)),
    # A tube carried on the shoulder, and set down to fire: men.rs puts it on the ground.
    "mortar": dict(right=PISTOL, left=UPRIGHT, fore=(0.05, 0.02, 0.26), butt=(0.02, 0.075, -0.16), muzzle=(0.02, 0.15, 0.5)),
    # A weapon in place of each forearm.
    "heavy": dict(right=((0.0, 0.0, 1.0), (1.0, 0.0, 0.0)), left=UNDER, fore=(0.0, 0.0, 0.0), butt=(0.0, 0.0, 0.0), muzzle=(0.0, 0.0, 0.0)),
    "bundle": dict(right=((0.0, 0.0, 1.0), (1.0, 0.0, 0.0)), left=UNDER, fore=(0.0, 0.0, 0.0), butt=(0.0, 0.0, 0.0), muzzle=(0.0, 0.12, 0.0)),
}
# These only add to what is done with a rifle, and hold one the same way.
RIFLES = {"sniper": (0.0, 0.075, 0.98), "jet": (0.0, 0.075, 0.66), "commando": (0.0, 0.075, 0.62)}
WEAPONS |= {n: WEAPONS["rifle"] | dict(muzzle=m) for n, m in RIFLES.items()}
ONE_HANDED = {"grenade", "pistol", "heavy", "bundle"}


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def rot(axis, degrees):
    a = np.radians(degrees)
    x, y, z = unit(np.array(axis, float))
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


def between(a, b):
    """The shortest rotation from direction a to b."""
    a, b = unit(np.asarray(a, float)), unit(np.asarray(b, float))
    axis = np.cross(a, b)
    if np.linalg.norm(axis) < 1e-6:
        return np.eye(3)
    return rot(axis, np.degrees(np.arctan2(np.linalg.norm(axis), a @ b)))


def frame(forward, up):
    """The rotation that takes +Z to `forward` and +Y as near as can be to `up`."""
    z = unit(np.array(forward, float))
    x = unit(np.cross(np.array(up, float), z))
    return np.stack([x, np.cross(z, x), z], axis=1)


def quat(m):
    """Matrices to x, y, z, w."""
    m = np.asarray(m)
    out = np.empty(m.shape[:-2] + (4,))
    for i in np.ndindex(m.shape[:-2]):
        r = m[i]
        k = np.array([[r[0, 0] - r[1, 1] - r[2, 2], 0, 0, 0], [r[0, 1] + r[1, 0], r[1, 1] - r[0, 0] - r[2, 2], 0, 0],
                      [r[0, 2] + r[2, 0], r[1, 2] + r[2, 1], r[2, 2] - r[0, 0] - r[1, 1], 0],
                      [r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1], r[0, 0] + r[1, 1] + r[2, 2]]])
        out[i] = np.linalg.eigh(k)[1][:, -1]
    return out


def matrix(q):
    x, y, z, w = np.moveaxis(np.asarray(q), -1, 0)
    return np.stack([np.stack([1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], -1),
                     np.stack([2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], -1),
                     np.stack([2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)], -1)], -2)


def mix(a, b, k):
    """Blend matrices, k of the way to b."""
    p, q = quat(a), quat(b)
    q = np.where((p * q).sum(-1, keepdims=True) < 0, -q, q)
    return matrix(unit(p + (q - p) * k))


class Body:
    """MakeHuman's body: `verts`, `quads`, `weights` (vertex x joint), and `rest`, the
    joints' places. Arms hang at 45 degrees; hands are closed round something."""

    def __init__(self):
        path = lambda f: os.path.join(SOURCES, f)
        verts, faces = [], []
        for line in open(path("base.obj")):
            if line.startswith("v "):
                verts.append([float(v) for v in line.split()[1:4]])
            elif line.startswith("f "):
                faces.append([int(w.split("/")[0]) - 1 for w in line.split()[1:]])
        v = np.array(verts)
        for name, k in (("caucasian-male-young", 1.0), ("universal-male-young-averagemuscle-averageweight", 0.45), ("universal-male-young-maxmuscle-averageweight", 0.55)):
            for line in gzip.open(path(name + ".target.gz"), "rt"):
                if line.strip() and line[0] != "#":
                    i, *d = line.split()
                    v[int(i)] += k * np.array([float(x) for x in d])
        groups = json.load(open(path("basemesh_vertex_groups.json")))
        self.rig = json.load(open(path("rig.cmu_mb.json")))
        middle = lambda cube: np.mean([v[i] for a, b in groups[cube] for i in range(a, b + 1)], axis=0)
        body = groups["body"][0][1] + 1
        v = v / 10
        lowest = v[:body, 1].min()
        end = lambda bone, which: middle(self.rig[bone][which]["cube_name"]) * [1, 1, 1] - [0, lowest, 0] if "cube_name" in self.rig[bone][which] else None
        ends = lambda: {b: (end(b, "head"), end(b, "tail")) for b in self.rig}
        self.ends = ends()
        v[:, 1] -= lowest
        self.verts = v[:body]
        self.quads = [f for f in faces if max(f) < body]
        raw = json.load(open(path("weights.cmu_mb.json")))["weights"]
        fine = np.zeros((body, len(self.rig)))
        order = list(self.rig)
        for b, rows in raw.items():
            for i, w in rows:
                if i < body:
                    fine[i, order.index(b)] += w
        fine /= np.maximum(fine.sum(1, keepdims=True), 1e-9)
        self.rest = np.array([self.ends[c.split()[0]][0] if c else (0, 0, 0) for _, _, c in JOINTS])
        self.palm = {}
        for s, side in (("L", "Left"), ("R", "Right")):
            self.close(fine, order, s, side)
        self.weights = np.zeros((body, len(JOINTS)))
        for k, (_, _, c) in enumerate(JOINTS):
            for b in c.split():
                self.weights[:, k] += fine[:, order.index(b)]
        # A little larger than life, to read from above.
        for part, k in (("Head", 1.08), ("LHand", 1.18), ("RHand", 1.18)):
            c = self.rest[J[part]]
            self.verts += (self.verts - c) * (k - 1) * self.weights[:, J[part], None]
        f = self.palm["R"]
        self.rest[J["Gun"]] = self.rest[J["RHand"]] + f[0] * GRIP + f[1] * 0.03

    def close(self, fine, order, s, side):
        """Bend the fingers round, and note which way they and the palm point."""
        wrist, base, tip = self.ends[side + "Hand"][0], self.ends[side + "HandFinger1"][0], self.ends[side + "HandFinger1"][1]
        thumb = self.ends[s + "Thumb"]
        f = unit(base - wrist)
        t = unit(thumb[1] - thumb[0])
        t = unit(t - f * (t @ f))
        p = np.cross(f, t) if s == "L" else np.cross(t, f)
        self.palm[s] = (f, p)
        axis = np.cross(f, p)
        out = self.verts.copy()
        moved = np.zeros(3)
        first, second = rot(axis, 62), rot(axis, 135)
        middle = base + first @ (tip - base) * 0.42
        knuckle = base + (tip - base) * 0.42
        bent = lambda q: base + (q - base) @ first.T
        far = lambda q: middle + (q - knuckle) @ second.T
        w = fine[:, order.index(side + "HandFinger1")] + fine[:, order.index(side + "FingerBase")] * 0.0
        along = (self.verts - base) @ f
        k = np.clip((along - 0.012) / 0.02, 0, 1)[:, None]
        m = np.clip((along - 0.42 * np.linalg.norm(tip - base) + 0.01) / 0.02, 0, 1)[:, None]
        to = self.verts * (1 - k) + (bent(self.verts) * (1 - m) + far(self.verts) * m) * k
        out += (to - self.verts) * w[:, None]
        w = fine[:, order.index(s + "Thumb")][:, None]
        out += ((thumb[0] + (self.verts - thumb[0]) @ rot(axis, 30).T @ rot(f, 72 if s == "L" else -72).T) - self.verts) * w
        self.verts = out


class Motion:
    """A row of poses: each joint's rotation in the world, and where the hips are."""

    def __init__(self, body, rots, hips):
        self.body, self.rots, self.hips = body, rots, hips

    def places(self):
        pos = np.zeros(self.rots.shape[:2] + (3,))
        for j, p in enumerate(PARENT):
            pos[:, j] = self.hips if p < 0 else pos[:, p] + (self.rots[:, p] @ (self.body.rest[j] - self.body.rest[p]))
        return pos

    def skin(self, i, verts=None, weights=None):
        """The body, or anything else that hangs on the same joints, in pose i."""
        verts = self.body.verts if verts is None else verts
        weights = self.body.weights if weights is None else weights
        pos, out = self.places()[i], np.zeros_like(verts)
        for j in range(len(JOINTS)):
            on = weights[:, j] > 0
            out[on] += ((verts[on] - self.body.rest[j]) @ self.rots[i, j].T + pos[j]) * weights[on, j, None]
        return out

    def settle(self, each=False, depth=0.03):
        """Put it on the ground: `each` frame, or by the lowest of them all."""
        arms = [J[a + b] for a in "LR" for b in ("Arm", "Fore", "Hand")]      # they find their place later
        rest = self.body.weights[:, arms].sum(1) < 0.1
        low = np.array([self.skin(i, self.body.verts[rest], self.body.weights[rest])[:, 1].min() for i in range(len(self.hips))]) - depth
        if each:
            pad = np.pad(low, 3, mode="edge")
            low = np.convolve(pad, np.ones(7) / 7, mode="valid")
        else:
            low = np.percentile(low, 5)
        self.hips[:, 1] -= low
        return self

    def loop(self, fade):
        """Make the end run into the beginning, using the first `fade` frames for it."""
        k = np.linspace(0, 1, fade + 2)[1:-1]
        k = k * k * (3 - 2 * k)
        r, h = self.rots[fade:].copy(), self.hips[fade:].copy()
        r[-fade:] = mix(r[-fade:], self.rots[:fade], k[:, None, None])
        h[-fade:] += (self.hips[:fade] - h[-fade:]) * k[:, None]
        return Motion(self.body, r, h)


def retarget(body, name, span=None, step=4, mirror=False):
    """Put a take on the body, facing +Z on average."""
    t = Take(os.path.join(SOURCES, name + ".bvh"), step)
    lo, hi = span or (0, len(t.pos))
    src_rest = t.rest()
    flip = np.diag([-1.0, 1, 1])
    leg = lambda p, a, b, c: np.linalg.norm(p[a] - p[b]) + np.linalg.norm(p[b] - p[c])
    k = leg(body.rest, J["LThigh"], J["LShin"], J["LFoot"]) / leg(src_rest, *(t.joint(n) for n in ("LeftUpLeg", "LeftLeg", "LeftFoot")))
    swap = lambda n: n.replace("Left", "#").replace("Right", "Left").replace("#", "Right") if mirror else n
    tail = {"LClav": "LArm", "LArm": "LFore", "LFore": "LHand", "RClav": "RArm", "RArm": "RFore", "RFore": "RHand",
            "LThigh": "LShin", "LShin": "LFoot", "RThigh": "RShin", "RShin": "RFoot"}
    lead = {n: c.split()[0] for n, _, c in JOINTS if c}
    rots, firsts = np.zeros((hi - lo, len(JOINTS), 3, 3)), {}
    for j, (n, _, c) in enumerate(JOINTS):
        if not c:
            continue
        src = t.joint(swap(lead[n]))
        r = t.rot[lo:hi, src]
        # The two bodies stand differently at rest: bring ours to theirs first.
        first = np.eye(3)
        if n in tail or n in ("LFoot", "RFoot"):
            if n in tail:
                there = src_rest[t.joint(swap(lead[tail[n]]))] - src_rest[src]
                here = body.rest[J[tail[n]]] - body.rest[j]
            else:
                toe = ("Left" if n[0] == "L" else "Right") + "ToeBase"
                there = src_rest[t.joint(swap(toe))] - src_rest[src]
                here = body.ends[toe][0] - body.rest[j]
            if mirror:
                there = flip @ there
            first = between(here, there)
        if n in ("LHand", "RHand"):
            first = firsts[PARENT[j]]
        if mirror:
            r = flip @ r @ flip
        firsts[j] = first
        rots[:, j] = r @ first
    hips = t.pos[lo:hi, 0] * k
    if mirror:
        hips = hips * [-1, 1, 1]
    return Motion(body, rots, hips)


def face(m, yaw=0.0, by="Hips"):
    """Turn the whole motion so that it faces (or, by "way", travels) along +Z, then by `yaw`."""
    if by == "way":
        d = m.hips[-1] - m.hips[0]
    else:
        d = unit(m.rots[:, J[by], :, 2].mean(0) * [1, 0, 1])
    r = rot((0, 1, 0), yaw - np.degrees(np.arctan2(d[0], d[2])))
    return Motion(m.body, r @ m.rots, m.hips @ r.T)


def bend(root, target, a, b, pole):
    """Where the elbow or knee goes for the limb to reach the target."""
    d = target - root
    far = min(np.linalg.norm(d), (a + b) * 0.999)
    d = unit(d)
    along = (a * a - b * b + far * far) / (2 * far)
    side = np.asarray(pole, float) - d * (np.asarray(pole, float) @ d)
    return root + d * along + unit(side) * np.sqrt(max(a * a - along * along, 0)), root + d * far


def reach(m, i, limb, target, pole, twist=None):
    """Bend an arm (shoulder, elbow, wrist) or leg so that its end is at `target`."""
    up, low, end = (J[n] for n in limb)
    rest, pos = m.body.rest, m.places()[i]
    a, b = np.linalg.norm(rest[low] - rest[up]), np.linalg.norm(rest[end] - rest[low])
    elbow, wrist = bend(pos[up], target, a, b, pole)
    base = m.rots[i, PARENT[up]] if twist is None else twist
    was = base @ (rest[low] - rest[up])
    m.rots[i, up] = between(was, elbow - pos[up]) @ base
    was = m.rots[i, up] @ (rest[end] - rest[low])
    m.rots[i, low] = between(was, wrist - elbow) @ m.rots[i, up]


def hold(m, i, weapon, grip, aim, elbows=((0.55, -1, 0), (-0.55, -1, 0)), k=1.0):
    """Put both hands on the weapon: its grip at `grip`, turned by `aim`."""
    before = m.rots[i].copy()
    fore = grip + aim @ np.array(WEAPONS[weapon]["fore"])
    for s, at, fingers, palm, pole in (
            ("R", grip, *WEAPONS[weapon]["right"], elbows[1]),
            ("L", fore, *WEAPONS[weapon]["left"], elbows[0])):
        f, p = m.body.palm[s]
        to = aim @ frame(fingers, palm)
        r = to @ frame(f, p).T
        hand = J[s + "Hand"]
        reach(m, i, (s + "Arm", s + "Fore", s + "Hand"), at - r @ (f * GRIP + p * 0.03), pole)
        m.rots[i, hand] = r
    m.rots[i, J["Gun"]] = aim
    if k < 1:
        arms = [J[s + n] for s in "LR" for n in ("Arm", "Fore", "Hand")] + [J["Gun"]]
        m.rots[i, arms] = mix(before[arms], m.rots[i, arms], k)


def fist(m, i=None, weapon="grenade"):
    """What is held in the right fist alone goes wherever that goes."""
    f, p = m.body.palm["R"]
    hold = frame(f, p) @ frame(*WEAPONS[weapon]["right"]).T
    i = slice(None) if i is None else i
    m.rots[i, J["Gun"]] = m.rots[i, J["RHand"]] @ hold
    return m


def carry(m, weapon, grip, forward, up=(0, 1, 0), wide=0.55):
    """Hold the weapon still before the chest: `grip` from the chest joint, both turned with it."""
    for i in range(len(m.hips)):
        c = m.rots[i, J["Chest"]]
        pole = lambda s: c @ np.array([s * wide, -1, -0.35])
        hold(m, i, weapon, m.places()[i, J["Chest"]] + c @ np.array(grip), c @ frame(forward, up), (pole(1), pole(-1)))
    return m


def shoulder(m, i, weapon, elbows, tilt=0.0):
    """Aim along +Z with the weapon in the right shoulder."""
    aim = rot((1, 0, 0), -tilt)
    pocket = m.places()[i, J["RArm"]] + np.array([0.035, 0.0, 0.075] if weapon == "rifle" else [0.03, 0.085, 0.0])
    hold(m, i, weapon, pocket - aim @ np.array(WEAPONS[weapon]["butt"]), aim, elbows)


def torso(m, i, spine, chest, neck, head):
    for n, r in (("Spine", spine), ("Chest", chest), ("Neck", neck), ("Head", head), ("LClav", chest), ("RClav", chest)):
        m.rots[i, J[n]] = r


def breath(n, i, size=1.0):
    return size * np.sin(2 * np.pi * i / n)


def euler(yaw=0.0, pitch=0.0, roll=0.0):
    """Yaw to the left, pitch forward, roll to the left."""
    return rot((0, 1, 0), yaw) @ rot((1, 0, 0), pitch) @ rot((0, 0, 1), -roll)


def run(body, weapon):
    walk = weapon == "heavy"                    # too much iron to run
    m = face(retarget(body, "07_01" if walk else "127_06", step=2), by="way")
    least, most = (52, 82) if walk else (30, 60)
    pos = m.places() - m.hips[:, None] * [1, 0, 1]
    best = None
    for a in range(4, len(pos) - least - 2):
        for b in range(a + least, min(a + most, len(pos) - 2)):
            gap = np.abs(pos[a] - pos[b]).sum() + 3 * np.abs((pos[a + 2] - pos[a - 2]) - (pos[b + 2] - pos[b - 2])).sum()
            if best is None or gap < best[0]:
                best = (gap, a, b)
    _, a, b = best
    stride = (m.hips[b] - m.hips[a])[2]
    n = b - a
    r, h = m.rots[a:b].copy(), m.hips[a:b].copy()
    k = np.arange(n) / n
    # Spread what is left between its ends over the whole stride.
    q = quat(m.rots[a:b])
    left, right = quat(m.rots[a]), quat(m.rots[b])
    right = np.where((left * right).sum(-1, keepdims=True) < 0, -right, right)
    for i in range(n):
        r[i] = matrix(unit(np.where((q[i] * left).sum(-1, keepdims=True) < 0, -q[i], q[i]) + (left - right) * k[i]))
    h -= m.hips[a] * [1, 0, 1]
    h -= k[:, None] * (m.hips[b] - m.hips[a])
    m = Motion(body, r, h - h.mean(0) * [1, 0, 1])
    for i in range(0 if walk else n):       # less of a sprinter's lean, and the eyes ahead
        up = rot((1, 0, 0), -9)
        for j in ("Spine", "Chest", "LClav", "RClav"):
            m.rots[i, J[j]] = up @ m.rots[i, J[j]]
        m.rots[i, J["Head"]] = mix(m.rots[i, J["Head"]], euler(pitch=6), 0.7)
        m.rots[i, J["Neck"]] = mix(m.rots[i, J["Neck"]], euler(pitch=16), 0.5)
    m.settle(depth=0.02)
    print(f"  run: {n} frames, {stride:.2f} m a stride, {stride / n * 60:.1f} m/s")
    if weapon == "heavy":
        for i in range(n):                      # it does not swing what it has for arms
            sway = 6 * np.sin(2 * np.pi * i / n)
            torso(m, i, euler(sway * 0.5, 8, sway), euler(-sway * 0.6, 10, sway * 0.6), euler(0, 6), euler(0, 6))
            guns(m, i, 38 + 6 * np.sin(4 * np.pi * i / n + 1), 0.42)
        fist(m, weapon=weapon)
    elif weapon == "bundle":
        for i in range(n):                      # held up for everyone to see
            at, c = m.places()[i], m.rots[i, J["Chest"]]
            shake = 0.03 * np.sin(4 * np.pi * i / n)
            arm(m, i, "R", at[J["RArm"]] + c @ np.array([-0.12, 0.44 + shake, 0.1]), (-1, -0.1, -0.6), (0.1, 1, 0.1), (0.2, 0, 1))
        fist(m, weapon=weapon)
    elif weapon in ONE_HANDED:
        fist(m, weapon=weapon)
    elif weapon in ("tool", "hose"):
        carry(m, weapon, (-0.16, -0.22, 0.2), (0.6, 0.35, 0.6), (-0.3, 1, 0))
    elif weapon == "rifle":
        carry(m, weapon, (-0.13, -0.17, 0.24), (0.75, 0.42, 0.35), (-0.3, 1, 0))
    else:
        carry(m, weapon, (-0.17, -0.02, 0.2), (0.1, 0.25, 1.0))
    return m, stride


def idle(body, weapon, take, span, yaw=-12):
    m = face(retarget(body, take, span, mirror=True), yaw).loop(24).settle()
    m.hips -= m.hips.mean(0) * [1, 0, 1]
    if weapon == "heavy":
        for i in range(len(m.hips)):
            guns(m, i, 58 + breath(len(m.hips), i, 3.0), 0.34)
    if weapon in ONE_HANDED:
        return fist(m, weapon=weapon)
    if weapon in ("rifle", "tool", "hose"):
        return carry(m, weapon, (-0.17, -0.2, 0.2), (0.75, -0.3, 0.6), (0.1, 1, 0))
    return carry(m, weapon, (-0.17, 0.0, 0.2), (0.12, 0.3, 1.0))


def aim_stand(body, weapon):
    m = face(retarget(body, "77_03", (130, 214), mirror=True), -38).loop(24)
    m.hips -= m.hips.mean(0) * [1, 0, 1]
    m.hips = m.hips.mean(0) + (m.hips - m.hips.mean(0)) * 0.6
    n = len(m.hips)
    for i in range(n):
        b = breath(n, i)
        yaw = -30 if weapon == "rifle" else -14
        torso(m, i, euler(yaw - 4, 5), euler(yaw, 9 + b * 0.8), euler(-14, 14), euler(-2, 6 + b * 0.4, -9 if weapon == "rifle" else 6))
    m.settle()
    for i in range(n):
        shoulder(m, i, weapon, ((0.35, -1, 0.1), (-0.9, -0.75, 0)), breath(n, i, 0.25))
    return m


def posed(body, n=60):
    return Motion(body, np.tile(np.eye(3), (n, len(JOINTS), 1, 1)), np.zeros((n, 3)))


def foot(m, i, name, forward, up=(0, 1, 0)):
    toe = ("Left" if name[0] == "L" else "Right") + "ToeBase"
    here = (m.body.ends[toe][0] - m.body.rest[J[name]]) * [1, 0, 1]
    m.rots[i, J[name]] = frame(forward, up) @ frame(here, (0, 1, 0)).T


def aim_kneel(body, weapon):
    m = posed(body)
    n = len(m.hips)
    for i in range(n):
        b = breath(n, i)
        yaw = -32 if weapon == "rifle" else -14
        m.hips[i] = (-0.04, 0.50 + b * 0.002, -0.08)
        m.rots[i, J["Hips"]] = euler(-38, 4)
        torso(m, i, euler(yaw - 4, 12), euler(yaw, 17 + b * 0.8), euler(-14, 16), euler(-2, 6, -9 if weapon == "rifle" else 6))
        reach(m, i, ("LThigh", "LShin", "LFoot"), np.array([0.11, 0.11, 0.33]), (0.12, 0.5, 1), euler(5))
        foot(m, i, "LFoot", (0.05, -0.02, 1))
        reach(m, i, ("RThigh", "RShin", "RFoot"), np.array([-0.27, 0.13, -0.47]), (-0.35, -1, 0.75), euler(-30))
        foot(m, i, "RFoot", (-0.25, -0.95, 0.35), (-0.1, 0.4, 1))
    m.settle(depth=0.02)
    for i in range(n):
        shoulder(m, i, weapon, ((0.25, -1, 0.25), (-0.9, -0.75, 0)), breath(n, i, 0.25))
    return m


def aim_prone(body, weapon):
    m = posed(body)
    n = len(m.hips)
    for i in range(n):
        b = breath(n, i)
        m.hips[i] = (0, 0.14, 0)
        m.rots[i, J["Hips"]] = euler(-8, 88)
        torso(m, i, euler(-7, 76), euler(-6, 61 + b), euler(-3, 30), euler(0, 6, -8 if weapon == "rifle" else 5))
        for s, x in (("L", 1), ("R", -1)):
            out = 6 if s == "L" else 13
            leg = rot((0, 1, 0), -8 - x * out) @ rot((1, 0, 0), 83) @ rot((0, 1, 0), x * 38)
            m.rots[i, J[s + "Thigh"]] = leg
            m.rots[i, J[s + "Shin"]] = leg if s == "L" else rot((0, 1, 0), 16) @ leg
            m.rots[i, J[s + "Foot"]] = rot((0, 1, 0), -8 - x * (out + 30)) @ rot((1, 0, 0), 138) @ rot((0, 1, 0), x * 60)
    m.settle(depth=0.035)
    for i in range(n):
        shoulder(m, i, weapon, ((0.4, -1, 0.35), (-0.8, -0.8, 0.25)), breath(n, i, 0.15))
    return m


def rise(body, weapon, prone, ready):
    """From lying down to standing, from the capture; its ends are the poses above."""
    m = face(retarget(body, "140_02", (0, 156), mirror=True), -20, by="Head")
    keep = np.r_[np.linspace(40, 150, 34).round().astype(int)]
    m = Motion(body, m.rots[keep], m.hips[keep])
    m.hips *= [0, 1, 0]
    m.settle(each=True)
    n = len(keep)
    for i in range(n):
        # One hand on the ground, the other keeps the weapon.
        c = m.rots[i, J["Chest"]]
        at = m.places()[i]
        aim = frame(c @ np.array([0.35, 0.25, 1.0]) * [1, 0.4, 1], (0, 1, 0))
        grip = at[J["RHand"]] * [1, 0, 1] + [0, max(at[J["RHand"]][1], 0.12), 0]
        k = i / (n - 1)
        hold(m, i, weapon, grip, aim, k=1.0)
        left = np.clip((k - 0.75) / 0.25, 0, 1)
        if left < 1:
            j = [J[x] for x in ("LArm", "LFore", "LHand")]
            m.rots[i, j] = mix(original(body, keep)[i, j], m.rots[i, j], left)
    ends = [(prone, 0, np.clip(1 - np.arange(n) / 9, 0, 1)), (ready, 0, np.clip(1 - (n - 1 - np.arange(n)) / 9, 0, 1))]
    for other, f, k in ends:
        k = k * k * (3 - 2 * k)
        m.rots = mix(m.rots, np.broadcast_to(other.rots[f], m.rots.shape), k[:, None, None])
        m.hips += (other.hips[f] - m.hips) * k[:, None]
    return m


def stand(body, yaw, pitch):
    """Feet apart, the left one ahead, looking to the front."""
    m = face(retarget(body, "77_03", (130, 214), mirror=True), -38).loop(24)
    m.hips = (m.hips - m.hips.mean(0)) * 0.6 + m.hips.mean(0) * [0, 1, 0]
    n = len(m.hips)
    for i in range(n):
        b = breath(n, i)
        torso(m, i, euler(yaw - 4, pitch * 0.5), euler(yaw, pitch + b * 0.8), euler(yaw / 2, pitch), euler(-2, pitch * 0.7 + b * 0.4))
    return m.settle()


def work(body, down):
    """An engineer at it, standing or on one knee: the tool points at the job and
    never quite keeps still."""
    m = aim_kneel(body, "rifle") if down else stand(body, -16, 14)
    n = len(m.hips)
    for i in range(n):
        if down:
            torso(m, i, euler(-16, 14), euler(-14, 22 + breath(n, i)), euler(-8, 20), euler(-2, 16))
        a = 2 * np.pi * i / n
        sway = np.array([0.018 * np.sin(2 * a), 0.014 * np.sin(3 * a + 1), 0.012 * np.sin(a)])
        c = m.rots[i, J["Chest"]]
        grip = m.places()[i, J["Chest"]] + c @ np.array([-0.13, -0.13, 0.24]) + sway
        aim = euler(4 + 3 * np.sin(2 * a), (2 if down else 8) + 3 * np.sin(3 * a + 1))
        hold(m, i, "tool", grip, aim, ((0.5, -1, 0), (-0.7, -1, -0.2)))
    return m


def arm(m, i, side, wrist, pole, fingers, palm):
    """One empty hand, or one that holds something small."""
    s = side
    f, p = m.body.palm[s]
    m.rots[i, J[s + "Hand"]] = frame(fingers, palm) @ frame(f, p).T
    r = m.rots[i, J[s + "Hand"]].copy()
    reach(m, i, (s + "Arm", s + "Fore", s + "Hand"), np.asarray(wrist, float), pole)
    m.rots[i, J[s + "Hand"]] = r


def ready_to_throw(body):
    """The grenade beside the head, the other arm out towards the target."""
    m = stand(body, -48, 4)
    n = len(m.hips)
    for i in range(n):
        b = breath(n, i, 0.006)
        at = m.places()[i]
        torso(m, i, euler(-34, 2), euler(-52, -3 + 100 * b), euler(-24, 2), euler(-4, 4))
        at = m.places()[i]
        arm(m, i, "R", at[J["RArm"]] + [-0.1, 0.17 + b, -0.13], (-1, -0.5, -0.35), (0.1, 1, 0.1), (0.2, 0, 1))
        arm(m, i, "L", at[J["LArm"]] + [-0.02, 0.0 + b, 0.44], (0.4, -1, 0.1), (0, 0.35, 1), (0, -1, 0.3))
    return fist(m)


def throw(body, ready):
    """A pitcher's arm on feet that stay where they are; ends as it begins."""
    lo, release, hi = 88, 111, 138
    m = retarget(body, "124_01", (lo, hi))
    t = Take(os.path.join(SOURCES, "124_01.bvh"), 4)
    hand = t.pos[:, t.joint("RightHand")]
    d = hand[release + 1] - hand[release - 3]
    r = rot((0, 1, 0), -np.degrees(np.arctan2(d[0], d[2])))
    m = Motion(body, r @ m.rots, m.hips @ r.T)
    n = len(m.hips)
    legs = [J[s + p] for s in "LR" for p in ("Thigh", "Shin", "Foot")]
    feet = [ready.places()[0, J[s + "Foot"]] for s in "LR"]
    # As he strides, his weight goes from one foot to the other.
    way = (m.hips - m.hips[release - lo]) * [0, 0, 0.35]
    way = np.clip(way, -0.12, 0.12)
    m.hips = ready.hips[0] + way - [0, 0.05, 0] * np.exp(-((np.arange(n) - (release - lo)) / 8.0) ** 2)[:, None]
    m.rots[:, J["Hips"]] = mix(np.broadcast_to(ready.rots[0, J["Hips"]], (n, 3, 3)), m.rots[:, J["Hips"]], 0.45)
    m.rots[:, legs] = ready.rots[0, legs]
    k = np.arange(n)
    ends = np.maximum(np.clip(1 - k / 7, 0, 1), np.clip(1 - (n - 1 - k) / 14, 0, 1))
    ends = ends * ends * (3 - 2 * ends)
    m.rots = mix(m.rots, np.broadcast_to(ready.rots[0], m.rots.shape), ends[:, None, None])
    m.hips += (ready.hips[0] - m.hips) * ends[:, None]
    for i in range(n):
        for s, at, x in (("L", feet[0], 0.15), ("R", feet[1], -0.25)):
            flat = m.rots[i, J[s + "Foot"]].copy()
            reach(m, i, (s + "Thigh", s + "Shin", s + "Foot"), at, (x, 0.2, 1), m.rots[i, J["Hips"]])
            m.rots[i, J[s + "Foot"]] = flat
    print(f"  throw: {n} frames, lets go after {(release - lo) / FPS:.2f} s")
    return fist(m)


def pointed(m, joint, child, way, top):
    """The rotation of a limb that points `way`, with what is its front at rest at the `top`."""
    rest = unit(m.body.rest[J[child]] - m.body.rest[J[joint]])
    return frame(way, top) @ frame(rest, (0, 0, 1)).T


def guns(m, i, down, out):
    """Both forearms ahead, `down` degrees below level, elbows held off the body."""
    c = m.rots[i, J["Chest"]] if down else euler()
    for s, x in (("L", 1), ("R", -1)):
        up = c @ np.array([x * out, -1, -0.12])
        m.rots[i, J[s + "Arm"]] = pointed(m, s + "Arm", s + "Fore", up, c @ np.array([0, 0, 1.0]))
        way = np.array([x * (0.1 if down else 0.0), -np.sin(np.radians(down)), np.cos(np.radians(down))])
        for j in ("Fore", "Hand"):
            m.rots[i, J[s + j]] = pointed(m, s + "Fore", s + "Hand", c @ way, c @ np.array([0, 1.0, 0.01]))


def brace(body):
    """Legs apart, both arms level."""
    m = stand(body, 0, 4)
    for i in range(len(m.hips)):
        guns(m, i, 0, 0.5)
    return fist(m, weapon="heavy")


def hip(body):
    """Leaning into it, the weapon at the hip."""
    m = stand(body, -26, 9)
    n = len(m.hips)
    for i in range(n):
        c = m.rots[i, J["Chest"]]
        grip = m.places()[i, J["Chest"]] + c @ np.array([-0.2, -0.27, 0.1])
        hold(m, i, "hose", grip, euler(1, 1 + breath(n, i, 0.6)), ((0.6, -1, 0), (-0.8, -0.6, -0.6)))
    return m


def salute(body):
    """A pistol at arm's length, the other hand on the back."""
    m = stand(body, 38, 1)
    n = len(m.hips)
    for i in range(n):
        torso(m, i, euler(30, 1), euler(38, 0), euler(18, 2), euler(0, 2))
        at, c = m.places()[i], m.rots[i, J["Chest"]]
        f, p = m.body.palm["R"]
        r = frame(*WEAPONS["pistol"]["right"]) @ frame(f, p).T
        grip = at[J["RArm"]] + [0.03, 0.02 + breath(n, i, 0.004), 0.6]
        reach(m, i, ("RArm", "RFore", "RHand"), grip - r @ (f * GRIP + p * 0.03), (-0.3, -1, 0))
        m.rots[i, J["RHand"]] = r
        arm(m, i, "L", at[J["Hips"]] + c @ np.array([0.02, 0.12, -0.2]), (0.9, 0, -0.6), c @ np.array([-0.9, 0.1, 0.0]), c @ np.array([0, 0, -1.0]))
    return fist(m, weapon="pistol")


def crew(body):
    """On one knee beside the mortar, which stands before him."""
    m = aim_kneel(body, "launcher")
    n = len(m.hips)
    for i in range(n):
        torso(m, i, euler(-14, 14), euler(-12, 22 + breath(n, i)), euler(-6, 16), euler(-4, 12))
        arm(m, i, "R", (-0.14, 0.66, 0.5), (-0.8, -0.6, 0), (0.45, 0.55, 0.6), (0.8, 0, -0.5))
        arm(m, i, "L", (0.2, 0.44, 0.56), (0.8, -0.6, 0), (-0.5, 0, 0.8), (-0.8, 0, -0.5))
    return fist(m)


def plant(body):
    """Down on one knee, both hands on what he fixes to the wall."""
    m = aim_kneel(body, "rifle")
    n = len(m.hips)
    for i in range(n):
        a = 4 * np.pi * i / n
        torso(m, i, euler(-6, 20), euler(-4, 28), euler(-2, 20), euler(0, 22))
        arm(m, i, "R", (-0.12 + 0.03 * np.sin(a), 0.62, 0.56 + 0.02 * np.cos(a)), (-0.8, -0.6, 0), (0.2, 0.2, 1), (0.9, 0, 0))
        arm(m, i, "L", (0.14, 0.58 + 0.03 * np.sin(a + 1), 0.57), (0.8, -0.6, 0), (-0.2, 0.2, 1), (-0.9, 0, 0))
    return fist(m)


def fly(body):
    """Hanging from a jetpack, legs behind, the rifle at the shoulder."""
    m = posed(body, 72)
    n = len(m.hips)
    for i in range(n):
        a = 2 * np.pi * i / n
        m.hips[i] = (0, 0.95 + 0.012 * np.sin(a), 0)
        m.rots[i, J["Hips"]] = euler(-10, 20)
        torso(m, i, euler(-22, 16), euler(-26, 15 + np.sin(a)), euler(-12, 14), euler(-2, 6, -9))
        for s, x, lag, bent in (("L", 1, 0.0, 30), ("R", -1, 1.3, 52)):
            k = np.sin(a + lag)
            m.rots[i, J[s + "Thigh"]] = euler(-x * 6, (4 if s == "L" else 14) + 3 * k)
            m.rots[i, J[s + "Shin"]] = euler(-x * 6, bent + 6 * np.sin(a + lag - 0.6))
            m.rots[i, J[s + "Foot"]] = euler(-x * 6, bent + 32 + 6 * k)
        shoulder(m, i, "rifle", ((0.35, -1, 0.1), (-0.9, -0.75, 0)))
    return m


def swim(body):
    """A crawl. The water is at the height of the ground."""
    n = 60
    m = posed(body, n)
    for i in range(n):
        a = 2 * np.pi * i / n
        roll = 16 * np.sin(a)
        m.hips[i] = (0, -0.07, -0.2)
        m.rots[i, J["Hips"]] = euler(0, 84) @ rot((0, 1, 0), roll * 0.6)
        torso(m, i, euler(0, 82) @ rot((0, 1, 0), roll), euler(0, 78) @ rot((0, 1, 0), roll), euler(0, 58), euler(0, 36))
        c = m.rots[i, J["Chest"]]
        at = m.places()[i]
        for s, x, lag in (("L", 1, 0.0), ("R", -1, np.pi)):
            t = a + lag                                         # up out of the water and ahead, then down and back
            way = np.array([x * 0.22, 0.86 * np.cos(t), -0.42 * np.sin(t) + 0.12])
            reach(m, i, (s + "Arm", s + "Fore", s + "Hand"), at[J[s + "Arm"]] + c @ (way * 0.56), c @ np.array([x, 0.1, -0.8 if np.sin(t) > 0 else 0.4]))
            m.rots[i, J[s + "Hand"]] = m.rots[i, J[s + "Fore"]]
            k = np.sin(3 * a + lag)
            m.rots[i, J[s + "Thigh"]] = euler(-x * 4, 84 + 11 * k)
            m.rots[i, J[s + "Shin"]] = euler(-x * 4, 92 + 11 * np.sin(3 * a + lag - 0.9))
            m.rots[i, J[s + "Foot"]] = euler(-x * 4, 140 + 10 * k)
    return fist(m)


def original(body, keep, cache={}):
    if "r" not in cache:
        cache["r"] = face(retarget(body, "140_02", (0, 156), mirror=True), -20, by="Head").rots[keep]
    return cache["r"]


def clips(body, weapon, only=None):
    """Name -> (motion, stride in metres, does it loop, frames a second)."""
    make = dict(rest=lambda: idle(body, weapon, "77_02", (0, 235), -8), alert=lambda: idle(body, weapon, "77_03", (100, 246)),
                look=lambda: idle(body, weapon, "77_04", (0, 221), 0), stand=lambda: aim_stand(body, weapon),
                kneel=lambda: aim_kneel(body, weapon), prone=lambda: aim_prone(body, weapon))
    if weapon == "tool":
        make = {k: make[k] for k in ("rest", "alert", "look")} | dict(stand=lambda: work(body, False), kneel=lambda: work(body, True))
    if weapon == "grenade":
        make = {k: make[k] for k in ("rest", "alert", "look")} | dict(stand=lambda: ready_to_throw(body))
    calm = {k: make[k] for k in ("rest", "alert", "look")}
    if weapon in ("hose", "pistol", "heavy", "bundle"):
        make = calm | dict(stand=lambda: {"hose": hip, "pistol": salute, "heavy": brace, "bundle": ready_to_throw}[weapon](body))
    if weapon == "mortar":
        make = calm | dict(kneel=lambda: crew(body))
    if weapon in RIFLES:
        make = dict(sniper={}, jet=dict(fly=lambda: fly(body)), commando=dict(swim=lambda: swim(body), plant=lambda: plant(body)))[weapon]
        if only and only not in make:
            return clips(body, "rifle", only)
    if only in make:
        return {only: (make[only](), 0, True, FPS)}
    out = {} if only == "run" else {n: (f(), 0, True, FPS) for n, f in make.items()}
    if weapon in RIFLES:
        return out
    m, stride = run(body, weapon)
    if only == "run":
        return {"run": (m, stride, True, 60)}
    out["run"] = (m, stride, True, 60)
    if weapon == "grenade":
        out["throw"] = (throw(body, out["stand"][0]), 0, False, FPS)
    if "prone" not in out:
        return out
    out["rise"] = (rise(body, weapon, out["prone"][0], out["alert"][0]), 0, False, FPS)
    return out


def write(body, sets, path):
    """Little-endian: joints (parent, place), then for each weapon its muzzle and clips."""
    d = np.array([-SCALE, SCALE, -SCALE])
    out = bytearray(b"MEN1" + struct.pack("<I", len(JOINTS)))
    for j, p in enumerate(PARENT):
        out += struct.pack("<i3f", p, *(body.rest[j] * d))
    out += struct.pack("<I", len(sets))
    for weapon, clips in sets.items():
        out += struct.pack("<3fI", *(np.array(WEAPONS[weapon]["muzzle"]) * d), len(clips))
        for name, (m, stride, loops, fps) in clips.items():
            out += struct.pack("<8sIfff", name.encode(), len(m.hips), fps, stride * SCALE, float(loops))
            local = m.rots.copy()
            for j, p in enumerate(PARENT):
                if p >= 0:
                    local[:, j] = np.swapaxes(m.rots[:, p], -1, -2) @ m.rots[:, j]
            q = quat(local) * [-1, 1, -1, 1]
            out += (m.hips * d).astype("<f4").tobytes() + (q * 32767).round().astype("<i2").tobytes()
    open(path, "wb").write(out)
    print(f"{path}: {len(out)} bytes")


if __name__ == "__main__":
    body = Body()
    write(body, {w: clips(body, w) for w in WEAPONS}, os.path.join("assets", "data", "men.bin"))
