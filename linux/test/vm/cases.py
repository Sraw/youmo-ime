#!/usr/bin/env python3
"""The machine of vm.sh used as a person would: keys and pictures by its screen, from outside of its desktops, and what
came of it looked up by ssh. Pictures and said.txt into <results>; a line with WRONG is what failed, and ends it with 1.
  cases.py <results> [first] [gnome] [gnomex11] [plasma] [plasmax11]    first: the packages put in as docs/linux.md says
Pillow is needed. all.sh has what comes before."""
import json
import os
import re
import shlex
import socket
import struct
import subprocess
import sys
import time

from PIL import Image, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
STATE = os.environ.get("YOUMO_VM") or os.path.expanduser("~/.cache/youmo-linux-vm")
OUT = sys.argv[1]
KEYS = {"Return": 0xFF0D, "Tab": 0xFF09, "Escape": 0xFF1B, "space": 0x20, "End": 0xFF57, "Shift": 0xFFE1, "Ctrl": 0xFFE3,
        "Alt": 0xFFE9, "Super": 0xFFEB, "Down": 0xFF54}
SHIFTED = '~!@#$%^&*()_+{}|:"<>?ABCDEFGHIJKLMNOPQRSTUVWXYZ'
PAPER = {"light": (0xF6, 0xF7, 0xF9), "dark": (0x15, 0x17, 0x1A)}
# as many Tabs as there are pages at the left, and one; the next is what turns the input method on
TO_THE_PACK, TO_ENABLE = 11, 12
PACK = "/home/test/Downloads/text.youmopack"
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
    return json.loads(desk(shlex.join(["python3", "/home/test/vm/inside.py", *words])))


def start(name, *command):
    """In the desktop's session, with what it has told systemd."""
    stop(name)
    guest(shlex.join(["systemd-run", "--user", "--quiet", "--collect", f"--unit=test-{name}", *command]))


def stop(name):
    guest(f"systemctl --user stop test-{name} 2>/dev/null; true")


class Screen:
    """The machine's, by RFB: its keys are a keyboard's to the desktop."""

    def __init__(self):
        with open(f"{STATE}/screen") as at:
            password, host, port = re.match(r"vnc://:(.*)@(.*):(\d+)", at.read().strip()).groups()
        self.socket = socket.create_connection((host, int(port)), 10)
        self.socket.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self._read(12)
        self.socket.sendall(b"RFB 003.008\n")
        if 2 not in self._read(self._read(1)[0]):
            raise RuntimeError("no way in by a password")
        self.socket.sendall(b"\x02")
        # each of the key's bytes the other way round
        key = bytes(int(f"{b:08b}"[::-1], 2) for b in password.encode()[:8].ljust(8, b"\0"))
        self.socket.sendall(subprocess.run(["/usr/bin/openssl", "enc", "-des-ecb", "-nopad", "-K", key.hex()],
                                           input=self._read(16), capture_output=True, check=True).stdout)
        if self._read(4) != b"\0\0\0\0":
            raise RuntimeError("the password is not taken")
        self.socket.sendall(b"\x01")
        self.size = struct.unpack(">HH", self._read(4))
        self._read(16)
        self._read(struct.unpack(">I", self._read(4))[0])
        # as it is, and its size where that changes
        self.socket.sendall(struct.pack(">BxHii", 2, 2, 0, -223))

    def _read(self, many):
        got = bytearray()
        while len(got) < many:
            more = self.socket.recv(min(many - len(got), 1 << 20))
            if not more:
                raise EOFError("the screen is gone")
            got += more
        return bytes(got)

    def shot(self, name=None):
        ask = lambda: self.socket.sendall(struct.pack(">BBHHHH", 3, 0, 0, 0, *self.size))
        ask()
        picture, got = Image.new("RGB", self.size), 0
        while got < self.size[0] * self.size[1]:
            kind = self._read(1)[0]
            if kind == 3:
                self._read(3)
                self._read(struct.unpack(">I", self._read(4))[0])
                continue
            for _ in range(struct.unpack(">xH", self._read(3))[0] if kind == 0 else 0):
                x, y, w, h, encoding = struct.unpack(">HHHHi", self._read(12))
                if encoding == -223:
                    self.size = (w, h)
                    picture, got = Image.new("RGB", self.size), 0
                    ask()
                    continue
                picture.paste(Image.frombuffer("RGB", (w, h), self._read(w * h * 4), "raw", "BGRX", 0, 1), (x, y))
                got += w * h
        if name:
            picture.save(f"{OUT}/{name}.png")
        return picture

    def _key(self, sym, down):
        self.socket.sendall(struct.pack(">BBxxI", 4, down, sym))
        time.sleep(0.03)

    def press(self, *chords):
        for chord in chords:
            syms = [KEYS.get(k) or ord(k) for k in chord.split("+")]
            for sym in syms:
                self._key(sym, 1)
            for sym in reversed(syms):
                self._key(sym, 0)
            time.sleep(0.08)

    def type(self, text):
        for c in text:
            self.press(*[f"Shift+{c}" if c in SHIFTED else {"\n": "Return", " ": "space"}.get(c, c)])

    def click(self, x, y):
        for buttons in 0, 1, 0:
            self.socket.sendall(struct.pack(">BBHH", 5, buttons, x, y))
            time.sleep(0.1)


def parts(before, after, cell=4):
    """The boxes of what is another on the second picture, the largest first; what is within three cells is one."""
    small = ImageChops.difference(before, after).convert("L").point(lambda v: 255 if v > 24 else 0).reduce(cell)
    pixels, (w, h) = small.load(), small.size
    there = {(x, y) for x in range(w) for y in range(h) if pixels[x, y] > 8}
    found = []
    while there:
        todo, box = [there.pop()], []
        while todo:
            x, y = todo.pop()
            box.append((x, y))
            near = {(x + i, y + j) for i in range(-3, 4) for j in range(-3, 4)} & there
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
        guest(f"sudo bash -s session {kind}", open(f"{HERE}/guest.sh").read())
        self.begun()

    def begun(self):
        up = "systemctl --user is-active -q graphical-session.target && echo yes || true"
        if not until(lambda: guest(up) == "yes", 120, 2):
            screen.shot(f"{self.kind}-never-up")
            raise RuntimeError(f"{self.kind} is not up")
        wanted = "x11" if self.kind.endswith("x11") else "wayland"
        is_ = guest("loginctl show-user test -p Display --value | xargs loginctl show-session -p Type --value")
        if is_ != wanted:
            raise RuntimeError(f"{self.kind} is on {is_}")
        time.sleep(12)
        # GNOME begins with all windows small and side by side
        screen.press("Escape")
        screen.shot(f"{self.kind}-begun")

    def again(self):
        """Out and in, by the desktop's own word and the password."""
        desk("gnome-session-quit --logout --no-prompt" if self.gnome else
              "qdbus6 org.kde.Shutdown /Shutdown org.kde.Shutdown.logout")
        out = until(lambda: guest("systemctl --user is-active graphical-session.target || true") != "active", 60, 2)
        time.sleep(8)
        screen.shot(f"{self.kind}-out")
        look(f"{self.kind}: logged out", out)
        if self.gnome:
            screen.press("Return")
            time.sleep(2)
        with open(f"{STATE}/password") as password:
            screen.type(password.read().strip())
        screen.press("Return")
        self.begun()

    def to_scale(self, scale):
        if self.gnome:
            inside("scale", str(scale))
        elif self.kind == "plasma":
            desk(f"kscreen-doctor output.1.scale.{scale}")
        else:
            # read as the session begins
            guest(f"kwriteconfig6 --file kcmfonts --group General --key forceFontDPI {96 * scale}")
            self.again()
        self.scale = scale
        time.sleep(4)

    def dark(self, is_so):
        desk(f"gsettings set org.gnome.desktop.interface color-scheme prefer-{'dark' if is_so else 'light'}"
              if self.gnome else f"plasma-apply-colorscheme Breeze{'Dark' if is_so else 'Light'}")
        time.sleep(3)


def terminal(session, *command):
    """The desktop's own."""
    if not session.gnome:
        start("terminal", "konsole", *(["-e", *command] if command else []))
    elif guest("command -v ptyxis || true"):
        start("terminal", "ptyxis", "--standalone", *(["--", *command] if command else []))
    else:
        start("terminal", "gnome-terminal", "--wait", *(["--", *command] if command else []))


def on():
    """Ours chosen, where it may be the plain keyboard."""
    if guest("fcitx5-remote -n") != "youmo":
        screen.press("Ctrl+space")
        time.sleep(0.5)
    return guest("fcitx5-remote -n") == "youmo"


def said(window):
    return guest(f"cat /tmp/said-{window}")


def opened(window, *more):
    """One of windows.py's in front, with the cursor in it."""
    guest(f"rm -f /tmp/said-{window}")
    start("window", "python3", "/home/test/vm/windows.py", window, *more)
    if window == "web":
        start("firefox", "firefox", "--new-window", "http://127.0.0.1:8123/")
    until(lambda: inside("focused"), 60 if window == "web" else 20, 1)
    time.sleep(8 if window == "web" else 2)


def placed(session, name):
    """nihao typed and taken: the candidates were at where the text then is, and whole."""
    # but for the desktop's bar, whose clock goes on
    bar, (width, height) = 40 * session.scale, screen.size
    left = (0, bar, width, height) if session.gnome else (0, 0, width, height - bar - 8)
    before = screen.shot().crop(left)
    screen.type("nihao")
    time.sleep(1.5)
    shown = parts(before, screen.shot(f"{session.kind}-{session.scale * 100}-{name}").crop(left))
    screen.press("space")
    time.sleep(1)
    text = parts(before, screen.shot().crop(left))
    window, text = shown[0] if shown else (0, 0, 0, 0), text[0] if text else None
    off = apart(window, text) if text else None
    is_so = text and off <= 48 * session.scale and window[2] - window[0] > 100 * session.scale \
        and window[0] > 0 and window[2] < width and window[3] < left[3] - left[1]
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


def settings(page=None):
    """Its window, opened under the icon in the tray, or at a page."""
    guest("pkill -x youmo-settings; true")
    if page:
        start("settings", "youmo-settings", page)
    else:
        look("the tray's 设置…", inside("tray", "设置"))
    until(settings_pid, 20)
    time.sleep(5)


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
    time.sleep(0.5)
    opened("gtk4")
    screen.press("Ctrl+v")
    time.sleep(1)
    got = said("gtk4")
    stop("window")
    time.sleep(1)
    return got


def survives(session, how, ends):
    settings()
    look(f"{session.kind}, {how}: a field of the settings", to_a_field())
    on()
    screen.type("nihao ")
    time.sleep(1)
    window, engine = settings_pid(), guest("pgrep -x youmo-engine")
    ends()
    gone = until(lambda: engine not in guest("pgrep -x youmo-engine || true").split(), 40)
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


def put(version):
    guest(f"sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --allow-downgrades ./packages/{version}/youmo_*.deb "
          f"./packages/{version}/fcitx5-youmo_*.deb", seconds=300)


def ours(session):
    """The settings' window under this desktop."""
    settings()
    screen.shot(f"{session.kind}-settings")
    look(f"{session.kind}: a field of the settings", to_a_field())
    on()
    before = inside("learned")
    for _ in range(2):
        screen.type("shishi3")
    time.sleep(3)
    after = inside("learned")
    changed = sorted(n for n in before.keys() | after.keys() if before.get(n) != after.get(n))
    look(f"{session.kind}: nothing typed in the settings is learned", not changed, changed)
    for name, other in ("dark", "light"), ("light", "dark"):
        session.dark(name == "dark")
        shot = screen.shot(f"{session.kind}-settings-{name}")
        many = {of: sum(n for n, c in shot.getcolors(1 << 24) if c == PAPER[of]) for of in PAPER}
        look(f"{session.kind}: {name} with the desktop", many[name] > 40000 > many[other], many)

    guest("printf 'dh 12345\\n' >~/some.mb")
    settings("quick")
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


def first(session):
    """docs/linux.md from its top, in the terminal and then in the settings, as one who has neither fcitx5 nor us."""
    guest("! command -v fcitx5")
    row = re.search(r"^\| Debian.*?`sudo ([^`]+)`", open(f"{HERE}/../../../docs/linux.md").read(), re.M)[1]
    terminal(session)
    time.sleep(5)
    screen.type("cd ~/Downloads\n")
    screen.type(f"sudo {row}\n")
    # what it would put in is asked
    time.sleep(20)
    screen.press("Return")
    state = "dpkg-query -W -f '${Status}' fcitx5-youmo 2>/dev/null || true"
    done = until(lambda: guest(state) == "install ok installed", 600, 3)
    time.sleep(5)
    screen.shot("first-apt")
    look("first: put in by the command of the docs", done)
    screen.type("im-config -n fcitx5\n")
    time.sleep(3)
    screen.shot("first-im-config")
    # GNOME's older one is not the program that was started
    screen.type("exit\n")
    stop("terminal")
    if session.gnome:
        site = "https://extensions.gnome.org"
        shell = re.search(r"\d+", guest("gnome-shell --version"))[0]
        about = json.loads(guest(f"curl -sSf '{site}/extension-info/?uuid=kimpanel@kde.org&shell_version={shell}'"))
        guest(f"curl -sSfL -o /tmp/kimpanel.zip '{site}{about['download_url']}' && "
              "gnome-extensions install --force /tmp/kimpanel.zip")
    session.again()
    if session.gnome:
        guest("gnome-extensions enable kimpanel@kde.org")
        time.sleep(3)
    start("settings", "gtk-launch", "youmo-settings")
    until(settings_pid, 20)
    time.sleep(6)
    screen.shot("first-page")
    look("first: only not on yet", told() == ["off"], told())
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


def without(session):
    """The three variables not set, as where the step of the docs that sets them is left out: either every program can be
    typed in all the same, or the first page says that something is wrong."""
    guest("im-config -n none")
    session.again()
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
    session.again()


def keyboard():
    """KWin lets fcitx5 type once it is chosen; the first page says so before."""
    before = told()
    guest("kwriteconfig6 --file kwinrc --group Wayland --key InputMethod "
          "\"$(grep -l X-KDE-Wayland-VirtualKeyboard=true /usr/share/applications/*citx5*.desktop | head -1)\"")
    return before


def main(names):
    first_too = "first" in names
    kinds = [n for n in names if n != "first"] or ["gnome", "plasma", "plasmax11"]
    for at, kind in enumerate(kinds):
        session = Session(kind)
        if first_too and at == 0:
            first(session)
        if kind == "plasma":
            before = keyboard()
            look("plasma: told that KDE has not chosen fcitx5", before[:1] == ["keyboard"], before)
            session.again()
            look("plasma: nothing is said once it has", told() == [], told())
        for case in (switched, copied, ours,
                     lambda s: survives(s, "killed", lambda: guest("pkill -9 -x youmo-engine")),
                     lambda s: survives(s, "upgraded", lambda: put("again")), typed):
            try:
                case(session)
            except Exception as e:  # the others still run
                screen.shot(f"{kind}-{len(wrong)}-broke")
                look(f"{kind}: {getattr(case, '__name__', case)}", False, type(e).__name__, e)
        put("first")
        if kind == "gnomex11":
            without(session)
        session.again()
        opened("gtk4")
        on()
        screen.type("nihao ")
        time.sleep(1)
        look(f"{kind}: typed after out and in", said("gtk4") == "你好", repr(said("gtk4")))
        stop("window")
    look("all", not wrong, wrong)
    return bool(wrong)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    screen = Screen()
    sys.exit(main(sys.argv[2:]))
