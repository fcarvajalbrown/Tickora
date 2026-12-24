import importlib.util
import unittest
from pathlib import Path

PATH = Path(__file__).resolve().parents[2] / "tools" / "steam_compare" / "steam_compare.py"
SPEC = importlib.util.spec_from_file_location("steam_compare", PATH)
steam_compare = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(steam_compare)

DETAILS = {
    "name": "Deep | Shaft",
    "release_date": {"date": "Mar 1, 2024"},
    "price_overview": {"initial": 799, "final": 399},
    "recommendations": {"total": 12},
    "supported_languages": "English<strong>*</strong>, Spanish, French<br><strong>*</strong>full audio, partly",
    "screenshots": [{}, {}],
}


class SteamCompare(unittest.TestCase):
    def test_a_sale_does_not_change_the_price(self):
        self.assertEqual(steam_compare.summarise(1, DETAILS)["price_usd"], 7.99)

    def test_the_audio_note_is_not_counted_as_a_language(self):
        self.assertEqual(steam_compare.summarise(1, DETAILS)["languages"], 3)

    def test_a_free_game_without_reviews_is_listed_first(self):
        free = {"name": "Free", "release_date": {"date": ""}}
        rows = [steam_compare.summarise(1, DETAILS), steam_compare.summarise(2, free)]
        lines = steam_compare.table(rows).splitlines()
        self.assertIn("Free", lines[2])
        self.assertIn("Deep / Shaft", lines[3])


if __name__ == "__main__":
    unittest.main()
