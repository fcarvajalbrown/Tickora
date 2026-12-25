import numpy as np

from sdf import unit


def turn(axis, degrees):
    x, y, z = unit(axis)
    angle = np.radians(degrees)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def arc(a, b):
    a, b = unit(a), unit(b)
    axis = np.cross(a, b)
    sine, cosine = np.linalg.norm(axis), np.dot(a, b)
    if sine < 1e-8:
        return np.eye(3) if cosine > 0 else turn(np.cross(a, (0.3, 0.8, 0.5)), 180)
    return turn(axis, np.degrees(np.arctan2(sine, cosine)))


def bend(root, target, upper, lower, pole):
    root, target = np.asarray(root, float), np.asarray(target, float)
    line = target - root
    far = np.clip(np.linalg.norm(line), abs(upper - lower) + 1e-3, upper + lower - 1e-3)
    way = unit(line)
    along = (upper**2 - lower**2 + far**2) / (2 * far)
    side = np.asarray(pole, float) - way * np.dot(pole, way)
    return root + way * along + unit(side) * np.sqrt(max(upper**2 - along**2, 0))


class Skeleton:
    def __init__(self, joints, bones):
        self.joints = {name: np.asarray(at, float) for name, at in joints.items()}
        self.bones = bones
        self.names = [bone[0] for bone in bones]

    def head(self, name):
        return self.joints[self.bones[self.names.index(name)][2]]

    def tail(self, name):
        return self.joints[self.bones[self.names.index(name)][3]]

    def length(self, name):
        return np.linalg.norm(self.tail(name) - self.head(name))

    def pose(self, shift=(0, 0, 0)):
        return Pose(self, shift)


class Pose:
    def __init__(self, skeleton, shift):
        self.skeleton = skeleton
        self.shift = np.asarray(shift, float)
        self.local = {}
        self.aim = {}
        self.roll = {}

    def spin(self, name, axis, degrees):
        self.local[name] = turn(axis, degrees) @ self.local.get(name, np.eye(3))
        return self

    def point(self, name, direction, roll=0.0):
        self.aim[name] = np.asarray(direction, float)
        self.roll[name] = roll
        return self

    def solve(self):
        placed = {}
        for name, parent, head, tail in self.skeleton.bones:
            rest_head, rest_tail = self.skeleton.joints[head], self.skeleton.joints[tail]
            if parent is None:
                rotation, at = np.eye(3), rest_head + self.shift
            else:
                rotation, origin, start = placed[parent]
                at = origin + rotation @ (rest_head - start)
            rotation = rotation @ self.local.get(name, np.eye(3))
            if name in self.aim:
                rotation = arc(rotation @ (rest_tail - rest_head), self.aim[name]) @ rotation
                rotation = turn(self.aim[name], self.roll[name]) @ rotation
            placed[name] = (rotation, at, rest_head)
        return placed

    def at(self, name, end=True):
        rotation, at, start = self.solve()[name]
        return at + rotation @ (self.skeleton.tail(name) - start) if end else at

    def limb(self, upper, lower, target, pole, roll=0.0, hinge=None):
        root = self.at(upper, False)
        joint = bend(root, target, self.skeleton.length(upper), self.skeleton.length(lower), pole)
        self.point(upper, joint - root, roll)
        if hinge is not None:
            self.roll[upper] = self.twist(upper, joint - root, np.cross(pole, np.asarray(target, float) - root), hinge)
        elbow = self.at(upper)
        self.point(lower, np.asarray(target, float) - elbow, roll)
        return self

    def twist(self, name, along, wanted, hinge):
        rotation, _, _ = self.solve()[name]
        axis = unit(np.asarray(along, float))
        now, wanted = (unit(v - axis * np.dot(v, axis)) for v in (rotation @ np.asarray(hinge, float), wanted))
        return np.degrees(np.arctan2(np.dot(np.cross(now, wanted), axis), np.dot(now, wanted)))

    def matrices(self):
        out = {}
        for name, (rotation, at, start) in self.solve().items():
            matrix = np.eye(4)
            matrix[:3, :3] = rotation
            matrix[:3, 3] = at - rotation @ start
            out[name] = matrix
        return out
