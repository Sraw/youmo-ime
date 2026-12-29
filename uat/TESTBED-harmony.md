# 鸿蒙输入测试台（`harmony-testbed/`）

安卓 `:testbed`（[TESTBED.md](TESTBED.md)）的鸿蒙版：一个独立的 ArkTS 工程，包名 `io.github.sraw.youmo.testbed`，
应用名「输入测试台」，不进发布包，和 `harmony/` 的 App 互不依赖。未签名，模拟器直接装；真机要签名（没做）。

## 编译、安装、打开

```sh
D=/Applications/DevEco-Studio.app/Contents
export DEVECO_SDK_HOME=$D/sdk PATH=$D/tools/node/bin:$D/tools/ohpm/bin:$PATH
cd harmony-testbed && ohpm install && $D/tools/hvigor/bin/hvigorw assembleHap --mode module -p module=entry@default \
  -p product=default -p buildMode=debug --no-daemon      # → entry/build/default/outputs/default/entry-default-unsigned.hap
hdc install -r entry/build/default/outputs/default/entry-default-unsigned.hap
hdc shell aa start -a EntryAbility -b io.github.sraw.youmo.testbed                    # 页面列表
hdc shell aa start -a EntryAbility -b io.github.sraw.youmo.testbed --ps page types    # 直接到某一页（开着时也换页）
```

uat.py 的鸿蒙驱动：`d.testbed("types", "url")` 没装就装上面那个 HAP，给了框就先停掉测试台、清掉 hilog（每次从空页面开始），打开这一页、点这个框，之后 `d.field_text()`
读的就是它（按 id 从 `uitest dumpLayout` 读；网页的框读事件记录里最后一个 `web_input` 的 `value`）；`d.testbed_log(field=None)` 是事件（见下），从上次 `hilog -r` 起，旧的在前。

## 事件记录

每页底下「事件记录」是这一页的事件，新的在上面；同样的事件打到 hilog，domain 0x7357、tag `Testbed`，一行一个 JSON：
`hdc shell "hilog -x | grep 'Testbed: {'"`。字段：`page` `field` `event` `t`，再看事件：

- `text`：`text`（变化后）、`before`（变化前）、`preview`（输入法的预上屏文字，ArkUI 的 PreviewText，没有时不写）
- `selection`：`selStart` `selEnd`；`focus`：`focused`；`action`：`enterKey`（回车动作 EnterKeyType 的值）
- `app`：应用自己做的（改写文字、补全、失焦/聚焦、attach/detach），`text` 是做了什么；`send`：聊天发出去的那句
- `filtered`：inputFilter 滤掉的字
- 密码框只记长度：`length`、`detail` 里是之前的长度
- 网页的框：`web_input`（`value` `inputType` `composing`）、`web_compositionstart/end`、`web_focus/blur`、`web_key`、`web_submit`；密码框只有 `length`

## 页面

### `types` 输入类型

| id | 测什么 |
|---|---|
| `text` | Normal |
| `number` `decimal` `phone` | Number、NUMBER_DECIMAL、PhoneNumber |
| `email` `url` | Email、URL（回车 Go） |
| `user_name` | USER_NAME |
| `pw` `pw_new` `pw_number` | Password、NEW_PASSWORD、NUMBER_PASSWORD（只记长度） |
| `otp` | ONE_TIME_CODE |
| `multiline` | TextArea（回车换行） |

### `enter` 回车动作

`ime_go` `ime_search` `ime_send` `ime_next` `ime_previous` `ime_done` `ime_newline`：单行框，enterKeyType 各不同，回车记一条 `action`。
ArkUI 回车只结束编辑、不挪焦点，`ime_next`、`ime_previous` 像应用那样在 onSubmit 里 `requestFocus` 对方（记一条 `app`），键盘留着。

### `limits` 长度和过滤

`max10`（maxLength 10）、`no_digits`（inputFilter 不许数字）、`han_only`（inputFilter 只许汉字：拼音字母在码行里不进框才对）。

### `behavior` 应用行为

| id | 测什么 |
|---|---|
| `address` | 像浏览器地址栏：URL 类型，打的字是 `www.baidu.com`、`www.bilibili.com`、`github.com`、`example.com/中文路径` 的开头就补全，补上的部分选中（设好文字 100 ms 后再选中：同一帧选的会被设文字放到末尾的光标盖掉）；按打的字比长短，退格不补 |
| `upper` | 应用把字母改成大写（改写时拼音在码行里不该被冲掉） |
| `phone_format` | 手机号改成 3-4-4 加空格 |
| `settext_echo` | 每次变化应用把同样的文字再设一次 |
| `refocus` | 按钮「失焦 2 秒再聚焦」（`refocus_go`）；「移走再放回」（`refocus_remove`）把框拿掉 1 秒再放回 |
| `dialog_field` | 按钮「对话框」（`open_dialog`）打开的 CustomDialog 里的框 |
| `sheet_field` | 按钮「半模态」（`open_sheet`）打开的 bindSheet 里的框 |

### `chat` 聊天

`chat_clear`（回车发送，应用把状态变量设成空）、`chat_send`（旁边的「发送」按钮）、`chat_delete`（回车发送，用
`controller.deleteText()` 清空）、`chat_area`（多行框回车发送）。三个框都 `keepEditableState()`，像聊天应用那样发完不收键盘
（ArkUI 单行框回车默认结束编辑、收键盘）。发出去的在上面的列表里。

### `web` 网页（Web 组件，rawfile 里的 `web.html`，不联网）

`w_text` `w_url` `w_email` `w_search` `w_number` `w_tel` `w_password` `w_textarea` `w_editable`（contenteditable）
`w_rewrite`（JS 在 input 里转大写）`w_form_input`（表单回车提交后清空，清空记一条 `web_input`）。整个网页在 layout 里是一个节点（`web`），
网页加载完记一条 `web_rects`（每个框的 CSS px 位置和 `dpr`），驱动按它点框（`HarmonyDriver._web_place`）。

### `custom` 自绘框（像终端）

`terminal`：一块 Text，点一下用 `inputMethod.getController().attach(true, …)` 叫出键盘（attach 之后才注册回调：之前 `on()` 会抛「client detached」），`insertText`、`deleteLeft`、
`sendFunctionKey`（回车）由应用自己收；没有 composing、读不到周围文字。`terminal_detach` 收起。

### `quiet` 不叫键盘的框

`quiet`：`enableKeyboardOnFocus(false)`，`quiet_focus` 按钮给它焦点时不叫键盘（输入法只收到 inputStart，没有 keyboardShow），手指点它照常出来。
`quiet_attach`：`attach(false, …)`；`quiet_detach` 收起。`own_keys`：`customKeyboard`，应用自己的键盘。
网页的 `w_script` 按钮在 6 秒后由 JS 给 `w_text` 焦点。

## 没做的

- 真机签名；横屏全屏视频弹幕框（安卓 `VideoActivity`）；共用 id 的框；文字状态读取（鸿蒙读 layout 就有框的文字，选区和 composing 看事件记录）。
