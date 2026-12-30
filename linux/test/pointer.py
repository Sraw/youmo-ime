"""A pointer and a keyboard in a wlroots compositor without a screen, by its virtual ones' protocols: no program here
has the pointer, and those that type put each key where no keyboard has it, which GTK's shortcuts do not follow."""
import os
import socket
import struct
import tempfile
import time

LEFT, RIGHT = 0x110, 0x111
SHIFT, CTRL = 42, 29
# evdev's numbers, by what a US keyboard has there
KEYS = {c: first + n for first, row in ((2, "1234567890-="), (16, "qwertyuiop[]"), (30, "asdfghjkl;'`"), (44, "zxcvbnm,./"))
        for n, c in enumerate(row)}
KEYS |= {"\\": 43, " ": 57, "space": 57, "Escape": 1, "BackSpace": 14, "Tab": 15, "Return": 28, "Shift_L": SHIFT}
SHIFTED = dict(zip('!@#$%^&*()_+{}:"~<>?|', "1234567890-=[];'`,./\\"))
KEYMAP = b"""xkb_keymap {
xkb_keycodes { include "evdev+aliases(qwerty)" };
xkb_types { include "complete" };
xkb_compat { include "complete" };
xkb_symbols { include "pc+us+inet(evdev)" };
};\0"""


class Client:
    """One of the compositor's, that has `manager` as 4 and the seat as 5."""

    def __init__(self, manager):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(f"{os.environ['XDG_RUNTIME_DIR']}/{os.environ['WAYLAND_DISPLAY']}")
        # get_registry as 2, and sync as 3: the answer to that comes after all of the registry
        self._say(1, 1, struct.pack("<I", 2))
        self._say(1, 0, struct.pack("<I", 3))
        there = {}
        while True:
            sender, what, body = self._heard()
            if sender == 2 and what == 0:
                number, size = struct.unpack_from("<II", body)
                there[body[8:8 + size - 1].decode()] = number
            if sender == 3:
                break
        if manager not in there:
            raise RuntimeError(f"this compositor has no {manager}")
        for name, its in (manager, 4), ("wl_seat", 5):
            words = name.encode() + b"\0"
            words = struct.pack("<I", len(words)) + words + b"\0" * (-len(words) % 4)
            self._say(2, 0, struct.pack("<I", there[name]) + words + struct.pack("<II", 1, its))

    def _say(self, whom, what, body=b"", files=()):
        words = struct.pack("<II", whom, (8 + len(body)) << 16 | what) + body
        socket.send_fds(self.s, [words], files)

    def _heard(self):
        whom, rest = struct.unpack("<II", self.s.recv(8, socket.MSG_WAITALL))
        return whom, rest & 0xFFFF, self.s.recv((rest >> 16) - 8, socket.MSG_WAITALL)


class Keyboard(Client):
    def __init__(self):
        super().__init__("zwp_virtual_keyboard_manager_v1")
        self.held = frozenset()
        self._say(4, 0, struct.pack("<II", 5, 6))
        with tempfile.TemporaryFile() as keymap:
            keymap.write(KEYMAP)
            keymap.flush()
            self._say(6, 0, struct.pack("<II", 1, len(KEYMAP)), [keymap.fileno()])
        time.sleep(0.3)

    def _key(self, code, down):
        self._say(6, 1, struct.pack("<III", time.monotonic_ns() // 1000000 & 0xFFFFFFFF, code, down))
        # the compositor does not work them out of the keys
        if code in (SHIFT, CTRL):
            self.held = (self.held | {code}) if down else self.held - {code}
            self._say(6, 2, struct.pack("<IIII", (SHIFT in self.held) | (CTRL in self.held) << 2, 0, 0, 0))
        time.sleep(0.015)

    def press(self, name):
        shift = name in SHIFTED or len(name) == 1 and name.isupper()
        code = KEYS[SHIFTED.get(name, name.lower() if len(name) == 1 else name)]
        for key, down in [(SHIFT, 1)] * shift + [(code, 1), (code, 0)] + [(SHIFT, 0)] * shift:
            self._key(key, down)

    def type(self, *args):
        """As wtype has it: words, or `-k` and a key's name, `-M ctrl` held until `-m ctrl`."""
        args = iter(args)
        for arg in args:
            if arg == "-k":
                self.press(next(args))
            elif arg in ("-M", "-m"):
                self._key({"ctrl": CTRL, "shift": SHIFT}[next(args)], int(arg == "-M"))
            else:
                for c in arg:
                    self.press(c)


class Pointer(Client):
    def __init__(self, width, height):
        self.size = width, height
        super().__init__("zwlr_virtual_pointer_manager_v1")
        # for no seat in particular
        self._say(4, 0, struct.pack("<II", 0, 6))
        time.sleep(0.3)

    def move(self, x, y):
        self._say(6, 1, struct.pack("<IIIII", 0, int(x), int(y), *self.size))
        self._say(6, 4)
        time.sleep(0.2)

    def click(self, x, y, button=LEFT):
        # from beside it: what comes up under a pointer that rests is not told of it
        self.move(x - 3, y)
        self.move(x, y)
        for down in (1, 0):
            self._say(6, 2, struct.pack("<III", 0, button, down))
            self._say(6, 4)
            time.sleep(0.1)
        time.sleep(0.4)
