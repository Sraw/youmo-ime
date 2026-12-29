"""A pointer in a wlroots compositor without a screen, by its virtual pointer's protocol: no program here has one."""
import os
import socket
import struct
import time

LEFT, RIGHT = 0x110, 0x111


class Pointer:
    def __init__(self, width, height):
        self.size = width, height
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(f"{os.environ['XDG_RUNTIME_DIR']}/{os.environ['WAYLAND_DISPLAY']}")
        # get_registry as 2, and sync as 3: the answer to that comes after all of the registry
        self._say(1, 1, struct.pack("<I", 2))
        self._say(1, 0, struct.pack("<I", 3))
        name = None
        while name is None:
            sender, what, body = self._heard()
            if sender == 2 and what == 0:
                number, size = struct.unpack_from("<II", body)
                if body[8:8 + size - 1] == b"zwlr_virtual_pointer_manager_v1":
                    name = number
            if sender == 3:
                raise RuntimeError("this compositor has no virtual pointer")
        words = b"zwlr_virtual_pointer_manager_v1\0"
        self._say(2, 0, struct.pack("<II", name, len(words)) + words + b"\0" * (-len(words) % 4) + struct.pack("<II", 1, 4))
        # for no seat in particular
        self._say(4, 0, struct.pack("<II", 0, 5))
        time.sleep(0.3)

    def _say(self, whom, what, body=b""):
        self.s.sendall(struct.pack("<II", whom, (8 + len(body)) << 16 | what) + body)

    def _heard(self):
        whom, rest = struct.unpack("<II", self.s.recv(8, socket.MSG_WAITALL))
        return whom, rest & 0xFFFF, self.s.recv((rest >> 16) - 8, socket.MSG_WAITALL)

    def move(self, x, y):
        self._say(5, 1, struct.pack("<IIIII", 0, int(x), int(y), *self.size))
        self._say(5, 4)
        time.sleep(0.2)

    def click(self, x, y, button=LEFT):
        # from beside it: what comes up under a pointer that rests is not told of it
        self.move(x - 3, y)
        self.move(x, y)
        for down in (1, 0):
            self._say(5, 2, struct.pack("<III", 0, button, down))
            self._say(5, 4)
            time.sleep(0.1)
        time.sleep(0.4)
