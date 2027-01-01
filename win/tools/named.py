"""Whether each program given is of the version given, of the product 幽默输入法, called so and has an icon, as the task
manager, a UAC prompt and Windows' page about the microphone show it by; else they show its file's name. The signing holds
them to the same product and version (win/signing)."""

import sys

PRODUCT = "幽默输入法"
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


def said(data, key):
    """What the program's version resource says under `key`, or nothing."""
    # a program that reads others' versions has the keys elsewhere too
    resource = data.partition("VS_VERSION_INFO\0".encode("utf-16-le"))[2]
    after = resource.partition((key + "\0").encode("utf-16-le"))[2][:200]
    return after.decode("utf-16-le", "replace").lstrip("\0").partition("\0")[0]


def named(data, version):
    return (
        said(data, "FileDescription").startswith(PRODUCT)
        and said(data, "ProductName") == PRODUCT
        and said(data, "FileVersion") == said(data, "ProductVersion") == version
    )


def main():
    version, *paths = sys.argv[1:]
    bare = []
    for path in paths:
        with open(path, "rb") as file:
            data = file.read()
        if not named(data, version) or ICON_GROUP not in kinds(data):
            bare.append(path)
    if not paths or bare:
        sys.exit(f"shown by their file names, with no icon, of another product or as another version than {version}: {bare}")


if __name__ == "__main__":
    main()
