import math
import random
import sys
import unittest
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "meshkit"))
import fill


def circle(sides, radius=1.0):
    return [(radius * math.cos(2 * math.pi * k / sides), radius * math.sin(2 * math.pi * k / sides)) for k in range(sides)]


def most_at_a_point(faces):
    return max(Counter(index for face in faces for index in face).values())


class FillTest(unittest.TestCase):
    def area(self, points, faces):
        areas = [fill.doubled_area(*(points[i] for i in face)) / 2 for face in faces]
        self.assertGreater(min(areas), 0.0)
        return sum(areas)

    def test_a_round_cap_covers_its_outline_without_a_fan(self):
        for sides in (9, 16, 24):
            outline = circle(sides)
            faces = fill.fill(outline)
            self.assertEqual(len(faces), sides - 2)
            self.assertAlmostEqual(self.area(outline, faces), fill.signed_area(outline))
            self.assertLessEqual(most_at_a_point(faces), 6, sides)

    def test_inner_points_are_used_and_the_area_stays(self):
        outline, inner = circle(20), circle(5, 0.4)
        faces = fill.fill(outline, inner)
        self.assertEqual(len(faces), 20 + 2 * 5 - 2)
        self.assertAlmostEqual(self.area(outline + inner, faces), fill.signed_area(outline))

    def test_the_last_bits_of_a_coordinate_change_no_triangle(self):
        rng = random.Random(4)

        def nudged(points):
            return [tuple(value + rng.choice((-4, 0, 4)) * math.ulp(1.0) for value in point) for point in points]

        for sides in (9, 10, 12, 14, 16, 20):
            ring, inner = circle(sides), circle(5, 0.4)
            solid = [(x, y, 0.0) for x, y in ring]
            loop = fill.behind(solid, 2, -0.5, 4)
            for _ in range(12):
                self.assertEqual(fill.fill(nudged(ring)), fill.fill(ring), sides)
                self.assertEqual(fill.fill(nudged(ring), nudged(inner)), fill.fill(ring, inner), sides)
                self.assertEqual(fill.band(nudged(ring), [p[:2] for p in nudged(loop)]), fill.band(ring, [p[:2] for p in loop]), sides)

    def test_a_point_outside_the_outline_is_refused(self):
        with self.assertRaises(ValueError):
            fill.fill(circle(6), [(2.0, 0.0)])

    def test_a_hidden_back_joins_every_rim_edge_to_the_inner_points_only(self):
        rim = [(0.0, x, 0.0) for x in (0.0, 0.7, 1.5, 2.2, 3.0)] + [(0.0, 3.0, z) for z in (0.6, 1.2, 1.3, 2.5)]
        rim += [(0.0, x, 2.5) for x in (2.2, 1.5, 0.7, 0.0)] + [(0.0, 0.0, z) for z in (1.3, 1.2, 0.6)]
        inner = fill.behind(rim, 0, -0.5, 4)
        faces = fill.back(rim, inner)
        self.assertEqual(len(faces), len(rim) + 2 * 4 - 2)
        self.assertTrue(all(any(corner in inner for corner in face) for face in faces))
        beside = {frozenset(pair) for pair in zip(rim, rim[1:] + rim[:1])}
        joined = {frozenset((face[k], face[k - 1])) for face in faces for k in range(3)}
        self.assertEqual({edge for edge in joined if edge <= set(rim)}, beside)


if __name__ == "__main__":
    unittest.main()
