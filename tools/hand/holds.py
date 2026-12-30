LANTERN_TURNS = -15.0
WIRE_TOP = (0.25, 0.0, 0.1538)

POSES = {
    "hand_lamp": {
        "kind": "grip",
        "straight": True,
        "handle": (WIRE_TOP, LANTERN_TURNS),
        "bar": 0.0085,
        "knuckles_up": 25.0,
        "aside": 0.003,
        "past_the_knuckles": -0.005,
        "under_the_knuckles": 0.0255,
        "flesh_gives": -0.0008,
        "thumb_gives": 0.0018,
        "askew": -6.0,
        "at_the_knuckle": {2: 62, 3: 64, 4: 64, 5: 62},
        "thumb_bends": (10, 25),
        "thumb_over": (0.6, 0.1),
        "gather": (-2.0, -1.0, 1.0, 2.0),
        "at": (0.25, 0.0, 0.1403),
        "first": (-0.2588, -0.9659, 0.0),
        "second": (-0.6, 0.5, -0.6),
        "forearm": (-0.6, 0.5, -0.6),
        "eye": (-0.44, -0.215, 0.12),
        "toward": (0.5, -0.215, 0.05),
    },
    "hand_can": {
        "kind": "grip",
        "fingers": ((12, 62, 40), (16, 66, 42), (20, 68, 44), (24, 70, 46)),
        "thumb": ((26, -14), (22, 0), (30, 0)),
        "mirror": True,
        "at": (-0.007, 0.029, 0.0),
        "first": (0.0, 0.0, 1.0),
        "second": (-6.4, -21.6, -14.4),
        "forearm": (-6.4, -21.6, -14.4),
        "eye": (-0.35, 0.2, 0.2),
        "toward": (0.0, 0.0, 0.0),
    },
    "hand_carry": {
        "kind": "grip",
        "straight": True,
        "bar": 0.0098,
        "next_bar": 0.053,
        "heel_up": 4,
        "past_the_knuckles": -0.005,
        "under_the_knuckles": 0.027,
        "flesh_gives": 0.0,
        "thumb_gives": 0.0018,
        "askew": -6.0,
        "at_the_knuckle": {2: 62, 3: 64, 4: 64, 5: 62},
        "thumb_bends": (10, 20),
        "thumb_under": (0.55, 0.35),
        "gather": (-2.0, -1.0, 1.0, 2.0),
        "mirror": True,
        "at": (0.0, 0.0, 0.0014),
        "first": (-0.17, -0.98, 0.0),
        "second": (-0.94, 0.02, -0.04),
        "forearm": (-0.94, 0.02, -0.04),
        "eye": (-0.5, 0.17, 0.12),
        "toward": (0.0, 0.0, 0.0),
    },
    "hand_reach": {
        "kind": "open",
        "mirror": True,
        "fingers": ((8, 16, 10), (12, 20, 12), (16, 24, 14), (22, 28, 16)),
        "spread": (-6, -2, 3, 9),
        "thumb": ((8, -18), (10, 0), (14, 0)),
        "at": (0.0, 0.0, 0.0),
        "first": (1.0, 0.0, -0.12),
        "second": (0.0, -1.0, 0.0),
        "forearm": (-20.0, 18.0, -1.0),
        "most": 28.0,
        "eye": (-0.3, 0.12, 0.25),
        "toward": (0.05, 0.0, 0.0),
    },
}

STAGGERED = {2: 54, 3: 62, 4: 68, 5: 72}
APART = (1.5, 0.5, -0.5, -1.5)


def tried(name, without=(), **changed):
    return {key: value for key, value in {**POSES[name], **changed}.items() if key not in without}


TRIES = {
    "hand_carry_try_a": tried("hand_carry", ("thumb_under",), thumb_over=(0.6, 0.1)),
    "hand_carry_try_b": tried("hand_carry", ("thumb_under",), thumb_over=(0.6, 0.1), at_the_knuckle=STAGGERED, gather=APART),
    "hand_carry_try_c": tried("hand_carry", ("thumb_under",), thumb_over=(0.45, 0.3), at_the_knuckle=STAGGERED, gather=APART, under_the_knuckles=0.03, heel_up=10),
    "hand_carry_try_d": tried("hand_carry", at_the_knuckle=STAGGERED, gather=APART),
    "hand_lamp_try_a": tried("hand_lamp", knuckles_up=40.0),
    "hand_lamp_try_b": tried("hand_lamp", knuckles_up=40.0, at_the_knuckle=STAGGERED, gather=APART),
    "hand_lamp_try_c": tried("hand_lamp", at_the_knuckle=STAGGERED, gather=APART),
}
