import numpy as np

CUFF_AT, SLEEVE_END = 0.1, 1.3
SLEEVE_POWER = 1.25
FOREARM_M = 0.24
ROUND_M = 0.36


def runs(u, v, folds):
    height = np.zeros_like(u)
    for at, where, deep, wide, long, slant in folds:
        round_m = (((u - where + 0.5) % 1.0) - 0.5) * ROUND_M
        along_m = (v - at) * LONG_M
        turn = np.radians(slant)
        run = round_m * np.cos(turn) + along_m * np.sin(turn)
        off = along_m * np.cos(turn) - round_m * np.sin(turn)
        height += deep * np.exp(-((off / wide) ** 2)) * np.exp(-((run / long) ** 2))
    return height


def big_folds(u, v):
    cuff = 0.0035 * np.exp(-(((v - 0.03) / 0.028) ** 2))
    loose = 0.004 * np.clip(v / 0.2, 0.0, 1.0) + 0.005 * np.clip((v - 0.3) / 0.4, 0.0, 1.0)
    crook = (((u - CROOK + 0.5) % 1.0) - 0.5) / 0.16
    hollow = -0.006 * np.exp(-(crook**2)) * np.exp(-(((v - ELBOW) / 0.09) ** 2))
    return 0.0035 + runs(u, v, FOLDS) + cuff + loose + hollow


def wrinkles(u, v):
    return runs(u, v, WRINKLES)


LONG_M = (SLEEVE_END - CUFF_AT) * FOREARM_M
ELBOW = (1.0 - CUFF_AT) / (SLEEVE_END - CUFF_AT)
CROOK = 0.5
FOLDS = (
    (0.045, 0.4, 0.009, 0.005, 0.07, 8.0),
    (0.09, 0.62, 0.006, 0.004, 0.05, -14.0),
    (0.135, 0.88, 0.008, 0.005, 0.06, -10.0),
    (0.17, 0.3, 0.005, 0.004, 0.045, 16.0),
    (0.21, 0.12, 0.007, 0.005, 0.05, 20.0),
    (0.33, 0.55, 0.007, 0.006, 0.08, 32.0),
    (0.47, 0.72, 0.006, 0.006, 0.07, -30.0),
    (ELBOW - 0.07, CROOK + 0.03, 0.009, 0.005, 0.06, -22.0),
    (ELBOW - 0.035, CROOK, 0.014, 0.006, 0.05, -10.0),
    (ELBOW + 0.005, CROOK + 0.02, 0.008, 0.005, 0.04, 0.0),
    (ELBOW + 0.045, CROOK - 0.02, 0.012, 0.006, 0.055, 14.0),
    (ELBOW + 0.09, CROOK - 0.05, 0.007, 0.006, 0.06, 26.0),
    (0.93, 0.35, 0.005, 0.008, 0.06, -35.0),
)
WRINKLES = (
    (0.03, 0.15, 0.0016, 0.002, 0.04, -6.0),
    (0.065, 0.8, 0.002, 0.0022, 0.05, 12.0),
    (0.11, 0.25, 0.0018, 0.002, 0.035, -20.0),
    (0.15, 0.55, 0.0022, 0.0025, 0.045, 18.0),
    (0.19, 0.7, 0.0015, 0.002, 0.03, -25.0),
    (0.25, 0.4, 0.002, 0.0025, 0.05, 38.0),
    (0.29, 0.95, 0.0014, 0.002, 0.04, -40.0),
    (0.38, 0.3, 0.0018, 0.0025, 0.06, 45.0),
    (0.43, 0.6, 0.0016, 0.0022, 0.05, -35.0),
    (0.55, 0.45, 0.002, 0.0025, 0.05, 28.0),
    (0.6, 0.7, 0.0018, 0.0022, 0.045, -30.0),
    (ELBOW - 0.09, CROOK - 0.08, 0.0022, 0.0025, 0.04, 24.0),
    (ELBOW - 0.015, CROOK + 0.1, 0.0025, 0.0022, 0.035, -12.0),
    (ELBOW + 0.025, CROOK - 0.1, 0.0024, 0.0025, 0.04, 8.0),
    (ELBOW + 0.07, CROOK + 0.08, 0.002, 0.0022, 0.04, 20.0),
    (0.9, 0.6, 0.0016, 0.0025, 0.05, -28.0),
)
