import argparse
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIGHT = ROOT / "specs" / "mine" / "look" / "light.json"
HABLE = (0.15, 0.50, 0.10, 0.20, 0.02, 0.30)
SURFACES = {
    "coal, today's and the kit's": 0.010,
    "coal as mine lighting reckons it": 0.040,
    "shale, today's rock and the kit's": 0.058,
    "timber, today's": 0.069,
    "pale band, today's": 0.257,
}
HALF_GALLERY_CM = 115.0
DISTANCES_CM = (100.0, 150.0, 200.0, 400.0)


def hable(x: float) -> float:
    a, b, c, d, e, f = HABLE
    return (x * (a * x + c * b) + d * e) / (x * (a * x + b) + d * f) - e / f


def on_screen(light: float, tone: dict) -> int:
    mapped = hable(light * tone["exposure"]) / hable(tone["white_point"])
    mapped = min(max(mapped, 0.0), 1.0)
    encoded = 12.92 * mapped if mapped <= 0.0031308 else 1.055 * mapped ** (1 / 2.4) - 0.055
    return round(255 * encoded)


def falloff(distance: float, radius: float, power: float) -> float:
    return max(0.0, 1.0 - distance / radius) ** power


def cone(angle: float, fov: float, power: float) -> float:
    cos_half = math.cos(math.radians(fov) / 2)
    part = min(max((1 - math.cos(math.radians(angle))) / (1 - cos_half), 0.0), 1.0)
    return (1 - math.sqrt(part)) ** power


def beam(lamp: dict, distance: float, angle: float, facing: float, cone_power: float = 1.0) -> float:
    reach = falloff(distance, lamp["radius"], lamp["falloff_pow"])
    return lamp["intensity"] * reach * cone(angle, lamp["fov"], cone_power) * facing


def round_light(lamp: dict, power: float, distance: float, facing: float) -> float:
    return lamp["intensity"] * falloff(distance, lamp["radius"], power) * facing


def lantern_rows(light: dict, shutter: str) -> list[tuple[str, float]]:
    lantern = light["lantern"]
    spot = lantern[shutter]
    fill = lantern["round"][shutter]
    fill_power = fill.get("falloff_pow", lantern["round"]["falloff_pow"])
    rows = []
    for distance in DISTANCES_CM:
        ahead = beam(spot, distance, 0.0, 1.0, spot.get("spot_falloff_pow", 1.0)) + round_light(fill, fill_power, distance, 1.0)
        rows.append((f"lantern {shutter}, wall straight ahead at {distance / 100:.1f} m", ahead))
    for along in DISTANCES_CM:
        distance = math.hypot(along, HALF_GALLERY_CM)
        angle = math.degrees(math.atan2(HALF_GALLERY_CM, along))
        facing = HALF_GALLERY_CM / distance
        beside = beam(spot, distance, angle, facing, spot.get("spot_falloff_pow", 1.0)) + round_light(fill, fill_power, distance, facing)
        rows.append((f"lantern {shutter}, wall beside the way {along / 100:.1f} m ahead", beside))
    return rows


def bulb_rows(light: dict, drop_cm: float) -> list[tuple[str, float]]:
    spot = light["bulb"]["spot"]
    fill = light["bulb"]["fill"]
    rows = []
    for along in (0.0, 200.0, 400.0):
        for below in (50.0, 100.0):
            reach = math.hypot(along, HALF_GALLERY_CM)
            distance = math.hypot(reach, below)
            square = max(abs(along), HALF_GALLERY_CM) / below / math.tan(math.radians(spot["fov"]) / 2)
            shaped = max(0.0, 1.0 - square) ** spot["spot_falloff_pow"]
            facing = HALF_GALLERY_CM / distance
            lit = spot["intensity"] * falloff(distance, spot["radius"], spot["falloff_pow"]) * shaped * facing
            lit += round_light(fill, fill["falloff_pow"], distance, facing)
            rows.append((f"bulb, wall {along / 100:.0f} m along, {below:.0f} cm under the bulb", lit))
    floor = spot["intensity"] * falloff(drop_cm, spot["radius"], spot["falloff_pow"])
    rows.append((f"bulb, floor right under it, {drop_cm:.0f} cm down", floor))
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(
        description="How much light the mine's lantern and bulbs lay on a wall, from specs/mine/look/light.json and the renderer's formulas, and what each surface then shows on the screen from 0 to 255. No shadow, no fog, no bounce: the plain sum for one point."
    )
    parser.add_argument("--light", type=Path, default=LIGHT)
    parser.add_argument("--bulb-over-floor", type=float, default=193.0, help="cm")
    parser.add_argument("--strength", type=float, default=1.0, help="multiply every lamp by this")
    arguments = parser.parse_args()
    light = json.loads(arguments.light.read_text(encoding="utf-8"))
    tone = light["tone"]
    rows = lantern_rows(light, "shut") + lantern_rows(light, "open")
    rows += bulb_rows(light, arguments.bulb_over_floor)
    names = list(SURFACES)
    print("light on the surface, then the screen value of: " + "; ".join(names))
    for name, lit in rows:
        lit *= arguments.strength
        shown = "  ".join(f"{on_screen(lit * SURFACES[surface], tone):3}" for surface in names)
        print(f"{name:58} {lit:6.3f}   {shown}")


if __name__ == "__main__":
    main()
