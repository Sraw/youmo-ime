#!/usr/bin/env python3
"""The types ArkTS is compiled against (entry/src/main/cpp/types/*/index.d.ts, written by hand) name what the libraries
export: a name in one alone is undefined only when the app calls it. Reads the sources: python3 harmony/tools/test_doors.py."""
import pathlib
import re
import unittest

REPO = pathlib.Path(__file__).resolve().parents[2]
TYPES = REPO / "harmony/entry/src/main/cpp/types"
LIBRARIES = {"libyoumo_ohos": "ffi-ohos", "libyoumo_voice": "voice-ohos"}
# what a class of the library implements, for ArkTS alone
ARKTS = {"TouchRules"}


def bare(source):
    """[source] without comments, what is in strings blanked but in napi's own attributes"""
    source = re.sub(r"/\*.*?\*/|//[^\n]*", "", source, flags=re.S)
    # the ways the crate writes napi's attribute: for the target alone, and by its own macros (ffi-ohos's lib.rs)
    source = re.sub(r'#\[cfg_attr\(target_env = "ohos", (?:napi_derive_ohos::)?(napi\b.*?)\)\]', r"#[\1]", source).replace("napi_derive_ohos::napi", "napi")
    source = source.replace("object! {", "#[napi(object)]").replace("choice! {", "#[napi(string_enum)]")
    return "\n".join(line if "napi" in line else re.sub(r'"(\\.|[^"\\])*"', '""', line) for line in source.splitlines())


def camel(name):
    # as napi names a Rust function or field; convert_case takes a digit for no new word
    head, *rest = name.removeprefix("r#").split("_")
    return head + "".join(w[:1].upper() + w[1:] for w in rest)


def body(source, at):
    """what the first braces from [at] hold"""
    start = source.index("{", at)
    depth = 0
    for i in range(start, len(source)):
        depth += {"{": 1, "}": -1}.get(source[i], 0)
        if not depth:
            return source[start + 1:i]
    raise ValueError(source[at:at + 80])


ATTRIBUTE = r"(?:#\[(?:[^\[\]]|\[[^\]]*\])*\]\s*)*"
NAPI = re.compile(r"#\[napi(?:\(([^]]*)\))?\]\s*" + ATTRIBUTE + r"(?:pub(?:\([a-z]+\))? )?(?:const )?(?:unsafe )?(fn|struct|enum|impl)\b(?:<[^>]*>)?\s*(\w+)(?! for )\b")


def exported(crate):
    """{name: the members of a class, object or enum, None for a function} the crate's napi attributes export"""
    found = {}
    root = REPO / "lib/engine-rs"
    # and what ffi-ohos hands on of another's: the kept lists' objects, the module both backups' bindings include
    more = [*(root / "kept/src").glob("*.rs"), root / "backup/door/door.rs"] if crate == "ffi-ohos" else []
    for path in [*(root / crate / "src").glob("*.rs"), *more]:
        source = bare(path.read_text())
        # the test library's own, not in the app's
        while m := re.search(r'#\[cfg\(feature = "[^)]*\)\]\s*#\[napi', source):
            source = source[:m.start()] + source[source.index(block := body(source, m.end()), m.end()) + len(block) + 1:]
        inside = []
        for m in NAPI.finditer(source):
            how, kind, name = m[1] or "", m[2], m[3]
            if kind == "impl":
                members = found.setdefault(name, set())
                block = body(source, m.end())
                inside.append((m.end(), source.index("{", m.end()) + len(block)))
                for f in NAPI.finditer(block):
                    if "constructor" not in (f[1] or ""):
                        members.add(renamed(f[1], f[3]))
            elif kind == "fn":
                if not any(a <= m.start() <= b for a, b in inside):
                    found[renamed(how, name)] = None
            else:
                members = found.setdefault(name, set())
                if "object" in how:
                    members |= {camel(f) for f in re.findall(r"^\s*(?:pub(?:\([a-z]+\))? )?((?:r#)?\w+)\s*:(?!:)", body(source, m.end()), re.M)}
                elif kind == "enum":
                    members |= words(body(source, m.end()))
        # door.rs's `mirrors!`: <name> of <the crate's> { <its choices> }
        found |= {m[1]: words(m[2]) for m in re.finditer(r"(\w+) of \w+ \{([^}$]*)\}", source)}
    return found


def words(text):
    return set(re.findall(r"\w+", text))


def renamed(how, name):
    js = re.search(r'js_name = "(\w+)"', how or "")
    return js[1] if js else camel(name)


def declared(library):
    """the same of its index.d.ts"""
    source = re.sub(r"/\*.*?\*/|//[^\n]*", "", (TYPES / library / "index.d.ts").read_text(), flags=re.S)
    found = {}
    for m in re.finditer(r"^export (?:declare )?(const|function|class|interface|enum) (\w+)", source, re.M):
        members = None
        if m[1] in ("class", "interface", "enum"):
            # nested types and parameters are not members: only what stands at the braces' own depth
            flat, depth = "", 0
            for c in body(source, m.end()):
                depth -= c in ")}]"
                flat += c if not depth else ""
                depth += c in "({["
            members = {n for n in re.findall(r"(?:^|[;,\n])\s*(?:static |readonly |get )*(\w+)\??\s*[(:=]", flat)} - {"constructor"}
        found[m[2]] = members
    # a choice of names
    for m in re.finditer(r"^export type (\w+) = ([^;]*);", source, re.M):
        found[m[1]] = words(m[2])
    return found


class DoorsTest(unittest.TestCase):
    maxDiff = None

    def test_the_types_name_what_the_libraries_export(self):
        for library, crate in LIBRARIES.items():
            with self.subTest(library):
                rust, types = exported(crate), declared(library)
                self.assertGreater(len(types), 0)
                wrong = [f"{n}: not in the library" for n in types.keys() - rust.keys() - ARKTS]
                wrong += [f"{n}: not in index.d.ts" for n in rust if n not in types]
                for name in rust.keys() & types.keys():
                    ours, theirs = rust[name] or set(), types[name] or set()
                    wrong += [f"{name}.{m}: not in the library" for m in theirs - ours] + [f"{name}.{m}: not in index.d.ts" for m in ours - theirs]
                self.assertEqual([], sorted(wrong))


if __name__ == "__main__":
    unittest.main()
