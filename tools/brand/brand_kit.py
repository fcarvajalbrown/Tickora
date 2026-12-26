import argparse
import io
import json
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

import resvg_py
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SPEC = ROOT / "specs" / "brand.json"
SVG = "http://www.w3.org/2000/svg"
ANCHORS = {"start": 0.0, "middle": 0.5, "end": 1.0}


def load_spec(path=SPEC):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def short(value):
    return f"{value:.1f}".rstrip("0").rstrip(".")


def mark_tokens(mark_path):
    text = Path(mark_path).read_text(encoding="utf-8")
    mark = re.search(r"</title>(.*)</svg>", text, re.S).group(1).strip()
    return {"mark": mark, "bird": re.sub(r"<rect[^>]*rx=\"48\"[^>]*/>", "", mark, count=1)}


class Typesetter:
    def __init__(self, fonts, root=ROOT):
        self.paths = {name: root / path for name, path in fonts.items()}
        self.fonts = {}

    def font(self, name):
        if name not in self.paths:
            raise SystemExit(f"no font called {name!r} in the spec, which has {sorted(self.paths)}")
        if name not in self.fonts:
            self.fonts[name] = TTFont(self.paths[name], fontNumber=0)
        return self.fonts[name]

    def width(self, name, text, size, spacing=0.0):
        font = self.font(name)
        names = font.getBestCmap()
        scale = size / font["head"].unitsPerEm
        return sum(font["hmtx"][names[ord(letter)]][0] * scale for letter in text) + spacing * (len(text) - 1)

    def outline(self, name, text, x, y, size, spacing=0.0):
        font = self.font(name)
        names = font.getBestCmap()
        missing = sorted({letter for letter in text if ord(letter) not in names})
        if missing:
            raise SystemExit(f"{name} has no glyph for {missing}")
        glyphs = font.getGlyphSet()
        scale = size / font["head"].unitsPerEm
        pen = SVGPathPen(glyphs, ntos=short)
        for letter in text:
            glyph = names[ord(letter)]
            glyphs[glyph].draw(TransformPen(pen, (scale, 0, 0, -scale, x, y)))
            x += font["hmtx"][glyph][0] * scale + spacing
        return pen.getCommands()


def outline_text(element, setter):
    for parent in list(element.iter()):
        for index, child in enumerate(list(parent)):
            if child.tag != f"{{{SVG}}}text":
                continue
            read = child.attrib
            name, size = read["font-family"], float(read["font-size"])
            spacing = float(read.get("letter-spacing", 0))
            x = float(read["x"]) - ANCHORS[read.get("text-anchor", "start")] * setter.width(name, child.text, size, spacing)
            path = ET.Element(f"{{{SVG}}}path", {"d": setter.outline(name, child.text, x, float(read["y"]), size, spacing), "fill": read["fill"]})
            path.tail = child.tail
            parent[index] = path


def compose(source, theme, tokens, setter):
    text = Path(source).read_text(encoding="utf-8")
    for name, value in {**tokens, **theme}.items():
        text = text.replace(f"{{{name}}}", value)
    left = re.search(r"\{[a-z]+\}", text)
    if left:
        raise SystemExit(f"{source}: nothing replaces {left.group()}")
    ET.register_namespace("", SVG)
    element = ET.fromstring(text)
    outline_text(element, setter)
    body = ET.tostring(element, encoding="unicode")
    return re.sub(r">\s+<", "><", body).replace(" />", "/>").strip() + "\n"


def render(svg_text, resources, width, height):
    png = resvg_py.svg_to_bytes(svg_string=svg_text, resources_dir=str(resources), width=width, height=height, skip_system_fonts=True)
    return Image.open(io.BytesIO(bytes(png)))


def save(image, target, quality=88):
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.suffix == ".jpg":
        image.convert("RGB").save(target, quality=quality, optimize=True, progressive=True)
    else:
        if image.mode == "RGBA" and image.getextrema()[3][0] == 255:
            image = image.convert("RGB")
        image.save(target, optimize=True)
    print(f"{target.relative_to(ROOT).as_posix()} {image.width}x{image.height} {target.stat().st_size} bytes")


def build(args):
    spec = load_spec(args.spec)
    base = ROOT / spec["folder"]
    setter = Typesetter(spec["fonts"])
    tokens = mark_tokens(ROOT / spec["mark"])
    for entry in spec["builds"]:
        if args.names and not any(name in json.dumps(entry) for name in args.names):
            continue
        source = base / entry["source"]
        text = compose(source, spec["themes"][entry["theme"]], tokens, setter)
        if "svg" in entry:
            target = base / entry["svg"]
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8", newline="\n")
            print(f"{target.relative_to(ROOT).as_posix()} {target.stat().st_size} bytes")
        if "raster" in entry:
            save(render(text, source.parent, entry["width"], entry["height"]), base / entry["raster"])


def shoot(args):
    spec = load_spec(args.spec)
    base = ROOT / spec["folder"]
    work = ROOT / "work" / "brand"
    (work / "target").mkdir(parents=True, exist_ok=True)
    done = set()
    for shot in spec["screens"]:
        if args.names and Path(shot["out"]).stem not in args.names:
            continue
        command = [str(Path(args.bin_dir).resolve() / shot["program"]), *shot["args"]]
        if tuple(command) not in done:
            subprocess.run(command, cwd=work, check=True, stdout=subprocess.DEVNULL)
            done.add(tuple(command))
        with Image.open(work / shot["frame"]) as frame:
            save(frame, base / shot["out"], args.quality)


def luminance(colour):
    channels = [int(colour[index : index + 2], 16) / 255 for index in (1, 3, 5)]
    linear = [value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4 for value in channels]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def contrast(first, second):
    bright, dark = sorted((luminance(first), luminance(second)), reverse=True)
    return (bright + 0.05) / (dark + 0.05)


def contrast_table(palette):
    grounds = list(palette)
    lines = ["| On | " + " | ".join(grounds) + " |", "| --- |" + " --- |" * len(grounds)]
    for ground in grounds:
        cells = ["" if ground == ink else f"{int(contrast(palette[ground], palette[ink]) * 10) / 10:.1f}" for ink in grounds]
        lines.append(f"| {ground} | " + " | ".join(cells) + " |")
    return "\n".join(lines)


def show_contrast(args):
    print(contrast_table(load_spec(args.spec)["palette"]))


def pack(args):
    spec = load_spec(args.spec)
    base = ROOT / spec["folder"]
    target = Path(args.out)
    target.parent.mkdir(parents=True, exist_ok=True)
    files = sorted(path for pattern in spec["press"] for path in base.glob(pattern) if path.is_file())
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in files:
            archive.write(path, f"tickora-press-kit/{path.relative_to(base).as_posix()}")
    print(f"{target} {len(files)} files {target.stat().st_size} bytes")


def main(argv=None):
    parser = argparse.ArgumentParser(description="Build Tickora's logos, promotional images and press kit from specs/brand.json")
    parser.add_argument("--spec", type=Path, default=SPEC)
    commands = parser.add_subparsers(required=True)
    build_command = commands.add_parser("build", help="compose the SVG sources, outline their text, and write the SVG and raster files")
    build_command.add_argument("names", nargs="*", help="only entries that mention one of these words")
    build_command.set_defaults(run=build)
    shoot_command = commands.add_parser("shoot", help="render the press screenshots with the demo's own programs; it uses the graphics card")
    shoot_command.add_argument("names", nargs="*", help="only these pictures, such as gallery creature")
    shoot_command.add_argument("--bin-dir", required=True, help="folder with mine_shot and screens, such as target/release/examples")
    shoot_command.add_argument("--quality", type=int, default=88)
    shoot_command.set_defaults(run=shoot)
    commands.add_parser("contrast", help="print the WCAG contrast ratio of every pair of palette colours").set_defaults(run=show_contrast)
    pack_command = commands.add_parser("pack", help="zip the press kit")
    pack_command.add_argument("--out", required=True)
    pack_command.set_defaults(run=pack)
    args = parser.parse_args(argv)
    args.run(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
