"""A letters layout of N keys (default 300): the 26 keys with rows of texts above them, for ST-602 and timing a draw."""
import pathlib
import re
import sys

count = int(sys.argv[1]) if len(sys.argv) > 1 else 300
app = pathlib.Path(__file__).resolve().parents[3] / "lib/keyboard-scene/src/commonMain/layouts/qwerty.xml"
text = app.read_text(encoding="utf-8")
text = text.replace('id="qwerty"', f'id="many-{count}" based-on="qwerty"', 1)
text = re.sub(r'(<keyboard[^>]*?) name="[^"]*"', rf'\1 name="{count} 键"', text, count=1)
if "<meta" not in text:
    text = re.sub(r"(<keyboard[^>]*>)", r'\1\n  <meta min-app="0.8.1"/>', text, count=1)
more = count - len(re.findall(r"<key ", text))
keys = [f'<key id="m{i}" shortcut="many-{count}/m{i}" label="{chr(0x4E00 + i)}" send="commit:{chr(0x4E00 + i)}" width="fill" text-size="10"/>' for i in range(more)]
rows = ["  <row>" + "".join(keys[i:i + 30]) + "</row>\n" for i in range(0, more, 30)]
at = text.index("<row")
at = text.rindex("\n", 0, at) + 1
sys.stdout.write(text[:at] + "".join(rows) + text[at:])
