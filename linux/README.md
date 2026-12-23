# Linux

`addon/` is fcitx5's side: a thin C++ shell (`src/youmo.cpp`) that turns fcitx5's keys, fields and candidate list into
the calls of `src/door.h` and back. It decides nothing. The door is to be a Rust static library over `wire`, which talks
to `youmo-engine`; until there is one, only the tests' stand-in is behind it. The shell has to be compiled by GCC with
libstdc++, against fcitx5 5.0.21, the oldest one supported: what is compiled there loads in every newer one.

## Tests

None needs a screen, and none runs on a Mac: each runs in a container of `test/images/` on the machine
`YOUMO_LINUX_HOST` (`sraw-server`), one container at a time, by `test/box.sh`, which has the limits.

| What | Command, in `linux/test` |
|---|---|
| An image, once | `./box.sh build deb12` (`debian13`, `ubuntu2404`, `ubuntu2604`, `fedora44`, `arch`, `deepin25`) |
| The addon compiled, and typed in through fcitx5's D-Bus interface with the toy engine | `./in-box.sh deb12 400 <results> dbus-run-session -- python3 headless.py [<part of a case's name>]` |
| The same build in another system | `BUILT=<results>/built.tar ./in-box.sh arch 400 <results 2> dbus-run-session -- python3 headless.py` |
| Real programs with pictures, in `<results>`: sway (GTK 4, foot, Chromium; an argument is the scale, `THEME=light`) | `BUILT=… ./in-box.sh arch 500 <results 2> dbus-run-session -- python3 sway.py` |
| GNOME; `EXTRA=<checkout of gnome-shell-extension-kimpanel, named kimpanel>` for the candidate window | `BUILT=… EXTRA=… ./in-box.sh ubuntu2604 300 <results 2> dbus-run-session -- python3 gnome.py` |
| KWin, which starts fcitx5 itself | `BUILT=… ./in-box.sh ubuntu2604 300 <results 2> dbus-run-session -- python3 kde.py` |
| X11 programs by XIM and GTK 2's module | `./in-box.sh deb12 300 <results> dbus-run-session -- python3 x11.py` |

`headless.py` fails by itself; the sessions print what they saw, to be read. `IM=pinyin` types with fcitx5's own pinyin
instead: what goes wrong there too is not the addon's.
