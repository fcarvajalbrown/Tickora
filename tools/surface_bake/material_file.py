import json

ORDER = ("drawn", "color", "color_picture", "metal", "rough", "shine", "surface_picture", "corners", "bumps_picture", "bumps", "glow", "glow_strength", "glow_picture", "cut_at")


def text(members):
    unknown = sorted(set(members) - set(ORDER))
    if unknown:
        raise ValueError(f"a material file has no {', '.join(unknown)}")
    lines = ['  "format": "tickora-material"', '  "version": 0']
    lines += [f"  {json.dumps(name)}: {json.dumps(members[name])}" for name in ORDER if name in members]
    return "{\n" + ",\n".join(lines) + "\n}\n"


def write(out, name, members):
    path = out / "materials" / f"{name}.material.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text(members), encoding="utf-8", newline="\n")
    return path
