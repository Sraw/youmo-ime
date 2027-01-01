# Linux 版（公开测试版）

[← 说明首页](README.md)

Linux 版现在是公开测试版（beta），版本号是 `0.8.1-beta.1` 这样，和手机的 0.8.1 放在[同一个发布页](https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1)。日常打字能用，但用的人还少，可能碰到我们没见过的问题：重要的词先在设置的「备份」页备份一份，出了问题请[告诉我们](#反馈问题)。在哪些系统上试过，见[试过的系统](#试过的系统)。**语音输入还没有**，以后的版本再加。

Linux 上的输入法要靠一个输入法框架打字，fcitx5 和 IBus 都支持，用系统现在的那个就行。打字用的是和手机同一个引擎，词、备份和主题通用。**完全离线**：引擎、输入法和设置窗口都不连网。

## 能用在哪

| | 要求 |
|---|---|
| 系统 | Debian 12、Ubuntu 24.04、deepin 25、Fedora 44 或更新的，以及 Arch 和 openSUSE Tumbleweed。Ubuntu 22.04 太旧，用不了；Manjaro 没测过 |
| 处理器 | 64 位的 x86（amd64） |
| fcitx5 | 系统自己的包，5.0.21 或更新。**Flatpak 版的 fcitx5 装不进输入法**，要换成系统的；用 Flatpak 装的*程序*里打字不受影响 |
| IBus | 系统自己的包，1.5.27 或更新，上面这些系统的都够 |
| 不能用的 | 系统目录只读的系统（SteamOS、Fedora Silverblue、开着磐石的 deepin） |

没有 Flatpak、Snap 和 AppImage 包：输入法要装进 fcitx5 或 IBus 的目录，它们做不到。各个发行版的软件源里也还没有，只能从发布页下载。

**装哪个**：

- **GNOME**（Ubuntu、Fedora、Debian 默认的桌面）：装 **IBus** 的。系统自带 IBus，不用换框架，也不用装扩展。
- **KDE、sway、Hyprland、Xfce 和 deepin**，以及已经在用 fcitx5 的：装 **fcitx5** 的。

两个都装也可以，学到的词和设置是同一份，但同一时间只能用一个：fcitx5 一启动就会停掉 IBus，要用 IBus 就不要让 fcitx5 随桌面启动。两个都装时，三个包的版本都要一样，升级时三个文件写在同一条命令里。

## 安装

要装两个包，版本要一样：`youmo-ime`（引擎和设置），再加 `youmo-ime-fcitx5`（接到 fcitx5 上的部分）或 `youmo-ime-ibus`（接到 IBus 上的部分）。先对一遍 SHA-256（`sha256sum <文件>`），和发布的地方写的不一样就不要装。文件夹里有以前下载的版本，先删掉。下面的命令都在下载的文件夹里运行。

### 用 IBus

| 系统 | 命令 |
|---|---|
| Debian、Ubuntu | `sudo apt install ./youmo-ime_*.deb ./youmo-ime-ibus_*.deb` |
| Fedora | `sudo dnf install ./youmo-ime-[0-9]*.rpm ./youmo-ime-ibus-*.rpm` |
| openSUSE Tumbleweed | `sudo zypper install --allow-unsigned-rpm ./youmo-ime-[0-9]*.rpm ./youmo-ime-ibus-*.rpm` |
| Arch | `sudo pacman -U youmo-ime-bin-*.pkg.tar.zst youmo-ime-ibus-bin-*.pkg.tar.zst` |

用 fish 的，Fedora 和 openSUSE 的命令要写两个 rpm 文件的完整名字：fish 不认 `[0-9]` 这种写法。

然后**注销再登录**，从应用菜单打开 **幽默输入法设置**：

1. 首页说现在缺什么，照着做就行。
2. 点 **打开输入源设置**，在「输入源」里添加：先选「汉语」（有的系统写「汉语（中国）」），再选「中文 (幽默输入法)」。
3. 点 **导入文字包**，选手机用的那个 `.youmopack`。没有它不能打中文，还没有这个文件的看下面 fcitx5 的第 3 步。
4. 按 `Super+空格`（Super 就是 Win 键）切换到幽默输入法，单按 Shift 切换中英文。

### 用 fcitx5

| 系统 | 命令 |
|---|---|
| Debian、Ubuntu、deepin | `sudo apt install ./youmo-ime_*.deb ./youmo-ime-fcitx5_*.deb` |
| Fedora | `sudo dnf install ./youmo-ime-[0-9]*.rpm ./youmo-ime-fcitx5-*.rpm` |
| openSUSE Tumbleweed | `sudo zypper install --allow-unsigned-rpm ./youmo-ime-[0-9]*.rpm ./youmo-ime-fcitx5-*.rpm` |
| Arch | 先 `sudo pacman -S fcitx5-im`，再 `sudo pacman -U youmo-ime-bin-*.pkg.tar.zst youmo-ime-fcitx5-bin-*.pkg.tar.zst` |

用 fish 的，Fedora 和 openSUSE 的命令要写两个 rpm 文件的完整名字：fish 不认 `[0-9]` 这种写法。

还没有 fcitx5 的，上面的命令会一起装上。Ubuntu、Debian 上再运行一次 `im-config -n fcitx5`（没有这个命令就先装 `im-config`；deepin 本来就用 fcitx5，不用这一步），Ubuntu 26.04 的 GNOME 上还要运行 `mkdir -p ~/.config/autostart && cp /usr/share/applications/org.fcitx.Fcitx5.desktop ~/.config/autostart/`，让 fcitx5 随桌面启动；Fedora 上再装 `fcitx5-autostart`；Arch 上用 X11 桌面的，在 `/etc/environment` 里加三行：

```
GTK_IM_MODULE=fcitx
QT_IM_MODULE=fcitx
XMODIFIERS=@im=fcitx
```

然后**注销再登录**，从应用菜单打开 **幽默输入法设置**：

1. 首页说现在缺什么，照着做就行，要在终端里运行的命令也写在那里。
2. 点 **启用**，幽默输入法加到 fcitx5 的列表最后，原来的不动。
3. 点 **导入文字包**，选手机用的那个 `.youmopack`。没有它不能打中文：在一个程序里第一次打字时，光标旁写着原因，约 8 秒，每个程序只说一次（GNOME 的 Wayland 会话里分不清是哪个程序，每次点进一个输入框说一次）。还没有这个文件的，点下面的 **GitHub 下载** 或 **123 云盘下载**，用浏览器打开下载页（设置窗口自己不连网；浏览器打不开时会写出网址，可以复制）。
4. 按 `Ctrl+空格` 打开输入法；还有别的输入法时，按住 `Ctrl` 连按空格，直到换成幽默输入法。

各个桌面另外要做的：

- **KDE（Wayland）**：在「系统设置 › 键盘 › 虚拟键盘」里选「Fcitx 5」。
- **GNOME**：装扩展「Input Method Panel」（Kimpanel），不然候选窗会被系统界面挡住。候选窗是扩展画的，用不上幽默的主题。
- **sway、Hyprland** 这类自己配置的：在配置里让 `fcitx5 -d` 和 `dbus-update-activation-environment --systemd WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP` 随桌面启动，少了后一句，托盘菜单里的「设置…」打不开窗口。
- 游戏和老程序要环境变量 `XMODIFIERS=@im=fcitx`。

## 试过的系统

「桌面」是在虚拟机里从头装好，注销、重启后在几种程序里打过字；「容器」是没有桌面，只试了安装、打字、升级和卸载；「没试」的可能能用，我们不知道。桌面都是在 ARM 处理器的虚拟机里试的，发布的 x86 包用同一份源码编译，只在容器里试过。

| 系统 | fcitx5 | IBus |
|---|---|---|
| Ubuntu 26.04 | 桌面：GNOME、KDE | 桌面：GNOME |
| Ubuntu 24.04 | 桌面：GNOME | 桌面：GNOME（Qt 6 程序有一处不对，见下面「用 IBus 的」） |
| Debian 13 | 桌面：GNOME、Cinnamon、Xfce | 桌面：GNOME |
| Debian 12 | 容器 | 没试 |
| Fedora 45 | 桌面：GNOME、KDE | 桌面：GNOME |
| Fedora 44 | 容器 | 容器 |
| Arch | 桌面：KDE、sway、Hyprland | 容器 |
| openSUSE Tumbleweed | 桌面：KDE | 桌面：KDE |
| deepin 25 | 桌面：安装盘里的试用桌面，没装到硬盘上试 | 没试 |

## 升级

删掉以前下载的，再像第一次那样装新的两个包（fcitx5 和 IBus 的都装了的，在命令后面加上第三个包的文件：三个只能一起升），不用先卸载，学到的词、设置和文字包都留着。引擎几秒后自己换成新的，这时打的第一个词可能留下字母，再打一次就好；打字时提示「更新过」，就注销再登录，或者在终端里运行 `fcitx5 -rd`（KDE 的 Wayland 上只能注销），用 IBus 的运行 `ibus restart`。开着的设置窗口关掉再开一次。

## 卸载

用 fcitx5 的，先在设置里关掉两项，如果打开过：

- **快捷键 → 单按 Shift 由幽默管**：打开时从 fcitx5 那里拿走了 Shift，关掉才还回去。没关就卸载了的，在 fcitx5 的设置（全局选项）里把「临时切换输入法」设回左 Shift。
- **候选窗 → 让候选窗用幽默的主题**：关掉就换回 fcitx5 原来的主题和字体。

用 IBus 的，先在系统的键盘设置里把「幽默输入法」从输入源里删掉。

再卸载这两个包（用 IBus 的把 `youmo-ime-fcitx5` 换成 `youmo-ime-ibus`；两个都装了、只想去掉一个的，命令里不写最后的 `youmo-ime`，Arch 上是 `youmo-ime-bin`）：

| 系统 | 命令 |
|---|---|
| Debian、Ubuntu、deepin | `sudo apt remove youmo-ime-fcitx5 youmo-ime` |
| Fedora | `sudo dnf remove youmo-ime-fcitx5 youmo-ime` |
| openSUSE | `sudo zypper remove youmo-ime-fcitx5 youmo-ime` |
| Arch | `sudo pacman -R youmo-ime-fcitx5-bin youmo-ime-bin` |

以后也不用 fcitx5 了，把安装时为它做的也改回来，做过哪项改哪项：删掉 `im-config` 写的 `~/.xinputrc`，删掉 `~/.config/autostart/org.fcitx.Fcitx5.desktop`，去掉 `/etc/environment` 里加的三行，Fedora 上卸载 `fcitx5-autostart`，KDE 的「虚拟键盘」选回「无」，然后注销再登录。

学到的词、设置和文字包都留下，以后再装接着用。不要了就删掉 `~/.local/share/youmo` 这个文件夹，用过内部测试版（版本号带 `test`）的还有 `~/.local/state/youmo`；同一台电脑上每个用户各有一份。

## 设置

各页和 [Windows 版](windows.md#设置) 一样，改了马上生效；从应用菜单打开，或点 fcitx5 托盘图标的菜单里的 **设置…**（GNOME 上是右上角的输入法菜单）。设置窗口里打的字不学。Linux 自己的两项，只有用 fcitx5 时才有：

- **单按 Shift 由幽默管**（在「快捷键」页，默认关）：fcitx5 默认自己管左 Shift，切到键盘，再按回来总是中文。打开后左右 Shift 都由幽默切换中英文，换了框也记得；用别的输入法时左 Shift 也不再切换。原来只有 Shift 能开关 fcitx5 的，会换上 `Ctrl+空格`；关掉时都还原。
- **让候选窗用幽默的主题**（在「候选窗」页，默认关）：候选窗是 fcitx5 画的，主题和字体所有输入法共用，打开后都换成幽默的颜色和字号，关掉就换回原来的。

## 和 Windows 版不一样的

打错的拼音，带下划线的那段显示的是纠正后的（打 `zhonh` 显示 `zhong`）。想留下自己打的字母，按回车，用 IBus、fcitx5 都是。不选词就用鼠标点到别处，字母留不留要看桌面和程序，留下的也是纠正后的。Ubuntu 26.04 上试出来是这样，别的系统可能不一样：

| | 点同一个输入框里的别处 | 点到窗口外面 |
|---|---|---|
| GNOME，IBus（GTK 写的程序） | 留下 | 没了 |
| GNOME，fcitx5（GTK 写的程序） | 没了 | 没了 |
| KDE，fcitx5 | 留下；Wayland 会话里 Qt 6 写的程序没了 | 留下 |

**浏览器的无痕窗口里打的词也会学**，用 IBus、fcitx5 都是：浏览器不把「这是无痕窗口」告诉输入法，幽默认不出来。试过的是 Firefox，别的浏览器没有试。不想留下的，打字前在输入法的菜单里勾上 **不用我的输入习惯**，打完再去掉。密码框不受影响，在哪里都不学。

用 IBus 的：

- Ubuntu 24.04 上，在 Qt 6 写的程序里打到一半、没选词就点到另一个框，没选的字母会在两个框里各留一份；点到密码框里，密码就多了几个字母。先选词，再换框。Debian 13、Fedora 45 和 Ubuntu 26.04 上没有。
- 候选窗是桌面画的，用不上幽默的主题。候选上点右键没有菜单：用 `Shift+Delete` 忘掉候选，别的在设置里改。
- 打到一半点到别处，字母留下了的话，是带空格的「ni hao」；按 Shift 切到英文，留下的是「nihao」。
- 只会老式接口（XIM）的程序，比如 xterm 和 Wine 里的，能打字，但不学词：IBus 不说现在是哪个程序，怕学到终端里打的。
- Qt 写的终端（比如 Konsole）里打的字可能会学：IBus 对所有 Qt 程序只给同一个名字，终端自己不说是终端的，就认不出来。GNOME 自带的终端自己会说，两个版本都不学。用 fcitx5 的在别的桌面上按程序名也认得出 Konsole；在 GNOME 的 Wayland 会话里，不说自己是终端的（Qt 写的，可能还有别的）一样会学。
- 终端里问密码时，终端不说这时要的是密码：输入法开着就照样打出中文（认得出是终端时不学；认不出的见上一条，会学），先按 `Super+空格` 换成英文键盘。
- 没有词卡和字上面的读音，读音写在候选后面。
- 引号成对输入时，在 X11 会话里用 GTK 4 写的程序，光标停在「“”」后面，不在中间：它不理输入法发的左方向键，自己按一下。

用 fcitx5 的：

- 从图标的菜单点 **加词…**，GNOME 上有些打开是空的（Ubuntu 26.04 就是）：桌面不告诉输入法现在是哪个程序，怕带出别的程序里打的字。按 `Ctrl+Alt+Shift+A` 都会带上刚打的几个字。
- Debian 13 的 GNOME X11 会话（登录时选「GNOME on Xorg」的），装了 fcitx5 后，刚登录的一分半钟里有的程序打开慢，幽默的设置窗口也不跟着变深色：fcitx5 起得比桌面早，桌面的一项服务要等超时才起来。换默认的 Wayland 会话就没有。
- Xfce 的「窗口缩放」设成 2 倍、deepin 放大到 200% 时，候选窗不会跟着变大，系统自带的拼音也一样：fcitx5 只看字体的 DPI。可以打开「候选窗」页里幽默的主题，再把字号调大。
- KDE 的 X11 会话里，设置窗口已经开着、但被别的窗口挡住或最小化了时，再点图标菜单里的 **设置…** 或 **加词…**，它不会到前面来：自己点一下任务栏上的它。Wayland 会话和 GNOME 上会到前面来。
- KDE 的 Wayland 会话里，别的程序都能打中文，只有 GTK 4 写的打不了：装上 `xdg-desktop-portal-gtk`，再注销登录。没装它时 GTK 4 不用任何输入法，openSUSE 上见过。
- Ubuntu 自带的 Firefox（snap 版）连不上 fcitx5，打不了中文：先关掉它，X11 会话里用 `env GTK_IM_MODULE=xim firefox` 启动，Ubuntu 24.04 的 Wayland 会话里用 `env -u GTK_IM_MODULE firefox` 启动。Ubuntu 26.04 的 Wayland 会话直接能用。
- 终端里问密码时，终端不说这时要的是密码：输入法开着就照样打出中文（认得出是终端时不学；认不出的见上面 Konsole 那条，会学），先按 `Ctrl+空格` 关掉。
- GNOME 的 Wayland 会话里，Qt 6 程序的密码框只有一句「文字是隐藏的」提示，fcitx5（到 5.1.25）不看它。幽默自己认：原样输入，不学。fcitx5 里别的输入法会不会在那里打出中文，幽默管不了。用 Flatpak 装的程序有些不经过桌面，只有这句提示的密码框，幽默收不到（没有试过）：在那里打字前先按 `Ctrl+空格` 关掉输入法。明说是密码框的不受影响。
- 单按左 Shift 默认归 fcitx5（见上）；deepin 25 的 fcitx5 不管 Shift，由幽默切换中英文。
- 没有词卡和字上面的读音，读音写在候选后面。
- 候选的右键菜单要 fcitx5 5.1.24 或更新；没有时用 `Shift+Delete` 忘掉候选，别的在设置里改。
- 在 Wayland 上打到一半点到别处，Chrome 这类程序里会留下带空格的「ni hao」。fcitx5 自带的拼音也这样。
- 设置窗口一直不出现，先更新系统：它靠系统的 WebKitGTK，2.52 和更新的都好，在一台旧的 Manjaro 上（2.42.5）没有出来过。打字不受影响。
- KDE neon 上 fcitx5 5.1.7 配 Plasma 6.7，有人遇到 Shift、Ctrl 失灵；换新一些的 fcitx5。

别的程序里打不了字时，先换成别的中文输入法试一次（没有的话，装 `fcitx5-chinese-addons` 就有拼音）：也打不了，就是那个程序或桌面的问题。

## 反馈问题

到 [GitHub Issues](https://github.com/Sraw/youmo-ime/issues) 提交，或到 [QQ 交流群](https://qm.qq.com/q/4ZGwvCI8OA)（1072603549）、[Telegram 交流群](https://t.me/+ntPcjrpS1441NWEx)说。请写明：

- 幽默的版本号（设置首页的「关于」里，点一下就全选，可以复制）；
- 系统和它的版本，哪个桌面，用的是 Wayland 还是 X11（在终端里运行 `echo $XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE`），用 fcitx5 还是 IBus 和它的版本（`fcitx5 --version` 或 `ibus version`）；
- 在哪个程序里，按了什么、出来什么、本来该是什么；换成别的中文输入法有没有同样的问题。

beta 版和正式版一样不记日志，所以这些要靠你写。不要贴密码和别的私人内容。

## 数据在哪

都在 `~/.local/share/youmo`（设了 `XDG_DATA_HOME` 的在那里面），只有你能读。候选窗用幽默的主题时，另有画给 fcitx5 的主题，在 `~/.local/share/fcitx5/themes` 里名字以 `youmo` 开头的文件夹。只有内部测试版会记日志，在 `~/.local/state/youmo/logs`：时间、长短和错误，没有打过的字、候选和词库；beta 版和正式版不记。

幽默输入法的引擎和设置程序崩溃时，不留带内存内容的转储。fcitx5 是另一个程序，不归我们管：它自己崩溃时，系统留下的崩溃报告里可能有当时正在打的字，要不要发出去由你决定。

用到的开源软件和数据，各自的许可都在 `/usr/share/doc/youmo-ime/copyright` 的后半（Fedora、openSUSE 上是 `/usr/share/licenses/youmo-ime/copyright`，Arch 上是 `/usr/share/licenses/youmo-ime-bin/copyright`）。
