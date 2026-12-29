"""uat/15-privacy-backup.md. The .md is the source of truth; each function follows its case's
前提/操作/预期."""
import json
import os
import re
import tempfile
import time
import zipfile

import uat
from uat import (PKG, Blocked, case, check, choose, ensure_ime, first, glide_on, home, open_url,
                 path_steps, reset, script, in_picker, to_downloads, HARMONY_DOWNLOAD, _layout_text, _layout_texts, _middle)


def words13():
    """13-words.py's helpers (words, phrases)"""
    return script("13-words")


def voice12():
    """12-voice.py's helpers (what listening says)"""
    return script("12-voice")

DOWNLOAD = "/sdcard/Download"


def password(d):
    open_url(d, "password")
    time.sleep(0.6)
    d._keys = None


@case("PR-03", mutates="learn", visual=True)
def pr03(d):
    password(d)
    lab = d.im_label()
    d.type("nihao")
    time.sleep(0.4)
    d.shot("field", "密码框打 nihao")
    for _ in range(6):   # WebView's accessibility text of a password field lags behind
        s = d.screen()
        c, t = d.candidates(s), d.field_text(s) or ""
        if len(t) >= 5:
            break
        time.sleep(0.4)
    check("英文" in lab, f"空格键「{lab}」")
    check(not c, f"有候选 {c[:3]}")
    # WebView hands the password's own text to accessibility; the dots are on the screenshot
    check(len(t) == 5, f"框里「{t}」")
    return f"空格「{lab}」，框里「{t}」"


def globe(d):
    """🌐 as after a pause, then the space key's name"""
    time.sleep(1.8)
    d.tap(d.keys(refresh=True)["globe"], 1.0)
    d._keys = None
    return d.im_label()


def password_text(d, want):
    """the 「密码」 box's text, which lags behind in the WebView"""
    for _ in range(8):
        t = d.field_text(d.screen()) or ""
        if t == want:
            break
        time.sleep(0.4)
    return t


@case("PR-106", visual=True)
def pr106(d):
    password(d)
    check("拼音" in (lab := globe(d)), f"地球键后空格键「{lab}」")
    d.type("nihao")
    s = d.screen()
    c, box = d.candidates(s), d.field_text(s) or ""
    d.shot("candidates", "密码框里打 nihao：编码和候选在键盘上方，框里还是空的")
    check(c and c[0] == "你好", f"候选 {c[:3]}")
    check("你" not in box and "ni" not in box, f"还没选，框里「{box}」")
    d.space()
    time.sleep(0.6)
    check(not (c := d.candidates()), f"上屏后有联想 {c[:3]}")
    d.type("mima")
    d.pick("密码")
    t = password_text(d, "你好密码")
    check(t == "你好密码", f"框里「{t}」")
    check("英文" in (lab := globe(d)), f"再点地球键，空格键「{lab}」")
    d.type("ab")
    t = password_text(d, "你好密码ab")
    check(t == "你好密码ab", f"换回英文打 ab，框里「{t}」")
    d.shot("field", "密码框里的内容是圆点")
    d.open_page("text")
    check("拼音" in (text := d.im_label()), f"「普通文本」空格键「{text}」")
    password(d)
    check("英文" in (again := d.im_label()), f"再进「密码」框空格键「{again}」")
    return f"框里「{t}」；普通框「{text}」，再进密码框「{again}」"


@case("PR-107")
def pr107(d):
    password(d)
    check("拼音" in (lab := globe(d)), f"地球键后空格键「{lab}」")
    d.type("ni")
    said = []
    try:
        for r in (1, 0):
            d.rotate(r)
            time.sleep(1.5)
            d._keys = None
            said.append(d.im_label())
        for mode in ("yes", "no"):
            d.sh(f"cmd uimode night {mode}")
            time.sleep(2.0)
            d._keys = None
            said.append(d.im_label())
    finally:
        d.rotate(0)
        d.sh("cmd uimode night no")
    check(all("拼音" in x for x in said), f"横屏、竖屏、深色、浅色后空格键 {said}")
    d.open_page("text")
    password(d)
    check("英文" in (again := d.im_label()), f"再进「密码」框空格键「{again}」")
    return f"横屏、竖屏、深色、浅色后空格键 {said}；再进来「{again}」"


@case("PR-110", base="B0-语音", mutates=True, visual=True,
      needs="voice:长按空格那一步要语音包（uat.py run 默认导入；--no-voice 时不跑）：没有语音包，听不听都看不出来")
def pr110(d):
    v = voice12()
    glide_on(d, page="password")
    d._keys = None
    check("拼音" in (lab := globe(d)), f"地球键后空格键「{lab}」")
    d.shot("bar", "密码框里换成拼音：没有能用的麦克风，手写按钮灰着")
    d.clip_mic()
    x, y = d.keys(refresh=True)["space"]
    # read with the finger down: lifted, a talk is over and its card says nothing of it
    d.touch(("down", x, y))
    heard = []
    try:
        end = time.time() + 4
        while time.time() < end and not heard:
            s = d.screen()
            heard = [t for t in (v.LISTEN, v.PREPARING, v.SILENT, "加载中…") if v.anywhere(s, t)]
            if "permission" in d.top_activity().lower():
                heard.append("要录音权限")
            time.sleep(0.2)
        d.shot("full", "长按空格按住时：没有「正在听…」")
    finally:
        d.touch(("up", x, y))
    check(not heard, f"长按空格在听：{heard}")
    time.sleep(0.6)
    before = d.field_text() or ""
    k = d.keys(refresh=True)
    # ends on its first key's row: not glided it is that key's swipe, one ended a row up types the key's corner mark
    pts = [k[c] for c in "mingtian"]
    d.touch(*path_steps(pts))
    d.shot("kb", "从 m 划到 n（mingtian）、没抬手：没有轨迹")
    d.touch(("up", *pts[-1]))
    time.sleep(0.8)
    s = d.screen()
    c, box = d.candidates(s), d.field_text(s) or ""
    check("明天" not in c and box == before, f"滑行出了 {c[:3]}，框里「{before}」→「{box}」")

    d.step("在键上划选笔画筛选")
    glide_on(d, page="password", option="笔画/声调筛选")
    d._keys = None
    check("拼音" in (lab := globe(d)), f"地球键后空格键「{lab}」")
    d.type("ni")
    time.sleep(0.6)
    was, code = d.candidates(), d.preedit()
    check(was, "密码框里换成拼音打 ni，没有候选")
    k = d.keys(refresh=True)
    (x, y), across = k["v"], k["b"][0] - k["v"][0]
    end = (x - across, y + across * 3 // 2)
    d.touch(*path_steps([(x, y), end]))
    d.shot("kb", "打着 ni 从 v 往左下划一撇、没抬手：没有轨迹")
    d.touch(("up", *end))
    time.sleep(1.0)
    now, drawn = d.candidates(), d.preedit()
    check(now == was and drawn == code, f"划一撇前「{code}」{was[:4]}，后「{drawn}」{now[:4]}")
    return f"长按空格没有听，划 mingtian 候选 {c[:3]}，框里「{box}」；ni 划一撇前后都是「{code}」{was[:3]}"


case("PR-113", needs="manual:删掉导入的词后恢复备份；规则由 Rust 的测试断言")(lambda d: None)


@case("PR-109", visual=True)
def pr109(d):
    d.testbed("login")
    time.sleep(1.0)

    def into(name, hint):
        d.tap(d.wait(lambda s: s.find(rid=name), what=f"「{hint}」框").c, 1.2)
        d._keys = None

    def typed():
        d.type("nihao")
        time.sleep(0.6)
        held = box()
        d.space()
        time.sleep(0.6)
        return held, box()

    def box():
        return d.testbed_state()["login_retry"]["text"]

    into("login_retry", "输错就清空的密码")
    check("拼音" in (lab := globe(d)), f"地球键后空格键「{lab}」")
    first = typed()
    d.enter()
    time.sleep(1.5)
    d._keys = None
    check(box() == "", "回车后应用没有清空框")
    check("拼音" in (lab := d.im_label()), f"清空后空格键「{lab}」")
    d.shot("emptied", "密码输错、框被清空后，空格键还是拼音")
    again = typed()
    check(first == again == ("", "你好"), f"打 nihao 时和选了以后框里：第一次 {first}，第二次 {again}")
    into("login_user", "用户名")
    into("login_retry", "输错就清空的密码")
    check("英文" in (back := d.im_label()), f"从别的框再点回来空格键「{back}」")
    return f"清空后「{lab}」，重输框里「{again[1]}」；再点回来「{back}」"


def backup(d):
    """备份全部 → 保存 in 下载; returns (the new file, any message seen)"""
    d.hide_keyboard()
    home(d, "备份与恢复")
    before = set(d.sh(f"ls -1 {DOWNLOAD}").splitlines())
    d.tap_text("备份全部", after=0.3)
    in_picker(d)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出保存界面：{d.top_activity()}")
    s = d.screen()
    name = next((n.text for n in s.app() if n.cls == "EditText"), "")
    d.tap_text("保存", where="all", scroll=False, after=0.3)
    # a toast is not in the dump: 备份成功 read off frames grabbed at once, as settle() outlasted the 1 s toast
    t0 = time.time()
    for i, at in enumerate((0.2, 0.5, 0.8)):
        time.sleep(max(0.0, t0 + at - time.time()))
        d.shot("full", f"备份后的提示（应为备份成功）{i + 1}/3",
               png=d.adb("exec-out", "screencap", "-p", binary=True))
    msgs = []
    for _ in range(10):
        msgs += [n.text for n in d.screen().nodes if n.text and ("备份" in n.text or "成功" in n.text)]
        time.sleep(0.3)
    time.sleep(1.0)
    new = sorted(set(d.sh(f"ls -1 {DOWNLOAD}").splitlines()) - before)
    return name, new, msgs


def restore(d, fname, refused=None, took=None):
    """从备份恢复 → fname; returns (the confirmation's text, restarted), after the app came back.
    The caller checks restarted: a case may check the warning first.
    refused: text the import's error dialog must show (a backup this build refuses); returns (that
    dialog's text, False) once it shows over our page, with our process still the same one.
    took: a list the seconds from the file's tap to the refusal shown are added to"""
    d.hide_keyboard()
    home(d, "备份与恢复")
    d.tap_text("从备份恢复", after=1.2)
    in_picker(d)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出文件选择：{d.top_activity()}")
    # a file pushed over adb is in 下载 but not in 近期的文件, where the picker may open
    s = d.screen()
    # 近期的文件 (Android 14+) or 最近 (Android 10's)
    if not s.find(text=fname) and any(s.find(text=t, where="all") for t in ("近期的文件", "最近")):
        to_downloads(d, s)
    for _ in range(4):
        n = d.screen().find(text=fname)
        if n:
            break
        d.swipe((540, 1900), (540, 900), 400)
    else:
        raise Blocked(f"下载里没有 {fname}")
    pid = d.sh(f"pidof {PKG}").strip()
    tapped = time.time()
    d.tap(n.c, 0.3)
    # the file comes first, then the warning: none where its content alone is refused
    said = d.wait(lambda s: "documentsui" not in d.top_activity() and [n for n in s.nodes if n.rid in ("message", "button1", "button2")],
                  timeout=20, what="选好文件后的确认")
    warn = " ".join(n.text for n in said if n.rid == "message")
    # read again once it stands still: a place read as it opens may be beside the button, and a tap outside closes it
    time.sleep(0.8)
    b = next((n for n in d.screen().nodes if n.rid == "button1"), None)
    if b and any(n.rid == "button2" for n in said):
        d.tap(b.c, 0.3)
    if refused:
        # the refusal itself, not a picker tapped on nothing or a crash: no restart alone proves neither
        try:
            msg = d.wait(lambda s: " ".join(n.text for n in s.nodes if n.rid == "message" and refused in (n.text or "")),
                         timeout=20, what=f"拒绝提示（{refused}）")
            if took is not None:
                took.append(time.time() - tapped)
        except Blocked:
            # a restart instead of the refusal is the build accepting the backup: a failure, not a block
            now = d.sh(f"pidof {PKG}").strip()
            check(now == pid, f"该拒绝却没有拒绝提示，进程变了（恢复了或崩溃了）：{pid} → {now or '无'}")
            raise
        top, now = d.top_activity(), d.sh(f"pidof {PKG}").strip()
        check(now == pid, f"拒绝提示后进程变了：{pid} → {now or '无'}")
        if "documentsui" in top:
            raise Blocked(f"拒绝提示后还在文件选择：{top}")
        b = next((n for n in d.screen().nodes if n.rid == "button1"), None)
        if b:
            d.tap(b.c, 0.5)
        ensure_ime(d)
        return msg, False
    # polled, not slept: the process changes, then ours is set again and the restarted page shows
    end, now = time.time() + 20, pid
    while time.time() < end:
        now = d.sh(f"pidof {PKG}").strip()
        if now and now != pid:
            break
        time.sleep(0.3)
    restarted = bool(now) and now != pid   # "" : not back at all
    ensure_ime(d)
    if not restarted:
        return warn, restarted
    # the new process can be up before its page is, and a tap made meanwhile is lost
    def up(s):
        return "MainActivity" in d.top_activity() and d.at_home(s)

    def skip(s):
        return s.find(text="跳过引导") or s.find(text="跳过介绍")
    try:
        # over a clean install (the gates') the guide, and over an old backup's settings the intros since, open first
        s = d.wait(lambda s: s if up(s) or skip(s) else None, timeout=15, what="恢复后重启的设置首页")
        if skip(s):
            # read again once it stands still: 下一步 is beside it
            time.sleep(1.0)
            d.tap(skip(d.screen()).c, 1.0)
            d.wait(up, timeout=15, what="跳过介绍后的设置首页")
    except Blocked:
        s = d.screen()
        raise Blocked(f"恢复后：{d.top_activity()} {s.texts()[:8]}")
    time.sleep(1.0)
    return warn, restarted


def setup_dz_word(d):
    words13().dz(d)
    words13().add_word(d, "澜境花园", "lan jing hua yuan")
    # an imported base dictionary too: backups leave merged.ymd out, a restore merges it again
    words13().import_dict_words(d)


def per_page(d):
    """实体键盘 → 每页候选数: the option checked in its list"""
    home(d, "实体键盘")
    d.tap_text("每页候选数", after=1.0)
    # the dialog's rows only: the page behind it, also in the dump, has a checked switch
    v = next((n.text for n in d.screen().app() if n.checked and n.cls == "CheckedTextView"), None)
    d.back()
    return v


@case("PR-10", base="B0-设置", mutates=True, visual=True)
def pr10(d):
    d.step("备份")
    setup_dz_word(d)
    name, new, msgs = backup(d)
    check(new and new[0].startswith("youmo_") and new[0].endswith(".youmobackup"), f"下载里新文件 {new}（保存名 {name}）")
    with tempfile.TemporaryDirectory() as tmp:
        local = os.path.join(tmp, new[0])
        d.adb("pull", f"{DOWNLOAD}/{new[0]}", local, timeout=120)
        with zipfile.ZipFile(local) as z:
            dicts = [x for x in z.namelist() if "/dictionaries/" in x and not x.endswith("/")]
            phrases = z.read("data/pinyin/customphrase").decode() if "data/pinyin/customphrase" in z.namelist() else ""
    # before the reset: what is missing here was not lost by the restore
    check(words13().DZ in phrases.splitlines(), f"备份里的自定义短语 {phrases!r}")
    d.step("重置后恢复")
    reset(d, "B0-设置", "设置")
    warn, restarted = restore(d, new[0])
    # checked before anything else: the rest means nothing without a restart
    check("覆盖" in warn and "标点用自带的" in warn and "剪贴板最近记录不动" in warn, f"确认前的提示「{warn[:60]}」")
    check(restarted, "应用没有重启")
    c1 = words13().page_cands(d, "dz")
    d.clear()
    d.type("lanjinghuayuan")
    c2 = d.cands()
    d.clear()
    rows = words13().dictionaries(d)
    # compiled again after the restart: a few seconds for dict-words
    k = []
    for _ in range(10):
        k = words13().words(words13().page_cands(d, "kemiaotangpu"))
        d.clear()
        if "氪喵糖铺" in k:
            break
        time.sleep(3)
    # the name and its status (已开启 · N 个词) are separate texts of one row
    i = rows.index("dict-words") if "dict-words" in rows else -1
    check(i >= 0 and i + 1 < len(rows) and "个词" in rows[i + 1], f"基础词库一节 {rows}")
    check(first(c1) == "北京市海淀区", f"dz {c1[:3]}")
    check(first(c2) == "澜境花园", f"lanjinghuayuan {c2[:3]}")
    check("氪喵糖铺" in k, f"kemiaotangpu {k[:4]}")
    d.step("改了再恢复")
    words13().add_phrase(d, "yx", [("raw", "test"), ("sym", "@"), ("raw", "example"), ("sym", "."), ("raw", "com")])
    c0 = words13().page_cands(d, "yx")
    if first(c0) != "test@example.com":
        raise Blocked(f"前提没到：yx {c0[:3]}")
    d.clear()
    d.hide_keyboard()
    home(d, "实体键盘")
    choose(d, "每页候选数", "5")
    # copied after the backup: the restore leaves 最近 as the phone has it
    tb = script("05-toolbar")
    tb.copy_word(d, "公园")
    tb.clip_panel(d)
    if not tb.clip_item(d, "公园"):
        raise Blocked("前提没到：剪贴板面板里没有刚复制的「公园」")
    tb.back_to_keys(d)
    d.hide_keyboard()
    check(restore(d, new[0])[1], "应用没有重启")
    d.open_page("text")
    d.press(",")
    pt = d.field_text()
    d.clear()
    n = per_page(d)
    c = [x.split(" ")[0] for x in words13().page_cands(d, "yx")]
    d.clear()
    tb.clip_panel(d)
    clip = [x.text for x in tb.clip_items(d)]
    tb.back_to_keys(d)
    check(any(x.endswith("/dict-words.txt.gz") for x in dicts)
          and not any(x.endswith(("merged.ymd", ".tmp", "/dict-words.txt")) for x in dicts), f"备份里的词库 {dicts}")
    check(n == "7", f"再恢复后每页候选数「{n}」")
    check("test@example.com" not in c, f"再恢复后 yx {c[:4]}")
    check(pt == "，", f"再恢复后点底排的，打出「{pt}」")
    check(any(x.startswith("公园") for x in clip), f"再恢复后剪贴板 {clip[:4]}")
    return f"{new[:1]}；提示 {msgs[:1] or '（看截图）'}；重启了；dz {c1[:1]}；{c2[:1]}；基础词库 {rows[:3]}；kemiaotangpu {k[:2]}；再恢复后每页 {n}，yx {c[:2]}，标点「{pt}」"


@case("PR-34", base="B0-设置", mutates=True)
def pr34(d):
    py = script("06-pinyin")
    d.open_page("text")
    d.switch_im("拼音")
    py.learn_sentence(d)
    d.type(py.SENTENCE_PY)
    c0 = d.cands()
    d.clear()
    if first(c0) != py.SENTENCE:
        raise Blocked(f"前提（PY-34）没到：{c0[:3]}")
    d.hide_keyboard()
    home(d, "备份与恢复")
    before = set(d.sh(f"ls -1 {DOWNLOAD}").splitlines())
    d.tap_text("备份全部", after=0.3)
    in_picker(d)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出保存界面：{d.top_activity()}")
    # turned while the picker is open: the settings page behind it is rebuilt before the save
    d.rotate(1)
    d.tap_text("保存", where="all", scroll=False, after=3.0)
    d.rotate(0)
    new = sorted(set(d.sh(f"ls -1 {DOWNLOAD}").splitlines()) - before)
    if not new:
        raise Blocked("转屏后保存，下载里没有新文件")
    reset(d, "B0-设置", "设置")
    check(restore(d, new[0])[1], "应用没有重启")
    d.open_page("text")
    d.switch_im("拼音")
    d.type(py.SENTENCE_PY)
    c = d.cands()
    d.clear()
    check(first(c) == py.SENTENCE, f"恢复后 {py.SENTENCE_PY} {c[:3]}")
    return f"{new[0]}；恢复后 {c[:3]}"


case("PR-13", needs="release:要同一版本的正式包覆盖安装，再导入语音包")(lambda d: None)


case("PR-14", needs="release:上一版正式版装上再覆盖安装这一版正式版，签名要一致")(lambda d: None)
case("PR-75", needs="release:v0.7.1 正式版学词、加词、固定、往后排、屏蔽后覆盖安装这一版正式版（直接读 0.7.1 的文件），签名要一致；发版时手动跑")(lambda d: None)





def backups(d):
    """用户词库 → 学习备份: the rows under 备份"""
    words13().user_lexicon(d, "学习备份")
    # the rows come from a coroutine started on resume, the uninstall note below them from the start: filled once a
    # backup's row or 还没有备份 is there
    deadline = time.time() + 8
    while True:
        t = d.all_texts()
        rows = [r for r in (t[t.index("备份") + 1:] if "备份" in t else t) if not r.startswith("卸载输入法会丢掉")]
        if rows or time.time() > deadline:
            return rows
        time.sleep(0.5)




case("PR-35", needs="release:gate 3（gates.py backups，在模拟器上跑）恢复 fixtures/upgrade/v0.3.0 的备份")(lambda d: None)


case("PR-36", needs="release:gate 3（gates.py backups，在模拟器上跑）恢复 fixtures/upgrade/v0.3.1 的备份")(lambda d: None)


case("PR-37", needs="release:gate 3（gates.py backups，在模拟器上跑）恢复 fixtures/upgrade/v0.3.2 的备份")(lambda d: None)




case("PR-42", needs="jvm:KotlinHostTest.anUnreadableFileIsNeverWrittenOverAndTheUserIsTold、"
     "KotlinHostTest.filesNotSettledAreReadButNotWrittenAndTheUserIsTold、"
     "UserDataManagerTest.aBackupAndARestoreAreRefusedWhileNotSettled、"
     "EngineBridgeTest.theKeyboardsPinIsRefusedWhereTheFileWouldBeLost、EngineBridgeTest.theKeyboardsPinIsRefusedWhereDataIsNotSettled、"
     "ThemeFilesManagerTest.themesNotSettledAreNotWritten")(lambda d: None)


@case("PR-76", base="B0-设置", mutates=True)
def pr76(d):
    """the debug build: a stash of three garbage bytes where a restore leaves the backup's learning stands for one
    that does not read (a newer build's, or damaged); the notice, the set-aside and the typing are the glue's"""
    told = "恢复的备份里学到的读不出来"
    py = script("06-pinyin")
    d.step("先在手机上学一个词（PY-34）：提示说手机上原来学到的照常使用")
    ensure_ime(d)
    d.open_page("text")
    d.switch_im("拼音")
    py.learn_sentence(d)
    d.type(py.SENTENCE_PY)
    learned = d.cands()
    d.clear()
    if first(learned) != py.SENTENCE:
        raise Blocked(f"前提（PY-34）没到：{learned[:3]}")
    # the learning's write lands before the force-stop
    time.sleep(2.0)
    d.step("放一份读不出来的恢复存档，重启")
    f = d.field()
    if f is None:
        raise Blocked("没有聚焦的框")
    at = f.c
    # the keyboard down: the notice waits for the next one shown (here the tap below), then stays 2 s (STEADY_MS)
    d.hide_keyboard()
    time.sleep(0.8)
    d.sh(f"run-as {PKG} sh -c 'rm -rf files/engine/learn.restore.unreadable && mkdir -p files/engine/learn.restore/1000 "
         f"&& printf \"\\001\\002\\003\" > files/engine/learn.restore/1000/learning.fxlb'; am force-stop {PKG}")
    check("learning.fxlb" in d.sh(f"run-as {PKG} ls files/engine/learn.restore/1000"), "存档没放进去")
    ensure_ime(d)
    d.tap(at, 0)
    # the notice is its own popup window, not the keyboard's
    note = d.wait(lambda s: s.find(contains=told, where="all"), 15, step=0.2, what=f"键盘上方的「{told}」")
    d.need_keyboard()
    d.type("nihao")
    c = d.cands()
    d.clear()
    check(first(c) == "你好", f"提示时 nihao 的候选 {c[:3]}")
    d.type(py.SENTENCE_PY)
    kept = d.cands()
    d.clear()
    check(first(kept) == py.SENTENCE, f"手机上原来学到的没照常用：{py.SENTENCE_PY} 的候选 {kept[:3]}")
    files = d.sh(f"run-as {PKG} ls files/engine").split()
    check("learn.restore.unreadable" in files and "learn.restore" not in files, f"没另放一边：{files}")
    d.step("再重启不再提示")
    d.hide_keyboard()
    time.sleep(0.8)
    d.sh(f"am force-stop {PKG}")
    ensure_ime(d)
    d.tap(at, 0)
    again = None
    for _ in range(10):   # the 2 s it would be up
        again = again or d.screen().find(contains=told, where="all")
        time.sleep(0.2)
    d.need_keyboard()
    d.type("nihao")
    c2 = d.cands()
    d.clear()
    check(not again, "再启动又提示了一次")
    check(first(c2) == "你好", f"再启动后 nihao 的候选 {c2[:3]}")
    return f"「{note.text}」；{py.SENTENCE} 照样第一；另放到 learn.restore.unreadable；再启动不提示；nihao → {c[:2]}"


case("PR-51", needs="manual:要恢复备份造出同名的 3.0 主题和主题包两张卡，再分别删除")(lambda d: None)
case("PR-52", needs="jvm:BackupEntriesTest.aFileIsCopiedOnlyIfAZipOfSizeAndRoomAndReadByItsEndRecord、BackupEntriesTest.aFullFieldIsReadFromZip64OnlyWhereItsRecordIsThereAndHolds、BackupEntriesTest.aBackupOfTooManyEntriesIsRefusedBeforeAnyIsUnpacked、UserDataManagerTest.aBackupOfTooManyEntriesStopsAsItIsUnpacked、"
     "UserDataManagerTest.aFileWithoutTheMetadataIsRefusedAndNothingChanges")(lambda d: None)
@case("PR-52b", base="B0-设置", mutates=True)
def pr52b(d):
    """a zip of 100 001 empty folders refused at once, by its central directory: not after each was
    unpacked"""
    d.step("把 many.zip 放进下载")
    with tempfile.TemporaryDirectory() as tmp:
        local = os.path.join(tmp, "many.zip")
        with zipfile.ZipFile(local, "w") as z:
            for i in range(100001):
                z.writestr(f"d{i}/", "")
        d.adb("push", local, f"{DOWNLOAD}/many.zip", check=True, timeout=120)
    try:
        d.step("从备份恢复选 many.zip")
        took = []
        msg, _ = restore(d, "many.zip", refused="条目超过 10 万个", took=took)
        print(f"{d.serial}: PR-52b 拒绝用了 {took[0]:.1f} 秒（从点文件到提示，含一次 1 秒的等待和读屏）", flush=True)
        # the tap's own second and the screen reads in it: the refusal itself well under that
        check(took[0] < 8, f"点 many.zip 后 {took[0]:.1f} 秒才提示「{msg}」")
    finally:
        d.sh(f"rm -f {DOWNLOAD}/many.zip")


case("PR-52a", needs="manual:系统文件选择器里选改过名的备份、不是备份的 zip、图片和条目太多的 zip；在真机或模拟器上手工跑")(lambda d: None)

case("PR-56", needs="jvm:AppPrefsTest.zeroSixsKeyHandwritingIsOffWithTheToolbarsHandwritingPinned、"
               "KotlinHostHandwritingTest.zeroSixsHandwritingInputMethodMovesOntoTheToolbarAndTheUserIsToldOnce、HandwritingRetireTest.eachGroupWithoutHandwriting")(lambda d: None)
case("PR-57", needs="manual:要 0.6.0 做的「备份全部」（列表里有手写、学过「澜」），恢复后看列表、手写开关和「澜」的排序")(lambda d: None)
case("PR-58", needs="jvm:KotlinHostHandwritingTest.zeroSixsTraditionalHandwritingIsPinyinsWhereItTookItsPlace、"
               "HandwritingRetireTest.traditionalHandwritingGoesToPinyinWhereItTookHandwritingsPlace")(lambda d: None)
case("PR-60", needs="manual:要 0.6.0 的包：0.6.1 的备份恢复到 0.6.0 不崩、照升级前的设置；在 0.6.0 改了再升回来用降级前 0.6.1 的样式")(lambda d: None)
case("PR-63", needs="manual:要 0.6.0 的正式包：升级后已装主题包的 ⇧ 变分词，恢复 0.6.0 的备份带进来的包也变、0.6.1 的备份的不变；记录和改写由 ThemeSeparatorMigrationTest.aRestoreOfABackupOfBefore061RecordsItsPacks、ThemeSeparatorMigrationTest 查")(lambda d: None)


case("PR-68", needs="jvm:ThemeLayoutsToListTest.aBackupOf060sPacksIsListedAtTheStartAfterItsRestoreItsChoicesSwitched、"
                     "ThemeLayoutsToListTest.aRestoreOf061sPacksListsThemAndChoosesNone、"
                     "ThemeLayoutsToListTest.onePackImportedUntickedIsRecordedNotListed、"
                     "ThemeLayoutsToListTest.aRestoreAsTheStartListsDropsItsSwitchOnlyPastItsChecks、"
                     "ThemeLayoutsToListTest.aRestoreWaitsForASwitchBegunBeforeIt")(lambda d: None)


@case("PR-77", base="B0-设置", mutates=True)
def pr77(d):
    d.step("放好数据，备份")
    setup_dz_word(d)
    home(d, "实体键盘")
    choose(d, "每页候选数", "5")
    _, new, _ = backup(d)
    check(new and new[0].endswith(".youmobackup"), f"下载里新文件 {new}")
    d.step("改掉，同一台恢复")
    home(d, "实体键盘")
    choose(d, "每页候选数", "7")
    tb = script("05-toolbar")
    tb.copy_word(d, "公园")
    d.hide_keyboard()
    warn, restarted = restore(d, new[0])
    check(restarted, "应用没有重启")
    check("剪贴板最近记录不动" in warn and "留 7 天" in warn, f"确认框「{warn[:60]}」")
    n = per_page(d)
    c = words13().page_cands(d, "dz")
    d.clear()
    tb.clip_panel(d)
    clip = [x.text for x in tb.clip_items(d)]
    tb.back_to_keys(d)
    check(n == "5", f"恢复后每页候选数「{n}」")
    check(first(c) == "北京市海淀区", f"dz {c[:3]}")
    check(any(x.startswith("公园") for x in clip), f"恢复后剪贴板 {clip[:4]}")
    return f"每页 {n}，dz {c[:1]}，剪贴板 {clip[:2]}"


case("PR-79", needs="manual:要 0.7.1 正式版做的 .zip；两种备份各恢复、撤销一次")(lambda d: None)
case("PR-81", needs="manual:要改过清单的备份；跳过的留手机上的由 PortableRestoreTest.aSkippedItemLeavesThePhonesOwn 查")(lambda d: None)
case("PR-82", needs="manual:截断的、改了一个字节的备份")(lambda d: None)
case("PR-83", needs="manual:恢复后撤销，还没写成脚本")(lambda d: None)
case("PR-85", needs="release:这一版的备份拿到 0.7.1 正式版；发版时手动跑")(lambda d: None)
case("PR-86", needs="manual:恢复中途 kill -9，还没写成脚本")(lambda d: None)
case("PR-87", needs="release:0.7.1 正式版放满数据后升级，两份备份各恢复到新装的这一版；发版时手动跑")(lambda d: None)
case("PR-89", needs="manual:模拟器 debug 包，adb root 后让恢复做不完")(lambda d: None)


case("PR-05", needs="manual:密码框里展开的工具栏和数字行的截图、收起键盘再点回框里又展开；栏上的规则由 ToolbarSituationsUatTest 查，还没写成脚本，在模拟器上手工跑")(lambda d: None)


HANDED_ROUND = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../lib/engine-rs/backup/tests/handed-round.zip")
# its theme 薄荷 by the id of its name (backup's theme_id), which the file itself has under another
HANDED_THEME = "user:theme-ae506736"


def _harmony_has(d):
    """from the backup page: whether the sample's theme is there, and the first candidate of youmohou"""
    d.leave_themes()
    d.themes_page()
    theme = [c for c in d.theme_cards() if c.startswith("user:")] == [HANDED_THEME]
    d.leave_themes()
    d.type("youmohou")
    word = first(d.cands())
    d.clear()
    return theme, word


def _harmony_clip(d):
    """from the keyboard: the clipboard's first favourite"""
    d.bar("clipboard")
    d._tap_node("clip-favorites")
    text = (d._node("clip-0") or {}).get("text", "")
    d._tap_node("clip-back")
    return text


@case("PR-90", mutates=True, platforms="harmony", needs="harmony:鸿蒙的备份页")
def pr90(d):
    d.backup_page()
    asked = d.read_backup(HANDED_ROUND)
    check("安卓手机" in asked and "与手机上现有的合并" in asked and "会跳过" in asked, f"确认框「{asked[:120]}」")
    d.restore_read()
    theme, fresh = _harmony_has(d)
    check(theme, "安卓的备份恢复后没有主题薄荷")
    clip = _harmony_clip(d)
    check(clip == "收藏", f"安卓的备份恢复后剪贴板收藏第一条是「{clip}」")
    d.type("youmohou")
    # once the bar stands still: the sentence model puts its order in after the first words are shown
    shown = d.cands()
    for _ in range(10):
        time.sleep(0.8)
        was, shown = shown, d.cands()
        if was == shown:
            break
    learned = shown[1]
    # twice, as the engine puts a choice first at its second time; left in the field: deleted right away, it would not
    # be learned
    d.pick(learned)
    d.type("youmohou")
    d.pick(learned)
    d.type("youmohou")
    check(first(d.cands()) == learned, f"选了两次「{learned}」，第一个是「{first(d.cands())}」")
    d.pick(learned)
    with tempfile.TemporaryDirectory() as tmp:
        own = os.path.join(tmp, "own.youmobackup")
        d.backup_page()
        d.make_backup(own)
        d.reach("B0", "text")
        d.backup_page()
        asked = d.read_backup(own)
    check("鸿蒙手机" in asked, f"确认框「{asked[:120]}」")
    d.restore_read()
    got = _harmony_has(d)
    check(got == (True, learned), f"清空后恢复自己的备份：{got}，要「{learned}」")
    clip = _harmony_clip(d)
    check(clip == "收藏", f"清空后恢复自己的备份，剪贴板收藏第一条是「{clip}」")
    d.backup_page()
    d.undo_restore()
    got = _harmony_has(d)
    check(got == (False, fresh), f"撤销后：{got}，要「{fresh}」")


ANDROID_COMMANDS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../fixtures/backups/android-commands.youmobackup")


case("PR-147", platforms="ios,harmony", needs="iosunit,harmonyunit,manual:BackupTests 的 testWhatTheBackupHasNoneOfIsClearedAndSaidAndBackWithUndo；鸿蒙 harness 的 RestoresHarness 的 whatTheBackupHasNoneOfIsClearedAndBackWithUndo；鸿蒙的确认框手工看")(lambda d: None)


HARMONY_072 = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                           "../../app/src/test/resources/backups/xplat/harmony-0.7.2.youmobackup")


@case("PR-152", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的备份页")
def pr152(d):
    done = "已恢复，键盘下次打开时生效"

    def restored(file, what):
        d.read_backup(file)
        said = " ".join(d.restore_read())
        d.shot("full", what)
        check("清空" not in said and "读不出" not in said and "已恢复" in said, f"{what}：「{said[-200:]}」，要「{done}」")

    def favorites():
        d.back_to_field()
        d.bar("clipboard")
        d._tap_node("clip-favorites")
        got = [t for i in range(4) if (t := (d._node(f"clip-{i}") or {}).get("text", ""))]
        d.shot("full", "剪贴板的收藏")
        d._tap_node("clip-back")
        return sorted(got)

    # a new install: twice with the keyboard never shown
    d.backup_page()
    restored(HANDED_ROUND, "刚装好，第一次恢复")
    restored(HARMONY_072, "刚装好，马上第二次")
    # not read by anything yet: the undo keeps them all the same
    d.undo_restore()
    got = favorites()
    check(got == ["收藏"], f"刚装好的手机恢复两次后收藏是 {got}")
    d.type("nihao")
    d.pick(first(d.cands()))
    d.backup_page()
    restored(HANDED_ROUND, "用过的，第一次恢复")
    restored(HARMONY_072, "用过的，马上第二次")
    d.undo_restore()
    got = favorites()
    check(got == ["收藏"], f"撤销后收藏是 {got}")


@case("PR-143", mutates=True, platforms="harmony", needs="harmony:鸿蒙的备份页")
def pr143(d):
    def commands(path):
        with zipfile.ZipFile(path) as z:
            values = json.loads(z.read("settings.json"))["values"]
        return {k: values.get(k) for k in ("key_swipes", "scroll_lists", "two_finger_gestures", "pet_actions",
                                           "toolbar_buttons", "space_long_press_behavior")}
    d.backup_page()
    d.read_backup(ANDROID_COMMANDS)
    said = " ".join(d.restore_read())
    want = "有 1 个命令这台手机用不了：撤销。都留着，换回安卓照常。"
    d.shot("full", "恢复完的提示")
    check("已恢复，键盘下次打开时生效" in said and want in said, f"恢复完的提示「{said[:200]}」")
    _hm_tap_last(d, "确定")
    with tempfile.TemporaryDirectory() as tmp:
        own = os.path.join(tmp, "own.youmobackup")
        d.make_backup(own)
        kept, was = commands(own), commands(ANDROID_COMMANDS)
        # the sample is of before 乱序17 had its own: the restore copies 全键盘's to it once, and marks that it did
        kept["key_swipes"] = "\n".join(l for l in kept["key_swipes"].split("\n") if not l.startswith(("#copied", "luan17/")))
        check(kept == was, f"鸿蒙再备份出来的 {kept}，安卓的 {was}")
        d._back_home()
        d.backup_page()
        d.read_backup(own)
        said = " ".join(d.restore_read())
    check("用不了" in said, f"在这台上设过的照样说：「{said[:200]}」")
    _hm_tap_last(d, "确定")


@case("PR-91", mutates=True, platforms="harmony", needs="harmony:鸿蒙的备份页")
def pr91(d):
    seen = []
    for wait in (0, 0.15, 0.4):
        d.backup_page()
        d.read_backup(HANDED_ROUND)
        d.tap_and_kill("backup-restore", wait)
        d.backup_page()
        undo = "没有可以撤销的恢复" not in d._backup_done("重开")
        theme, _ = _harmony_has(d)
        check(theme == undo, f"恢复后 {wait} s 杀掉：能撤销 {undo}，主题 {theme}")
        seen.append(undo)
        if undo:
            d.backup_page()
            d.undo_restore()
            check(not _harmony_has(d)[0], "撤销后主题还在")
    return f"杀掉后恢复成了：{seen}"


@case("PR-92", mutates=True, platforms="harmony", needs="harmony:鸿蒙的备份页")
def pr92(d):
    d.backup_page()
    d.read_backup(HANDED_ROUND)
    before = d.restore_read()
    d.back_to_field()
    if not d._node("bar-more"):
        d._tap_node("bar-menu")
    d._tap_node("bar-more")
    d._await("more-clear_recent", "⋯ 的面板")
    d._tap_node("more-clear_recent")
    d._await("clear-Today", "清掉最近的三段时间", timeout=5)
    d._tap_node("clear-Today")
    d._await("clear-confirm", "清掉最近的确认", timeout=5)
    d._tap_node("clear-confirm")
    time.sleep(2)
    d.backup_page()
    after = d._backup_done("清掉后")
    check("没有可以撤销的恢复" not in before, f"恢复后：{before[:80]}")
    check("没有可以撤销的恢复" in after, f"键盘上清掉最近后：{after[:80]}")
    return "恢复后能撤销；键盘上清掉今天学到的，撤销没了"

def _hm_learn_address(d, name):
    """name@qq.com typed in the email field through the bar's first suffix, learned as the field is left"""
    d.restart("email")
    time.sleep(1)
    d.clear()
    d.type(name)
    time.sleep(0.6)
    d._tap_node("address-0")
    d.expect_field(f"{name}@qq.com", msg="点了后缀后框里是「{got}」")
    d.open_field("text")
    time.sleep(1)


def _hm_tap_last(d, text):
    """a dialog's button: the last node of text in the layout"""
    def last(node):
        found = None
        for n in node.get("children", []):
            found = last(n) or found
        a = node.get("attributes", {})
        return found or (a if a.get("text") == text and a.get("bounds") else None)
    end = time.time() + 5
    while not (node := last(d.hdc.layout())):
        if time.time() >= end:
            raise Blocked(f"鸿蒙的 App 上找不到「{text}」")
        time.sleep(0.4)
    d._click(*_middle(node["bounds"]))
    time.sleep(1)


def _hm_remembered(d):
    d.app_page("addresses")
    d._await("addresses-remember", "网址和邮箱页")
    time.sleep(1)
    return [t for t in _layout_texts(d.hdc.layout()) if t and "@qq.com" in t and not t.startswith("@")]


@case("PR-96", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的备份页")
def pr96(d):
    with tempfile.TemporaryDirectory() as tmp:
        local = os.path.join(tmp, "youmo-backup.zip")
        _hm_learn_address(d, "zhang")
        d.backup_page()
        d.make_backup(local)
        d.app_page("addresses")
        d._await("addresses-forget-all", "网址和邮箱页上的全部清空")
        d._tap_node("addresses-forget-all")
        _hm_tap_last(d, "删除")
        _hm_learn_address(d, "li")
        d.backup_page()
        d.read_backup(local)
        d.restore_read()
        # the book is merged as the next engine opens on the learning
        d.restart("text")
        time.sleep(2)
        restored = _hm_remembered(d)
        d._back_home()
        d.backup_page()
        d.undo_restore()
        d.restart("text")
        time.sleep(2)
        undone = _hm_remembered(d)
    check(any("zhang@qq.com" in t for t in restored) and any("li@qq.com" in t for t in restored), f"恢复后：{restored}")
    check(any("li@qq.com" in t for t in undone) and not any("zhang@qq.com" in t for t in undone), f"退回恢复前：{undone}")
    return f"恢复后 {restored}，退回后 {undone}"


def _hm_base_word(d, there, seconds=0):
    """whether the base's dictionary word is offered in a field opened anew, looked for till it is as there says or
    seconds are over: each field is where the keyboard reads the compiled file"""
    end = time.time() + seconds
    while True:
        d.back_to_field()
        d.clear()
        d.type("kemiaotangpu")
        got = d.cands()
        d.clear()
        if ("氪喵糖铺" in got) == there or time.time() >= end:
            return got
        d.hdc.sh("uitest uiInput keyEvent Back")


def _hm_import_base(d, local):
    """基础词库's 导入词库 with local picked, and merged in"""
    name = os.path.basename(local)
    d.hdc.send(local, f"{HARMONY_DOWNLOAD}/{name}")
    d._tap_node("base-import")
    d._choose(name)
    end = time.time() + 60
    while not _layout_text(layout := d.hdc.layout(), "并入基础词库"):
        if _layout_text(layout, "导入错误") or time.time() >= end:
            raise Blocked(f"没问要不要并入：{[t for t in _layout_texts(layout) if t][-6:]}")
        time.sleep(0.5)
    _hm_tap_last(d, "导入词库")
    d.hdc.sh(f"rm -f {HARMONY_DOWNLOAD}/{name}")


@case("PR-95", mutates=True, platforms="ios,harmony", needs="harmony:鸿蒙的备份页；iOS 由 BackupTests 的 testRestoredThenUndone")
def pr95(d):
    name = "base95"
    with tempfile.TemporaryDirectory() as tmp:
        d.step("并入词库")
        text, local = os.path.join(tmp, f"{name}.txt"), os.path.join(tmp, "base.youmobackup")
        with open(text, "w", encoding="utf-8") as f:
            f.write("氪喵糖铺 ke miao tang pu\n量子咖啡馆 liang zi ka fei guan\n量子文化村 liang zi wen hua cun\n")
        before = _hm_base_word(d, False)
        d._home()
        d.app_page("base-dictionaries")
        d._await("base-none", "空的基础词库页")
        _hm_import_base(d, text)
        d._await(f"base-dict-{name}", "并入的词库")
        merged = _hm_base_word(d, True, 20)
        d.step("备份后删掉")
        d.backup_page()
        d.make_backup(local)
        with zipfile.ZipFile(local) as z:
            dicts = [x for x in z.namelist() if "/dictionaries/" in x and not x.endswith("/")]
        d.app_page("base-dictionaries")
        d._tap_node(f"base-dict-{name}")
        _hm_tap_last(d, "删除")
        _hm_tap_last(d, "确定")
        d._await("base-none", "删掉后的空页")
        deleted = _hm_base_word(d, False, 20)
        d.step("恢复")
        d.backup_page()
        d.read_backup(local)
        d.restore_read()
        # 基础词库 not opened before: it compiles what it finds owed
        restored = _hm_base_word(d, True, 30)
        d._home()
        d.app_page("base-dictionaries")
        row = d._await(f"base-dict-{name}", "恢复的词库")["text"]
        d.step("撤销")
        d._back_home()
        d.backup_page()
        d.undo_restore()
        undone = _hm_base_word(d, False, 30)
    word = "氪喵糖铺"
    check(before and deleted and undone, f"没有候选：并入前 {before[:3]}，删掉后 {deleted[:3]}，撤销后 {undone[:3]}")
    check(word not in before and word in merged and word not in deleted, f"前提：{before[:3]}，并入后 {merged[:3]}，删掉后 {deleted[:3]}")
    check(dicts == [f"data/pinyin/dictionaries/{name}.txt.gz"], f"备份里的词库 {dicts}")
    check(word in restored, f"恢复后没开基础词库页，kemiaotangpu {restored[:4]}")
    check("已开启" in row and "3 个词" in row, f"基础词库页「{row}」")
    check(word not in undone, f"撤销后 kemiaotangpu {undone[:4]}")
    return f"恢复后 kemiaotangpu {restored[:2]}；基础词库页「{row}」；撤销后 {undone[:2]}"


case("PR-97", needs="manual:要 root 换上一个超过 16 MB 的自定义短语文件；备份完点名跳过项的提示没有脚本读")(lambda d: None)
case("PR-98", needs="manual:要一份 iOS 或鸿蒙做的、带同名「素雅」主题的备份；跳过由 youmo-backup 的 a_themes_directory_is_its_names_whatever_the_files_id 查")(lambda d: None)
case("PR-99", platforms="ios", needs="manual:iOS 连着恢复两次再备份，看剪贴板收藏；门在 XCTest 外")(lambda d: None)
case("PR-100", platforms="harmony", needs="manual:鸿蒙连着恢复两次再备份，看剪贴板收藏；门在 hypium 外")(lambda d: None)
case("PR-101", needs="manual:中断的恢复留下旧文件后导出成 zip；写失败、离开这一页由 BackupPageUatTest 的两条断言")(lambda d: None)
case("PR-102", platforms="harmony", needs="manual:鸿蒙用 hdc aa start 带参数打开 App，只到首页")(lambda d: None)
case("PR-103", platforms="ios,harmony", needs="manual:鸿蒙、iOS 恢复前把 clipboard/clips.json 写坏，看拒绝的提示，全部清空后再恢复")(lambda d: None)
case("PR-104", needs="manual:恢复 fixtures/upgrade/v0.7.2-portable 的备份后看五笔的两项、打 ftjb w；规则由 PortableRestoreTest 断言")(lambda d: None)
case("PR-105", platforms="harmony", needs="harmonyunit:RestoresHarness 的 aRestoreLetGoOfIsOver、aRestoreAtAnyOfItsStagesIsNot")(lambda d: None)
case("PR-145", platforms="harmony", needs="harmonyunit:RestoresHarness 的 aBackupWaitsForALearningRestoreNotDone")(lambda d: None)
case("PR-118", needs="manual:恢复、退回以后看学到的、导入的词还在；规则由 Rust 的测试断言")(lambda d: None)
case("PR-119", platforms="ios", needs="iosunit:FullAccessHarnessTests 的 testASensitiveFieldIsNotReadWithFullAccess、testASensitiveFieldIsNotReadWithoutFullAccess")(lambda d: None)
case("PR-154", platforms="ios", needs="release:iPhone 真机上备份、恢复、撤销、放弃（testBackup、testRestoreGivenUp、testDeviceRestore）；模拟器上系统的回话不一样，单测 BackupTests 照真机的回话断言")(lambda d: None)


@case("PR-140", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的备份页",
      covers="PR-10 PR-77 QU-16")
def pr140(d):
    words, bar = script("13-words"), script("05-toolbar")
    quick = lambda: words.hm_rows(d, "quick-")

    def entries():
        d.app_page("quick-phrases")
        time.sleep(1)
        d._scroll_to(table)
        off = (d._node(table) or {}).get("checked")
        d._scroll_to("quick-0", back=True)
        return quick(), off

    def per_page():
        d.app_page("custom-phrases")
        return words.hm_rows(d, "phrase-")
    d.app_page("custom-phrases")
    d._tap_node("phrases-add")
    d.fill("phrase-key", "dz")
    d.fill("phrase-value", "北京市海淀区")
    d._tap_node("phrase-ok")
    d.app_page("quick-phrases")
    for key, content in (("addr", "addr-1"), ("gh", "work-9")):
        d._tap_node("quick-add")
        d.fill("quick-key", key)
        d.fill("quick-content", content)
        d._tap_node("quick-ok")
    for _ in range(4):
        tables = sorted(uat._layout_nodes(d.hdc.layout(), "quick-table-"))
        if tables:
            break
        d.hdc.sh("uitest uiInput swipe 600 1800 600 900 1200")
        time.sleep(1)
    check(tables, "快速输入页上找不到自带的表")
    table = tables[0]
    d._scroll_to(table)
    d._tap_node(table)
    d.settings(keyboard_long_press_delay=450)
    d.back_to_field()
    # used last: first of the list
    d.bar("quick_input")
    c = d.cands(want="addr-1")
    d.pick(next(i for i, t in enumerate(c, 1) if "addr-1" in t))
    d.expect_field("addr-1")
    was, slow = (entries(), per_page()), bar._settings_value(d, "long-press")
    with tempfile.TemporaryDirectory() as tmp:
        p = os.path.join(tmp, "own.youmobackup")
        d._back_home()
        d.backup_page()
        d.make_backup(p)
        d._back_home()
        d.app_page("custom-phrases")
        d._tap_node("phrase-0")
        d._tap_node("phrase-delete")
        d.app_page("quick-phrases")
        d._tap_node("quick-0")
        d._tap_node("quick-delete")
        d._scroll_to(table)
        d._tap_node(table)
        d.app_page("custom-phrases")
        d._tap_node("phrases-add")
        d.fill("phrase-key", "yx")
        d.fill("phrase-value", "test@example.com")
        d._tap_node("phrase-ok")
        changed = entries(), per_page()
        d.settings(keyboard_long_press_delay=200)
        quick_press = bar._settings_value(d, "long-press")
        # 最近 has it once pasted: the case is not let read the pasteboard
        bar.harmony_clip(d, "公园")
        d.bar("clipboard")
        d._tap_node("clip-paste")
        d.expect_field("公园")
        d.clear()
        d._back_home()
        d.backup_page()
        asked = d.read_backup(p)
        d.restore_read()
    now, again = (entries(), per_page()), bar._settings_value(d, "long-press")
    d.back_to_field()
    d.type("dz")
    phrase, code = d.cands()[:1], d.preedit()
    d.clear()
    d.type("yx")
    gone = d.cands()
    d.clear()
    d.bar("clipboard")
    clip = (d._node("clip-0") or {}).get("text", "")
    d._tap_node("clip-back")
    check(was[0][0][0].startswith("addr") and len(was[0][0]) == 2 and was[0][1] == "false", f"备份前 {was}")
    check(changed != was, f"改了之后还是 {changed}")
    check("鸿蒙手机" in asked, f"确认框「{asked[:80]}」")
    check(now == was, f"恢复后 {now}，备份时 {was}")
    check(phrase == ["北京市海淀区"], f"恢复后打 dz，编码行是「{code}」，首选 {phrase}")
    check("长" in slow and "短" in quick_press, f"长按延迟：备份前「{slow}」，改后「{quick_press}」")
    check(again == slow, f"恢复后长按延迟是「{again}」，备份时「{slow}」")
    check("test@example.com" not in gone, f"备份之后加的短语 yx 还在：{gone[:4]}")
    check("公园" in clip, f"恢复后剪贴板最近第一条是「{clip}」，不是备份之后复制的「公园」")
    return f"短语、快速输入的条目和先后、关掉的表都回来：{now}"


@case("PR-141", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的输入习惯开关",
      covers="PR-17")
def pr141(d):
    words = script("13-words")
    s05 = script("05-toolbar")

    def cell():
        if not d._node("bar-more"):
            d._tap_node("bar-menu")
        d._tap_node("bar-more")
        return d._await("more-habits", "⋯ 的面板", 5).get("text", "")

    def recent():
        """whether the emoji panel has 最近"""
        d.bar("emoji")
        d._await("emoji-list", "表情面板", 5)
        texts = [t for t in uat._layout_texts(d.hdc.layout()) if t]
        used = texts[texts.index("最近使用") + 1:][:1] == ["😀"] if "最近使用" in texts else False
        d.shot("kb", "表情面板")
        d.press("back")
        d._keys = None
        return used
    d.app_page("custom-phrases")
    d._tap_node("phrases-add")
    d.fill("phrase-key", "dz")
    d.fill("phrase-value", "北京市海淀区")
    d._tap_node("phrase-ok")
    d.back_to_field()
    d.type("shi")
    c = d.cands()
    pinned = c[4]
    d.hold(5)
    d.menu_tap("固定首位")
    time.sleep(3.5)
    i = d.cands().index("是") + 1
    d.hold(i)
    d.menu_tap("屏蔽")
    d.menu_tap("确定屏蔽")
    time.sleep(3.5)
    d.clear()
    d.bar("emoji")
    d._await("emoji-list", "表情面板", 5)
    words.hm_text(d, "😀")
    d.press("back")
    d._keys = None
    d.clear()
    on = words.hm_first(d, "shi", 8), words.hm_first(d, "dz"), recent()
    was = cell()
    d._tap_node("more-habits")
    said = s05._said(d, "已不用我的输入习惯")
    d._tap_node("bar-more")
    off = words.hm_first(d, "shi", 8), words.hm_first(d, "dz"), recent()
    lit = cell()
    d._tap_node("bar-more")
    d.settings_page("words")
    d._scroll_to("settings-use-habits")
    switch = (d._node("settings-use-habits") or {}).get("checked")
    d.shot("full", "词库与短语：用我的输入习惯 关着")
    d._tap_node("settings-use-habits")
    d.back_to_field()
    back = cell()
    d._tap_node("bar-more")
    again = words.hm_first(d, "shi", 8), words.hm_first(d, "dz"), recent()
    check(on[0][0] == pinned and "是" not in on[0] and on[1] == ["北京市海淀区"] and on[2], f"关之前 {on}")
    check("在 ⋯ 里恢复" in said, f"提示「{said}」")
    check(off[0][0] != pinned and "是" not in off[0], f"不用习惯时 shi 是 {off[0]}（固定的 {pinned}）")
    check(off[1] != ["北京市海淀区"] and not off[2], f"不用习惯时 dz 是 {off[1]}，表情的最近 {off[2]}")
    check("不用我的输入习惯" in was and "恢复我的输入习惯" in lit, f"⋯ 里那一格：{was} → {lit}")
    check(switch == "false" and "不用我的输入习惯" in back, f"页上的开关是 {switch}，打开后 ⋯ 里是「{back}」")
    check(again == on, f"恢复后 {again}，之前 {on}")
    return f"shi {on[0][0]} → {off[0][0]} → {again[0][0]}，一直没有「是」；dz {on[1]} → {off[1]}"


@case("PR-142", base="B0", platforms="harmony", needs="harmony:鸿蒙装好的包",
      covers="PR-01")
def pr142(d):
    got = set(re.findall(r"ohos\.permission\.[A-Z_]+", d.hdc.sh(f"bm dump -n {uat.HARMONY_BUNDLE}")))
    check("ohos.permission.VIBRATE" in got, f"没读到这个包的权限：{got}")
    allowed = {"ohos.permission.VIBRATE", "ohos.permission.READ_PASTEBOARD", "ohos.permission.MICROPHONE"}
    check(got <= allowed, f"多要了权限：{sorted(got - allowed)}")
    return f"要的权限 {sorted(p.rsplit('.', 1)[-1] for p in got)}"


case("PR-149", platforms="harmony", needs="harmonyunit:鸿蒙 harness 的 TypingHarness 的 keysTypedBeforeTheFieldTellsItsCursorAreKept、keysTypedAsTheEngineIsLetGoAreKeptInOrder、theFirstKeyBeforeAFieldTellsItsSelectionIsKeptWithTheCodeInTheField")(lambda d: None)
