#!/usr/bin/env python3
"""The group bot's knowledge bundle, youmo-kb-<tag>.json (docs/kb/README.md).

  build_kb.py [--tag v0.8.0] [--out youmo-kb-v0.8.0.json]   writes the bundle
  build_kb.py --check                                       only checks the cards' references and the size

Fails (exit 1) when a card names a setting, theme attribute or docs anchor that no longer exists, or when the
knowledge passes MAX_TOKENS: the bot puts it whole in a cached prompt, and Haiku is cheaper below 100K tokens.
"""
import argparse, glob, json, os, re, subprocess, sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
KB = os.path.join(ROOT, "docs", "kb")
DOCS = os.path.join(ROOT, "docs")
SCHEMA = os.path.join(ROOT, "lib", "engine-rs", "settings", "export", "settings", "schema.json")
PANELS = os.path.join(ROOT, "web", "theme-maker", "src", "panels")
# A count_tokens call put Chinese docs at about one token a character; this keeps a margin under 100K.
MAX_TOKENS = 80_000
FORMAT = 1
FIELDS = ("问法", "答", "安卓", "鸿蒙", "iPhone", "Windows", "不能时", "设置", "主题", "文档")
VERSIONS = 6


def est_tokens(text):
    return len(text)


def slug(heading):
    """GitHub's anchor for a heading."""
    h = re.sub(r"[*`]", "", heading.strip().lower())
    h = re.sub(r"[^\w\- ]", "", h)
    return h.replace(" ", "-")


def doc_files():
    return {os.path.basename(p): open(p, encoding="utf-8").read() for p in sorted(glob.glob(os.path.join(DOCS, "*.md")))}


def anchors(files):
    out = []
    for name, text in files.items():
        seen, fence = {}, False
        for line in text.splitlines():
            if line.lstrip().startswith(("```", "~~~")):
                fence = not fence
            m = None if fence else re.match(r"(#{1,6}) (.+)", line)
            if m:
                s = slug(m.group(2))
                n = seen.get(s, 0)
                seen[s] = n + 1
                out.append(f"{name}#{s}" + (f"-{n}" if n else ""))
    return out


def cards():
    """[(topic, title, {field: text})] from docs/kb/cards/*.md."""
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


def settings():
    """Settings search's entries (docs/kb/settings.tsv), with defaults from the Rust schema."""
    rows = [l.rstrip("\n").split("\t") for l in open(os.path.join(KB, "settings.tsv"), encoding="utf-8") if l.strip()]
    schema = {s["key"]: s for s in json.load(open(SCHEMA, encoding="utf-8"))["settings"]}
    values = {}
    for kind, id_, title, *_ in rows:
        if kind == "VALUE":
            m = re.match(r"value:([^=]+)=([^@]*)", id_)
            if m:
                values.setdefault(m.group(1), []).append((m.group(2), title))
    out = []
    for kind, id_, title, summary, path, keywords in rows:
        if kind not in ("PAGE", "SETTING"):
            continue
        key = re.sub(r"^\w+:", "", id_).split("@")[0]
        d = schema.get(key, {}).get("default")
        opts = values.get(key, [])
        if isinstance(d, bool):
            default = "开" if d else "关"
        elif d is not None:
            default = next((t for v, t in opts if v == str(d)), str(d))
        else:
            default = ""
        out.append({"id": id_, "key": key, "kind": kind, "title": title, "summary": summary, "path": path,
                    "keywords": [k for k in keywords.split("|") if k], "default": default, "options": [t for _, t in opts]})
    return out


def setting_line(s):
    where = " › ".join(p for p in [s["path"], s["title"]] if p)
    line = f"设置 › {where}"
    if s["default"]:
        line += f"（默认 {s['default']}）"
    if s["options"]:
        line += "；可选 " + "、".join(dict.fromkeys(s["options"]))
    if s["summary"]:
        line += f"：{s['summary'][:90]}"
    if s["keywords"]:
        line += "｜也叫 " + "、".join(s["keywords"][:6])
    return line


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
        where = f"制作页「{tab}」页有表单" if tab else f"制作页没有表单，只能在「源码」里写，如 <style select=\"…\" {attr}=\"…\"/>"
        out.append({"attr": attr, "what": re.sub(r"\s+", " ", what)[:120], "maker": tab, "line": f"{attr}：{re.sub(chr(96), '', what)[:120]}；{where}"})
    return out


def versions():
    text = open(os.path.join(ROOT, "CHANGELOG.md"), encoding="utf-8").read()
    out = []
    for m in re.finditer(r"^## (\d+\.\d+\.\d+)（([^）]*)）\n(.*?)(?=^## |\Z)", text, re.M | re.S):
        titles = re.findall(r"^- \*\*([^*]{2,40})\*\*", m.group(3), re.M)
        if titles:
            out.append(f"{m.group(1)}（{m.group(2)}）起：" + "；".join(dict.fromkeys(titles)))
        if len(out) == VERSIONS:
            break
    return out


def synonyms():
    out = []
    for line in open(os.path.join(KB, "synonyms.tsv"), encoding="utf-8"):
        if line.strip() and not line.startswith("#"):
            user, docs = line.rstrip("\n").split("\t")[:2]
            out.append(f"{user} → {docs}")
    return out


def check(cs, sets, theme, anchor_list):
    errors = []
    ids = {s["id"] for s in sets} | {s["key"] for s in sets}
    attrs = {t["attr"] for t in theme}
    for topic, title, c in cs:
        where = f"{c['_where']} {title}"
        if not topic:
            errors.append(f"{where}: no # topic line above it")
        for f in ("问法", "答", "文档"):
            if not c.get(f):
                errors.append(f"{where}: no {f}")
        for k in c.get("设置", "").split():
            if k not in ids:
                errors.append(f"{where}: no setting {k} in settings.tsv")
        for a in c.get("主题", "").split():
            if a not in attrs:
                errors.append(f"{where}: no theme attribute {a} in theme-format.md")
        for a in c.get("文档", "").split():
            if a not in anchor_list:
                errors.append(f"{where}: no docs anchor {a}")
    return errors


def knowledge(cs, sets, theme, syn, vers):
    by_key = {}
    for s in sets:
        by_key.setdefault(s["key"], s)
        by_key.setdefault(s["id"], s)
    parts = ["<cards>\n每张卡：标题、用户常见问法、答案和步骤（分平台）、相关设置的菜单路径、文档锚点。"]
    for topic, title, c in cs:
        lines = [f"## [{topic}] {title}"]
        for f in FIELDS:
            v = c.get(f)
            if not v:
                continue
            if f == "设置":
                lines += [setting_line(by_key[k]) for k in v.split()]
            elif f == "主题":
                lines.append("主题属性：" + "、".join(v.split()))
            else:
                lines.append(f"{f}：{v}")
        parts.append("\n".join(lines))
    parts.append("</cards>")
    parts.append("<settings>\n设置地图（安卓的菜单名；鸿蒙版、iPhone 版设置的名字和默认值照安卓，差别见卡片）：\n"
                 + "\n".join(setting_line(s) for s in sets) + "\n</settings>")
    parts.append("<theme>\n主题能改什么（theme-format.md 的属性；网页主题制作页有没有表单）：\n"
                 + "\n".join(t["line"] for t in theme) + "\n</theme>")
    parts.append("<synonyms>\n用户的说法 → 文档的说法：\n" + "\n".join(syn) + "\n</synonyms>")
    parts.append("<versions>\n最近几个版本加的主要功能（从哪版开始有）：\n" + "\n".join(vers) + "\n</versions>")
    return "\n\n".join(parts)


def build(tag):
    files = doc_files()
    anchor_list = anchors(files)
    cs, sets, theme = cards(), settings(), theme_table()
    errors = check(cs, sets, theme, anchor_list)
    text = knowledge(cs, sets, theme, synonyms(), versions())
    tokens = est_tokens(text)
    if tokens > MAX_TOKENS:
        errors.append(f"knowledge is about {tokens} tokens, over {MAX_TOKENS}")
    bundle = {"format": FORMAT, "tag": tag, "knowledge": text, "tokens": tokens, "cards": len(cs),
              "anchors": anchor_list, "files": [{"name": n, "text": t} for n, t in files.items()]}
    return bundle, errors


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag")
    ap.add_argument("--out")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    tag = a.tag or subprocess.run(["git", "describe", "--tags", "--abbrev=0"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    bundle, errors = build(tag)
    for e in errors:
        print(e, file=sys.stderr)
    if errors:
        sys.exit(1)
    print(f"{bundle['cards']} cards, about {bundle['tokens']} tokens of knowledge, {len(bundle['files'])} docs files")
    if not a.check:
        out = a.out or f"youmo-kb-{tag}.json"
        with open(out, "w", encoding="utf-8") as f:
            json.dump(bundle, f, ensure_ascii=False)


if __name__ == "__main__":
    main()
