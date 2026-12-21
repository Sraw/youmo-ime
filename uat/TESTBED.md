# 输入测试台（`:testbed`）

一个独立的测试用 App（`org.fcitx.fcitx5.android.testbed`，应用名「输入测试台」），把各种输入框和各种应用行为
集中在一起，模拟器和真机测试都用它。不进发布包，app 也不依赖它。minSdk 29，Android 10 能用（不像测试页的
WebView shell 要 API 34）。只用框架自带的 View，没有任何库。

## 安装

```sh
./gradlew :testbed:installDebug          # 装到 ANDROID_SERIAL 那台；多台时先 export ANDROID_SERIAL=emulator-5556
```

`uat.py` 用到测试台时，设备上没装（模拟器从不带它的只读快照起）就自己装 `testbed/build/outputs/apk/debug` 下最新的 APK，
不用手装；改了测试台以后先 `./gradlew :testbed:assembleDebug` 重新构建（已经装了旧版的设备用上面的 `installDebug` 覆盖）。

debug 和 release 两个包的包名相同、签名不同：交替安装前先 `adb uninstall org.fcitx.fcitx5.android.testbed`。

模拟器的 clean 快照（`uat/tools/avd.sh`）里没有它：`uat.py up` 起的是只读快照，每次起来都要再装一次（几秒）。
要省这一步可以重做快照时把它装进去（在 avd.sh 装 WebView shell 的地方加一行 `adb install`），目前没这么做。

## 打开

```sh
adb shell am start -n org.fcitx.fcitx5.android.testbed/.MainActivity                    # 首页：所有页面的列表
adb shell am start -n org.fcitx.fcitx5.android.testbed/.MainActivity --es page behavior  # 直接打开某一页
```

脚本里：`d.testbed("behavior")`。每个原生输入框的 resource id 就是下表里的名字
（`org.fcitx.fcitx5.android.testbed:id/<名字>`），hint 写着它测什么，contentDescription 是「名字：测什么」，
`d.find(rid=…)` 或按 desc 都能找到。

## 事件记录和状态读取

- 每页底部的「事件记录 ▲」点开是这一页的事件，新的在上面：文本变化（前后内容）、选区变化、编辑动作
  （onEditorAction 的 actionId，`keyAction` 是按键的按下 0 / 抬起 1，-1 是输入法的动作）、焦点变化、按键（onKeyDown）、
  每一次新的 InputConnection（`connection`，即一次重启输入）、应用自己做的事（`app`）。
  密码类的框只记长度（`length`、`beforeLength`），不记内容。
- 同样的事件打到 logcat，tag `Testbed`，每行一个 JSON：`adb logcat -s Testbed:I`。字段有 `page` `field`
  `event`（text/selection/focus/action/key/app/web_*）`t`，text 和 selection 事件带上 `text` `before`
  `selStart` `selEnd` `compStart` `compEnd`（composing 区间，没有时是 -1）、`batch`（输入法批量编辑的深度）、
  `connections`（到此为止建过几个 InputConnection）。
- **状态读取**（debug 包才有）：

  ```sh
  adb shell content query --uri content://org.fcitx.fcitx5.android.testbed.state
  # Row: 0 json=[{"name":"chat_clear","text":"你好","selStart":2,"selEnd":2,"compStart":-1,"compEnd":-1,"focused":true,...},...]
  ```

  脚本里 `d.testbed_state()` 返回 `{名字: {...}}`，当前页（和开着的对话框）的原生框都在里面；有框在批量编辑中途
  （`batch` > 0）时它最多读 10 次、每次之间等 0.1 秒（加上每次 adb 往返，一般共 1.5–3 秒），还不行就报 Blocked。
  批量编辑中途换框时，旧连接关闭会把 `batch` 清零。判断重复上屏、丢字
  就比它的 `text` 和 composing 区间。这个 ContentProvider 是导出的（`content` 命令以 shell 身份调用），但只回答
  shell（uid 除以 100000 的余数是 2000，任何用户）和 root，别的 App 调用一律 SecurityException，所以不会给其他 App 开读取输入的口子；release 包里没有它。
- WebView 页的框不在状态里：它们的事件经 `console.log` 进事件记录和 logcat（`web_input` `web_selection` 等，
  `value` 是框的内容；密码框只记长度：`length`，`value` 写成「N 个字（密码只记长度）」）。

## 页面

### `types` 普通 EditText 输入类型

| id | 测什么 |
|---|---|
| `text` | 普通文本 |
| `multiline` | 多行（MULTI_LINE，回车换行） |
| `short_message` | 短消息，imeOptions=actionSend |
| `cap_chars` `cap_words` `cap_sentences` | 自动大写：全部 / 单词首字母 / 句首 |
| `no_suggestions` | NO_SUGGESTIONS |
| `email` `uri` `person_name` | 邮箱、网址、人名 |
| `postal` | 邮编/地址（Android 没有邮编类型，用 POSTAL_ADDRESS） |
| `number` `signed` `decimal` `phone` | 数字、带符号、小数、电话 |
| `date` `time` `datetime` | 日期、时间、日期时间 |
| `pw_text` `pw_number` `pw_web` `pw_visible` | 四种密码 |
| `no_learning` | IME_FLAG_NO_PERSONALIZED_LEARNING |
| `no_extract` | IME_FLAG_NO_EXTRACT_UI |
| `auto_correct` | TYPE_TEXT_FLAG_AUTO_CORRECT |

### `ime` imeOptions 和焦点

| id | 测什么 |
|---|---|
| `ime_go` `ime_search` `ime_send` `ime_next` `ime_previous` `ime_done` `ime_none` | 各种回车动作 |
| `chain_1` `chain_2` `chain_3` | next/previous 来回跳（带 NAVIGATE_NEXT/PREVIOUS 标志） |
| `with_hint` | 有 hint |
| `initial_text` | 有初始文字 |
| `preselected` | 预先选中第 2–4 个字 |
| `max10` | maxLength=10 |

### `behavior` 模拟应用行为（语音和输入状态机的测试靠它）

| id | 测什么 |
|---|---|
| `chat_clear` | 发送/回车后 `text.clear()`：清空，不重启输入 |
| `chat_settext` | 发送后 `setText("")`：框架自己会让输入法重新开始。实测 Android 10 建一个新的 InputConnection（记录里有一次 `connection`）；Android 16 走 `invalidateInput`，不建新的，记录里看不到 `connection` |
| `chat_restart` | 发送后 `setText("")` 再显式 `restartInput`（Android 10 上记录里有两次 `connection`：setText 一次，restartInput 一次） |
| `chat_naive` | 粗糙的应用：回车的按下和抬起都当一次发送（清两次）。别的聊天框只在输入法的动作或按下时处理一次，抬起吞掉 |
| `chat_hide` | 发送后清空并收起键盘 |
| `finish_composing` | 搜索框：每次文本变化应用就 `clearComposingText()`（同步） |
| `finish_composing_async` | 同上，但用 `post{}` 异步去掉 composing |
| `phone_format` | TextWatcher 把手机号改成 3-4-4 加空格 |
| `upper` | TextWatcher 把所有小写字母改成大写 |
| `interval` `timed` | 按钮开始/停止：每隔 `interval` 秒（1–3600 秒）对 `timed` `setText(原文+"#")` 或 `setSelection(0)` |
| `restart_target` | 按钮点一下对它 `restartInput` |
| `no_digits` | InputFilter 不让输入数字 |
| `null_extracted` | `getExtractedText`（和 API 33 的 `takeSnapshot`）返回 null。注意：幽默输入法只在横屏全屏提取时才读 extracted，竖屏下这个框看不出区别 |
| `null_before` | 光标前读不到：`getTextBeforeCursor`、API 31 的 `getSurroundingText`、API 33 的 `takeSnapshot` 都返回 null，EditorInfo 里也不带初始周围文字（API 30 起框架会把它放进 EditorInfo） |
| `terminal` | 像 Termux 的自绘 View：`onCheckIsTextEditor`，TYPE_NULL + NO_FULLSCREEN，`BaseInputConnection`；点一下弹键盘；按下/抬起都记 key 事件，收到的字放在状态的 `text` 里 |
| `shared`（`shared_a` `shared_b`） | 两个框共用一个 View id；状态里按名字分开。转屏后系统按 id 恢复，两个框会恢复成同一段文字 |
| `settext_echo` | TextWatcher 里每次变化都 `setText(同样的文字)` 并把光标放回末尾 |
| `no_id_a` `no_id_b` | 不设 View id（`NO_ID`）的两个框，按 contentDescription 找 |
| `dialog_field` | 按钮打开的 AlertDialog 里的框（对话框关掉后它不再出现在状态里） |
| `sheet_field` | 按钮打开的底部弹出层（贴底的 Dialog）里的框 |
| `landscape_extract` | 不带 noExtractUi：先转横屏再点，测全屏提取模式 |
| `bottom` | 内容最底部（上面有一大段空白），键盘弹出会挡住或要页面跟着滚 |

### `webview` WebView

assets 里的本地 `web.html`，不访问网络。框的 id：`w_text` `w_search` `w_email` `w_number` `w_tel` `w_url`
`w_password` `w_textarea` `w_editable`（contenteditable）、`w_form_input`（表单回车提交后清空）、`w_rewrite`
（JS 在 input 事件里转大写）、`w_noauto`（autocomplete=off）、`w_moveselect`（每次输入 JS 把光标移到开头）。
一页里多个框，用来测 WebView 共用 fieldId（这个 WebView 没设 id，`fieldId` 是 -1）。网页上方的按钮「restartInput（网页）」对
WebView `restartInput`：输入法收到同一个框的新 EditorInfo（`restarting` 为真）。

### `switch` 切换场景

`switch_a` `switch_b` 两个框；按钮「2 秒后把焦点切到另一个框」（测说着话换框）；按钮「2 秒后跳到另一个
Activity，再自动回来」（另一个 Activity 停 2 秒自己 finish）。

### `form` 表单：跨框保持数字键盘

| id | 测什么 |
|---|---|
| `form_text` `form_text2` `form_text3` | 普通文本（`form_text` 的提示是「请录入数字」），带 IME_ACTION_NEXT 和 NAVIGATE_NEXT，回车是 →\| |
| `form_amount` | 小数（NUMBER + DECIMAL），也带 →\|，夹在普通框中间 |
| `form_default` | 多行文本（没设 `inputType` 的 EditText 就是这个类型） |
| `form_email` | 邮箱 |
| `form_note` | 多行 |

点了 123 以后按 →| 一路走、再手点邮箱和后面的框，看数字键盘在哪些框保持（PAN-39、PAN-40、PAN-42）。

### `chat` 聊天：贴着键盘的输入框和「发送」

像聊天 App：上面一屏聊天记录，最底下一行贴着键盘（这一页的「事件记录」在顶上，不在底下）。

| id | 测什么 |
|---|---|
| `chat_input` | 底部输入框（imeOptions=actionSend），这一行 36 dp 高 |
| `chat_send` | 输入框右边 96 dp 宽的「发送」，正好在键盘上沿右头的宠物底下；点一下记一条 `send` 事件（`field` 是 `chat_send`） |
| `chat_lines_send` | 多行短消息框，imeOptions=actionSend（多行 EditText 自己加上 IME_FLAG_NO_ENTER_ACTION，回车换行，和系统短信应用一样）；执行「发送」时清空，`action` 事件 `actionId=4` |
| `chat_lines_key` | 多行短消息框，没声明动作（回车换行）；收到不带 FLAG_SOFT_KEYBOARD、没按 Shift 的回车键（实体键盘的回车）时记一条 `send` 事件（`text` 是发出去的字）并清空，像只认实体键盘回车发送的聊天应用；软键盘的回车照样换行 |
| `chat_note` | 输入行正上方、也贴着键盘的右对齐多行框（矮，内边距 4 dp）：点进去光标在右头，宠物身下（MN-40 让宠物变淡用） |

按钮「「发送」被遮挡时不接触摸（filterTouchesWhenObscured）」开关「发送」的 `filterTouchesWhenObscured`，`send` 事件的 `detail` 里写着当时开没开。

定时任务和延时动作跟着页面走：换页或 Activity 销毁时取消，开着的对话框也一起关掉。转屏后仍停在原来的页面；在页面里按返回回到页面列表。

### `login` 登录：标了自动填充提示的用户名和密码

| id | 测什么 |
|---|---|
| `login_user` | 用户名框，`autofillHints=username`：密码管理器（模拟器上用 autofill-dummy）在这里给出账号建议 |
| `login_password` | 密码框（textPassword），`autofillHints=password` |
| `login_retry` | 密码框，回车（完成）当作密码输错：应用 `setText("")` 清空，等着重输 |
| `login_show` | 密码框，上方的「显示密码」按钮用 `setInputType` 在 0x81（密码）和 0x91（可见密码）之间切换，每次重启输入；显示时按钮写「隐藏密码」 |

### `search` 搜索框和自动补全：控件自己定的输入类型

| id | 测什么 |
|---|---|
| `autocomplete` | AutoCompleteTextView（下拉补全 the、then、hello 等，打两个字母出）：控件自己加 AUTO_COMPLETE，inputType `0x30001` |
| `search_framework` | 系统的 SearchView（`android.widget`）里的输入框（id 换成了这个）：控件定死 AUTO_COMPLETE + NO_SUGGESTIONS，`0x90001` |
| `search_appcompat` | appcompat SearchView 的写法（`abc_search_view.xml` 的 `text\|textAutoComplete\|textNoSuggestions`、actionSearch）放在普通框上：测试台不带库 |

前两个不是 `TbEdit`：状态读取里有 `text`、选区、composing、`focused`、`inputType`，`batch` 总是 0、没有 `connections`；事件记录只记文本变化。

### `VideoActivity` 横屏全屏视频和底部弹幕框（另一个 Activity，不在页面列表里）

Android 11（API 30）起才有（藏系统栏、读 IME 高度用的 API；Android 10 上框不跟着键盘动）。像 B 站横屏全屏看视频发弹幕：固定横屏（`upright` 时竖屏），状态栏和导航条藏起来，画进挖孔区；底部一条弹幕框 `video_input`
（NO_EXTRACT_UI | NO_FULLSCREEN，actionSend），按输入法的 IME 高度往上挪。

```sh
adb shell am start -n org.fcitx.fcitx5.android.testbed/.VideoActivity               # 跟着每一次 IME 高度
adb shell am start -n org.fcitx.fcitx5.android.testbed/.VideoActivity --es mode once # 一次弹出只取第一次报的高度
adb shell am start -n org.fcitx.fcitx5.android.testbed/.VideoActivity --ez upright true # 竖着（像藏起状态栏的浏览器，LS-80）；再加 --ez light true 是白底
```

每次 IME 高度变化记一条 `video_input` 的 `ime` 事件（`bottom` 是 IME 高度 px，`visible`，`barAt` 是框实际挪的高度）。
`once` 模式下键盘弹出后又长高，框会被盖住（LS-55）。

## 没做的

- Compose 页（BasicTextField / TextField）：仓库没有任何 Compose 依赖，加上会给 verification-metadata 添一大批
  条目、拖慢构建，先没做。要做时建议单独一个 flavor。
