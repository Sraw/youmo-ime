#!/usr/bin/env python3
"""What must hold of the app the App Store gets: release-check.py [--test-pack] <Youmo.app or .ipa> <version> <build>.
Every miss is listed, then exit 1; the sizes are printed either way. An .ipa is signed: its certificate, profiles and
entitlements too, for the team RELEASE_TEAM names if set. --test-pack: a text pack signed with the test key passes, to try
the build. Its tests: test_release.py."""
import base64
import datetime
import hashlib
import json
import os
import pathlib
import plistlib
import re
import subprocess
import sys
import tempfile
import zipfile

REPO = pathlib.Path(__file__).resolve().parents[2]
# types of the tests' hooks (#if DEBUG): a type's name stays in the binary, where -O makes a short string a number
HOOKS = {"Youmo": [b"TestNativeFields", b"TestWebField"], "YoumoKeyboard": [b"DebugProxy"]}
NETWORK = re.compile(r"^_(socket|connect|getaddrinfo|gethostbyname|sendto|recvfrom|nw_\w+|CFSocket\w+|CFStreamCreatePair\w+"
                     r"|CFHTTP\w+|OBJC_CLASS_\$_(NSURL(Session|Connection)\w*|WK\w+|NWPath\w*))$")
NETWORK_LIBS = re.compile(r"/(Network|CFNetwork|WebKit|MultipeerConnectivity)\.framework/")
# Apple's required-reason APIs by category: the symbols, the Objective-C methods (no symbols: names in the binary) and the
# reasons an app may give
REASONS = {
    "FileTimestamp": (r"_(getattrlist|getattrlistbulk|fgetattrlist|stat|fstat|fstatat|lstat|getattrlistat"
                      r"|NSFile(Creation|Modification)Date|NSURL(Creation|ContentModification)DateKey)", [],
                      {"DDA9.1", "C617.1", "3B52.1"}),
    "SystemBootTime": (r"_mach_absolute_time", [b"systemUptime"], {"35F9.1", "8FFB.1", "3D61.1"}),
    "DiskSpace": (r"_(statfs|statvfs|fstatfs|fstatvfs|NSURLVolume(AvailableCapacity|TotalCapacity)\w*|NSFileSystem(Free)?Size)", [],
                  {"85F4.1", "E174.1", "7D9E.1", "B728.1"}),
    "ActiveKeyboards": (r"(?!)", [b"activeInputModes"], {"3EC4.1", "54BD.1"}),
    "UserDefaults": (r"_OBJC_CLASS_\$_NSUserDefaults", [], {"CA92.1", "1C8F.1", "AC6B.1"}),
}
misses = []


def need(ok, what):
    if not ok:
        misses.append(what)


def run(*args):
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def plist(path):
    need(path.is_file(), f"no {path.name} in {path.parent.name}")
    return plistlib.loads(path.read_bytes()) if path.is_file() else {}


def size(path):
    return sum(f.stat().st_size for f in path.rglob("*") if f.is_file()) if path.is_dir() else path.stat().st_size


def keys(name):
    lines = (REPO / "app/pack-keys" / name).read_text().splitlines()
    return [base64.b64decode(t) for t in (line.split("#")[0].strip() for line in lines) if t]


# Ed25519 (RFC 8032, 5.1), as Python has none: points as (x, y), slow and enough for one signature
P = 2**255 - 19
L = 2**252 + 27742317777372353535851937790883648493
D = -121665 * pow(121666, -1, P) % P


def add(a, b):
    (x1, y1), (x2, y2) = a, b
    t = D * x1 * x2 * y1 * y2 % P
    return (x1 * y2 + x2 * y1) * pow(1 + t, -1, P) % P, (y1 * y2 + x1 * x2) * pow(1 - t, -1, P) % P


def times(n, a):
    r = (0, 1)
    while n:
        if n & 1:
            r = add(r, a)
        a, n = add(a, a), n >> 1
    return r


def point(raw):
    n = int.from_bytes(raw, "little")
    y, sign = n & (2**255 - 1), n >> 255
    x2 = (y * y - 1) * pow(D * y * y + 1, -1, P) % P
    x = pow(x2, (P + 3) // 8, P)
    if x * x % P != x2:
        x = x * pow(2, (P - 1) // 4, P) % P
    if y >= P or x * x % P != x2:
        return None
    return (P - x if x & 1 != sign else x), y


BASE = point((4 * pow(5, -1, P) % P).to_bytes(32, "little"))


def verifies(key, message, signature):
    r, a, s = point(signature[:32]), point(key), int.from_bytes(signature[32:], "little")
    if len(signature) != 64 or r is None or a is None or s >= L:
        return False
    h = int.from_bytes(hashlib.sha512(signature[:32] + key + message).digest(), "little") % L
    return times(s, BASE) == add(r, times(h, a))


def check_pack(pack, test_pack, handwriting=False):
    """Signed with the release key, of the version this build makes, whole, and without what iOS has none of; [handwriting]:
    the pack Android and HarmonyOS take (harmony/tools/pack-check.py)."""
    with zipfile.ZipFile(pack) as z:
        names = z.namelist()
        if names[:2] != ["manifest.json", "manifest.sig"]:
            return need(False, "the pack has no manifest and signature first")
        # an app maps the pack it carries in place
        need(all(i.compress_type == zipfile.ZIP_STORED for i in z.infolist()),
             "the pack is a release's compressed download, for importing alone: take the build's own (app/build/packs)")
        text, signature = z.read("manifest.json"), z.read("manifest.sig")
        manifest = json.loads(text)
        trusted = any(verifies(k, text, signature) for k in keys("release.pub"))
        if not trusted and test_pack and any(verifies(k, text, signature) for k in keys("test.pub")):
            print("A TEST PACK: no iPhone takes it, not to be shipped")
        else:
            need(trusted, "the pack is not signed with the release key")
        need(manifest["pack"] == "text", "the pack is no text pack")
        wanted = re.search(r"^text\.version=(\d+)$", (REPO / "app/packs.properties").read_text(), re.M)[1]
        need(str(manifest["version"]) == wanted, f"the pack is v{manifest['version']}, not packs.properties' v{wanted}")
        need("engine/pinyin.data" in names and any(n.startswith("handwriting/") for n in names) == handwriting,
             "the pack is iOS's, without handwriting" if handwriting else "the pack is not iOS's")
        need(names[2:] == [f["path"] for f in manifest["files"]], "the pack's files are not those its manifest lists")
        for f in manifest["files"]:
            if f["path"] in names:
                with z.open(f["path"]) as data:
                    need(hashlib.file_digest(data, "sha256").hexdigest() == f["sha256"], f"the pack's {f['path']} is damaged")
    print(f"text pack v{manifest['version']}: {pack.stat().st_size / 1e6:.1f} MB")


def check_privacy(name, manifest, symbols, data):
    declared = {t.get("NSPrivacyAccessedAPIType", "").removeprefix("NSPrivacyAccessedAPICategory"):
                set(t.get("NSPrivacyAccessedAPITypeReasons", [])) for t in manifest.get("NSPrivacyAccessedAPITypes", [])}
    for category, (pattern, methods, valid) in REASONS.items():
        used = sorted(s for s in symbols if re.fullmatch(pattern, s))
        used += [m.decode() for m in methods if b"\0" + m + b"\0" in data]
        given = declared.get(category)
        print(f"{name}: {category}: {' '.join(used) or 'not used'}; {' '.join(sorted(given)) if given else 'no reason declared'}")
        need(not used or given is not None, f"{name}: {used} without {category} in its privacy manifest")
        need(given is None or (given and given <= valid), f"{name}: {category}'s reasons are {sorted(given or [])}, not of {sorted(valid)}")
    need(declared.keys() <= REASONS.keys(), f"{name}: unknown categories {sorted(declared.keys() - REASONS.keys())}")
    need(manifest.get("NSPrivacyTracking") is False, f"{name}: no NSPrivacyTracking false in its privacy manifest")


def check_entitlements(name, entitled, group):
    need(group in entitled.get("com.apple.security.application-groups", []), f"{name}: not signed for the App Group")
    need(not entitled.get("get-task-allow"), f"{name}: signed for debugging (get-task-allow)")


def check_signature(name, said, team):
    """[said]: codesign's account of it; [team] is never named, the log may go elsewhere."""
    need(re.search(r"^Authority=Apple Distribution: ", said, re.M), f"{name}: not signed with an Apple Distribution certificate")
    given = re.search(r"^TeamIdentifier=(\w+)$", said, re.M)
    need(given and (not team or given[1] == team), f"{name}: signed for no team or another than the config's")


def check_profile(name, profile, team, now):
    """Apple refuses each of these, but only once it is sent."""
    need(profile.get("ExpirationDate", now) > now, f"{name}: its provisioning profile has expired")
    need("ProvisionedDevices" not in profile and not profile.get("ProvisionsAllDevices"), f"{name}: its provisioning profile is not the App Store's")
    given = profile.get("TeamIdentifier", [])
    need(given and (not team or given == [team]), f"{name}: its provisioning profile is of no team or another than the config's")


def check_signed(path, team):
    name = path.name
    ok = subprocess.run(["codesign", "--verify", "--strict", "--deep", path], capture_output=True)
    need(ok.returncode == 0, f"{name}: its signature does not verify")
    check_signature(name, subprocess.run(["codesign", "-dvv", path], capture_output=True, text=True).stderr, team)
    embedded = path / "embedded.mobileprovision"
    if not embedded.is_file():
        return need(False, f"{name}: no provisioning profile")
    # plistlib's dates are UTC without saying so
    profile = plistlib.loads(subprocess.run(["security", "cms", "-D", "-i", embedded], check=True, capture_output=True).stdout)
    check_profile(name, profile, team, datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None))


def check_hooks(executable, data):
    for hook in HOOKS.get(executable, []):
        need(hook not in data, f"{executable}: test code ({hook.decode()})")


def check_binary(name, exe):
    archs = run("lipo", "-archs", exe).split()
    need(archs == ["arm64"], f"{name}: {archs}, not arm64 alone")
    platforms = set(re.findall(r"^ *platform (\S+)", run("vtool", "-show-build", exe), re.M))
    need(platforms == {"IOS"}, f"{name}: built for {sorted(platforms)}, not iOS")


def bundle(path, version, build, signed):
    info = plist(path / "Info.plist")
    name = path.name
    need(info.get("CFBundleShortVersionString") == version and info.get("CFBundleVersion") == build,
         f"{name}: version {info.get('CFBundleShortVersionString')} ({info.get('CFBundleVersion')}), not {version} ({build})")
    need(info.get("ITSAppUsesNonExemptEncryption") is False, f"{name}: no ITSAppUsesNonExemptEncryption")
    # the iPhone alone is what the store texts and screenshots are for (project.yml's TARGETED_DEVICE_FAMILY)
    need(info.get("UIDeviceFamily") == [1], f"{name}: devices {info.get('UIDeviceFamily')}, not the iPhone alone")
    exe = path / info.get("CFBundleExecutable", "none")
    manifest = plist(path / "PrivacyInfo.xcprivacy")
    if not exe.is_file():
        return need(False, f"{name}: no executable")
    check_binary(name, exe)
    data = exe.read_bytes()
    check_hooks(exe.name, data)
    need(not any(k in data for k in keys("test.pub")), f"{name}: trusts packs signed with the test key")
    symbols = run("nm", "-u", exe).split()
    net = [s for s in symbols if NETWORK.match(s)]
    need(not net, f"{name}: network symbols {net}")
    libs = [line for line in run("otool", "-L", exe).splitlines() if NETWORK_LIBS.search(line)]
    need(not libs, f"{name}: network frameworks {libs}")
    check_privacy(name, manifest, symbols, data)
    if signed:
        given = subprocess.run(["codesign", "-d", "--entitlements", "-", "--xml", path], check=True, capture_output=True).stdout
        check_signed(path, os.environ.get("RELEASE_TEAM"))
        check_entitlements(name, plistlib.loads(given) if given else {}, info.get("YoumoAppGroup"))
    print(f"{name}: executable {exe.stat().st_size / 1e6:.1f} MB")


def check_app(app, version, build, test_pack=False, signed=False):
    if not app.is_dir():
        return need(False, f"no app at {app}")
    keyboard = app / "PlugIns" / "YoumoKeyboard.appex"
    for b in (app, keyboard):
        bundle(b, version, build, signed)
    if signed:
        tag = plist(app / "Info.plist").get("YoumoSourceTag")
        need(tag == f"ios-v{version}-{build}", f"the source it names is {tag!r}, not ios-v{version}-{build}")
    icons = plist(app / "Info.plist").get("CFBundleIcons", {}).get("CFBundlePrimaryIcon", {})
    need(icons.get("CFBundleIconName") == "AppIcon" and (app / "Assets.car").is_file(), "no app icon")
    packs = list(app.rglob("*.youmopack"))
    pack = keyboard / "pack" / "text.youmopack"
    need(packs == [pack], f"the text pack once, in the keyboard: {[str(p.relative_to(app)) for p in packs]}")
    if pack.is_file():
        check_pack(pack, test_pack)
    for f in app.rglob("*"):
        if f.is_file() and f != pack and b"/Users/" in f.read_bytes():
            need(False, f"{f.relative_to(app)}: a path of this Mac")
    need(not any(app.rglob("clearurls*")), "ClearURLs' rules, which are not to be on iOS")
    others = [p.name for p in app.rglob("*.xctest")] + [p.name for p in app.glob("Frameworks/*")]
    need(not others, f"not the app's: {others}")
    print(f"app {size(app) / 1e6:.1f} MB, of it the keyboard {size(keyboard) / 1e6 if keyboard.is_dir() else 0:.1f} MB")


def main(args):
    test_pack = "--test-pack" in args
    path, version, build = [a for a in args if a != "--test-pack"]
    path = pathlib.Path(path)
    if path.suffix == ".ipa" and path.is_file():
        with tempfile.TemporaryDirectory() as d:
            # ditto, not zipfile: it keeps what the signature is over
            run("ditto", "-x", "-k", path, d)
            check_app(pathlib.Path(d) / "Payload/Youmo.app", version, build, test_pack, signed=True)
    else:
        check_app(path, version, build, test_pack)
    for m in misses:
        print("MISS", m, file=sys.stderr)
    return 1 if misses else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
