SIDE = 1024
METRES_ROUND = 1.0
MARGIN = 2

SHEETS = {
    "near_iron": (
        ("painted_a", "painted", 144),
        ("painted_b", "jointed", 144),
        ("bar_a", "bar", 104),
        ("bar_b", "black_bar", 104),
        ("plate_a", "plate", 88),
        ("plate_b", "plate", 224),
        ("bronze", "bronze", 152),
        ("rope", "rope", 64),
    ),
    "near_wagon": (
        ("plank_a", "banded_wood", 172),
        ("plank_b", "wood", 172),
        ("plank_c", "banded_wood", 172),
        ("edge", "wood", 44),
        ("end", "end_grain", 52),
        ("raw", "raw_wood", 36),
        ("band", "plate", 64),
        ("wheel", "wheel_face", 256),
        ("tread", "tread", 56),
    ),
    "near_engine": (
        ("cast", "cast", 464),
        ("hose", "rubber", 48),
        ("edge", "worn_edge", 40),
        ("iron", "oily", 88),
        ("steel", "bright", 40),
        ("belt", "leather", 48),
        ("copper", "copper", 40),
        ("faces", "faces", 256),
    ),
}


def strip(sheet, name):
    top = 0
    for found, _, rows in SHEETS[sheet]:
        if found == name:
            return 1.0 - (top + MARGIN) / SIDE, 1.0 - (top + rows - MARGIN) / SIDE
        top += rows
    raise KeyError(f"{sheet} has no strip {name}")
