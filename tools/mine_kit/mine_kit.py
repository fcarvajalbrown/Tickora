import argparse
import json
import shutil
import sys
from pathlib import Path

import numpy as np
from PIL import Image

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import corner_kit
import forms
import glb
import grime
import lay
import left
import litter
import material_file
import road
import rock
import scan_import
import surface_bake
import things_sheet
import timber
import track
import walls
import wood

ALWAYS = ("look_jack",)
HEAP_REACH_CM = 70.0
RUBBLE_BELOW_CM = 18.0
SOIL_SEED = 613
SOIL_BLOTS_CM = (9.0, 17.0, 31.0)
LUMA = np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
STREAK_SEED = 739
WEATHER_SEED = 743
SPLIT_SEED = 757
VEIN_WIDE = 0.012
SPLIT_WANDER = 0.006
GRIT_SEED = 761
ORDER = ("drawn", "layers", "smoothness", "repeats", "pools", "mirror", "color", "color_picture", "metal", "rough", "shine", "surface_picture", "bumps_picture", "bumps")


class Kit:
    def __init__(self, spec, root, sources, shrink=scan_import.reduced):
        self.spec, self.root, self.sources, self.shrink = spec, root, sources, shrink
        self.known = {}
        self.corner = json.loads((root / "specs/mine/look/corner.json").read_text(encoding="utf-8"))

    def once(self, key, make):
        if key not in self.known:
            self.known[key] = make()
        return self.known[key]

    def heights(self):
        told = self.spec["sources"]
        return self.once("heights", lambda: {name: walls.relief(surface_bake.picture(self.sources / told[name], "Displacement", "L", walls.FIELD_SIZE)) for name in ("coal", "shale", "floor")})

    def laid(self):
        return self.once("laid", lambda: lay.laid(self.spec, self.root))

    def rock(self):
        return self.once("rock", lambda: rock.Rock(self.spec, self.heights()))

    def poles(self):
        told = self.spec["sources"]
        return self.once("poles", lambda: timber.Store(scan_import.islands(glb.Source(self.sources / told["poles"]).corners(told["poles_part"])), "pole", self.shrink))

    def old(self):
        def make():
            kit = corner_kit.Kit(self.corner, self.sources, self.shrink)
            kit.known[("height", "dark_rock_02")] = self.heights()["shale"]
            return kit

        return self.once("old", make)

    def scan(self, name, level):
        entry = self.spec["scans"][name]
        if level >= len(entry["triangles"]):
            return None
        source = lambda: glb.Source(self.sources / entry["file"])
        whole = self.once(("scan", name), lambda: np.concatenate([source().corners(part) for part in entry["parts"]]))
        return self.once(("scan", name, level), lambda: self.shrink(whole, entry["triangles"][level]))

    def piece(self, name, level):
        return {material: forms.faced_out(corners) for material, corners in self.shaped(name, level).items()}

    def shaped(self, name, level):
        parts = name.split("_")[1:]
        made = self.rock()
        if parts[0] == "wall":
            index = lay.LETTERS.index(parts[-1])
            if parts[-2] == "top":
                return made.wall_top("_".join(parts[1:-2]), index, level)
            kind = "_".join(parts[1:-1])
            if self.spec["walls"]["kinds"][kind].get("made") == "boards":
                return road.boards_wall(self.spec, index, level)
            return made.wall(kind, index, level)
        if parts[0] == "rock":
            return made.dense("_".join(parts[1:-1]), lay.LETTERS.index(parts[-1]), level)
        if parts[0] == "joint":
            return made.joint(parts[1], "_".join(parts[2:-1]), lay.LETTERS.index(parts[-1]), level)
        if parts[0] == "floor":
            return rock.floor(made, parts[1], f"{parts[2]}_{parts[3]}", lay.LETTERS.index(parts[4]), level, bare=lay.kept_bare(self.laid(), name))
        if parts[0] == "roof" and parts[1] == "step":
            return rock.step(made, float(parts[2]), lay.LETTERS.index(parts[3]), level)
        if parts[0] == "roof" and self.spec["roofs"]["kinds"][parts[1]]["paint"] == "boards":
            return road.lagging(self.spec, [list(self.spec["roofs"]["fits"]).index(parts[2]), int(parts[3], 2), 9 if parts[4] == "lamp" else lay.LETTERS.index(parts[4])], level)
        if parts[0] == "roof":
            return rock.roof(made, parts[1], parts[2], parts[3], parts[4], level)
        if parts[0] == "set":
            return wood.timber_set(self.spec, self.poles(), "_".join(parts[1:-1]), lay.LETTERS.index(parts[-1]), level)
        if parts[0] == "packing":
            return wood.packing(self.spec, float(parts[1]), lay.LETTERS.index(parts[2]), level)
        if parts[0] == "quoin":
            return wood.quoin(self.spec, self.poles(), lay.LETTERS.index(parts[1]), level)
        if parts[0] in ("heap", "fall"):
            return rock.heap(made, lay.LETTERS.index(parts[1]), level, parts[0] == "fall")
        if parts[0] == "shale":
            return grime.dusty_rock("shale", corner_kit.listed(self.corner)[name][2], self.old().piece(name, level))
        if parts[0] == "lagging":
            return wood.lagging_wall(self.spec, "_".join(parts[1:-1]), lay.LETTERS.index(parts[-1]), level)
        if parts[0] in ("road", "hung", "line"):
            return road.piece(self.spec, name, level, self.scan)
        if parts[0] == "rail":
            return track.piece(self.spec, name, level)
        if parts[0] == "litter":
            return litter.piece(self.spec, made, self.root, name, level)
        if parts[0] == "things":
            return left.piece(self, self.laid(), name, level)
        if parts[0] == "jack":
            return wood.dirty_jack(level)
        raise ValueError(f"no piece is called {name}")


def with_feet(spec, triangles, frames=1):
    return [own + frames * feet for own, feet in zip(triangles, spec["timber"]["feet"]["triangles"])]


def budget(spec, name):
    parts = name.split("_")[1:]
    by = spec["walls_by"]
    if parts[0] == "wall":
        return spec["walls"]["kinds"].get("_".join(parts[1:-1]), {}).get("triangles", spec["walls"]["triangles"][by])
    if parts[0] == "rock":
        return spec["walls"]["triangles"]["dense"]
    if parts[0] == "joint":
        return spec["joints"]["triangles"]
    if parts[0] == "floor":
        return spec["floors"]["triangles"]
    if parts[0] == "roof" and parts[1] == "step":
        return spec["roofs"]["step_triangles"]
    if parts[0] == "roof":
        return spec["roofs"]["kinds"][parts[1]].get("triangles", spec["roofs"]["triangles"])
    if parts[0] == "set":
        kind = spec["timber"]["kinds"]["_".join(parts[1:-1])]
        return with_feet(spec, kind["triangles"], kind.get("frames", 1))
    if parts[0] == "quoin":
        return with_feet(spec, spec["timber"]["quoin"]["triangles"])
    if parts[0] == "packing":
        return spec["timber"]["packing"]["triangles"]
    if parts[0] in ("heap", "fall"):
        return spec["falls"][parts[0]]["triangles"]
    if parts[0] == "shale":
        return corner_kit.listed(json.loads(Path("specs/mine/look/corner.json").read_text(encoding="utf-8")))[name][3]
    if parts[0] == "rail":
        return spec["rail"]["triangles"]
    if parts[0] == "litter":
        return spec["litter"]["triangles"]
    if parts[0] == "things":
        return spec["left"]["triangles"][parts[1]]
    if parts[0] in ("lagging", "line"):
        return spec[parts[0]]["triangles"]
    return [5200, 1000, 300]


def wanted(spec, root):
    return sorted({*lay.names(lay.laid(spec, root)), *lay.rails(spec), *lay.stand_ins(spec), *ALWAYS})


def count(made):
    return sum(len(corners) for corners in made.values())


def in_the_way(spec, name, made):
    rules = spec["rules"]
    points = np.concatenate([corners[..., :3].reshape(-1, 3) for corners in made.values()]) * 100.0
    kind = name.split("_")[1]
    if kind in ("wall", "rock"):
        reach = float(points[points[:, 1] > RUBBLE_BELOW_CM, 0].max())
        return f"comes {reach:.1f} cm out of the wall" if reach > rules["wall_reach_cm"] + 0.05 else ""
    if kind == "set":
        over = points[np.abs(points[:, 2]) < rules["clear_half_width_cm"]]
        low = float(over[:, 1].min()) if len(over) else 1e6
        return f"hangs down to {low:.1f} cm over the way" if low < rules["free_height_cm"] else ""
    if kind == "floor":
        middle = points[(np.abs(points[:, 0]) < 60.0) & (np.abs(points[:, 2]) < 60.0)]
        high = float(middle[:, 1].max())
        return f"rises {high:.1f} cm in the middle" if high > spec["floors"]["most_in_middle_cm"] + spec["floors"]["form_cm"] + 0.05 else ""
    if kind == "heap":
        reach = float(points[:, 0].max())
        return f"reaches {reach:.1f} cm from the wall" if reach > HEAP_REACH_CM else ""
    if kind == "litter" and "stones" in name:
        reach = float(points[:, 0].max())
        most = rules["solid_reach_from_wall_cm"] + 3.0
        return f"reaches {reach:.1f} cm from the wall" if reach > most else ""
    if kind == "rail":
        high = float(points[:, 1].max())
        return f"stands {high:.1f} cm high" if high > spec["rail"]["most_high_cm"] + 0.05 else ""
    return ""


def measure(spec, kit, names):
    over = 0
    for name in names:
        most = budget(spec, name)
        for level, ending in enumerate(spec["levels"]):
            made = kit.piece(name, level)
            triangles = count(made)
            wrong = in_the_way(spec, name, made)
            if name.startswith(left.START):
                site = left.site_of(kit, kit.laid(), name)
                wrong = "; ".join(left.faults(site, made, spec["rules"]["solid_reach_from_wall_cm"], level == 0))
            over += triangles > most[level] or bool(wrong)
            print(f"{name}{ending}: {triangles} of {most[level]} triangles{' TOO MANY' if triangles > most[level] else ''}, {', '.join(sorted(made))}{' WRONG: ' + wrong if wrong else ''}", flush=True)
    return over


def material_text(members):
    lines = ['  "format": "tickora-material"', '  "version": 0']
    lines += [f"  {json.dumps(name)}: {json.dumps(members[name])}" for name in ORDER if name in members]
    return "{\n" + ",\n".join(lines) + "\n}\n"


def put_material(out, name, members):
    path = out / "materials" / f"{name}.material.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(material_text(members), encoding="utf-8", newline="\n")


def material_there(out, name):
    return (out / "materials" / f"{name}.material.json").exists()


def toned_to(path, tone):
    mean = surface_bake.mean_light(path).mean(axis=(0, 1))
    wanted = (np.array(tone, dtype=np.float64) / 255.0) ** surface_bake.DECODE
    return [round(float(value), 3) for value in wanted / np.maximum(mean, 1e-4)]


def grained(picture, power):
    light = picture @ LUMA
    return np.clip(light / max(float(light.mean()), 1e-4), 0.0, 1.0) ** power


def soil(path, told, seed):
    with Image.open(path) as opened:
        picture = np.asarray(opened.convert("RGB"), dtype=np.float32) / 255.0
    grain = grained(picture, told["grain"])
    across, down = np.meshgrid(np.linspace(0.0, 1.0, picture.shape[1]), np.linspace(0.0, 1.0, picture.shape[0]))
    blots = grime.blotches(np.random.default_rng([SOIL_SEED, seed]), np.stack([across, down, np.zeros_like(across)], axis=-1), SOIL_BLOTS_CM)
    coal = told["coal"] * walls.eased(blots, -1.0, 1.0)
    surface_bake.saved(picture * (grain * (1.0 - coal))[..., None], path, surface_bake.COLOUR_QUALITY)


def waves(rng, size, longest, shortest):
    across = np.fft.fftfreq(size, 1.0 / size)
    turns = np.hypot(*np.meshgrid(across, across))
    kept = (turns >= size / longest) & (turns <= size / shortest)
    field = np.fft.ifft2(np.fft.fft2(rng.normal(size=(size, size))) * kept / np.maximum(turns, 1.0)).real
    return field / max(float(field.std()), 1e-9)


def streaks(told, size):
    rng = np.random.default_rng([STREAK_SEED, size])
    across, down = np.meshgrid(np.fft.fftfreq(size, 1.0 / size), np.fft.fftfreq(size, 1.0 / size))
    field = np.zeros((size, size))
    for wide, long, strong in told["waves"]:
        turns = np.hypot(across * wide, down * long)
        one = np.fft.ifft2(np.fft.fft2(rng.normal(size=(size, size))) * np.exp(-0.5 * turns**2)).real
        field += strong * one / max(float(one.std()), 1e-9)
    field /= max(float(field.std()), 1e-9)
    return 1.0 - told["dark"] * walls.eased(field, *told["from_to"])


def blurred(field, pixels):
    turns = np.hypot(*np.meshgrid(np.fft.fftfreq(field.shape[1]), np.fft.fftfreq(field.shape[0])))
    return np.fft.ifft2(np.fft.fft2(field) * np.exp(-0.5 * (2.0 * np.pi * turns * pixels) ** 2)).real


def weathered(color, told, size):
    color = np.asarray(color, dtype=np.float64)
    light = np.maximum(color @ LUMA, 1e-3)
    fine = np.log(light)
    sharp = np.exp(np.clip(told["sharpen"] * (fine - blurred(fine, told["sharpen_pixels"])), -0.6, 0.6))
    if "hues" not in told:
        return np.clip(color * sharp[..., None], 0.0, 1.0)
    rng = np.random.default_rng([WEATHER_SEED, size])
    broad = waves(rng, size, size * told["patches"][1], size * told["patches"][0])
    crack = walls.eased(blurred(fine, size * 0.02) - blurred(fine, size * 0.002), *told["cracks"])
    seeped = crack * walls.eased(waves(rng, size, size * told["patches"][1], size * told["patches"][0]), -0.2, 0.9)
    warm = np.clip(walls.eased(broad, -1.3, 1.3) + seeped, 0.0, 1.0)[..., None]
    cold, ochre = (np.array(hue) / float(np.array(hue) @ LUMA) for hue in told["hues"])
    return np.clip(color * sharp[..., None] * (cold * (1.0 - warm) + ochre * warm), 0.0, 1.0)


def calmed(color, told):
    fine = np.log(np.maximum(color @ LUMA, 1e-3))
    broad = blurred(fine, told["pixels"])
    return color * np.exp(told["share"] * (broad.mean() - broad))[..., None]


def without_veins(color, darker, size):
    fine = np.log(np.maximum(color @ LUMA, 1e-3))
    proud = np.clip(fine - blurred(fine, size * VEIN_WIDE), 0.0, 1.0)
    return color * np.exp(-darker * proud)[..., None]


def read_picture(path):
    with Image.open(path) as opened:
        return np.asarray(opened.convert("RGB"), dtype=np.float64) / 255.0


def splits(told, size):
    rng = np.random.default_rng([SPLIT_SEED, size])
    down, across = np.meshgrid(np.arange(size) / size, np.arange(size) / size, indexing="ij")
    depth = np.zeros((size, size))
    for _ in range(told["count"]):
        middle, start, long, wide = rng.uniform(), rng.uniform(), rng.uniform(*told["long"]), rng.uniform(*told["wide"])
        turns = rng.uniform(0.0, 2.0 * np.pi, 2)
        part = np.clip(((down - start) % 1.0) / long, 0.0, 1.0)
        line = middle + SPLIT_WANDER * (np.sin(5.0 * part + turns[0]) + 0.4 * np.sin(17.0 * part + turns[1]))
        away = np.abs((across - line + 0.5) % 1.0 - 0.5)
        half = wide * np.sqrt(np.clip(4.0 * part * (1.0 - part), 0.0, 1.0))
        depth = np.maximum(depth, np.clip(1.0 - away / np.maximum(half, 1e-9), 0.0, 1.0) * (half > 0.0))
    return depth


def split_bumps(bumps, depth, deep):
    lie = bumps * 2.0 - 1.0
    lie[..., 0] += deep * (np.roll(depth, -1, axis=1) - np.roll(depth, 1, axis=1)) / 2.0
    lie[..., 1] -= deep * (np.roll(depth, -1, axis=0) - np.roll(depth, 1, axis=0)) / 2.0
    return lie / np.maximum(np.linalg.norm(lie, axis=-1, keepdims=True), 1e-6) * 0.5 + 0.5


def healed(field, spots):
    field = np.asarray(field, dtype=np.float64)
    down, across = (part / size for part, size in zip(np.indices(field.shape[:2]), field.shape[:2]))
    for middle_x, middle_y, wide, high, moved in spots:
        away = np.maximum(np.abs((across - middle_x + 0.5) % 1.0 - 0.5) / wide, np.abs((down - middle_y + 0.5) % 1.0 - 0.5) / high)
        share = 1.0 - walls.eased(away, 0.6, 1.0)
        share = share.reshape(*share.shape, *(1,) * (field.ndim - 2))
        field = field + (np.roll(field, round(moved * field.shape[0]), axis=0) - field) * share
    return field


def grit(told, size):
    rng = np.random.default_rng([GRIT_SEED, size])
    longest, shortest = told["grain_pixels"]
    grain = waves(rng, size, longest, shortest)
    worn = walls.eased(waves(rng, size, size * 0.5, size * 0.08), -1.2, 0.8)
    pits = walls.eased(waves(rng, size, *told.get("pit_pixels", (3.0 * longest, longest))), *told["pits_from"])
    lines = np.abs(waves(rng, size, size * 0.4, size * 0.03))
    crack = (1.0 - walls.eased(lines, 0.0, told["crack_wide"])) * walls.eased(waves(rng, size, size * 0.6, size * 0.15), *told["cracks_from"])
    return grain * (0.4 + 0.6 * worn), pits, crack


def gritted(color, bumps, told, size):
    grain, pits, crack = grit(told, size)
    light = np.exp(told["grain"] * np.clip(grain, -2.0, 2.0)) * (1.0 - told["dark"] * np.maximum(pits, crack))
    high = told["grain"] * grain - pits - crack
    lie = np.asarray(bumps, dtype=np.float64) * 2.0 - 1.0
    lie[..., 0] -= told["deep"] * (np.roll(high, -1, axis=1) - np.roll(high, 1, axis=1)) / 2.0
    lie[..., 1] += told["deep"] * (np.roll(high, -1, axis=0) - np.roll(high, 1, axis=0)) / 2.0
    return np.clip(color * light[..., None], 0.0, 1.0), lie / np.maximum(np.linalg.norm(lie, axis=-1, keepdims=True), 1e-6) * 0.5 + 0.5


def put_pictures(spec, root, sources, surfaces, out, again, stains=None):
    told = spec["pictures"]
    whole = told["size"]
    size = whole
    for name, entry in told["rock"].items():
        if again or not (out / "textures" / f"{name}.jpg").exists():
            given = {"rock": spec["sources"][entry["rock"]], "rock_like": entry["like"], "grid": [[spec["floors"]["cells"][0]]]}
            scan_import.put_rock(given, root, sources, out, "rock", size, name)
            if "veins" in entry:
                path = out / "textures" / f"{name}.jpg"
                surface_bake.saved(without_veins(read_picture(path), entry["veins"], size), path, surface_bake.COLOUR_QUALITY)
            if "weather" in entry:
                path = out / "textures" / f"{name}.jpg"
                with Image.open(path) as opened:
                    color = np.asarray(opened.convert("RGB"), dtype=np.float64) / 255.0
                surface_bake.saved(weathered(color, entry["weather"], size), path, surface_bake.COLOUR_QUALITY)
            print(f"{name}: {size} pixels", flush=True)
    for name, entry in told["plain"].items():
        if not again and (out / "textures" / f"{name}.jpg").exists():
            continue
        folder = surfaces / entry["folder"]
        size = entry.get("size", whole)
        color = np.asarray(surface_bake.picture(folder, "Color", "RGB", size), dtype=np.float32)
        color = healed(color, entry.get("healed", []))
        color = color * grained(color, entry.get("grain", 0.0))[..., None]
        if "even" in entry:
            color = color + (color.mean(axis=(0, 1)) - color) * entry["even"]
        if "calm" in entry:
            color = calmed(color, entry["calm"])
        if "streaks" in entry:
            color = color * streaks(entry["streaks"], size).astype(np.float32)[..., None]
        grey = (color @ LUMA)[..., None]
        color = grey + (color - grey) * entry.get("saturation", 1.0)
        if "weather" in entry:
            color = weathered(color, entry["weather"], size)
        bumps = healed(surface_bake.bumps(surface_bake.needed(folder, "NormalGL"), size), entry.get("healed", []))
        if "grit" in entry:
            color, bumps = gritted(color, bumps, entry["grit"], size)
        if "splits" in entry:
            depth = splits(entry["splits"], size)
            color, bumps = color * (1.0 - entry["splits"]["dark"] * depth)[..., None], split_bumps(bumps, depth, entry["splits"]["deep"])
        surface_bake.saved(color, out / "textures" / f"{name}.jpg", surface_bake.COLOUR_QUALITY)
        least = entry.get("rough_least", 0.0)
        rough = surface_bake.picture(folder, "Roughness", "L", size)
        rough = least * (255.0 if rough.max() > 1.0 else 1.0) + (1.0 - least) * rough
        surface_bake.saved(surface_bake.surface(rough), out / "textures" / f"{name}_surface.jpg", surface_bake.COLOUR_QUALITY)
        surface_bake.saved(bumps, out / "normals" / f"{name}.jpg", surface_bake.BUMP_QUALITY)
        print(f"{name}: {size} pixels", flush=True)
    size = whole
    for name, entry in spec["materials"]["one"].items():
        picture = entry["picture"]
        color = entry["color"] if "color" in entry else toned_to(out / "textures" / f"{picture}.jpg", entry["tone"])
        members = {"color": color, "color_picture": f"textures/{picture}.jpg", "rough": entry["rough"], "surface_picture": f"textures/{entry.get('surface', picture)}_surface.jpg", "bumps_picture": f"normals/{picture}.jpg"}
        put_material(out, name, members | {member: entry[member] for member in ("shine", "bumps") if member in entry})
    for at, (name, entry) in enumerate(spec["scans"].items()):
        path = out / "materials" / f"{road.SCAN + name}.material.json"
        if again or not material_there(out, road.SCAN + name):
            scan_import.put_pictures(out, road.SCAN + name, glb.Source(sources / entry["file"]), entry["material"], entry["size"])
            if "soil" in entry:
                soil(out / json.loads(path.read_text(encoding="utf-8"))["color_picture"], entry["soil"], at)
        material_file.write(out, road.SCAN + name, {key: value for key, value in json.loads(path.read_text(encoding="utf-8")).items() if key in material_file.ORDER} | {"color": entry["color"]})
    for name, members in road.PLAIN.items():
        put_material(out, name, members)
    if again or not (out / "textures" / f"{road.NOTICE}.jpg").exists():
        surface_bake.saved(road.notice_picture(), out / "textures" / f"{road.NOTICE}.jpg", surface_bake.COLOUR_QUALITY)
    put_material(out, road.NOTICE, road.NOTICE_MEMBERS)
    if again or not (out / "textures" / f"{things_sheet.NAME}.jpg").exists():
        things_sheet.put(spec, sources, surfaces, out)
        print(f"{things_sheet.NAME}: {things_sheet.WIDE * things_sheet.CELL} pixels", flush=True)
    put_material(out, things_sheet.NAME, things_sheet.members())
    for name, entry in spec["materials"]["layers"].items():
        put_material(out, name, {"drawn": "layers", "layers": entry["layers"], "smoothness": spec["materials"]["smoothness"], "repeats": entry["repeats"], **{member: entry[member] for member in ("pools", "mirror") if member in entry}})
    stains = stains or root / told["stains"]
    if not stains.is_dir():
        print(f"{stains} is not there: the kit is made without stain sheets", flush=True)
    for path in sorted(stains.rglob("*")):
        if path.is_file():
            kept = out / path.relative_to(stains)
            kept.parent.mkdir(parents=True, exist_ok=True)
            if again or not kept.exists():
                shutil.copyfile(path, kept)
    for name, entry in spec["materials"].get("stains", {}).items():
        like = json.loads((out / "materials" / f"{entry['like']}.material.json").read_text(encoding="utf-8"))
        made = like | {member: value for member, value in entry.items() if member not in ("like", "what")}
        (out / "materials" / f"{name}.material.json").write_text(json.dumps(made, indent=2) + "\n", encoding="utf-8", newline="\n")


def build(spec, root, sources, surfaces, out, only=None, again=False, meshes_only=False, shrink=scan_import.reduced, stains=None):
    out = corner_kit.safe_folder(root, out)
    kit = Kit(spec, root, sources, shrink)
    for name in wanted(spec, root):
        if only and not any(name.startswith(start) for start in only):
            continue
        for level, ending in enumerate(spec["levels"]):
            if again or not (out / "meshes" / f"{name}{ending}.glb").exists():
                scan_import.put_mesh(out, name + ending, kit.piece(name, level))
    if not meshes_only:
        put_pictures(spec, root, sources, surfaces, out, again, stains)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Make the pieces from which the whole mine is built: walls of three mixed layers for coal, shale, lime, fault stone and brick, boarded walls, floors and roofs for every shape of tile, ten kinds of timber set, packing, corner posts, heaps, falls, roof steps, the rail and the jack, each at three levels of detail, with the weights of the layers painted on their corners. Which pieces are made is what the rule in lay.py asks for. Writes GLBs, pictures and material files into a folder the game does not read. The same input gives the same bytes; a run that is stopped goes on.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/kit.json"))
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--sources", type=Path, default=Path("work/models-in"), help="scanned rock and poles")
    parser.add_argument("--surfaces", type=Path, default=Path("work/cc0"), help="plain CC0 pictures: brick, plaster, wood, bark")
    parser.add_argument("--stains", type=Path, help="the stain sheets and their materials, copied in beside the kit's own; defaults to the folder in the spec")
    parser.add_argument("--out", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--only", nargs="*", help="starts of the names of the pieces to make, such as look_wall_brick")
    parser.add_argument("--meshes-only", action="store_true", help="leave the pictures for another run")
    parser.add_argument("--measure", action="store_true", help="write nothing; print the triangles of every piece against its limit")
    parser.add_argument("--list", action="store_true", help="print the names of the pieces")
    parser.add_argument("--again", action="store_true", help="also remake what is already there")
    args = parser.parse_args(argv)
    spec = json.loads((args.root / args.spec).read_text(encoding="utf-8"))
    names = wanted(spec, args.root)
    if args.list:
        print("\n".join(names))
        return 0
    if args.measure:
        chosen = [name for name in names if not args.only or any(name.startswith(start) for start in args.only)]
        over = measure(spec, Kit(spec, args.root, args.sources), chosen)
        print(f"{len(chosen)} pieces, {over} over their limit")
        return 1 if over else 0
    try:
        build(spec, args.root, args.sources, args.surfaces, args.out or args.root / spec["out"], args.only, args.again, args.meshes_only, stains=args.stains)
    except ValueError as problem:
        parser.error(str(problem))
    return 0


if __name__ == "__main__":
    sys.exit(main())
