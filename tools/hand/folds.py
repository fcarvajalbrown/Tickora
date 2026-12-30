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


LONG_M = (SLEEVE_END - CUFF_AT) * FOREARM_M
ELBOW = (1.0 - CUFF_AT) / (SLEEVE_END - CUFF_AT)
CROOK = 0.5
FOLDS = (
    (0.05, 0.4, 0.0045, 0.009, 0.09, 6.0),
    (0.105, 0.85, 0.0035, 0.009, 0.085, -8.0),
    (0.165, 0.35, 0.004, 0.01, 0.09, 10.0),
    (0.24, 0.75, 0.003, 0.011, 0.085, -14.0),
    (0.36, 0.45, 0.0025, 0.013, 0.09, 18.0),
    (0.48, 0.7, 0.003, 0.012, 0.085, -16.0),
    (ELBOW - 0.13, CROOK + 0.06, 0.0045, 0.01, 0.09, -14.0),
    (ELBOW - 0.06, CROOK, 0.006, 0.01, 0.085, -7.0),
    (ELBOW + 0.01, CROOK + 0.03, 0.0045, 0.009, 0.08, 3.0),
    (ELBOW + 0.08, CROOK - 0.04, 0.005, 0.01, 0.085, 12.0),
    (0.95, 0.35, 0.003, 0.012, 0.085, -16.0),
)
