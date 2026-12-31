#!/usr/bin/env python3
"""An engine of another protocol, which stays: refuses all who greet it. refuses.py <the socket>"""
import os
import socket
import struct
import sys

from tap import whole

listener = socket.socket(socket.AF_UNIX)
listener.bind(sys.argv[1] + ".new")
listener.listen()
# over that of an engine started meanwhile, which leaves for it
os.rename(sys.argv[1] + ".new", sys.argv[1])
while True:
    shell, _ = listener.accept()
    if (head := whole(shell, 4)) and (frame := whole(shell, struct.unpack("<I", head)[0])):
        # to the greeting's number: refused, the protocol being 99
        answer = frame[:8] + struct.pack("<IBH", 0, 1, 99)
        shell.sendall(struct.pack("<I", len(answer)) + answer)
    shell.close()
