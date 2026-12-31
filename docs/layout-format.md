# 布局格式参考

`.layout` 文件是一块键盘布局：0.6.1 起可以导入 App，换掉自带的字母键盘、数字键盘或符号面板（[设置 · 布局](settings.md#布局)）。一般用[键盘布局页](layout-maker.md)做，不用手写；这一页给想看懂、手改文件的人。主题包 `layouts/` 里的布局是同一种写法（[主题格式](theme-format.md)），区别见文末。

## 文件

- 扩展名 `.layout`，内容是 XML，最大 128 KB（0.8.0 及以前 64 KB）。存成 UTF-8、GBK、UTF-16 都能读（0.8.1 及以前只认 UTF-8），要给别人用的存成 UTF-8。一个文件一块键盘，不带图片、字体、图标文件：图标只能用 App 自带的名字。
- 读得很严：不认识的元素、属性，写错的取值都是错误，App 不导入，键盘布局页在 **问题** 里列出行号。
- 限制：键最多 300 个；显示的字（`label=`）最多 16 个字符；`commit:`（点一下打出一段文字）每个最多 64 个字符，一块最多 300 个。0.8.0 及以前是 150 个键、100 个 `commit:`；用到新上限的布局保存时 `min-app` 自动写成 `0.8.1`，旧版会说需要更新；超过 64 KB 的文件，旧版先看大小，说的是文件太大。这些字符数（还有名字的 24 个）按 UTF-16 数：emoji 和扩展区的生僻字一个算 2 个。手机上最多 100 个导入的布局。
- **布局只管键在哪、什么样、点一下打什么**。长按、上下滑、双击、长按列表、键角小字都在 App 的 **按键 → 按键字符和快捷键** 里设，文件里写了也不起作用（见下面的按键名一节）。

## 一个例子

```xml
<?xml version="1.0" encoding="UTF-8"?>
<keyboard xmlns="https://youmo-ime/layout/1" id="k17" name="17 键" family="grouped" based-on="k18" columns="100">
  <meta author="某人" version="1.0" license="CC0-1.0" min-app="0.6.1" description="H 和 JK 并成一个键"/>
  <defaults kind="letter" text-size="20" width="fill"/>
  <row>
    <key id="r1c1" label="{group:q}" letters="q" shortcut="g18/q"/>   <!-- 从 18 键留下的键：按键名照旧 -->
    …
  </row>
  <row>
    …
    <key id="hjk" label="HJK" letters="hjk" shortcut="k17/hjk"/>   <!-- 新键：名字是 布局id/键id -->
  </row>
  <row>…</row>
  <include src="grouped-bottom"/>                                                       <!-- App 的底行 -->
</keyboard>
```

键盘布局页 **新建** 里的三个示例（17 键、AZERTY、大按键数字键盘）是完整的文件，源码在仓库 `web/theme-maker/examples/layouts/`。

## `<keyboard>`

| 属性 | 必需 | 说明 |
|---|---|---|
| `xmlns` | 是 | `https://youmo-ime/layout/1`。不认识的命名空间提示「这个布局是更新的格式」 |
| `id` | 是 | 布局的身份：`[a-z0-9]+(-[a-z0-9]+)*`，最多 32 个字符。不能和 App 自带的键盘、片段同名（`qwerty`、`k18`、`number`、`grouped-bottom`……），也不能是按键名的前缀 `full`、`luan17`、`g14`、`g18`、`t9`、`zy9`、`zyfull`、`num`、`stroke`、`fn`。同 id 再导入是更新 |
| `name` | 是 | 显示的名字，1–24 个字符。App 里显示「名字（自定义）」 |
| `family` | 是 | 什么键盘：`letters`（26 个字母各一个键）、`grouped`（一个键几个字母，14/18/17 键这样的）、`nine`（九键）、`luan17`（乱序17）、`zhuyin`（注音全键盘，大千排列）、`zhuyin-nine`（注音九键）、`number`（数字键盘）、`symbols`（符号面板）。两种注音的只给拼音用（见下面「注音布局」），乱序17 的只给双拼方案是乱序17 时用（见下面「乱序17 布局」） |
| `based-on` | 是 | 从哪块 App 自带的键盘改来：`qwerty`、`k14`、`k18`、`nine`、`luan17`、`zhuyin`、`zhuyin-nine`、`number`、`symbols`。主题样式和默认快捷键跟它走。底稿是别族的键盘时（比如 `family="grouped"` 却基于 `qwerty`），缺键时提醒对照的、画不出时换回的是本族的键盘（分组 → 18 键）；分组键跟键形有关的默认（14/18 键的键角、18 键 L 的 `:`）也按本族的键盘（分组 → 18 键） |
| `columns` | 否 | 一行多少个单位宽（默认 10，最多 100）；键的 `width=` 按这个单位算。写 `100` 就是按百分比 |
| `on-split` | 否 | 横屏分体时：`split`（行按 `split="halves"` 分成两半）、`side`（默认，整块放在一边）、`none`（不分，占满宽度）。用的人能在 **每个键盘单独设置** 里给这个布局单独选普通还是分体 |
| `preview` | 否 | `off`：按下时不弹气泡 |
| `popups` | 否 | `off`：键不长按弹出（App 自带的数字键盘这样的；导入的布局里写了不起作用，照底稿） |
| `pads` | 只数字键盘 | 管哪几种输入框，空格分开：现在只有 `full`（点 123 进的那种，各种数字框都用它：纯数字、小数、能填负数、数字密码、电话、日期时间），不写也一样。0.6.3 以前的 `digits`、`signed`、`decimal`、`signed-decimal` 和 0.7.0 的 `phone`（电话）、`datetime`（日期时间）照样读，算作 `full`（这些框现在都用这一块数字键盘），网页编辑器提示一句 |
| `arrange` | 否 | 只能是 `rows`（默认） |

## 元素

- **`<meta>`**（可选，写就写在最前面）：`author`、`version`、`license`、`description`（各 1–64 个字符，说明最多 200）和 `min-app`（需要的最低 App 版本，如 `0.6.1`；比手机上的 App 新时拒绝导入）。键盘布局页保存时自动算 `min-app`：用了 `<meta>`、`based-on`、`pads`、行中间的跨行键，或同一个 id 写了几处、只靠所在行的 `when=` 区分的，是 0.6.1；`based-on` 是必需的，所以存下来的文件至少是 0.6.1。缺了 App 那块键盘有的键（见下面「缺键的警告」），或有键在某种情况下什么都不显示的，是 0.6.3（0.6.3 以前的 App 不收）；条件里用了 `table-lookup` 的也是 0.6.3（以前的 App 不认这个开关，整块读不了），照 App 的全键盘做的都会用到它；动作里用了 `shortcut:switch_input_method`、`shortcut:choose_input_method`、`shortcut:select_to_start` 或 `shortcut:select_to_end` 的也是 0.6.3（以前的 App 不认这几个命令，键点了没反应）；有滑动列（`<slot kind="scroll">`）的，和数字键盘上有键做 `panel-lock`（点或长按，比如长按返回）的，也是 0.6.3。展开候选右边一列（主题包的 `expanded-side.xml`）条件里用了 `backspace-top` 的是 0.7.0（以前的 App 不认这个开关，整块读不了；主题包的 `min-app` 跟着变成 0.7.0，以前的 App 不收这个包）；别的键盘布局写了它一直不成立，只给警告，`min-app` 也是 0.7.0（以前的 App 一样读不了）。`family` 是 `zhuyin`、`zhuyin-nine`、`luan17` 的是 0.7.3（以前的 App 不认这几种，不收）。展开候选底栏（主题包的 `expanded-bottom.xml`）是 0.7.3；它的开关 `filter-tones`、`filter-kinds`、`filter-singles` 和动作 `action:filter-singles`、`action:filter-kind`、`action:filter-clear` 写在别的键盘布局里不起作用，保存时给警告。动作里用了 `shortcut:symbols`、`number_pad`、`chaizi`、`full_width`、`punctuation`、`candidate_reading`、`handwriting`、`floating`、`toolbar`、`filter_kind`、`tone_1`…`tone_4` 的是 0.8.0（以前的 App 不认这几个命令，键点了没反应）。
- **`<defaults>`**（可选，`<meta>` 之后第一个）：整块键的默认属性，写法同 `<key>` 的外观和动作属性。行里也可以有自己的 `<defaults>`。
- **`<row>`**：一行。`height`（行高，相对值，默认 1）、`indent`、`end-indent`（两头留空，单位同宽度）、`when=`（满足时才有这一行）、`split="halves"`（分体时分成两半：这一行要有 9 或 10 个键，`split="after"` 的键和空位不算，否则按比例缩小，检查会给警告；分成两半时每个键都按一个字母宽排，不看 `width=`，9 个键时中间那个两边各放一个）或 `split="scale"`（默认：分体时整行按比例缩小）。里面是 `<key>`、`<gap>`、`<slot>`。
- **`<key>`**：一个键，属性见下。里面可以有 `<variant when="…">`（满足条件时换掉几个属性，键不挪位置）。`<popup>` 和 `<menu>` 也读得进，在导入的布局里不起作用，只有 App 自带的键盘用。`<popup>` 是长按列表（`<popup from="list">` 里放 `<item text="…"/>`，可选 `send=`；不写 `from=` 是 `preset`：App 给键上这个字准备的列表，`preset="e"` 改用 e 键的，`transform-punctuation="false"` 时里面的标点不随中英文标点变；`from="list"` 时 `as-is="true"` 让每一项原样打出，不经输入法转成中文标点；`symbols-from=`、`in-row=`、`preview=`、`preview-alt=` 读得进，这一版不起作用），`<menu>` 是长按菜单（里面放 `<item label="…" do="动作"/>`）。
- **`<gap>`**：空位，什么都不画，点了没反应。`width=`、`when=`。
- **`<slot kind="…">`**：App 自己画的一块，`kind=` 必填：`nine-side`（九键左边的符号列）、`symbol-categories`、`symbol-grid`（符号面板的分类栏和符号格子）、`scroll`（滑动列，见下）。App 按 `kind=` 找位置，`id` 随便起。`width=`、`rows=`。没有某个位置时那一块不显示。
- **滑动列 `<slot kind="scroll" list="…">`**：一列能上下（或左右）滑的符号，点一项打出它。里面的内容不写在布局里，由 App 按类别给，用户在「按键字符和快捷键」的「滑动列」里改：`list=` 必填，是 `nine`（九键）、`nine-english`（九键英文）、`number`（数字）、`url`（网址）、`email`（邮箱）之一；在网址、邮箱输入框里，App 自动换成那个框的类别。0.7.0 的 `phone`（电话）、`datetime`（日期时间）照样读，算作 `number`，网页编辑器提示一句（这两类已拿掉，电话、日期时间框用数字键盘和它的 `number` 一类）。`direction=`：`vertical`（默认，竖着滑）或 `horizontal`（横着滑）；`show=`：一屏显示几项，1–20，默认 4（0.8.0 及以前最多 8）；太挤了检查会提醒。只能放在 `letters`、`grouped`、`nine`、`number` 的键盘上，一块最多 10 列（0.8.0 及以前 2 列），放不放得下看实际的宽和高；不能放在 `split="halves"` 的行里（那种行要 9 或 10 个键，列不知道归哪一半），也不能放在片段里。`list=`、`direction=`、`show=` 只有滑动列能写，写在别的位置上是错误。没写 `look=`、`face=` 时按功能键的底画（等于 `look="function" face="keep"`），和九键左列一样。
- **数字键盘的锁**：App 的数字键盘是长按返回锁：`role="back"`、点一下返回的键都带这个长按，不用写（锁上后在同一个 App 里换框、收起再弹出都保持数字键盘，邮箱、网址、密码框除外，详见[键盘](keyboard.md#数字键盘)）。这个键锁着时自动画一把小锁：画在右上角，右上角已经有别的角标（比如上滑的快捷图标）时画在左上角，两个上角都有角标时锁画在左上角、那个角标不画，读屏说「已锁定」。也可以写一个单独的锁键：`role="lock"`、`send="panel-lock"`，图标写 `{lock-icon}`（随锁换开、关）；没写 `role="lock"` 的点了照样锁，但图标和读屏不跟着变，所以要带上。没有锁的数字键盘照样能用，不算缺键。
- **`<include src="grouped-bottom"/>`**：App 的 14/18 键底行。只能引用 App 自带的片段；App 以后改底行，这里跟着变。
- **注音布局**（`family="zhuyin"`、`"zhuyin-nine"`，0.7.3 起）：从 App 的注音全键盘、注音九键改来，只给拼音用（拼音的 **键盘** 选它时按注音打）。注音键写 `send="action:zhuyin"`，打出键上写的那个注音符号（`label=` 就是这个符号，比如 `ㄅ`）；注音九键的组键打键上写的那一组，`label=` 要和 App 的 11 组之一一模一样（比如 `ㄅㄉㄚ`），分组不能改，只能挪位置、改大小、加别的键；声调写 `send="action:tone-1"` 到 `tone-5`（ˉ ˊ ˇ ˋ ˙）；注音九键第 4 行那个打字时是「分词」的键写 `send="action:zhuyin-slot"`。别的键（⌫、回车、地球键、符号键、写死的文字……）和别的布局一样写。
- **乱序17 布局**（`family="luan17"`、`based-on="luan17"`，0.7.3 起）：从 App 的乱序17 改来，只在双拼方案是乱序17 时给双拼用（别的方案下双拼画全键盘，选择留着）。17 个键各发一个字母（`send="h"`，`id` 就写这个字母，键名 `shortcut="luan17/h"` 和 App 的乱序17 同名，长按、滑动、角标在 **按键字符和快捷键** 的乱序17 页一起改），引擎照全键盘双拼读这些字母，所以哪个键是哪些声母、韵母不能改，只能挪位置、改大小、加别的键。App 自带的乱序17 文件自己写的是 `family="letters"`（主题包替换它时也是 `letters`）；`letters` 一族、`based-on="luan17"` 的导入布局照旧是字母键盘（拼音、英文、码表用）。

## `<key>` 的属性

| 属性 | 说明 |
|---|---|
| `id` | 键的 id，1–32 个字符，不能有空格，不能以 `view:` 开头；一块键盘里不重复（各自带 `when=`、同一时刻只出现一个的除外）。`letters` 键盘的 a–z 键 id 就是字母 |
| `label` | 显示的字：文字，或一个绑定（下面）。文字里写 `&#10;` 换行就画成几行：第一行照字号，后面的行是一半大，放不下时一起缩小（比如声母下面写韵母：`label="HP&#10;a ia ua"`）；0.7.0 以前的 App 画成一行 |
| `icon` | App 自带图标的名字（`backspace`、`globe`……）或图标绑定；图标键要写 `a11y=` |
| `a11y` | 读屏念什么 |
| `alt` | 键角的小字。导入的布局里只有 `{sp-hint:q}`（双拼韵母）起作用，别的在 App 里设 |
| `badge` | 键角的小图标 |
| `kind` | `letter`、`function`、`space`、`enter`：主题按它画 |
| `role` | 键的角色，App 按它认键（⌫ 连按、回车随输入框变字）：`shift`、`backspace`、`space`、`enter`、`confirm`（码表打字时的 确定）、`symbols`、`numbers`、`back`、`lang`、`comma`、`period`、`apostrophe`（分词）、`reset`（九键的 重输）、`semicolon`、`star`、`lookup`、`lookup-on`（「拼」键，关着和开着）、`slash`、`at`、`dot`、`domain`（网址、邮箱框里的那几个）、`lock`（数字键盘的锁）、`search`、`emoji`、`emoticon`（表情面板的搜索、表情、颜文字键，自己的布局用不上）。同时也是主题的 `*/角色` 选择器 |
| `width` | 宽度，单位见 `columns=`；`fill` 平分这一行剩下的宽度 |
| `rows` | 往下跨几行（可以在行中间：下面几行跳过它占的那块） |
| `letters` | 分组键的字母（a–z 和 `;`，1–5 个，不重复；可以用空格分行写，如 `"qw er"`） |
| `lean` | 分组键：`on` 按点到的位置偏向组里的那个字母（滑行、纠错用），`off` 不偏 |
| `text-size`、`compact-text-scale`、`text-style`、`face`、`margin`、`class`、`sound` | 字号（dp）、紧凑时的缩放、粗细、画不画键面、键边留不留缝、主题选择器用的 class、按键音的类别 |
| `send` | 点按做什么（动作，下面） |
| `long-press`、`swipe-up`、`swipe-down`、`double-tap` | 长按、上滑、下滑、双击做什么：只有 App 自带的键盘用，导入的布局里写了不起作用；`swipe-axis`、`repeat`（按住连发）、`preview`（按下的气泡开关） |
| `shortcut` | 按键名，下面 |
| `mark` | `false`：不画上下滑的小图标 |
| `split` | `after`：分体时不算进左右两半，跟在前一个键后面 |
| `when` | 满足时才有这个键 |

### 显示的字

`label=` 可以写文字，也可以写一个绑定，按当前的状态显示：

- `{case:x}`：随 Shift 大小写的字母 x；`{root:x}`（码表的字根）、`{alt:x}`（这个字母键现在的长按首选）。
- `{group:qw}`：分组键上的一两个字母（按「中文键盘字母大小写」显示）。三个字母以上的组写文字，如 `label="HJK"`。
- `{sp-keys:qw}`（0.8.1 起，只能写在 `label=` 里）：1–8 个字母，两行：第一行是这几个字母（`QW`），第二行是现在用的双拼方案在这几个键上的声母（zh、ch、sh）和韵母，换了方案跟着换，字多了自动缩小；不在打双拼时只有第一行。用了它的布局 `min-app` 是 0.8.1；更早的 App 认不得这个绑定，导入时说读不进来，不会说要更新。0.8.1 起先看 `min-app`：以后的 App 才有的写法，这时说的是要更新 App。
- `{sp-hint:x}`：只要上面第二行里 x 一个键的那几个，不在打双拼时是空的；`label=`、`alt=` 里都能用。0.8.1 以前认得它，但什么都不显示。
- `{punct:x}`：按标点转换显示的字符；`label=` 里最多四个，`alt=`、`a11y=` 里一个。九键 1（`shortcut="t9/1"`、`send="1"`）的 `{punct:,.?!}` 0.8.1 起在布局有九键的标点列（`nine-side`，或 `list=` 是 `nine`、`nine-english` 的滑动列）时，写出和打出的是这个键长按弹出从左往右的前几个（默认 `：；～`）；没有那一列、或者 `label=` 写成别的，还是打 `，。？！`。
- `{ime-name}`、`{return}`、`{confirm}`、`{comma}`、`{period}`、`{table-extra}`、`{back}`（「返回」）；`{zhuyin-group:n}`、`{nine-letters:n}`。
- 图标绑定（`icon=`、`badge=`）：`{shift-icon}`、`{return-icon}`、`{hold-badge}`、`{lock-icon}`。

### 动作

`send=` 等属性的取值：

| 写法 | 做什么 |
|---|---|
| 一个字符 | 打出这个字符（给输入法当按键打：打中文时 `,` 出来是 `，`，数字会选候选；`，` 这样的中文标点原样打出） |
| `commit:文字` | 直接打出一段文字，中英文下都不变，`commit:,` 一直是 `,`（打中文、正在打字时先上屏第一个候选；打英文时和网址、邮箱这类框里，已经打的字照原样留着；导入时确认框里列出来） |
| `code:U+00E9` | 原样打出这个字符，不随 Shift 变 |
| `sym:名字` | 按一个功能键，只有这些：`BackSpace`、`Return`、`space`、`Escape`、`Clear`（九键的 重输）；小键盘的 `KP_0`…`KP_9`、`KP_Decimal`、`KP_Separator`、`KP_Add`、`KP_Subtract`、`KP_Multiply`、`KP_Divide`、`KP_Equal`。别的名字读得进，键点了没反应 |
| `layout:Text`、`layout:Number`、`layout:Symbol` | 回字母键盘、到数字键盘、到符号面板 |
| `shortcut:名字` | 快捷操作：`select_all`、`copy`、`cut`、`paste`、`undo`、`redo`、`clear`（清空）、`restore`（恢复清空的）、`field_start`、`field_end`（到最前、最后）、`select_to_start`、`select_to_end`（选到最前、最后）、`repeat_commit`（重复上屏）、`cursor_left`、`cursor_right`、`cursor_up`、`cursor_down`（光标移一格；这五个 0.8.1 起认）、`candidate_2`、`candidate_3`（第 2、3 个候选）、`new_line`（换行，从不发送）、`delete_word`（删除前一个词）、`kaomoji`（颜文字）、`clipboard_favorites`（剪贴板收藏）、`switch_language`（中英切换）、`im_pinyin`、`im_shuangpin`、`im_wubi`、`im_cangjie`、`im_ziranma`、`im_erbi`、`im_wubi_pinyin`、`im_stroke`、`im_english`（切到那个输入法）、`one_handed`（单手模式）、`voice_board`（悬浮语音键盘）、`key_sound`、`vibration`（按键音、按键振动开关；从 `candidate_2` 到这里都是 0.8.1 起认）、`swipe_select`、`edit_menu`、`clipboard`、`quick_input`（快速输入）、`emoji`、`voice`、`symbols`（符号面板）、`number_pad`（数字键盘）、`chaizi`（拆字）、`full_width`、`punctuation`、`candidate_reading`（候选词注音）、`handwriting`、`floating`、`toolbar`（展开/收起工具栏）、`panel`（打开 ⋯ 面板）、`filter_kind`（切换笔画/声调筛选）、`singles`（全/单）、`tone_1`、`tone_2`、`tone_3`、`tone_4`（从 `symbols` 到这里都是 0.8.0 起认）、`trad_simp`（简繁）、`choose_keyboard`、`choose_input_method`、`hide_keyboard`、`switch_input_method`、`stroke_h`、`stroke_s`、`stroke_p`、`stroke_n`、`stroke_z`（笔画筛选的横竖撇点折；九键、26 键上都能排一行 `stroke_h`…`stroke_z`、`tone_1`…`tone_4`，打字时点了筛候选，⌫ 先退掉最后点的那个，没在打字时点了没反应）。鸿蒙和 iPhone 0.8.1 起点得动 `shortcut:` 的键，之前点了都没反应；那里没有的命令点了还是没反应，导入时会说：鸿蒙是 `undo`、`redo`，iPhone 是 `undo`、`redo`、`select_all`、`select_to_start`、`select_to_end`、`swipe_select`、`voice`、`voice_board`、`handwriting`、`floating`。（布局动作里 `edit_menu` 是编辑面板、`choose_input_method` 是输入法选择框，滑出一排的菜单只在按键字符和快捷键里设的滑动上） |
| `shortcut:press_z` | 按键：等于点一下那个键，接着正在打的往下打。能写的有 26 个字母 `press_a`…`press_z`，和 `press_u003b`（`;`）、`press_u0027`（`'`）、`press_u002a`（`*`）、`press_u002f`（`/`）；0.8.1 起认 |
| `keypad:N` | 小键盘的数字 N：没在打字时打出 N，正在打字时选第 N 个候选 |
| `caps`、`caps:lock` | Shift、锁定大写 |
| `lang`、`ime-picker`、`quickphrase`、`unicode`、`panel-back`、`panel-lock`、`lookup` | 地球键、换输入法、快速输入、Unicode、面板的返回和锁、查字 |
| `space-long-press`、`begin-selection-swipe`、`move-selection`、`delete-selection` | 长按空格、⌫ 左滑选字时 App 自己用的，读得进，布局里不用写 |
| `picker:Emoji`、`picker:Emoticon`、`picker:Symbol` | 打开表情、颜文字、符号面板 |
| `emoji-search:on`、`emoji-search:off` | 表情面板的搜索打开、关上；自己的布局用不上 |
| `action:名字` | App 自带键盘的键用的：`zhuyin`、`zhuyin-slot`、`tone-1`、`tone-2`、`tone-3`、`tone-4`、`tone-5`（见上面「注音布局」）；笔画键盘的 `stroke-h`、`stroke-s`、`stroke-p`、`stroke-n`、`stroke-z`、`stroke-any`、`stroke-split`、`stroke-clear`、`stroke-zero`；展开候选的 `page-up`、`page-down`、`filter-singles`、`filter-kind`、`filter-clear`。除了注音布局，自己的布局用不上 |
| `newline` | 换行：能写多行的框里打一个换行，聊天框里回车是「发送」时也不发送；只能写一行的框里和回车一样（App 的回车长按菜单第一格；0.7.3 起认，以前的 App 不显示这一格） |

### 按键名

`shortcut=` 是键的名字。长按、上下滑、键角小字都按名字取，用户在 App 的 **按键 → 按键字符和快捷键** 里也按名字改：

- **文件里写的长按、滑动、双击、角标一律不起作用**（`long-press=`、`swipe-up=`、`swipe-down=`、`double-tap=`、`alt=`、`<popup>`、`<menu>`、`popups=`），键叫什么名字都一样；检查提醒一句「长按和滑动请在 App 里设」，不算错误。例外只有双拼字母键角上的韵母（`alt="{sp-hint:q}"`），那是显示的字，照画。⇧ 双击锁大写、返回键长按锁数字键盘跟着 `role=` 和点一下做什么走，不用写。
- 和 App 自带的键同名（`full/a`、`g18/we`、`t9/2`、`num/5`、`fn/backspace`……）：长按、滑动、角标就是 App 那个键的，用户改一处两块键盘都变；它的字母分组也要和 App 那个键的一样，写了别的字母时长按仍按 App 那个键的字母（检查给警告，要用这些字母就给它起个自己的名字）。从 App 自带的键盘改来时，留下的键保留原来的名字。
- 自己的新键写 `布局 id/键 id`（`k17/hjk`）：名字末尾就是它打的那个字母的（`k17/q` 打 q），长按、滑动、角标默认和 App 里同一个字母的键一样；字母分组键按它的字母给长按列表；别的键默认没有。都能在 App 里改。新名字必须带 `/`，`/` 前面不能是 App 的前缀（`full`、`luan17`、`g14`、`g18`、`t9`、`zy9`、`zyfull`、`num`、`stroke`、`fn`；以前存下的布局用到 `luan17`、`stroke` 照常能用，只是重新导入时不收）。
- 0.8.0 及以前，自己起名的键写的长按、滑动起作用。升级到 0.8.1（或恢复 0.8.0 的备份）时，App 把手机上布局里写的、你没改过的那些存进自己的设置，只存一次。存不进去、升级后就没有的：没有 `shortcut=` 的键上写的（App 里也设不了，要给键起名）；`long-press=` 写的命令、`<menu>`；`double-tap=`；滑动里 App 设置没有的动作。布局特别多、写的特别满时（两样设置各最多 128 KB，留 16 KB 给你自己改），正在用的先存，放不下的不存。
- 不写名字的键没有长按、滑动的设置（检查给警告；底稿里同 id 的键也没名字的不警告，比如数字键盘的 `+ - * /`）。

### 条件 `when=`

空格分开的几项都满足才算；逗号加空格（`, `）分开的几组满足一组就算；`!` 取反。带值的写 `名字=值`，几个值用 `|` 分开：

- 带值（只写名字不写值表示「有任何值」）：`ime`（`pinyin`、`shuangpin`、`english`、`table`……）、`scheme`（双拼方案）、`scheme-types`（双拼方案要的键，如 `semicolon`）、`table`、`table-extra`（码表要的额外键：`semicolon`、`star`，五笔、五笔拼音整句连打时的 `apostrophe`）、`field`（`url`、`email`……）、`pad`（数字键盘的那种：`full`；以前的 `digits`、`signed`、`decimal`、`signed-decimal`、`phone`、`datetime` 照样读，但不再有这几种，写着它们的键不显示，网页编辑器提示一句）、`action`。
- `split-side=`（`left`、`right`）只在分体后的半边用，`on-split="split"` 的键盘里写它是错误。
- 开关：`roots`（码表显示字根且没按 ⇧：按着 ⇧ 时字母键打字母本身，写 `when="roots"` 的键和变体这时不显示）、`compact`、`landscape`、`split`、`floating`、`one-handed`、`voice`、`hold-voice`、`lang-key`、`composing`、`looking-up`、`table-lookup`（当前码表把拼音反查放在查字键上：二笔、仓颉、自然码等有，五笔、五笔拼音没有，0.6.3 起认）、`shifted`、`caps-lock`、`backspace-top`（只在展开候选右边那一列成立：打开它的那块键盘 ⌫ 在最上一行，比如九键；只有主题包的 `layouts/expanded-side.xml` 用得上，写在别的键盘布局里一直不成立，保存时给警告；0.7.0 起认）、`filter-tones`（展开候选底栏这时显示声调，不显示笔画）、`filter-kinds`（底栏有 **调/笔** 键：拼音和码表有，笔画没有，打的就是笔画；0.8.0 及以前码表也没有）、`filter-strokes`（底栏有声调或笔画键：0.8.1 起总是成立；以前笔画输入法不成立）、`filter-singles`（底栏的 **单** 点上了；这四个只在 `expanded-bottom.xml` 里成立，0.7.3 起认；底栏里 `composing` 是正在打字、不是联想，联想时 App 自带的底栏一个键都不显示）。

例：AZERTY 的 `;` 键 `when="ime=shuangpin scheme-types=semicolon, table-extra=semicolon"`；App 的数字键盘里只在完整的那种出现的 `=` 键 `when="pad=full"`；App 的全键盘左下角，码表里有反查时是「拼」键 `when="table table-lookup !looking-up"`，没有时是 ⇧ `when="!table !composing, table !table-lookup"`。

## 检查什么

导入和网页保存时都查一遍。只有下面这些是**错误**（导入不了、存不了），别的都是警告，照样能用。

**错误**：
- 读不了：不是这种 XML、写了不认识的元素或属性、值不对；画成图标的键没写 `a11y=`（读屏念不出）；要求的 App 版本（`min-app`）比手机上的新。
- 身份：`id`、`name`、`family`、`based-on` 不合规（见上面的属性表）；App 没有这块底稿。
- 上限：文件超过 128 KB、超过 300 个键、键上的字超过 16 个、一次打出的文字超过 64 个、`commit:` 超过 300 个。
- 排不下：在各种屏幕宽度、横竖、紧凑、分体、输入框、这块能用的输入法（双拼排自然码、小鹤、微软三种方案，码表排要 `;`、要 `*` 两种）、数字键盘的每种输入框下各排一遍，横屏还在最矮的键盘高度（144 dp）下排一遍：哪一种排不下（一行除了缩进没有地方放键、跨行的键和下面的键撞上、同一时刻两个键同 id）。
- 字母分组的样子：每键 1–5 个字母（a–z 和 `;`，一个键里不重复），最多 30 组。
- 安全：名字、`<meta>`、键的 id 和名字（`shortcut=`）或要打出的文字里有看不见的字符（控制字符、方向字符、零宽字符、换行）；字母键和空格上用了底稿同一个键没有的命令（`shortcut:`、`lang` 这类，或功能键的按键名）；`layout:` 切到 Text、Number、Symbol 以外的面板；按键名用了 App 的前缀（`full/`、`g18/` 这样）App 却没有这个键；`<include>` 引用 App 没有的片段。

**缺键的警告**：拿 App 自带的那块（底稿）比，缺了什么就说什么、会怎样，每样只说一次。缺键的布局照样导入、照样画出来，也照样能从备份恢复。
| 缺的 | 会怎样 |
|---|---|
| ⌫ | 删不了字，打拼音时打错的字母去不掉（不在打字时可以用工具栏的文本编辑面板删） |
| 回车 | 换不了行，也按不了发送、搜索 |
| 返回键（数字键盘的 `role="back"`、符号面板的 `send="panel-back"`） | 回字母键盘要收起键盘再点输入框；数字输入框里一直是这块数字键盘 |
| 地球键 | 换输入法要把 **长按空格** 设成切换输入法（也没有空格时这条路也没有，两样合成一条说） |
| 空格（`letters`、`grouped`）、Shift（`letters`） | 打不出空格、大写。九键不查空格：缺了照样画，不提醒 |
| 数字键（`nine` 的 0–9，按 id 比） | 这块键盘上打不出 |
| 数字键盘的 0–9（按键打出的字比，id 随便） | 数字输入框里键盘直接是这块，打不出 |
| 字母（`letters` 的 a–z 按 id 比；`grouped` 是没在任何键上的字母，ü 用 v） | 那几个字母打不出（密码框里也用这块键盘）；分组键盘照样用自己的分组 |
| 乱序17 的字母（`luan17`：h s z b x m l d y w j n c q g f t 按 id 比） | 那几个键上的音打不出 |
| 注音（`zhuyin`、`zhuyin-nine`：按键打出的注音符号和声调比，长按列表里的也算，id 随便；注音九键的一组算一项。注音全键盘不查数字键，它的数字行是注音和声调） | 那几个注音、声调打不出 |
| 位置 `nine-side`、`symbol-categories`、`symbol-grid` | 九键左列不显示；符号面板没有分类，或者没有符号可选 |

`scroll`（滑动列）不算缺：App 的数字键盘有一列，自己的数字键盘没有也不提醒。滑动列也不顶替 `nine-side`：九键上要左列，还是写 `nine-side`。

**别的警告**：有键在某种情况下什么都不显示；数字键盘上有键打出字母（数字输入框多半不收字母）；没有去数字键盘或符号面板的键；写了长按、滑动、双击、角标、长按列表（不起作用，在 App 里设，几个键写了合成一条说）；一行的键加起来比整行宽（App 按比例压窄到放得下，缩进也一起压；0.8.0 及以前这是错误，所以这样的布局 `min-app` 写成 `0.8.1`）；用了 App 自带键的名字、字母分组却和那个键不同（长按按 App 那个键的字母）；底稿是 App 键盘时写的 `popups="off"`（不起作用，照底稿弹出）；键宽不到整行的 1/20（10 列时是半个单位）；有 `commit:`；按当前主题会画成空白的键；没有名字的键；`<gap>` 上写了 `look=`、`class=`；数字键盘、符号面板底排左边两格不是符号键 / 数字键和返回键（和字母键盘的 **符**、**123** 同位）；数字键盘缺 `-` 或 `.`（各种数字框都用它，数字框里打不出来；有滑动列的，列显示的那一类的默认项也算打得出，比如 `list="nine"` 的列没有 `-`）；滑动列太挤（在某种排法下一项沿滑动方向不到 20 dp：减少 `show=` 或加宽）；`on-split="split"` 的键盘里 `split="halves"` 的行在某种情况下（比如某个输入法多出的键）不是 9 或 10 个键，分体时只能整行缩小。

哪些输入法能用：`letters` 给拼音、双拼、英文、码表（布局上要有那个码表打字用的每个键，见下表）；`nine` 给拼音、双拼、英文（九键），也给码表（0.8.1 起，要求同 `letters`）；`grouped` 给拼音，也给码表（0.8.1 起，要求同 `letters`）和双拼（0.8.1 起按自己的分组打；要求双拼方案用的键都在布局上：a–z 每个字母，微软还要 `;`；键多键少不限，同一个键上字母越多重码越多；0.8.0 及以前只有分组和 App 的 14 键或 18 键一样时双拼能用；乱序17 有自己的键盘，用不了）；`number`、`symbols` 不属于哪个输入法，当数字键盘和符号面板用。

每个码表要的键：

| 码表 | 要的键 |
| --- | --- |
| 五笔、五笔拼音 | a–y |
| 自然码 | a–z |
| 仓颉 | a–z |
| 二笔 | a–z、`;`、`,`、`.` |

键点按打它们才算：`send="c"`，或「按键 `;`」（`shortcut:press_u003b`），`when=` 里写 `table-extra=` 的也算；滑动、长按打出的不算，在 **按键字符和快捷键** 里自己设的也不算。「用在…」里每个码表各一行，键不全的那一行是灰的，写着缺哪个键；检查、导入页也说缺什么。九键和分组键盘的布局也算（0.8.1 起）。仓颉和二笔的万能键 `*` 不算要的键：布局上没有 `*` 键照样能用，只是在那块键盘上点不出万能键。二笔有些编码里的 `/` 和 `'`，App 自己的键盘上也没有键，不算缺。

主题包里带的键盘布局导入主题时转成自定义布局，规矩和上面一样：缺键只提醒、照样转（0.6.3 起；0.6.1、0.6.2 不转缺键的那块，这样的布局写 `min-app="0.6.3"`）。主题包里替换 App 键盘的注音、注音九键、手写和分组底排片段不是自定义布局，缺了 App 那块必需的键照旧不用，画 App 自带的。

## 主题怎么画它

布局只管键的位置和做什么，样子由主题定。主题里通用的选择器（`key`、`key.letter`、`[role=enter]`、`*/enter`、键的 `class=`）照样生效；按键盘写的（`k17/hjk`、`@keyboard=k17`）按布局的 id 写。App 自带的注音全键盘的键带着 `initial`、`medial`、`final`、`tone`（注音九键只有声调键带 `tone`），自己写注音布局时照样写上，主题的 `zhuyin/*.initial` 这类规则才选得中。

## 和主题包里的 `layouts/` 的区别

主题包里的布局按 App 自带键盘的 id 起名（`k18.xml`），用来顶替那块键盘；`.layout` 有自己的 id，是多出来的一块，用户选了才用。写法、检查是同一套。
