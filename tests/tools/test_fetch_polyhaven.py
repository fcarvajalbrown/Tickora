import hashlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "cc0_textures"))
import fetch_polyhaven

FILES = {
    "Diffuse": {"1k": {"jpg": {"url": "https://example/diff.jpg"}}},
    "AO": {"1k": {"jpg": {"url": "https://example/ao.jpg"}}},
    "nor_gl": {"1k": {"jpg": {"url": "https://example/nor.jpg"}}},
}


class FetchPolyHavenTest(unittest.TestCase):
    def test_maps_are_named_for_psx_bake(self):
        urls = fetch_polyhaven.map_urls(FILES, "1k", "jpg")
        self.assertEqual(sorted(urls), ["AmbientOcclusion", "Color"])
        self.assertEqual(fetch_polyhaven.file_name("pine_bark", "1k", "jpg", "Color"), "pine_bark_1k_Color.jpg")

    def test_opengl_normal_map_is_fetched_only_when_asked(self):
        urls = fetch_polyhaven.map_urls(FILES, "1k", "jpg", normals=True)
        self.assertEqual(sorted(urls), ["AmbientOcclusion", "Color", "NormalGL"])
        self.assertEqual(urls["NormalGL"], "https://example/nor.jpg")

    def test_a_run_that_breaks_keeps_what_came_whole_and_goes_on_from_there(self):
        served = {"https://example/diff.jpg": b"colour", "https://example/ao.jpg": b"shade"}
        entries = {source: {"1k": {"jpg": {"url": url, "md5": hashlib.md5(served[url]).hexdigest()}}} for source, url in (("Diffuse", "https://example/diff.jpg"), ("AO", "https://example/ao.jpg"))}
        asked = []

        def request(url, short=()):
            if "/info/" in url:
                return io.BytesIO(json.dumps({"type": 1 if "bark" in url or "moss" in url else 2, "authors": {"A": "All"}}).encode())
            if "/files/" in url:
                return io.BytesIO(json.dumps(entries).encode())
            asked.append(url)
            return io.BytesIO(served[url][:2] if url in short else served[url])

        with tempfile.TemporaryDirectory() as folder:
            dest = Path(folder)
            order = ["bark", "moss", "--dest", folder, "--manifest", str(dest / "manifest.json")]
            with mock.patch.object(fetch_polyhaven, "request", side_effect=request):
                with self.assertRaises(KeyError):
                    fetch_polyhaven.main(["bark", "a_model", *order[2:]])
            self.assertEqual([record["asset"] for record in json.loads((dest / "manifest.json").read_text(encoding="utf-8"))], ["bark"])
            asked.clear()
            with mock.patch.object(fetch_polyhaven, "request", side_effect=lambda url: request(url, {"https://example/diff.jpg"})):
                with self.assertRaises(ValueError):
                    fetch_polyhaven.main(order)
            self.assertEqual(sorted(path.name for path in (dest / "moss").iterdir()), ["moss_1k_AmbientOcclusion.jpg"])
            asked.clear()
            with mock.patch.object(fetch_polyhaven, "request", side_effect=request):
                fetch_polyhaven.main(order)
            self.assertEqual(asked, ["https://example/diff.jpg"])
            (dest / "bark" / "bark_1k_Color.jpg").write_bytes(b"co")
            with mock.patch.object(fetch_polyhaven, "request", side_effect=request), self.assertRaisesRegex(ValueError, "delete it"):
                fetch_polyhaven.main(order)

    def test_missing_diffuse_is_refused(self):
        with self.assertRaises(KeyError):
            fetch_polyhaven.map_urls({"AO": FILES["AO"]}, "1k", "jpg")

    def test_manifest_merges_by_asset(self):
        with tempfile.TemporaryDirectory() as folder:
            manifest = Path(folder) / "manifest.json"
            manifest.write_text(json.dumps([{"asset": "Bark002", "sha256": "a"}, {"asset": "pine_bark", "sha256": "old"}]), encoding="utf-8")
            fetch_polyhaven.merge_manifest(manifest, [{"asset": "pine_bark", "sha256": "new"}])
            records = json.loads(manifest.read_text(encoding="utf-8"))
        self.assertEqual([record["asset"] for record in records], ["Bark002", "pine_bark"])
        self.assertEqual(records[1]["sha256"], "new")


if __name__ == "__main__":
    unittest.main()
