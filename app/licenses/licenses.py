#!/usr/bin/env python3
"""What an app holds of others' and under which licence, with each licence's text: licenses.py <app> <out> [<target>], the app one
of APPS, the target another than its own there. <out>.json: a page of the iOS and HarmonyOS apps, a list of {title, credits: [{name, licence, url, text}]}.
<out>.txt: the file in a desktop's package, each text once. Android's page has the crates from here, the rest its own. The data's rows are credits.json's, LicensesFragment.kt's engineData
in Chinese; the libraries' are libraries/ and, on HarmonyOS, harmony/ink/licenses and harmony/voice/licenses; the crates' are cargo's (CARGO: which).

A licence's text: the .txt beside a library's .json, the crate's own files, else texts/."""
import json
import os
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
ENGINE = "lib/engine-rs"
# the target, the crates of each workspace that are in the app, and where what else is linked in has its licences
APPS = {
    "android": ("aarch64-linux-android", {ENGINE: ["youmo-engine-ffi"]}, []),
    "ios": ("aarch64-apple-ios", {ENGINE: ["youmo-engine-ios"]}, []),
    "ohos": ("aarch64-unknown-linux-ohos", {ENGINE: ["youmo-engine-ohos"]}, ["harmony/ink/licenses", "harmony/voice/licenses"]),
    "windows": ("x86_64-pc-windows-msvc", {"win": ["youmo-tip", "youmo-engine-win", "youmo-settings-win", "youmo-setup", "youmo-start"]},
                ["win/licenses"]),
    # with the process that listens
    "windows-voice": ("x86_64-pc-windows-msvc",
                      {"win": ["youmo-tip", "youmo-engine-win", "youmo-settings-win", "youmo-setup", "youmo-start"], ENGINE: ["youmo-desk-voice"]},
                      ["win/licenses", "harmony/ink/licenses", "harmony/voice/licenses"]),
    "macos": ("aarch64-apple-darwin", {"win": ["youmo-settings-win"], ENGINE: ["youmo-engine-mac", "youmo-desk-voice"]},
              ["harmony/ink/licenses", "harmony/voice/licenses"]),
    "linux": ("x86_64-unknown-linux-gnu", {"linux": ["youmo-door", "youmo-engine-linux", "youmo-ibus", "youmo-settings-linux"]}, []),
}
# the rules the clipboards of Android and HarmonyOS have
CLEAR_URLS = "ClearURLs-Rules"
# in a crate's folder, but not in what is made of it
ASIDE = {"assets", "benches", "docs", "examples", "tests"}


def read(path):
    return path.read_text(encoding="utf-8").strip()


def standard(licence):
    """The text of an SPDX licence, or of a file in texts/ by its name."""
    name = licence.removesuffix("-or-later").removesuffix("-only")
    return read(REPO / "LICENSE" if name == "LGPL-2.1" else HERE / "texts" / f"{name}.txt")


def credit(name, licence, url, text):
    return {"name": name, "licence": licence, "url": url, "text": text}


def data(app):
    return [credit(c["name"], c["licence"], c["url"], standard(c.get("text", c["licence"])))
            for c in json.loads(read(HERE / "credits.json")) if c.get("only", app) == app]


def libraries(app):
    found = []
    for path in (p for d in [HERE / "libraries", *(REPO / d for d in APPS[app][2])] for p in d.glob("*.json")):
        if path.stem == CLEAR_URLS and app not in ("android", "ohos"):
            continue
        lib = json.loads(read(path))
        own = path.with_suffix(".txt")
        # Common Crawl has terms of use, no licence: its description says so
        text = read(own) if own.exists() else "\n\n".join(map(standard, lib["licenses"])) or lib["description"]
        found.append(credit(f"{lib['uniqueId']}:{lib['artifactVersion']}", ", ".join(lib["licenses"]) or "见网站",
                            lib["website"], text))
    return sorted(found, key=lambda c: c["name"].lower())


def cargo(workspace, *args):
    return subprocess.run([os.environ.get("CARGO", "cargo"), *args], check=True, stdout=subprocess.PIPE, text=True,
                          cwd=REPO / workspace).stdout


def crate_text(package):
    """The licence the crate is taken under: MIT's text where it is a choice, else Apache's, else all the crate has; with it
    those of what it holds of others', as Unicode's tables. A crate without any: its repository's, or the standard."""
    root, licence = pathlib.Path(package["manifest_path"]).parent, package["license"] or ""
    found = sorted(p for p in root.rglob("*") if p.is_file() and p.suffix != ".rs" and p.relative_to(root).parts[0] not in ASIDE
                   and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "UNLICENSE")))
    files, within = [p for p in found if p.parent == root], [p for p in found if p.parent != root]
    for kind in ("MIT", "APACHE") if " AND MIT" not in licence and " AND Apache" not in licence else ():
        if any(kind in p.name.upper() for p in files):
            files = [p for p in files if kind in p.name.upper() or "UNICODE" in p.name.upper()]
            break
    if files:
        return "\n\n".join(map(read, files + within))
    repository = (package["repository"] or "").rstrip("/").split("/")[-1]
    try:
        return "\n\n".join([standard(repository if (HERE / "texts" / f"{repository}.txt").exists() else licence), *map(read, within)])
    except FileNotFoundError:
        sys.exit(f"{package['name']} {package['version']} ({licence or 'no licence named'}) has no licence text: "
                 f"put its repository's into app/licenses/texts/{repository or package['name']}.txt")


def linked(workspace, roots, target):
    """Cargo's packages that are in the `roots`, but for the project's own."""
    tree = cargo(workspace, "tree", "--locked", *(word for root in roots for word in ("-p", root)), "--target", target,
                 "-e", "normal,no-proc-macro", "--prefix", "none", "--no-dedupe", "--format", "{p}")
    there = {tuple(line.split()[:2]) for line in tree.splitlines()}
    packages = json.loads(cargo(workspace, "metadata", "--locked", "--format-version", "1", "--filter-platform", target))["packages"]
    # the project's own have no source
    return [p for p in packages if p["source"] and (p["name"], f"v{p['version']}") in there]


def crates(app, target=None):
    own, workspaces, _ = APPS[app]
    packages = {(p["name"], p["version"]): p for at, roots in workspaces.items() for p in linked(at, roots, target or own)}
    found = [credit(f"{name}:{version}", p["license"] or "", p["repository"] or f"https://crates.io/crates/{name}", crate_text(p))
             for (name, version), p in packages.items()]
    if not found:
        sys.exit("no crates found")
    return sorted(found, key=lambda c: c["name"]) + [
        credit("Rust 标准库" if app != "android" else "rust-lang/rust", "MIT OR Apache-2.0", "https://github.com/rust-lang/rust/blob/main/COPYRIGHT", standard("rust"))]


def page(app, target=None):
    if app == "android":
        return [{"title": "Rust 库", "credits": crates(app, target)}]
    own = credit("幽默输入法", "LGPL-2.1-or-later", "https://github.com/Sraw/youmo-ime", standard("LGPL-2.1"))
    return [
        {"title": "", "credits": [own]},
        {"title": "数据、模型和图标", "credits": data(app)},
        {"title": "第三方代码和数据", "credits": libraries(app)},
        {"title": "Rust 库", "credits": crates(app, target)},
    ]


def plain(sections):
    """For a file: what is under the same text together, over it."""
    out = ["幽默输入法用到的开源软件和数据，以及它们的许可。源码在各自写的网址\n"
           "What Youmo IME holds of others', and under which licences. The source of each is at its address"]
    for section in sections:
        out += [f"{'=' * 20} {section['title']} {'=' * 20}"] if section["title"] else []
        texts = {}
        for c in section["credits"]:
            texts.setdefault(c["text"], []).append(f"{c['name']}\n    {c['licence']}\n    {c['url']}")
        for text, names in texts.items():
            out += ["-" * 72 + "\n" + "\n".join(names), text.replace("\r\n", "\n")]
    return "\n\n".join(out) + "\n"


if __name__ == "__main__":
    made = page(sys.argv[1], *sys.argv[3:])
    out = pathlib.Path(sys.argv[2])
    out.write_text(plain(made) if out.suffix == ".txt" else json.dumps(made, ensure_ascii=False), encoding="utf-8")
