# 鸿蒙输入测试台（`harmony-testbed/`）

安卓 `:testbed`（uat/TESTBED.md）的鸿蒙版：一个独立的 ArkTS 工程，包名 `io.github.sraw.youmo.testbed`，
应用名「输入测试台」，不进发布包，和 `harmony/` 的 App 没有依赖。模拟器装未签名的 HAP 就行。

## 状态（进行中）

- 分支 `feat/hm-testbed`（从 `release/hm-073-ui`），已 cherry-pick fix/hm-browser-chinese 的 7901da45a（网址/邮箱框打中文）。
- 下一步：
  1. 建 `harmony-testbed/`（AppScope、entry、hvigor 配置照 `harmony/` 抄，去掉签名和 .so），页面见下。
  2. uat.py 的 HarmonyDriver 加 `testbed(page)`（没装就 `hdc install`，`aa start … --ps page <页>`）和 `testbed_log()`（hilog tag Testbed，一行一个 JSON）。
  3. 自己起一台模拟器（`~/.Huawei/Emulator/deployed` 里新建实例，只放 config.ini，首启自建镜像；`-hdcPort` 用没占的端口），装 App（`TEXT_PACK=dev/release/assets070/youmo-text-v1.youmopack`，`YOUMO_ORT_DIR` 借 hm073-settings 的 `.ort`）和测试台，逐框测，记到 `uat/runs/hm-testbed.md`。

## 页面（计划）

| 页 | 框 |
|---|---|
| `types` | TextInput 每种 InputType：Normal、Number、PhoneNumber、Email、URL、Password、NEW_PASSWORD、NUMBER_PASSWORD、NUMBER_DECIMAL、USER_NAME、ONE_TIME_CODE；TextArea 多行 |
| `enter` | enterKeyType：Go、Search、Send、Next、Done、PREVIOUS、NEW_LINE |
| `limits` | maxLength 10、inputFilter 不许数字 |
| `behavior` | 改写自己文字的框（地址栏式补全选中尾巴、转大写、手机号 3-4-4）、聊天框（回车发送后清空）、失焦再聚焦、弹窗和半模态里的框 |
| `web` | Web 组件：type=text/url/email/search/password、contenteditable、textarea |

事件记录：页上一块 + hilog `Testbed` 一行一个 JSON（`page field event text selStart selEnd`），密码框只记长度。
