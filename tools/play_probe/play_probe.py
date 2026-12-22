import argparse
import ctypes
import json
import os
import subprocess
import sys
import time
from ctypes import wintypes

SCAN_CODES = {
    "w": 0x11,
    "a": 0x1E,
    "s": 0x1F,
    "d": 0x20,
    "e": 0x12,
    "f": 0x21,
    "r": 0x13,
    "shift": 0x2A,
    "escape": 0x01,
}

INPUT_MOUSE = 0
INPUT_KEYBOARD = 1
KEYEVENTF_KEYUP = 0x0002
KEYEVENTF_SCANCODE = 0x0008
MOUSEEVENTF_MOVE = 0x0001
WM_CLOSE = 0x0010
SW_RESTORE = 9
ULONG_PTR = ctypes.c_size_t


class MouseInput(ctypes.Structure):
    _fields_ = [
        ("dx", wintypes.LONG),
        ("dy", wintypes.LONG),
        ("mouseData", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class KeyboardInput(ctypes.Structure):
    _fields_ = [
        ("wVk", wintypes.WORD),
        ("wScan", wintypes.WORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class InputUnion(ctypes.Union):
    _fields_ = [("mi", MouseInput), ("ki", KeyboardInput)]


class Input(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("union", InputUnion)]


class Abort(Exception):
    pass


def load_libraries():
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    enum_proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = [enum_proc, wintypes.LPARAM]
    user32.GetForegroundWindow.restype = wintypes.HWND
    user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user32.GetWindowThreadProcessId.restype = wintypes.DWORD
    user32.IsWindowVisible.argtypes = [wintypes.HWND]
    user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
    user32.SetForegroundWindow.argtypes = [wintypes.HWND]
    user32.BringWindowToTop.argtypes = [wintypes.HWND]
    user32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
    user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
    user32.AttachThreadInput.argtypes = [wintypes.DWORD, wintypes.DWORD, wintypes.BOOL]
    user32.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(Input), ctypes.c_int]
    user32.SendInput.restype = wintypes.UINT
    return user32, kernel32, enum_proc


class Probe:
    def __init__(self, process):
        self.process = process
        self.user32, self.kernel32, self.enum_proc = load_libraries()
        self.window = None
        self.held = set()

    def owner(self, window):
        pid = wintypes.DWORD()
        self.user32.GetWindowThreadProcessId(window, ctypes.byref(pid))
        return pid.value

    def area(self, window):
        rect = wintypes.RECT()
        self.user32.GetWindowRect(window, ctypes.byref(rect))
        return max(rect.right - rect.left, 0) * max(rect.bottom - rect.top, 0)

    def find_window(self, timeout):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise Abort(f"the process exited with {self.process.returncode} before showing a window")
            found = []

            def visit(window, _):
                if self.owner(window) == self.process.pid and self.user32.IsWindowVisible(window):
                    found.append(window)
                return True

            self.user32.EnumWindows(self.enum_proc(visit), 0)
            sized = [window for window in found if self.area(window) > 0]
            if sized:
                self.window = max(sized, key=self.area)
                return
            time.sleep(0.05)
        raise Abort("no window appeared")

    def is_foreground(self):
        window = self.user32.GetForegroundWindow()
        return bool(window) and self.process.poll() is None and self.owner(window) == self.process.pid

    def bring_to_foreground(self, timeout):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.is_foreground():
                return
            current = self.kernel32.GetCurrentThreadId()
            foreground = self.user32.GetForegroundWindow()
            other = self.user32.GetWindowThreadProcessId(foreground, None) if foreground else 0
            attached = bool(other) and bool(self.user32.AttachThreadInput(current, other, True))
            self.user32.ShowWindow(self.window, SW_RESTORE)
            self.user32.BringWindowToTop(self.window)
            self.user32.SetForegroundWindow(self.window)
            if attached:
                self.user32.AttachThreadInput(current, other, False)
            time.sleep(0.2)
        raise Abort("the window could not be brought to the foreground")

    def send(self, event, label):
        if not self.is_foreground():
            raise Abort(f"the foreground window is not the launched process; {label} was not sent")
        if self.user32.SendInput(1, ctypes.byref(event), ctypes.sizeof(Input)) != 1:
            raise Abort(f"SendInput failed for {label}: {ctypes.get_last_error()}")
        print(f"probe: sent {label}", flush=True)

    def key(self, name, down):
        flags = KEYEVENTF_SCANCODE | (0 if down else KEYEVENTF_KEYUP)
        union = InputUnion(ki=KeyboardInput(0, SCAN_CODES[name], flags, 0, 0))
        self.send(Input(INPUT_KEYBOARD, union), f"{'press' if down else 'release'} {name}")
        if down:
            self.held.add(name)
        else:
            self.held.discard(name)

    def mouse(self, dx, dy):
        union = InputUnion(mi=MouseInput(dx, dy, 0, MOUSEEVENTF_MOVE, 0, 0))
        self.send(Input(INPUT_MOUSE, union), f"mouse {dx} {dy}")

    def run(self, steps):
        for step in steps:
            (kind, value), = step.items()
            if kind == "wait":
                time.sleep(float(value))
            elif kind == "press":
                self.key(value, True)
            elif kind == "release":
                self.key(value, False)
            elif kind == "mouse":
                self.mouse(int(value[0]), int(value[1]))
            elif kind == "close":
                return

    def close(self):
        if self.window and self.process.poll() is None:
            self.user32.PostMessageW(self.window, WM_CLOSE, 0, 0)
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            print("probe: the window did not close, ending the process", flush=True)
            self.process.kill()
            self.process.wait(timeout=10)
        print(f"probe: process {self.process.pid} ended with {self.process.returncode}", flush=True)


def check_steps(steps):
    for step in steps:
        if not isinstance(step, dict) or len(step) != 1:
            raise ValueError(f"each step is an object with one key, got {step!r}")
        (kind, value), = step.items()
        if kind not in ("press", "release", "mouse", "wait", "close"):
            raise ValueError(f"unknown step {kind!r}")
        if kind in ("press", "release") and value not in SCAN_CODES:
            raise ValueError(f"unknown key {value!r}")


def game_arguments(options):
    name = os.path.basename(options.exe).lower()
    if name.startswith("coal-mine") and "--skip-menu" not in options.arguments:
        return ["--skip-menu", *options.arguments]
    return options.arguments


def main():
    parser = argparse.ArgumentParser(
        description="Launch a game and drive it with real keyboard and mouse input."
    )
    parser.add_argument("steps", help="JSON file with the list of steps")
    parser.add_argument("exe", help="the program to launch")
    parser.add_argument("arguments", nargs=argparse.REMAINDER, help="arguments for the program")
    options = parser.parse_args()
    if sys.platform != "win32":
        parser.error("this probe needs Windows")
    with open(options.steps, encoding="utf-8") as handle:
        steps = json.load(handle)
    check_steps(steps)
    probe = Probe(subprocess.Popen([os.path.abspath(options.exe), *game_arguments(options)]))
    try:
        probe.find_window(20)
        probe.bring_to_foreground(5)
        probe.run(steps)
        return 0
    except Abort as reason:
        print(f"probe: aborted: {reason}", flush=True)
        if probe.held:
            print(f"probe: left pressed, tap on the keyboard to clear: {sorted(probe.held)}", flush=True)
        return 1
    finally:
        probe.close()


if __name__ == "__main__":
    sys.exit(main())
