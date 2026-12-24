import argparse
import base64
import re
from pathlib import Path

import markdown

STYLE = "body{max-width:860px;margin:40px auto;padding:0 20px;background:#14161a;color:#ddd8cc;font:17px/1.6 Georgia,serif}img{max-width:100%}h1,h2{color:#f0c469}code{background:#22252b;padding:2px 6px}table{border-collapse:collapse}td,th{border:1px solid #444;padding:6px 10px;text-align:left}"
KINDS = {".png": "image/png", ".jpg": "image/jpeg"}


def without_section(text, title):
    return re.sub(rf"^## {re.escape(title)}\n.*?(?=^## |\Z)", "", text, flags=re.MULTILINE | re.DOTALL)


def with_pictures_inside(html, folder):
    def inside(match):
        picture = folder / match[1]
        data = base64.b64encode(picture.read_bytes()).decode()
        return f'src="data:{KINDS[picture.suffix]};base64,{data}"'

    return re.sub(r'src="([^":]+)"', inside, html)


def page(source, leave_out):
    text = source.read_text(encoding="utf-8")
    for title in leave_out:
        text = without_section(text, title)
    title = re.search(r"^# (.+)$", text, re.MULTILINE)[1]
    body = with_pictures_inside(markdown.markdown(text, extensions=["tables", "sane_lists"]), source.parent)
    return f'<!DOCTYPE html>\n<html lang="en"><head><meta charset="utf-8"><title>{title}</title><style>{STYLE}</style></head><body>\n{body}\n</body></html>\n'


def main():
    parser = argparse.ArgumentParser(description="Turn a pitch in Markdown into one HTML file with its pictures inside. Run with: uv run --with markdown pitch_page.py")
    parser.add_argument("source", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--leave-out", action="append", default=[], help="title of a section to drop")
    args = parser.parse_args()
    args.out.write_text(page(args.source, args.leave_out), encoding="utf-8")


if __name__ == "__main__":
    main()
