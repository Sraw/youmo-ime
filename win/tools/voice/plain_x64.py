"""Of a function that several objects define the linker keeps one. No such function of youmo-voice may be kept from an
object built for AVX where one built for plain x64 has it too: it would end the process on a processor without. What only llama.cpp's
objects have, on ggml's own types, does not count: it is run only once the processor was looked at (voice_models.rs,
fa_cpu_missing). The rest of them does, as their global objects are made as the program starts.

plain_x64.py <llvm-nm> <the program's /MAP> <youmo_voice.lib> <the program>
"""
import collections
import re
import struct
import subprocess
import sys


def rank(name):
    if "avx512_2bit.cpp" in name:  # neither intrinsics nor switches
        return 0
    if re.search(r"avx512|amx", name, re.I):
        return 2
    return 1 if re.search(r"avx|fma3|f16c|ggml-cpu", name, re.I) else 0


def main(nm, link_map, lib, program):
    head = open(program, "rb").read(4096)
    made = struct.unpack_from("<I", head, struct.unpack_from("<I", head, 0x3C)[0] + 8)[0]
    if not re.search(rf"^ Timestamp is {made:08x}\b", open(link_map, errors="replace").read(1000), re.M):
        sys.exit("the map is of another program")
    kept = {}
    for line in open(link_map, errors="replace"):
        m = re.match(r"\s*0001:[0-9a-f]+\s+(\S+)\s+[0-9a-f]+\s+(?:f\s+)?(?:i\s+)?(\S.*)$", line)
        if m:
            kept[m[1]] = m[2].strip()
    defined, at = collections.defaultdict(set), ""
    table = subprocess.run([nm, "--defined-only", lib], capture_output=True, text=True, errors="replace", check=True).stdout
    for line in table.splitlines():
        m = re.match(r"[0-9a-f]+ [TW] (\S+)$", line)
        if m:
            defined[m[1]].add(at)
        elif line.endswith(":"):
            at = line[:-1].replace("\\", "/")
    ranks = collections.Counter(rank(o) for o in set().union(*defined.values()))
    known = sum(1 for name in kept if name in defined)
    if not ranks[0] or not ranks[1] or known < 1000:
        sys.exit(f"nothing to compare: objects {dict(ranks)}, {known} of the program's functions known")
    wrong = []
    for name, o in kept.items():
        # the map has no folders, and ggml's for AVX are known by theirs alone
        last = o.split(":")[-1]
        most = max((rank(d) for d in defined.get(name, ()) if d.split("/")[-1] == last), default=0)
        if any(rank(d) < most for d in defined.get(name, ()) if "llama_cpp-build/" not in d or "ggml_" not in name):
            wrong.append((name, o))
    for name, o in wrong[:20]:
        print(f"{name[:100]} is kept from {o}")
    if wrong:
        sys.exit(f"{len(wrong)} functions are kept from objects built for AVX")
    print(f"{known} functions known, none kept from an AVX object that a plain one has")


main(*sys.argv[1:])
