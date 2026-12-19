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

鸿蒙 harness（`harmony/tools/harness.sh`，TEXT_PACK=v1，这台模拟器）：51 条全过；`uat.py harmony-unit` 22 条通过。没改 Rust，没跑 cargo。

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

## 网页、对话框、半模态、自绘框、地址栏补全

| 框 | 操作 | 结果 |
|---|---|---|
| web w_text/w_url/w_email/w_search/w_textarea/w_editable | 拼音 nihao 空格；women 回车 | 都是 `insertText`「你好」（不是 composition：拼音在码行，网页只看到上屏的字）；码行有字时回车把 `women` 上屏，不触发回车。网页的 email 框收汉字（和 ArkUI 的 Email 框不同）。通过 |
| web w_number、w_tel | 点框 | 我们的数字键盘。通过 |
| web w_password | 点框 | 系统安全键盘（同 ArkUI 密码框） |
| web w_url | 英文 www.b | 「www.b」。通过 |
| web w_search / w_textarea / w_text | 你好 回车 | search：`web_key Enter`；textarea：换行（`insertLineBreak`）；text：ArkWeb 把它当「下一项」，焦点跳到 w_url（网页自己的，键盘不收）。通过 |
| web w_rewrite | 你好；英文 abc | 「你好ABC」，码行里的拼音不受 JS 改写影响。通过 |
| web w_form_input | 你好 回车；women 回车；回车 | 提交「你好」并清空；women 上屏不提交；再回车提交「women」。通过 |
| behavior/dialog_field、sheet_field | nihao 空格 | 「你好」，键盘在弹层下面，框没被挡（截图 sheet.jpeg）。通过 |
| behavior/phone_format | 13812345678；退格 | 「138 1234 5678」→「138 1234 567」。通过 |
| behavior/settext_echo | women 空格 | 「我们」。通过 |
| behavior/address | 英文 w w w . b i，退格 | 每个字后补全并选中补上的部分（`1–13`…`5–13`），键打在选区上替换掉它；i 后补成 www.bilibili.com；退格删掉选区留「www.bi」。通过 |
| custom/terminal | 点；nihao 空格；退格；回车 | 键盘出来；`insertText`「你好」、`deleteLeft`、回车 `sendFunctionKey`（NONE）。通过 |

测试台自己修掉的（都不是键盘的事）：

- 自绘框叫不出键盘：`InputMethodController.on('insertText')` 在 `attach` 之前调会抛「input method client detached」，`attach` 根本没跑到。改成先 attach 再注册。
- 地址栏补全只在第一个字补：`setTextSelection` 和设文字在同一帧，选区被设文字放到末尾的光标盖掉（键盘看到 `selectionChange 13 13`）；
  另外拿补全后的长度比，下一个字永远「变短」不补。改成 100 ms 后选中、按打的字比长短、不理自己设文字引起的 onChange。
- `address` 补上 `onTextSelectionChange` 记录。

## 第一轮待查的三件

- **失焦时码行的拼音丢掉，不上屏**：安卓同样（docs/pinyin.md：收起键盘、点别的框、切应用时拼音直接消失，框里不留字母；只有手写写好的字上屏）。
  鸿蒙 `clearFocus` 后再 `requestFocus`：码行清掉、键盘回来接着打。一致，不是 bug。「移走再放回」：ArkUI 把焦点给了页上第一个框
  （address，键盘换成网址键盘），拼音同样清掉。
- **聊天框回车丢拼音**：测试台的事。ArkUI 单行框回车（Send）默认结束编辑、收键盘，第一轮发完「你好」后键盘已经收了，再打的
  women 没进任何框。真聊天应用会 `keepEditableState()`；chat_clear、chat_delete 改成这样后：你好 回车发出；women 回车把 `women`
  上屏不发；再回车发出「women」，三个聊天框一样（同安卓：码行有字时回车上屏字母）。
- **Next 之后焦点去哪**：ArkUI 不自己挪焦点，只结束编辑（ime_next 失焦、没有框拿到焦点）。安卓的 TextView 会自己跳到下一个框，
  鸿蒙要应用在 onSubmit 里 `requestFocus`。测试台的 ime_next/ime_previous 改成这样，键盘留着、下一个打的字进 ime_previous。
  码行有字时 Next 回车先上屏字母 `nihao`、不触发动作（同其它回车）。不是键盘的事。

## 新用例（uat.py run --platform harmony，这台模拟器）

KB-382（拼音、双拼、五笔、笔画 × 10 个框，441 s）、KB-383（地址栏补全）、KB-384（网页的框）、KB-385（自绘框）、LC-48（聊天框回车）、
LC-49（失焦清码行）、LC-50（Next 挪焦点）、LC-51（对话框、半模态）：8 条都通过（LC-50 第一次阻塞：前一条留着测试台的框聚焦，
引擎开着，重置清不了数据组；驱动的 reach 现在也停掉测试台，重跑 LC-49、LC-50 通过）。

驱动的改动：网址、邮箱键盘上的 `.`、`@` 是 `dot`、`at`；网页的框按网页记的 `web_rects` 点、按 `web_input` 读；
`testbed(page, field)` 每次先停掉测试台、清 hilog；reach 也停掉测试台。

鸿蒙 harness（`harmony/tools/harness.sh`，TEXT_PACK=v1，这台模拟器）：51 条全过；`uat.py harmony-unit` 22 条通过。没改 Rust，没跑 cargo。

## 待办（下一轮）

- 网页 w_text 回车 ArkWeb 当「下一项」跳到 w_url：没写成用例（网页自己的行为）。
- ArkUI 邮箱框滤掉汉字：记进 080-pending-decisions（推荐先不改）。
- 九键、14/18 键、仓颉等其它键盘和码表没在测试台里跑；横屏、悬浮、单手下的弹层框没测。
- 真机签名；测试台的截图在 dev/shots/hm-testbed/（主仓库下，不入库）。
