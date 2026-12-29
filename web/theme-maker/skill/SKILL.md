---
name: youmo-theme-layout
description: Makes, checks, previews and packs themes (.theme) and key layouts (.layout) for 幽默输入法 (youmo-ime), a Chinese keyboard for Android, HarmonyOS and iPhone (App Store, outside mainland China). 制作、修改、检查幽默输入法的键盘主题（皮肤：配色、背景图、按键样子、图标、按键音、小宠物）和键盘布局（17 键、AZERTY、大数字键盘、挪键加键）。Use when the user mentions 幽默输入法, youmo, a .theme or .layout file, or asks for 输入法皮肤、键盘主题、键盘配色、键盘布局、按键排列, or a keyboard skin or key arrangement for this app, or asks why the app refuses such a file.
license: LGPL-2.1 (LICENSE.txt). Fonts, the engine's libraries and the examples have their own, listed in NOTICE.txt.
compatibility: Checking and packing need Node.js, nothing to install (tried with version 24). Pictures of the result need Chrome, Edge or Chromium on the machine. Without a command line the text still tells how to write a file by hand.
metadata:
  app: "{{app}}"
  theme-format: "4.0"
  layout-format: "1"
---

# 幽默输入法的主题和布局

用用户的语言回答（中文用户用中文）。这份说明按幽默输入法 **{{app}}** 写，主题格式 4.0，布局格式 1。

| 用户想要 | 做什么文件 | 里面是什么 |
|---|---|---|
| 换样子：颜色、背景图、按键形状、图标、字体、按键音、宠物 | `.theme` | 一个 zip，最上层是 `theme.xml` 和它用到的图片等文件 |
| 换键的位置、大小，合并键、加键，键上打什么 | `.layout` | 一个 XML 文件，没有图片 |

两样都要就做两个文件，分别导入。**主题只管样子**：改不了键的位置，也改不了长按、角标、滑动的内容（那是用户在 App 的 按键 → 按键字符和快捷键 里设的）。候选词、动画背景以外的特效、App 设置页的样子，主题也管不到。做不到的事直接告诉用户，不要写一个不起作用的属性。

## 怎么做

命令都在这个 skill 的文件夹里运行；`<…>` 换成实际的路径，做的东西放在用户的文件夹里，不要放进 skill 里。

1. **问清楚，但别多问。** 一句话的愿望（「做个海边的主题」）就够开工：默认浅色、深色各一版，先做一版给用户看，再按意见改。只在答案会让你白做时才问：要用用户自己的图却没给图；布局给哪种输入法用（拼音、双拼、英文、五笔）、从哪块键盘改。
2. **从现成的开始**，不要从空白写起。
   ```bash
   node scripts/youmo.mjs list
   node scripts/youmo.mjs new theme <文件夹> --from mint --name 海边
   node scripts/youmo.mjs new layout <文件.layout> --from k18 --id my-k17 --name 我的17键
   ```
3. **改。** 新主题里没有 `<meta>`，在 `<theme …>` 后面第一行加上作者、版本、许可。属性表在 `references/`（见下面「查什么看哪里」），很长，按名字搜着看。键的 id 和它什么时候出现（`when=`）用 `node scripts/youmo.mjs keys qwerty` 查。
4. **检查。** 用的是 App 自己的引擎，App 收不收和这里说的一样。改到没有「错误」；「警告」一条条看过，有意的可以留；「建议」有两种：对比度低于 3 的字用户会看不清，改掉；布局里同一个位置的键被分开了，整组挪到一起。
   ```bash
   node scripts/youmo.mjs check <文件夹 或 文件>
   ```
5. **看。** 画出来的图和 App 里的键盘一样，检查查不出难看，一定要自己看图，不满意就回到第 3 步。
   ```bash
   node scripts/youmo.mjs preview <文件夹 或 文件> <图.png>
   node scripts/youmo.mjs preview <文件夹> <图.png> --board nine --dark --pressed 5
   node scripts/youmo.mjs preview <文件.layout> <图.png> --ime wubipinyin --composing
   ```
   键盘在打字时会换几个键（⇧ 换成 分词，码表的 ⏎ 换成 确定），布局一定要看打字时的图：总图里有，`--composing` 单画一张；给五笔这类码表做的加 `--ime wubi`。
   没有浏览器时它会改写一个 `.html`（说的那个文件名）：让用户打开那个文件看，再告诉你哪里不对。不要说自己看过了。
6. **打包、交给用户。** 主题要打包；布局也跑一次，最低版本会自动写好。
   ```bash
   node scripts/youmo.mjs pack <文件夹> <名字.theme>
   node scripts/youmo.mjs pack <文件.layout> <名字.layout>
   ```
   把文件和预览图一起给用户，说清做了什么、哪些 App 版本能用，再告诉他怎么导入（见「导入」）。

## 没有命令行时

只能对话、不能运行程序时：把完整的 `theme.xml` 或 `.layout` 写给用户，告诉他

- 主题：打开 https://sraw.github.io/youmo-ime/theme-maker/ ，从任意内置主题新建，点 **更多 › 源码**，全部换成你写的内容。下面 **问题** 里没有错误了就 **文件 › 保存 .theme**。图片、图标在页面的 **背景**、**更多 › 字和图标** 等页里加。
- 布局：打开 https://sraw.github.io/youmo-ime/theme-maker/layout/ ，同样在 **源码** 页贴进去，**文件 › 保存 .layout**。
- 让他把 **问题** 里的字贴回来，你来改。你没有检查过，要照实说。

## theme.xml

子元素的顺序固定：`meta`、`colors`、`picture`、`font`、`style`、`icon`、`sounds`、`pet`。下面是一个完整的、能导入的主题，24 个颜色一个都不能少：

```xml
<?xml version="1.0" encoding="UTF-8"?>
<theme xmlns="https://youmo-ime/theme/4" name="海边" variants="light dark" version="4.0">
  <meta author="某人" version="1.0" license="CC-BY-4.0"/>
  <colors>
    <color name="background" value="#e3eef2"/>            <!-- 键盘的底 -->
    <color name="keyboard" value="#e3eef2"/>              <!-- 平铺样式（@flat）时键盘的底 -->
    <color name="bar" value="#e3eef2"/>                   <!-- 平铺样式时面板的底 -->
    <color name="key" value="#ffffff"/>                   <!-- 字母键 -->
    <color name="keyText" value="#17323c"/>
    <color name="altKey" value="#c9dde4"/>                <!-- 功能键 -->
    <color name="altKeyText" value="#355561"/>
    <color name="accentKey" value="#0f6f8a"/>             <!-- 回车 -->
    <color name="accentKeyText" value="#ffffff"/>
    <color name="keyHint" value="#5f7d88"/>               <!-- 键角的小字 -->
    <color name="keyShadow" value="#a9c3cc"/>
    <color name="keyBorder" value="@keyShadow"/>
    <color name="keyPressHighlight" value="#1f000000"/>   <!-- 按下时盖一层 -->
    <color name="spaceBar" value="#b7d0d9"/>              <!-- 平铺样式的空格 -->
    <color name="candidateText" value="#17323c"/>         <!-- 候选词 -->
    <color name="candidateLabel" value="#17323c"/>
    <color name="candidateComment" value="#5f7d88"/>
    <color name="toolbarIcon" value="#355561"/>
    <color name="divider" value="#1f000000"/>
    <color name="popupBackground" value="#ffffff"/>       <!-- 按键气泡、长按弹出 -->
    <color name="popupText" value="#17323c"/>
    <color name="genericActiveBackground" value="#0f6f8a"/> <!-- 弹出里选中的那格 -->
    <color name="genericActiveForeground" value="#ffffff"/>
    <color name="clipboardEntry" value="#ffffff"/>
  </colors>
  <colors variant="dark">                                 <!-- 只写和浅色不同的 -->
    <color name="background" value="#10222a"/>
    <color name="keyboard" value="#10222a"/>
    <color name="bar" value="#10222a"/>
    <color name="key" value="#24414d"/>
    <color name="keyText" value="#e8f3f6"/>
    <color name="altKey" value="#193039"/>
    <color name="altKeyText" value="#b4ced7"/>
    <color name="accentKey" value="#6cc5dc"/>
    <color name="accentKeyText" value="#06242d"/>
    <color name="keyHint" value="#8fb0bb"/>
    <color name="keyShadow" value="#0a171c"/>
    <color name="keyPressHighlight" value="#33ffffff"/>
    <color name="spaceBar" value="#2c4d5a"/>
    <color name="candidateText" value="#e8f3f6"/>
    <color name="candidateLabel" value="#e8f3f6"/>
    <color name="candidateComment" value="#8fb0bb"/>
    <color name="toolbarIcon" value="#b4ced7"/>
    <color name="divider" value="#1fffffff"/>
    <color name="popupBackground" value="#2c4d5a"/>
    <color name="popupText" value="#e8f3f6"/>
    <color name="genericActiveBackground" value="#6cc5dc"/>
    <color name="genericActiveForeground" value="#06242d"/>
    <color name="clipboardEntry" value="#24414d"/>
  </colors>
  <style select="keyboard" fill="@background"/>
  <style select="bar, panel" fill="transparent"/>
  <style select="key" fill="@key" radius="8dp" shadow="0 1dp 0 @keyShadow" inset="7dp 3dp" color="@keyText" icon-color="@keyText"/>
  <style select="@landscape key" inset="4dp 3dp"/>
  <style select="key:pressed" overlay="@keyPressHighlight"/>
  <style select="key.function" fill="@altKey" color="@altKeyText" icon-color="@altKeyText"/>
  <style select="key.enter" fill="@accentKey" color="@accentKeyText" icon-color="@accentKeyText"/>
  <style select="key mark, key shortcut" color="@keyHint" icon-color="@keyHint"/>
  <style select="preview, popup" fill="@popupBackground" radius="8dp" shadow="0 2dp 2dp #33000000" color="@popupText"/>
  <style select="popup:selected" fill="@genericActiveBackground" color="@genericActiveForeground"/>
  <style select="menu" fill="@popupBackground" radius="50%" color="@popupText" icon-color="@popupText"/>
  <style select="menu:selected" fill="@accentKey" color="@accentKeyText" icon-color="@accentKeyText"/>
</theme>
```

- 颜色是 `#rrggbb` 或 `#aarrggbb`（**透明度在前**，和 CSS 相反；SVG 图标文件里是 CSS 的写法）。`@名字` 引用上面的颜色，也能自己加颜色名。
- 选择器：`key`（所有键）、`key.function`、`key.space`、`key.enter`、`qwerty/q`（某块键盘的某个键）、`*/backspace`（每块键盘的退格）；`:pressed`、`:selected`、`:locked` 是状态；`@dark`、`@landscape`、`@im=pinyin`、`@keyboard=nine` 写在最前，是场景。后面还能跟部位：`key label`、`key mark`、`key icon`。
- 键面 `fill` 可以是颜色、`linear(180deg, #上 0%, #下 100%)`、`picture`（透出背景图）、`image(文件.png, 左 上 右 下)`（九宫格）。

## .layout

```xml
<keyboard xmlns="https://youmo-ime/layout/1" id="my-k17" name="我的17键" family="grouped" based-on="k18" columns="100">
  <defaults kind="letter" text-size="20" width="fill"/>
  <row>
    <key id="r1c1" label="{group:q}" letters="q" shortcut="g18/q"/>              <!-- App 自带的键：名字照旧 -->
    <key id="hjk" label="HJK" letters="hjk" shortcut="my-k17/hjk"/>  <!-- 自己的键：布局 id/键 id -->
  </row>
  <include src="grouped-bottom"/>                                                 <!-- App 的底行 -->
</keyboard>
```

- 从 `new layout` 生成的文件改，不要默写：留下的键保留原来的 `shortcut=`、`send=`、`when=`，用户改过的长按和滑动才跟得上。
- 新键的 `shortcut=` 写「布局 id/键 id」。长按、上下滑、双击、长按列表、角标一律不写：布局只管键的位置、样子和点按打什么，这些写了不起作用，由用户在 App 的 按键 → 按键字符和快捷键 里设。
- 最多 300 个键、300 个点按打出文字的动作。一行键加起来超过整行宽时，App 按比例压窄；超得多时键会太窄，不如分成两行。
- 码表能不能用看它要的键齐不齐：五笔要 A–Y，自然码、仓颉要 A–Z，二笔还要 `;`、`,` 和 `.`；没有 `*` 键也行，只是点不出仓颉、二笔的万能键。缺了键的码表用不了这块键盘，`check` 会说缺哪个。一键多个字母的布局、九键布局也能给码表用，看的是同一条：每个字母都在某个键上。
- 一行的宽度加起来不能超过 `columns=`，用 `width="fill"` 让键平分剩下的。
- `when="…"` 是条件（哪种输入法、什么输入框时才有这个键），删它之前先看懂它管什么：`references/layout-format.md` 的「条件」。26 键里有几个位置是几个键轮流出现的，挪的时候整组一起挪：`shift`、`apostrophe`、`lookup`、`lookup-on`；`enter`、`confirm`；`comma`、`slash`、`at`；`period`、`dot`。
- 四个不能少的键：⌫、回车、空格、地球键（切换输入法）。缺了只是警告，但用户会被困住。
- 合并字母键之后（17 键、14 键这类）只有拼音能用；分组和 App 的 14 键、18 键一样时双拼也能用。`check` 会列出能给谁用。

## 做得好

细节在 `references/design.md`，做之前读一遍。最要紧的：

- 浅色、深色两版都要做、都要看。深色版不是把颜色反过来，回车、弹出的选中格要单独配。
- 字和键面的对比度至少 3，字母键和候选词最好 4.5 以上。背景图上的字要靠键面托住：键面盖一层半透明的底色，或者调暗、模糊图片。
- Shift、退格、空格、回车要一眼认得出，藏了字和图标又没有图片的会被拒收。
- 一个主题一个强调色，用在回车和选中格上。
- 图片、字体、声音只用用户自己的、你画的、或者许可允许再分发的，许可写进 `<meta license>`。不要用别人的角色、商标、照片，用户说「要某某动漫的」时先说明，请他自己给图。

## 导入

安卓版谁都能装；鸿蒙版已在华为应用市场上架（中国大陆，HarmonyOS 6.0 以上的手机），搜「幽默输入法」安装；iPhone 版已在中国大陆以外的 App Store 上架（iOS 15 以上，https://apps.apple.com/app/id6850463436 ），中国大陆还没上架。怎么拿到、有什么不一样：https://github.com/Sraw/youmo-ime/blob/main/docs/platforms.md 。

把文件发到手机上（浏览器下载或聊天软件都行），再打开幽默输入法：

- 主题：外观 → 主题 → 新增主题 → **导入主题文件**，再点它用上。
- 布局：外观 → 布局 → 右下角 ＋ → **导入布局文件**，再点这块键盘选 **用在…** 给输入法打开；数字键盘、符号面板点 **数字键盘用这个** 或 **符号面板用这个**。
- 主题带了按键音：要在 设置 → 声音与振动 里把 **按键音** 启用（默认跟随系统，系统的触摸音关着就不响），**按键音音色** 保持默认的「跟随主题」。
- iPhone 版不画主题的背景图，只用颜色和按键样子：带图的主题也把 `background` 等颜色配好。

**旧版 App**：用了新写法的文件，`pack` 会写上最低版本 `min-app`，更旧的 App 会说要更新、不导入。主题只用老写法时 0.6.0 起都能用；用到贴纸、PNG 或 WebP 图标、按状态换图标（`content`）、深色版背景图、宠物要 0.6.3，站在键盘上面的宠物要 0.7.0，写在部位后面的状态（`picker categories:selected`）要 0.7.1。布局最低 0.6.1；从 26、18、14 键和九键改的、缺了键的、有滑动列的要 0.6.3；注音、乱序17 的要 0.7.3；超过 150 个键或 100 个打出文字的动作、一行超宽、滑动列多于 2 条或一条显示多于 8 项、文件超过 64 KB 的要 0.8.1。用了 0.8.0 加的快捷操作的（`shortcut:symbols`、`shortcut:floating`、`shortcut:tone_1` 这些，见 `references/layout-format.md`）要 0.8.0。用户的 App 比 {{app}} 新时，这份说明仍然能用，新加的写法这里没有：到 https://sraw.github.io/youmo-ime/theme-maker/ 重新下载。

## 查什么看哪里

| 要查 | 看 |
|---|---|
| 主题的属性、选择器、颜色函数、图标名字、大小限制 | `references/theme-format.md` |
| 宠物的帧图、位置、每个动作 | `references/theme-pet.md` |
| 布局的属性、动作、条件、检查规则 | `references/layout-format.md` |
| 配色、背景图、贴纸、宠物、布局怎么做得好看好用 | `references/design.md` |
| 检查说的话是什么意思、怎么改 | `references/problems.md` |
| 网页制作页怎么用（用户想自己接着改） | `references/theme-maker.md`、`references/layout-maker.md` |
| 完整的例子 | `assets/examples/`：三个主题、四个布局 |
