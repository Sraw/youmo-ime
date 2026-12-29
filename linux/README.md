# Linux

| Where | What |
|---|---|
| `addon/src` | fcitx5's side: a thin C++ shell that turns fcitx5's keys, fields and candidate list into the calls of `door.h` and back. Compiled by GCC with libstdc++ against fcitx5 5.0.21, the oldest one supported: it loads in every newer one |
| `addon/door` | Those calls, a Rust static library: the shared `Link` to the engine (400 ms a key, 150 ms just after a miss, the breaker, the redial), X11's keys as the engine has them, which programs are terminals, whose a word is that was begun with no engine, what the engine may be told of the text before the cursor, and when to stop starting one |
| `engine` | `youmo-engine`, the one process a user has: the shared `serve` on Linux's answers. The session's D-Bus starts it (`engine/data`) as the first shell asks, and has its name once its socket is there; one that cannot run ends with 1 or 2, says why on standard error and in `$XDG_RUNTIME_DIR/youmo/ended`, and after three that ended before they served a minute the addon starts no more and says so over the word being typed |
| `common` | Where the user's folder is, the engine's name and why one ended, for all of them |

What the engine keeps is in `$XDG_DATA_HOME/youmo`, its sockets in `$XDG_RUNTIME_DIR/youmo`. A build with the feature
`log` keeps `$XDG_STATE_HOME/youmo/logs/engine.log`: times, sizes and errors, never what is typed.

`cargo clippy --all-targets --all-features` and `cargo test --all-features` here work on a Mac too; the addon itself and
all below need Linux.

## Tests

None needs a screen: each runs in a container of `test/images/` on the machine `YOUMO_LINUX_HOST` (`sraw-server`), one
container at a time, by `test/box.sh`, which has the limits.

| What | Command, in `linux/test` |
|---|---|
| An image, once | `./box.sh build deb12` (`debian13`, `ubuntu2404`, `ubuntu2604`, `fedora44`, `arch`, `deepin25`) |
| The engine and the addon compiled, into `<results>/built.tar`; `CHECK=1`: clippy and the unit tests there too. The first time `PACK=<text pack>`, which stays in the volume for the tests | `ENGINE_DATA=<app/build/generated> ./compile.sh <results>` |
| Typed in through fcitx5's D-Bus interface, the engine and the pack behind it (uat/17's `HK-L*`) | `BUILT=<built.tar> ./in-box.sh deb12 1200 <results> dbus-run-session -- python3 headless.py [<part of a case's name>...]`; the same with `ubuntu2604`, `arch` |
| Real programs with pictures, in `<results>`: sway (GTK 4, foot, Chromium, what each teaches; an argument is the scale, `THEME=light`) | `BUILT=… ./in-box.sh arch 600 <results> dbus-run-session -- python3 sway.py` |
| GNOME; `EXTRA=<checkout of gnome-shell-extension-kimpanel, named kimpanel>` for the candidate window | `BUILT=… EXTRA=… ./in-box.sh ubuntu2604 300 <results> dbus-run-session -- python3 gnome.py` |
| KWin, which starts fcitx5 itself | `BUILT=… ./in-box.sh ubuntu2604 300 <results> dbus-run-session -- python3 kde.py` |
| X11 programs by XIM and GTK 2's module | `BUILT=… ./in-box.sh deb12 300 <results> dbus-run-session -- python3 x11.py` |

`headless.py` fails by itself; the sessions print what they saw, to be read. `direct.rs` gives the engine a script of
keys with no fcitx5 between, to hold what comes through it to; `tap.py` stands between the two and writes down what the
addon says; `refuses.py` is an engine of another protocol. `IM=pinyin` types with fcitx5's own pinyin instead: what goes wrong there too is not the addon's.
