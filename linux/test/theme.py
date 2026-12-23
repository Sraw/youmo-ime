"""One of our themes as fcitx5 has them, by hand: what the engine is to write (dark or light; `modern`: with the colours
that 5.0.21 does not know)."""
import struct
import zlib

SHADOW, RADIUS = 14, 12


def png(size, at):
    rows = b"".join(b"\0" + b"".join(bytes(at(x + 0.5, y + 0.5)) for x in range(size)) for y in range(size))

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def _far(x, y, size, inset, radius):
    """How far outside the rounded square, negative inside."""
    half = size / 2 - inset
    dx, dy = abs(x - size / 2) - half + radius, abs(y - size / 2) - half + radius
    return (max(dx, 0) ** 2 + max(dy, 0) ** 2) ** 0.5 + min(max(dx, dy), 0) - radius


def panel(paper, edge):
    size = 2 * (SHADOW + RADIUS) + 8

    def at(x, y):
        far = _far(x, y, size, SHADOW, RADIUS)
        inside = min(max(0.5 - far, 0), 1)
        colour = edge if far > -1.5 else paper
        shade = 0 if far > SHADOW else int(70 * (1 - max(far, 0) / SHADOW) ** 2)
        if inside >= 1:
            return (*colour, 255)
        alpha = inside + (1 - inside) * shade / 255
        return (*(int(c * inside / alpha) if alpha else 0 for c in colour), int(alpha * 255))
    return png(size, at)


def pill(colour, size=20, radius=8):
    return png(size, lambda x, y: (*colour, int(255 * min(max(0.5 - _far(x, y, size, 0, radius), 0), 1))))


def _margin(name, left, top=None):
    top = left if top is None else top
    return f"[{name}]\nLeft={left}\nRight={left}\nTop={top}\nBottom={top}\n"


def files(modern, dark=True):
    paper, edge, fill, text, dim = ((0x1a, 0x1b, 0x26), (0x3b, 0x42, 0x61), (0x7a, 0xa2, 0xf7), "#c0caf5", "#565f89") \
        if dark else ((0xfa, 0xfa, 0xfc), (0xd0, 0xd4, 0xe0), (0x34, 0x54, 0x8a), "#343b58", "#9699a3")
    on_fill = "#1a1b26" if dark else "#ffffff"
    around = SHADOW + RADIUS
    conf = (f"[Metadata]\nName=Youmo\nVersion=1\nAuthor=youmo\nScaleWithDPI=True\n"
            f"[InputPanel]\nNormalColor={text}\nHighlightCandidateColor={on_fill}\nHighlightColor={text}\n"
            f"HighlightBackgroundColor={'#3b4261' if dark else '#d0d4e0'}\n"
            + (f"CandidateLabelColor={dim}\nHighlightCandidateLabelColor={on_fill}\nCandidateCommentColor={dim}\n"
               f"HighlightCandidateCommentColor={on_fill}\nCommentTextSizeFactor=75\nLabelTextSizeFactor=75\n"
               if modern else "")
            + "[InputPanel/Background]\nImage=panel.png\n" + _margin("InputPanel/Background/Margin", around)
            + "[InputPanel/Highlight]\nImage=pill.png\n" + _margin("InputPanel/Highlight/Margin", 8)
            + _margin("InputPanel/ContentMargin", SHADOW + 6) + _margin("InputPanel/TextMargin", 8, 5)
            + _margin("InputPanel/ShadowMargin", SHADOW))
    at = "data/fcitx5/themes/youmo/"
    return {at + "theme.conf": conf, at + "panel.png": panel(paper, edge), at + "pill.png": pill(fill),
            "config/fcitx5/conf/classicui.conf": 'Theme=youmo\nDarkTheme=youmo\nFont="Noto Sans CJK SC 14"\n'}
