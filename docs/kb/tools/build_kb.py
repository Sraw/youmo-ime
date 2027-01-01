#!/usr/bin/env python3
"""The group bot's knowledge bundle, youmo-kb-<tag>.json, and its .sha256 (docs/kb/README.md).

  build_kb.py --tag v0.8.0 --out youmo-kb-v0.8.0.json   a release's bundle: HEAD must be at that tag
  build_kb.py --dev --out kb.json                        the same from any commit, marked dev (for evaluation only)
  build_kb.py --check                                    what CI runs: errors fail, warnings are printed

The bundle is generated, never edited: a docs index (every section's title path, one-line summary, anchor) and an
entity table from the code (settings, toolbar buttons, key commands, theme attributes, input methods) stay in the
bot's prompt; the sections' text is what its tools search and open. Fails on broken docs links, a card naming a
setting, attribute or anchor that is gone, or a resident part over MAX_RESIDENT (the bot caches it whole, and Haiku
is cheaper below 100K tokens; a count_tokens call put Chinese docs at about one token a character).
"""
import argparse, datetime, glob, hashlib, json, os, re, subprocess, sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
KB = os.path.join(ROOT, "docs", "kb")
DOCS = os.path.join(ROOT, "docs")
SCHEMA = os.path.join(ROOT, "lib", "engine-rs", "settings", "export", "settings", "schema.json")
PANELS = os.path.join(ROOT, "web", "theme-maker", "src", "panels")
SCHEMA_VERSION = 2
MAX_RESIDENT = 70_000
# the bridge refuses a bundle over 8 MB; this leaves room for the docs to grow
MAX_BYTES = 4_000_000
FIELDS = ("问法", "答", "安卓", "鸿蒙", "iPhone", "Windows", "不能时", "设置", "主题", "文档")
VERSIONS = 5
PLATFORMS = {"android": "安卓", "ohos": "鸿蒙", "ios": "iPhone", "windows": "Windows"}
RELEASE_TAG = re.compile(r"v\d+(\.\d+)*")


def slug(heading):
    """GitHub's anchor for a heading."""
    h = re.sub(r"[*`]", "", heading.strip().lower())
    h = re.sub(r"[^\w\- ]", "", h)
    return h.replace(" ", "-")


def plain(md):
    """Markdown inline to plain text: links to their text, no bold or code marks."""
    md = re.sub(r"!\[[^\]]*\]\([^)]*\)", "", md)
    md = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", md)
    return re.sub(r"[*`]", "", md).strip()


def doc_files():
    return {os.path.basename(p): open(p, encoding="utf-8").read() for p in sorted(glob.glob(os.path.join(DOCS, "*.md")))}


def sections(files):
    """Every heading of every docs file as {id, file, level, title, path, text}; text runs to the next heading."""
    out = []
    for name, text in files.items():
        seen, fence, trail, cur = {}, False, [], None
        for line in text.splitlines():
            if line.lstrip().startswith(("```", "~~~")):
                fence = not fence
            m = None if fence else re.match(r"(#{1,6}) (.+)", line)
            if m:
                level, title = len(m.group(1)), plain(m.group(2))
                s = slug(m.group(2))
                n = seen.get(s, 0)
                seen[s] = n + 1
                trail = [t for t in trail if t[0] < level] + [(level, title)]
                cur = {"id": f"{name}#{s}" + (f"-{n}" if n else ""), "file": name, "level": level, "title": title,
                       "path": " › ".join(t for _, t in trail), "lines": [line]}
                out.append(cur)
            elif cur is not None:
                cur["lines"].append(line)
        for s in out:
            if "lines" in s:
                s["text"] = "\n".join(s.pop("lines")).strip()
    return out


def summary(sec, children):
    """The section's first sentence of prose, or what it contains."""
    for line in sec["text"].splitlines()[1:]:
        t = line.strip()
        if not t or t.startswith(("|", "```", "<", ">", "#", "![")):
            continue
        t = plain(re.sub(r"^[-*] |^\d+\. ", "", t))
        first = re.split(r"(?<=[。；！？])", t, maxsplit=1)[0]
        return first[:60] + ("…" if len(first) > 60 else "")
    if children:
        return "含：" + "、".join(children[:8])
    return ""


def broken_links(files, ids):
    """Relative links in docs/ to a file (a picture too) that is not there from docs/, where they are read, or to a
    heading of another docs page that is not there."""
    errors = []
    for name, text in files.items():
        for i, line in enumerate(text.splitlines(), 1):
            for target in re.findall(r"\]\(([^)\s]+)\)", line):
                if re.match(r"[a-z]+:", target):
                    continue
                f, _, a = target.partition("#")
                f = os.path.normpath(f) if f else name
                if f not in files and not os.path.exists(os.path.join(DOCS, f)):
                    errors.append(f"docs/{name}:{i}: link to missing file {target}")
                elif a and f in files and f"{f}#{a}" not in ids:
                    errors.append(f"docs/{name}:{i}: link to missing heading {target}")
    return errors


def cards():
    """[(topic, title, {field: text})] from docs/kb/cards/*.md: the few recipes that span several docs sections."""
    out = []
    for path in sorted(glob.glob(os.path.join(KB, "cards", "*.md"))):
        topic, card, field = None, None, None
        for i, line in enumerate(open(path, encoding="utf-8").read().splitlines(), 1):
            if line.startswith("# "):
                topic = line[2:].strip()
            elif line.startswith("## "):
                card, field = {"_where": f"{os.path.basename(path)}:{i}"}, None
                out.append((topic, line[3:].strip(), card))
            elif card is not None and line.strip():
                m = re.match(r"(\S+?)：(.*)", line)
                if m and m.group(1) in FIELDS:
                    field = m.group(1)
                    card[field] = m.group(2).strip()
                elif field:
                    card[field] += "\n" + line.strip()
                else:
                    raise SystemExit(f"{path}:{i}: text outside a field")
    return out


def tsv(name):
    return [l.rstrip("\n").split("\t") for l in open(os.path.join(KB, name), encoding="utf-8") if l.strip() and not l.startswith("#")]


def user_title(t):
    # the test machine's own reading, as （本机：中）, is not the user's
    return re.sub(r"（本机：[^）]*）", "", t).strip()


# settings search's rows whose schema key is written another way; an input method's own option is <its group>/<key>
SCHEMA_KEYS = {"learning_use_habits": "learning.use_habits", "learning_auto_backup": "learning.auto_backup",
               "learning_voice_ask": "learning.voice_ask_remember", "address_remember_row": "address_remember",
               "InputMethodList/quick_switch": "quick_switch_input_methods", "toolbar/expand": "toolbar_expand_button",
               "toolbar/even": "toolbar_even_spacing",
               "voicewriting/units": "voice_unit_symbols",
               **{f"two_finger_{row}_row": "two_finger_gestures" for row in ("on", "up", "down", "left", "right")}}
STRINGS = os.path.join(ROOT, "app", "src", "main", "res", "values-zh-rCN", "strings.xml")


def schema_row(schema, key, im):
    """The schema's row of a settings search entry [key], on the input method's page [im] ("" on none); {} without one."""
    if key in schema:
        return schema[key]
    own = f"{im.removeprefix('engine-')}/{key}".lower()
    return schema.get(SCHEMA_KEYS.get(key)) or next((s for k, s in schema.items() if im and k.lower() == own), {})


def two_finger_defaults(stored):
    """手势's five rows {key: default in the app's words} from the one setting they share: `on;up=none;down=panel;…`."""
    strings = dict(re.findall(r'<string name="(\w+)">([^<]*)</string>', open(STRINGS, encoding="utf-8").read()))
    on, *ways = stored.split(";")
    out = {"two_finger_on_row": "开" if on == "on" else "关"}
    for way, command in (w.split("=") for w in ways):
        out[f"two_finger_{way}_row"] = strings["two_finger_none" if command == "none" else f"shortcut_{command}"]
    return out


def settings():
    """Settings search's entries (docs/kb/settings.tsv) with the schema's default, in the words the app shows."""
    rows = tsv("settings.tsv")
    schema = {s["key"]: s for s in json.load(open(SCHEMA, encoding="utf-8"))["settings"]}
    two_finger = two_finger_defaults(schema["two_finger_gestures"]["default"])
    values = {}
    for kind, id_, title, *_ in rows:
        if kind == "VALUE":
            m = re.match(r"value:([^=]+)=([^@]*)@?(.*)", id_)
            if m:
                values.setdefault((m.group(1), m.group(3)), []).append((m.group(2), user_title(title)))
    out = []
    for kind, id_, title, summary_, path, keywords in rows:
        if kind not in ("PAGE", "SETTING", "COMMAND"):
            continue
        key, _, im = re.sub(r"^\w+:", "", id_).partition("@")
        spec = schema_row(schema, key, im)
        d, opts = spec.get("default"), values.get((key, im), [])
        # 仓颉's 字根键盘 is a switch over KeyLabels: no options of its own
        switch = isinstance(d, bool) or d in ("On", "Off") or key == "KeyLabels" and not opts
        if switch and d is not None:
            default = "开" if d in (True, "On", "Names") else "关"
        elif key in two_finger:
            default = two_finger[key]
        else:
            # a choice's own label, or nothing: a raw value (Default, pixel#light) means nothing to a user
            default = next((t for v, t in opts if v == str(d)), "") if d is not None else ""
        out.append({"id": id_, "key": key, "kind": kind, "title": user_title(title), "summary": summary_, "path": path,
                    "keywords": [k for k in keywords.split("|") if k], "default": default,
                    "options": list(dict.fromkeys(t for _, t in opts)),
                    # the schema names the computers too: counted in, a setting the iPhone lacks looked like one everybody has
                    "platforms": [p for p in spec.get("platforms", []) if p in AVAIL_PLATFORMS]})
    return out


def theme_table():
    """theme-format.md's attributes, each with the theme maker tab that has a form for it, if any."""
    text = open(os.path.join(DOCS, "theme-format.md"), encoding="utf-8").read()
    part = text.split("## 属性", 1)[1].split("\n## ", 1)[0]
    tabs = {}
    for p in sorted(glob.glob(os.path.join(PANELS, "*.js"))):
        src = open(p, encoding="utf-8").read()
        m = re.search(r"panels\.push\(\{[^}]*label: '([^']+)'", src)
        tabs[p] = (m.group(1) if m else os.path.basename(p), src)
    out = []
    for attr, what in re.findall(r"^\| `([a-z-]+)` \| (.+?) \|$", part, re.M):
        tab = next((label for label, src in tabs.values() if re.search(r"['\"`]%s['\"`]" % re.escape(attr), src)), None)
        out.append({"attr": attr, "what": plain(re.sub(r"\s+", " ", what))[:100], "maker": tab})
    return out


def platform_versions():
    """Each platform's version at this commit, as its own build files say."""
    out = {}
    m = re.search(r'baseVersionName = "([^"]+)"', open(os.path.join(ROOT, "build-logic", "convention", "src", "main", "kotlin", "Versions.kt"), encoding="utf-8").read())
    if m:
        out["android"] = m.group(1)
        # ios/tools/version.sh: the iPhone's is the same
        if os.path.exists(os.path.join(ROOT, "ios", "project.yml")):
            out["ios"] = m.group(1)
    for plat, path, pat in (("ohos", "harmony/AppScope/app.json5", r'"versionName":\s*"([^"]+)"'),
                            ("windows", "win/Cargo.toml", r'^version\s*=\s*"([^"]+)"')):
        p = os.path.join(ROOT, path)
        if os.path.exists(p):
            m = re.search(pat, open(p, encoding="utf-8").read(), re.M)
            if m:
                out[plat] = m.group(1)
    return out


# Where each platform's code lists its input methods and toolbar buttons: (file, the list's opening, how an item is
# written there). An item is in a platform when its key (Android) or name (iPhone, HarmonyOS) is in that list. OLD_LISTS: where
# releases before had it.
LISTS = {
    "输入法": {
        "android": ("lib/ime-core/src/main/kotlin/org/fcitx/fcitx5/android/engine/InputMethodCatalog.kt", "", '"{key}"'),
        "ohos": ("harmony/entry/src/main/ets/common/InputMethods.ets", "export const INPUT_METHODS", "'{name}'"),
        "ios": ("lib/engine-rs/core/src/runtime/mod.rs", "pub const LISTED", '"{name}"'),
    },
    "工具栏按钮": {
        "android": ("lib/ime-core/src/main/kotlin/org/fcitx/fcitx5/android/input/bar/ToolbarConfig.kt", "", '("{key}")'),
        "ohos": ("harmony/entry/src/main/ets/common/BarButtons.ets", "export const BAR_NAMES", "['{key}',"),
        "ios": ("ios/Shared/ToolbarWorks.swift", "static let names", '("{key}",'),
    },
}
OLD_LISTS = {("输入法", "ios"): ("ios/Shared/InputMethods.swift", "static let all")}
AVAIL_PLATFORMS = ("android", "ohos", "ios")


def list_block(text, opening):
    """The list that starts at [opening], up to its closing bracket; the whole file when there is no opening."""
    if not opening:
        return text
    i = text.find(opening)
    if i < 0:
        return ""
    j = text.find("=", i)
    depth, k = 0, j
    while k < len(text):
        depth += {"[": 1, "(": 1, "]": -1, ")": -1}.get(text[k], 0)
        if depth == 0 and text[k] in "])":
            return text[i:k + 1]
        k += 1
    return text[i:]


def release_tags():
    """The release tags this commit has in its history, oldest first; none in a shallow clone (CI)."""
    tags = git("tag", "--merged", "HEAD", "--sort=v:refname", "-l", "v*").split()
    return [t for t in tags if RELEASE_TAG.fullmatch(t)]


def list_at(tag, places):
    """The list as [tag] had it, in the last of [places] that has one; None where that release had none."""
    for path, opening in places:
        r = subprocess.run(["git", "show", f"{tag}:{path}"], cwd=ROOT, capture_output=True, text=True)
        if r.returncode == 0 and (block := list_block(r.stdout, opening)):
            return block
    return None


def first_release(history):
    """[(tag, present or None when the file was not there)] → the first tag it is in, ≤ when it was in the file's first."""
    seen_file = False
    for tag, present in history:
        if present is None:
            continue
        if present:
            return ("≤" if not seen_file else "") + tag.lstrip("v")
        seen_file = True
    return ""


def availability(items_by_kind):
    """{kind: [(key, name)]} → [{kind, key, name, <platform>: (has, since)}], from each platform's own code."""
    tags = release_tags()
    out = []
    for kind, items in items_by_kind.items():
        for key, name in items:
            out.append({"kind": kind, "key": key, "name": name})
        for plat, (path, opening, pattern) in LISTS[kind].items():
            p = os.path.join(ROOT, path)
            now = list_block(open(p, encoding="utf-8").read(), opening) if os.path.exists(p) else ""
            if not now:
                raise SystemExit(f"{path}: no {opening or 'list'} to read {PLATFORMS[plat]}'s {kind} from")
            places = [(path, opening)] + [OLD_LISTS[k] for k in ((kind, plat),) if k in OLD_LISTS]
            old = {t: list_at(t, places) for t in tags}
            for row in out[-len(items):]:
                lit = pattern.format(key=row["key"], name=row["name"])
                has = lit in now
                since = first_release([(t, None if b is None else lit in b) for t, b in old.items()]) if has else ""
                row[plat] = (has, since)
    return out


def platforms_table(avail, sets):
    """The resident lookup for 「iPhone 能不能用 X」: every input method and toolbar button, and the settings not on all three."""
    head = "｜".join(PLATFORMS[p] for p in AVAIL_PLATFORMS)

    def cell(has, since):
        if not has:
            return "没有"
        return "有" + (f"（{since[1:]} 或更早）" if since.startswith("≤") else f"（{since} 起）" if since else "")
    lines = ["<platforms>",
             "各平台有没有（从安卓、鸿蒙、iPhone 各自的代码生成，就是这份资料这一版的代码）。问某个平台能不能用某样东西，先查这张表：表里写「有」就是有，"
             "不要因为这个平台缺别的功能就推断它也没有。括号里是代码里第一次有它的正式版；代码里有不代表那个平台已经发布，"
             "能不能下载安装看 platforms.md#现在能不能用。"]
    for kind in LISTS:
        lines.append(f"{kind}｜{head}")
        for r in avail:
            if r["kind"] == kind:
                lines.append(f"{r['name']}｜" + "｜".join(cell(*r[p]) for p in AVAIL_PLATFORMS))
    lines.append("设置：下面这些不是三个平台都有。代码里登记了平台、又没列在这里的设置三个平台都有；一个设置所属的功能在上面的表里某个平台没有"
                 f"（比如 iPhone 没有语音输入、手写），那个平台也就没有这项设置。设置｜{head}")
    for s in sets:
        if s["kind"] == "SETTING" and s["platforms"] and len(s["platforms"]) < len(AVAIL_PLATFORMS):
            lines.append(f"{s['title']}（{s['path']}）｜" + "｜".join("有" if p in s["platforms"] else "没有" for p in AVAIL_PLATFORMS))
    lines.append("</platforms>")
    return "\n".join(lines)


def versions():
    text = open(os.path.join(ROOT, "CHANGELOG.md"), encoding="utf-8").read()
    out = []
    for m in re.finditer(r"^## (\d+\.\d+\.\d+)（([^）]*)）\n(.*?)(?=^## |\Z)", text, re.M | re.S):
        # the English half of each entry repeats the Chinese one
        chinese = re.split(r"^### [A-Z]", m.group(3), maxsplit=1, flags=re.M)[0]
        titles = [t for t in re.findall(r"^- \*\*([^*]{2,40})\*\*", chinese, re.M) if re.search(r"[\u4e00-\u9fff]", t)]
        if titles:
            out.append(f"{m.group(1)}（{m.group(2)}）起：" + "；".join(dict.fromkeys(titles)))
        if len(out) == VERSIONS:
            break
    return out


def synonyms():
    return [(r[0], r[1]) for r in tsv("synonyms.tsv")]


def linked_sections(name, secs, limit=2):
    """Sections that name it in bold, as docs name a menu item or button; else those that mention it at all."""
    # the old anchors of a page's moved sections: they only say where it went
    secs = [s for s in secs if s["title"] != "搬到别页的内容"]
    bold = [s["id"] for s in secs if f"**{name}**" in s["text"]]
    if bold:
        return bold[:limit]
    return [s["id"] for s in secs if len(name) >= 3 and name in s["text"]][:limit]


def since(name, secs):
    """The version the docs say it came in, as 「名字（0.8.0 起）」."""
    for s in secs:
        # only the docs' own marking of a named item, **名字**（…0.8.0 起）: a bare mention is too loose
        m = re.search(r"\*\*" + re.escape(name) + r"\*\*（[^）]{0,12}?(\d+\.\d+\.\d+) ?起", s["text"])
        if m:
            return m.group(1)
    return ""


def entities(secs, sets, theme, syn):
    out = []
    for s in sets:
        path = "设置 › " + " › ".join(p for p in [s["path"], s["title"]] if p)
        kind = {"PAGE": "设置页", "COMMAND": "快捷命令"}.get(s["kind"], "设置")
        if s["id"].startswith("page:InputMethodConfig/engine-"):
            kind = "输入法"
        elif kind == "设置" and re.search(r"划|滑|长按|双击|按住", s["title"]):
            kind = "手势"
        out.append({"id": s["id"], "kind": kind, "name": s["title"], "aliases": s["keywords"], "path": path,
                    "default": s["default"], "options": s["options"], "summary": s["summary"][:60],
                    "platforms": [PLATFORMS[p] for p in s["platforms"] if p in PLATFORMS]})
    for key, label in tsv("toolbar.tsv"):
        out.append({"id": f"toolbar:{key}", "kind": "工具栏按钮", "name": label, "aliases": [],
                    "path": "设置 › 按键 › 工具栏按钮", "default": "", "options": [], "summary": "", "platforms": []})
    for t in theme:
        where = f"网页主题制作页「{t['maker']}」页有表单" if t["maker"] else "制作页没有表单，只能在制作页「源码」里写"
        out.append({"id": f"theme:{t['attr']}", "kind": "主题属性", "name": t["attr"], "aliases": [],
                    "path": where, "default": "", "options": [], "summary": t["what"], "platforms": [],
                    "docs": ["theme-format.md#属性"]})
    for e in out:
        e.setdefault("docs", linked_sections(e["name"], secs))
        e["since"] = since(e["name"], secs)
        # a user's word joins an entity whose own name the docs' wording names (主题属性 space-content)
        names = [e["name"]] + e["aliases"]
        e["aliases"] = list(dict.fromkeys(e["aliases"] + [u for u, d in syn if any(
            len(w) >= 3 and any(w in n for n in names) for w in re.split(r"[；（）：→，、「」\s]+", d))]))[:8]
    return out


def entity_line(e):
    parts = [f"[{e['kind']}] {e['name']}"]
    if e["aliases"]:
        parts.append("也叫 " + "、".join(e["aliases"]))
    parts.append(e["path"])
    if e["default"]:
        parts.append(f"默认 {e['default']}")
    if e["options"]:
        parts.append("可选 " + "、".join(e["options"][:8]))
    if e["summary"]:
        parts.append(e["summary"])
    if e["platforms"] and len(e["platforms"]) < len(AVAIL_PLATFORMS):
        parts.append("只在 " + "、".join(e["platforms"]) + "（" + "、".join(
            PLATFORMS[p] for p in AVAIL_PLATFORMS if PLATFORMS[p] not in e["platforms"]) + " 没有）")
    if e["since"]:
        parts.append(f"{e['since']} 起")
    if e["docs"]:
        parts.append("文档 " + " ".join(e["docs"]))
    return "｜".join(parts)


def check(cs, ents, theme, ids):
    errors = []
    names = {e["id"] for e in ents} | {re.sub(r"^\w+:", "", e["id"]).split("@")[0] for e in ents}
    attrs = {t["attr"] for t in theme}
    for topic, title, c in cs:
        where = f"{c['_where']} {title}"
        if not topic:
            errors.append(f"{where}: no # topic line above it")
        for f in ("问法", "答", "文档"):
            if not c.get(f):
                errors.append(f"{where}: no {f}")
        for k in c.get("设置", "").split():
            if k not in names:
                errors.append(f"{where}: no setting {k} in settings.tsv")
        for a in c.get("主题", "").split():
            if a not in attrs:
                errors.append(f"{where}: no theme attribute {a} in theme-format.md")
        for a in c.get("文档", "").split():
            if a not in ids:
                errors.append(f"{where}: no docs anchor {a}")
    for e in ents:
        for d in e["docs"]:
            if d not in ids:
                errors.append(f"entity {e['id']}: no docs anchor {d}")
    return errors


def warnings(ents):
    """New settings the bot will find poorly: no other name a user might say, or no docs section that names them."""
    out = []
    for e in ents:
        if e["kind"] in ("设置", "手势") and not e["docs"]:
            out.append(f"warning: setting {e['id']} 「{e['name']}」 is named in no docs section")
    return out


def resident(secs, ents, cs, syn, vers, plats, table):
    by_id = {s["id"]: s for s in secs}
    children = {}
    for s in secs:
        parent = next((p for p in reversed(secs[:secs.index(s)]) if p["file"] == s["file"] and p["level"] < s["level"]), None)
        if parent:
            children.setdefault(parent["id"], []).append(s["title"])
    index = []
    for s in secs:
        if s["level"] > 3:
            continue
        index.append(f"{'  ' * (s['level'] - 1)}{s['id']}｜{s['title']}｜{summary(s, children.get(s['id'], []))}")
    parts = [
        # a version number in the code is not a release: whether a platform can be installed is platforms.md's
        "<versions>\n各平台代码里的版本号（不代表已发布；能不能下载安装看 platforms.md#现在能不能用）："
        + "；".join(f"{PLATFORMS[p]} {v}" for p, v in plats.items()) +
        "\n最近几个版本加的主要功能（从哪版开始有）：\n" + "\n".join(vers) + "\n</versions>",
        "<index>\n文档目录（每行：节的 id｜标题｜一句摘要；用 open_section 打开）：\n" + "\n".join(index) + "\n</index>",
        "<entities>\n实体表（从代码生成：设置、快捷命令、工具栏按钮、主题属性、输入法；每行：[类] 名字｜也叫…｜在哪｜默认｜说明｜平台｜从哪版起｜相关文档节）：\n"
        + "\n".join(entity_line(e) for e in ents) + "\n</entities>",
        table,
        "<synonyms>\n用户的说法 → 文档的说法：\n" + "\n".join(f"{u} → {d}" for u, d in syn) + "\n</synonyms>",
    ]
    if cs:
        recipes = []
        for topic, title, c in cs:
            recipes.append("\n".join([f"## [{topic}] {title}"] + [f"{f}：{c[f]}" for f in FIELDS if c.get(f) and f not in ("设置", "主题")]))
        parts.append("<recipes>\n跨好几节的做法（文档里没有连起来写的）：\n" + "\n\n".join(recipes) + "\n</recipes>")
    return "\n\n".join(parts)


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True).stdout.strip()


def build(tag, commit=""):
    files = doc_files()
    secs = sections(files)
    ids = {s["id"] for s in secs}
    cs, sets, theme, syn = cards(), settings(), theme_table(), synonyms()
    ents = entities(secs, sets, theme, syn)
    ims = [(s["id"].split("/", 1)[1], s["title"]) for s in sets if s["id"].startswith("page:InputMethodConfig/engine-")]
    avail = availability({"输入法": ims + [("keyboard-us", "英文")], "工具栏按钮": [tuple(r) for r in tsv("toolbar.tsv")]})
    rows = {("page:InputMethodConfig/" if r["kind"] == "输入法" else "toolbar:") + r["key"]: r for r in avail}
    for e in ents:
        if e["id"] in rows:
            e["platforms"] = [PLATFORMS[p] for p in AVAIL_PLATFORMS if rows[e["id"]][p][0]]
        # lookup_entity shows the summary: there each platform is said outright, not only the ones that have it
        e["on"] = "；".join(f"{PLATFORMS[p]}{'有' if PLATFORMS[p] in e['platforms'] else '没有'}" for p in AVAIL_PLATFORMS) if e["platforms"] else ""
    errors = broken_links(files, ids) + check(cs, ents, theme, ids)
    plats = platform_versions()
    text = resident(secs, ents, cs, syn, versions(), plats, platforms_table(avail, sets))
    if len(text) > MAX_RESIDENT:
        errors.append(f"the resident part is {len(text)} characters, over {MAX_RESIDENT}")
    bundle = {"schema": SCHEMA_VERSION, "tag": tag, "commit": commit, "platform_versions": plats,
              "resident": text, "resident_chars": len(text), "recipes": len(cs),
              "sections": [{"id": s["id"], "path": s["path"], "text": s["text"]} for s in secs],
              "entities": [dict({k: e[k] for k in ("id", "kind", "name", "aliases", "path", "default", "docs")},
                                summary="｜".join(x for x in (e["summary"], e["on"]) if x)) for e in ents]}
    size = len(json.dumps(bundle, ensure_ascii=False).encode())
    if size > MAX_BYTES:
        errors.append(f"the bundle is {size} bytes, over {MAX_BYTES}")
    return bundle, errors, warnings(ents)


def write(bundle, out):
    """Whole files or none: a half-written bundle next to the old .sha256 would be uploaded as is."""
    data = json.dumps(bundle, ensure_ascii=False).encode()
    sha = f"{hashlib.sha256(data).hexdigest()}  {os.path.basename(out)}\n".encode()
    for path, body in ((out, data), (out + ".sha256", sha)):
        with open(path + ".tmp", "wb") as f:
            f.write(body)
        os.replace(path + ".tmp", path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag")
    ap.add_argument("--out")
    ap.add_argument("--dev", action="store_true", help="build from any commit; the bundle says so and the bot will not pick it up")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    commit = git("rev-parse", "HEAD")
    if a.check:
        tag = "check"
    elif a.dev:
        tag = f"dev-{commit[:9]}"
    else:
        # official releases only: a test build's bundle would have the bot explain features not out yet
        if not a.tag or not RELEASE_TAG.fullmatch(a.tag):
            sys.exit(f"--tag must be a release's (v1.2.3), not {a.tag!r}; use --dev for an evaluation build")
        at = git("tag", "--points-at", "HEAD").split()
        if a.tag not in at:
            sys.exit(f"HEAD is not at {a.tag} (tags here: {at or 'none'})")
        tag = a.tag
    bundle, errors, warns = build(tag, commit)
    for w in warns:
        print(w, file=sys.stderr)
    for e in errors:
        print(e, file=sys.stderr)
    if errors:
        sys.exit(1)
    print(f"{len(bundle['sections'])} sections, {len(bundle['entities'])} entities, {bundle['recipes']} recipes, "
          f"resident {bundle['resident_chars']} characters, {len(warns)} warnings")
    if not a.check:
        write(bundle, a.out or f"youmo-kb-{tag}.json")


if __name__ == "__main__":
    main()
