#!/usr/bin/env python3
"""The DLL that is registered on Windows on ARM: no code, only where each kind of program finds the text service.

    win/tools/arm64x.py <out dir>    youmo_tip.dll, to be beside youmo_tip_arm64.dll and youmo_tip_x64.dll

ARM64 programs and x64 ones load the one file that is registered (32-bit ones have a registry of their own). In an ARM64X
file each finds its own list of functions: here both lists only name the DLL of its kind. Linked by the rust-lld of win/'s
Rust, from two objects written here, as that needs no compiler for C.
"""

import os
import struct
import subprocess
import sys
import tempfile

WIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FUNCTIONS = ["DllCanUnloadNow", "DllGetClassObject", "DllRegisterServer", "DllUnregisterServer"]
ARM64, ARM64EC = 0xAA64, 0xA641
LOAD_CONFIG = 0x140


def empty(machine):
    """An object with nothing but a load configuration, where the linker says how the file differs for x64 programs."""
    config = struct.pack("<I", LOAD_CONFIG).ljust(LOAD_CONFIG, b"\0")
    data = 20 + 40
    header = struct.pack("<HHIIIHH", machine, 1, 0, data + len(config), 1, 0, 0)
    read_only_aligned_8 = 0x40000040 | 0x00400000
    section = struct.pack("<8sIIIIIIHHI", b".rdata", 0, 0, len(config), data, 0, 0, 0, 0, read_only_aligned_8)
    name = b"_load_config_used\0"
    external, in_section_1 = 2, 1
    symbol = struct.pack("<IIIhHBB", 0, 4, 0, in_section_1, 0, external, 0)
    return header + section + config + symbol + struct.pack("<I", 4 + len(name)) + name


def rust_lld():
    """The one of the toolchain win/ is built with."""

    def rustc(*args):
        return subprocess.run(["rustc", *args], cwd=WIN, check=True, capture_output=True, text=True).stdout

    host = next(line.split()[1] for line in rustc("-vV").splitlines() if line.startswith("host:"))
    program = "rust-lld.exe" if os.name == "nt" else "rust-lld"
    return os.path.join(rustc("--print", "sysroot").strip(), "lib", "rustlib", host, "bin", program)


def main():
    out = os.path.join(os.path.abspath(sys.argv[1]), "youmo_tip.dll")
    with tempfile.TemporaryDirectory() as folder:
        for machine, kind in ((ARM64, "arm64"), (ARM64EC, "x64")):
            with open(os.path.join(folder, f"{kind}.obj"), "wb") as f:
                f.write(empty(machine))
            with open(os.path.join(folder, f"{kind}.def"), "w") as f:
                lines = [f"    {name} = youmo_tip_{kind}.{name}\n" for name in FUNCTIONS]
                f.write("LIBRARY youmo_tip.dll\nEXPORTS\n" + "".join(lines))
        subprocess.run(
            [rust_lld(), "-flavor", "link", "/nologo", "/dll", "/noentry", "/nodefaultlib", "/noimplib", "/WX",
             "/machine:arm64x", "/defarm64native:arm64.def", "/def:x64.def", "/out:" + out, "arm64.obj", "x64.obj"],
            cwd=folder, check=True)
    print(out)


if __name__ == "__main__":
    main()
