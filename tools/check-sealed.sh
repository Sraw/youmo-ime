#!/bin/sh
# Is the key Sogou's encrypted skins are opened with in a build? In the Android app's and the web page's it must be, in the
# iPhone's and HarmonyOS's it must not (export compliance: they hold no decryption of it).
#   tools/check-sealed.sh in|out <file or folder>...     a library, a .wasm, an app's folder, an .apk, .ipa, .hap or .app
# Looked for as the source has it (lib/engine-rs/scene/src/skin/files.rs): the start of the key's hex and of the IV's, in
# either case, and of their bytes, in every file and in the files of a ZIP. `in`: each must hold both. Exit 1: not so.
set -eu
exec python3 -I - "$(cd "$(dirname "$0")/.." && pwd)/lib/engine-rs/scene/src/skin/files.rs" "$@" <<'E2'
import io, pathlib, re, sys, zipfile, zlib

source, want, *given = sys.argv[1:] + [""] * (3 - len(sys.argv))
if want not in ("in", "out") or not given:
    sys.exit("check-sealed.sh in|out <file or folder>...")
text = pathlib.Path(source).read_text()
told = {}
for name in ("SOGOU_KEY", "SOGOU_IV"):
    said = re.search(rf'const {name}: &str =\s*"([0-9A-Fa-f]{{32,}})"', text)
    if not said:
        sys.exit(f"check-sealed.sh: no {name} in {source}: nothing to look for")
    start = said[1][:16]
    told[name] = [start.upper().encode(), start.lower().encode(), bytes.fromhex(start)]


def held(data):
    found = {name for name, forms in told.items() if any(form in data for form in forms)}
    if data[:4] == b"PK\3\4":
        try:
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                for entry in z.infolist():
                    found |= held(z.read(entry))
        except (zipfile.BadZipFile, zlib.error, NotImplementedError, RuntimeError, EOFError) as e:
            sys.exit(f"check-sealed.sh: a ZIP in {', '.join(given)} does not read, so what is in it is not known: {e}")
    return found


failed = False
if missing := [p for p in given if not pathlib.Path(p).exists()]:
    sys.exit(f"check-sealed.sh: no {', '.join(missing)}")
for path in map(pathlib.Path, given):
    files = sorted(f for f in path.rglob("*") if f.is_file() and not f.is_symlink()) if path.is_dir() else [path]
    if not files:
        sys.exit(f"check-sealed.sh: nothing in {path}")
    found = {name: [] for name in told}
    for f in files:
        for name in held(f.read_bytes()):
            found[name].append(f)
    wrong = [name for name, where in found.items() if bool(where) != (want == "in")]
    failed |= bool(wrong)
    for name in wrong:
        where = found[name]
        print(f"{path}: Sogou's {name} is " + ("not in it" if want == "in" else f"in {', '.join(map(str, where))}"), file=sys.stderr)
    if not wrong:
        print(f"{path}: Sogou's key is {'in it' if want == 'in' else f'in none of its {len(files)} files'}")
sys.exit(failed)
E2
