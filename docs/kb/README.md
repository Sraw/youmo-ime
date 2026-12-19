# 群机器人的知识库

QQ 群里的幽默机器人（`/q 问题`）照这里的资料回答。每次发版，`./gradlew :app:releaseBundles` 用
`tools/build_kb.py` 做出 `youmo-kb-v<版本>.json`，作为 GitHub release 的附件；机器人读这个附件，没有附件时照旧读 `docs/*.md`。

| 文件 | 是什么 | 怎么来 |
|---|---|---|
| `cards/*.md` | 怎么做卡片：一个常见问题一张，`# 分类` 下 `## 标题`，每行一个字段（见下） | 手写，改功能时一起改 |
| `settings.tsv` | 设置地图：设置搜索能找到的每一项（中文名、所在页、说明、别名） | `BotKbSettingsExportTest` 生成，`./gradlew :app:testDebugUnitTest --tests '*BotKbSettingsExportTest' -PupdateBotKb` 重写；不重写测试就失败 |
| `synonyms.tsv` | 用户的说法 → 文档的说法 | 手写 |
| `tools/build_kb.py` | 拼成一包：卡片（设置换成菜单路径和默认值）、设置地图、主题属性和网页制作页有没有表单、同义词、最近几版的主要功能、`docs/*.md` 全文和锚点 | |
| `tools/test_kb.py` | 卡片引用的设置、主题属性、文档锚点都还在；知识部分不超过上限（约 80K tokens） | CI 跑 |

卡片的字段（`字段：内容`，一个字段可以续几行）：

- `问法`：用户会怎么问，几种说法用「；」隔开。
- `答`：先说能不能，再给步骤；菜单名照 App 写。只写照着能做成的，细节留给文档。
- `安卓`、`鸿蒙`、`iPhone`、`Windows`：某个平台不一样时才写。
- `不能时`：做不到时的替代办法。
- `设置`：相关设置的键（`settings.tsv` 第二列去掉前缀，如 `CandidateReading`），生成时换成「设置 › 页 › 名字（默认 …）」。
- `主题`：相关的主题属性（`theme-format.md` 的属性表）。
- `文档`：`文件.md#锚点`，几个用空格隔开。

改了设置名或文档标题后跑 `python3 docs/kb/tools/build_kb.py --check`，它列出哪些卡片要跟着改。
