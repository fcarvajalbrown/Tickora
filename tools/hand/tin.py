import numpy as np

ARC = (80.0, 280.0)
OUT_M = 0.0755
SPAN_M = (0.065, 0.171)
ROUND_M = float(np.radians(ARC[1] - ARC[0])) * OUT_M
HIGH_M = SPAN_M[1] - SPAN_M[0]
RIB_M = 0.053
DENTS = (
    (0.04, 0.028, 0.013, 0.0038),
    (0.075, 0.082, 0.015, 0.0045),
    (0.112, 0.024, 0.017, 0.0036),
    (0.15, 0.078, 0.013, 0.0042),
    (0.185, 0.034, 0.014, 0.0046),
    (0.215, 0.086, 0.012, 0.003),
)


def pushed_in(along, high):
    found = np.zeros(np.broadcast(along, high).shape)
    for at, up, wide, deep in DENTS:
        found = found + deep * np.exp(-(((along - at) ** 2 + (high - up) ** 2) / wide**2))
    return found
