"""What specs/ and CLAUDE.md name in backquotes is in the code: files, classes, functions, settings; and their links open.

A name is looked for in the code without its comments, as those outlive what they speak of."""

import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGES = [ROOT / "CLAUDE.md", *sorted((ROOT / "specs").glob("*.md"))]

# Named on purpose though this repository's code has none.
ALLOWED = {
    # Android's, the JVM's and Room's own
    *"resetStateForNewConfiguration DecorView underlineColor underlineThickness setShadowLayer PopupMenu performDraw".split(),
    *"mServedView dequeueBuffer getWindowVisibility dispatchKeyFromIme MY_PACKAGE_REPLACED LimitOffsetPagingSource".split(),
    *"AbstractMethodError StrictMath".split(),
    # HarmonyOS's, iOS's and the web view's own
    *"getColorsSync canIUse colorChange sizeChange USER_INITIATED detectValues canvas_paint_method.cpp chrome_devtools_remote st_dev".split(),
    # Gradle's tasks and Kotlin's tools
    *"bundlePlay detektBaseline koverLogDebug kotlinUpgradePackageLock minifyReleaseWithR8 connectedAndroidTest".split(),
    *"connectedBenchmarkAndroidTest cargoNdkBenchmark cargoNdkDebug cargoNdkRelease built_in_kotlinc KotlinCompileDaemon".split(),
    # fcitx's, and the former native host's
    *"Fcitx.kt ShareInputState propagateProperty IPunctuation invokeActionImpl CommonCandidateList isImplicit".split(),
    *"getConfigForInputMethod libFcitx5".split(),
    # the voice evaluation's and the data releases' scripts and files, kept outside this repository
    *"voice-eval/seg_app.py seg_app.py tag_segs.py stream_bench export.py quantize.py quantize_dynamic op_types_to_quantize".split(),
    "large_pinyin.txt",
    # said not to be done or not to exist; keys typed
    *"ImeHost ABnihniha".split(),
}

CODE = {"kt", "kts", "rs", "ets", "ts", "js", "mjs", "swift", "py", "sh", "c", "cc", "cpp", "h", "java", "gradle"}
DATA = {"xml", "toml", "yml", "yaml", "json", "json5", "properties", "pro", "plist", "tsv", "cmake", "html", "css", "patch", "txt"}
SUFFIXES = CODE | DATA | {"md"}
WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
# Two humps, or an underscore: a plain word in backquotes may be an option's value, typed text, a shell word.
NAME = re.compile(r"(?<![\w…*-])(?=[A-Za-z])(?!\w*(?:_\b|…))(?:[A-Za-z]*[a-z0-9][A-Z]\w*|[A-Z]+[A-Z][a-z]\w*|\w*[A-Za-z0-9]_\w+)")
PATH = re.compile(r"[\w.@+-]+(?:/[\w.@+-]+)+/?|[\w-]+(?:\.[\w-]+)*\.(?:%s)(?![\w.])" % "|".join(sorted(SUFFIXES)))

FILE = re.compile(r"(?<![\w.-])[\w-]+(?:\.[\w-]+)*\.(?:%s)(?![\w.])" % "|".join(sorted(SUFFIXES)))
# A code point (`U+F8DA–F8F3`), a unit or a version's pattern is no name.
NO_NAME = re.compile(r"[0-9A-F]{4,5}|MiB|vX")
# What host.md ports is named by fcitx's own files.
UPSTREAM = {"host.md": re.compile(r".*\.(cpp|h)")}


def without_comments(text, suffix):
    if suffix in ("py", "sh", "toml", "yml", "yaml", "properties", "cmake"):
        return re.sub(r"(?m)(^|\s)#.*$", "", text)
    if suffix in CODE:
        return re.sub(r"(?s)(?<![\w*\"'/])/\*.*?\*/|(?<![:\"'])//[^\n]*", " ", text)
    if suffix in ("xml", "html"):
        return re.sub(r"(?s)<!--.*?-->", "", text)
    return text


def tracked():
    return subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True, text=True).stdout.split("\0")[:-1]


def words_of(files):
    """The words of the code, and the files it names (a release's, one written on the phone)."""
    words = set()
    for name in files:
        suffix = name.rpartition(".")[2]
        path = ROOT / name
        if suffix not in CODE | DATA or name.startswith("docs/") or name == "tools/test_specs.py" or not path.is_file():
            continue
        words.update(name.split("/")[:-1])
        words.add(path.stem)
        code = without_comments(path.read_text(encoding="utf-8", errors="replace"), suffix)
        words.update(WORD.findall(code))
        words.update(FILE.findall(code))
    return words


def spans(text):
    """(line, what stands in backquotes), fenced blocks left out; a span may run over a line's end."""
    text = re.sub(r"(?ms)^\s*```.*?^\s*```", lambda m: "\n" * m[0].count("\n"), text)
    for m in re.finditer(r"`([^`]+)`", text):
        yield text.count("\n", 0, m.start()) + 1, re.sub(r"\s*\n\s*", " ", m[1])


def missing(text, words, files, upstream=None, dev=False):
    """(line, name) for what `text` names and the code has not."""
    ends = set()
    for f in files:
        parts = f.split("/")
        for i in range(len(parts)):
            for j in range(i + 1, len(parts) + 1):
                ends.add("/".join(parts[i:j]))
    found = []
    for line, span in spans(text):
        if "://" in span:
            continue
        rest = span
        for m in PATH.finditer(span):
            path = m[0].strip("/")
            if path.rpartition(".")[2] in SUFFIXES and "." in path:
                rest = rest.replace(m[0], " ")
                before = span[: m.start()][-1:]
                at_home = span[: m.start()].endswith("~/")
                # `dev/` is a developer's own and not committed; CLAUDE.md alone may point into it.
                if path.startswith("dev/") and dev or path in ends or path.rpartition("/")[2] in words or path in ALLOWED or at_home:
                    continue
                if before not in ("*", ".", "…", ">", "<", "$", "}", "~") and not (upstream and upstream.fullmatch(path)):
                    found.append((line, path))
        for name in NAME.findall(rest):
            if name not in words and name not in ALLOWED and not NO_NAME.fullmatch(name):
                found.append((line, name))
    return found


def anchors(text):
    return {re.sub(r"[^\w\- ]", "", h.strip().lower()).replace(" ", "-") for h in re.findall(r"(?m)^#+ (.*)$", text)}


def broken_links(page):
    text = page.read_text(encoding="utf-8")
    for target in re.findall(r"\]\((?!https?:)([^)\s]+)\)", text):
        path, _, anchor = target.partition("#")
        other = (page.parent / path).resolve() if path else page
        if not other.exists() or anchor and anchor not in anchors(other.read_text(encoding="utf-8")):
            yield target


class SpecsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.files = tracked()
        cls.words = words_of(cls.files)

    def test_what_the_pages_name_is_in_the_code(self):
        gone = [f"{p.relative_to(ROOT)}:{line} {name}" for p in PAGES for line, name in missing(p.read_text(encoding="utf-8"), self.words, self.files, UPSTREAM.get(p.name), p.name == "CLAUDE.md")]
        self.assertEqual([], gone, "\n" + "\n".join(gone))

    def test_links_open(self):
        self.assertEqual([], [f"{p.relative_to(ROOT)} {t}" for p in PAGES for t in broken_links(p)])

    def test_an_exception_is_still_needed(self):
        text = "\n".join(p.read_text(encoding="utf-8") for p in PAGES)
        self.assertEqual([], sorted(a for a in ALLOWED if a in self.words or a not in text))

    def test_a_made_up_name_is_found(self):
        text = "`PinyinSession` and `NoSuchKeyboardClass.noSuchMethod`,\n`no_such_fn(a)`, `lib/engine-rs/no/such.rs`, plain `word`"
        self.assertEqual(
            [(1, "NoSuchKeyboardClass"), (1, "noSuchMethod"), (2, "no_such_fn"), (2, "lib/engine-rs/no/such.rs")],
            missing(text, self.words, self.files),
        )

    def test_a_name_only_a_comment_has_is_gone(self):
        self.assertNotIn("oldName", without_comments('val a = "x://y" // oldName\n/* oldName */', "kt"))
        self.assertNotIn("old_name", without_comments("a = 1  # old_name", "py"))


if __name__ == "__main__":
    unittest.main()
