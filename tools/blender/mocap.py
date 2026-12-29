"""Reads motion capture (BVH) with nothing but numpy.

Y is up and the actor faces +Z, as in the files. Rotations are matrices.
"""
import numpy as np


class Take:
    def __init__(self, path, step=4):
        """`step` = 4 keeps every fourth frame: 30 a second from the CMU's 120."""
        head, _, motion = open(path).read().partition("MOTION")
        self.names, self.parents, offsets, self.order = [], [], [], []
        stack, tip = [], False
        for line in head.splitlines():
            w = line.split()
            if not w:
                continue
            if w[0] in ("ROOT", "JOINT"):
                self.names.append(w[1])
                self.parents.append(stack[-1] if stack else -1)
                offsets.append(None)
                self.order.append([])
            elif w[0] == "End":
                tip = True
            elif w[0] == "{":
                stack.append(-2 if tip else len(self.names) - 1)
            elif w[0] == "}":
                tip = tip and stack[-1] != -2
                stack.pop()
            elif w[0] == "OFFSET" and not tip:
                offsets[-1] = [float(v) for v in w[1:4]]
            elif w[0] == "CHANNELS":
                self.order[-1] = w[2:]
        self.offsets = np.array(offsets)
        rows = [l.split() for l in motion.strip().splitlines()[2:] if l.strip()]
        data = np.array(rows, dtype=float)[1:][::step]      # the first frame is a T-pose
        n, at = len(data), 0
        local = np.zeros((n, len(self.names), 3, 3))
        root = np.zeros((n, 3))
        for j, channels in enumerate(self.order):
            m = np.broadcast_to(np.eye(3), (n, 3, 3))
            for c in channels:
                v = data[:, at]
                at += 1
                if c.endswith("position"):
                    root[:, "XYZ".index(c[0])] = v
                else:
                    m = m @ turn("XYZ".index(c[0]), np.radians(v))
            local[:, j] = m
        self.rot = np.zeros_like(local)                      # each joint's, in the world
        self.pos = np.zeros((n, len(self.names), 3))
        for j, p in enumerate(self.parents):
            if p < 0:
                self.rot[:, j], self.pos[:, j] = local[:, j], root
            else:
                self.rot[:, j] = self.rot[:, p] @ local[:, j]
                self.pos[:, j] = self.pos[:, p] + self.rot[:, p] @ self.offsets[j]

    def joint(self, name):
        return self.names.index(name)

    def rest(self):
        """Where the joints are in the T-pose."""
        out = np.zeros((len(self.names), 3))
        for j, p in enumerate(self.parents):
            if p >= 0:
                out[j] = out[p] + self.offsets[j]
        return out


def turn(axis, a):
    c, s, m = np.cos(a), np.sin(a), np.zeros((len(a), 3, 3))
    i, j = (axis + 1) % 3, (axis + 2) % 3
    m[:, axis, axis] = 1
    m[:, i, i], m[:, j, j], m[:, i, j], m[:, j, i] = c, c, -s, s
    return m
