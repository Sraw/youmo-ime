# 鸿蒙输入测试台：第一轮（2026-12-18）

- 设备：自己起的模拟器「Youmo TB」（Pura 90 镜像，HarmonyOS 6.1.1/API 24，hdc 127.0.0.1:15681）。
- 键盘：release/hm-073-ui + cherry-pick 7901da45a（网址/邮箱框打中文），`UAT=1`、`TEXT_PACK=youmo-text-v1`，未签名（没有数据组：设置改不了，只测了拼音和英文）。
- 测试台：feat/hm-testbed 的 `harmony-testbed`。驱动：uat.py 的 `HarmonyDriver.testbed()`/`testbed_log()`，脚本临时写在 scratchpad（每个框：force-stop 测试台、`hilog -r`、开页点框、按键、读框和事件）。

| 框 | 操作 | 结果 |
|---|---|---|
| types/text | nihao 空格 | 候选 你好、拟好、👋；码行 `ni hao`，框里不出拼音；上屏「你好」。通过 |
| types/url | nihao 空格；中/英 切英文打 abc | 「你好」（修复生效）；英文无候选，框「你好abc」；键盘有 `/`、`.`、域名键（`domain`）。通过 |
| types/email | （英文状态）women | 无候选直接上屏；键盘有 `@`、`.`、域名键。通过 |
| types/number、phone | 点框 | 数字键盘（0–9、`.`、`=`、退格、回车）。通过 |
| types/pw、pw_number | 点框 | 我们的键盘没出来：鸿蒙给密码框用系统安全键盘（平台行为，不是 bug）。密码框里「不学词」「纯输入」在模拟器上测不到 |
| limits/han_only | nihao（拼音在码行）再空格 | 拼音没被过滤器吃掉，上屏「你好」。通过 |
| limits/max10 | 你好我们中国 | 6 个字全进。通过 |
| behavior/upper | ni（应用在改写）再 hao 空格 | 码行 `ni` 没被应用的改写冲掉，上屏「你好」。通过 |
| behavior/address | 拼音 baidu 空格 | 候选 百度、摆渡、拜读，上屏「百度」（地址栏打中文，修复生效）。通过 |
| behavior/address | 英文打 www.b | 没测成：uat.py 把 `.` 当 `period` 键，网址键盘上叫 `dot`（驱动的事，见「待办」） |
| behavior/refocus | 打 ni，失焦 2 秒再聚焦，打 hao 空格 | 失焦时码行 `ni` 被丢掉（没上屏），回来后只有「好」。安卓失焦时也是结束输入；可以接受，记一笔 |
| chat/chat_clear | 你好 回车 | 发出「你好」，框清空。通过 |
| chat/chat_clear | 再打 women 直接回车 | 框是空的、没有第二条 send：拼音字母去哪了没查清（测试台用 Map 绑定文字，可能是测试台自己的问题），待查 |
| enter/ime_search | 你好 回车；women 直接回车 | 回车动作 3（Search）；码行里有字时回车把字母 `women` 上屏、不触发搜索（同安卓）。通过 |
| enter/ime_next | 回车 | ime_next 失焦；下一个框有没有拿到焦点事件里没看到，待查 |
| types/text | nihao 退格 2 次、再 3 次 | 码行 `ni h`、候选 你还/你会/你好；再退 3 次码行清空、框空。通过 |
| custom/terminal | 点自绘框 | 键盘没出来：`InputMethodController.attach` 这条路在测试台里还没调通（测试台的事，待查） |

## 测试台自己修掉的

- 「失焦再聚焦」的 `app` 事件把 `requestFocus` 写进了框里（`note()` 把非 text 事件也写进了绑定的文字）：改成只有 text 事件改框。

## 待办（下一轮）

- 数据组：用 `YOUMO_OHOS_PROFILE=agc-debug UAT=1` 签名包，才能 `settings()` 换双拼、五笔、笔画，测这三种在每个框里。
- uat.py：网址/邮箱键盘上的 `.` 是 `dot`、`@` 是 `at`，`HARMONY_KEYS` 按当前键盘选名字。
- 网页页（`web`）：layout 里只有一个 Web 节点，按位置点框，测 type=url/email/search/password、contenteditable、JS 转大写。
- 对话框、半模态、`settext_echo`、`phone_format`、地址栏补全时打拼音、自绘框 attach、chat 回车丢字。
- 截图在 scratchpad，没入库。

# 第二轮（2026-12-18 晚）

- 键盘：feat/hm-testbed @ 22316c3a3，`YOUMO_OHOS_PROFILE=agc-debug UAT=1 TEXT_PACK=youmo-text-v1`（有数据组，设置能改；文字包从首页导入 v1）。
  模拟器同上（Youmo TB）。脚本：每种输入法 `reach("B0-双拼")` 等，再对每个框 `testbed(page, field)`、按键、读框。

## 双拼、五笔、笔画、手写

| 输入法 | 按键 | text url user_name han_only max10 upper address settext_echo chat_clear ime_search | email |
|---|---|---|---|
| 双拼（自然码） | n i h c 空格 | 码行 `ni hao`，候选 你好…，上屏「你好」，10 个框都对 | 候选照样出，空格后框里没字 |
| 五笔 86 | w q v b 空格 | 候选 您好、你好，上屏「您好」（wqvb 首选就是您好），10 个框都对 | 同上，没字 |
| 笔画 | 丿丨丿乛丨丿丶 空格 | 候选 你、您，上屏「你」，10 个框都对 | 同上，没字 |
| 手写 | 写「主」空格 | text url han_only upper chat_clear 五个框：候选 主、王、生，上屏「主」 | — |

- email 框不进汉字是 ArkUI 的：`InputType.Email` 只收字母、数字和 `@._-+` 这类符号，别的字框自己丢掉（没有 inputFilter 的
  `filtered` 事件，键盘这边以为上屏了，接着出联想）。拼音一样。不是键盘的问题；安卓 EditText 不滤。要不要在鸿蒙的
  email 框里默认英文（像密码框那样）记进待定。
