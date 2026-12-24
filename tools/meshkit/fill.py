GRID_PER_METRE = 10 ** 9
MOST_ROUNDS = 200
POLE_FROM = 6
POLE_WEIGHT = 3.0
BAND_WEIGHT = 12.0
OVERLAP = 1e6
FLAT = 10 ** 10
GAIN = 1e-6
RIM_PER_INNER = 6
LONG_BACK = 1.5
ROUND_FAN = 8


def on_grid(points):
    return [tuple(round(float(value) * GRID_PER_METRE) for value in point) for point in points]


def doubled_area(a, b, c):
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])


def signed_area(points):
    return 0.5 * sum(points[i][0] * points[(i + 1) % len(points)][1] - points[(i + 1) % len(points)][0] * points[i][1] for i in range(len(points)))


def inside_triangle(point, a, b, c):
    sides = [doubled_area(a, b, point), doubled_area(b, c, point), doubled_area(c, a, point)]
    return not (min(sides) < 0 and max(sides) > 0)


def ears(points):
    remaining = list(range(len(points)))
    result = []
    while len(remaining) > 3:
        found = []
        for k in range(len(remaining)):
            i0, i1, i2 = remaining[k - 1], remaining[k], remaining[(k + 1) % len(remaining)]
            a, b, c = points[i0], points[i1], points[i2]
            if doubled_area(a, b, c) > FLAT and not any(inside_triangle(points[j], a, b, c) for j in remaining if j not in (i0, i1, i2)):
                found.append((stretch(a, b, c), k, (i0, i1, i2)))
        if not found:
            raise ValueError(f"the outline cannot be filled: {[points[i] for i in remaining]}")
        _, k, ear = min(found)
        result.append(ear)
        remaining.pop(k)
    result.append(tuple(remaining))
    return result


def stretch(a, b, c):
    area = doubled_area(a, b, c)
    if area <= FLAT:
        return OVERLAP
    longest = max((p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2 for p, q in ((a, b), (b, c), (c, a)))
    return longest / area


def crowding(count, weight):
    return weight * max(0, count - POLE_FROM) ** 2


def with_point(triangles, points, index):
    for place, (a, b, c) in enumerate(triangles):
        if min(doubled_area(points[p], points[q], points[index]) for p, q in ((a, b), (b, c), (c, a))) >= -FLAT:
            return triangles[:place] + triangles[place + 1:] + [(a, b, index), (b, c, index), (c, a, index)]
    raise ValueError(f"the inner point {points[index]} lies outside the outline")


def fill(outline, inner=()):
    points = on_grid([*outline, *inner])
    count = len(outline)
    triangles = ears(points[:count])
    for index in range(count, len(points)):
        triangles = with_point(triangles, points, index)

    def cost(triangle):
        return stretch(*(points[i] for i in triangle))

    meeting = [2 if index < count else 0 for index in range(len(points))]
    opposite = {}
    for triangle in triangles:
        for k in range(3):
            meeting[triangle[k]] += 1
            opposite[(triangle[k], triangle[(k + 1) % 3])] = triangle[(k + 2) % 3]
    for weight in (0.0, POLE_WEIGHT):
        for _ in range(MOST_ROUNDS):
            changed = False
            for a, b in sorted(edge for edge in opposite if edge[0] < edge[1] and edge[::-1] in opposite):
                if (a, b) not in opposite or (b, a) not in opposite:
                    continue
                c, d = opposite[(a, b)], opposite[(b, a)]
                if (c, d) in opposite or (d, c) in opposite or min(doubled_area(points[a], points[d], points[c]), doubled_area(points[d], points[b], points[c])) <= FLAT:
                    continue
                before = cost((a, b, c)) + cost((b, a, d)) + sum(crowding(meeting[i], weight) for i in (a, b, c, d))
                after = cost((a, d, c)) + cost((d, b, c)) + crowding(meeting[a] - 1, weight) + crowding(meeting[b] - 1, weight) + crowding(meeting[c] + 1, weight) + crowding(meeting[d] + 1, weight)
                if after >= before - GAIN:
                    continue
                del opposite[(a, b)], opposite[(b, a)]
                opposite.update({(a, d): c, (d, c): a, (c, a): d, (d, b): c, (b, c): d, (c, d): b})
                for i, step in ((a, -1), (b, -1), (c, 1), (d, 1)):
                    meeting[i] += step
                changed = True
            if not changed:
                break
    filled = sorted({min((a, b, c), (b, c, a), (c, a, b)) for (a, b), c in opposite.items()})
    if any(doubled_area(*(points[i] for i in triangle)) <= FLAT for triangle in filled):
        raise ValueError(f"the outline leaves a flat triangle: {points}")
    return filled


def inner_loop(outline, count):
    outline = on_grid(outline)
    low = [min(p[axis] for p in outline) for axis in (0, 1)]
    size = [max(p[axis] for p in outline) - low[axis] for axis in (0, 1)]
    long = 0 if size[0] >= size[1] else 1
    rows = []
    single = count < 3 or (count == 3 and size[long] > LONG_BACK * size[1 - long])
    sizes = [count] if single else [count - count // 2, count // 2]
    for row, columns in enumerate(sizes):
        places = []
        for column in range(columns):
            place = [0.0, 0.0]
            place[long] = (low[long] + size[long] * (column + 0.5) / columns) / GRID_PER_METRE
            place[1 - long] = (low[1 - long] + size[1 - long] * (row + 0.5) / len(sizes)) / GRID_PER_METRE
            places.append(tuple(place))
        rows.append(places)
    return rows[0] + (rows[1][::-1] if len(rows) == 2 else rows[0][-2:0:-1])


def band(outer, inner):
    rim, turns = len(outer), len(inner)
    if turns == 1:
        return [(i, (i + 1) % rim, rim) for i in range(rim)]
    outer, inner = on_grid(outer), on_grid(inner)
    along = [[stretch(outer[i], outer[(i + 1) % rim], there) for there in inner] for i in range(rim)]
    aside = [[stretch(here, inner[(j + 1) % turns], inner[j]) for j in range(turns)] for here in outer]
    fair = rim / turns
    best = None
    for start in range(rim):
        reached = {(0, 1, 0): (aside[start][0], None)}
        for j in range(1, turns + 1):
            for i in range(rim + 1):
                for run in range(i + 1):
                    if (i, j, run) not in reached:
                        continue
                    cost = reached[(i, j, run)][0]
                    ways = []
                    if i < rim:
                        ways.append(((i + 1, j, run + 1), cost + along[(start + i) % rim][j % turns] + BAND_WEIGHT * max(0.0, run + 1 - fair)))
                    if j < turns:
                        ways.append(((i, j + 1, 0), cost + aside[(start + i) % rim][j]))
                    for state, total in ways:
                        if state not in reached or total < reached[state][0] - GAIN:
                            reached[state] = (total, (i, j, run))
        total, last = min((reached[state][0], state) for state in reached if state[:2] == (rim, turns))
        if best is None or total < best[0] - GAIN:
            best = (total, start, last, reached)
    total, start, state, reached = best
    if total >= OVERLAP:
        raise ValueError(f"the band between {outer} and {inner} folds over")
    faces = []
    while state:
        before = reached[state][1]
        i, j, _ = state
        if before and before[0] < i:
            faces.append(((start + i - 1) % rim, (start + i) % rim, rim + j % turns))
        else:
            faces.append(((start + i) % rim, rim + j % turns, rim + j - 1))
        state = before
    return faces[::-1]


def open_rim(faces):
    edges = {(face[k], face[(k + 1) % 3]) for face in faces for k in range(3)}
    after = {b: a for a, b in edges if (b, a) not in edges}
    loop = [min(after)]
    while after[loop[-1]] != loop[0]:
        loop.append(after[loop[-1]])
    if len(loop) != len(after):
        raise ValueError(f"the sheet has more than one open rim: {len(after)} edges, {len(loop)} in the first")
    return loop


def behind(rim, axis, level, count=None):
    others = [k for k in range(3) if k != axis]
    points = []
    for place in inner_loop([[p[k] for k in others] for p in rim], count or max(1, len(rim) // RIM_PER_INNER)):
        point = [level] * 3
        point[others[0]], point[others[1]] = place
        points.append(tuple(point))
    return points


def across(points):
    points = on_grid(points)
    normal = [0, 0, 0]
    for p, q in zip(points, [*points[1:], points[0]]):
        for k in range(3):
            i, j = (k + 1) % 3, (k + 2) % 3
            normal[k] += (p[i] - q[i]) * (p[j] + q[j])
    k = max(range(3), key=lambda axis: (abs(normal[axis]), axis))
    i, j = (k + 1) % 3, (k + 2) % 3
    return (i, j) if normal[k] > 0 else (j, i)


def cap(ring, inner=()):
    if len(ring) == 3 and not len(inner):
        return [tuple(ring)]
    corners = [*ring, *inner]
    i, j = across(ring)
    flat = [(p[i], p[j]) for p in corners]
    return [tuple(corners[index] for index in face) for face in fill(flat[:len(ring)], flat[len(ring):])]


def back(rim, inner):
    i, j = across(rim)
    outer, loop = ([(p[i], p[j]) for p in points] for points in (rim, inner))
    turning = signed_area(on_grid(loop))
    if turning < 0:
        inner, loop = inner[::-1], loop[::-1]
    corners = [*rim, *inner]
    faces = [tuple(corners[index] for index in face) for face in band(outer, loop)]
    return faces + (cap(inner) if abs(turning) > FLAT else [])
