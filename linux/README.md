# Linux

| Where | What |
|---|---|
| `addon/src` | fcitx5's side: a thin C++ shell that turns fcitx5's keys, fields and candidate list into the calls of `door.h` and back. Compiled by GCC with libstdc++ against fcitx5 5.0.21, the oldest one supported: it loads in every newer one. What newer ones have more of (`newer.h`: a candidate's comment, 5.1.9, and its menu, 5.1.24's window) is found by name as it is loaded |
| `addon/door` | Those calls, a Rust static library: the shared `Link` to the engine (400 ms a key, 150 ms just after a miss, the breaker, the redial), X11's keys as the engine has them, which programs are terminals, whose a word is that was begun with no engine, what the engine may be told of the text before the cursor, and when to stop starting one |
| `ibus` | `ibus-engine-youmo`, which IBus starts (`ibus/data`): over the same door. `shell` has what a key, a field and a menu's line do and says what is to be on show; `ibus` is the conversation on IBus's own bus, answered in the order it comes. It never puts a composition in where a field is left: IBus or the program does, and the next field may be a password's |
| `engine` | `youmo-engine`, the one process a user has: the shared `serve` on Linux's answers. The session's D-Bus starts it (`engine/data`) as the first shell asks, and has its name once its socket is there; one that cannot run ends with 1 or 2, says why on standard error and in `$XDG_RUNTIME_DIR/youmo/ended`, and after three that ended before they served a minute the addon starts no more and says so over the word being typed. `theme` makes fcitx5's theme of the look `desk` has, `fcitx5` puts it in place and takes it out again: only where the user asks for it (`{"do": "fcitx5.theme", "on": true}` on `admin.sock`), as fcitx5 has one theme and one font for all its input methods; what was set before is kept in `fcitx5-theme.json` |
| `settings` | `youmo-settings`: the pages of `desktop/settings/ui` in a WebKitGTK window. It opens no engine: all but one file goes over `admin.sock` (`desktop/settings/src/door.rs`). `facts` looks at the system, `checks` says of it what keeps fcitx5, or IBus where the user types through that, from typing, `front` tells the engine while the user is in this window, where nothing is learned. That file, which it writes itself beside the engine's, is `fcitx5-shift.json`: which keys of fcitx5's a Shift was taken from and whether Ctrl+Space came in its place, for it to be given back. Only the window needs Linux |
| `packaging` | The packages `youmo-ime`, `youmo-ime-fcitx5` and `youmo-ime-ibus` of Debian (and Ubuntu, deepin), Fedora and Arch, all of the programs compiled once in the deb12 container: what is tested is what is given out. `lay.sh` puts the files where every system has them, `deb.sh`, `youmo.spec` and `PKGBUILD.in` make packages of that, `packages.sh` does it all in the containers. No script of ours runs as they go in or out |
| `common` | Where the user's folder is, the engine's name and why one ended, for all of them; fcitx5 on the bus, for the engine and the settings; where IBus listens |

What the engine keeps is in `$XDG_DATA_HOME/youmo`, its sockets in `$XDG_RUNTIME_DIR/youmo`. A build with the feature
`log` keeps `$XDG_STATE_HOME/youmo/logs/engine.log`: times, sizes and errors, never what is typed.

The engine is started by the session's bus, and copies and opens the settings on the display the bus was told of. A desktop
tells it by itself; a compositor set up by hand (sway, Hyprland) is to run `dbus-update-activation-environment --systemd
WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP` as it starts, else 「设置…」 in the tray's menu opens nothing.

`cargo clippy --all-targets --all-features` and `cargo test --all-features` here work on a Mac too; the addon itself and
all below need Linux.

## Tests

None needs a screen: each runs in a container of `test/images/`, one at a time, by `test/box.sh`, on the machine
`YOUMO_LINUX_HOST`. `vm`, the docker in the Mac's Linux machine below, is for all that arm64 shows as well; the home server
(`sraw-server`, the default) for the packages for x64 and one look at them, within the limits `box.sh` has.

| What | Command, in `linux/test` |
|---|---|
| An image, once | `./box.sh build deb12` (`debian13`, `ubuntu2404`, `ubuntu2604`, `fedora44`, `arch`, `deepin25`; `ibus`, in the `vm` alone) |
| The engine and the addon compiled, into `<results>/built.tar`; `CHECK=1`: clippy and the unit tests there too. The first time `PACK=<text pack>`, which stays in the volume for the tests | `ENGINE_DATA=<app/build/generated> ./compile.sh <results>` |
| Typed in through fcitx5's D-Bus interface, the engine and the pack behind it (uat/17's `HK-L*`) | `BUILT=<built.tar> ./in-box.sh deb12 1200 <results> dbus-run-session -- python3 headless.py [<part of a case's name>...]`; the same with `ubuntu2604`, `arch` |
| The same through IBus's, whose panel is the test's | `BUILT=… ./in-box.sh ibus 1500 <results> dbus-run-session -- python3 ibus.py [<part of a case's name>...]` |
| What the settings program asks and says, with no window: the first page's checks, packs, every system's backups, files brought in and out | `BUILT=… ./in-box.sh deb12 900 <results> dbus-run-session -- python3 settings.py`; the same with `ubuntu2604`, `arch` |
| Its window, a picture of each page. The deb12 image has no WebKitGTK: `compile.sh` fetches its packages into the volume (`webkit.sh`), from which this installs them | `BUILT=… ./in-box.sh deb12 300 <results> dbus-run-session -- python3 pages.py` |
| The same window in sway, by its keys: nothing typed there is learned, a second start, files picked and saved, the desktop's dark. WebKitGTK into the volume first, once for each image: `CACHE=rw ./box.sh run arch 900 bash -s fetch <webkit.sh` | `BUILT=… ./in-box.sh arch 600 <results> dbus-run-session -- python3 window.py` |
| Real programs with pictures, in `<results>`: sway (GTK 4, foot, Chromium, what each teaches; an argument is the scale) | `BUILT=… ./in-box.sh arch 600 <results> dbus-run-session -- python3 sway.py` |
| Four themes, light and dark, their colours held to the phones' theme files, then a candidate's menu by a pointer; `look.py 2` at 200% | `BUILT=… ./in-box.sh arch 600 <results> dbus-run-session -- python3 look.py` |
| Our own window under GNOME, which names no program; WebKitGTK as above | `BUILT=… ./in-box.sh ubuntu2604 300 <results> dbus-run-session -- python3 gnome.py settings` |
| GNOME; `EXTRA=<checkout of gnome-shell-extension-kimpanel, named kimpanel>` for the candidate window | `BUILT=… EXTRA=… ./in-box.sh ubuntu2604 300 <results> dbus-run-session -- python3 gnome.py` |
| KWin, which starts fcitx5 itself | `BUILT=… ./in-box.sh ubuntu2604 300 <results> dbus-run-session -- python3 kde.py` |
| The packages made, into `<results>/packages/first`; put in, the text pack taken in by their window, typed with, changed for later ones and taken out on each system. What the systems lack for it is fetched once, by `packages.sh fetch`, in the `vm` alone: on the server only `deb12`, `ubuntu2604` and `arch` have it | `ENGINE_DATA=… ../packaging/packages.sh build <results>`, then `../packaging/packages.sh check <results> [<image>...]` |
| The same put in by the very commands of `docs/linux.md`, over the network, where there is no fcitx5: Debian, Ubuntu, Fedora, Arch and openSUSE as they are given out (`told.sh`); in the `vm` alone | `../packaging/packages.sh told <results> [<system>...]` |
| X11 programs by XIM and GTK 2's module | `BUILT=… ./in-box.sh deb12 300 <results> dbus-run-session -- python3 x11.py` |

What needs a whole desktop with systemd is looked at in one Linux machine at a time on a Mac, by Tart: `test/vm/`, a system for
each file of `test/vm/systems/` (its image, its desktops' packages, its sessions). `all.sh` makes the machine, puts the desktops
in, and has `cases.py` type in them by the machine's screen, first as `docs/linux.md` says: the candidates' place at 100% and
200% in GTK, Qt, Firefox and a terminal, Shift and Ctrl+Space, what the engine copies, the settings' window, its dialog and
dark, the engine killed and changed for a later one with the settings open, out and in again; where SELinux enforces, what it
refused. The machine takes 20 GB of disk, the first 30, and up to 6 cores and 8 GB of memory; one of macOS may run beside it. It is stopped when the Mac has less than 20 GB of disk left. `vm.sh delete` ends it, before which there is no other.

`IMAGES=<folder> test/vm/vm.sh fetch <system>`, then
`IMAGES=… ENGINE_DATA=… PYTHON=<one with Pillow> test/vm/all.sh <system> <text pack> <results>`

The first one, Ubuntu 26.04, makes the packages for arm64 in containers inside it, into `<results>/made`, where the others
find them; with `UNTIL=compile` it stops there, and `YOUMO_LINUX_HOST=vm` runs the tests above in it, before its desktops take the room. Arch Linux ARM has no image: Debian's machine is changed into it. deepin and
openKylin have installers alone: they are put in by hand through the machine's screen (`vnc.py`), then `FROM=desktops`.

Each fails where a line says `WRONG`; what else the sessions of a desktop say is to be read. `direct.rs` gives the engine a script of
keys with no fcitx5 between, to hold what comes through it to; `tap.py` stands between the two and writes down what the
addon says; `refuses.py` is an engine of another protocol. `IM=pinyin` types with fcitx5's own pinyin instead: what goes wrong there too is not the addon's.
