STROKE = 0.22
CHAMFER = 0.16

DIGITS = {
    "0": "111101101101111", "1": "010110010010111", "2": "111001111100111", "3": "111001111001111", "4": "101101111001001",
    "5": "111100111001111", "6": "111100111101111", "7": "111001010010010", "8": "111101111101111", "9": "111101111001111",
}


def box(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def cut_box(x0, y0, x1, y1, left, right):
    points = [(x0 + left, y0), (x1 - right, y0), (x1, y0 + right), (x1, y1 - right), (x1 - right, y1), (x0 + left, y1), (x0, y1 - left), (x0, y0 + left)]
    return [point for index, point in enumerate(points) if point != points[index - 1]]


def glyph(letter, w, s=STROKE):
    across = s * 0.8
    bar = {
        "I": ([box(0, 0, s, 1)], []),
        "H": ([box(0, 0, s, 1), box(w - s, 0, w, 1), box(0, 0.5 - across / 2, w, 0.5 + across / 2)], []),
        "L": ([box(0, 0, s, 1), box(0, 0, w, across)], []),
        "F": ([box(0, 0, s, 1), box(0, 1 - across, w, 1), box(0, 0.43, w * 0.86, 0.43 + across)], []),
        "E": ([box(0, 0, s, 1), box(0, 0, w, across), box(0, 1 - across, w, 1), box(0, 0.5 - across / 2, w * 0.86, 0.5 + across / 2)], []),
        "N": ([box(0, 0, s, 1), box(w - s, 0, w, 1), [(0, 1), (s * 1.05, 1), (w, 0), (w - s * 1.05, 0)]], []),
        "O": ([cut_box(0, 0, w, 1, CHAMFER, CHAMFER)], [cut_box(s, across, w - s, 1 - across, 0.05, 0.05)]),
        "D": ([cut_box(0, 0, w, 1, 0, CHAMFER)], [cut_box(s, across, w - s, 1 - across, 0, 0.05)]),
        "C": ([cut_box(0, 0, w, 1, CHAMFER, CHAMFER)], [cut_box(s, across, w - s, 1 - across, 0.05, 0.05), box(w - s - 0.01, 0.36, w + 0.02, 0.64)]),
        "B": ([cut_box(0, 0, w, 0.54, 0, 0.12), cut_box(0, 0.46, w * 0.95, 1, 0, 0.12)], [box(s, across * 0.9, w - s, 0.5 - across * 0.4), box(s, 0.5 + across * 0.4, w * 0.95 - s, 1 - across * 0.9)]),
        "A": ([[(0, 0), (w * 0.30, 1), (w * 0.70, 1), (w, 0), (w - s, 0), (w * 0.5 + 0.055, 0.72), (w * 0.5 - 0.055, 0.72), (s, 0)], [(w * 0.18, 0.18), (w * 0.82, 0.18), (w * 0.74, 0.18 + across), (w * 0.26, 0.18 + across)]], []),
        "S": ([box(0, 1 - across, w, 1), box(0, 0.5 - across / 2, w, 0.5 + across / 2), box(0, 0, w, across), box(0, 0.5, s, 1), box(w - s, 0, w, 0.5)], []),
        "T": ([box(0, 1 - across, w, 1), box(w / 2 - s / 2, 0, w / 2 + s / 2, 1)], []),
        "R": ([box(0, 0, s, 1), cut_box(0, 0.42, w, 1, 0, 0.12), [(w * 0.4, 0.46), (w * 0.4 + s, 0.46), (w, 0), (w - s, 0)]], [box(s, 0.42 + across, w - s, 1 - across)]),
        "P": ([box(0, 0, s, 1), cut_box(0, 0.42, w, 1, 0, 0.12)], [box(s, 0.42 + across, w - s, 1 - across)]),
        "G": ([cut_box(0, 0, w, 1, CHAMFER, CHAMFER)], [cut_box(s, across, w - s, 1 - across, 0.05, 0.05), box(w - s - 0.01, 0.54, w + 0.02, 0.72), box(s, 0.5, w - s, 0.54)]),
        "U": ([box(0, 0.2, s, 1), box(w - s, 0.2, w, 1), cut_box(0, 0, w, 0.5, CHAMFER, CHAMFER)], [box(s, across, w - s, 1.01)]),
        "M": ([box(0, 0, s, 1), box(w - s, 0, w, 1), [(0, 1), (s, 1), (w / 2 + s / 2, 0.25), (w / 2 - s / 2, 0.25)], [(w, 1), (w - s, 1), (w / 2 - s / 2, 0.25), (w / 2 + s / 2, 0.25)]], []),
        "W": ([[(0, 1), (s, 1), (w * 0.25 + s / 2, 0), (w * 0.25 - s / 2, 0)], [(w / 2 - s / 2, 1), (w / 2 + s / 2, 1), (w * 0.25 + s / 2, 0), (w * 0.25 - s / 2, 0)], [(w / 2 - s / 2, 1), (w / 2 + s / 2, 1), (w * 0.75 + s / 2, 0), (w * 0.75 - s / 2, 0)], [(w, 1), (w - s, 1), (w * 0.75 - s / 2, 0), (w * 0.75 + s / 2, 0)]], []),
    }
    return bar[letter]


def advance(letter, w, s=STROKE):
    return s if letter == "I" else w


def text_width(text, height, w, gap):
    return height * (sum(advance(letter, w) for letter in text) + gap * (len(text) - 1))


def draw(pen, text, left, base, height, w, gap, ink, paper):
    x = left
    for letter in text:
        solid, holes = glyph(letter, advance(letter, w))
        for outline in solid:
            pen.polygon([(x + px * height, base + py * height) for px, py in outline], ink)
        for outline in holes:
            pen.polygon([(x + px * height, base + py * height) for px, py in outline], paper)
        x += (advance(letter, w) + gap) * height
    return x


def digit_cells(text):
    return [(column + 4 * place, row) for place, digit in enumerate(text) for row in range(5) for column in range(3) if DIGITS[digit][row * 3 + column] == "1"]
