import numpy as np

ARC = (80.0, 280.0)
OUT_M = 0.0755
SPAN_M = (0.065, 0.171)
ROUND_M = float(np.radians(ARC[1] - ARC[0])) * OUT_M
HIGH_M = SPAN_M[1] - SPAN_M[0]
RIB_M = 0.053
DENTS = (
    (0.04, 0.028, 0.013, 0.0038),
    (0.075, 0.082, 0.015, 0.0045),
    (0.112, 0.024, 0.017, 0.0036),
    (0.15, 0.078, 0.013, 0.0042),
    (0.185, 0.034, 0.014, 0.0046),
    (0.215, 0.086, 0.012, 0.003),
)
STEPS = 36
HANGERS = ((83.0, 75.0), (257.0, 255.0))
HANGER_PATH_M = ((0.0736, 0.155, 0.0), (0.0736, 0.172, 0.0), (0.0725, 0.196, 0.2), (0.0625, 0.231, 0.8), (0.0535, 0.245, 1.0))
HANGER_WIDE_M, HANGER_THICK_M = 0.009, 0.0016
LOOP_M, LOOP_WIDE_M, LOOP_THICK_M = (0.036, 0.0545), 0.011, 0.0018


def pushed_in(along, high):
    found = np.zeros(np.broadcast(along, high).shape)
    for at, up, wide, deep in DENTS:
        found = found + deep * np.exp(-(((along - at) ** 2 + (high - up) ** 2) / wide**2))
    return found


def around(degrees):
    turn = np.radians(degrees)
    return np.array([np.cos(turn), np.sin(turn), 0.0]), np.array([-np.sin(turn), np.cos(turn), 0.0])


def beam(path, across, wide, thick, closed):
    path = np.array(path)
    count = len(path)
    if closed:
        ahead = np.roll(path, -1, axis=0) - np.roll(path, 1, axis=0)
    else:
        ahead = np.gradient(path, axis=0)
    out = np.cross(ahead, across)
    out /= np.linalg.norm(out, axis=1)[:, None]
    across = np.cross(out, ahead)
    across /= np.linalg.norm(across, axis=1)[:, None]
    corners = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    vertices = np.array([middle + side * wide / 2.0 * a + up * thick / 2.0 * b for middle, side, up in zip(path, across, out) for a, b in corners])
    long = np.append(0.0, np.cumsum(np.linalg.norm(np.diff(np.vstack([path, path[:1]]), axis=0), axis=1)))
    faces, places = [], []
    for step in range(count if closed else count - 1):
        after = (step + 1) % count
        for side in range(4):
            next_side = (side + 1) % 4
            faces.append((step * 4 + side, step * 4 + next_side, after * 4 + next_side, after * 4 + side))
            low, high = 0.3 + long[step] / HIGH_M / 2.0, 0.3 + long[step + 1] / HIGH_M / 2.0
            left = 0.4 + side * 0.01
            places.append(((left, low), (left + 0.01, low), (left + 0.01, high), (left, high)))
    if not closed:
        for start in (0, (count - 1) * 4):
            faces.append((start, start + 1, start + 2, start + 3))
            places.append(((0.4, 0.3), (0.41, 0.3), (0.41, 0.31), (0.4, 0.31)))
    return vertices, faces, places


def hangers():
    for foot, leg in HANGERS:
        path = []
        for out, high, share in HANGER_PATH_M:
            spoke, _ = around(foot + (leg - foot) * share)
            path.append(spoke * out + np.array([0.0, 0.0, high]))
        yield beam(path, around(foot)[1], HANGER_WIDE_M, HANGER_THICK_M, False)
        spoke, beside = around(leg)
        near, far = LOOP_M
        level = np.array([0.0, 0.0, HANGER_PATH_M[-1][1]])
        half = LOOP_WIDE_M / 2.0
        loop = [level + spoke * out + beside * aside for out, aside in ((near, -half), (far, -half), (far, half), (near, half))]
        yield beam(loop, np.array([0.0, 0.0, 1.0]), LOOP_THICK_M, LOOP_THICK_M, True)
