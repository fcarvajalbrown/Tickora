"""Run a command that hears Ctrl+C, also from a parent that ignores it.

usage: with_ctrl_c.py COMMAND [ARGUMENT ...]
"""

import ctypes
import subprocess
import sys

if len(sys.argv) < 2:
    sys.exit(__doc__)
if sys.platform == "win32":
    ctypes.windll.kernel32.SetConsoleCtrlHandler(None, False)
sys.exit(subprocess.run(sys.argv[1:]).returncode)
