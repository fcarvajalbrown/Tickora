import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIGHT = ROOT / "specs" / "mine" / "look" / "light.json"
CODE = ROOT / "crates" / "tickora-mine" / "src" / "look" / "mod.rs"
NUMBER = r"-?[0-9][0-9_]*(?:\.[0-9]+)?"


def numbers(text):
    found = [float(number.replace("_", "")) for number in re.findall(NUMBER, text)]
    return found[0] if len(found) == 1 else found


class MineLightTest(unittest.TestCase):
    def setUp(self):
        self.light = json.loads(LIGHT.read_text(encoding="utf-8"))
        self.code = CODE.read_text(encoding="utf-8")

    def constant(self, name):
        found = re.search(rf"^(?:pub )?const {name}: [^=]+= (.+?);$", self.code, re.MULTILINE)
        self.assertIsNotNone(found, name)
        return numbers(found[1])

    def field(self, block, name):
        body = re.search(
            rf"^const {block}: \w+ = \w+ \{{$(.*?)^\}};$", self.code, re.MULTILINE | re.DOTALL
        )
        self.assertIsNotNone(body, block)
        found = re.search(rf"^\s+{name}: (.+?),$", body[1], re.MULTILINE)
        self.assertIsNotNone(found, f"{block}.{name}")
        return numbers(found[1])

    def test_the_tone_is_the_one_written_down(self):
        tone = self.light["tone"]
        self.assertEqual(self.constant("EXPOSURE"), tone["exposure"])
        self.assertEqual(self.constant("WHITE_POINT"), tone["white_point"])
        self.assertEqual(self.field("POST", "threshold"), tone["bloom_threshold"])
        in_light = tone["bloom_threshold_in_light"] * tone["exposure"]
        self.assertAlmostEqual(tone["bloom_threshold"], in_light, places=6)
        self.assertEqual(self.field("POST", "strength"), tone["bloom_strength"])
        self.assertEqual(self.field("POST", "saturation"), tone["saturation"])
        self.assertEqual(self.field("POST", "vignette"), tone["vignette"])
        self.assertEqual(tone["encode"], "srgb")
        self.assertIn("    encode: Encode::Srgb,\n};\nconst TILE", self.code)

    def test_the_bulb_is_the_one_written_down(self):
        spot = self.light["bulb"]["spot"]
        fill = self.light["bulb"]["fill"]
        self.assertEqual(self.constant("LAMP_INTENSITY"), spot["intensity"])
        self.assertEqual(self.constant("LAMP_RADIUS_CM"), spot["radius"])
        self.assertEqual(self.constant("LAMP_FALLOFF"), spot["falloff_pow"])
        self.assertEqual(self.constant("LAMP_FOV"), spot["fov"])
        self.assertEqual(spot["shape"], "square")
        self.assertIn("spot.shape = SpotShape::Square;", self.code)
        self.assertEqual(self.constant("LAMP_CONE_FALLOFF"), spot["spot_falloff_pow"])
        self.assertEqual(self.constant("LAMP_COLOUR"), spot["color"])
        self.assertEqual(self.constant("LAMP_HAZE"), spot["haze"])
        self.assertEqual(self.constant("GLOW_INTENSITY"), fill["intensity"])
        self.assertEqual(self.constant("GLOW_RADIUS_CM"), fill["radius"])
        self.assertEqual(self.constant("GLOW_FALLOFF"), fill["falloff_pow"])
        self.assertEqual(fill["color"], spot["color"])
        around = self.light["bulb"]["fill_over_the_floor"]
        self.assertEqual(self.constant("FILL_INTENSITY"), around["intensity"])
        self.assertEqual(self.constant("FILL_RADIUS_CM"), around["radius"])
        self.assertEqual(self.constant("FILL_FALLOFF"), around["falloff_pow"])
        self.assertEqual(self.constant("FILL_OVER_FLOOR_CM"), around["over_floor"])
        self.assertEqual(self.constant("FILLED_LAMPS"), around["bulbs_at_most"])
        self.assertLessEqual(around["radius"], 450)
        self.assertTrue(spot["occlusion"])
        self.assertIn("spot.affected_by_ssao = true;", self.code)

    def test_the_shadows_are_the_ones_written_down(self):
        shadows = self.light["shadows"]
        self.assertEqual(self.constant("SHADOWED_LAMPS"), shadows["bulbs_with_shadow_at_most"])
        self.assertEqual(self.constant("LAMP_SHADOW_REACH_CM"), shadows["within"])
        self.assertEqual(self.constant("LAMP_SHADOW_SLOPE"), shadows["bulb_slope_bias"])
        self.assertEqual(self.constant("LAMP_SHADOW_FADE_FROM_CM"), shadows["fade_from"])
        sides = {"High": 1024, "Medium": 512, "Low": 256}
        written = re.search(r"const LAMP_SHADOW_SIDES: .+? = \[(.+?)\];", self.code, re.DOTALL)
        found = [sides[name] for name in re.findall(r"ShadowResolution::(\w+)", written[1])]
        self.assertEqual(found, shadows["map_side_nearest_first"])

    def test_the_lantern_is_the_one_written_down(self):
        lantern = self.light["lantern"]
        falloffs = {"shut": "falloff", "open": "open_falloff"}
        self.assertEqual(self.constant("TORCH_FOV"), lantern["shut"]["fov"])
        self.assertEqual(self.field("LANTERN", "open_fov"), lantern["open"]["fov"])
        for state, falloff in falloffs.items():
            written = lantern[state]
            self.assertEqual(self.field("LANTERN", f"{state}_colour"), written["color"])
            self.assertEqual(self.field("LANTERN", f"{state}_intensity"), written["intensity"])
            self.assertEqual(self.field("LANTERN", f"{state}_radius_cm"), written["radius"])
            self.assertEqual(self.field("LANTERN", falloff), written["falloff_pow"])
            round_it = lantern["round"][state]
            self.assertEqual(
                self.field("LANTERN", f"{state}_round_intensity"), round_it["intensity"]
            )
            self.assertEqual(self.field("LANTERN", f"{state}_round_radius_cm"), round_it["radius"])
        self.assertEqual(self.field("LANTERN", "round_falloff"), lantern["round"]["falloff_pow"])
        opened = lantern["open"]
        filling = lantern["round"]["open"]
        self.assertEqual(self.field("LANTERN", "open_dip"), opened["dip"])
        self.assertEqual(self.field("LANTERN", "open_cone_falloff"), opened["spot_falloff_pow"])
        self.assertEqual(self.field("LANTERN", "open_near_soft_cm"), opened["near_soft"])
        self.assertEqual(self.field("LANTERN", "open_shadow_slope"), opened["shadow_slope_bias"])
        self.assertEqual(self.field("LANTERN", "open_round_falloff"), filling["falloff_pow"])
        self.assertEqual(self.field("LANTERN", "open_round_shine"), filling["shine"])

    def test_the_dark_is_the_one_written_down(self):
        eye = self.light["eye"]
        self.assertEqual(self.constant("AMBIENT"), self.light["ambient_after_bake"])
        self.assertEqual(self.field("FOG", "color"), self.light["fog"]["color"])
        self.assertEqual(self.constant("EYE_INTENSITY"), eye["intensity"])
        self.assertEqual(self.constant("EYE_RADIUS_CM"), eye["radius"])
        self.assertEqual(self.constant("EYE_COLOUR"), eye["color"])

    def test_the_cold_light_of_the_dark_is_the_one_written_down(self):
        night = self.light["night"]
        self.assertEqual(self.constant("NIGHT_INTENSITY"), night["intensity"])
        self.assertEqual(self.constant("NIGHT_FALLOFF"), night["falloff_pow"])
        self.assertEqual(self.constant("NIGHT_COLOUR"), night["color"])
        self.assertEqual(self.constant("LAMPLIGHT_CM"), night["lamplight"]["full"])
        self.assertEqual(self.constant("LAMPLIGHT_ENDS_CM"), night["lamplight"]["ends"])
        openings = night["openings"]
        self.assertEqual(self.constant("OPENING_RADIUS_CM"), openings["radius"])
        self.assertEqual(self.constant("OPENING_HIGH_CM"), openings["over_floor"])
        self.assertEqual(self.constant("OPENING_FROM_CM"), openings["from"])
        self.assertEqual(self.constant("OPENING_FULL_CM"), openings["full"])
        self.assertEqual(self.constant("OPENING_FADES_CM"), openings["fades"])
        self.assertEqual(self.constant("OPENING_ENDS_CM"), openings["ends"])


if __name__ == "__main__":
    unittest.main()
