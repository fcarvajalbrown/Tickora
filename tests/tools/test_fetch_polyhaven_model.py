import hashlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "cc0_models"))
import fetch_polyhaven_model as fetcher

SERVED = {f"{fetcher.HOST}rock.gltf": b"{}", f"{fetcher.HOST}rock.jpg": b"picture"}


def part(name, **changes):
    url = f"{fetcher.HOST}{name}"
    return {"url": url, "md5": hashlib.md5(SERVED[url]).hexdigest(), "size": len(SERVED[url]), **changes}


def files(**changes):
    return {"gltf": {"1k": {"gltf": {**part("rock.gltf"), "include": {"textures/rock.jpg": part("rock.jpg", **changes)}}}}}


class FetchPolyHavenModelTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dest = Path(folder.name)

    def fetch(self, listed, kind=fetcher.MODEL):
        info = {"type": kind, "authors": {"B": "All", "A": "All"}, "polycount": 2, "dimensions": [1.0, 2.0, 3.0]}
        with mock.patch.object(fetcher, "ask", side_effect=[info, listed]), mock.patch.object(fetcher, "request", side_effect=lambda url: io.BytesIO(SERVED[url])) as asked:
            record = fetcher.fetch("rock", "1k", self.dest)
        return record, asked.call_count

    def test_every_file_is_written_beside_a_record_of_its_source(self):
        record, _ = self.fetch(files())
        self.assertEqual((self.dest / "rock" / "textures" / "rock.jpg").read_bytes(), b"picture")
        self.assertEqual(record["author"], "A, B")
        self.assertEqual(json.loads((self.dest / "rock" / "source.json").read_text(encoding="utf-8")), record)

    def test_a_second_run_downloads_nothing(self):
        self.fetch(files())
        self.assertEqual(self.fetch(files())[1], 0)

    def test_a_file_that_is_not_the_one_described_is_not_kept(self):
        with self.assertRaises(ValueError):
            self.fetch(files(md5="0" * 32))
        self.assertFalse((self.dest / "rock" / "textures" / "rock.jpg").exists())

    def test_a_spoilt_file_already_there_is_told_and_left(self):
        self.fetch(files())
        spoilt = self.dest / "rock" / "textures" / "rock.jpg"
        spoilt.write_bytes(b"pic")
        with self.assertRaisesRegex(ValueError, "delete it"):
            self.fetch(files())
        self.assertEqual(spoilt.read_bytes(), b"pic")

    def test_only_the_sites_own_files_are_downloaded(self):
        with self.assertRaises(ValueError):
            self.fetch(files(url="https://elsewhere.example/rock.jpg"))

    def test_names_cannot_leave_the_folder(self):
        for name in ("../rock.jpg", "/rock.jpg", "C:/rock.jpg", "a\\b.jpg", "a/../../b"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                fetcher.safe(name)
        self.assertEqual(fetcher.safe("textures/rock.jpg"), Path("textures") / "rock.jpg")

    def test_a_texture_or_a_missing_size_is_refused(self):
        with self.assertRaises(KeyError):
            self.fetch(files(), kind=1)
        with self.assertRaises(KeyError):
            fetcher.parts("rock", files(), "2k")


if __name__ == "__main__":
    unittest.main()
