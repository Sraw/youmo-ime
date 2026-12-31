#!/usr/bin/env python3
"""What must hold of the macOS installer: check-package.py <pkg> <shown> <numbers> <least macOS> [--signed].
It is unpacked beside itself and never installed; its files are listed with owner and mode. Every miss is listed, then exit 1.
A name found is never printed. Its tests: test_package.py."""
import base64
import pathlib
import plistlib
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

REPO = pathlib.Path(__file__).resolve().parents[2]
WAITS = "/Library/Application Support/Youmo/new"
# app: its bundle id, its program
APPS = {"幽默输入法.app": ("io.github.sraw.inputmethod.youmo", "Youmo"),
        "幽默输入法设置.app": ("io.github.sraw.youmo.settings", "youmo-settings")}
SETTINGS = list(APPS)[1]
SCRIPTS = {"preinstall", "postinstall", "place"}
MACHO = (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe")
VOICE = "youmo-voice"
MICROPHONE = {"com.apple.security.device.audio-input": True}
PRIVATE = {"a path of this Mac": re.compile(rb"/Users/|/private/(tmp|var)/|/opt/homebrew"),
           "a private key": re.compile(rb"BEGIN [A-Z ]*PRIVATE KEY")}
misses = []


def need(ok, what):
    if not ok:
        misses.append(what)


def run(*args):
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def test_keys():
    lines = (REPO / "app/pack-keys/test.pub").read_text().splitlines()
    return [base64.b64decode(t) for t in (line.split("#")[0].strip() for line in lines) if t]


def names():
    """The person's: of this account, and of every certificate in the keychain, with its team."""
    said = run("security", "find-identity", "-v")
    found = {run("id", "-F").strip()}
    for name, team in re.findall(r'"[^":]+: (.+?)(?: \((\w+)\))?"$', said, re.M):
        found |= {name, team}
    # one word, as an account is called, is in the bundle ids too
    return {n.encode() for n in found if len(n) >= 10 or " " in n}


def check_bom(lines):
    """[lines]: lsbom's name, mode, owner and group, a tab between."""
    top = set()
    for name, mode, owner, group in (line.split("\t") for line in lines):
        mode = int(mode, 8)
        need((owner, group) == ("0", "0"), f"{name}: of {owner}/{group}, not root's")
        kind, rights = mode & 0o170000, mode & 0o7777
        program = re.fullmatch(r"\./[^/]+/Contents/MacOS/[^/]+", name)
        if kind == 0o040000 or program:
            need(rights == 0o755, f"{name}: mode {rights:o}, not 755")
        else:
            need(rights == 0o644, f"{name}: mode {rights:o}, not 644")
        need(kind in (0o040000, 0o100000), f"{name}: neither a file nor a folder")
        need(not re.search(r"/(\._[^/]*|\.DS_Store)$", name), f"{name}: macOS's own leavings")
        top.add(name.split("/")[1] if "/" in name else "")
    need(top - {""} == set(APPS), f"it lays {sorted(top - {''})}")


def check_info(info, numbers):
    """PackageInfo, as an element."""
    need(info.get("install-location") == WAITS, f"it goes to {info.get('install-location')}")
    need(info.get("auth") == "root", "it does not ask for the password")
    need(info.get("version") == numbers, f"version {info.get('version')}, not {numbers}")
    need(not list(info.iterfind("relocate/bundle")), "an app of the same name elsewhere would be taken for ours")
    need(not list(info.iterfind("bundle-version/bundle")), "an older build would not go in over a newer")
    need({s.tag for s in info.iterfind("scripts/*")} == {"preinstall", "postinstall"}, "its scripts are not both run")


def check_distribution(root, numbers, least):
    domains = root.find("domains")
    need(domains is not None and domains.get("enable_localSystem") == "true"
         and domains.get("enable_currentUserHome") == domains.get("enable_anywhere") == "false", "it can go elsewhere than to /Library")
    need([v.get("min") for v in root.iter("os-version")] == [least], f"it asks for another macOS than {least}")
    need(root.find("options").get("hostArchitectures") == "arm64", "not for arm64 alone")
    need(all(v in (None, numbers) for v in (r.get("version") for r in root.iter("pkg-ref"))), f"not version {numbers}")


def check_private(name, data, known):
    for what, pattern in PRIVATE.items():
        found = pattern.search(data)
        need(not found, f"{name}: {what}" + (f", at {found.start()}" if found else ""))
    need(not any(k in data for k in known), f"{name}: a person's or a team's name")


def rights(exe):
    said = subprocess.run(["codesign", "-d", "--entitlements", "-", "--xml", exe], capture_output=True).stdout
    return plistlib.loads(said) if said else {}


def check_program(name, exe, least, signed):
    archs = run("lipo", "-archs", exe).split()
    need(archs == ["arm64"], f"{name}: {archs}, not arm64 alone")
    minimum = re.findall(r"^ *minos (\S+)", run("vtool", "-show-build", exe), re.M)
    need(minimum == [least], f"{name}: for macOS {minimum}, not {least}")
    need(not any(k in exe.read_bytes() for k in test_keys()), f"{name}: trusts packs signed with the test key")
    said = subprocess.run(["codesign", "-dvv", exe], capture_output=True, text=True).stderr
    need(re.search(r"flags=\S*\bruntime\b", said), f"{name}: without the hardened runtime")
    # those of an app's own programs are check_rights', and an app within one has none
    need("/Contents/MacOS/" in name and name.count(".app/") == 1 or not rights(exe), f"{name}: may {sorted(rights(exe))}, which nothing needs")
    if signed:
        need(re.search(r"^Authority=Developer ID Application: ", said, re.M), f"{name}: not signed with a Developer ID")
        need(re.search(r"^Timestamp=", said, re.M), f"{name}: signed without a timestamp")


def check_files(folder, least, signed, known):
    for f in sorted(folder.rglob("*")):
        if not f.is_file():
            continue
        name = str(f.relative_to(folder))
        if f.read_bytes()[:4] in MACHO:
            check_program(name, f, least, signed)
            # a certificate has its owner's name, which macOS shows everybody: the rest is to have none
            subprocess.run(["codesign", "--remove-signature", f], check=True, capture_output=True)
        elif "_CodeSignature" in name:
            continue
        check_private(name, f.read_bytes(), known)


def check_rights(app, info):
    """The microphone for an app that listens and the program that does it, and nothing for any other."""
    listens = "NSMicrophoneUsageDescription" in info
    programs = {p.name: p for p in (app / "Contents/MacOS").iterdir()}
    need(not listens or VOICE in programs, f"{app.name}: asks for the microphone, and has no {VOICE}")
    for name, exe in programs.items():
        may, wanted = rights(exe), MICROPHONE if listens else {}
        need(may == wanted, f"{app.name}, {name}: may {sorted(may)}, not {sorted(wanted)}")


def check_app(app, shown, numbers, least):
    ident, program = APPS[app.name]
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    said = [info.get(k) for k in ("CFBundleIdentifier", "CFBundleExecutable", "YoumoVersion", "LSMinimumSystemVersion")]
    need(said == [ident, program, shown, least], f"{app.name}: {said}, not {[ident, program, shown, least]}")
    if app.name == SETTINGS:
        need(info.get("CFBundleLocalizations") == ["zh-Hans", "en"], f"{app.name}: languages {info.get('CFBundleLocalizations')}")
        notices = app / "Contents/Resources/licenses.txt"
        need(notices.is_file() and "uniffi" in notices.read_text(), f"{app.name}: no licences of what it holds of others'")
    check_rights(app, info)
    end = numbers.split(".")[-1]
    need(info.get("CFBundleShortVersionString") + "." + end == numbers and info.get("CFBundleVersion").endswith("." + end),
         f"{app.name}: not version {numbers}")
    ok = subprocess.run(["codesign", "--verify", "--strict", "--deep", app], capture_output=True)
    need(ok.returncode == 0, f"{app.name}: its signature does not verify")


def check(pkg, shown, numbers, least, signed):
    with tempfile.TemporaryDirectory(dir=pkg.parent) as d:
        out = pathlib.Path(d) / "x"
        run("pkgutil", "--expand-full", pkg, out)
        check_distribution(ET.parse(out / "Distribution").getroot(), numbers, least)
        need([p.name for p in out.glob("*.pkg")] == ["youmo.pkg"], "another package inside")
        inner = out / "youmo.pkg"
        check_info(ET.parse(inner / "PackageInfo").getroot(), numbers)
        lines = run("lsbom", "-p", "fmug", inner / "Bom").splitlines()
        check_bom(lines)
        for line in lines:
            name, mode, owner, group = line.split("\t")
            print(f"{int(mode, 8) & 0o7777:o} {owner}/{group} {WAITS}{name[1:]}")
        scripts = {p.name: p for p in (inner / "Scripts").iterdir()}
        need(set(scripts) == SCRIPTS, f"scripts {sorted(scripts)}")
        need(all(p.stat().st_mode & 0o777 == 0o755 for p in scripts.values()), "a script that cannot be run")
        apps = sorted((inner / "Payload").iterdir())
        for app in apps:
            check_app(app, shown, numbers, least)
        check_files(out, least, signed, names())
    if signed:
        said = subprocess.run(["pkgutil", "--check-signature", pkg], capture_output=True, text=True).stdout
        need("Developer ID Installer: " in said, "the package is not signed with a Developer ID")
    print(f"{pkg.name}: {pkg.stat().st_size / 1e6:.1f} MB, arm64, macOS {least} or later, "
          + ("Developer ID" if signed else "signed ad hoc"))


if __name__ == "__main__":
    given = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(given) != 4:
        sys.exit(__doc__)
    check(pathlib.Path(given[0]).resolve(), *given[1:], "--signed" in sys.argv)
    for miss in misses:
        print("BAD", miss)
    sys.exit(1 if misses else 0)
