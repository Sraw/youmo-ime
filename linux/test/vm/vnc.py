#!/usr/bin/env python3
"""The machine's screen and keyboard, from outside of what runs in it; for cases.py, and by hand:
  vnc.py <word>…    shot <name> | type <text> | press <chord like Ctrl+l> | click <x> <y> | secret (the password) | wait <seconds>"""
import os
import re
import socket
import struct
import subprocess
import sys
import time

from PIL import Image

STATE = os.environ.get("YOUMO_VM") or os.path.expanduser("~/.cache/youmo-linux-vm")
# the Mac gives Alt_L on as its command key, and Meta_L as Alt
KEYS = {"Return": 0xFF0D, "Tab": 0xFF09, "Escape": 0xFF1B, "space": 0x20, "End": 0xFF57, "Shift": 0xFFE1, "Ctrl": 0xFFE3,
        "Alt": 0xFFE7, "Super": 0xFFE9, "Down": 0xFF54}
SHIFTED = '~!@#$%^&*()_+{}|:"<>?ABCDEFGHIJKLMNOPQRSTUVWXYZ'


class Screen:
    """The machine's, by RFB: its keys are a keyboard's to the desktop."""

    def __init__(self, out="."):
        self.out, self.told_secret = out, False
        self._connect()

    def _connect(self):
        with open(f"{STATE}/screen") as at:
            password, host, port = re.match(r"vnc://:(.*)@(.*):(\d+)", at.read().strip()).groups()
        self.socket = socket.create_connection((host, int(port)), 10)
        self.socket.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self._read(12)
        self.socket.sendall(b"RFB 003.008\n")
        if 2 not in self._read(self._read(1)[0]):
            raise RuntimeError("no way in by a password")
        self.socket.sendall(b"\x02")
        # each of the key's bytes the other way round
        key = bytes(int(f"{b:08b}"[::-1], 2) for b in password.encode()[:8].ljust(8, b"\0"))
        self.socket.sendall(subprocess.run(["/usr/bin/openssl", "enc", "-des-ecb", "-nopad", "-K", key.hex()],
                                           input=self._read(16), capture_output=True, check=True).stdout)
        if self._read(4) != b"\0\0\0\0":
            raise RuntimeError("the password is not taken")
        self.socket.sendall(b"\x01")
        self.size = struct.unpack(">HH", self._read(4))
        self._read(16)
        self._read(struct.unpack(">I", self._read(4))[0])
        # as it is, and its size where that changes
        self.socket.sendall(struct.pack(">BxHii", 2, 2, 0, -223))

    def _read(self, many):
        got = bytearray()
        while len(got) < many:
            more = self.socket.recv(min(many - len(got), 1 << 20))
            if not more:
                raise EOFError("the screen is gone")
            got += more
        return bytes(got)

    def shot(self, name=None):
        # the Mac's side of it falls silent now and then, with the machine well
        for left in 2, 1, 0:
            try:
                return self._shot(name)
            except (TimeoutError, EOFError, ConnectionError):
                if not left:
                    raise
                self.socket.close()
                self._connect()

    def _shot(self, name):
        ask = lambda: self.socket.sendall(struct.pack(">BBHHHH", 3, 0, 0, 0, *self.size))
        ask()
        picture, got = Image.new("RGB", self.size), 0
        while got < self.size[0] * self.size[1]:
            kind = self._read(1)[0]
            if kind == 3:
                self._read(3)
                self._read(struct.unpack(">I", self._read(4))[0])
                continue
            for _ in range(struct.unpack(">xH", self._read(3))[0] if kind == 0 else 0):
                x, y, w, h, encoding = struct.unpack(">HHHHi", self._read(12))
                if encoding == -223:
                    self.size = (w, h)
                    picture, got = Image.new("RGB", self.size), 0
                    ask()
                    continue
                picture.paste(Image.frombuffer("RGB", (w, h), self._read(w * h * 4), "raw", "BGRX", 0, 1), (x, y))
                got += w * h
        # what was typed may stand there to be read, in a field of another kind than it was meant for
        if name and not self.told_secret:
            picture.save(f"{self.out}/{name}.png")
        return picture

    def _key(self, sym, down):
        self.socket.sendall(struct.pack(">BBxxI", 4, down, sym))
        time.sleep(0.03)

    def press(self, *chords):
        for chord in chords:
            syms = [KEYS.get(k) or ord(k) for k in chord.split("+")]
            for sym in syms:
                self._key(sym, 1)
            for sym in reversed(syms):
                self._key(sym, 0)
            time.sleep(0.08)

    def type(self, text):
        for c in text:
            self.press(*[f"Shift+{c}" if c in SHIFTED else {"\n": "Return", " ": "space"}.get(c, c)])

    def click(self, x, y):
        for buttons in 0, 1, 0:
            self.socket.sendall(struct.pack(">BBHH", 5, buttons, x, y))
            time.sleep(0.1)

    def secret(self):
        """The password; no picture is kept from here on till told_secret is taken back."""
        self.told_secret = True
        with open(f"{STATE}/password") as password:
            self.type(password.read().strip())


def main(words):
    screen = Screen()
    while words:
        does = words.pop(0)
        if does == "click":
            screen.click(int(words.pop(0)), int(words.pop(0)))
        elif does == "wait":
            time.sleep(float(words.pop(0)))
        elif does == "secret":
            screen.secret()
        else:
            {"shot": screen.shot, "type": screen.type, "press": screen.press}[does](words.pop(0))


if __name__ == "__main__":
    main(sys.argv[1:])
