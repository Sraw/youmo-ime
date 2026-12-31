"""Whether each program given is called 幽默输入法 and has an icon, as the task manager, a UAC prompt and Windows' page about
the microphone show it by; else they show its file's name."""

import sys

ICON_GROUP = 14


def number(data, at, size):
    return int.from_bytes(data[at : at + size], "little")


def kinds(data):
    """The kinds of resources in a program, by their numbers."""
    head = number(data, 0x3C, 4)
    optional = head + 24
    entry = optional + (112 if number(data, optional, 2) == 0x20B else 96) + 2 * 8
    place = number(data, entry, 4)
    sections = optional + number(data, head + 20, 2)
    for at in range(sections, sections + 40 * number(data, head + 6, 2), 40):
        start = number(data, at + 12, 4)
        if place and start <= place < start + number(data, at + 16, 4):
            table = place - start + number(data, at + 20, 4)
            count = number(data, table + 12, 2) + number(data, table + 14, 2)
            return {number(data, table + 16 + 8 * n, 4) for n in range(count)}
    return set()


def main():
    said = "FileDescription\0".encode("utf-16-le")
    bare = []
    for path in sys.argv[1:]:
        with open(path, "rb") as file:
            data = file.read()
        _, found, after = data.partition(said)
        named = after[:16].decode("utf-16-le", "replace").lstrip("\0").startswith("幽默")
        if not found or not named or ICON_GROUP not in kinds(data):
            bare.append(path)
    if not sys.argv[1:] or bare:
        sys.exit(f"shown by their file names or with no icon: {bare}")


main()
