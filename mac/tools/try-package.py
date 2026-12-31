#!/usr/bin/env python3
"""Tries a package as its user would, in a virtual Mac made for it and deleted at the end: try-package.py <pkg> <text pack> [--keep].
package.sh tries every package so before anybody gets it: the self-tests type on fields of their own, and one that passed them all
typed no Chinese in a real one. By docs/macos.md: opened as from a browser, let through in Privacy & Security, installed; out
and in again, as the settings program's first page says; there the pack imported and the input method turned on; nihao in Notes
and TextEdit, by ours and with no error in the system's log.
It sees the screen by VNC, reads it with Vision and has the mouse and the keys; ssh is for copying in and looking after.
YOUMO_VM: a folder with `key` (ssh) and `guest.pw`, those of the user `test` of the machine cloned (YOUMO_VM_FROM, else
youmo-clean, of tart's; macOS in English). Neither is ever printed. macOS runs two virtual machines at once, no more.
--keep: the machine stays, running, under its name."""
import os
import pathlib
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
KEYS = dict(enter=0xff0d, tab=0xff09, esc=0xff1b, bksp=0xff08, space=0x20, up=0xff52, down=0xff54, home=0xff50, end=0xff57,
            pgdn=0xff56, shift=0xffe1, ctrl=0xffe3, cmd=0xffe9, opt=0xffe7)
UPPER = '~!@#$%^&*()_+{}|:"<>?ABCDEFGHIJKLMNOPQRSTUVWXYZ'
SOURCE = "io.github.sraw.inputmethod.youmo"


class Failed(Exception):
    pass


class Screen:
    """The guest's screen, mouse and keys."""

    def __init__(self, address, see, folder):
        pw, host, port = re.fullmatch(r"vnc://:(.*)@(.*):(\d+)", address).groups()
        self.see, self.folder, self.shots, self.address = see, folder, 0, (pw, host, int(port))
        self.connect()

    def connect(self):
        pw, host, port = self.address
        self.s = socket.create_connection((host, port), 30)
        self.take(12)
        self.s.sendall(b"RFB 003.008\n")
        self.take(self.take(1)[0])
        self.s.sendall(b"\x02")
        # VNC's DES takes each byte of the key the other way round
        key = bytes(int(f"{b:08b}"[::-1], 2) for b in pw.encode()[:8].ljust(8, b"\0")).hex()
        self.s.sendall(subprocess.run(["/usr/bin/openssl", "enc", "-des-ecb", "-nopad", "-K", key], input=self.take(16),
                                      capture_output=True, check=True).stdout)
        if self.take(4) != b"\0\0\0\0":
            raise Failed("the virtual machine's VNC refused")
        self.s.sendall(b"\x01")
        self.w, self.h = struct.unpack(">HH", self.take(4))
        self.take(16)
        self.take(struct.unpack(">I", self.take(4))[0])
        self.s.sendall(struct.pack(">BxHii", 2, 2, 0, -223))

    def take(self, n):
        got = bytearray()
        while len(got) < n:
            some = self.s.recv(min(n - len(got), 1 << 20))
            if not some:
                raise Failed("the virtual machine is gone")
            got += some
        return bytes(got)

    def shot(self, name=None):
        """A picture of the screen, a BMP file."""
        for _ in range(5):
            try:
                self.s.settimeout(3)
                pixels = self.pixels()
                break
            except socket.timeout:
                # Apple's server now and then answers a connection no more
                self.s.close()
                self.connect()
        else:
            raise Failed("the virtual machine shows no picture")
        # one to read is of no use after it, and there are hundreds
        self.shots += bool(name)
        out = self.folder / (f"{self.shots:03}-{name}.bmp" if name else "now.bmp")
        head = struct.pack("<2sIHHIIiiHHIIiiII", b"BM", 54 + len(pixels), 0, 0, 54, 40, self.w, -self.h, 1, 32, 0, len(pixels), 0, 0, 0, 0)
        out.write_bytes(head + pixels)
        return out

    def pixels(self):
        ask = lambda: self.s.sendall(struct.pack(">BBHHHH", 3, 0, 0, 0, self.w, self.h))
        ask()
        pixels, got = bytearray(self.w * self.h * 4), 0
        while got < self.w * self.h:
            kind = self.take(1)[0]
            if kind == 3:
                self.take(3)
                self.take(struct.unpack(">I", self.take(4))[0])
            if kind != 0:
                continue
            for _ in range(struct.unpack(">xH", self.take(3))[0]):
                x, y, w, h, encoding = struct.unpack(">HHHHi", self.take(12))
                if encoding == -223:
                    self.w, self.h, got = w, h, 0
                    pixels = bytearray(w * h * 4)
                    ask()
                    continue
                data = self.take(w * h * 4)
                for row in range(h):
                    at = ((y + row) * self.w + x) * 4
                    pixels[at:at + w * 4] = data[row * w * 4:(row + 1) * w * 4]
                got += w * h
        return pixels

    def read(self, name=None):
        """What is written on the screen: [(x, y, width, height, text)]."""
        said = subprocess.run([self.see, self.shot(name)], capture_output=True, text=True, check=True).stdout
        return [(*map(int, line.split("\t")[:4]), line.split("\t", 4)[4]) for line in said.splitlines()]

    def find(self, text, within=None, last=False):
        """The middle of the line of just that text, None where there is none. `text`: a pattern. `within`: x, y, x2, y2."""
        # a button's edge may be read as one letter more
        found = [(x + w // 2, y + h // 2) for x, y, w, h, t in self.read() if re.fullmatch(f"(?:{text}).?", t.strip())]
        a, b, c, d = within or (0, 0, self.w, self.h)
        found = [(x, y) for x, y in found if a <= x <= c and b <= y <= d]
        return found[-1 if last else 0] if found else None

    def wait(self, text, seconds=30, **where):
        end = time.time() + seconds
        while time.time() < end:
            at = self.find(text, **where)
            if at:
                return at
            time.sleep(0.5)
        self.shot("missing")
        raise Failed(f"not on the screen: {text}")

    def pointer(self, x, y, button=0):
        self.s.sendall(struct.pack(">BBHH", 5, button, x, y))
        time.sleep(0.05)

    def click(self, at, times=1):
        self.pointer(*at)
        time.sleep(0.2)
        for _ in range(times):
            self.pointer(*at, 1)
            self.pointer(*at)
        time.sleep(0.5)

    def press(self, text, seconds=30, times=1, **where):
        self.click(self.wait(text, seconds, **where), times)

    def key(self, code, down):
        self.s.sendall(struct.pack(">BBxxI", 4, down, code))
        time.sleep(0.02)

    def tap(self, keys):
        codes = [KEYS.get(k) or ord(k) for k in keys.split("+")]
        for code in codes:
            self.key(code, 1)
        for code in reversed(codes):
            self.key(code, 0)
        time.sleep(0.1)

    def type(self, text):
        for c in text:
            if c in UPPER:
                self.key(KEYS["shift"], 1)
            self.key(ord(c), 1)
            self.key(ord(c), 0)
            if c in UPPER:
                self.key(KEYS["shift"], 0)
            time.sleep(0.06)


class Guest:
    """The virtual Mac: made of another, and gone at the end."""

    def __init__(self, name, secrets, folder):
        self.name, self.folder, self.secrets = name, folder, secrets
        self.log = open(folder / "tart.log", "w+")
        self.ssh = ["-F", "/dev/null", "-i", str(secrets / "key"), "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no",
                    "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR", "-o", "ConnectTimeout=5"]
        self.runs = None

    def start(self, see):
        # a virtual machine opens its disk's key in the keychain of the user at the screen
        inside = ["sudo", "-n", "launchctl", "asuser", str(os.getuid()), "sudo", "-n", "-u", os.environ["USER"]]
        self.runs = subprocess.Popen([*inside, "tart", "run", "--no-graphics", "--vnc-experimental", "--no-audio", "--no-clipboard", self.name],
                                     stdout=self.log, stderr=subprocess.STDOUT)
        self.address = subprocess.run(["tart", "ip", self.name, "--wait", "120"], check=True, capture_output=True, text=True).stdout.strip()
        for _ in range(60):
            said = re.findall(r"vnc://:[^@\s]*@[\w.]+:\d+", (self.folder / "tart.log").read_text())
            if said and self.run("true", check=False).returncode == 0:
                self.screen = Screen(said[-1], see, self.folder)
                return
            time.sleep(2)
        raise Failed("the virtual machine does not answer")

    def run(self, command, check=True):
        try:
            return subprocess.run(["ssh", *self.ssh, f"test@{self.address}", command], check=check, capture_output=True, text=True, timeout=60)
        except subprocess.SubprocessError as e:
            raise Failed(f"in the virtual machine, {command}: {getattr(e, 'stderr', None) or 'no answer'}")

    def says(self, command):
        return self.run(f"export LANG=en_US.UTF-8; {command}").stdout.strip()

    def copy(self, *files):
        subprocess.run(["scp", "-q", *self.ssh, *map(str, files), f"test@{self.address}:Downloads/"], check=True, timeout=600)

    def password(self):
        self.screen.type((self.secrets / "guest.pw").read_text().strip())
        self.screen.tap("enter")

    def login(self):
        s = self.screen
        for _ in range(4):
            s.tap("esc")
            time.sleep(1)
            # the name's place in the middle of the window, and the password's under it
            s.click((s.w // 2, s.h * 9 // 10))
            time.sleep(1)
            # of a try before, which came too early for the window
            s.tap("cmd+a")
            s.tap("bksp")
            self.password()
            try:
                self.until("who | grep -c console || true", "1", 20)
                break
            except Failed:
                continue
        else:
            raise Failed("no login")
        time.sleep(12)

    def until(self, command, answer, seconds=30):
        end = time.time() + seconds
        while time.time() < end:
            if self.says(command) == answer:
                return
            time.sleep(1)
        self.screen.shot("missing")
        raise Failed(f"not {answer}: {command}")

    def delete(self):
        subprocess.run(["tart", "stop", self.name], capture_output=True)
        if self.runs:
            self.runs.wait(60)
        subprocess.run(["tart", "delete", self.name], check=True)


def install(guest, pkg):
    """As docs/macos.md says; whether macOS stopped it, as it does one with no signature."""
    s = guest.screen
    signed = subprocess.run(["pkgutil", "--check-signature", pkg], capture_output=True).returncode == 0
    # it ends only once the question is answered
    guest.says(f"open ~/Downloads/{pkg.name} > /dev/null 2>&1 &")
    s.wait("Done|Continue", 60)
    stopped = bool(s.find(".*Not Opened"))
    if not stopped and not signed:
        raise Failed("macOS did not stop a package with no signature: what docs/macos.md says of that was not tried")
    if stopped:
        s.press("Done")
        guest.says("open 'x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Security'")
        s.press("Open An.way")
        time.sleep(2)
        # the question is over the window that asked it
        s.press("Open An.way", within=(s.w * 4 // 10, 0, s.w * 6 // 10, s.h))
        s.press("Password")
        guest.password()
    s.press("Continue", 60)
    s.press("Continue", within=(0, 0, s.w, s.h)) if s.wait("Select a Destination") else None
    s.press("Install", within=(s.w // 2, s.h // 2, s.w, s.h))
    s.press("Password")
    guest.password()
    s.wait("Installed", 180)
    s.press("Close")
    s.press("Keep")
    guest.says("osascript -e 'quit app \"System Settings\"' || true")
    return stopped


def logout(guest):
    guest.screen.tap("cmd+shift+q")
    guest.screen.press("Log Out")
    guest.until("who | grep -c console || true", "0", 60)
    time.sleep(8)
    guest.login()


def set_up(guest, pack):
    """The first page of the settings program: the pack, and the input method turned on."""
    s = guest.screen
    guest.says("open -a 幽默输入法设置")
    s.press("Import the text pack", 60)
    s.wait("Cancel")
    s.tap("cmd+shift+g")
    time.sleep(1.5)
    s.type(f"/Users/test/Downloads/{pack.name}")
    time.sleep(1)
    s.tap("enter")
    s.press("Open")
    # off the page, where a button under it would say what it is for over the next one
    s.pointer(5, s.h // 2)
    s.wait("Imported.*", 120)
    s.press("Enable Input Method")
    s.press("Allow", 60)
    # the list has it now
    s.wait("ABC and .*")
    guest.says("osascript -e 'quit app \"System Settings\"' || true")


def choose(guest):
    s = guest.screen
    s.click((s.w - 258, 15))
    s.press("幽默输入法", within=(s.w * 3 // 4, 20, s.w, s.h // 2))


def typed(guest, keys):
    """What the program in front has of them, in a text of its own."""
    s = guest.screen
    s.tap("cmd+n")
    time.sleep(2)
    s.type(keys)
    time.sleep(1)
    # what another program copied is not to be taken for it
    guest.says("pbcopy < /dev/null")
    s.tap("cmd+a")
    s.tap("cmd+c")
    time.sleep(1)
    return guest.says("pbpaste")


def errors(guest):
    """What the input method wrote of itself in the system's log: errors alone. One it ended by leaves no crash report."""
    said = guest.says(f"/usr/bin/log show --last 30m --style compact --predicate 'subsystem == \"{SOURCE}\"'")
    # macOS writes much for every program: with none of it the log was not read
    if guest.says("/usr/bin/log show --last 30m --style compact --predicate 'process == \"Youmo\"' | grep -c ' Youmo\\[' || true") == "0":
        raise Failed("the system's log says nothing of the input method at all")
    return [line for line in said.splitlines() if f"[{SOURCE}" in line]


def try_it(guest, pkg, pack):
    say = lambda what: print(f"{time.strftime('%H:%M:%S')} {what}", flush=True)
    s = guest.screen
    if guest.says("who | grep -c console || true") == "0":
        guest.login()
    guest.copy(pkg, pack)
    # as Safari leaves it on what it downloads, by which Gatekeeper asks
    guest.says(f"xattr -w com.apple.quarantine \"0083;$(printf %x $(date +%s));Safari;$(uuidgen)\" ~/Downloads/{pkg.name}")
    stopped = install(guest, pkg)
    owners = guest.says("stat -f %Su '/Library/Input Methods/幽默输入法.app' /Applications/幽默输入法设置.app").split()
    if owners != ["root", "root"]:
        raise Failed(f"the two apps are of {owners}")
    say(f"installed; macOS {'stopped it first' if stopped else 'let it through at once'}")
    guest.says("open -a 幽默输入法设置")
    s.wait(".*Just installed: ?log out.*", 60)
    if s.find("Enable ?Input ?Method"):
        raise Failed("it can be turned on before the user has logged in again")
    say("the settings program says to log out")
    logout(guest)
    say("logged out and in")
    set_up(guest, pack)
    say("the pack imported, the input method turned on")
    guest.says("open -a TextEdit")
    time.sleep(5)
    s.tap("cmd+n")
    choose(guest)
    wrong = []
    for name in ["TextEdit", "Notes"]:
        guest.says(f"open -a {name}")
        time.sleep(5)
        # Notes' own at its first start
        for ask in ["Continue", "Cancel"]:
            if name == "Notes" and s.find(ask):
                s.press(ask)
                time.sleep(2)
        said = typed(guest, "nihao ")
        s.shot(name)
        say(f"{name}: nihao gives {said!r}")
        wrong += [name] if said.strip() != "你好" else []
    if SOURCE not in guest.says("defaults read com.apple.HIToolbox AppleSelectedInputSources"):
        wrong.append("another input method typed")
    wrong += errors(guest)
    if guest.says("ls /Library/Logs/DiagnosticReports ~/Library/Logs/DiagnosticReports | grep -ci youmo || true") != "0":
        wrong.append("a crash report")
    if wrong:
        raise Failed("not as it should be: " + ", ".join(wrong))


def main():
    given = [a for a in sys.argv[1:] if not a.startswith("--")]
    secrets = pathlib.Path(os.environ.get("YOUMO_VM", ""))
    if len(given) != 2 or not (secrets / "guest.pw").is_file():
        sys.exit(__doc__)
    pkg, pack = (pathlib.Path(g).resolve() for g in given)
    folder = pathlib.Path(tempfile.mkdtemp(prefix="youmo-try-"))
    subprocess.run(["xcrun", "swiftc", "-O", HERE / "see.swift", "-o", folder / "see"], check=True)
    guest = Guest(f"youmo-try-{os.getpid()}", secrets, folder)
    subprocess.run(["tart", "clone", os.environ.get("YOUMO_VM_FROM", "youmo-clean"), guest.name], check=True)
    code = 0
    try:
        guest.start(folder / "see")
        try_it(guest, pkg, pack)
        print(f"passed: {pkg.name}")
    except (Failed, subprocess.SubprocessError, OSError) as e:
        code = 1
        print(f"FAILED {pkg.name}: {e}; the screen, as it went: {folder}")
    finally:
        if "--keep" in sys.argv:
            print(f"kept: {guest.name}, test@{getattr(guest, 'address', '')}, {folder}")
        else:
            guest.delete()
            if not code:
                shutil.rmtree(folder)
    sys.exit(code)


if __name__ == "__main__":
    main()
