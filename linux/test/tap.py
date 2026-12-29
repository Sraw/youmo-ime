#!/usr/bin/env python3
"""Between the addon and the engine: passes on what they say, and writes down what the addon does.
tap.py <the socket to be> <the engine's> <the file to write to>"""
import os
import socket
import struct
import sys
import threading

PROGRAMS = [" untold", " program", " terminal", " unknown"]


def said(frame):
    what, body = frame[16], frame[17:]
    if what == 2:
        context, sym, states, up, repeat, _, vk = struct.unpack_from("<Iii??qH", body)
        return f"key {context} {'up' if up else 'down'} sym={sym:x} states={states:x} vk={vk:x}{' repeat' * repeat}"
    if what == 5:
        some, context, secret, private, address, program = struct.unpack_from("<?I???B", body)
        return (f"focus {context}" + PROGRAMS[program] + " secret" * secret + " private" * private +
                " address" * address) if some else "focus none"
    if what == 14:
        context, size = struct.unpack_from("<II", body)
        return f"before {context} {body[8:8 + size].decode()}"
    return {0: "hello", 4: "pick", 6: "reset", 7: "note", 9: "hold", 10: "choose", 11: "menu", 12: "menu pick",
            13: "turn"}.get(what, f"other {what}")


def whole(source, size):
    got = b""
    while len(got) < size:
        more = source.recv(size - len(got))
        if not more:
            return None
        got += more
    return got


def shut(*ends):
    for end in ends:
        try:
            end.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


def asks(shell, engine, log):
    while (head := whole(shell, 4)) and (frame := whole(shell, struct.unpack("<I", head)[0])):
        log.write(said(frame) + "\n")
        log.flush()
        try:
            engine.sendall(head + frame)
        except OSError:
            break
    shut(shell, engine)


def answers(engine, shell):
    try:
        while data := engine.recv(65536):
            shell.sendall(data)
    except OSError:
        pass
    shut(shell, engine)


if __name__ == "__main__":
    os.makedirs(os.path.dirname(sys.argv[1]), 0o700, exist_ok=True)
    listener = socket.socket(socket.AF_UNIX)
    listener.bind(sys.argv[1])
    listener.listen()
    out = open(sys.argv[3], "a")
    while True:
        shell, _ = listener.accept()
        engine = socket.socket(socket.AF_UNIX)
        try:
            engine.connect(sys.argv[2])
        except OSError:
            shell.close()
            continue
        threading.Thread(target=asks, args=(shell, engine, out), daemon=True).start()
        threading.Thread(target=answers, args=(engine, shell), daemon=True).start()
