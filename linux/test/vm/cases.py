#!/usr/bin/env python3
"""The machine of vm.sh used as a person would: keys and pictures by its screen, from outside of its desktops, and what
came of it looked up by ssh. Pictures and said.txt into <results>; a line with WRONG is what failed, and ends it with 1.
  cases.py <results> [first] [<session>…]    of SESSIONS; first: the packages put in as docs/linux.md says, whose row is $ROW
  without, after gnomex11: that once with none of the variables the docs name
  a case's name: that one alone. By its name alone too: ibus, before first, on GNOME: youmo-ime-ibus put in, typed with, changed
  for a later one and taken out; removed, the last: youmo-ime-fcitx5 taken out
Pillow is needed. all.sh has what comes before."""
import json
import os
import re
import shlex
import subprocess
import sys
import time

from PIL import ImageChops

from vnc import STATE, Screen

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = sys.argv[1]
PAPER = {"light": (0xF6, 0xF7, 0xF9), "dark": (0x15, 0x17, 0x1A)}
# as many Tabs as there are pages at the left, and one; what turns the input method on comes after two downloads
TO_THE_PACK, TO_ENABLE = 11, 14
PACK = "/home/test/Downloads/text.youmopack"
GSETTINGS = "gsettings set org.gnome.desktop.interface color-scheme prefer-{}"
GNOME_ENDS = "gnome-session-quit --logout --no-prompt"
# each system has it by a name of its own
# systemd-run takes what begins with a dollar for a variable
PLASMA_ENDS = ("by=$(ls /usr/bin/qdbus6 /usr/bin/qdbus-qt6 /usr/lib/qt6/bin/qdbus /usr/bin/qdbus 2>/dev/null | head -1); "
               "$by org.kde.Shutdown /Shutdown logout")
# the program that is there once it is up, whether it is on X11, how it is left, and its terminal
SESSIONS = {
    "gnome": ("gnome-shell", False, GNOME_ENDS, "gnome"),
    "gnomex11": ("gnome-shell", True, GNOME_ENDS, "gnome"),
    "plasma": ("plasmashell", False, PLASMA_ENDS, "konsole"),
    "plasmax11": ("plasmashell", True, PLASMA_ENDS, "konsole"),
    "cinnamon": ("cinnamon", True, "cinnamon-session-quit --logout --no-prompt", "gnome"),
    "xfce": ("xfce4-panel", True, "xfce4-session-logout --logout", "xfce"),
    "sway": ("waybar", False, "swaymsg exit", "foot"),
    "hyprland": ("waybar", False, "hyprctl dispatch 'hl.dsp.exit()'", "foot"),
    "deepin": ("dde-shell", True, "dbus-send --session --dest=org.deepin.dde.SessionManager1 "
               "/org/deepin/dde/SessionManager1 org.deepin.dde.SessionManager1.RequestLogout", "deepin"),
    "ukui": ("ukui-panel", True, "ukui-session-tools --logout", "mate"),
}
TERMINALS = {"gnome": (("ptyxis", "--standalone", "--"), ("gnome-terminal", "--wait", "--")), "konsole": (("konsole", "-e"),),
             "xfce": (("xfce4-terminal", "--disable-server", "-x"),), "foot": (("foot",),),
             "deepin": (("deepin-terminal", "-e"),), "mate": (("mate-terminal", "--disable-factory", "-x"),)}
# what docs/linux.md has done after the packages are in, in the terminal, by its row; and how each asks
AFTER = {"Debian": ["im-config -n fcitx5"], "Fedora": ["sudo dnf install fcitx5-autostart"]}
wrong = []


def look(what, is_so, *said):
    line = " ".join([f"{what}:", "ok" if is_so else "WRONG", *map(str, said)])
    print(line, flush=True)
    with open(f"{OUT}/said.txt", "a") as out:
        out.write(line + "\n")
    wrong.extend([] if is_so else [what])


def until(what, seconds=15, each=0.4):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if got := what():
            return got
        time.sleep(each)
    return None


def guest(command, given=None, seconds=120):
    done = subprocess.run(["ssh", "-F", f"{STATE}/conf", "guest", command], input=given or "", capture_output=True,
                          text=True, timeout=seconds)
    if done.returncode:
        raise RuntimeError(f"{command[:120]}: {done.returncode} {(done.stdout + done.stderr)[-500:]}")
    return done.stdout.strip()


def desk(command):
    """As a program of the desktop's session, which knows what desktop it is and its display."""
    return guest(shlex.join(["systemd-run", "--user", "--quiet", "--collect", "--wait", "--pipe", "sh", "-c", command]))


def inside(*words):
    return json.loads(desk(shlex.join(["python3", "/home/test/work/inside.py", *words])))


def perhaps(command):
    """What it says, or nothing where it cannot be asked now, as while the user is put out."""
    try:
        return guest(command, seconds=20)
    except (RuntimeError, subprocess.TimeoutExpired):
        return ""


def root(*words):
    """guest.sh's."""
    return guest(f"sudo bash work/guest.sh {shlex.join(words)}", seconds=600)


def start(name, *command):
    """In the desktop's session, with what it has told systemd."""
    stop(name)
    guest(shlex.join(["systemd-run", "--user", "--quiet", "--collect", f"--unit=test-{name}", *command]))


def stop(name):
    guest(f"systemctl --user stop test-{name} 2>/dev/null; true")


def parts(before, after, near_x=3, near_y=3, cell=4):
    """The boxes of what is another on the second picture, the largest first; what is within so many cells is one."""
    small = ImageChops.difference(before, after).convert("L").point(lambda v: 255 if v > 24 else 0).reduce(cell)
    pixels, (w, h) = small.load(), small.size
    there = {(x, y) for x in range(w) for y in range(h) if pixels[x, y] > 8}
    found = []
    while there:
        todo, box = [there.pop()], []
        while todo:
            x, y = todo.pop()
            box.append((x, y))
            near = {(x + i, y + j) for i in range(-near_x, near_x + 1) for j in range(-near_y, near_y + 1)} & there
            there -= near
            todo += near
        xs, ys = [x for x, _ in box], [y for _, y in box]
        found.append((min(xs) * cell, min(ys) * cell, (max(xs) + 1) * cell, (max(ys) + 1) * cell))
    return sorted(found, key=lambda b: (b[0] - b[2]) * (b[3] - b[1]))


def apart(a, b):
    return max(a[0] - b[2], b[0] - a[2], a[1] - b[3], b[1] - a[3], 0)


class Session:
    def __init__(self, kind):
        self.kind, self.scale, self.gnome = kind, 1, kind.startswith("gnome")
        self.icon = None
        self.program, self.x11, self.leave, self.terminal = SESSIONS[kind]
        self.anew()

    def anew(self):
        """In with nothing left of who was in before; that ends this one's ssh as well."""
        guest("sudo install -m 755 work/guest.sh /usr/local/bin/youmo-guest")
        perhaps(f"sudo systemd-run --quiet --collect --unit=youmo-session /usr/local/bin/youmo-guest session {self.kind}")
        time.sleep(3)
        until(lambda: perhaps("systemctl is-active youmo-session || true") in ("inactive", "failed"), 120, 2)
        self.begun()

    def begun(self):
        if not until(self.there, 40, 2) and "greeter" in guest("loginctl --no-legend"):
            # openSUSE's lets nobody in by itself
            screen.secret()
            screen.press("Return")
        if not until(self.there, 120, 2):
            screen.shot(f"{self.kind}-never-up")
            raise RuntimeError(f"{self.kind} is not up: {perhaps('sudo journalctl -u youmo-session -n 5 -o cat')}")
        screen.told_secret = False
        wanted = "x11" if self.x11 else "wayland"
        is_ = guest("loginctl show-user test -p Display --value | xargs loginctl show-session -p Type --value")
        if is_ != wanted:
            raise RuntimeError(f"{self.kind} is on {is_}")
        time.sleep(12)
        if self.gnome:
            # it begins with all windows small and side by side, where a key is a search
            shell = "gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.freedesktop.DBus.Properties."
            desk(f"{shell}Set org.gnome.Shell OverviewActive '<false>'")
            time.sleep(1)
            if "true" in desk(f"{shell}Get org.gnome.Shell OverviewActive"):
                raise RuntimeError("the overview stays")
        screen.shot(f"{self.kind}-begun")
        if self.kind == "gnomex11":
            # fcitx5 asks for it before GNOME's part of it may start, and all that need it wait a minute and a half
            until(lambda: perhaps("systemctl --user start xdg-desktop-portal; systemctl --user is-active xdg-desktop-portal") == "active", 150, 3)

    def there(self):
        return perhaps(f"pgrep -u test {self.program} || true")

    def again(self):
        """Out and in, by the desktop's own word and the password."""
        desk(f"{self.leave} || true")
        out = until(lambda: not self.there(), 60, 2)
        time.sleep(8)
        screen.shot(f"{self.kind}-out")
        look(f"{self.kind}: logged out", out)
        if self.gnome:
            screen.press("Return")
            time.sleep(2)
        screen.secret()
        screen.press("Return")
        self.begun()

    def restarted(self):
        """The machine shut down and begun, and the user in by the login that needs no password."""
        boot = "cat /proc/sys/kernel/random/boot_id"
        was = guest(boot)
        perhaps("sudo systemctl reboot")
        look(f"{self.kind}: restarted", until(lambda: perhaps(boot) not in ("", was), 240, 3))
        self.begun()

    def to_scale(self, scale):
        if self.gnome or self.kind == "cinnamon":
            inside("scale", str(scale), self.kind)
        elif self.kind == "plasma":
            desk(f"kscreen-doctor output.1.scale.{scale}")
        elif self.kind == "sway":
            desk(f"swaymsg 'output * scale {scale}'")
        elif self.kind == "hyprland":
            desk(f"""hyprctl eval 'hl.monitor({{ output = "", mode = "preferred", position = "auto", scale = {scale} }})'""")
        elif self.kind == "xfce":
            desk(f"xfconf-query -c xsettings -p /Gdk/WindowScalingFactor -n -t int -s {scale}")
        elif self.kind == "plasmax11":
            # read as the session begins
            guest(f"kwriteconfig6 --file kcmfonts --group General --key forceFontDPI {96 * scale}")
            self.again()
        else:
            look(f"{self.kind}: {scale * 100}%", scale == 1, "no way to it is known here: by hand")
        self.scale = scale
        time.sleep(4)

    def dark(self, is_so):
        word = "dark" if is_so else "light"
        if self.kind.startswith("plasma"):
            desk(f"plasma-apply-colorscheme Breeze{word.capitalize()}")
        else:
            desk(GSETTINGS.format(word))
        if self.kind == "cinnamon":
            desk(f"gsettings set org.x.apps.portal color-scheme prefer-{word}")
        time.sleep(3)
        # on sway a window that nothing happens to stays as it was
        screen.press("Shift", "Shift")
        time.sleep(1)


def terminal(session, *command):
    """The desktop's own."""
    name, *before, how = next(t for t in TERMINALS[session.terminal] if guest(f"command -v {t[0]} || true")) \
        if session.terminal != "foot" else ("foot", "--")
    start("terminal", name, *before, *([how, *command] if command else []))


def on():
    """Ours chosen, where it may be the plain keyboard."""
    if guest("fcitx5-remote -n") != "youmo":
        screen.press("Ctrl+space")
        time.sleep(0.5)
    return guest("fcitx5-remote -n") == "youmo"


def said(window):
    return guest(f"cat /tmp/said-{window}")


def focused():
    # asked, it would start, and end IBus
    if guest("pgrep -x fcitx5 || { pgrep -x ibus-daemon >/dev/null || command -v fcitx5; } || true"):
        return inside("focused")
    # IBus tells nobody
    time.sleep(3)
    return True


def opened(window, *more):
    """One of windows.py's in front, with the cursor in it."""
    guest(f"rm -f /tmp/said-{window}")
    start("window", "python3", "/home/test/work/windows.py", window, *more)
    if window == "web":
        # Ubuntu's own may not speak with fcitx5; docs/linux.md has the ways round it
        snap = desk("! snap list firefox >/dev/null 2>&1 || echo $XDG_SESSION_TYPE")
        way = {"x11": ["GTK_IM_MODULE=xim"], "wayland": ["-u", "GTK_IM_MODULE"]}.get(snap, [])
        # ended as it is here, it would ask whether to begin with less
        start("firefox", "env", *way, "MOZ_DISABLE_AUTO_SAFE_MODE=1", "firefox", "--new-window", "http://127.0.0.1:8123/")
    until(focused, 60 if window == "web" else 20, 1)
    time.sleep(8 if window == "web" else 2)


def placed(session, name):
    """nihao typed and taken: the candidates were at where the text then is, and whole."""
    # but for the bar at the top, whose clock goes on; on X11 candidates may lie over the one below
    bar, (width, height) = 40 * session.scale, screen.size
    top = bar if session.gnome or session.kind == "xfce" else 0
    left = (0, top, width, height if session.gnome or session.x11 else height - bar - 8)
    # GNOME's candidates are white on white: a word's gap to the next is wider than theirs to the text
    near = 6 * session.scale, 2 * session.scale - 1
    before = screen.shot().crop(left)
    screen.type("nihao")
    time.sleep(1.5)
    shown = parts(before, screen.shot(f"{session.kind}-{session.scale * 100}-{name}").crop(left), *near)
    screen.press("space")
    time.sleep(1)
    # not a bar to scroll by, which goes meanwhile
    text = [b for b in parts(before, screen.shot().crop(left)) if b[3] - b[1] < 64 * session.scale]
    window, text = shown[0] if shown else (0, 0, 0, 0), text[0] if text else None
    off = apart(window, text) if text else None
    is_so = text and off <= 48 * session.scale and window[2] - window[0] > 100 * session.scale \
        and (window[0] > 0 or text[0] == 0) and window[2] < width and (window[3] < left[3] - left[1] or text[3] == window[3])
    look(f"{session.kind} {session.scale * 100}% {name}: the candidates' place", is_so, window, "text", text)


def typed(session):
    for scale in 1, 2:
        session.to_scale(scale)
        for window in "gtk3", "gtk4", "qt6", "web":
            opened(window)
            look(f"{session.kind} {scale * 100}% {window}: ours is on", on())
            placed(session, window)
            look(f"{session.kind} {scale * 100}% {window}: typed", said(window) == "你好", said(window))
            stop("firefox")
        opened("gtk4", "low")
        on()
        placed(session, "low")
        stop("window")
        guest("rm -f /tmp/said-terminal")
        terminal(session, "sh", "-c", "cat >/tmp/said-terminal")
        until(lambda: inside("focused"), 20)
        time.sleep(3)
        on()
        placed(session, "terminal")
        screen.press("Return", "Ctrl+d")
        time.sleep(1)
        look(f"{session.kind} {scale * 100}% terminal: typed", said("terminal") == "你好", said("terminal"))
        stop("terminal")
    session.to_scale(1)


def switched(session):
    opened("gtk4")
    on()
    screen.type("nihao ")
    screen.press("Shift")
    screen.type("ni ")
    screen.press("Shift")
    screen.type("nihao ")
    time.sleep(1)
    look(f"{session.kind}: Shift to English and back", said("gtk4") == "你好ni 你好", said("gtk4"))
    screen.press("Ctrl+space")
    screen.type("ni ")
    screen.press("Ctrl+space")
    screen.type("nihao ")
    time.sleep(1)
    look(f"{session.kind}: Ctrl+Space off and on", said("gtk4") == "你好ni 你好ni 你好", said("gtk4"))
    stop("window")


def copied(session):
    """What the engine copies, pasted elsewhere."""
    opened("gtk4")
    keys = "".join(f"{ord(c)} 0 {code} {up} 0 {i * 2 + up}\n"
                   for i, (c, code) in enumerate(zip("nihao", (57, 31, 43, 38, 32))) for up in (0, 1))
    answer = guest("/tests/direct $XDG_RUNTIME_DIR/youmo ~/.local/share/youmo", keys + "copy\n").splitlines()[-1]
    screen.press("Ctrl+v")
    time.sleep(1.5)
    look(f"{session.kind}: what the engine copied is pasted", "nihao" in said("gtk4"), answer, repr(said("gtk4")[:80]))
    stop("window")


def settings_pid():
    return guest("pgrep -x youmo-settings || true").split()


def picked(session, line):
    """A line of the menu under fcitx5's icon, with ours on in the program in front. On GNOME that is Kimpanel's own,
    which only a pointer can open."""
    if not session.gnome:
        return inside("tray", ("加词…", "设置…")[line])
    if not session.icon:
        # what turns with Shift, at the right of the bar
        right = (screen.size[0] // 2, 0, screen.size[0], 32)
        before = screen.shot().crop(right)
        screen.press("Shift")
        time.sleep(1.5)
        box = parts(before, screen.shot().crop(right))[0]
        screen.press("Shift")
        time.sleep(1)
        session.icon = right[0] + (box[0] + box[2]) // 2, 16
    before = screen.shot()
    screen.click(*session.icon)
    time.sleep(1.5)
    after = screen.shot(f"{session.kind}-menu")
    # its top alone: a window under it may turn grey meanwhile
    x = session.icon[0]
    column = x, 34, x + 1, screen.size[1]
    top = 34 + ImageChops.difference(before.crop(column), after.crop(column)).getbbox()[1]
    # of ten lines ours are the seventh and the eighth
    screen.click(x, top + 28 + 41 * (6 + line))
    return True


def settings(session, page=None):
    """Its window, opened under the icon in the tray, or at a page."""
    guest("pkill -x youmo-settings; true")
    # its window fades
    time.sleep(1.5)
    if page:
        start("settings", "youmo-settings", page)
    else:
        # ours are its lines where ours is on, and fcitx5 takes none with no field there
        opened("gtk4")
        on()
        look(f"{session.kind}: the menu's 设置…", picked(session, 1))
    if not until(settings_pid, 20):
        look(f"{session.kind}: the settings open", False)
    time.sleep(5)
    if not page:
        stop("window")
        time.sleep(1)


def to_a_field():
    """The next place to type in there, by Tab."""
    for _ in range(24):
        if inside("focused"):
            time.sleep(1.3)
            return bool(inside("focused"))
        screen.press("Tab")
        time.sleep(0.2)
    return False


def in_the_field():
    """What the settings' field has: copied there and pasted in a window."""
    screen.press("Ctrl+a", "Ctrl+c")
    time.sleep(1.5)
    screen.shot("in-the-field")
    opened("gtk4")
    screen.press("Ctrl+v")
    time.sleep(1)
    got = said("gtk4")
    stop("window")
    time.sleep(1)
    return got


def given(session):
    """What 加词 has with it: what was just typed in the program that is in front, and no other's."""
    figures = iter("789")

    def asked(what, how, *may):
        how()
        there = until(settings_pid, 20)
        until(lambda: any("youmo-settings" in ic for ic in inside("focused")), 10)
        time.sleep(3)
        # with a figure before it, as of nothing nothing is copied, and another each time, as what was copied before may
        # still be there; the cursor is at its front
        figure = next(figures)
        screen.type(figure)
        got = in_the_field()
        guest("pkill -x youmo-settings; true")
        look(f"{session.kind}: 加词 {what}", there and got in [figure + m for m in may], repr(got))

    def menu():
        picked(session, 0)

    def typed_in(window):
        opened(window)
        on()
        screen.type("nihao ")
        time.sleep(1)

    settings(session)
    guest("pkill -x youmo-settings; true")
    time.sleep(1.5)
    # the desktop that names no program may bring nothing
    typed_in("gtk4")
    asked("by the menu, in the same program", menu, "你好", *[""] * session.gnome)
    typed_in("gtk4")
    asked("by its keys", lambda: screen.press("Ctrl+Alt+Shift+a"), "你好")
    typed_in("gtk4")
    terminal(session)
    time.sleep(5)
    look(f"{session.kind}: 加词, another program is in front", on(), inside("focused"))
    asked("by the menu, in another program", menu, "")
    stop("terminal")
    stop("window")


def survives(session, how, ends):
    # fcitx5 takes no line of its menu while the field that was typed in last is gone with its program
    guest("pkill -x youmo-settings; true")
    # an engine that was not there for a minute counts as one that fell, and the third is the last
    opened("gtk4")
    on()
    screen.type("ni ")
    time.sleep(62)
    stop("window")
    settings(session)
    look(f"{session.kind}, {how}: a field of the settings", to_a_field())
    on()
    screen.type("nihao ")
    time.sleep(1)
    window, engine = settings_pid(), guest("pgrep -x youmo-engine")
    ends()
    # of two versions with the same engine openSUSE's rpm leaves the file alone, and it has no reason to go
    gone = guest(f"sudo readlink /proc/{engine}/exe || true").endswith("/youmo-engine") and how == "upgraded" \
        or until(lambda: engine not in guest("pgrep -x youmo-engine || true").split(), 40)
    time.sleep(2)
    screen.shot(f"{session.kind}-{how}-after")
    stays = window and settings_pid() == window
    look(f"{session.kind}, {how}: the engine went and the window stays", gone and stays, window)
    screen.type("nihao ")
    time.sleep(2)
    screen.type("nihao ")
    time.sleep(1)
    now = guest("pgrep -x youmo-engine || true")
    screen.shot(f"{session.kind}-{how}-typed")
    got = in_the_field()
    # the first word may go while the engine starts; the text from before may not, nor the next word
    goes_on = now and got.startswith("你好") and got.endswith("你好") and got != "你好"
    look(f"{session.kind}, {how}: the text is kept and typing goes on", goes_on, repr(got))


def put(version, framework="fcitx5"):
    root("put", f"/home/test/work/packages/{version}", framework)


def ours(session):
    """The settings' window under this desktop."""
    def shishi():
        before = inside("learned")
        for _ in range(2):
            screen.type("shishi3")
        time.sleep(3)
        after = inside("learned")
        return sorted(n for n in before.keys() | after.keys() if before.get(n) != after.get(n))

    # the same keys where they are to be
    opened("gtk4")
    on()
    look(f"{session.kind}: what is typed elsewhere is learned", shishi(), repr(said("gtk4")))
    stop("window")
    settings(session)
    screen.shot(f"{session.kind}-settings")
    look(f"{session.kind}: a field of the settings", to_a_field())
    is_on, changed = on(), shishi()
    got = in_the_field()
    look(f"{session.kind}: typed in the settings", is_on and re.search("[一-鿿]", got), repr(got))
    look(f"{session.kind}: nothing typed in the settings is learned", not changed, changed)
    for name, other in ("dark", "light"), ("light", "dark"):
        session.dark(name == "dark")
        shot = screen.shot(f"{session.kind}-settings-{name}")
        many = {of: sum(n for n, c in shot.getcolors(1 << 24) if c == PAPER[of]) for of in PAPER}
        look(f"{session.kind}: {name} with the desktop", many[name] > 40000 > many[other], many)

    guest("printf 'dh 12345\\n' >~/some.mb")
    settings(session, "quick")
    to_a_field()
    screen.press("Tab", "Tab", "space")
    chosen(session, "/home/test/some.mb", "import")
    # what it would do is asked, with 导入 to begin with
    screen.press("Return")
    time.sleep(1.5)
    rows = [r["content"] for r in inside("ask", '{"do": "quick"}').get("rows", [])]
    look(f"{session.kind}: a file picked is taken in", "12345" in rows, rows[:5])
    guest("pkill -x youmo-settings; true")


def chosen(session, path, name):
    """A path given to the desktop's own dialog."""
    time.sleep(4)
    guest("fcitx5-remote -c")
    if session.gnome:
        screen.press("Ctrl+l")
        time.sleep(0.5)
    screen.type(path)
    time.sleep(1)
    screen.shot(f"{session.kind}-{name}-dialog")
    screen.press("Return")
    time.sleep(2)


def told():
    return [t["is"] for t in inside("ask", '{"do": "system"}')["troubles"]]


def told_by_docs(chapter):
    """The commands docs/linux.md has for this system under that heading."""
    page = open(f"{HERE}/../../../docs/linux.md").read()
    row = re.search(rf"^\| {os.environ['ROW']}[^|]*\|(.*)$", page[page.index(chapter):], re.M)[1]
    return re.findall(r"`(sudo [^`]+)`", row), page


def put_in(session, case, commands, there):
    """Those commands typed in the terminal; `there`: a file that is in then."""
    family = os.environ["ROW"]
    terminal(session)
    # slow the first time, and what is typed too early is lost
    time.sleep(12)
    screen.type("\ncd ~/Downloads\n")
    for command in commands:
        screen.type(command + "\n")
        if command.startswith("sudo"):
            # what it would put in is asked; Arch's asks of a group first
            time.sleep(60)
            screen.type("\n" if family == "Arch" else "y\n")
            time.sleep(8)
            screen.type("\n" if family == "Arch" else "")
            until(lambda: not guest("pgrep -x 'apt|dnf|dnf5|zypper|pacman' || true"), 900, 3)
        time.sleep(4)
    done = guest(f"command -v youmo-settings && ls {there} || true")
    screen.shot(f"{case}-commands")
    look(f"{case}: put in by the commands of the docs", len(done.split()) == 2, *commands)
    # GNOME's older one is not the program that was started
    screen.type("exit\n")
    stop("terminal")


def first(session):
    """docs/linux.md from its top, in the terminal and then in the settings, as one who has neither fcitx5 nor us."""
    guest("! command -v youmo-settings")
    commands, page = told_by_docs("### 用 fcitx5")
    commands += AFTER.get(os.environ["ROW"], [])
    if session.gnome and guest('. /etc/os-release; echo "$ID $VERSION_ID"') == "ubuntu 26.04":
        commands.append(re.search(r"`(mkdir [^`]*/autostart/)`", page)[1])
    put_in(session, "first", commands, "/usr/share/fcitx5/addon/youmo.conf")
    if session.gnome:
        site = "https://extensions.gnome.org"
        shell = re.search(r"\d+", guest("gnome-shell --version"))[0]
        about = json.loads(guest(f"curl -sSf '{site}/extension-info/?uuid=kimpanel@kde.org&shell_version={shell}'"))
        guest(f"curl -sSfL -o /tmp/kimpanel.zip '{site}{about['download_url']}' && "
              "gnome-extensions install --force /tmp/kimpanel.zip")
    session.again()
    if session.gnome:
        guest("gnome-extensions enable kimpanel@kde.org")
        # the icons' place, which Ubuntu has on by itself
        guest("gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com 2>/dev/null || true")
        time.sleep(3)
    if session.kind == "plasma":
        by_kwin(session)
    if session.gnome:
        # on X11 the shell puts in front only what the user began
        screen.press("Super")
        time.sleep(3)
        screen.type("youmo")
        time.sleep(3)
        screen.press("Return")
    else:
        # the launcher is gone at once, and all of its unit would go with it
        guest("systemd-run --user --quiet --collect -p KillMode=process gtk-launch youmo-settings")
    until(settings_pid, 20)
    time.sleep(6)
    screen.shot("first-page")
    page = told()
    look("first: only not on yet", page == ["off"], page)
    screen.press(*["Tab"] * TO_ENABLE, "space")
    time.sleep(3)
    screen.shot("first-enabled")
    look("first: turned on by its button", told() == [], told())
    guest("pkill -x youmo-settings; true")
    start("settings", "youmo-settings")
    until(settings_pid, 20)
    time.sleep(6)
    screen.press(*["Tab"] * TO_THE_PACK, "space")
    chosen(session, PACK, "pack")
    there = until(lambda: guest("ls ~/.local/share/youmo/packs/current 2>/dev/null || true"), 240, 2)
    time.sleep(8)
    screen.shot("first-pack")
    look("first: the text pack taken in", there)
    guest("pkill -x youmo-settings; true")
    opened("gtk4")
    screen.press("Ctrl+space")
    screen.type("nihao ")
    time.sleep(1.5)
    look("first: Ctrl+Space, nihao", said("gtk4") == "你好", repr(said("gtk4")))
    stop("window")


def on_by_ibus():
    for _ in range(2):
        if desk("ibus engine || true") != "youmo":
            screen.press("Super+space")
            time.sleep(2)


def into_a_password(session, by="fcitx5"):
    """From a field into a password's, in the middle of a word and after one was taken: what was typed there alone goes in,
    and nothing of it is kept. That an engine's late answer stays out is linux/test/ibus.py's: here it has long come."""
    if not perhaps("pgrep -x " + {"fcitx5": "fcitx5", "IBus": "ibus-daemon"}[by]):
        look(f"{session.kind}: {by} runs", False)
        return
    # from 5.1.22 on fcitx5 has on GNOME Wayland a context for each program behind the shell's, which is what this has to hold in
    version = [int(n) for n in re.findall(r"\d+", guest("fcitx5 --version"))[:3]] if by == "fcitx5" else [0]
    own_context = session.kind == "gnome" and version >= [5, 1, 22]
    # what the click leaves of a word begun; under fcitx5 GTK 4 on Wayland drops it
    begun = {"fcitx5": ("", "nihao", "ni hao"), "IBus": ("ni hao",)}[by]
    for window in "gtk3", "gtk4", "qt6":
        for before, shown, stays in ("nihao", "", begun), ("nihao ", "你好", ("你好",)):
            opened(window, "secret")
            on() if by == "fcitx5" else on_by_ibus()
            old = inside("learned")
            screen.type(before)
            time.sleep(1.5)
            if own_context:
                in_front = str(focused())
                # GTK may have fcitx5's own module; Qt without it goes through the shell
                look(f"{session.kind}, {window}: fcitx5 has the program itself, not the shell", "program:gnome-shell" not in in_front
                     and ("frontend:ibus" in in_front or window != "qt6" and "frontend:dbus" in in_front), in_front)
            above = said(window).partition("|")[0]
            width, height = screen.size
            screen.click(width // 2, height * 3 // 4)
            # what the word itself still has to write
            time.sleep(4)
            left, _, first = said(window).partition("|")
            was = inside("learned")
            screen.type("shishi3")
            time.sleep(4)
            what = f"{session.kind}, {by}, {window}, a password after {before!r}"
            screen.shot(f"{session.kind}-{by.lower()}-{window}-password-{len(before)}")
            look(f"{what}: it alone is in", above == shown and left in stays and not first and said(window) == f"{left}|shishi3",
                 repr(above), repr(left), repr(said(window)))
            if stays == ("你好",):
                look(f"{what}: the word before it was learned", was != old)
            look(f"{what}: not learned", was and inside("learned") == was, len(was))
            screen.click(width // 2, height // 4)
            time.sleep(1)
            screen.press("End")
            screen.type("nihao ")
            time.sleep(1.5)
            look(f"{what}: Chinese again in the field above", said(window) == f"{left}你好|shishi3", repr(said(window)))
            stop("window")
    opened("qt6", "private")
    on() if by == "fcitx5" else on_by_ibus()
    time.sleep(4)
    was = inside("learned")
    if own_context:
        in_front = str(focused())
        look(f"{session.kind}, qt6, a private field: fcitx5 has the program itself, not the shell",
             "program:gnome-shell" not in in_front and "frontend:ibus" in in_front, in_front)
    screen.type("shishi3")
    time.sleep(4)
    got = said("qt6")
    look(f"{session.kind}, {by}, qt6, a private field: Chinese and not learned", len(got) == 2 and not got.isascii() and
         was and inside("learned") == was, repr(got))
    stop("window")
    for what, first in ("", ""), (" at a hidden prompt", "stty -echo; "):
        guest("rm -f /tmp/said-terminal")
        terminal(session, "sh", "-c", first + "read -r a; echo $a >/tmp/said-terminal; sleep 60")
        time.sleep(8)
        on() if by == "fcitx5" else on_by_ibus()
        was = inside("learned")
        screen.type("shishi3,")
        time.sleep(1)
        screen.press("Return")
        time.sleep(4)
        got = said("terminal")
        look(f"{session.kind}, {by}, the desktop's terminal{what}: Chinese, a shell's comma, not learned",
             len(got) == 3 and got[-1] == "," and not got[:2].isascii() and was and inside("learned") == was,
             repr(got), focused())
        stop("terminal")


def by_ibus(session, when):
    """A word in three toolkits, by the system's own way to the next input method."""
    for window in "gtk3", "gtk4", "qt6":
        opened(window)
        on_by_ibus()
        screen.type("nihao ")
        time.sleep(1.5)
        screen.shot(f"ibus-{when}-{window}")
        look(f"{session.kind}, IBus, {when}, {window}: typed", said(window) == "你好", repr(said(window)))
        stop("window")


def running():
    """Ours that run, the program of each by its number."""
    # it knows fifteen letters of a name; what a program is, the engine tells root alone
    lines = guest("for p in $(pgrep -u $(id -u) -x 'youmo-engine|ibus-engine-you'); do echo $p $(sudo readlink /proc/$p/exe); done")
    return {number: program for number, _, program in (line.partition(" ") for line in lines.splitlines())}


def ibus(session):
    """The same of youmo-ime-ibus, where there is no fcitx5 yet. Its place in GNOME's list is given it by gsettings: the system's
    own window for that is another's."""
    guest("! command -v youmo-settings && ! command -v fcitx5")
    sources = "gsettings {} org.gnome.desktop.input-sources sources"
    before = desk(sources.format("get"))
    try:
        put_in(session, "ibus", told_by_docs("### 用 IBus")[0], "/usr/share/ibus/component/youmo.xml")
        session.again()
        page = told()
        look("ibus: only not on yet", page == ["off"], page)
        desk(sources.format("set") + """ "[('xkb', 'us'), ('ibus', 'youmo')]\"""")
        answer = inside("pack", PACK)
        look("ibus: the text pack taken in", "error" not in answer, answer)
        time.sleep(3)
        look("ibus: nothing is wrong once it is on", told() == [], told())
        start("settings", "youmo-settings")
        until(settings_pid, 20)
        time.sleep(6)
        screen.shot("ibus-settings")
        guest("pkill -x youmo-settings; true")
        by_ibus(session, "first")
        into_a_password(session, "IBus")
        session.restarted()
        by_ibus(session, "restarted")
        version = "dpkg-query -W -f '${Version}' youmo-ime-ibus 2>/dev/null || rpm -q youmo-ime-ibus 2>/dev/null || pacman -Q youmo-ime-ibus-bin"
        old, was = guest(version), running()
        put("again", "ibus")
        by_ibus(session, "upgraded")
        desk("ibus restart")
        time.sleep(8)
        by_ibus(session, "begun-anew")
        now = guest(version)
        look("ibus: the later version is in", old != now, old, now)
        new = until(lambda: len(r := running()) == 2 and not was.keys() & r.keys() and "deleted" not in str(r) and r, 30)
        look("ibus: both programs are the later ones", len(was) == 2 and new, was, new or running())
    except Exception as e:
        # said before what comes of it, and what comes after begins with nothing all the same
        screen.shot("ibus-broke")
        look("ibus: to its end", False, type(e).__name__, e)
    try:
        desk(sources.format("set") + " " + shlex.quote(before))
    except Exception as e:
        look("ibus: the input sources as before", False, type(e).__name__, e)
    taken_out(session, "ibus")
    guest("rm -rf ~/of-ibus; ! test -d ~/.local/share/youmo || mv ~/.local/share/youmo ~/of-ibus")


def taken_out(session, framework):
    """By the docs' commands; what had it open has it till one was out and in."""
    names = f"youmo-ime youmo-ime-{framework}", f"youmo-ime-bin youmo-ime-{framework}-bin"
    files = guest(f"{{ dpkg -L {names[0]} || rpm -ql {names[0]} || pacman -Qlq {names[1]}; }} 2>/dev/null | "
                  "while read -r f; do ! test -f \"$f\" || echo \"$f\"; done").splitlines()
    if not files:
        look(f"{framework}: there to be taken out", False)
        return
    # what it still had to write
    time.sleep(5)
    words = inside("learned")
    done, _ = told_by_docs("## 卸载")
    for command in done:
        guest(command.replace("youmo-ime-fcitx5", f"youmo-ime-{framework}") + (" --noconfirm" if "pacman" in command else " -y"),
              seconds=300)
    left = guest("while read -r f; do ! test -e \"$f\" || echo \"$f\"; done", "\n".join(files) + "\n").splitlines()
    look(f"{framework}: taken out by the commands of the docs", done and len(files) > 9 and not left, *done, len(files), left)
    look(f"{framework}: the user's words are left", words and inside("learned") == words, len(words))
    session.again()
    opened("gtk4")
    screen.type("nihao ")
    time.sleep(1.5)
    look(f"{framework}: the keyboard is as before", said("gtk4") == "nihao", repr(said("gtk4")))
    look(f"{framework}: nothing of ours runs", not running(), running())
    stop("window")


def removed(session):
    taken_out(session, "fcitx5")


def without(session):
    """The three variables not set, as where the step of the docs that sets them is left out: either every program can be
    typed in all the same, or the first page says that something is wrong."""
    guest("im-config -n none")
    session.anew()
    there = guest("systemctl --user show-environment | grep -E '^(GTK_IM_MODULE|QT_IM_MODULE|XMODIFIERS)=' || true")
    look(f"{session.kind}, without: the variables are away", "fcitx" not in there, repr(there))
    page = told()
    start("settings", "youmo-settings")
    until(settings_pid, 20)
    time.sleep(6)
    screen.shot("without-page")
    guest("pkill -x youmo-settings; true")
    if "stopped" in page:
        # by hand, to see of the variables alone what they do
        start("fcitx5", "fcitx5")
        time.sleep(4)
        page += told()
    typed_in = {}
    for window in "gtk3", "gtk4", "qt6":
        opened(window)
        on()
        screen.type("nihao ")
        time.sleep(1.5)
        screen.shot(f"without-{window}")
        typed_in[window] = said(window)
        stop("window")
    fine = all(text == "你好" for text in typed_in.values())
    # these are of something else
    page = [is_ for is_ in page if is_ not in ("old", "plasma", "kimpanel")]
    look(f"{session.kind}, without: typed all the same, or the first page says what is wrong", fine or page, typed_in, page)
    stop("fcitx5")
    guest("im-config -n fcitx5")
    session.anew()


def by_kwin(session):
    """KWin lets fcitx5 type once it is chosen; the first page says so before."""
    guest("kwriteconfig6 --file kwinrc --group Wayland --key InputMethod --delete")
    before = told()
    look("plasma: told that KDE has not chosen fcitx5", before[:1] == ["keyboard"], before)
    guest("kwriteconfig6 --file kwinrc --group Wayland --key InputMethod "
          "\"$(grep -l X-KDE-Wayland-VirtualKeyboard=true /usr/share/applications/*citx5*.desktop | head -1)\"")
    session.again()
    look("plasma: that is not said once it has", "keyboard" not in told(), told())


def out_and_in(session):
    for how, goes in ("out and in", session.again), ("the machine's restart", session.restarted):
        goes()
        opened("gtk4")
        on()
        screen.type("nihao ")
        time.sleep(1)
        look(f"{session.kind}: typed after {how}", said("gtk4") == "你好", repr(said("gtk4")))
        stop("window")


def menu_alone(session):
    """The engine is gone, as after an update; a field is come to, and nothing is typed before the menu is opened."""
    # where the icon is is found by typing, once
    settings(session)
    guest("pkill -x youmo-settings; true")
    time.sleep(1.5)
    opened("gtk4")
    on()
    screen.type("ni ")
    stop("window")
    guest("pkill -9 -x youmo-engine")
    opened("gtk4")
    on()
    look(f"{session.kind}, no engine: the menu's 设置… opens them", picked(session, 1) and until(settings_pid, 20))
    guest("pkill -x youmo-settings; true")
    stop("window")


def killed(session):
    survives(session, "killed", lambda: guest("pkill -9 -x youmo-engine"))


def upgraded(session):
    survives(session, "upgraded", lambda: put("again"))
    put("first")


def refused():
    """What SELinux had against us since the machine is there; that it was looking is held too."""
    enforces = perhaps("getenforce")
    if os.environ["ROW"] == "Fedora":
        look("SELinux enforces", enforces == "Enforcing", enforces)
    if enforces != "Enforcing":
        return
    look("SELinux writes what it refuses", perhaps("systemctl is-active auditd") == "active")
    all_ = guest("sudo ausearch --input-logs -m avc,user_avc,selinux_err 2>&1 || true")
    ours_ = [line for line in all_.splitlines() if re.search("youmo|fcitx|ibus-engine-you", line, re.I)]
    look("SELinux refuses us nothing", not ours_ and ("<no matches>" in all_ or "type=" in all_), "\n".join(ours_ or [all_])[-1500:])


def main(names):
    every = [switched, copied, into_a_password, given, menu_alone, ours, killed, upgraded, typed, out_and_in]
    unknown = set(names) - {*SESSIONS, *(case.__name__ for case in every), "first", "ibus", "removed", "without"}
    if unknown:
        sys.exit(f"no such case: {' '.join(sorted(unknown))}")
    kinds = [n for n in names if n in SESSIONS]
    if "without" in names and "gnomex11" not in names or not kinds:
        sys.exit("without is gnomex11's, and first a session's: name one")
    is_first = "first" in names
    if "ibus" in names and not (is_first and kinds[0].startswith("gnome")):
        sys.exit("ibus comes before first, on GNOME")
    for kind in kinds:
        # by name: these alone
        named = [case for case in every if case.__name__ in names]
        cases = named or ([] if "removed" in names else [*every])
        if "removed" in names and kind == kinds[-1]:
            cases.append(removed)
        if kind == "gnomex11" and "without" in names:
            cases.insert(-1, without)
        if is_first:
            cases.insert(0, first)
        elif kind == "plasma":
            cases.insert(0, by_kwin)
        if "ibus" in names and kind == kinds[0]:
            cases.insert(0, ibus)
        session = None
        for case in (None, *cases):
            try:
                if case:
                    case(session)
                else:
                    session = Session(kind)
            except Exception as e:  # the others still run
                screen.shot(f"{kind}-{len(wrong)}-broke")
                look(f"{kind}: {case.__name__ if case else 'begun'}", False, type(e).__name__, e)
                if case in (None, first):
                    break
        else:
            is_first = False
    refused()
    look("all", not wrong, wrong)
    return bool(wrong)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    screen = Screen(OUT)
    sys.exit(main(sys.argv[2:]))
