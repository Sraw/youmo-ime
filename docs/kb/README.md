# 群机器人的知识库

QQ 群里的幽默机器人（`/q 问题`）照这里的资料回答。知识库是**生成物**，不手改：唯一来源是 `docs/*.md` 和代码里的设置表、
工具栏按钮、主题格式。改了行为就改 docs（本来就要求），知识库自然跟上。

每次发正式版，`./gradlew :app:releaseBundles` 在标签上用 `tools/build_kb.py` 做出 `youmo-kb-v<版本>.json` 和它的 `.sha256`，
作为 GitHub release 的附件（测试版、预发布不做，免得机器人提前讲还没发布的功能）。机器人定时取最新正式版的附件，核对
sha256、schema 版本和大小后换上；没有附件或附件不能用时照旧读 `docs/*.md`。

| 文件 | 是什么 | 怎么来 |
|---|---|---|
| `settings.tsv` | 设置搜索能找到的每一项（中文名、所在页、说明、别名） | `BotKbSettingsExportTest` 生成 |
| `toolbar.tsv` | 工具栏按钮页能放的每个按钮（存储键、中文名） | 同上 |
| `synonyms.tsv` | 用户的说法 → 文档的说法 | 手写 |
| `cards/*.md` | 少数跨好几节、文档里没连起来写的做法（如改空格上的字：网页制作页 → App 导入） | 手写；能写进 docs 的就写进 docs |
| `tools/build_kb.py` | 拼成一包（见下） | |
| `tools/test_kb.py` | 生成器的测试，CI 每个 PR 跑 | |

`settings.tsv`、`toolbar.tsv` 重写：`./gradlew :app:testDebugUnitTest --tests '*BotKbSettingsExportTest' -PupdateBotKb`；不重写测试就失败。

一包里有：
- **常驻部分**（机器人每题都带着，缓存）：各平台当前版本和最近几版的主要功能；**文档目录**（每节 `文件.md#锚点`｜标题｜一句摘要）；
  **实体表**（设置、设置页、快捷命令、手势、输入法、工具栏按钮、主题属性：别名、菜单路径、默认值（App 上的说法）、只在哪些平台、
  从哪版起、相关文档节；主题属性写网页制作页哪一页有表单，没有的写「只能在源码里写」）；同义词；`cards/` 的做法。上限 70 000 字。
- **sections**：每节全文，机器人用工具搜索、打开；**entities**：实体表的结构化版本。
- `schema`、`tag`、`commit`、`platform_versions`。

`python3 docs/kb/tools/build_kb.py --check`（CI 跑测试时也查）：docs 之间的链接断了、卡片或实体引用的设置/主题属性/锚点不存在、
常驻部分超上限，都失败；设置没有任何文档小节提到它时只报警（机器人照样能从实体表答，但答不深）。
评估用的包：`build_kb.py --dev --out kb.json`（任意提交，标成 dev，机器人不会取）。

卡片的字段（`字段：内容`，一个字段可以续几行）：`问法`、`答`（先说能不能，再给步骤；菜单名照 App 写）、`安卓`/`鸿蒙`/`iPhone`/`Windows`
（某个平台不一样时才写）、`不能时`、`设置`（`settings.tsv` 第二列去掉前缀的键）、`主题`（`theme-format.md` 属性表里的属性）、`文档`（`文件.md#锚点`，空格隔开）。
