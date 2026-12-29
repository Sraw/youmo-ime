"""uat/13-words.md (词库与短语). The .md is the source of truth; each function follows its case's
前提/操作/预期. Files for the import cases are pushed from uat/fixtures to 下载 and picked in the
system file picker."""
import hashlib
import json
import os
import re
import statistics
import tempfile
import time
import unicodedata

import uat
from uat import Blocked, PKG, case, check, ensure_ime, first, home, pinyin_keyboard, script, sym_char, in_picker, to_downloads

FIXTURES = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "fixtures")
DOWNLOAD = "/sdcard/Download"
# fcitx's data is in the app's own files (moved in from the external storage at the first start): root reads it
DICTS = f"/data/data/{PKG}/files/host-data/pinyin/dictionaries"


def put_dict(d, src, name, timeout=60):
    """[src] into DICTS as [name], the app's own: pushed to /data/local/tmp, copied in by root"""
    tmp = f"/data/local/tmp/{name}"
    d.adb("push", src, tmp, timeout=timeout, check=True)
    # a failed copy surfaces here, not as the merged.ymd wait timing out minutes later
    out = d.root(f"cp {tmp} {DICTS}/{name} && chown $(stat -c %u:%g /data/data/{PKG}) {DICTS}/{name} && "
                 f"restorecon {DICTS}/{name} && echo copied; rm -f {tmp}")
    if "copied" not in out:
        raise Blocked(f"{name} 没有复制进 {DICTS}：{out.strip()[:200]}")

# how to type each word with pinyin: one piece per composition
PIECES = {"蓝鲸花园": [("lanjinghuayuan", "蓝鲸花园")], "幽默": [("youmo", "幽默")],
          # not the engine's own first for lan jing hua/gong yuan (蓝鲸花园, 蓝鲸公园)
          "澜境花园": [("lan", "澜"), ("jing", "境"), ("huayuan", "花园")],
          # VO-38: 徐 alone, then 婧 among jing's characters
          "徐婧": [("xu", "徐"), ("jing", "婧")], "攻势": [("gongshi", "攻势")],
          "方方": [("fangfang", "方方")],
          # TBL-92: no word of the dictionary, typed a piece at a time
          "大小天下人文方": [("daxiao", "大小"), ("tianxia", "天下"), ("renwen", "人文"), ("fang", "方")],
          "澜境公园": [("lan", "澜"), ("jing", "境"), ("gongyuan", "公园")],
          "蓝鲸公园": [("lanjing", "蓝鲸"), ("gongyuan", "公园")], "时间": [("shijian", "时间")],
          "天气": [("tianqi", "天气")], "鲸园": [("jing", "鲸"), ("yuan", "园")],
          "北京市海淀区": [("beijingshi", "北京市"), ("haidianqu", "海淀区")], "张三": [("zhangsan", "张三")],
          "上海市": [("shanghaishi", "上海市")], "年": [("nian", "年")], "月": [("yue", "月")],
          "日": [("ri", "日")], "鲸喵屿": [("jing", "鲸"), ("miao", "喵"), ("yu", "屿")],
          # VO-54: 竫 (jìng, 三级字) as 静 reads
          "徐竫": [("xu", "徐"), ("jing", "竫")],
          # WD-78: added by hand over the whole of youmohou
          "油墨后": [("youmo", "油墨"), ("hou", "后")],
          # PY-345 (06-pinyin.py): added by hand, then pinned on youmo
          "有膜": [("you", "有"), ("mo", "膜")],
          "你好": [("nihao", "你好")], "您好呀": [("ninhao", "您好"), ("ya", "呀")],
          # VO-56 (12-voice.py) adds it through add_word, which types it by these pieces
          "酒店式公寓": [("jiudian", "酒店"), ("shi", "式"), ("gongyu", "公寓")],
          # PY-175 (06-pinyin.py): sentences of the user's dictionary
          "苍茫的天涯是我的爱": [("cangmang", "苍茫"), ("de", "的"), ("tianya", "天涯"), ("shi", "是"), ("wo", "我"),
                         ("de", "的"), ("ai", "爱")],
          "今天晚上我们一起去海边看星星然后吃烧烤喝啤酒聊到天亮再回家睡觉": [
              ("jintianwanshang", "今天晚上"), ("women", "我们"), ("yiqi", "一起"), ("qu", "去"), ("haibian", "海边"),
              ("kan", "看"), ("xingxing", "星星"), ("ranhou", "然后"), ("chi", "吃"), ("shaokao", "烧烤"), ("he", "喝"),
              ("pijiu", "啤酒"), ("liao", "聊"), ("dao", "到"), ("tianliang", "天亮"), ("zai", "再"), ("huijia", "回家"),
              ("shuijiao", "睡觉")]}


def words(cs):
    return [c.split(" ")[0] for c in cs]


def push(d, *names):
    for n in names:
        d.adb("push", os.path.join(FIXTURES, n), f"{DOWNLOAD}/{n}")


def edits(d, s=None):
    s = s or d.screen()
    return [n for n in s.nodes if n.cls == "EditText"]


def focus(d, e):
    d.tap((e.b[2] - 25, e.c[1]), 1.0)   # the right end: the cursor after any text
    d._keys = None


def clear_field(d, i):
    """empty dialog field i by backspacing its text (Device.clear reads the test page's field)"""
    n = len(edits(d)[i].text)
    if n:
        d.press("bksp", n + 1, after=0.3)
    if edits(d)[i].text:
        raise Blocked(f"清不掉输入框：「{edits(d)[i].text}」")


def type_cn(d, word):
    for code, w in PIECES[word]:
        d.type(code)
        d.cands()
        d.pick(w)


def type_letters(d, text):
    """raw letters (and spaces) with the pinyin keyboard: enter commits the letters as typed"""
    for i, part in enumerate(text.split(" ")):
        if i:
            d.space()
        if part:
            d.type(part)
            d.enter()


def ok(d):
    """the dialog's 确定, until the dialog is gone (the keyboard hiding moves it)"""
    def button(s):
        return next((n for n in s.nodes if n.rid == "button1"), None)
    time.sleep(0.5)
    # a dump as the keyboard goes can lack the dialog's window: not closed, as nothing has pressed it
    b = d.wait(button, timeout=10, what="对话框的确定")
    for _ in range(4):
        d.tap(b.c, 1.7)
        b = button(d.screen())
        if not b:
            return
    raise Blocked(f"对话框关不掉：{[n.text for n in d.screen().nodes if n.text and n.pkg == PKG][:8]}")


def fab(d):
    s = d.screen()
    n = next((n for n in s.app() if n.cls.endswith("ActionButton")), None)
    if not n:
        raise Blocked(f"没有 + 按钮：{s.texts()[:6]}")
    d.tap(n.c, 0.3)
    # the dialog's fields, not a fixed pause: on a busy host 1.2 s was too short
    d.wait(lambda s: edits(d, s), 10, step=0.2, what="the add dialog's fields")


def user_lexicon(d, page=None):
    d.hide_keyboard()
    home(d, "词库与短语", "用户词库", *([page] if page else []))


def add_word(d, word, pinyin=None):
    """手动添加的词 → +: the word, and its pinyin (left empty when None)"""
    user_lexicon(d, "手动添加的词")
    fab(d)
    e = edits(d)
    focus(d, e[0])
    type_cn(d, word)
    if pinyin:
        focus(d, edits(d)[1])
        type_letters(d, pinyin)
    d.hide_keyboard()
    ok(d)


def block_word(d, word):
    user_lexicon(d, "屏蔽的词")
    fab(d)
    focus(d, edits(d)[0])
    type_cn(d, word)
    d.hide_keyboard()
    ok(d)


def item_menu(d, text, option):
    """tap the row showing text, then the menu's option"""
    s = d.screen()
    n = next((n for n in s.app() if n.text.startswith(text)), None)
    if not n:
        raise Blocked(f"列表里没有「{text}」：{s.texts()[:10]}")
    d.tap(n.row().c if n.row() else n.c, 1.0)
    s = d.screen()
    m = next((m for m in s.nodes if m.text == option), None)
    if not m:
        raise Blocked(f"点「{text}」后没有「{option}」：{[x.text for x in s.nodes if x.text][:12]}")
    d.tap(m.c, 1.2)
    return [x.text for x in s.nodes if x.text]


def list_texts(d):
    return [t for t in d.screen().texts() if t not in ("转到上一层级",)]


def count_of(d, title):
    t = d.screen().texts()
    return t[t.index(title) + 1] if title in t else None


def page_cands(d, code, page="text"):
    d.open_page(page)
    d.switch_im("拼音")
    d.type(code)
    return d.cands()


def progress(d):
    """what the progress dialogs and bars said while d's cases waited ("正在分析格式… 45%" and the
    like): per device, as `run --devices` runs one thread each; a case reading it empties it first"""
    if not hasattr(d, "progress"):
        d.progress = []
    return d.progress


def progress_seen(d, x):
    """the screen's texts with a percent in them, kept in progress(d) (once each)"""
    seen = progress(d)
    for t in x.texts():
        if "%" in t and t not in seen:
            seen.append(t)


def messages(s):
    """a dialog's message texts"""
    return [m.text for m in s.nodes if m.rid == "message"]


def show_hidden(d):
    """the picker's ⋮ → 显示隐藏的文件: DocumentsUI leaves out names starting with "." otherwise.
    Already shown, the menu has 隐藏… instead and is closed untouched"""
    more = d.screen().find(desc="更多选项", where="all")
    if not more:
        raise Blocked("文件选择里没有 ⋮")
    d.tap(more.c, 1.0)
    n = d.screen().find(text="显示隐藏的文件", where="all")
    if n:
        d.tap(n.c, 1.5)
    else:
        d.back()


def pick_in_download(d, name, after=1.0):
    """the file picker, open: name in 下载 tapped, then after seconds"""
    # a package the picker has not served yet opens in 最近: go to 下载 through the roots drawer
    s = d.screen()
    if s.find(text="近期的文件"):
        to_downloads(d, s)
    if name.startswith("."):
        show_hidden(d)
    # the exports of earlier runs pile up in 下载 (a grid of two columns): enough scrolls to pass them
    for _ in range(12):
        n = d.screen().find(text=name)
        if n:
            break
        d.swipe((540, 1900), (540, 900), 400)
    else:
        raise Blocked(f"下载里没有 {name}")
    d.tap(n.c, after)


def import_file(d, name, target=None):
    """词库与短语 → 导入词库 → name; returns the dialog's choice before any change, then picks
    target (a prefix of the option) and 导入词库. The toast/dialog after it is returned too.
    A dialog with no choice (a backup's restore, a file refused before the choice, 已有名为…)
    returns (None, its Screen) whatever target is: messages(s) has its text."""
    dict_page(d)
    d.tap_text("导入词库", after=0.3)
    in_picker(d)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出文件选择：{d.top_activity()}")
    pick_in_download(d, name)
    # the whole file is read before the dialog, a large one in seconds; one refused shows 格式不支持
    s = d.wait(lambda x: progress_seen(d, x) or (x if any(m.cls == "CheckedTextView" or m.rid == "message" for m in x.nodes) else None),
               timeout=180, step=1.0, what="并入哪个词库或格式提示")
    opts = [n for n in s.nodes if n.cls == "CheckedTextView"]
    if not opts:
        return None, s
    chosen = next((o.text.split("\n")[0] for o in opts if o.checked), None)
    if target is None:
        return chosen, s
    o = next((o for o in opts if o.text.startswith(target)), None)
    if not o:
        raise Blocked(f"并入哪个词库里没有「{target}」：{[x.text[:12] for x in opts]}")
    d.tap(o.c, 0.5)
    btn = next(n for n in d.screen().nodes if n.text == "导入词库" and n.cls == "Button")
    d.tap(btn.c, 0.3)
    msgs = []
    # a base import returns once the merged file is compiled: the loading dialog up till then
    # read often: the last stage of a large file can pass between two looks a second apart
    d.wait(lambda x: progress_seen(d, x) or not x.find(contains="正在导入"), timeout=240, step=0.2, what="导入完")
    for _ in range(12):
        s = d.screen()
        msgs += [n.text for n in s.nodes if n.cls == "android.widget.Toast$TN" or n.pkg == "com.android.systemui"
                 and n.text and "：" not in n.text[:3]] + [n.text for n in s.nodes if n.rid == "message"]
        time.sleep(0.4)
    return chosen, msgs


def dict_page(d):
    """词库与短语, its sections shown: the page lists the directory off the main thread, and a first
    frame of only its title came while a large 0.3.1 text was being converted"""
    home(d, "词库与短语")
    d.wait(lambda x: "基础词库" in x.texts() or None, timeout=15, step=0.3, what="词库页的基础词库一节")


def dictionaries(d):
    """the 基础词库 section's rows, below 内置词库, up to the 导入 header"""
    dict_page(d)
    t = d.all_texts()
    if "基础词库" not in t or "导入" not in t:
        return t
    return t[t.index("基础词库") + 1:t.index("导入")]




@case("WD-03", base="B0-设置", mutates=True)
def wd03(d):
    d.step("加词")
    user_lexicon(d)
    n0 = count_of(d, "手动添加的词")
    add_word(d, "澜境花园", "lan jing hua yuan")
    rows0 = list_texts(d)
    d.back()
    n1 = count_of(d, "手动添加的词")
    check(any(r.startswith("澜境花园") for r in rows0), f"列表 {rows0[:6]}")
    check(n0 == "0 个词" and n1 == "1 个词", f"词数 {n0} → {n1}")
    add_word(d, "鲸喵屿", "jing miao yu")
    d.step("打加的词")
    c0 = page_cands(d, "lanjinghuayuan")
    d.clear()
    d.type("jingmiaoyu")
    j = words(d.cands())
    d.clear()
    d.type("wozhuzaijingmiaoyu")
    js = words(d.cands())
    d.clear()
    check(first(c0) == "澜境花园", f"lanjinghuayuan {c0[:3]}")
    check(j[:1] == ["鲸喵屿"], f"jingmiaoyu {j[:4]}")
    check(js[:1] == ["我住在鲸喵屿"], f"整句 {js[:3]}")
    d.step("编辑")
    user_lexicon(d, "手动添加的词")
    item_menu(d, "澜境花园", "编辑")
    e = edits(d)
    focus(d, e[0])
    clear_field(d, 0)
    type_cn(d, "澜境公园")
    focus(d, edits(d)[1])
    clear_field(d, 1)
    type_letters(d, "lan jing gong yuan")
    d.hide_keyboard()
    ok(d)
    rows1 = list_texts(d)
    c1 = page_cands(d, "lanjinggongyuan")
    d.clear()
    check(any(r.startswith("澜境公园") for r in rows1), f"编辑后 {rows1[:6]}")
    check(first(c1) == "澜境公园", f"编辑后候选 {c1[:3]}")
    d.step("删除")
    user_lexicon(d, "手动添加的词")
    item_menu(d, "澜境公园", "删除")
    time.sleep(0.5)
    s = d.screen()
    conf = next((n for n in s.nodes if n.rid == "button1"), None)
    if conf:
        d.tap(conf.c, 1.0)
    rows2 = list_texts(d)
    c = page_cands(d, "lanjinggongyuan")
    check(not any("澜境公园" in r for r in rows2), f"删除后 {rows2[:6]}")
    check(first(c) != "澜境公园", f"删除后候选 {c[:3]}")
    return f"词数 {n0} → {n1}；鲸喵屿 第一、整句 {js[:1]}；编辑后第一个是它；删除后候选 {c[:2]}"



def import_dict_words(d):
    push(d, "dict-words.txt")
    import_file(d, "dict-words.txt", "基础词库")
    rows = dictionaries(d)
    if not any("dict-words" in r for r in rows):
        raise Blocked(f"前提没到：基础词库一节 {rows}")
    return rows


def title_of(s):
    """the confirm dialog's title: a custom one (two lines, the format under the question) has no alertTitle id"""
    return next((n.text for n in s.nodes if n.rid == "alertTitle"), "") or next((n.text for n in s.nodes if n.text and n.text.startswith("并入哪个词库")), "")


def java_heap(d):
    """the App Summary's Java Heap, in KB, as dumpsys meminfo has it, after a GC: unswept garbage
    from background work (a table coding frost) read 130 MB, then 60 MB a second later. SIGUSR1
    makes ART collect"""
    pid = d.sh(f"pidof {PKG}").strip()
    if pid:
        d.root(f"kill -10 {pid}")
        time.sleep(1.0)
    m = re.search(r"Java Heap:\s+(\d+)", d.sh(f"dumpsys meminfo {PKG}"))
    return int(m.group(1)) if m else None


def heaps(d, n=5):
    out = []
    for _ in range(n):
        out.append(java_heap(d))
        time.sleep(1.0)
    return out


# how far the Java heap may rise with a large dictionary: compiled and mapped it is a few MB, held whole it was ~150 MB
HEAP_RISE_KB = 64 << 10


def heap_base(d):
    """the keyboard up on the test page, a few keys typed, its heaps: a case's reading to compare with"""
    page_cands(d, "nihao")
    d.clear()
    return heaps(d)


def heap_rise(base, now):
    """the rise of now's median over base's, in KB, the first reading of each left out (the first
    dumpsys meminfo after a while reads high); None if a reading is missing"""
    if None in base[1:] or None in now[1:]:
        return None
    return statistics.median(now[1:]) - statistics.median(base[1:])


# the one release the cases' counts (1914461 个词, 176 行读不懂) come from: uat/README.md
FROST_SHA256 = "86473190c505691c7f1ef7b87345a16b555c75fea30527f472a151b6eb1ad41f"
_frost_ok = {}


def file_sizes(d):
    """the dictionaries directory's names and sizes in bytes"""
    out = {}
    for ln in d.root(f"ls -l {DICTS}").splitlines():
        f = ln.split()
        if len(f) >= 8 and f[4].isdigit():
            out[f[-1]] = int(f[4])
    return out


def frost(d):
    """rime-frost's frost_dict_for_fcitx5.txt, its path in UAT_FROST (89 MB: not among the fixtures)"""
    path = os.environ.get("UAT_FROST")
    if not path or not os.path.isfile(path):
        raise Blocked("UAT_FROST 没指向 frost_dict_for_fcitx5.txt")
    if path not in _frost_ok:
        h = hashlib.sha256()
        with open(path, "rb") as f:
            for b in iter(lambda: f.read(1 << 20), b""):
                h.update(b)
        _frost_ok[path] = h.hexdigest()
    if _frost_ok[path] != FROST_SHA256:
        raise Blocked(f"UAT_FROST 不是用例对应的那一份（SHA-256 {_frost_ok[path][:12]}…，见 uat/README.md）")
    return path


def abazhou(d):
    page_cands(d, "abazhou")
    c = words(d.all_cands())
    d.clear()
    return c


@case("WD-14d", base="B0-设置", mutates=True, heavy=True,
      needs="release,scripted:发版时用发布包跑（UAT_BUILD=release），平时不跑：要雾凇拼音，一条三四分钟（用户 2026-10-30 定）")
def wd14d(d):
    src = frost(d)
    d.open_page("text")
    d.switch_im("拼音")
    base = heap_base(d)
    d.adb("push", src, f"{DOWNLOAD}/frost_dict_for_fcitx5.txt", timeout=300)
    seen = progress(d)
    seen.clear()
    t0 = time.time()
    chosen, s = import_file(d, "frost_dict_for_fcitx5.txt")
    read = time.time() - t0
    title = title_of(s)
    d.back()
    _, msgs = import_file(d, "frost_dict_for_fcitx5.txt", "基础词库")
    rows = dictionaries(d)
    d.open_page("text")
    d.switch_im("拼音")
    heap = heaps(d)
    rise = heap_rise(base, heap)
    c = abazhou(d)
    g = page_cands(d, "gennishuo")
    d.clear()
    sizes = file_sizes(d)
    check(rise is not None and rise < HEAP_RISE_KB, f"Java 堆 {base} → {heap} KB")
    check("跟你说" in words(g)[:3], f"gennishuo 的候选 {words(g)[:6]}")
    check(15 << 20 < sizes.get("frost_dict_for_fcitx5.txt.gz", 0) < 32 << 20
          and 40 << 20 < sizes.get("merged.ymd", 0) < 60 << 20
          and not any(n.endswith((".txt", ".tmp")) for n in sizes), f"词库目录 {sizes}")
    check(any("正在分析格式" in t for t in seen) and any("正在整理词条" in t for t in seen), f"进度 {seen[:8]}")
    check("拼音用 ' 分开" in title and "第三列是概率" in title and "1914461 个词" in title, f"标题 {title!r}")
    check(any("frost_dict_for_fcitx5" in r for r in rows), f"基础词库一节 {rows}")
    check("阿坝州" in c, f"abazhou 的候选 {c[:6]}")
    return f"目录 {sizes}；读 {read:.0f} s；标题 {title.splitlines()[-1]!r}；进度 {seen[:2]}…{seen[-1:]}；Java 堆 {base} → {heap} KB；abazhou {c[:3]}；gennishuo {words(g)[:3]}"


@case("WD-14h", base="B0-设置", mutates=True, heavy=True,
      needs="release,scripted:发版时用发布包跑（UAT_BUILD=release），平时不跑：要雾凇拼音，一条三四分钟（用户 2026-10-30 定）")
def wd14h(d):
    src = frost(d)
    dicts = DICTS
    d.open_page("text")
    d.switch_im("拼音")
    base = heap_base(d)
    d.sh(f"am force-stop {PKG}")
    # the compile's log line counted from here only
    d.sh("logcat -c")
    host_data = f"/data/data/{PKG}/files/host-data"
    d.root(f"mkdir -p {dicts} && chown -R $(stat -c %u:%g /data/data/{PKG}) {host_data} && restorecon -R {host_data}; "
           f"rm -f {dicts}/merged.ymd")
    # a .txt an older version left is converted by itself (SourceNames.unconverted)
    put_dict(d, src, "frost.txt", timeout=300)
    # one 0.3.1 kept turned off: listed off, not compiled
    with tempfile.TemporaryDirectory() as tmp:
        off = os.path.join(tmp, "old.txt.disable")
        with open(off, "w") as f:
            f.write("氪喵星港 ke'miao'xing'gang 0.0\n")
        put_dict(d, off, "old.txt.disable")
    d.open_page("text")
    d.switch_im("拼音")
    early = page_cands(d, "nihao")
    d.clear()
    # the 1 s notice may be gone before a slow dump looks: what was caught is reported, the end state is checked
    d.open_page("text")
    caught = []

    def look(x):
        for t in x.texts(where="all"):
            if ("正在升级词库格式" in t or t == "词库格式已升级") and t not in caught:
                caught.append(t)
        names = d.root(f"ls {dicts}").split()
        return ("merged.ymd" in names and "frost.txt" not in names) or None

    # its own name, not merged.ymd.tmp being written, after the conversion; then the notice's 1 s
    d.wait(look, timeout=300, step=0.5, what="merged.ymd")
    end = time.time() + 3
    while time.time() < end and "词库格式已升级" not in caught:
        look(d.screen())
    log = d.sh("logcat -d | grep 'merged dictionaries:'")
    compiled = re.search(r"merged dictionaries: (\d+) words of 1 files", log)
    bar = next((t for t in caught if "正在升级" in t), None)
    said = "词库格式已升级" in caught or None
    files = d.root(f"ls {dicts}").split()
    time.sleep(3)
    heap = heaps(d)
    rise = heap_rise(base, heap)
    c = abazhou(d)
    g = page_cands(d, "gennishuo")
    d.clear()
    rows = dictionaries(d)
    k = page_cands(d, "kemiaoxinggang")
    d.clear()
    check("氪喵星港" not in words(k), f"停用的词库进了候选 {words(k)[:4]}")
    check(any("已关闭" in r for r in rows), f"停用的词库没列成已关闭 {rows}")
    check(rise is not None and rise < HEAP_RISE_KB, f"Java 堆 {base} → {heap} KB")
    check(compiled and int(compiled.group(1)) > 1_900_000, f"日志里没有合成 frost 的记录：{log[-300:]}")
    check("跟你说" in words(g)[:3], f"gennishuo 的候选 {words(g)[:6]}")
    check(early, "刚弹出的键盘打 nihao 没有候选")
    check({"frost.txt.gz", "old.txt.gz.disable", "merged.ymd"} <= set(files)
          and not any(f.endswith((".txt", ".txt.disable", ".tmp")) for f in files), f"词库目录 {files}")
    check("阿坝州" in c, f"abazhou 的候选 {c[:6]}")
    check(any("frost" in r for r in rows), f"基础词库一节 {rows}")
    return f"合成前 nihao {words(early)[:2]}；空闲栏 {bar!r}；提示 {'看到' if said else '没赶上'}；合成 {compiled.group(1) if compiled else None} 词；目录 {files}；Java 堆 {base} → {heap} KB；abazhou {c[:3]}；gennishuo {words(g)[:3]}"





def add_phrase(d, key, parts, order="1"):
    """自定义短语 → +: 输入码 key, 候选位置 order, 短语 typed from parts: ("cn", word) |
    ("raw", letters) | ("sym", ch) | ("nl",)"""
    d.hide_keyboard()
    home(d, "词库与短语", "自定义短语")
    fab(d)
    e = edits(d)
    focus(d, e[0])
    type_letters(d, key)
    focus(d, edits(d)[1])
    clear_field(d, 1)
    for ch in order:
        d.tap(d.key_node(ch).c, 0.3)
    focus(d, edits(d)[2])
    for p in parts:
        if p[0] == "cn":
            type_cn(d, p[1])
        elif p[0] == "raw":
            type_letters(d, p[1])
        elif p[0] == "sym":
            sym_char(d, p[1])
        elif p[0] == "nl":
            d.enter()
    got = [n.text for n in edits(d)]
    d.hide_keyboard()
    ok(d)
    return got


# dz's row in the list, and its line in customphrase
DZ = "dz,1=北京市海淀区"


def dz(d):
    got = add_phrase(d, "dz", [("cn", "北京市海淀区")])
    if got != ["dz", "1", "北京市海淀区"]:
        raise Blocked(f"短语框里打出 {got}")
    # in the list, its code and its text: else a case says lost of one never added
    d.wait(lambda s: s.find(text=DZ), timeout=5, what=f"列表里的「{DZ}」")




@case("WD-80", base="B0-设置", mutates=True)
def wd80(d):
    d.step("前提")
    # no .txt: the picker asked for text/* greyed it out
    d.adb("push", os.path.join(FIXTURES, "phrases.txt"), f"{DOWNLOAD}/phrases-wd80")
    d.step("导入")
    phrase_menu(d, "导入")
    pick_in_download(d, "phrases-wd80", after=0.1)
    bar = d.wait(lambda x: x if x.find(contains="条短语") else None, timeout=5, step=0.2, what="提示条「导入了 N 条短语」")
    shown = bar.texts()
    check(any("导入了" in t for t in shown), f"导入了：{shown}")
    check(any("上海" in t for t in shown), f"列表里有 sh →「上海」：{shown}")
    d.shot("full", "不带 .txt 的短语文件导入后")


def phrase_menu(d, item):
    """自定义短语 → ⋮ → item (导入 or 导出): the file picker, once the page has read its file"""
    d.hide_keyboard()
    home(d, "词库与短语", "自定义短语")
    # 导入/导出 stay off till the file is read: + shows with them
    d.wait(lambda s: any(n.cls.endswith("ActionButton") for n in s.app()) or None, timeout=15, step=0.3, what="自定义短语页读完（+）")
    more = d.screen().find(desc="更多选项", where="all")
    if not more:
        raise Blocked("自定义短语页没有 ⋮")
    d.tap(more.c, 0.8)
    d.tap_text(item, where="all", scroll=False, after=0.3)
    in_picker(d)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出文件选择：{d.top_activity()}")


@case("WD-37", base="B0-设置", mutates=True)
def wd37(d):
    def rows(s=None):
        # the drawn text alone: the row's box and buttons say it too
        return sum(n.text == DZ for n in (s or d.screen()).app())

    d.step("前提")
    dz(d)
    push(d, "phrases.txt")
    d.step("导入")
    phrase_menu(d, "导入")
    # the import says its count on the one undo bar (a Snackbar), no toast
    pick_in_download(d, "phrases.txt", after=0.1)
    bar = d.wait(lambda x: x if x.find(contains="导入了 1 条短语") else None, timeout=5, step=0.2,
                 what="提示条「导入了 1 条短语」")
    # the bar is up 2.75 s: the list read off the screen the wait returned, 撤销 tapped at once
    shown = bar.texts()
    undo = bar.find(text="撤销")
    check(not bar.find(contains="已添加"), f"没有「已添加」：{shown}")
    check(undo, f"提示条带撤销：{shown}")
    check(rows(bar) == 1, f"导入后 dz 只有一条：{shown}")
    check(any("上海" in t for t in shown), f"导入后有 sh →「上海」：{shown}")
    d.step("撤销")
    d.tap(undo.c, 0.8)
    shown = d.all_texts()
    check(not any("上海" in t for t in shown), f"撤销后 sh 没了：{shown}")
    check(rows() == 1, f"撤销后 dz 还在：{shown}")
    d.shot("full", "撤销后：只少了 sh")
    d.step("再导入一次")
    phrase_menu(d, "导入")
    pick_in_download(d, "phrases.txt", after=0.1)
    d.wait(lambda x: x if x.find(contains="导入了 1 条短语") else None, timeout=5, step=0.2,
           what="再导入的提示条")
    d.shot("full", "导入后页底一个提示条：导入了 1 条短语 / 撤销",
           png=d.adb("exec-out", "screencap", "-p", binary=True))
    shown = d.all_texts()
    check(any("上海" in t for t in shown) and rows() == 1, f"再导入后列表 {shown}")
    d.step("离开再回来")
    d.back()
    home(d, "词库与短语", "自定义短语")
    shown = d.all_texts()
    check(any("上海" in t for t in shown) and rows() == 1, f"回来后列表 {shown}")
    c = page_cands(d, "sh")
    d.clear()
    check(first(c) == "上海", f"sh {c[:3]}")
    d.step("导出")
    # the file this export makes, not one an earlier run left: a name taken saves as "… (1).txt"
    before = set(d.sh(f"ls -1 {DOWNLOAD}").splitlines())
    phrase_menu(d, "导出")
    if not any(n.cls == "EditText" for n in d.screen().app()):
        raise Blocked("保存界面里没有文件名")
    d.tap_text("保存", where="all", scroll=False, after=0.5)
    # the picker makes the file at once, the app writes it after: wait for its bytes, not a fixed pause
    def written(_):
        names = sorted(set(d.sh(f"ls -1 {DOWNLOAD}").splitlines()) - before)
        return names if len(names) == 1 and d.sh(f"stat -c %s '{DOWNLOAD}/{names[0]}'").strip() not in ("", "0") else None
    try:
        new = d.wait(written, timeout=15, step=0.5, what="导出的文件写好")
    except Blocked:
        new = sorted(set(d.sh(f"ls -1 {DOWNLOAD}").splitlines()) - before)
    check(len(new) == 1, f"下载里新文件 {new}")
    if len(new) == 1:
        with tempfile.TemporaryDirectory() as tmp:
            local = os.path.join(tmp, "out.txt")
            d.adb("pull", f"{DOWNLOAD}/{new[0]}", local)
            text = open(local, encoding="utf-8").read()
        check("dz,1=北京市海淀区" in text and "sh,1=上海" in text, f"导出的 {new[0]}：{text[:120]!r}")



case("WD-25", needs="jvm:LexiconUatTest.clearingTheLearnedKeepsYourWordsUnlessAll")(lambda d: None)



def common_menu(d, item):
    """常用词 → ⋮ → item (导入 or 导出): the file picker, once the page has read its file"""
    d.hide_keyboard()
    home(d, "词库与短语", "常用词")
    d.wait(lambda s: any(n.cls.endswith("ActionButton") for n in s.app()) or None, timeout=15, step=0.3, what="常用词页读完（+）")
    more = d.screen().find(desc="更多选项", where="all")
    if not more:
        raise Blocked("常用词页没有 ⋮")
    d.tap(more.c, 0.8)
    d.tap_text(item, where="all", scroll=False, after=0.3)
    in_picker(d)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出文件选择：{d.top_activity()}")


def import_common(d, name):
    """常用词 → 导入 name; returns the confirmation's message, then 确定"""
    push(d, name)
    common_menu(d, "导入")
    pick_in_download(d, name)
    s = d.wait(lambda s: messages(s) and s, timeout=15, step=0.3, what="导入的确认框")
    said = "\n".join(messages(s))
    d.shot("full", "导入常用词的确认框", png=d.adb("exec-out", "screencap", "-p", binary=True))
    ok(d)
    return said


@case("WD-39", base="B0-设置", mutates=True)
def wd39(d):
    d.step("前提")
    said = import_common(d, "common-words.txt")
    check("新增 2 个" in said, f"确认框：{said!r}")
    for code in ("mizipang", "mzp"):
        c = words(page_cands(d, code))
        d.clear()
        check(c[:2] == ["米", "糸"], f"{code} {c[:4]}")
        if code == "mizipang":
            check("米字旁" in c, f"{code} 后面有米字旁：{c[:8]}")
    c = words(page_cands(d, "zhonghuaren"))
    d.clear()
    check(first(c) == "中国", f"zhonghuaren {c[:4]}")
    page_cands(d, "mzp")
    d.space()
    check(d.field_text() == "米", f"mzp 空格：{d.field_text()!r}")
    d.clear()


@case("WD-42", base="B0-设置", mutates=True)
def wd42(d):
    d.step("导入")
    said = import_common(d, "common-words-mixed.txt")
    check("新增 2 个，更新 0 个，跳过 1 行" in said, f"确认框：{said!r}")
    check("第 4 行" in said and "至少填一个替换项" in said, f"跳过的原因：{said!r}")
    shown = d.all_texts()
    check(any("木字旁 → 木" in t for t in shown) and any("中华人民共和国 → 中国" in t for t in shown), f"列表：{shown}")
    d.step("导出")
    before = set(d.sh(f"ls -1 {DOWNLOAD}").splitlines())
    common_menu(d, "导出")
    if not any(n.cls == "EditText" for n in d.screen().app()):
        raise Blocked("保存界面里没有文件名")
    d.tap_text("保存", where="all", scroll=False, after=0.5)
    def written(_):
        names = sorted(set(d.sh(f"ls -1 {DOWNLOAD}").splitlines()) - before)
        return names if len(names) == 1 and d.sh(f"stat -c %s '{DOWNLOAD}/{names[0]}'").strip() not in ("", "0") else None
    try:
        new = d.wait(written, timeout=15, step=0.5, what="导出的文件写好")
    except Blocked:
        new = sorted(set(d.sh(f"ls -1 {DOWNLOAD}").splitlines()) - before)
    check(len(new) == 1 and new[0].startswith("youmo-common-words-"), f"下载里新文件 {new}")
    if len(new) == 1:
        with tempfile.TemporaryDirectory() as tmp:
            local = os.path.join(tmp, "out.txt")
            d.adb("pull", f"{DOWNLOAD}/{new[0]}", local)
            text = open(local, encoding="utf-8").read()
        check(text.startswith("# youmo-common-words 1\n") and "木字旁[mu'zi'pang]\t木\n" in text, f"导出的 {new[0]}：{text[:160]!r}")


case("WD-48", needs="jvm:"
     "EngineBridgeTest$Made.whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords、"
     "EngineBridgeTest$Made.aPhraseOrCommonWordNotSavedIsSaidOnceInItsOwnWordsNotAsLearning、"
     "EngineBridgeTest.aKeyboardChangeNotSavedIsSavedWithTheNext、EngineBridgeTest.aCommonWordsChangeNotSavedIsSavedWithTheNext")(lambda d: None)
case("WD-49", needs="manual:「打开方式」是系统文件应用的界面（从设备存储的 Download 打开）；在真机或模拟器上手工跑")(lambda d: None)


case("WD-59", needs="jvm:"
     "VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap")(lambda d: None)



RARE = "生僻字屏蔽"
RARE_SWITCH = "屏蔽生僻字"   # Android 10 reads a switch with its state after: 「屏蔽生僻字 关闭」
GROUPS = ("三级字", "繁体字", "其它表外字", "扩展区")
NO_BOX = type("NoBox", (), {"desc": ""})()


def ext(cands):
    """the candidates with a character of 扩展区 (U+20000 and on): what the default holds back"""
    return [c for c in cands if any(ord(ch) >= 0x20000 for ch in c)]


def rare_page(d):
    """词库与短语 → 生僻字屏蔽, once its grid is read (the switch shown)"""
    d.hide_keyboard()
    home(d, "词库与短语", RARE)
    # the switch is there (disabled) while the grid is read: a group's head says it is read
    return d.wait(lambda s: rare_box(s, GROUPS[0]) and next((n for n in s.app() if n.text.startswith(RARE_SWITCH)), None),
                  timeout=30, step=0.3, what="生僻字屏蔽页读好")


def rare_switch(d, on):
    """the page's switch turned to on, the page left (its changes saved, the engine told)"""
    sw = rare_page(d)
    if sw.checked != on:
        d.tap(sw.c, 0.8)
        d.wait(lambda s: next((n for n in s.app() if n.text.startswith(RARE_SWITCH) and n.checked == on), None), timeout=8,
               step=0.3, what=f"开关{'打开' if on else '关上'}")
    d.back(1.0)
    return rare_row(d)


def rare_row(d):
    """词库与短语's 生僻字屏蔽 row, as its summary reads once read (「关」, 「已屏蔽 N 个字」)"""
    def said(s):
        texts = [n.text for n in s.app() if n.text]
        if RARE not in texts:
            d.scroll(s)   # the row is near the page's end
            return None
        after = texts[texts.index(RARE) + 1:texts.index(RARE) + 2]
        return after[0] if after and (after[0] == "关" or re.fullmatch(r"已屏蔽 [\d,]+ 个字", after[0])) else None
    return d.wait(said, timeout=15, step=0.3, what="生僻字屏蔽那一行的副标题")


def rare_note(s):
    return next((n.text for n in s.app() if n.text and "改动在离开本页后生效" in n.text), "")


def rare_box(s, group):
    """a group head's box: its description, 「三级字，1,605 个，全部放行」"""
    return next((n for n in s.app() if n.cls == "CheckBox" and n.desc.startswith(group + "，")), None)


def toneless(reading):
    return "".join(c for c in unicodedata.normalize("NFD", reading) if not unicodedata.combining(c)).replace("ü", "v")


@case("WD-50", base="B0-设置", mutates=True)
def wd50(d):
    d.step("关着")
    home(d, "词库与短语")
    row = rare_row(d)
    check(row == "关", f"词库与短语那一行：{row!r}")
    before = page_cands(d, "din")
    d.clear()
    if not ext(before):
        raise Blocked(f"din 的候选栏里本来就没有扩展区的字：{before[:10]}")
    d.step("打开")
    row = rare_switch(d, True)
    check(row.startswith("已屏蔽 "), f"打开后那一行：{row!r}")
    on = page_cands(d, "din")
    d.clear()
    check(on and not ext(on), f"打开后 din：{on[:10]}，扩展区的 {ext(on)}")
    da = words(page_cands(d, "da"))
    d.clear()
    check("大" in da and "打" in da, f"打开后 da：{da[:10]}")
    d.step("关掉")
    check(rare_switch(d, False) == "关", "关掉后那一行不是「关」")
    off = page_cands(d, "din")
    d.clear()
    check(ext(off), f"关掉后 din 里没有扩展区的字：{off[:10]}")
    return f"关 {len(ext(before))} 个扩展区的；{row}：0 个；再关 {len(ext(off))} 个"


case("WD-52", needs="jvm:RareCharsUatTest.theOtherOutOfTableHeldThenOneLetThrough、RareCharsPageUatTest.thePageHoldsBackAndLetsThrough、"
     "RareCharsPageUatTest.aDragHoldsBackARunAndOneUndoTakesItBack、RarePageTest.aDragSetsTheRangeToTheStartsOppositeAndLeavesTheRestAsTheyWere")(lambda d: None)
case("WD-53", needs="jvm:RareCharsUatTest.wubiAutoCommitsTheOneLeftAndAgainChoosesOnceLetThrough、RareCharsUatTest.aWordWithAHeldCharacterIsNotOfferedNorPredicted")(lambda d: None)
case("WD-54", needs="jvm:RareCharsUatTest.handwritingStrokesPartsAndGlideOfferNoneHeld、RareCharsUatTest.withEveryGroupHeldNoListedChineseInputMethodOffersOne")(lambda d: None)
case("WD-55", needs="jvm:UserDataManagerTest.theConfigDataAndThemesAreBackedUpWhereBackupsHaveThemAndRestoredIntoTheirOwnDirectories、"
     "UserDataManagerTest.theUsersTextFilesFollowTheBackupItsCollectionsAndDotEntriesStay、RareCharsUatTest.turnedOnExtensionBIsGoneTheRestStaysTurnedOffItIsBack")(lambda d: None)


@case("WD-62", base="B0-设置", visual=True)
def wd62(d):
    rare_page(d)
    s = d.screen()
    strips = sorted((n for n in s.app() if n.cls == "CheckBox" and n.desc.startswith(GROUPS)), key=lambda n: (n.c[1], n.c[0]))
    names = [n.desc.split("，")[0] for n in strips]
    counts = [n.text for n in s.app() if re.fullmatch(r"已屏蔽 [\d,]+/[\d,]+", n.text)]
    # a strip's box is a CheckBox of its own with nothing said (the strip says it): a cell says its character
    cells = [n.desc for n in s.app() if n.cls == "CheckBox" and n.desc and not n.desc.startswith(GROUPS)]
    samples = [n.text for n in s.app() if "犇" in n.text]
    bottom = d.screen_h()
    d.shot("app", "四张卡片两列两行都在屏幕里，每张有说明、样字和勾选条；没有格子、没有字母条")
    check(names == ["扩展区", "三级字", "繁体字", "其它表外字"], f"卡片的顺序：{names}")
    check(len({n.c[1] for n in strips}) == 2, f"勾选条不是两行：{[n.c for n in strips]}")
    check(all(n.b[3] <= bottom for n in strips), f"勾选条超出屏幕：{[n.b for n in strips]}")
    check(len(counts) == 4, f"「已屏蔽 N/总数」：{counts}")
    check(not cells, f"卡片页上有格子：{cells[:5]}")
    check(samples, "三级字卡片上没有样字（犇）")
    return f"{names}；{counts}"


case("WD-64", needs="jvm:RareCharsPageUatTest.fourCardsAndOffOnlyToLookAt、GroupCardTest.unusable, only the strip fades and stops, the body still opens、"
     "SettingsCardsTest.an unusable strip is dimmed and inert")(lambda d: None)


@case("WD-60", base="B0-设置", mutates=True)
def wd60(d):
    sw = rare_page(d)

    def heads(s):
        # the groups' cards in reading order: each one's name, box state and 「已屏蔽 N/总数」
        boxes = sorted((n for n in s.app() if n.cls == "CheckBox" and n.desc.startswith(GROUPS)), key=lambda n: (n.c[1], n.c[0]))
        held = sorted(((n.c[1], n.c[0]), int(m.group(1).replace(",", ""))) for n in s.app() if n.text
                      for m in [re.match(r"已屏蔽 ([\d,]+)/[\d,]+$", n.text)] if m)
        return [(b.desc.split("，")[0], b.desc.rsplit("，", 1)[-1]) for b in boxes], [h for _, h in held]
    off, _ = heads(d.screen())
    d.tap(sw.c, 0.8)
    on, held = d.wait(lambda s: (lambda h: h if h[0] and h[0][0][1] == "全部屏蔽" and h[1] else None)(heads(s)), timeout=8, step=0.3,
                      what="开关打开、第一组勾上")
    note = rare_note(d.screen())
    total = re.match(r"已屏蔽 ([\d,]+) 个字", note)
    d.shot("app", "打开后第一张卡片是扩展区，已屏蔽的字数和页顶一样")
    d.back(1.0)
    names = [n for n, _ in off]
    check(names == ["扩展区", "三级字", "繁体字", "其它表外字"], f"卡片的顺序：{names}")
    check(on[0][0] == "扩展区", f"打开后第一张：{on[:1]}")
    check(total and held[0] > 0 and held[0] == int(total.group(1).replace(",", "")), f"第一组已屏蔽 {held[:2]}，页顶「{note}」")
    check(len(held) >= 2 and held[1] == 0, f"第二组（三级字）已屏蔽 {held[1:2]}")
    return f"组序 {names}；第一组已屏蔽 {held[0]}，页顶「{note.split(' · ')[0]}」"


# the nine keys' letter keys by the digit they stand for (their keys are named by their letters)
NINE_KEYS = dict(zip("23456789", ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"]))


def nine_cands(d, digits):
    d.open_page("text")
    d.switch_im("拼音")
    k = d.keys(refresh=True)
    d.taps([k[NINE_KEYS[c]] for c in digits], gap=0.35, after=0.6)
    got = d.cands()
    d.clear()
    return got


@case("WD-61", base="B0-设置", mutates=True)
def wd61(d):
    rare_page(d)
    s = d.screen()
    note = rare_note(s)
    held = (rare_box(s, "扩展区") or NO_BOX).desc
    samples = [n.text for n in s.app() if "犇" in n.text]
    d.back(1.0)
    check("离开本页后生效" in note, f"开关下的说明：{note!r}")
    check(held.endswith("全部屏蔽"), f"关着时扩展区的勾选条：{held!r}")
    check(samples, "三级字卡片的样字里没有犇")
    d.step("打开，九键")
    row = rare_switch(d, True)
    check(row.startswith("已屏蔽 "), f"打开后那一行：{row!r}")
    pinyin_keyboard(d, "九键")
    nine = nine_cands(d, "346")
    check(nine and not ext(nine), f"九键 346：{nine[:10]}，扩展区的 {ext(nine)}")
    d.step("开关还开着")
    home(d, "词库与短语")
    again = rare_row(d)
    check(again == row, f"切到九键后那一行：{again!r}，原来 {row!r}")
    sw = rare_page(d)
    check(sw.checked, "切到九键后开关是关的")
    d.back(1.0)
    d.step("全键盘")
    pinyin_keyboard(d, "全键盘")
    full = page_cands(d, "din")
    d.clear()
    check(full and not ext(full), f"切回全键盘 din：{full[:10]}，扩展区的 {ext(full)}")
    d.step("强制停止后")
    d.sh(f"am force-stop {PKG}")
    time.sleep(1)
    ensure_ime(d)
    after = page_cands(d, "din")
    d.clear()
    check(after and not ext(after), f"强制停止后 din：{after[:10]}，扩展区的 {ext(after)}")
    return f"{row}；九键 346 首 {nine[:3]}，全键盘 din 首 {full[:3]}，重启后 {after[:3]}"


@case("WD-57", base="B0-设置", mutates=True)
def wd57(d):
    rare_switch(d, True)
    rare_page(d)
    d.step("搜 da")
    field = d.wait(lambda s: next((n for n in s.app() if n.cls == "EditText"), None), timeout=8, what="搜索框")
    focus(d, field)
    type_letters(d, "da")
    d.hide_keyboard()

    def cells(s):
        got = [n.desc for n in s.app() if n.cls == "CheckBox" and "，" in n.desc and not n.desc.startswith(GROUPS)]
        return got or None
    found = d.wait(cells, timeout=10, step=0.3, what="搜到的格子")
    readings = {c: [toneless(r) for r in c.split("，", 1)[1].split("、")] for c in found}
    check(all("da" in r for r in readings.values()), f"搜 da 列出的：{found[:12]}")
    d.step("恢复默认")
    s = d.screen()
    field = next((n for n in s.app() if n.cls == "EditText"), None)
    focus(d, field)
    d.press("bksp", 3, after=0.3)
    d.hide_keyboard()
    s = d.wait(lambda s: rare_box(s, "三级字") and s, timeout=8, step=0.3, what="三级字的组头")
    first_note = rare_note(s)
    d.tap(rare_box(s, "三级字").c, 0.8)
    s = d.wait(lambda s: "全部屏蔽" in (rare_box(s, "三级字") or NO_BOX).desc and s, timeout=8, step=0.3, what="三级字整组屏蔽")
    check(rare_note(s) != first_note, f"整组屏蔽后页顶没变：{rare_note(s)!r}")
    more = d.screen().find(desc="更多选项", where="all")
    if not more:
        raise Blocked("生僻字屏蔽页没有 ⋮")
    d.tap(more.c, 0.8)
    d.tap_text("恢复默认", where="all", scroll=False, after=0.5)
    said = "\n".join(messages(d.wait(lambda s: messages(s) and s, timeout=8, step=0.3, what="恢复默认的确认框")))
    check("回到只屏蔽扩展区" in said, f"确认框：{said!r}")
    ok(d)
    s = d.wait(lambda s: "全部放行" in (rare_box(s, "三级字") or NO_BOX).desc and s, timeout=8, step=0.3, what="三级字回到放行")
    check(rare_note(s) == first_note, f"恢复默认后页顶：{rare_note(s)!r}，原来 {first_note!r}")
    check(any(n.text == "撤销" for n in s.app()), "恢复默认后底部没有「撤销」")
    return f"搜 da {len(found)} 格；{first_note.split(' · ')[0]}"


@case("WD-66", base="B0-五笔", mutates="learn", clean=True)
def wd66(d):
    # the run ends at the mark: learned without a tap
    d.type("sb je ,")
    d.clear()
    user_lexicon(d, "自动学到的词")
    d.tap_text("李明", contains=True, after=1.0)
    menu = [x.text for x in d.screen().nodes if x.text]
    d.shot("full", "五笔逐字学到的「李明」：菜单里有删除")
    check("删除" in menu, f"菜单里没有删除：{menu[:12]}")
    d.back(after=0.8)
    user_lexicon(d, "手动添加的词")
    fab(d)
    hint = [t for t in d.screen().texts() if "码表里也能打这个词" in t]
    d.shot("full", "加词：拼音框下面的说明")
    check(hint, "加词框里没有码表的说明")
    d.back(after=0.6)
    return f"菜单 {[t for t in menu if len(t) < 6][:6]}；说明 {hint}"
case("WD-71", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testBaseDictionaries")(lambda d: None)
case("WD-75", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testImportTargets")(lambda d: None)
case("WD-76", platforms="ios,harmony", needs="manual:iOS、鸿蒙只记住了邮箱地址时导出给出文件；有没有内容由 learn_backup.rs 的 an_address_book_is_the_users_but_not_an_empty_one 断言")(lambda d: None)
case("WD-77", platforms="ios", needs="manual:iOS 清空学到的也清掉符号最近；SymbolPanelTests testAListWrittenFromBeforeTheAppClearedItIsNone")(lambda d: None)


@case("WD-78", base="B0-设置", mutates=True)
def wd78(d):
    add_word(d, "油墨后")
    d.open_page("text")
    d.type("youmohou")
    c = [x.split(" ")[0] for x in d.cands(want="幽默后")]
    check(c[:1] == ["油墨后"] and "幽默后" in c, f"加了「油墨后」后打 youmohou：{c[:6]}")
    d.clear()


case("WD-81", needs="manual:屏蔽后手动加回，五笔和笔画里打；规则由 Rust 的测试断言")(lambda d: None)
case("WD-83", needs="manual:自定义短语排在只用到一部分拼音的候选后面，数位置；规则由 Rust 的测试断言")(lambda d: None)
case("WD-82", needs="manual:删掉学到的词再撤销，看两个列表；规则由 Rust 的测试断言")(lambda d: None)


@case("WD-79", base="B0-设置", mutates=True)
def wd79(d):
    add_word(d, "油墨后")
    d.open_page("text")
    d.type("youmohoule")
    # past the bar: the decoder reads 油墨后了 first itself, its other sentences after
    c = list(dict.fromkeys(x.split(" ")[0] for x in d.all_cands(pages=2)))
    others = [x for x in c if len(x) == 4 and x.endswith("了") and not x.startswith("油墨后")]
    check(c[:1] == ["油墨后了"] and others, f"加了「油墨后」后打 youmohoule：{c[:8]}")
    d.clear()
case("WD-88", needs="manual:屏蔽只在导入词库里的词，重启后再打；规则由 Rust 的测试断言")(lambda d: None)


case("WD-95", platforms="harmony,ios", needs="manual:鸿蒙、iPhone 上恢复带坏词库的备份")(lambda d: None)


def hm_text(d, text, wait=5, but=None):
    """the shown text tapped, once it is there"""
    end = time.time() + wait
    while not (node := uat._layout_text(d.hdc.layout(), text, but)):
        if time.time() >= end:
            raise Blocked(f"屏上找不到「{text}」")
        time.sleep(0.4)
    d._click(*uat._middle(node["bounds"]))
    time.sleep(0.8)


def hm_import(d, button, local):
    """local put among the downloads and picked in the system's file picker that button opens"""
    name = "uat-" + os.path.basename(local)
    d.hdc.send(local, f"{uat.HARMONY_DOWNLOAD}/{name}")
    d._tap_node(button)
    d._choose(name)
    time.sleep(2)


def hm_first(d, typed, n=1):
    """from the home page's field: the first n candidates of typed, cleared after"""
    d.type(typed)
    c = d.cands()
    d.clear()
    return c[:n]


def hm_rows(d, prefix):
    """the texts of a list's rows <prefix><n>, in order"""
    got = uat._layout_nodes(d.hdc.layout(), prefix)
    rows = sorted((int(k[len(prefix):]), a.get("text", "")) for k, a in got.items() if k[len(prefix):].isdigit())
    return [t for _, t in rows]


@case("WD-120", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的用户词库页",
      covers="WD-03")
def wd120(d):
    def added(word, pinyin):
        d._tap_node("words-add")
        d.fill("word-text", word)
        d.fill("word-pinyin", pinyin)
        d._tap_node("word-ok")
    d.app_page("words-added")
    added("澜境花园", "lan jing hua yuan")
    added("鲸喵屿", "jing miao yu")
    d.back_to_field()
    one, two, line = (hm_first(d, t) for t in ("lanjinghuayuan", "jingmiaoyu", "wozhuzaijingmiaoyu"))
    d.app_page("words-added")
    time.sleep(1)
    rows = hm_rows(d, "word-")
    status = (d._node("words-status") or {}).get("text", "")
    d.shot("full", "用户词库：手动添加的两个词")
    at = next((i for i, t in enumerate(rows) if "澜境花园" in t), None)
    check(at is not None, f"列表里没有「澜境花园」：{rows}")
    d._tap_node(f"word-{at}")
    time.sleep(1)
    hm_text(d, "删除")
    d.back_to_field()
    gone = hm_first(d, "lanjinghuayuan", 8)
    d.app_page("words-added")
    time.sleep(1)
    left = hm_rows(d, "word-")
    check(one == ["澜境花园"] and two == ["鲸喵屿"], f"加的词的首选 {one} {two}")
    check(line == ["我住在鲸喵屿"], f"整句的首选 {line}")
    check(len(rows) == 2 and "2" in status, f"列表 {rows}，「{status}」")
    check(not any("澜境花园" in t for t in left), f"删后列表 {left}")
    check("澜境花园" not in gone, f"删后候选 {gone}")
    return f"加两个词，整句 {line[0]}；{status}；删掉后候选 {gone[:2]}"


@case("WD-128", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的用户词库页",
      covers="WD-21 WD-30 WD-127")
def wd128(d):
    def added(word, pinyin):
        d._tap_node("words-add")
        d.fill("word-text", word)
        d.fill("word-pinyin", pinyin)
        d._tap_node("word-ok")
        time.sleep(1)

    def listed():
        time.sleep(1)
        return hm_rows(d, "word-")
    d.app_page("words-added")
    added("澜境花园", "lan jing hua yuan")
    added("鲸喵屿", "jing miao yu")
    d.back_to_field()
    d.app_page("words-added")
    before = listed()
    d.shot("full", "手动添加的两个词")
    d._tap_node("words-arrange")
    time.sleep(1)
    d.shot("full", "右上角的排序和筛选")
    hm_text(d, "最近学到的在前")
    recent = listed()
    d.hold_node("word-0")
    time.sleep(1)
    d._tap_node("words-all")
    time.sleep(1)
    d.shot("full", "多选：标题写着已选 2 个")
    chosen = uat._layout_text(d.hdc.layout(), "已选 2 个")
    d._tap_node("words-remove")
    time.sleep(1)
    asked = uat._layout_text(d.hdc.layout(), "删除这 2 个词？")
    before_ask = d.hdc.layout()
    d._click(*uat._middle(uat._layout_all(before_ask, "删除")[-1]))
    time.sleep(1)
    d.shot("full", "删掉后底下的撤销")
    gone = hm_rows(d, "word-")
    said = (d._node("words-gone") or {}).get("text", "")
    d._tap_node("words-undo")
    back = listed()
    d.back_to_field()
    first = hm_first(d, "lanjinghuayuan")
    d.app_page("words-added")
    at = listed().index("鲸喵屿")
    d._tap_node(f"word-{at}")
    time.sleep(1)
    hm_text(d, "编辑")
    d.fill("word-text", "鲸喵湾", over=True)
    d.fill("word-pinyin", "jing miao wan", over=True)
    d._tap_node("word-ok")
    d.back_to_field()
    edited, old = hm_first(d, "jingmiaowan"), hm_first(d, "jingmiaoyu", 8)
    check(sorted(before) == sorted(["澜境花园", "鲸喵屿"]), f"加后列表 {before}")
    check(recent == ["鲸喵屿", "澜境花园"], f"最近学到的在前 {recent}")
    check(chosen and asked, f"标题 {chosen}，确认框 {asked}")
    check(not gone and said == "已删掉 2 个", f"删后列表 {gone}，「{said}」")
    check(sorted(back) == sorted(before), f"撤销后列表 {back}")
    check(first == ["澜境花园"], f"撤销后的首选 {first}")
    check(edited == ["鲸喵湾"] and "鲸喵屿" not in old, f"改后 {edited}，旧的 {old}")
    return f"多选两个，{said}，撤销后 {back}；改成 {edited[0]}"


@case("WD-124", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的用户词库页")
def wd124(d):
    def word(text, pinyin, idle, order):
        day = int(time.time() // 86400) - max(idle, 0)
        return {"text": text, "pinyin": pinyin, "count": 2, "lastUsed": -2 ** 31 if idle < 0 else day,
                "idle": -2 ** 31 if idle < 0 else idle, "order": order, "table": ""}
    d.settings(words=json.dumps({"at": int(time.time() * 1000), "added": [], "blocked": [], "learned": [
        word("汪小明", "wang xiao ming", 61, 1), word("鲸喵屿", "jing miao yu", 0, 2), word("澜境花园", "lan jing hua yuan", -1, 0)]}))
    d.app_page("words-learned")
    time.sleep(1)
    every = hm_rows(d, "word-")
    d._tap_node("words-arrange")
    time.sleep(1)
    hm_text(d, "只看很久没用的")
    time.sleep(1)
    unused = hm_rows(d, "word-")
    d.hold_node("word-0")
    time.sleep(1)
    d._tap_node("words-all")
    time.sleep(1)
    d.shot("full", "只看很久没用的，全选后标题写已选 1 个")
    chosen = uat._layout_text(d.hdc.layout(), "已选 1 个")
    check(sorted(every) == sorted(["汪小明", "鲸喵屿", "澜境花园"]), f"全部 {every}")
    check(unused == ["汪小明"] and chosen, f"很久没用的 {unused}，标题 {chosen}")
    return f"{len(every)} 个里很久没用的 {unused}"


@case("WD-125", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的用户词库页")
def wd125(d):
    d._set_methods(["engine-pinyin", "keyboard-us", "engine-erbi"])
    d.settings(rare_chars="# youmo-rare-chars 1\non\t1\ngroups\t\nallow\t\nblock\t龘\n")
    d.app_page("words-added")
    for word, pinyin in (("龘龘", "da da"), ("八国联军", "ba guo lian jun")):
        d._tap_node("words-add")
        d.fill("word-text", word)
        d.fill("word-pinyin", pinyin)
        d._tap_node("word-ok")
        time.sleep(1)
    d.back_to_field()
    held = hm_first(d, "dada", 20)
    d.app_page("words-added")
    # the tables are read for what stands in the way
    time.sleep(4)
    d.shot("full", "两个词打不出的原因")

    def said():
        return " ".join(t for t in _all_texts(d, "words-list") if t)
    before = said()
    d._tap_node(f"word-{hm_rows(d, 'word-').index('龘龘')}")
    time.sleep(1)
    d.shot("full", "点「龘龘」：放行 龘")
    hm_text(d, "放行 龘")
    time.sleep(2)
    d.shot("full", "放行之后")
    after = said()
    d.back_to_field()
    let = hm_first(d, "dada", 20)
    check("含屏蔽的字：龘" in before and "龘龘" not in held, f"放行前「{before}」，dada {held}")
    check(re.search("打不出，前面几码就上屏了 *工", before), f"二笔打不出的「{before}」")
    check("含屏蔽的字" not in after and "龘龘" in let, f"放行后「{after}」，dada {let}")
    return f"放行后 dada 有「龘龘」"


@case("WD-126", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的用户词库页")
def wd126(d):
    d.app_page("words-added")
    for word, pinyin in (("澜境花园", "lan jing hua yuan"), ("鲸喵屿", "jing miao yu")):
        d._tap_node("words-add")
        d.fill("word-text", word)
        d.fill("word-pinyin", pinyin)
        d._tap_node("word-ok")
        time.sleep(1)
    d.back_to_field()
    for _ in range(2):
        d.type("lanjinghuayuan")
        d.pick("澜境花园")
    d.clear()
    d.app_page("words-added")
    time.sleep(1)

    def listed():
        rows = uat._layout_nodes(d.hdc.layout(), "word-")
        return [a.get("text", "") for k, a in sorted(rows.items())]
    before = listed()
    at = hm_rows(d, "word-").index("澜境花园")
    search = uat._middle(d._node("words-search")["bounds"])

    def delete():
        d._tap_node(f"word-{at}")
        time.sleep(1)
        hm_text(d, "删除")
        time.sleep(0.5)
    # 撤销 goes in seconds, a layout's read is as long: where it is comes from a removal taken back at once
    delete()
    undo = uat._middle(d._node("words-undo")["bounds"])
    d._click(*undo)
    time.sleep(1)
    delete()
    # the search field brings the keyboard up, which does the removal: from then on only what it kept undoes it
    d._click(*search)
    time.sleep(1.5)
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(0.5)
    d._click(*undo)
    time.sleep(1)
    queued = (d._node("words-status") or {}).get("text", "")
    d.back_to_field()
    back = hm_first(d, "lanjinghuayuan")
    d.app_page("words-added")
    time.sleep(1)
    after = listed()
    check("1 项改动" in queued, f"撤销还没排上，或删除没先做完：「{queued}」")
    check(back == ["澜境花园"], f"撤销后的首选 {back}")
    check(after == before, f"撤销后 {after}，删之前 {before}")
    return f"键盘删完又放回来：{after}"


@case("WD-121", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的自定义短语页",
      covers="WD-18")
def wd121(d):
    d.app_page("custom-phrases")
    d._tap_node("phrases-add")
    d.fill("phrase-key", "dz")
    d.fill("phrase-value", "北京市海淀区")
    d._tap_node("phrase-ok")
    d.back_to_field()
    seen = [hm_first(d, "dz", 4)]
    second = seen[0][1] if len(seen[0]) > 1 else ""
    for _ in range(2):
        d.type("dz")
        d.pick(second)
        d.press("enter")
    d.clear()
    seen.append(hm_first(d, "dz", 4))
    d.app_page("custom-phrases")
    d._tap_node("phrase-0")
    filled = (d._node("phrase-key") or {}).get("text"), (d._node("phrase-value") or {}).get("text")
    d.shot("full", "自定义短语：点行打开填好的编辑框")
    d.fill("phrase-value", "上海市", over=True)
    d._tap_node("phrase-ok")
    d.back_to_field()
    seen.append(hm_first(d, "dz", 4))
    d.app_page("custom-phrases")
    d._tap_node("phrase-0")
    d._tap_node("phrase-delete")
    d.back_to_field()
    seen.append(hm_first(d, "dz", 4))
    check(filled == ("dz", "北京市海淀区"), f"编辑框填的是 {filled}")
    check(seen[0][0] == "北京市海淀区", f"加后 {seen[0]}")
    check(seen[1][:2] == ["北京市海淀区", second], f"选过两次「{second}」后 {seen[1]}")
    check(seen[2][0] == "上海市", f"改后 {seen[2]}")
    check(not {"北京市海淀区", "上海市"} & set(seen[3]), f"删后 {seen[3]}")
    return " → ".join(s[0] for s in seen)


@case("WD-122", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的常用词页",
      covers="WD-39")
def wd122(d):
    d.app_page("common-words")
    hm_import(d, "common-import", os.path.join(uat.REPO, "uat/fixtures/common-words.txt"))
    if uat._layout_text(d.hdc.layout(), "确定"):
        hm_text(d, "确定")
    d._await("common-0", "导入的常用词", 10)
    d.shot("full", "常用词：导入的两条")
    d.back_to_field()
    full, initials, three = hm_first(d, "mizipang", 8), hm_first(d, "mzp", 2), hm_first(d, "zhonghuaren", 1)
    d.type("mzp ")
    d.expect_field("米")
    check(full[:2] == ["米", "糸"] and "米字旁" in full, f"mizipang 的候选 {full}")
    check(initials == ["米", "糸"], f"mzp 的候选 {initials}")
    check(three == ["中国"], f"zhonghuaren 的首选 {three}")
    return f"mizipang {full[:3]}，mzp {initials}，zhonghuaren {three}"


@case("WD-123", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的生僻字屏蔽页",
      covers="WD-50")
def wd123(d):
    rare = lambda cs: [t for t in cs if any(ord(ch) >= 0x20000 for ch in t)]

    def bar(typed):
        d.type(typed)
        c = d.cands()
        d.clear()
        return c

    def turned(on):
        """the switch turned, and what 词库与短语's row says of it"""
        d.app_page("rare-chars")
        time.sleep(1.5)
        if (d._node("rare-switch") or {}).get("checked") != str(on).lower():
            d._tap_node("rare-switch")
            time.sleep(1)
        d.shot("full", f"生僻字屏蔽：{'开' if on else '关'}")
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(1)
        texts = [t for t in _all_texts(d, "settings-rare-chars") if t]
        d.back_to_field()
        return " ".join(texts)
    before = bar("din")
    said_on = turned(True)
    on, da = bar("din"), bar("da")
    said_off = turned(False)
    off = bar("din")
    check(rare(before), f"没打开时 din 就没有扩展区的字：{before}")
    check(not rare(on) and on, f"打开后 din 还有 {rare(on)}")
    check("大" in da and "打" in da, f"打开后 da 的候选 {da}")
    check("已屏蔽" in said_on and re.search(r"\d", said_on), f"打开后那一行「{said_on}」")
    check(rare(off), f"关掉后 din 没有扩展区的字：{off}")
    check("已屏蔽" not in said_off and "关" in said_off, f"关掉后那一行「{said_off}」")
    return f"din 的扩展区字 {len(rare(before))} → 0 → {len(rare(off))}；「{said_on}」→「{said_off}」"


def _all_texts(d, id):
    """the texts under the node of id"""
    stack = [d.hdc.layout()]
    while stack:
        n = stack.pop()
        if n.get("attributes", {}).get("id") == id:
            return uat._layout_texts(n)
        stack.extend(n.get("children", []))
    return []


def hm_field(d, id):
    return (d._node(id) or {}).get("text", "")


def hm_said(d, text, wait=4):
    """whether a toast or the page says text within wait: a toast is gone in two seconds"""
    end = time.time() + wait
    while time.time() < end:
        if any(text in t for t in uat._layout_texts(d.hdc.layout())):
            return True
    return False


def hm_picked_gone_and_back(d, row, name, shown):
    """the list <row><n> all picked, deleted and taken back: (what it held, after, what is said, after 撤销, where that was)"""
    before = hm_rows(d, row)
    d.hold_node(f"{row}0")
    time.sleep(1)
    d._tap_node(f"{name}-all")
    time.sleep(0.6)
    d.shot("full", f"{shown}：选了全部")
    check(uat._layout_text(d.hdc.layout(), f"已选 {len(before)} 个"), f"{shown}的标题没写「已选 {len(before)} 个」")
    d._tap_node(f"{name}-remove")
    if name == "english":
        time.sleep(1)
        check(uat._layout_text(d.hdc.layout(), f"忘掉这 {len(before)} 个词？"), "没有问「忘掉这几个词？」")
        d._click(*uat._middle(uat._layout_all(d.hdc.layout(), "忘掉")[-1]))
    time.sleep(1)
    gone, said = hm_rows(d, row), hm_field(d, f"{name}-gone")
    d.shot("full", f"{shown}：删掉后底下的撤销")
    undo = uat._middle(d._node(f"{name}-undo")["bounds"])
    d._click(*undo)
    time.sleep(1.2)
    return before, gone, said, hm_rows(d, row), undo


def hm_import_asked(d, name, file):
    """a fixture imported by <name>-import, its question answered: what is offered back"""
    hm_import(d, f"{name}-import", os.path.join(FIXTURES, file))
    hm_text(d, "确定", 15)
    time.sleep(1)
    return hm_field(d, f"{name}-gone")


def hm_photo_refused(d, name, row):
    """a photo picked by <name>-import: said to be no text, the list as it was"""
    was = hm_rows(d, row)
    d.hdc.send(os.path.join(FIXTURES, "photo.jpg"), f"{uat.HARMONY_DOWNLOAD}/uat-photo.jpg")
    d._tap_node(f"{name}-import")
    d._choose("uat-photo.jpg")
    said = hm_said(d, "这不是文本文件")
    check(said, "选了照片没说「这不是文本文件」")
    check(hm_rows(d, row) == was, f"选了照片后列表变了：{was} → {hm_rows(d, row)}")


@case("WD-129", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的自定义短语页",
      covers="WD-80")
def wd129(d):
    d.app_page("custom-phrases")
    hm_import(d, "phrases-import", os.path.join(FIXTURES, "gbk-phrases.txt"))
    said = hm_field(d, "phrases-gone")
    imported = hm_rows(d, "phrase-")
    d.shot("full", "自定义短语：导入 GBK 文件，底下能撤销")
    d._tap_node("phrases-undo")
    time.sleep(1)
    taken = hm_rows(d, "phrase-")
    hm_import(d, "phrases-import", os.path.join(FIXTURES, "gbk-phrases.txt"))
    hm_photo_refused(d, "phrases", "phrase-")
    # the offer to undo the import is over the ＋ and the bottom of the list
    before, gone, deleted, back, _ = hm_picked_gone_and_back(d, "phrase-", "phrases", "自定义短语")
    d.back_to_field()
    d.type("dz")
    c = d.cands(want="北京市海淀区")
    check("导入了 2 条短语" in said, f"导入后底下写「{said}」")
    check(len(imported) == 2 and any("北京市海淀区" in t for t in imported), f"导入后列着 {imported}")
    check(not taken, f"撤销导入后还列着 {taken}")
    check(not gone and deleted == "已删掉 2 个" and back == before, f"删后 {gone}「{deleted}」，撤销后 {back}")
    check("北京市海淀区" in c, f"打 dz 的候选 {c[:4]}")
    return f"GBK 文件：{said}；撤销后空；多选删除「{deleted}」，撤销后 {back}"


@case("WD-130", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的常用词页",
      covers="WD-80")
def wd130(d):
    d.app_page("common-words")
    said = hm_import_asked(d, "common", "common-words.txt")
    imported = hm_rows(d, "common-")
    d.shot("full", "常用词：导入后底下能撤销")
    d._tap_node("common-undo")
    time.sleep(1)
    taken = hm_rows(d, "common-")
    hm_photo_refused(d, "common", "common-")
    hm_import_asked(d, "common", "common-words.txt")
    before, gone, deleted, back, _ = hm_picked_gone_and_back(d, "common-", "common", "常用词")
    check(said == "新增 2 个，更新 0 个" and len(imported) == 2, f"导入后「{said}」，列着 {imported}")
    check(not taken, f"撤销导入后还列着 {taken}")
    check(not gone and deleted == "已删掉 2 个" and back == before, f"删后 {gone}「{deleted}」，撤销后 {back}")
    return f"「{said}」撤得掉；多选删除「{deleted}」，撤销后 {back}"


@case("WD-131", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony,voicepack:鸿蒙的语音写法页，用例自己导入语音包",
      covers="WD-80")
def wd131(d):
    d.import_voice()
    d.open_field("text")
    d.settings_page("voice")
    d._scroll_to("voice-writing")
    d._tap_node("voice-writing")
    time.sleep(1)
    if not d._node("writing-import"):
        raise Blocked("导入了语音包，语音写法还是点不开")
    said = hm_import_asked(d, "writing", "utf16-writing.txt")
    imported = hm_rows(d, "writing-")
    d.shot("full", "语音写法：导入 UTF-16 文件，底下能撤销")
    d._tap_node("writing-undo")
    time.sleep(1)
    taken = hm_rows(d, "writing-")
    hm_photo_refused(d, "writing", "writing-")
    hm_import_asked(d, "writing", "utf16-writing.txt")
    before, gone, deleted, back, _ = hm_picked_gone_and_back(d, "writing-", "writing", "语音写法")
    check(said and len(imported) == 2 and any("微信 → WeChat" in t for t in imported), f"导入后「{said}」，列着 {imported}")
    check(not taken, f"撤销导入后还列着 {taken}")
    check(not gone and deleted == "已删掉 2 个" and back == before, f"删后 {gone}「{deleted}」，撤销后 {back}")
    return f"UTF-16 文件：「{said}」撤得掉；多选删除「{deleted}」，撤销后 {back}"


@case("WD-132", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的英文词库页")
def wd132(d):
    d.app_page("english-words")
    for word in ("Youmoo", "Jingmiao"):
        d._tap_node("english-add")
        d.fill("english-text", word)
        d._tap_node("english-ok")
        time.sleep(1)
    d.back_to_field()
    d.app_page("english-words")
    time.sleep(1)
    search = uat._middle(d._node("english-search")["bounds"])
    before, gone, deleted, back, undo = hm_picked_gone_and_back(d, "english-", "english", "英文词库")
    # deleted again, and done by the keyboard as the search box opens it, before 撤销 (its place known: it goes in seconds)
    d.hold_node("english-0")
    time.sleep(1)
    d._tap_node("english-all")
    d._tap_node("english-remove")
    time.sleep(1)
    d._click(*uat._middle(uat._layout_all(d.hdc.layout(), "忘掉")[-1]))
    time.sleep(0.5)
    d._click(*search)
    time.sleep(1.5)
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(0.5)
    d._click(*undo)
    time.sleep(1)
    d.back_to_field()
    d.app_page("english-words")
    time.sleep(1)
    after = hm_rows(d, "english-")
    d.shot("full", "英文词库：键盘删掉以后撤销回来")
    check(len(before) == 2, f"加了两个词，列着 {before}")
    check(not gone and deleted == "已删掉 2 个" and back == before, f"删后 {gone}「{deleted}」，撤销后 {back}")
    check(sorted(after) == sorted(before), f"键盘删掉后撤销，列着 {after}")
    return f"多选忘掉「{deleted}」，两次撤销后都是 {after}"


case("WD-135", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testPhrasesPickedDeletedAndTakenBack、testPhrasePicksFollowTheList")(lambda d: None)


case("WD-138", platforms="harmony", needs="harmonyunit:鸿蒙 harness 的 TypingHarness 的 keysTypedAsAWordListIsToBeImportedAreKeptAndItComesAfter")(lambda d: None)
