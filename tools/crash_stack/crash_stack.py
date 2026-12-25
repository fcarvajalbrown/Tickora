import argparse
import ctypes
import os
import pathlib
import re
import struct
import sys
import tempfile
import urllib.request
import uuid

SYSTEM = pathlib.Path(os.environ["SystemRoot"], "System32")
SERVER = "https://msdl.microsoft.com/download/symbols"
DEFAULT_MODULES = ["ntdll.dll", "KernelBase.dll", "kernel32.dll", "d3d12.dll", "D3D12Core.dll", "D3D12SDKLayers.dll", "dxgi.dll", "dxgidebug.dll", "D3DCompiler_47.dll", "ucrtbase.dll", "msvcrt.dll"]
CLIENT = uuid.UUID("27fe5639-8407-4f47-8364-ee118fb08ac8")
CONTROL = uuid.UUID("5182e668-105e-416e-ad92-24ef800424ba")
OPEN_DUMP, END_SESSION = 19, 26
OPEN_LOG, CLOSE_LOG, EXECUTE, WAIT_FOR_EVENT = 8, 9, 66, 93


def pdb_identity(module):
    data = module.read_bytes()
    at = data.find(b"RSDS")
    while at >= 0:
        name = data[at + 24 : data.index(b"\0", at + 24)]
        if name.lower().endswith(b".pdb"):
            age = struct.unpack_from("<I", data, at + 20)[0]
            key = uuid.UUID(bytes_le=data[at + 4 : at + 20]).hex.upper() + f"{age:X}"
            return pathlib.PureWindowsPath(name.decode()).name, key
        at = data.find(b"RSDS", at + 4)
    return None


def fetch_symbols(modules, store):
    for module in modules:
        path = SYSTEM / module
        if not path.exists():
            continue
        identity = pdb_identity(path)
        if identity is None:
            continue
        name, key = identity
        target = store / name / key / name
        if target.exists():
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        request = urllib.request.Request(f"{SERVER}/{name}/{key}/{name}", headers={"User-Agent": "Microsoft-Symbol-Server/10.0"})
        try:
            with urllib.request.urlopen(request, timeout=120) as reply:
                target.write_bytes(reply.read())
        except OSError as error:
            print(f"no symbols for {module}: {error}", file=sys.stderr)


def call(interface, slot, kinds, *values):
    table = ctypes.cast(interface, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))).contents
    function = ctypes.WINFUNCTYPE(ctypes.c_long, ctypes.c_void_p, *kinds)(table[slot])
    code = function(interface, *values)
    if code < 0:
        raise OSError(f"debugger call {slot} failed with {code & 0xFFFFFFFF:#x}")


def run(dump, commands, symbols):
    engine = ctypes.WinDLL(str(SYSTEM / "dbgeng.dll"))
    client, control = ctypes.c_void_p(), ctypes.c_void_p()
    if engine.DebugCreate(CLIENT.bytes_le, ctypes.byref(client)) < 0:
        raise OSError("dbgeng.dll gave no client")
    call(client, 0, [ctypes.c_char_p, ctypes.c_void_p], CONTROL.bytes_le, ctypes.byref(control))
    text, wide, number = ctypes.c_char_p, ctypes.c_ulong, ctypes.c_ulong
    call(client, OPEN_DUMP, [text], str(dump).encode())
    call(control, WAIT_FOR_EVENT, [wide, number], 0, 0xFFFFFFFF)
    with tempfile.TemporaryDirectory() as folder:
        log = pathlib.Path(folder, "log.txt")
        call(control, OPEN_LOG, [text, wide], str(log).encode(), 0)
        for command in [f".sympath {symbols}", ".reload", *commands]:
            try:
                call(control, EXECUTE, [wide, text, wide], 0, command.encode(), 0)
            except OSError as error:
                print(f"{command}: {error}", file=sys.stderr)
        call(control, CLOSE_LOG, [])
        call(client, END_SESSION, [wide], 0)
        return log.read_text(errors="replace")


def main():
    parser = argparse.ArgumentParser(description="Print the stacks of a Windows crash dump with the debugger engine that Windows ships.")
    parser.add_argument("dump", type=pathlib.Path)
    parser.add_argument("--symbols", type=pathlib.Path, required=True, help="folder that keeps the downloaded symbols")
    parser.add_argument("--module", action="append", default=[], help="another System32 module to fetch symbols for")
    parser.add_argument("--command", action="append", help="debugger command; the default prints the crash and every thread")
    arguments = parser.parse_args()
    symbols = arguments.symbols.resolve()
    fetch_symbols(DEFAULT_MODULES + arguments.module, symbols)
    commands = arguments.command or [".exr -1", ".ecxr", "kc 60", "~*kc 40"]
    text = run(arguments.dump.resolve(), commands, f"{symbols};srv*{symbols}")
    print(re.sub(r"\r", "", text))


if __name__ == "__main__":
    main()
