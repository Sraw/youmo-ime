#!/usr/bin/env python3
"""The licences page of the iOS and HarmonyOS apps, with each licence's text: licenses.py <ios|ohos|android> <out.json>, a list
of {title, credits: [{name, licence, url, text}]}. Android's page has the crates from here, the rest its own. The data's rows are credits.json's, LicensesFragment.kt's engineData
in Chinese; the libraries' are libraries/ and, on HarmonyOS, harmony/ink/licenses and harmony/voice/licenses; the crates' are cargo's (CARGO: which).

A licence's text: the .txt beside a library's .json, the crate's own files, else texts/."""
import json
import os
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
APPS = {
    "android": ("youmo-engine-ffi", "aarch64-linux-android", []),
    "ios": ("youmo-engine-ios", "aarch64-apple-ios", []),
    "ohos": ("youmo-engine-ohos", "aarch64-unknown-linux-ohos", [REPO / "harmony/ink/licenses", REPO / "harmony/voice/licenses"]),
}
# the rules the clipboards of Android and HarmonyOS have
NOT_ON = {"ios": {"ClearURLs-Rules"}}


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
    for path in (p for d in [HERE / "libraries", *APPS[app][2]] for p in d.glob("*.json") if p.stem not in NOT_ON.get(app, ())):
        lib = json.loads(read(path))
        own = path.with_suffix(".txt")
        # Common Crawl has terms of use, no licence: its description says so
        text = read(own) if own.exists() else "\n\n".join(map(standard, lib["licenses"])) or lib["description"]
        found.append(credit(f"{lib['uniqueId']}:{lib['artifactVersion']}", ", ".join(lib["licenses"]) or "见网站",
                            lib["website"], text))
    return sorted(found, key=lambda c: c["name"].lower())


def cargo(*args):
    return subprocess.run([os.environ.get("CARGO", "cargo"), *args], check=True, stdout=subprocess.PIPE, text=True,
                          cwd=REPO / "lib/engine-rs").stdout


def crate_text(package):
    """The licence the crate is taken under: MIT's text where it is a choice, else Apache's, else all the crate has;
    with it Unicode's, for the tables of a crate that has them. A crate without any: its repository's, or the standard."""
    files = sorted(p for p in pathlib.Path(package["manifest_path"]).parent.iterdir()
                   if p.is_file() and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "UNLICENSE")))
    for kind in ("MIT", "APACHE"):
        if any(kind in p.name.upper() for p in files):
            files = [p for p in files if kind in p.name.upper() or "UNICODE" in p.name.upper()]
            break
    if files:
        return "\n\n".join(map(read, files))
    repository = (package["repository"] or "").rstrip("/").split("/")[-1]
    return standard(repository if (HERE / "texts" / f"{repository}.txt").exists() else package["license"])


def crates(app):
    package, target, _ = APPS[app]
    tree = cargo("tree", "--locked", "-p", package, "--target", target, "-e", "normal,no-proc-macro",
                 "--prefix", "none", "--no-dedupe", "--format", "{p}")
    linked = {tuple(line.split()[:2]) for line in tree.splitlines()}
    packages = json.loads(cargo("metadata", "--locked", "--format-version", "1", "--filter-platform", target))["packages"]
    found = [credit(f"{p['name']}:{p['version']}", p["license"] or "",
                    p["repository"] or f"https://crates.io/crates/{p['name']}", crate_text(p))
             # the project's own have no source
             for p in packages if p["source"] and (p["name"], f"v{p['version']}") in linked]
    if not found:
        sys.exit("no crates found")
    return sorted(found, key=lambda c: c["name"]) + [
        credit("Rust 标准库" if app != "android" else "rust-lang/rust", "MIT OR Apache-2.0", "https://github.com/rust-lang/rust/blob/main/COPYRIGHT", standard("rust"))]


def page(app):
    if app == "android":
        return [{"title": "Rust 库", "credits": crates(app)}]
    own = credit("幽默输入法", "LGPL-2.1-or-later", "https://github.com/Sraw/youmo-ime", standard("LGPL-2.1"))
    return [
        {"title": "", "credits": [own]},
        {"title": "数据、模型和图标", "credits": data(app)},
        {"title": "第三方代码和数据", "credits": libraries(app)},
        {"title": "Rust 库", "credits": crates(app)},
    ]


if __name__ == "__main__":
    pathlib.Path(sys.argv[2]).write_text(json.dumps(page(sys.argv[1]), ensure_ascii=False), encoding="utf-8")
