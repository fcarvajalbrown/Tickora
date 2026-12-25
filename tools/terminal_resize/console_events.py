"""Write down every size event that Windows' console gives to the program in it.

usage: console_events.py LOG
"""

import ctypes
import sys
from ctypes import wintypes

STD_INPUT, STD_OUTPUT = -10, -11
WINDOW_INPUT = 0x0008
KEY_EVENT, SIZE_EVENT = 0x0001, 0x0004


class Coord(ctypes.Structure):
    _fields_ = [("x", ctypes.c_short), ("y", ctypes.c_short)]


class Record(ctypes.Structure):
    _fields_ = [("kind", wintypes.WORD), ("padding", wintypes.WORD), ("size", Coord), ("rest", ctypes.c_byte * 12)]


class Rect(ctypes.Structure):
    _fields_ = [(name, ctypes.c_short) for name in ("left", "top", "right", "bottom")]


class ScreenInfo(ctypes.Structure):
    _fields_ = [("size", Coord), ("cursor", Coord), ("colours", wintypes.WORD), ("window", Rect), ("largest", Coord)]


def main():
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.GetStdHandle.restype = wintypes.HANDLE
    keys = wintypes.HANDLE(kernel.GetStdHandle(STD_INPUT))
    screen = wintypes.HANDLE(kernel.GetStdHandle(STD_OUTPUT))
    if ctypes.sizeof(Record) != 20 or not kernel.SetConsoleMode(keys, WINDOW_INPUT):
        sys.exit("the console does not give events")
    with open(sys.argv[1], "a", encoding="utf-8", buffering=1) as log:
        print("ready", flush=True)
        record, count, info = Record(), wintypes.DWORD(), ScreenInfo()
        while kernel.ReadConsoleInputW(keys, ctypes.byref(record), 1, ctypes.byref(count)):
            kernel.GetConsoleScreenBufferInfo(screen, ctypes.byref(info))
            window = f"{info.window.right - info.window.left + 1}x{info.window.bottom - info.window.top + 1}"
            if record.kind == SIZE_EVENT:
                log.write(f"signal {window} event {record.size.x}x{record.size.y}\n")
            elif record.kind == KEY_EVENT:
                log.write(f"key {window}\n")


if __name__ == "__main__":
    main()
