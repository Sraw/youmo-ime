# 版本日志 · Changelog

每个版本分两部分：**主要变化**是新功能和大的改进，**小改动**是用户能感觉到的细节，**修复**是改掉的问题（0.3.0 起单列）。
只记用户看得到、用得到的变化；内部重构、测试、构建的改动不列。

Each release lists its **main changes** (new features, large improvements), its **smaller changes**
(details a user notices) and, from 0.3.0, its **fixes**. Internal refactoring, tests and build changes are left out.

---

## 0.8.1（未发布）

### 主要变化

- **变量能用在更多地方，显示的时间自己走**：快速输入的条目、九键和数字键盘左边的滑动列也能勾 **使用变量** 了，`$year年$month月$day日` 这样的换成当前的日期时间；自定义短语的编辑框也多了同样的勾选框、**插入变量** 和「现在打出：…」，不用再记着在开头写 `#`（以前写的照样认）。候选、键角、长按和滑动的气泡、滑动列里的时间到整分就换成新的，有秒的每秒换，以前要收起键盘再打开；上屏的一律是点下去那一刻的值。以前存的、带 `$` 的内容都不变。安卓、鸿蒙、iPhone 都有（[说明](docs/words.md#自定义短语)）。
- **能导入自己的双拼方案了**：双拼设置里多了 **我的双拼方案**，可以选文件（fcitx5、百度、搜狗的双拼文件都认）、粘贴「拼音=键」的文字，或者一点就加上智能ABC、拼音加加、紫光、国标、中文之星、搜狗。加好的方案画出每个键的声母和韵母，能改名、修改、分享给别人；全键盘、18 键、14 键、九键和自己分组的键盘都能用，候选顺序单独学，跟着备份走。0.4 时用紫光这些的，升级后自动回来。安卓、鸿蒙、iPhone 都有。
- **内置的辅助码多了六种**：**魔然**、**墨奇码**、**鹤形**、**虎码首末**、**五笔 86 前两码** 和 **五笔 98 前两码**，在 **通用输入 → 拼音 → 辅助码** 里选，不用自己找码表导入。乱序17 上除了虎码首末和五笔都能用。码表在新的文字包（v5）里，文字包还是旧的时这几种写着「需要文字包 v5」。安卓、鸿蒙、iPhone 都有（[帮助](docs/pinyin.md#内置的码表)），只有魔然 iPhone 不带，可以[自己导入](docs/pinyin.md#iphone-上用魔然)。鹤形、虎码首末的码取自万象拼音，原作者要求移除就移除。
- **双拼能直接接着打辅助码**：打完拼音不用点 **形**，接着打一两个字母，就是最后一个字的辅助码。小鹤双拼配鹤形，打 `ulpbf`，「双拼」第一（「拼」的码是 fk）。那个字母也可能是下一个字的拼音，两种都算，哪种通顺哪种排前面。在 **通用输入 → 拼音 → 辅助码** 下面打开 **双拼直接接着打**，默认关；双拼 26 键能用，自己导入的方案也行（[说明](docs/pinyin.md#双拼直接接着打)）。同一处多了 **候选栏显示「形」**，默认开，不想看到 **形** 可以关掉。安卓、鸿蒙、iPhone 都有。
- **滑动、长按打出什么就是什么，只有点按才是打编码**：打中文时，长按选的、滑出的字母、数字、`'`、`*`、`;` 都直接上屏，正在打字先上屏第一个候选（`woyou` 滑 3 是「我有3」）。以前全键盘和乱序17 上有的会进编码行，滑数字会选候选，上滑 z 会分词。现在分词用分词键，选候选用点候选、空格或数字键盘。长按 U 照旧进拆字；注音九键长按选的注音符号、轻声 ˙ 照旧是编码。英文、实体键盘、点按都不变。安卓、鸿蒙、iPhone 一样。
- **滑动、长按能当成点别的键**：**按键字符和快捷键** 里多了 **按键**，挑一个字母或 `;` `'` `*` `/`：X 上滑设成「按键 z」，五笔里就能用它打拼音反查。安卓、鸿蒙、iPhone 都有。
- **重复上屏**：给一个键的滑动（或滚动列、两指手势、宠物）设上它，就把上一次打的词、句子、符号、表情或粘贴的内容再打一遍。密码框、无痕框里打的不记，键盘收起就忘。安卓、鸿蒙、iPhone 都有。
- **光标左移、右移、上移、下移** 也能设成滑动，滑一次移一格。安卓、鸿蒙、iPhone 都有。
- **又多了一批命令**：**选第二 / 第三个候选**、**中英切换**、**切到指定的输入法**（拼音、双拼、五笔……）、**换行**（只换行，不按回车）、**删除前一个词**、**颜文字**、**剪贴板收藏**、**单手模式**、**按键音**、**振动**，都能设在键的滑动、滚动列、两指手势、宠物上（[说明](docs/keyboard.md)）。安卓、鸿蒙、iPhone 都有。
- **iPhone 有分体键盘了，横过来默认就是分体**：26 键分成左右两半，中间留空；九键、14/18 键、笔画、注音九键靠一边，旁边是数字侧区，也可以换成两侧符号栏或空着，箭头换边；数字、符号、表情、剪贴板这些面板跟着靠边。**升级后横拿手机会看到键盘变成这样**（屏幕够宽、没选过 **横屏键盘样式** 的都是，和安卓、鸿蒙一样）；想要原来占满的，在 **外观 → 大小与样式 → 横屏键盘样式** 选「普通」。竖着不变，也能选分体。**每个键盘单独设置**、**分体时其他面板**、**宽屏时窄键盘旁边** 都在同一处（[说明](docs/settings.md#大小与样式)）。
- iPhone：**长按回车** 松手换一行，聊天框里回车是「发送」时也不再发出去（以前和点回车一样会发送），剪贴板锁着时的「换行」也一样。自己盯着文字、一见换行就发送的 App 除外。
- **鸿蒙、iPhone：长按空格能选做什么，地球键能关掉**：**按键 → 空格和语言键** 里和安卓一样有 **长按空格**（无、轮换输入法、在当前输入法和第一个输入法之间切换、显示输入法选择对话框、语音输入；iPhone 没有语音输入）和 **显示语言切换键**。带 Home 键的 iPhone 上关掉也还在，系统要求那里有切换键。鸿蒙的空格上长按能说话时画着麦克风角标。
- **鸿蒙：长按地球键能换到别的应用的键盘**：框里横线下面是系统里打开了的别的键盘，框下多了 **系统输入法设置**。滑动里的「更多…」也一样。
- **鸿蒙：工具栏的按键音、振动按钮能用了**：以前点了没反应，设置没有改掉。
- **长句里点一个音节，候选列出这几个键所有读音的字**：九键打「你好吗」点 `hao`，「高」「感」也在候选里，直接点就行，读音跟着变，前后的字不动；以前要先在左边换成 gao 才找得到。画一笔、点声调也对它们一起筛。现在的字排第一，其余按放进这句话通不通顺排。只想看 hao 的字，点左边第一个 hao。九键、18 键、14 键、乱序17、注音九键、自己分组的键盘和这些键盘上的双拼都有，全键盘不变。安卓、鸿蒙、iPhone 都有（[说明](docs/pinyin.md#打字)）。
- **五笔这些码表也能用 18 键、14 键、九键和自己分组的键盘打了**：在 **输入法 → 五笔 → 键盘** 里选，或打字时点 **⋯ → 切键盘**；五笔、仓颉、自然码、二笔、五笔拼音各选各的，默认还是全键盘。每一码按它所在的键一次，候选旁写着完整编码，编码那一行右边（九键在左列）能点定字母；**拼** 键用同一块键盘打拼音反查，五笔也有。导入的九键、分组布局打开给码表后也能用。安卓、鸿蒙、iPhone 都有（[说明](docs/other-input-methods.md#在-18-键14-键九键上打码表)）。
- **五笔能整句连打了**：在 **输入法 → 五笔** 里打开 **整句连打**（默认关），一路打下去不用按空格，App 自己断字，空格上屏整句。哪个词不对，点编码行里它那一段换掉；断错了按 **分词**（在 ⇧ 的位置）。改过的会记住，新词整个上屏两次就学会。86 版、98 版，全键盘、18 键、14 键、九键和自己分组的键盘都能用。五笔拼音也有，在它自己那一页开，编码和拼音混着打也能断，码表里只有拼音、没有五笔编码的词也算新词（[说明](docs/other-input-methods.md#五笔拼音整句连打)）。安卓、鸿蒙、iPhone 都有（[说明](docs/other-input-methods.md#五笔整句连打)）。
- **悬浮语音键盘**：一小块两行的键盘浮在应用上面，应用不会被顶起来，按住说话、松开上屏，旁边照常能点。空格、删除、回车都在；上面四格一开始是标点和剪贴板，能换成别的标点、一句话或快捷命令；说完能一下撤销整段。点工具栏 **⋯** 里的 **悬浮语音键盘** 打开，也能设在键的滑动、两指手势、宠物上；要先有语音包。安卓、鸿蒙都有（[说明](docs/other-input-methods.md#悬浮语音键盘)）。

### 小改动

- **网页上的 [皮肤转换](https://sraw.github.io/youmo-ime/theme-maker/convert/)**：选一个别的输入法的皮肤（百度、搜狗手机版、讯飞、QQ、FlorisBoard、同文），就转成幽默输入法的主题：看浅色、深色的预览和没转过来的部分，下载 `.theme`，或者去制作页接着改。文件只在浏览器里转换，不会上传。
- **编码行选「输入框里（实验性）」时，也能点一个音节单独改**：点框里带下划线的拼音，点到的音节标出来，候选换成它的字，选一个只改这一个音节，和点键盘上方的编码行一样；标着的时候键盘上方也显示这行编码。鸿蒙以前点框里的拼音，拼音会全部清掉；安卓上框里的拼音以前没有下划线，点到中间以后再点末尾光标也不动，都修好了。安卓、鸿蒙；iPhone 没有「输入框里」。
- **搜狗的自制皮肤和只换壁纸的皮肤能导入了**（`.ssf`）：按键样子、壁纸、字色转过来，键位用 App 自己的。照讯飞规范自己做的 `.it`、QQ 输入法的 `.qisx`、主题放在子文件夹里的 GitHub 仓库也能导入。网页制作页一样。
- **手机横屏分体时，九键旁边也有数字侧区了**：以前只有展开的折叠屏和平板有，手机上空着。跟着 **宽屏时窄键盘旁边** 走，不想要就选「空着」，也可以选「两侧符号栏」；14 键、18 键、笔画、注音九键一样。放不下时照旧空着。安卓、鸿蒙。
- **每个键盘能单独选普通还是分体**：**外观 → 大小与样式** 多了一页 **每个键盘单独设置**，26 键、九键、14 键、18 键、乱序17、笔画、注音全键盘、注音九键，还有自己导入的字母布局，竖屏、横屏各选「跟着总的设置」「普通」「分体」。比如总的选普通、九键横屏选分体：横过来九键旁边有数字区，26 键照样占满、不分成两半。没选过的跟着总的设置，和以前一样。安卓、鸿蒙。
- **导入的 26 键布局，分体时改成靠一边**：布局文件里没写 `on-split` 的，以前分体时铺满宽度，现在和九键一样靠一边、旁边是数字侧区。想照旧铺满就写 `on-split="none"`，想分成两半写 `on-split="split"`。安卓、鸿蒙。
- **长按一个键就能改它的长按**：按住键弹出的字上面多了一条画着铅笔的窄条，手指滑到它上面再松手，就打开 **按键字符和快捷键** 里这个键的编辑框。按住不动松手，打出的还是第一个。安卓、鸿蒙都有；iPhone 不允许键盘打开 App，没有这一条（[帮助](docs/keyboard.md)）。
- **安卓：长按弹出的字，手指往下滑出去不再直接关掉**：滑出去什么也不选，弹出的字还在，滑回来接着选；在外面松手不打字、收起。长按和滑动弹出的菜单也一样。和鸿蒙、iPhone 一致。
- **鸿蒙、iPhone 的设置能搜索了**：点右上角的 **🔍**（鸿蒙在 App 的 **设置** 页，iPhone 在 App 首页），打设置的名字、选项、快捷命令或常见的别的叫法，点结果就打开那一页、滚到那一行闪一下；返回时搜的字和结果都还在。和安卓一样。
- **鸿蒙、iPhone 第一次打开有引导了**：怎么打开键盘、勾要用的输入法、选拼音的键盘和双拼的方案、从备份恢复，再看几页功能介绍，和安卓一样；已经在用的升级后不会再走。升级后介绍这一版的大改动（这次是 0.8.0 的），勾 **以后不再显示** 就不弹；以前的在 **关于 → 版本介绍** 里（[说明](docs/getting-started.md#第一次打开)）。
- **⋯ 面板里的「简体」「半角」「英文标点」改成固定的名字**：一直叫 **繁体**、**全角**、**中文标点**，亮着就是开着，不会再把「简体」看成点了会变简体。安卓、鸿蒙、iPhone 一样；读屏念「已开」「已关」。
- **⋯ 面板三排按钮一屏放得下**（安卓）：按钮多于两排时每排收紧一点，不用再往上滑找第三排。
- **⋯ 面板里两个分不清的名字改了**：「按键」改叫 **按键设置**，「键盘」改叫 **切键盘**。
- **文字包能点着去下载**：安卓的引导和 **资源包** 页、鸿蒙的首页都有 **GitHub 下载** 和 **123 云盘下载** 两个按钮，用浏览器打开下载页，应用自己还是不联网。以前安卓没有按钮，鸿蒙只有 123 云盘。Google Play 版没有这两个按钮。
- **「输入法」页写着用的是哪种键盘**（鸿蒙、iPhone）：每个输入法下面有一行「全键盘，可换 18 键、14 键、九键……」。
- **iPhone 键盘里面板的字跟着系统字号变大**：剪贴板、⋯、选键盘、长按菜单这些；按键和候选不变。
- **鸿蒙：横屏时按键让开刘海、挖孔，也能铺过去**：**外观 → 大小与样式** 里多了 **横屏时铺到刘海下面**，和安卓一样，默认关。
- **鸿蒙：键盘被系统关掉再打开，停在哪儿都记得**：符号面板的锁、表情还是颜文字、剪贴板的 **最近** 还是 **收藏**、实体键盘的小图标拖到的位置，以前重启手机就忘；锁和小图标的位置也跟着备份走，和安卓一样。剪贴板上次停在 **收藏**，之后又复制了东西的，打开还是先看 **最近**。
- **鸿蒙：改对语音打错的词，也会问要不要记住了**：把打错的词整个删掉、用拼音或手写重打，键盘上方问「让语音记住『徐婧』？」，点 **记住** 就加进手动添加的词，下次说就写对；不点就不记这个词（只在手机上记问过几次）。不想问就关掉 **语音输入 → 改错后问要不要记住**。和安卓一样（[说明](docs/other-input-methods.md#语音输入)）。
- **鸿蒙：主题的动态背景会动了**：以前画成静止的。**键盘动效** 关着、**禁用动画** 开着、省电时停住，和安卓一样；动图太大时照旧画静止的，导入时写明限制。动态背景耗电，和安卓差不多。
- **鸿蒙：键盘下面系统那一排跟着主题的颜色**：底色接着键盘，按钮在深色底上是白的、浅色底上是黑的（要鸿蒙 6.0.2 以上）。
- **鸿蒙：读屏时能挪宠物**：读屏的操作菜单里有往左、往右、往上、往下挪和放回主题定的位置，挪完念出它在哪（要鸿蒙 6.1 以上）。
- **鸿蒙：第一次用注音键盘时提示注音一般配繁体字**：和安卓、iPhone 一样，只提示一次。
- **iPhone 的按键字符和快捷键和安卓一样全了**：双拼用着乱序17、加了笔画时，各有一张自己的卡片；勾上 **使用变量** 后多了 **插入变量**（列出每个变量、说明和现在的值）、**现在打出：…** 的预览，写错的名字用红字指出来，不合适的 `$` 也会说；上滑、下滑设的字在键上画不下时，写明键上实际显示成什么。
- **iPhone 导入皮肤能连键位一起导入**：确认时勾上 **一起导入**，皮肤里的键位就放进 **设置 → 布局**；不勾只要样子，和安卓一样。带布局的主题也能不勾、只要主题了。
- **iPhone 的主题页和安卓一样全了**：你的主题下面多了 **⋯**，里面是 **信息**（样子、作者、版本、许可）、**导出**、**删除**，不用再长按；导入主题、布局前先看到样子；读屏会说主题缺深色还是浅色、为什么用不了。
- **iPhone 有开发者页和日志了**：**关于** 里多了内置数据的版本、提交时间、构建 Git 哈希和 **开发者**：能导出的日志（没有你打的字、词和剪贴板内容）、编辑器信息检查器、引擎出错次数。内置数据超过半年时首页提醒更新。
- **iPhone：刚复制的内容在候选栏上提示**：30 秒内点一下就粘贴，和安卓一样。点了才读剪贴板，所以提示只写「复制的号码」「复制的链接」「复制的地址」或「复制的内容」。要允许完全访问，**剪贴板与表情** 里能关（**显示剪贴板提示**），密码框里没有。
- **iPhone：密码管理器复制的密码也收进剪贴板了**，默认画成圆点，不进搜索和备份；以前整条不收。**隐藏敏感信息（如密码）** 能关。被别的 App 标成临时的，点了能粘贴，不记进剪贴板。
- **iPhone：复制的链接存进剪贴板历史前去掉跟踪参数**：`utm_` 开头的，和一些大网站的，没有安卓版去得全。系统剪贴板不动，**去除链接中的跟踪参数** 能关。
- **iPhone：点候选、工具栏、⋯、符号、表情和剪贴板也有按键音和振动了**，长按出菜单时重一档，跟着 **声音与振动** 的设置走，和安卓一样。要允许完全访问。
- **iPhone：键盘上能存、能删快速输入了**：剪贴板里长按一条选 **存为快速输入**，或在快速输入里点 **＋添加** 存选中的字（没选中就存刚复制的），长按自己的一条能 **删除**，都能撤销；关键词到 App 里补，改字也在 App 里（[说明](docs/other-input-methods.md#iphone-上存快速输入)）。列表往下的条目也有注释了。
- **iPhone：剪贴板里长按一条能分享了**：选 **分享**，系统的分享面板在键盘的位置弹出。
- **iPhone：显示出来的密码框里有数字行了**：App 里点「显示密码」后，工具栏上第一个是 **数字行**，和安卓的密码框一样；快速输入和 Unicode 在那里也能用了，打的字不学、不记（[哪些框里有](docs/platforms.md)）。
- iPhone：**文本编辑** 右上角有剪贴板了；符号面板的 **锁** 和上次停在表情还是颜文字，重启后也记得。
- **iPhone 的 App 能横过来用了**，**通用输入** 里多了 **每页候选数**（长按候选的 **往后排** 排到第几个之后）；拼音用着自己导入的九键布局时，**输入法** 页也有 **九键** 那一栏。
- **手写** 按钮在写不了的地方变灰：数字键盘、符号、表情、快速输入、Unicode 里，和开着读屏时。以前那里也亮着，点了没用。按钮不挪位置，点了说为什么。安卓、鸿蒙都有。
- 鸿蒙：插着实体键盘时，光标旁的小窗里也有编码提示和候选词注音，长按候选弹出和屏幕键盘上一样的菜单。
- 鸿蒙：**长按延迟** 也管候选、滑动列、剪贴板、工具栏和表情的长按，以前它们固定 0.5 秒（表情 0.3 秒）。
- 鸿蒙：工具栏能放 **按键设置** 按钮，点了打开 设置 → 按键；编辑面板右上角有 **剪贴板** 按钮；在栏最右边的 **⌄** 上往下滑收起键盘。
- 鸿蒙：剪贴板搜索里按住 **⌫** 连着删，上滑清除、下滑恢复；切词时拖到上下边会自己滚。
- 鸿蒙：系统字体调大时，剪贴板面板的 **粘贴** 被挤出屏幕一截，点了没反应。现在它总是完整的，放不下的按钮左右滑着看。
- **iPhone：长按滑动列里的一项有菜单了**：九键、数字键盘左边那一列，和安卓、鸿蒙一样，长按一项选 **移到最前** 或 **删除**，3 秒内能撤销（[说明](docs/keyboard.md)）。
- **鸿蒙、iPhone：长按 ⇧ 锁定大写**，和双击一样。
- **鸿蒙、iPhone：长按候选能删自定义短语和常用词了**：菜单里多了 **从自定义短语中删除**、**从常用词中删除**，和安卓一样，删了没有撤销。iPhone 要允许完全访问。
- **鸿蒙、iPhone：光标挪回去改错的词也算改选**：删掉错的那个词重打，下次就按重打的排，和安卓一样。
- **五笔、仓颉等码表也能按笔画、声调筛候选**：以前在键上划只有拼音、双拼能筛，码表只能在展开候选的底栏点笔画。现在五笔 86/98、五笔拼音、仓颉、自然码、二笔和拼音一样：打了编码后在键上画一笔，或用滑动命令、展开候选的底栏和左边，按起笔或声调留候选。没打拼音的按字的常用读音算声调；画了不会自己上屏，⌫ 先撤这一笔。笔画输入法也能按声调筛（底栏、展开候选左边和滑动命令，键上不画）。设置里的 **笔画筛选** 改叫 **笔画/声调筛选**，**笔画筛选灵敏度** 改叫 **筛选灵敏度**，原来选的不变，默认还是关；已经开着的，打编码时在字母键上划现在算画一笔。安卓、鸿蒙、iPhone 都有（[帮助](docs/pinyin.md#码表里的笔画和声调筛选)）。
- **九键的 1 不再打逗号**：`，。？！` 左边那一列已经有了，1 键没打字时改成显示、打出它自己长按列表的前几个，默认 `：；～`（英文 `:;~^`），点一下是 `：`，其余的在候选栏里点一下就换。长按 1 的默认顺序也跟着换了，你改过的列表不动，键上就写你排在最前面的。**想要回以前的**：**按键字符和快捷键 → 九键** 里点 1，把 `,` `.` `?` `!` 加进去放到最前面。打字时照旧是分词；网址、邮箱框这些左边没有 `，。？！` 的地方，1 键还是 `，。？！`。安卓、鸿蒙、iPhone 都有。
- **鸿蒙、iPhone 的用户词库能排序、多选、撤销和改词了**：和安卓版一样，**手动添加的词**、**自动学到的词** 能勾 **最近学到的在前**、**只看很久没用的**，每个词写着最近一次用的日子；能选几个或全选一起删，删完点 **撤销** 就回来，次数和日子跟原来一样；点一个词能 **编辑**。码表里的词写着编码，打不出的写着为什么，含屏蔽的生僻字的能就地 **放行**。
- **鸿蒙的自定义短语、常用词、语音写法、英文词库能多选删除和撤销**：长按一条就能选几条或全选一起删；删除和导入以后，页底都能点 **撤销**，只退掉这一次的。导入短语和语音写法认得 GBK 和 UTF-16 文件，中文不再变成乱码；选了照片这类不是文本的，会说「这不是文本文件」。
- **安卓的英文词库忘掉的词能撤销，常用词、语音写法的导入也能**：忘掉英文词后点底部的 **撤销**，次数和「不再自动改」一起回来；导入后底部写着新增、更新了几条，点 **撤销** 只退掉这一次的。
- **iPhone 有英文词库页了**：**词库与短语 → 用户词库 → 英文词库**（**输入法 → 英文** 里也有），看你打过、加过的英文词，能加、搜索、选几个一起忘掉再撤销，不再自动改的词能 **恢复自动改**。
- **iPhone 导入词库看得到进度，能取消**：读文件、整理、合并时写着做到哪了，点 **取消** 就不导入，什么也不留下。**撤掉这批** 以后能 **撤销**。**自定义短语**、**常用词** 能选几个或全选一起删，也能撤销；**固定的词** 写着是在哪个码表里固定的，不再只写「码表」。
- **剪贴板能按号码、链接、地址筛**：剪贴板面板的卡片上面多了一行 **全部**、**号码**、**链接**、**地址**，点一个只看那一类，最近和收藏都行；没有哪类内容就没有哪个按钮。只是筛，「全部」里都在，一条收货信息在「号码」和「地址」里都有，点了粘贴的还是整条。号码是 5 位以上的数字，电话、验证码、快递单号、订单号、QQ 号都算，日期、时间、金额不算；光写 `example.com` 的也算链接；拿不准的也放进来，免得要在「全部」里找。只在本机按规则认，不联网；显示成圆点的敏感内容不归类。英文地址认不出。安卓、鸿蒙、iPhone 都有。
- **切词里能复制了**：剪贴板的 **切词** 里，**上屏** 左边多了 **复制**：选中的几块按点的顺序拼好放到剪贴板，不输入，所选清空，留在切词里接着选。安卓、鸿蒙、iPhone 都有。
- **主题和布局文件点一下就能导入**（安卓）：在文件管理器、浏览器的下载、QQ 或微信里点 `.theme`、`.layout` 文件，可以选幽默输入法打开，直接到外观页的确认框，点了 **导入** 才装上。
- **鸿蒙、iPhone 也能从别的应用直接打开文件**：在文件管理、聊天应用里点主题、布局、词库、双拼方案、资源包或备份，可以选幽默输入法打开，和在 App 里导入一样检查、一样先问。iPhone 以前就能打开主题、方案、资源包和备份，这次加上布局和词库。
- **改键盘大小时看得到样子**（鸿蒙、iPhone）：**大小与样式** 上方多了键盘预览，改高度、边距、边框、间距、圆角马上跟着变，拖底部边距的滑块时也跟着动。
- **「外观」里能选竖屏、横屏的键盘样式**（鸿蒙、iPhone）：鸿蒙有普通、分体、悬浮、单手，iPhone 有普通、分体、单手（在 **大小与样式** 里）。以前只能在键盘的 ⋯ 里换。
- **iPhone 的底部边距能「自己调」**：横屏、竖屏各一条滑块。以前选的无、少、多位置不变，列表里写着「以前选的」。
- 鸿蒙：没有用九键的键盘时，**输入法** 页不再列 **九键** 那一栏；折叠屏和平板上，底部边距写明了用哪条滑块。
- **长按菜单照弹出的样子改**：**按键字符和快捷键** 里点开一个键，长按菜单画成键盘上弹出的样子，几行、谁在谁旁边都一样，手指下的是首选。按住一个字拖到别的字上，两个字换位置，别的不动；左移、右移也是和旁边的字换。以前是一长串，看不出弹出来在哪儿。安卓、鸿蒙、iPhone 都有。
- **主题能调工具栏图标的大小**：每个按钮的图标单独设，也能一起设，原来大小的 80%–140%；按钮的位置、点按范围和栏高不变，放不下时自动缩小。主题制作页在 **更多 → 候选栏 → 工具栏按钮** 里拖（[写法](docs/theme-format.md#属性)）。旧版 App 照常导入这样的主题，图标是原来的大小。安卓、鸿蒙、iPhone 都有；iPhone 上要打开 **工具栏占满编码行** 才放得大，调小不用。大小和颜色都能按横屏、紧凑、无边框、深色另写；iPhone 工具栏图标（连同 ⌄ 和 ×）的颜色从此也按主题的 `toolbar` `icon-color`，鸿蒙的候选栏也认横屏、紧凑、无边框的样式。
- **导入的布局只管键在哪、什么样、点一下打什么**：长按、滑动、双击和角标都在 App 的 **按键字符和快捷键** 里设，布局文件里写的不再起作用，导入时说一句。升级时，你手机上布局里写好的长按、滑动自动存进 App 的设置，恢复 0.8.0 的备份也一样。这几样存不进去，升级后就没有了：没有按键名的键上写的（App 里也设不了，要先在做布局的网页给键起名），长按打开的命令和菜单，双击，还有 App 设置里没有的动作。自己起名的字母键，长按、滑动、角标默认和 App 里同一个字母的键一样。做布局的网页也去掉了这些项。安卓、鸿蒙、iPhone 一样。
- **缺几个键的布局也能给码表用了**：按每个码表自己要的键算：五笔只要 a–y，自然码和仓颉 a–z，二笔再加 `;`、`,` 和 `.`；没有 `*` 键也能用，只是点不出万能键。以前缺 `;` 或 `*` 的，所有码表都不能用。缺哪个键、哪个码表不能用，导入时、**用在…** 里和做布局的网页都写着。
- **布局能放更多键**：一块最多 300 个键、300 个直接打出文字的键（以前 150、100），文件最大 128 KB；滑动列能放多条、每条显示更多项；一行的键加起来太宽时自动压窄，不再拒绝导入。用到这些的布局旧版 App 会说需要更新。
- **主题写给候选栏、编码行和面板的样子，鸿蒙和 iPhone 也照着画**：候选的底色、圆角、字体、序号，编码的颜色和光标，工具栏按钮的底和亮着的颜色，剪贴板的卡片和「最近」「收藏」、文本编辑、单手模式旁边的按钮，都和安卓一样；鸿蒙的语音面板也是。以前 iPhone 只换颜色，鸿蒙用墨灰、清心、素雅时几乎看不出哪个工具栏按钮开着。主题换的图标，iPhone 的工具栏和面板、鸿蒙的文本编辑也用上了。
- **iPhone 的第一个候选和别的候选一个颜色**：以前总用强调色；现在和安卓一样，主题写了才不同，想看出空格上屏哪个就打开 **首选加底色**。
- **编码行上纠过的音节变淡**（鸿蒙、iPhone）：按偏的、错拼认出来的，在编码行里颜色淡一些，一眼看出哪里被纠了，和安卓一样。
- **「撤销」看得清了**（鸿蒙、iPhone）：提示后面的「撤销」「去导入」在墨灰、清心、素雅里几乎和底色一样，现在和安卓一样按底色调到看得清。
- **素雅、简蓝的深色版里，⋯ 面板开着的按钮看得见图标了**：以前是白图标画在浅灰的圆上。
- **学到的词存不下时，⋯ 面板最上面会说**（鸿蒙、iPhone）：手机存储满了、学到的词只留在内存里的时候，和安卓一样写一行，存得下以后不再显示。
- **「共用」写在键的下面**：导入布局那一页里，和别的键盘共用的键，「共用」两个字不再压在键上。
- **双拼能用自己分组的导入布局了**：比如把 H 和 JK 并成一键的 17 键，候选顺序单独学。布局上要有方案用的每个键（每个字母，微软还要 `;`），键多键少自己定，一个键上的字母越多，重码越多。两个字母以上的键也看点在哪一边，靠近的字母往前排；点偏到旁边的键上也能纠回来。安卓、鸿蒙、iPhone 都有。
- **纠错多了三样，各有开关**（**通用输入 → 纠错**，都默认关）：**连按了两下的键**（`nnihao` → 你好）、**漏按的键**（`zhogguo` → 中国）、**按反的键**（`zhidoa` → 知道）。全拼、双拼、注音的每种键盘都能用，实体键盘也行；编码行显示改对之后的拼音，纠过的音节颜色淡一些，学词记的是对的拼音。原来的 **纠正错拼和按偏的键** 也搬进了这个菜单，叫 **错拼和按偏的键**，开着还是关着和以前一样。安卓、鸿蒙、iPhone 都有。每种键盘能纠对多少见[拼音 · 纠错](docs/pinyin.md#纠错)。
- **双拼的 18 键、14 键、九键也看点在键的哪一边**：和拼音的 14/18 键一样，靠近的字母往前排，点在键中间不变，九键瞄着字母点时差得最明显；点偏到旁边的键上比以前更常纠回来。安卓、鸿蒙、iPhone 都有。
- **辅助码码表用制表符、空格隔开的也能导入**：每行「字、制表符、码」这样的文件以前一行都读不懂，要先改成 `字=码`；现在 `=`、制表符、空格都认，一行写几个码（`行 xd xi`）也行，Rime 词典里「字、码、词频」的单字也读得出；先写码再写字的不行，多一列拼音的要先删掉那列（[拼音 · 辅助码](docs/pinyin.md#辅助码)）。
- **码表逐字打的词，打一次就学会**：五笔等码表里单独打的 2～4 个字（前后是标点、空格、换行或什么也没有）整个算一个词，打过一次「赣江公」，`uiwc` 就打得出它；以前要在两个不同的地方见过，词库切开的还学不到。打长句时词库里没有的连着几个字也是一次就学，只有「的」「我」这类字开头、「的」「不」这类字结尾的不算。偶尔会多学几个不成词的，长按 **删除** 就好。安卓、鸿蒙、iPhone 都有。
- **笔画学词和拼音一样了**：只有用 **分词** 打的才记，词库里没有的 2～4 个字上屏两次就成你的词。没用分词、一个字一个字打的不再记（0.8.0 里打过「甜王来了」，之后用分词打会多出「甜王」），那样记下的词也不再出现；打过的词照旧排前面。安卓、鸿蒙、iPhone 都有。
- **删掉的词不再学回来**：长按 **删除** 过的词，以后不管在拼音、码表还是笔画里怎么打，都不会再自动记成你的词（以前拼音和笔画里再打两次又回来了，笔画里 **忘掉** 的再打一次也回来）。想要回来，在 **用户词库** 里手动加。安卓、鸿蒙、iPhone 都有。
- **下载改成单个文件**（安卓）：GitHub 发布页不再放 `-text.zip`、`-voice.zip` 两个压缩包。第一次安装下安装包（`.apk`）和文字包（`.youmopack`）两个文件，先装安装包，再在 **设置 → 资源包** 导入文字包；要语音输入再下语音包（[安装与上手](docs/getting-started.md#下载什么)）。
- **恢复备份后说清哪些命令这台手机用不了**（iPhone、鸿蒙）：把安卓的备份恢复到 iPhone 或鸿蒙手机，恢复完会列出你设过、这里用不了的命令，比如 iPhone 上的全选、滑选、悬浮键盘。它们没有丢，都留着，换回安卓照常（[备份和换机](docs/platforms.md#备份和换机)）。
- **终端里的中英文标点记得住了**（安卓）：终端（Termux、远程桌面这类）和别的输入框各记各的，切成什么，重新启动后还是什么；以前终端里每次重新启动都变回半角。没在终端里切过的照旧是半角。备份里也带着（[在终端里](docs/faq.md#在终端里)）。
- **发出消息以后，只看输入框里的字**：以前框清空了还拿刚发出去的那条当前文，刚开始打的几个字首选有时比较奇怪；现在和在新的空框里打一样。学习照旧：发出以后接着打的，算没有前文。
- **用空格代替逗号的，空格当逗号看**：前面写「昨天晚上下了一场 」再打 `daxue`，和前面是逗号时排得一样（大学），不再当成一句没断开的话（大雪）。在键盘上按的空格、逗号和别的标点也算在内：以前按了以后，前面的字就不看了；从符号、表情面板点的，常用语和粘贴放进去的，也接着看。只影响候选怎么排，打出去的空格不变；挨着英文、数字的空格和换行不算。
- **左边一列点定的 z、c、s 也当 zh、ch、sh**：九键打 9、点 `z`、再打 4，出「中国」，和全键盘打 `zg` 一样；全拼的 14 键、18 键和乱序17 的音节条也是；别的双拼里 z、zh 本来就是两个键，不变。编码行上显示的还是点的那个字母。
- **语音里「一会儿见」不再写成「1会儿见」，十点半、十分钟、三四公里写汉字**：量词前的「一」（一会儿、一点都不好、一栋房子）、大约的数（三四公里、七八个人、两三百块，以前会写成「34公里」）、第一到第十、不带几分的钟点（十点半、七点整）、十以内的时长（十分钟、两天、三个小时）、三成、三分之一、一季度、三室两厅，还有近千个固定搭配（二手、两边、三国、朝九晚五）都写汉字。十点二十五、十五分钟还是数字，日期、钱、百分比、电话不变。识别自己写成数字的（10点半、1会儿）一样换过来，两种语音包都管用，不用换语音包。想写成别的，在 **语音写法** 里加一条。安卓、鸿蒙都有（[帮助](docs/other-input-methods.md)）。

- **键上能写双拼的声母和韵母**：导入的布局可以在键的字母下面显示现在的双拼方案在这个键上的声母、韵母，换了方案跟着换。网页的布局编辑器里在「显示的字」选它，示例里多了一块 **小鹤 17 键**。
- **模糊音能和精确的一起排**：**通用输入 → 模糊音** 勾了音以后，下面多一个开关 **模糊音和精确的一起排**，默认关。打开后按另一个音读出的字词不再排在后面：开着 in ↔ ing 打 `jing`，「金」从第 15 个左右到第 4 个。代价是音打得准时首选错得多一些（[数字](docs/pinyin.md#模糊音)）。安卓、鸿蒙、iPhone 都有。
- **鸿蒙：导入资源包更省心**：文字包和语音包能一次选两个；比手机上旧的文字包先问要不要换，不再直接拒收；空间不够时说要多少；导入后在后台核对，之后打开 App 时满了 30 天、又在充电就再核对，坏了首页会说。手机跑不动增强语音包时，导入前就说为什么，不用等 588 MB 导完。
- **鸿蒙：输入法列表能拖动排序，删了能撤销**。
- **鸿蒙：语音包一行写着这台手机是边说边出字，还是说完一段才出**（增强包，说过几次话以后）。
- **鸿蒙：「关于」多了内置数据的版本、本机处理器、提交时间和开发者页**：开发者页里有能导出的日志（没有你打的字、词和剪贴板内容）、编辑器信息检查器、引擎出错次数。内置数据超过半年时首页提醒更新。
- **鸿蒙：没选中文字也能复制、剪切**：滑动和编辑菜单的 **复制**、**剪切** 没选中时对整个输入框做，和安卓一样；输入框是空的会说「没有内容可以复制」。复制完提示「已复制」，光标留在原处，接着打的字不会盖掉它。剪切先确认文字已经复制好才删；应用不让读全部文字时不动，并说一声。
- **iPhone：没选中文字也能复制、剪切**：滑动和编辑菜单的 **复制**、**剪切** 没选中时对整个输入框做，和安卓一样；剪切后提示「已剪切」。iPhone 一次只给键盘看光标附近的几句，键盘会先从头到尾读一遍；读不全的（很长的文章、带图片的）不动，剪切超过 500 字的也不动，都说一声（[说明](docs/platforms.md)）。
- **iPhone：光标在最开头时，⌫ 上滑（清除）删掉后面的全部文字**，和安卓一样，点 **撤销** 放回来；后面有图片或超过 500 字时不动，并说一声。
- **iPhone：光标能上下挪了**：编辑面板多了 **↑ ↓**，按住空格左右挪过以后上下挪、⌫ 左滑以后往上挪都能跨行，**光标上移**、**光标下移** 也能设成滑动。按真正的换行走，自动折成的几行算一行。
- **鸿蒙：回车键直接发送**：**通用输入** 里打开后，QQ、微信的聊天框里点回车就发送，长按回车换行。默认关。
- 导入给以后的 App 做的布局时，说的是要更新 App，不再说读不进来。
- **旧手机上打字更跟手**：笔画每次切过来后第一次按分词不再卡一下（文字包 v5 起；旧文字包头一次用时先整理一遍，之后就快），英文全键盘每个键快了一倍，九键和 14、18 键第一次按 U 拆字也不停顿。
- **并入基础词库的词笔画也打得出了**：用 **分词** 打，排在词典自带的词后面。鸿蒙、iPhone 上，五笔这些码表以前也打不出这些词，现在和安卓一样能打；升级后打开一次 App，它会在后台整理好。
- **鸿蒙：条目多的页面打开快了**：几千条的英文词库、自定义短语、常用词、快速输入，打开时不再卡一下；导入主题时，页面也不再卡住。

- **iPhone 的候选栏和安卓一样了**：太长的候选（第一个除外）写到半条栏宽就截成「…」，后面的候选看得见，点了、读屏念的还是整个；英文的词三个一排、一样宽；开着 **空格上屏联想词** 时标出空格会上哪一个；长拼音跟着光标滚，也能左右拖着看；展开候选里也有五笔这些的编码提示；在 ⌄ 上往下滑收起键盘；只说一句的提示停 1 秒，不再停 3 秒。
- **鸿蒙、iPhone：主题带的布局用上了**：主题包里的注音、笔画、乱序17、表情、展开的候选（鸿蒙还有宽屏旁边的数字区、符号栏）按主题的画，以前画的是自带的；导入时写明有哪几块、哪些用不上，26 键、九键这些没有全部放进 外观 → 布局（iPhone 是 设置 → 布局）时也说一声。和安卓一样；只是太大的一块（超过 64 KB 或 500 个键）不用，画自带的。
- **鸿蒙、iPhone：按键边框选「无边框」时，自带主题的空格、回车和安卓一样还看得见**；滑动弹出的菜单照主题画图标；键上设了很长的字，气泡会缩小、截短，不再比键盘还宽。
- **做键盘的网页能用正在做的主题预览**：在 **做主题** 里做到一半的主题，换到 **做键盘** 就照它画，深色浅色都有，**主题** 里多一项 **正在做的主题**，随时能换成别的。打开的 `.theme` 也画出背景图和它自己的图标了。

### 修复

- **导入的皮肤更像原来的样子**：百度画成图片的字母不再撑满整个键；中/英键、逗号句号键和搜狗单独画了的键用它自己的样子；百度盖满键盘的那张图不再丢掉；按键图标和原来一样大；同文首选候选的底色、FlorisBoard 单独写的退格、符号键转过来；和底色混在一起看不清的字换成看得清的。
- 有几类皮肤原来导入不了，或导入后主题不能用：圆角太大、字体文件是坏的、名字全是看不见的字符、图片名大小写不一致。现在能导入，少了的写在「以下没有转过来」里。同文的键盘没有退格或回车时不再当键位导入。
- 导入很大的皮肤时内存占得少了；鸿蒙、iPhone 上导入到一半离开主题页，转换会停下，不留下东西。
- 鸿蒙、iPhone 和网页制作页：有些百度皮肤为了防解包改乱了压缩包的标记，以前导入不了，现在能导入。真正加密的仍然导入不了，会说明原因。
- 鸿蒙：导入加密的搜狗皮肤时，说明可以先在网页的主题制作页里转。元书的 `.hskin` 说的是暂不支持，不再说没找到键盘。
- 网页制作页：主题带背景图时，预览里「工具栏」那一条也画出背景图，不再是一块纯色。
- 网页制作页：用输入法打字、还没选字时页面正好重画，打到一半的拼音不再留在字前面。
- **鸿蒙：语音说过的话不再留在键盘的内存里**：以前最近说的 4000 字以内一直留着，直到键盘关掉（没有存下来，也没有拿去学）。现在只有会问「要不要记住」的输入框才留，离开输入框就清掉；密码、验证码、数字、电话、日期这些框里说的不留。
- 分体键盘上用微软双拼，长按 L 选 `;` 现在打得出 ing 了（以前打出的是分号）；什么都没打时还是「；」。
- 鸿蒙：用按键图片或背景图的主题，键按过松开后，按键图片和它后面的背景图会没了，剩一块纯色方块，有时整个键盘的图都少几张。现在图一直都在。
- **显示成圆点的内容，从分享面板里复制不再变成能看见的**：剪贴板里长按它点 **分享**，再点系统面板里的「复制」，剪贴板里原来会多出一条不打圆点的；现在照样是圆点、还是一条。
- **iPhone：长按符号面板里的符号有同类的了**：`$` 弹出 `¢` `€` `£`，`1` 弹出 `¹` `½`，滑过去松手就打出来，和安卓一样。「最近」一栏里的点了就是，长按没有。
- **鸿蒙、iPhone：长按出的字符框和菜单从按的键上展开**，不再一下子跳出来；主题写了气泡、长按框、菜单的动效时照主题的来，和安卓一样。打字快时气泡不播。**禁用动画** 和系统的减弱动态效果照样管用。
- iPhone：**单手模式** 换边时键盘滑过去，退出时展开，不再直接跳过去。
- iPhone：打开剪贴板、表情、⋯ 这些面板时宠物藏起来，和安卓一样；手指刚碰过键盘、候选栏时扫到宠物不算点它；设了双击时，点了宠物马上按键，先做宠物的事再打字；两根手指按着宠物不算；长按拿起宠物时振一下。
- **鸿蒙：系统字号调大后，键盘上方提示的按钮又点得到了**：提示的字多时，后面的 **去导入**、**撤销** 被挤出屏幕，现在字折行，按钮总是完整的。
- **鸿蒙：在终端应用里打字和安卓一样了**：HiSH、Termony、RSSH、云枢终端、Electerm、Shell360、LeanTTY、Sshairy 里，中文标点默认半角（切换只管终端），打的命令不学，括号不成对，英文不提示、不改，好几行的内容不粘贴进去、免得当场执行（[说明](docs/faq.md#在终端里)）。
- **鸿蒙：数字、电话、日期、验证码框里切到英文，也提示单词了**。验证码框里只提示，不改正、不大写，也不学。
- 鸿蒙：手机发热或开着省电模式时，增强语音说完一段出一段，不再越说越慢。
- 用增强语音点麦克风说话，手机发热、开着省电模式（安卓）或者识别中途变慢（安卓、鸿蒙）时，说完马上点结束，最后一段（只说一句就是整句）会没了，还提示「没有听清」；现在先识别完再上屏。还没上屏就离开输入框的，会说一声没有上屏。
- 鸿蒙、安卓：语音说到一半换了框，「两点半」和「2:30」、「三比二」和「3:2」这样写法不同的数字，提示的后半句接得更准。鸿蒙上语音没写进去时又打了字，能确定框里没有的那段会提示，不再丢掉；说不准有没有的只写出来（「可能没上屏：…」），没有 **放到这里**，免得打两遍。
- **读屏念得出单手模式、悬浮键盘开没开**：鸿蒙的 **⋯** 面板里这两个和 **手写**、**按键音**、**振动**、**单词提示** 都没念状态，iPhone 的 **⋯** 面板和工具栏里单手模式没念。
- **有的主题选中的格子看不清字**：简蓝、素雅的深色版里，长按弹出的符号选中后是白底白字；现在换成和 **⋯** 面板亮起的按钮一样的颜色。清心、橙风、墨灰、奶油这些主题里太淡的选中格子、首选词、候选编号也加深了一点。安卓、鸿蒙、iPhone 一样。
- 鸿蒙：**编辑菜单** 放在滑动列、宠物、两指手势里点了没反应，现在打开 **文本编辑**，和安卓一样。
- 鸿蒙：五笔的 **按键显示** 选了全部字根时，**按键字符和快捷键** 里不再给没改过的键也各写一行「字根占了位置」，只说你自己设的。
- **鸿蒙、iPhone 的备份恢复到安卓，不再把 26 键、九键改过的键抄到乱序17、笔画上**：0.8.0 做的旧备份也一样，恢复出来就是原来手机上的样子。
- **鸿蒙、iPhone：系统字体画不出的表情和符号不再当候选**：旧系统上，新出的表情、少见的符号和拆字打出的生僻字以前显示成方框，现在不列出来，和安卓一样。
- iPhone：14 键、18 键和双拼九键上也能画笔画、声调了，以前画了没反应。
- iPhone：乱序17 点偏了也按落点纠错，和全键盘一样。
- iPhone：滑动列滑下去以后，键盘重画（比如回车键换了字）不再跳回最上面；两根手指同时按在一列上什么也不打，以前会各打一项。
- iPhone：导入的布局里写明上屏「,」的键，打中文时不再变成「，」；数字键盘布局里只在完整数字键盘出现的键不再缺。
- iPhone：选中很长一段（约 400 字以上）再剪切、复制，中间的字会丢：系统只把这样一段的头尾给键盘，所以现在不动它，并说一声，⌫ 上滑、左滑也不删它。
- iPhone：⌫ 上滑、左滑只删到前面的图片为止，删掉的字都能 **撤销**；以前连图片一起删，撤销后图片变成一个方块。
- iPhone：网页里光标在换行后面时，⌫ 上滑可能多删一个字，不会了。
- iPhone：清除、删掉的字点 **撤销**，不会再放进网页里的另一个输入框；没开「允许完全访问」时、在用户名和验证码这类框里也能撤销了，密码框除外。
- **鸿蒙：导入词库或学习记录的同时打字，打的字母不再丢**：等你打完这个词再导入。点进一个全选着字的框马上打字，第一个字母也不再丢。
- **鸿蒙：应用刷新同一个输入框时，按着的键和写了一半的字不再丢**：按住 ⌫ 会接着删，手写的笔画留在原处。换到别的框、密码框照旧重新开始。
- 点编码行里的一个音节选字，选的字（或者它和旁边的字连成的词）是平时不主动列在首页的那种时，编码行后面的拼音不再变成一串数字或按键。安卓、鸿蒙、iPhone 都有这个问题。
- 再点一次编码行里选过的少见字（比如「蜥」），它照样排第一，按空格不再把它换成别的字。安卓、鸿蒙、iPhone 都有这个问题。
- **自动学到的词改读音，词不再丢**：在 **自动学到的词** 里 **编辑** 一个词、只改拼音不改字，以前改完两个都没了；另外手动加过同样的字（读音不同）的，编辑或改字时也会一起没了。现在都在。以前丢的，在 **手动添加的词** 里加回来就好。只有安卓有这个问题。
- **删词后又打了字，也能撤销**：在用户词库里删掉词，中间又学到了别的，以前点 **撤销** 说「已经撤销不了了」；现在照样回来，中间学到的留着。手机存储满时撤销没成会说出来，**撤销** 留着再点；以前词只回到内存里，重启又没了。只有安卓有这个问题。
- 手机存储满了的那段时间学到的词、固定和删掉的词，腾出空间后会补存下来，不再丢；这时导入的词表没存下就不导入，直接告诉你，以前要等键盘重启后才发现没了。安卓、鸿蒙、iPhone 都有这个问题。
- **清空学到的** 勾上全部清空时，手动加的词和屏蔽的词因为存储满没清掉的，会说没清掉，腾出空间再清一次就行；以前说清掉了，重启后又回来。安卓、鸿蒙、iPhone 都有这个问题。
- 两次导入都有的词，撤掉一次导入后还在，不再跟着一起没了。安卓、鸿蒙、iPhone 都有这个问题。
- 学习记录的文件坏了一小处时，坏处后面学到的词不再跟着丢：以前坏的地方不巧，后面的就读不到了。安卓、鸿蒙、iPhone 都有这个问题。
- 导入「带 BOM 的 UTF-8」文本（旧版 Windows 记事本存的）时，自定义短语的第一条会丢，也不提示；现在读得到。安卓、鸿蒙、iPhone 都有这个问题。
- 鸿蒙：开着自定义短语、常用词或语音写法时，从文件管理器打开备份并恢复，回来再改一条，会把恢复出来的列表盖掉；现在回到这一页会重新读。
- **存储卡顿时打字不再跟着卡**：记住你打过的词要写文件，以前按键要等它写完，手机的存储偶尔慢一两秒，那一下按键就跟着慢。现在在后台写，写不进去照样会提示。
- **码表里没打完的词不会因为接着进密码框被记住**：五笔打了「家家甜王」，换拼音接着打「王」，再点进密码框，以前「家家甜王」会当成一个词记下来。
- 安卓上按住 **分词** 时，另一个手指点空格把词上屏了，松手不再多打一个「‘’」。
- 工具栏、编辑面板的方向键在输入框最前、最后再点，不会跳到别的输入框去了。只有安卓有这个问题。
- 二笔的 `;` 键、仓颉的 `*` 键一直在，不再因为某个键的滑动能打出它就不显示。
- **单字的读音清理了一遍**：词库里 2,200 多条古音、台湾读音和查不到出处的单字读音去掉了，打 `pi` 不再出「被」，打 `xuan` 不再出「县」；少见的读音排到常用字后面，`zhuo` 先出「桌」再出「着」，`chong` 先出「冲、虫」再出「种」。词不受影响。「唔、帧、骰、豉、鳜、嘞」按常见的错音（`en`、`zheng`、`shai`、`shi`、`jue`、`le`）照样能打，字的上方标出正确读音。要用新的文字包。
- 鸿蒙：导入的字母键盘布局给五笔等码表用，选了没有变化。现在五笔、五笔拼音、仓颉、自然码、二笔都用选的那块打字，**⋯ → 切键盘** 和 **输入法 → 码表键盘** 里也能换；在安卓上选好的跟着备份过来。
- iPhone 上拼音用分组和 18 键、14 键不一样的导入布局时，按键没有反应，已修。
- 鸿蒙、iPhone：导入的 18 键、14 键布局把两个字母上下叠着写的，点偏到这样的键上按上下看靠近哪个字母，和安卓一样；以前按左右看。
- 点地球键换输入法后马上离开输入框（回桌面、切到别的 App），回来时编码行上不再一直挂着「拼」「双」「En」。
- 九键等从左边一列挑读音时，学习记的「是不是改选」对了：先选了「你」再挑 `gao`，算改选，选两次「你高吗」才排第一；挑了以后第一个候选没变的（只打 744 就挑 `shi`、接着打完「时间」；注音打 ㄕ 就挑 ㄕ），不算改选。以前学到的不变。
- 长按笔画查出的字（和别的带字卡的候选）点 **屏蔽**，确认的那句话在字卡下面右边被切掉；现在换行，整句看得到。只有安卓有这个问题。
- Android 12 及以下，手机是别的语言、**界面语言** 选了中文时，快速输入的提示和备份等提示不再是手机的语言。恢复的备份里选了别的 **界面语言** 时，设置页也跟着变，不再只有键盘变。
- 第一次点麦克风、答完录音权限后，键盘自己回到原来的输入框，不用再点一下（Android 11 及以下）。
- 把 0.7.3 的备份恢复到新手机，第一次切到没开过 **调频** 的码表（或关过的笔画）时，也提示一次候选现在怎么排。安卓、鸿蒙、iPhone 都有。
- 在网页的输入框里长按剪贴板面板的一条、点 **收藏** 或 **删除**，或点垃圾桶清空最近，面板有时会自己关掉，**撤销** 的提示也跟着没了；现在键盘上弹出的菜单（剪贴板、长按工具栏按钮、**键盘**、**清掉最近**）都不抢输入框的焦点，面板和提示都留着。只有安卓有这个问题。
- 长按候选、剪贴板卡片这些弹出的菜单开着时按返回，只关菜单，不再把整个键盘收起；接实体键盘时的候选窗也一样。只有安卓有这个问题。
- 双拼编码行里移光标，光标停在声母和韵母之间：`shang` 是 `sh|ang`、`hao` 是 `h|ao`，以前落在 `sha|ng`、`ha|o`；点这一行、滑空格、按方向键都一样。微软双拼的 `o` 这类只占位、不显示字母的键，光标停在它后面时在音节前面。安卓、鸿蒙、iPhone 都有。
- 开着幽默输入法的设置页、用过实体键盘后换到别的输入法再换回来，候选栏不再一直空着（编码照常显示，中英文都没有候选，要重启应用才好）。只有安卓有这个问题。
- 鸿蒙：**清空学到的** 的确认框写全了：表情的「最近」也清，快速输入留着，这次安装存的自动备份一起删、之后不能「退回恢复前」。**快速输入** 页写明为什么有的条目没有关键词。
- **做主题的网页**：有浅色、深色两版的主题，切到深色时点 **加一个** 颜色不再报错，两版都会加上；阴影写错时提示的模糊上限改成对的 16dp。
- **做主题的网页会提醒两件事**：字体文件读不出来；按键图片加起来太大，安卓上会缩小着画、可能发糊。只是提醒，照样能保存。
- **做主题的网页**：预览换成仓颉、二笔、自然码时，有它们自己的 **拼**、`;`、`*` 键和仓颉字根；按键图片的文件名带空格也能打开和保存；浏览器中途关掉草稿库后，草稿会接着存。
- **做主题的网页**：背景页调遮罩、模糊时，量字清不清楚不再让页面卡一下。
- 给 AI 用的主题技能包：预览图里模糊的背景图，四边不再发虚。
- **语音：模型还在加载时连说两句，第二句不再丢**。
- 语音：两段话接起来的地方不再连着打出两个标点（「，。」「？？」）。
- 语音：识别跟不上时，松手后麦克风也很快关掉（安卓两秒多，鸿蒙一秒）；取消、来电话、离开输入框时马上关。识别卡住回不来时，约 15 秒后把听到的上屏并结束，不再一直停在「识别中…」。
- **语音也避开带字母的屏蔽词（A股）和屏蔽的整句**：有别的听法就写别的。
- **两个拇指同时按一个大键，两下都算**（18 键、14 键开着左右滑时）。
- 恢复动过手脚的备份后，鸿蒙、iPhone 的键盘不会再一打开就退出。
- 长按字符超过 16 个字的不再悄悄截短，会说明加不进去。
- iPhone、鸿蒙：恢复备份时，备份里没有的自定义短语、常用词、生僻字屏蔽、快速输入和标点等配置会清空，鸿蒙还有语音写法，和安卓一样，确认框里写着，能 **撤销上次恢复**。备份时太大没带上的不清，安卓也是。以前的版本在 iPhone、鸿蒙上做的备份照旧不清。
- iPhone：开着旁白，长按一个键会念出弹出的那一排，滑到哪一项念哪一项。
- iPhone：恢复带来的导入词超过键盘放得下的，先合并的是键盘也会查；存不下改动时会说，下次打开 App 再试。
- iPhone：关掉 **跟随系统深色模式** 时键盘留在当时的主题，不再跳到别的主题。
- iPhone：加常用词时猜出的拼音先给你看，再点 **确定** 才存；存不了、导入没做完会说清楚，填的字都在。
- iPhone：辅助码码表还在 iCloud 里没下载的，先下载再导入，不再说读不出来。
- iPhone：从网页复制的文字里，引号、破折号、©、× 这些不再变成 `&ldquo;` 一类的代码。
- iPhone、鸿蒙：导入主题中途断了再导一次，不再多出一个一样的布局。
- iPhone：恢复 iPhone 或电脑做的备份，确认框里写对了是哪种设备；在 **备份与恢复** 里选了只有学到的词的备份，会说该去哪一页选。
- iPhone：设置里 **中英混输**、**简拼**、**拆字** 的说明补上了双拼、14 键和 18 键的打法。
- 皮肤和内置主题同名时能导入了，名字后面加「（皮肤）」；同文等皮肤的回车键颜色和功能键一致。
- 快速输入和 Unicode 输入不会再同时开着抢按键。
- 安卓：输入法删光时留下拼音和英文，不再变成「不可用」。
- 读屏：注音键盘的声调键读「一声」到「轻声」。
- 长按候选菜单里的「自定义词组」改叫「自定义短语」，和设置里一样。
- 鸿蒙：用过蓝牙键盘后把它关掉或拔掉，换到别的应用（或回一下桌面）再点输入框，屏幕键盘和光标旁的小窗都不出来。现在光标旁就有键盘图标，点它屏幕键盘就回来；**显示候选窗口** 改成禁用，屏幕键盘直接回来。
- 鸿蒙：接着选几个词库文件并入用户词库，以前只导入最后一个，也不提示；现在下次打开键盘时挨个导入，每个的结果都写出来。
- 鸿蒙：**学习备份** 里恢复、退回做完以后，回到这一页会说做成没有；还有恢复在等时，**退回恢复前** 先不能点，以前点了退掉的是刚排的那次。
- 鸿蒙：在设置里恢复宠物的默认位置、或恢复备份以后，键盘上的宠物马上到位；悬浮和贴底的键盘各记各的位置。
- 鸿蒙：开着读屏时，文本编辑里的箭头和 ⌫ 双击有反应了；系统关了动画时，按键动效和宠物也停。
- 鸿蒙：点候选栏上的剪贴板提示没能上屏时，提示留着，能再点一次。
- 鸿蒙：手机空间不够、词库没能并入基础词库时，不再留下半个。
- **设置里的对话框，打了一半的字不再丢**：对话框开着时从键盘的 ⋯ 打开别的页，先问要不要放弃；以前对话框留在新的一页上，点 **确定** 什么也没存。加自定义短语、地址后缀时转屏，打的字也还在。只有安卓有这个问题。
- **编辑剪贴板内容时，转屏、切到别的应用都不丢**：改过了再按返回、点旁边或点 **取消**，先问要不要放弃；没存上会说。两条改成一样的内容会并成一条，撤销删除也不再多出一条。只有安卓有这个问题。
- 学习备份页的 **从备份恢复** 改叫 **恢复学到的词**，鸿蒙和 iPhone 也改叫这个名字；引导里的「以前用过？从备份恢复」也认 **备份全部** 的文件，**备份与恢复** 的 **从备份恢复** 里选了学到的词的备份也照样合并（安卓）。
- 引导里划过中文输入法那一页，和点 **下一步** 一样会保存；最后一页会说还没有文字包。安卓。
- 导出主题、双拼方案写到一半失败，不再把要替换的那个文件清空。只有安卓有这个问题。
- 手机存储满、输入设置存不下时，会提示一次，等有空间了再存。安卓。
- 正在导入资源包时不能恢复备份，恢复备份时也不能导入：恢复完要重启，会把导入打断。安卓。
- 从面板回来，英文句首照样自动大写（安卓、鸿蒙）；宽屏九键旁边的标点跟着中文标点、半角标点变（安卓）。
- 关掉的自定义短语，编辑以后还是关着；它不再有拖动的把手，排在哪儿由 **候选位置** 定。安卓。
- **开源软件许可** 页列出了用到的 Rust 库和各自的许可全文。安卓。
- 只说一次的两条提示（注音怎么打出繁体、怎么让它记住一个词）停 8 秒。安卓。
- 一个手指在 18 键、14 键的一个键上，或在空格、退格上滑动时，另一个手指点这个键不再没反应。安卓、鸿蒙、iPhone 都有。
- 自己分组的布局给双拼用时，**用在…** 里双拼打着勾，也能取消了。只有安卓有这个问题。
- 接实体键盘打字时转屏，候选窗不再跑到左上角盖住内容。只有安卓有这个问题。
- 在密码框、无痕框里粘贴，不再为了「重复上屏」多读一次剪贴板。只有安卓有这个问题。
- 重启手机还没解锁时，键盘用的是最近的设置，不再漏掉在键盘上改的那几项。只有安卓有这个问题。
- **常用词、语音写法、用户词库、九键字母的对话框，转屏后打的字还在**；从键盘的 ⋯ 打开别的页也先问。语音写法 **删除全部** 能撤销。安卓。
- 导出自定义短语、常用词、语音写法、布局写到一半失败，不再把要替换的那个文件清空。只有安卓有这个问题。
- 开着读屏时，输入法、邮箱后缀等列表每一行的按钮会读出是哪一行的，也能用 **上移**、**下移** 排顺序。安卓。
- 鸿蒙：在 **按键字符和快捷键** 里改了几个键，不离开这一页又设宠物手势，再改别的键时，前面改的键不再丢；**全部恢复默认** 撤销后再选手势，别的手势也还在。
- 鸿蒙：键盘上拖过宠物的，设置里 **宠物位置恢复默认** 马上能点；以前常常是灰的。
- 鸿蒙：**学习备份** 里的恢复、退回还没做时，**备份全部** 和 **从备份恢复** 会说先打开一次键盘；以前备份里少了那份学习，或者把刚恢复的又退掉。清空学到的，也不再被排着的恢复带回来。
- 鸿蒙：恢复的备份里导入的词太多、键盘放不下时，放不下的不恢复，并说有几个，手机上原来导入的都留着；以前备份里的也全留着，之后别的词库都导入不了。
- 鸿蒙：恢复时选错了文件（学到的词的备份、**备份全部** 的文件），会说该到哪一页恢复它。
- 鸿蒙：设置里开着一条滑动列的编辑框时，在键盘上挪了别的滑动列，保存后不再退回去。
- 鸿蒙：读屏念得出各页右下角 ＋ 是加什么；**地址后缀** 每行有 **上移**、**删除**，开着读屏也能排序、删除。
- 鸿蒙：加自定义短语、常用词、语音写法没存上时，对话框留着，填的字还在。
- 鸿蒙：在剪贴板面板删掉一条后，候选栏不再提示粘贴它；历史上限设成 0 时，面板写明复制的内容不会留下。
- 鸿蒙：正在写双拼方案时从别的应用打开文件，写了一半的不再丢；从键盘编辑关键词和内容都一样、只有注释不同的快速输入，打开的是点的那条。
- 鸿蒙：主题里很大的按键图片，圆角和边不再画歪。
- 鸿蒙：**宽屏时窄键盘旁边** 选「两侧符号栏」时，中间的九键不再看不见、点不到。
- 鸿蒙：「刚才没上屏的」提示着时换输入法，提示和那段字都留着；词库没能读出来的提示也不再盖掉它。
- 鸿蒙：键盘面板上选中的一格、输入法和 **确定**，浅色主题下也看得清；读屏念得出选了哪个输入法、文本编辑的 **选择** 开没开。
- 鸿蒙：**关于 → 使用说明** 打开的是这一版的说明。
- 安卓：语音说到一半点了发送，后面说的接着打进去。以前前面的字最后识别成了别的写法时，后面的要自己点提示才进去。
- 工具栏的 **隐藏键盘** 改叫 **收起键盘**，和别处一个名字（安卓）。语音时盖层上写「等字出齐，再点这里或麦克风结束」（安卓、鸿蒙）。
- 安卓：恢复 0.7.1 及更早的备份时，没能恢复的自定义布局会说出名字。
- 恢复备份后不久点 **清掉最近**，会说清楚是从几点起清的（恢复以前学到的分不开，清不掉），以前只说「已清掉」。
- 鸿蒙、iPhone：点 **清掉最近**，表情、颜文字、符号面板的「最近」里这段时间用过的也清掉，和安卓一样；以前还留着。
- 鸿蒙：在幽默自己的框（设置搜索、编辑条目）里点的表情、颜文字、符号，不再记进 **最近**，和安卓一样。
- 鸿蒙：并入基础词库的词因为文件坏了打不出时，打开 **基础词库** 页就会修好；以前有的坏法看不出来。
- 网页里手写到一半，点到另一个字数一样的输入框，写了一半的字不再跟过去。只有安卓有这个问题。
- **做主题、做布局的网页**：刚打开、还在读草稿时拖进来的文件，不会再被草稿或新建的盖掉。
- 拼音里按笔画或拆字查出字以后点声调，读这个声调的字留着，以前全都没了。安卓、鸿蒙、iPhone 都有这个问题。
- 码表里用拼音反查时，删掉或撤销一个词以后，候选旁的编码还在。安卓、鸿蒙、iPhone 都有这个问题。
- 长按一个词看字卡，每个字的笔画数和单看这个字时一样（籠 23 画）。安卓、鸿蒙、iPhone 都有这个问题。
- 按笔画或拆字查出的生僻字（比如 𠮨）也标读音了，按拆字查出的也能屏蔽。安卓、鸿蒙、iPhone 都有这个问题。
- iPhone：导入的 Rime 词库（`.dict.yaml`），名字后面不再带着 `.dict`。
- 安卓：输入引擎没能加载时，首页和 **资源包** 页不再说还没有文字包；资源包页在问要不要替换时去恢复备份，会说先去那里选。
- iPhone、鸿蒙：打着拼音时滑「收起键盘」「切键盘」，拼音不再丢，先上屏第一个候选。打着字从 ⋯ 里换成九键或换回 26 键，字母不再跑进输入框，和安卓一样清掉（换成别的键盘也一样）。
- iPhone：键盘说提示时（如没开「允许完全访问」的那句，停 8 秒），下面的工具栏还在、能点，⋯ 也打得开；以前整条工具栏会不见，要等提示收起。
- **鸿蒙、iPhone：注音、笔画、乱序17 上打开快速输入，键盘换成 26 键**，能打英文关键词了，退出后换回原来的键盘。和安卓一样。
- **鸿蒙、iPhone：导入的布局里，这些键点了有反应了**：换输入法、快速输入、Unicode、换行，和原样打出一个字符的键（`code:`，不随 Shift 变）。左右滑的滑动列也照布局画成横的，以前画成竖的。
- 鸿蒙、iPhone：五笔选了 **全部字根**、键盘高度是 **紧凑** 时，键上改显示键名，字根不再挤成一团；换回别的高度又是全部字根。和安卓一样。

### Main changes

- **双拼 takes an aux code typed straight on**: after the pinyin, one or two more letters are the code of the last character, with no tap on **形**. With 小鹤 and 鹤形, `ulpbf` puts 「双拼」 first (拼 is fk). The letter may be the next syllable's too, so both are read and the one that reads better leads. Turn on **双拼直接接着打** under **Shared input → Pinyin → 辅助码**; it is off by default, and works on 双拼's 26 keys, with a scheme you imported too. Beside it, **候选栏显示「形」**, on by default, hides **形** when off. On Android, HarmonyOS and iPhone.
- **Variables in more places, and the time they show moves by itself**: a quick input entry and the sliding column beside the nine keys and the number pad can be ticked **使用变量** too, so `$year年$month月$day日` is today's date; a custom phrase's editor has the same tick, **插入变量** and 现在打出 instead of a `#` to remember (phrases written with it still work). The time in candidates, key corners, bubbles and the column turns with the minute, or each second where it has seconds, without closing the keyboard; what goes in is always the value of the moment you tap. Text with a `$` stored before stays as it is. On Android, HarmonyOS and iPhone.
- **Six more built-in aux codes**: **魔然**, **墨奇码**, **鹤形**, **虎码首末** and the first two letters of **五笔 86** and **五笔 98**, chosen in **Shared input → Pinyin → 辅助码** with no table to find and import. All but 虎码首末 and 五笔 work on 乱序17 too. The tables are in the new text pack (v5); with an older one the six say they need it. On Android, HarmonyOS and iPhone ([help](docs/pinyin.md#内置的码表)), but for 魔然, which the iPhone does not carry and can [import](docs/pinyin.md#iphone-上用魔然). The codes of 鹤形 and 虎码首末 come from 万象拼音's file and are removed if their authors ask.
- **What a swipe or a long press shows is what it types; only a tap is code**: while Chinese is typed, a letter, digit, `'`, `*` or `;` swiped or picked from a long press goes in as itself, after the first candidate (`woyou`, then 3 swiped, is 我有3). Before, some went into the code, digits picked a candidate and z swiped up split the syllable. U held still opens 拆字, and 注音's nine keys still take the symbols and ˙ held as code. English, hardware keyboards and taps are unchanged.
- **A swipe or a long press can be another key's tap**: **Key** in **Key characters and shortcuts** takes a letter or `;` `'` `*` `/`. X swiped up as **Key** z looks a word up by pinyin in 五笔.
- **Repeat the last text** types what last went in again: a word, a sentence, a symbol, an emoji or a paste. Nothing from a password or private field is kept, and it is forgotten as the keyboard is put away.
- **The cursor one step left, right, up or down** can be a swipe too.
- **More commands** for a key's swipe, a scroll list, two fingers or the pet: the **2nd / 3rd candidate**, **Chinese/English**, **switch to a named input method**, **new line** (a line break, not Return), **delete the word before**, **kaomoji**, **clipboard favourites**, **one-handed mode**, **key sound** and **key vibration**. On Android, HarmonyOS and iPhone.
- iPhone: **hold Return** and let go to break the line, now also where Return is Send (it used to send), as does 换行 in the locked clipboard. An app that itself sends once it sees a line break in the text still does.
- **HarmonyOS: the toolbar's key sound and vibration buttons work**: a tap did nothing before, the setting never written.
- **Wubi and the other code tables can be typed on the 18, 14 and nine keys, and on layouts of your own groups**: choose it in **Input methods → Wubi → Keyboard**, or **⋯ → Switch keyboard** while typing. Wubi, Cangjie, Ziranma, Erbi and Wubi Pinyin each keep their own choice; the full keyboard stays the default. Press the key each letter of the code is on once; the full code is shown beside each candidate, and a letter can be fixed at the right of the code row (in the left column on the nine keys). The **拼** key looks characters up by pinyin on the same keyboard, for Wubi too. Imported nine-key and grouped layouts work for the tables as well. On Android, HarmonyOS and iPhone.
- **Wubi can be typed in whole sentences**: turn on **整句连打** in **Input methods → Wubi** (off by default) and type codes on end with no space; the app parts them into words and Space commits the sentence. Tap a part of the code row to change that word, or press **分词** (in ⇧'s place) where it parted them wrongly. What you change is remembered, and a new word is learned once it has gone in whole twice. For the 86 and 98 versions, on the full, 18, 14 and nine keys and on layouts of your own groups. Wubi Pinyin has it too, switched on its own page, with codes and pinyin mixed in one sentence; a word its table has only in pinyin, with no Wubi code, counts as new there. On Android, HarmonyOS and iPhone ([more](docs/other-input-methods.md#五笔整句连打)).
- **A floating voice keyboard**: two rows over the app, which is not pushed up and takes touches all around it. Hold to talk, lift to type; space, delete and Return are there, four places on top hold marks, words of yours or commands, and one tap takes back all that was just said. Open it with **悬浮语音键盘** in the toolbar's **⋯**, or put it on a key's swipe, a two-finger gesture or the pet; it needs the voice pack. Android and HarmonyOS ([more](docs/other-input-methods.md#悬浮语音键盘)).

### Smaller changes

- **[Skin converter](https://sraw.github.io/youmo-ime/theme-maker/convert/) on the web**: choose another keyboard's skin (Baidu, Sogou for phones, iFlytek, QQ, FlorisBoard, Trime) and it becomes a theme of this one: a preview by day and by night, what could not be converted, the `.theme` to download, or on to the theme maker with it. The file stays in the browser; nothing is uploaded.
- **Sogou's self-made skins and those that only change the wallpaper import** (`.ssf`): their keys' looks, wallpaper and text colours, on the app's own layouts. So do an iFlytek `.it` made from its published template, QQ's `.qisx`, and a GitHub repository with its theme in a subfolder. The web maker too.
- **The number area beside the nine keys on a phone turned too**: with the split style, only an unfolded foldable or a tablet had it and a phone's other side stayed empty. It follows **宽屏时窄键盘旁边** (**空着** leaves it empty, **两侧符号栏** puts symbol columns either side); the 14 and 18 keys, strokes and zhuyin nine keys too. Where there is no room it stays empty. Android, HarmonyOS.
- **Each keyboard its own style, normal or split**: **外观 → 大小与样式** has a new page, **每个键盘单独设置**: the 26 keys, the nine, 14 and 18 keys, 乱序17, strokes, zhuyin, zhuyin nine keys and the letter layouts you imported, each upright and turned: follow the general setting, normal or split. With normal in general and split for the nine keys turned, the nine keys have the number area beside them and the 26 keys still fill the width. What you leave alone follows the general setting, as before. Android, HarmonyOS.
- **Imported 26-key layouts now dock at a side when split**: one whose file has no `on-split` used to fill the width; it now sits at a side as the nine keys do, with the number area beside it. Write `on-split="none"` to fill the width as before, or `on-split="split"` for two halves. Android, HarmonyOS.
- **HarmonyOS asks to remember a word voice got wrong once you fix it**: delete the whole word, type it again in pinyin or by hand, and above the keyboard it asks 「让语音记住『徐婧』？」. Tap **记住** and it goes into your added words, right the next time you say it; leave it and the word is not kept (only how often it asked, on the phone). **语音输入 → 改错后问要不要记住** turns the question off. As on Android.
- **HarmonyOS and iPhone have the first-run guide**: how to turn the keyboard on, which input methods to tick, pinyin's keyboard and Shuangpin's scheme, restoring a backup, and a few pages of features, as on Android; someone already typing with it is not led through it after an update. An update is followed by an introduction of its large changes (0.8.0's this time), until **以后不再显示** is ticked; earlier ones are under **关于 → 版本介绍**.
- **A key's long press can be changed from the key**: over the characters a held key shows there is now a narrow strip with a pencil. Slide up onto it and let go: the key's editor in **按键字符和快捷键** opens. Letting go without moving still types the first character. On Android and HarmonyOS; iPhone does not let a keyboard open its app, so it has no pencil.
- **Android: sliding down off a held key no longer closes its characters for good**: nothing is picked and they stay open; slide back to pick again, or let go there to type nothing and close them. The menus a long press or a swipe opens do the same. As on HarmonyOS and iPhone.
- **iPhone: quick phrases can be saved and deleted on the keyboard**: hold a clip and pick **存为快速输入**, or tap **＋添加** in 快速输入 to save the selected text (with none, what was just copied); hold one of your own to **delete** it. Each can be undone. Keywords and changes to the text are made in the app. Entries far down the list have their notes too.
- **iPhone: a clip can be shared**: hold it and pick **分享**; the system's share sheet comes up in the keyboard's place.
- **iPhone: the number row in a password that is shown**: once you tap an app's "show password", **数字行** is first on the toolbar, as in
  Android's password fields, and 快速输入 and Unicode input work there too; nothing typed there is learned or kept.
- iPhone: **文本编辑** has a clipboard button at its top right; the symbol panel's **lock**, and whether emoji or kaomoji was open last, are kept over a restart.
- **Settings can be searched on HarmonyOS and iPhone**: tap **🔍** at the top right (HarmonyOS: the app's **设置** page; iPhone: the app's home page) and type a setting's name, a choice, a command or another common name. A result opens its page at its row, which lights up for a moment; going back keeps the words and the results. As on Android.
- **⋯'s toggles keep one name**: **Traditional**, **Full-width** and **Chinese punctuation**, lit while on, where a cell used to turn into Simplified, Half-width or English punctuation. On Android, HarmonyOS and iPhone; screen readers say whether each is on.
- **⋯'s three rows fit on one screen** (Android): the rows close up a little instead of leaving the third to be scrolled to.
- **Two names in ⋯ told apart**: 按键 is now **按键设置** (Key settings) and 键盘 is **切键盘** (Choose keyboard).
- **The text pack is a tap away**: the guide and **Resource packs** on Android, and the home page on HarmonyOS, have two buttons, **Download from GitHub** and **Download from 123pan**, that open the page in the browser; the app itself still never goes online. Android had none, HarmonyOS 123pan alone. Not in the Google Play version.
- **The input methods page says which keyboard each one uses** (HarmonyOS, iPhone), and which others it can have.
- **The words in iPhone's keyboard panels follow the system's text size**: the clipboard, ⋯, the keyboard list and the long-press menus; the keys and candidates stay as they were.
- **iPhone's page of key characters and shortcuts is as full as Android's**: 乱序17 (while 双拼 types with it) and 笔画 (once added) have cards of their own; **使用变量** has **插入变量**, a list of every variable with its value now, and a line of what the text types now, a wrong name said in red; a swipe's text the key has no room for is told with what the key shows instead.
- **iPhone can import a skin's key places with it**: tick **一起导入** as you confirm, and they go to **设置 → 布局**; left alone, only the looks come, as on Android. A theme with layouts can come without them too.
- **iPhone: a held item of the sliding column has its menu**: in the column beside the nine keys and the number pad, as on Android and HarmonyOS, hold an item to move it to the front or remove it, undone within 3 seconds.
- **HarmonyOS, iPhone: holding ⇧ locks capitals**, as a double tap does.
- **An imported layout says only where keys are, how they look and what a tap types.** Long presses, swipes,
  double taps and corners are set in the app, in **Key characters and shortcuts**; those a layout file writes no longer
  work, and the import says so. When you update, the long presses and swipes your layouts already had move into the
  app's own settings; the same when a 0.8.0 backup is restored. Some cannot move and are gone after the update: those of
  a key without a name (the app cannot set them either, until the key is named in the web layout maker), a command or a
  menu on a long press, double taps, and actions the app's settings do not have. A letter key with a name of its own
  starts with what the app's key of that letter does. The web layout maker no longer has these fields. On Android, HarmonyOS and iPhone.
- **A layout lacking a few keys can be used for a code table.** Each table asks for its own keys: a–y for Wubi, a–z for
  Ziranma, `*` as well for Cangjie, `;` and `*` for Erbi. One without `;` or `*` used to be no table's. The import,
  **Use for…** and the web layout maker name the missing key and the table.
- **Layouts can hold more keys**: up to 300, and 300 that type a text (150 and 100 before), in files up to 128 KB; more
  scrolling columns, with more rows in each; a row too wide is narrowed to fit instead of refused. An older app says it
  needs an update for such a layout.
- **Wubi, Cangjie and the other code tables filter by stroke and tone too**: drawing on the keys did so in pinyin and 双拼 alone, and a table had only the strokes of the expanded page's bar. Now 五笔 86/98, 五笔拼音, 仓颉, 自然码 and 二笔 do as pinyin does: draw a line on the keys after a code, or use a swipe's command, the expanded page's bar or its left part. With no pinyin typed, a tone goes by the character's common readings; nothing is typed by a line, and ⌫ takes it back first. 笔画 filters by tone too (the bar, the page's left part and swipe commands, not its keys). The setting **笔画筛选** is now **笔画/声调筛选** (Stroke/tone filter) and **笔画筛选灵敏度** **筛选灵敏度** (Filter sensitivity); what you chose stays, off is still the default, and where it is on, a swipe over a letter key while a code is typed now draws. On Android, HarmonyOS and iPhone.
- **HarmonyOS: custom phrases, common words, spoken forms and English words are deleted several at a time, and it can be undone**: long-press one to pick several or all; a deletion or an import can be taken back at the foot of the page, that change alone. Phrases and spoken forms are read from GBK and UTF-16 files too, no longer garbled, and a photo is refused as no text.
- **HarmonyOS: pages with thousands of entries open faster**: English words, custom phrases, common words and quick phrases no longer stall as they open, nor does the page while a theme is imported.
- **Android: English words forgotten can be taken back, and so can an import of common words or spoken forms**: 撤销 at the foot of the page brings an English word back with its count and whether it is never corrected; after an import it says how many were added and updated, and takes that import back alone.
- **The nine keys' 1 no longer types a comma**: ，。？！ are in the column on its left already, so with nothing typed 1 shows and types the first marks of its own long press, `：；～` by default (`:;~^` in English): a tap types `：`, and the rest are on the candidate bar to put in its place. The default order of that long press changed to match; a list you changed stays as it is, and the key shows what you put first. **To have the old key back**, tap 1 in **Key characters and shortcuts → Nine keys**, add `,` `.` `?` `!` and move them to the front. While typing it is 分词 as before, and where the column has no ，。？！ (URL and email fields) the key keeps them. On Android, HarmonyOS and iPhone.
- **The clipboard filters by numbers, links and addresses**: a row above the clips, **全部**, **号码**, **链接**, **地址**, shows one kind alone, in the recent and the kept ones; a kind you have none of has no button. It only filters: everything is still under 全部, a delivery note is under both 号码 and 地址, and a tap pastes the whole clip. A number is one of five digits or more (phones, codes, parcels, orders), not a date, a time or a price; a bare `example.com` is a link; what is in doubt is let in. Told by rules on the device, nothing sent; sensitive clips shown as dots are not sorted, and English addresses are not recognised. On Android, HarmonyOS and iPhone.
- **iPhone has a page of English words**: under **词库与短语 → 用户词库** and **输入法 → 英文**, the words you typed or added, to search, add, forget several at a time and take back, and to let one be corrected again.
- **An import on iPhone shows how far it is and can be cancelled**, which leaves nothing behind. A batch of imported words taken away can be put back. Custom phrases and common words are deleted several at a time, with an undo; a pinned word says which table it is pinned under, no longer just 码表.
- **切词 can copy**: **复制** beside **上屏** puts the pieces picked on the clipboard, in the order tapped, without typing them. On Android, HarmonyOS and iPhone.
- **A theme or layout file opens with a tap** (Android): `.theme` and `.layout` files in a file manager, a browser's downloads, QQ or WeChat can be opened with Youmo, which asks before it imports.
- **A long press is edited as it pops up**: a key's long press is drawn as on the keyboard, the first under the finger; drag a character onto another and the two swap places. On Android, HarmonyOS and iPhone.
- **Themes can size the toolbar's icons**: each button's icon by itself, or all at once, 80%–140% of the app's own size; the buttons' places, touch areas and the bar's height stay, and an icon with no room for it shrinks. In the theme maker: **更多 → 候选栏 → 工具栏按钮** ([format](docs/theme-format.md#属性)). Older apps import such a theme as before and draw the usual size. On Android, HarmonyOS and iPhone; on iPhone icons grow only with **工具栏占满编码行** on, as the row is too low otherwise.
- **「共用」 is written under the key** on an imported layout's page, no longer over it.
- **双拼 types on imported layouts with groups of their own**, such as a 17-key one with H and JK on one key, and learns their order apart. On Android, HarmonyOS and iPhone.
- **The iPhone app's themes page has what Android's has**: **⋯** under each of your themes holds **信息** (its picture, author, version, licence), **导出** and **删除**, no long press needed; a theme or a layout is shown before you import it; VoiceOver says which side a theme lacks, or why it cannot be used.
- **The iPhone app has a developer page and a log**: **关于** gained the built-in data's version, the commit and its time, and **开发者**: a log you can export (nothing you typed, no words, no clips), the field inspector, the engine's panic count. The home page says so once the built-in data is over half a year old.
- **The iPhone app turns on its side**; **Shared input** gained **每页候选数** (where **往后排** moves a candidate to); a nine-key layout of your own, used for pinyin, has its **九键** section in **Input methods** too.
- **Three more corrections, each with its own switch** (**通用输入 → 纠错**, all off by default): **a key pressed twice** (`nnihao` for 你好), **a key left out** (`zhogguo` for 中国) and **two keys swapped** (`zhidoa` for 知道). They work on every full-pinyin, 双拼 and zhuyin keyboard and on a hardware keyboard; the code line shows the pinyin meant with the corrected syllable paler, and words are learned under it. The old **纠正错拼和按偏的键** is in the same menu as **错拼和按偏的键**, on or off as you had it. On Android, HarmonyOS and iPhone.
- **Aux code tables with a tab or spaces between a character and its code can be imported**: not a line of such a file was read before, and it had to be rewritten as `字=码` first. `=`, a tab and spaces all do now, a line may have several codes (`行 xd xi`), and the single characters of a Rime dictionary (character, code, weight) are read too. The code before the character is not read, and a column of pinyin has to be deleted first ([拼音 · 辅助码](docs/pinyin.md#辅助码)).
- **A word typed a character at a time in a table is learned the first time**: 2 to 4 characters typed by themselves (marks, spaces, line ends or nothing beside them) are one word whole, so after 「赣江公」 once, `uiwc` types it. It took two different places before, and what the dictionary splits was never learned. In a longer run, characters no dictionary has together are learned at once too, but for those starting or ending with 「的」, 「了」 and the like. Now and then one is no word: hold it and tap **删除**. On Android, HarmonyOS and iPhone.
- **Strokes learn words as pinyin does**: only what is typed with **分词**, 2 to 4 characters the dictionary lacks becoming your word once put in twice. Characters typed one at a time without it are no longer remembered (in 0.8.0, 甜王来了 typed so gave 甜王 to 分词 afterwards), and the words remembered that way no longer appear. Words you have typed still come first. On Android, HarmonyOS and iPhone.
- **A deleted word is not learned back**: once deleted from a long press, a word is never made yours again by typing it, in pinyin, tables or strokes (pinyin and strokes took it back after two more commits, strokes after one where it was only remembered). Add it by hand in the user dictionary to have it again. On Android, HarmonyOS and iPhone.
- **Downloads are single files** (Android): the release page no longer has the `-text.zip` and `-voice.zip` bundles. For a first install, download the APK and the text pack (`.youmopack`), install the APK, then import the pack under **Settings → Resource packs**; a voice pack too if you want voice input ([help](docs/getting-started.md#下载什么)).
- **A restore says which commands this phone cannot do** (iPhone, HarmonyOS): after an Android backup is restored on an iPhone or a HarmonyOS phone, the commands you had set that its keyboard cannot do are listed, such as select all, swipe selection and the floating keyboard on an iPhone. Nothing is lost: they are kept, and work again back on Android ([help](docs/platforms.md#备份和换机)).
- **A terminal keeps its punctuation setting** (Android): terminals (Termux, remote desktops) and every other field each remember whether marks are Chinese or half width, after a restart too; a terminal went back to half width at each one before. Half width still, where it was never switched there. Backups carry it ([help](docs/faq.md#在终端里)).
- **Once a message is sent, only what is in the field counts**: the sent message was still read as the text before, so the first words of the next one could be led by an odd candidate; they come as in any empty field now. Learning is unchanged: what is typed after sending follows nothing.
- **A space used for a comma ranks as one**: after 「昨天晚上下了一场 」, `daxue` gives what it gives after a comma (大学), no longer what an unbroken sentence would (大雪). So after a space, a comma or another mark typed on the keyboard, which used to leave the words before it out, and after what the symbol and emoji panels, phrases and pastes put in. Only the order of candidates changes, not the space typed; spaces beside English or digits and line breaks do not count.
- **z, c and s taken off the left column stand for zh, ch and sh too**: on nine keys 9, `z`, then 4 gives 中国, as `zg` does on the full keyboard; so on the syllable bar of full pinyin on 14 and 18 keys and of 乱序17. In other 双拼 schemes z and zh are keys of their own, and nothing changes. The code line still shows the letter you took.
- **Voice no longer writes 「一会儿见」 as 「1会儿见」, and 十点半, 十分钟 and 三四公里 stay in Chinese**: a 一 before its counter (一会儿, 一点都不好, 一栋房子), an approximate number (三四公里, 七八个人, 两三百块; 「34公里」 before), first to tenth, an hour without minutes (十点半, 七点整), a length of ten or less (十分钟, 两天, 三个小时), 三成, 三分之一, 一季度, 三室两厅, and nearly a thousand fixed phrases (二手, 两边, 三国, 朝九晚五). 10:25 and 15分钟 stay in digits, and dates, money, percentages and phone numbers are as before. Digits the recognizer writes itself (10点半, 1会儿) are put in Chinese the same way, with either voice pack; no new pack needed. To have one written otherwise, add it under **语音写法**. On Android and HarmonyOS ([help](docs/other-input-methods.md)).
- **Fuzzy readings can rank with the exact ones**: with a pair ticked in **Shared input → 模糊音**, a switch below it, **模糊音和精确的一起排** (off), stops putting the words read the other way last: with in ↔ ing, `jing` has 金 4th rather than about 15th. Typed exactly, the first candidate is then wrong more often ([numbers](docs/pinyin.md#模糊音), in Chinese). On Android, HarmonyOS and iPhone.

- **HarmonyOS: importing packs is easier**: the text pack and the voice pack can be picked together; a text pack older than the one on the phone is asked about instead of refused; too little room says how much is needed; a pack is checked in the background after its import, then again when the app is opened while charging and 30 days have passed, and the home page says if it is damaged. A phone that cannot run the enhanced voice pack is told why before the 588 MB are copied.
- **HarmonyOS: the input methods can be dragged into order, and one removed can be put back**.
- **HarmonyOS: the voice pack's line says whether this phone writes while you speak or a part at a time** (the enhanced pack, once you have spoken a few times).
- **HarmonyOS: 关于 has the version of the built-in data, this phone's processor, the commit's time and a 开发者 page**, with a log that can be exported (nothing you typed, no words, no clipboard), an inspector of what a field says it is, and the count of engine errors. The home page says so when the built-in data is over half a year old.
- **Typing keeps up better on old phones**: the first 分词 after switching to strokes no longer stalls (from text pack v5 on; with an older one the words are sorted once, at first use), an English key takes half the time, and the first U on nine, 14 and 18 keys does not pause.
- **Words merged into the base dictionary can be typed by strokes**, with **分词**, after the dictionary's own. On HarmonyOS and iPhone, Wubi and the other tables with rules for words could not type them either and now do, as on Android; after the update open the app once and it prepares them in the background.
- **HarmonyOS, iPhone: the layouts a theme brings are used**: its zhuyin, stroke, Luan17, emoji and expanded-candidate boards (on HarmonyOS the wide screen's number pad and symbol columns too) are drawn instead of the built-in ones; importing says which there are and which are not used, and tells you when its 26-key, nine-key and such boards did not all go into Appearance → Layouts (Settings → Layouts on iPhone). As on Android, except that one too large (over 64 KB or 500 keys) is not used and the built-in one is drawn.
- **HarmonyOS, iPhone: with borderless keys the built-in themes keep their space bar and Return visible**, as on Android; the menu a swipe opens is drawn with the theme's icons; a very long text set on a key has a bubble made smaller and cut, no longer wider than the keyboard.
- **The layout page of the website previews in the theme being made**: what is under way on the theme page is drawn there, light and dark, as one more choice (正在做的主题) under 主题. A `.theme` opened there is now drawn with its background picture and its own icons too.

### Fixes

- **Imported skins look more like themselves**: Baidu's letters drawn as pictures no longer fill the key; the 中/英 key, comma and period and Sogou's keys with a picture of their own keep it; a Baidu picture laid over the whole keyboard is no longer dropped; key icons keep their size; Trime's ground under the first candidate and FlorisBoard's own ⌫ and symbols keys come over; words the colour of their ground are made readable.
- Skins that did not import, or whose theme was refused, do now: corners too large, a broken font file, a name of invisible characters, pictures named in another case; what is missing is listed. A Trime keyboard without ⌫ or ⏎ is no longer imported as a layout.
- Importing a large skin takes less memory; on HarmonyOS and iPhone, leaving the theme page half-way stops the conversion and leaves nothing behind.
- HarmonyOS, iPhone and the web maker: some Baidu skins protected against unpacking, with the marks of their ZIP spoiled, could not be imported; now they can. Truly encrypted ones are still refused, with the reason.
- HarmonyOS: an encrypted Sogou skin's refusal says it can be converted on the web page first. A 元书 `.hskin` is said to be unsupported, not without a keyboard.
- Web maker: with a background picture, the preview's toolbar shows it too instead of a plain colour.
- Web maker: when the form is redrawn while an input method is still composing, the letters typed so far no longer stay in front of the word.
- **HarmonyOS: what you said by voice no longer stays in the keyboard's memory**: the last 4,000 characters or fewer were held until the keyboard closed (never saved, never learned from). They are now held only in a field where it may ask to remember a word, and dropped as you leave it; nothing said in a password, code, number, phone or date field is held.
- On split keyboards with Microsoft double pinyin, holding L and picking `;` spells ing (it typed a semicolon). With nothing typed it is still ；.
- HarmonyOS: with a theme that draws its keys or background from images, a key let go lost its image and the picture behind it and stayed a flat rectangle, and at times several keys did. The images now stay.
- **An entry shown as dots stays so when copied from the share panel**: hold it, **分享**, then the system panel's own copy left a second
  entry that could be read; it is one, and dots, now.
- **HarmonyOS: a notice's button can be tapped at larger system text**: a long notice over the keyboard pushed its **去导入** or **撤销** off the screen; the words now wrap and the button is always whole.
- **Screen readers say whether one-handed mode and the floating keyboard are on**: HarmonyOS's ⋯ said no state for these nor for handwriting, key sound, vibration and word hints; the iPhone's ⋯ and toolbar said none for one-handed mode.
- **The chosen cell could not be read in some themes**: in the dark 简蓝 and 素雅 a long press's chosen character was white on white; it now has the colours of a lit button in ⋯. Chosen cells, first candidates and candidate numbers too faint in 清心, 橙风, 墨灰, 奶油 and a few more are a little darker. On Android, HarmonyOS and iPhone.
- **A backup of HarmonyOS or iPhone restored on Android no longer copies the 26 and nine keys' changes to 乱序17 and 笔画**: one made by 0.8.0 too comes back as it was on that phone.
- HarmonyOS: with Wubi's **按键显示** at every root, the page of key characters and shortcuts no longer has a line for each key you never changed.
- **HarmonyOS: turned sideways, the keys keep clear of a notch or camera hole, or go under it**: **外观 → 大小与样式** has **横屏时铺到刘海下面**, off by default, as on Android.
- **HarmonyOS: the keyboard remembers where it was after the system stops and starts it**: the symbol panel's lock, emoji or emoticons, the clipboard's 最近 or 收藏, and where the hardware keyboard's small icon was dragged; a restart of the phone forgot them. The lock and the icon's place are in a backup too, as on Android. Left on 收藏, the clipboard still opens on 最近 once something new was copied.
- **HarmonyOS: a theme's animated background moves**: it was drawn still. It stops with **键盘动效** off, **禁用动画** on or power saving, as on Android; one past the limits is still drawn still, and importing it says what they are. It takes power, about as on Android.
- **HarmonyOS: the system's row under the keyboard takes the theme's colours**: its ground goes on from the keyboard's, its buttons white on a dark one and black on a light one (HarmonyOS 6.0.2 and later).
- **HarmonyOS: a screen reader can move the pet**: its actions have left, right, up, down and back where the theme puts it, and where it now is is read out (HarmonyOS 6.1 and later).
- **HarmonyOS: 注音 says once, as you first use it, that it usually goes with traditional characters**, as on Android and iPhone.
- HarmonyOS: **编辑菜单** on a sliding column, the pet or a two-finger swipe did nothing; it opens **文本编辑**, as on Android.
- iPhone: strokes and tones can be drawn on the 14 and 18 keys and Shuangpin's nine keys, where a line did nothing.
- iPhone: 乱序17's taps are corrected by where they land, as the full keyboard's.
- iPhone: the sliding column stays where it was when the keys are drawn again (a return key's new label), and two fingers on it type nothing, where each typed an item.
- iPhone: an imported layout's key that commits "," types that in Chinese too, not "，"; a number pad layout's keys for the full pad are there.
- **What you typed in a settings dialog is no longer lost to the keyboard's ⋯**: opening another page from the keyboard asks first; before, the dialog stayed over the new page and OK saved nothing. A custom phrase or an address suffix being typed outlives turning the phone too. Android only.
- **An edit of a clipboard entry survives turning the phone or leaving for another app**, asks before it is dropped (Back, a tap beside it, **Cancel**), and says so when it could not be saved. Two entries edited into the same text are one, and undoing a deletion no longer brings back a second copy. Android only.
- **Restore learned words** (恢复学到的词) is the new name of **从备份恢复** on the learning backups page, on HarmonyOS and iPhone too; 「以前用过？从备份恢复」 in the guide takes a **备份全部** file too, and **从备份恢复** on the backup page takes a learning backup (Android).
- The guide's page of Chinese input methods swiped past is saved, as with **Next**, and its last page says when no text pack is in. Android only.
- An exported theme or 双拼 scheme that fails partway no longer empties the file it was to replace. Android only.
- Input settings that could not be saved (storage full) are kept and saved later, and you are told once. Android only.
- A backup is not restored while a resource pack is being imported, nor a pack imported while one is restored: the restart ended the import. Android only.
- After coming back from a panel, a sentence's first English letter is a capital again (Android, HarmonyOS); the marks beside the nine keys on a wide screen follow Chinese or half-width punctuation (Android).
- A custom phrase turned off stays off when edited, and has no drag handle, as its place is its 候选位置. Android only.
- The licences page has the Rust libraries, each with its licence's text. Android only.
- Two hints said only once (注音's traditional output, how to have a word remembered) stay 8 seconds. Android only.
- A tap on a key another finger is swiping on is no longer lost, on the 18- and 14-key boards, space and backspace. On Android, HarmonyOS and iPhone.
- A layout with groups of its own that 双拼 uses is ticked for it in **用在…**, and can be turned off there. Android only.
- Turning the phone while typing on a hardware keyboard no longer moves the candidate window to the top left, over the app. Android only.
- Pasting into a password or incognito field no longer reads the clipboard a second time for **重复上屏**. Android only.
- Before the first unlock after a restart, the keyboard uses the latest settings, those changed on the keyboard too. Android only.
- **The dialogs of 常用词, 语音写法, 用户词库 and the nine keys' letters keep what is typed when the phone is turned**, and opening another page from the keyboard's ⋯ asks first. Deleting all of 语音写法 can be undone. Android only.
- An export of custom phrases, common words, 语音写法 or a layout that fails no longer empties the file it was to replace. Android only.
- With a screen reader on, the buttons in the lists (input methods, email suffixes and others) say which row they are for, and **Move up** and **Move down** order the rows. Android only.
- **A learned word given another reading is no longer lost**: editing one in **自动学到的词** with the text left as it was deleted both; a word added by hand of the same text under another reading went too, whatever was edited. All stay now; one lost before can be added again by hand. Android alone.
- **A deleted word can be brought back after more typing**: 撤销 said it was too late once anything had been learned since. The word comes back now, and what was learned since stays. With the storage full, an undo that fails says so and can be tapped again; the word used to come back in memory alone, till a restart. Android alone.
- Importing custom phrases from a UTF-8 file with a byte order mark (an older Windows Notepad's) lost the first phrase without a word. On Android, HarmonyOS and iPhone.
- HarmonyOS: with custom phrases, common words or spoken forms open, restoring a backup opened from the file manager and then changing an entry wrote the old list over the restored one. The page reads its list again when you are back on it.
- **A slow disk no longer slows a key**: what you type is remembered in a file, and a key used to wait for it; when the storage took a second or two, so did the key. It is now written in the background, and a write that fails is still told.
- **A code table no longer learns an unfinished word because a password field came next**: 家家甜王 typed in 五笔 and 王 after it in pinyin was learned as a word once a password field was tapped.
- The arrows of the toolbar and the editing panel no longer jump to another field from the start or the end of the one typed in (Android only).
- Android: 分词 held while another finger's space puts the word in no longer types 「‘’」 when lifted.
- 二笔's `;` key and 仓颉's `*` key are always there, whatever a swipe types.
- **Characters' readings cleaned up**: over 2,200 archaic, Taiwanese or unsourced readings of single characters are gone, and rare ones come after the common characters. Words are as they were. Needs the new text pack.
- HarmonyOS: an imported letters layout chosen for the code tables (五笔 and the others) changed nothing. All five now type on it; **⋯ → 切键盘** and **输入法 → 码表键盘** switch it too, and a choice made on Android comes over in a backup.
- iPhone: keys of an imported layout grouped otherwise than the 18 or 14 keys did nothing in pinyin; fixed.
- HarmonyOS, iPhone: on an imported layout of the 18 or 14 keys with a key's two letters one over the other, a slip onto that key goes by how far down it the tap fell, as on Android; it went by left and right.
- Leaving a field right after switching the input method with the globe key (to the home screen or another app) no longer leaves 「拼」, 「双」 or 「En」 on the code line when you come back.
- On the nine keys and other keyboards with a column of readings on the left, learning is right about what was a correction: picking 「你」 first and then `gao` is one, so 「你高吗」 comes first after two picks; taking a reading that leaves the first candidate as it was (744, `shi`, then the rest of 「时间」; ㄕ taken for ㄕ in Zhuyin) is none. What was learned before stays.
- Holding a character looked up by strokes (or any candidate with a character card) and tapping **Block**: the question under the card was cut off at the right; it now wraps and is all there. Android only.
- On Android 12 and older, with the phone in another language and Chinese picked as the **App language**, quick input's hint, the backup's messages and the like are no longer in the phone's language. A language brought by a restored backup is the settings' too, not the keyboard's alone.
- After the microphone permission is answered for the first time, the keyboard comes back to the field by itself, without another tap on it (Android 11 and older).
- A backup of 0.7.3 restored on a new phone: the first switch to a table whose order did not follow use (**调频** off, for strokes too) also tells once how its candidates are ordered now. On Android, HarmonyOS and iPhone.
- In a web page's field, holding an entry of the clipboard panel and tapping **Favorite** or **Delete**, or clearing the recent ones with the bin, sometimes closed the panel, and the notice with **Undo** went with it. The menus over the keyboard (the clipboard's, a held toolbar button's, **Keyboard**, **Clear recent**) no longer take the focus from the field, so both stay. Android only.
- Back with a menu over the keyboard open (a held candidate's, a clipboard card's, a toolbar button's) closes only the menu, not the whole keyboard, over a hardware keyboard's candidate window too. Android only.
- In 双拼's code row the cursor stops between the initial and the final: `sh|ang`, `h|ao`, where it was `sha|ng`, `ha|o`; the same by a tap, a swipe on space or the arrow keys. After a key that only stands for no initial (微软's `o`), which shows no letter, it is before the syllable. On Android, HarmonyOS and iPhone.
- With the app's settings open, typing on a hardware keyboard, then switching to another input method and back no longer leaves the candidate bar empty until the app restarts. Android only.
- HarmonyOS: the question of **清空学到的** (clear what was learned) says all it does: the recent emoji go too, quick phrases stay, and this install's automatic backups are deleted, so the last restore can no longer be reverted. The quick phrase page says why some entries have no keyword.
- **Theme maker page**: in a theme with a light and a dark version, adding a colour while the dark one is shown no longer gives an error (both get it); the hint for a wrong shadow gives the right blur limit, 16dp.
- **The theme maker page warns of two more things**: a font file it cannot read, and key images so big together that Android draws them smaller and maybe blurred. You can still save.
- **Theme maker page**: previewed with Cangjie, Erbi or Ziranma, the keyboard has their own **拼**, `;` and `*` keys and Cangjie's roots; key images with spaces in their file names open and save; drafts go on being kept after the browser closes their store.
- **Theme maker page**: on the background tab, checking whether the letters are readable no longer makes the page stall after each change.
- The theme skill for AI agents: a blurred background no longer fades at its edges in the preview.
- **Voice: two sentences said while the model still loads are both typed.**
- Voice: two marks no longer stand side by side (「，。」, 「？？」) where two stretches join.
- Voice: the microphone closes soon after the lift even when recognition is behind (some two seconds on Android, one on HarmonyOS), and at once on a cancel, a call or the field left. When recognition hangs for good, what was heard is typed and the talk ends after some 15 seconds, no longer staying at 「识别中…」.
- With the phone hot or saving power (Android), or recognition slowed mid-talk (Android, HarmonyOS), the enhanced voice tapped to end right after the last words lost all said since the last pause, a short sentence whole, and said nothing was heard; it is now recognized first, then typed. The field left before any of it is typed, you are told it was not.
- **Voice avoids a blocked word with letters (A股) or a blocked sentence too**, where it has another reading.
- **Two thumbs on one wide key are two taps** (18 and 14 keys with the swipes left and right on).
- Restoring a tampered backup no longer makes the HarmonyOS or iPhone keyboard quit as it opens.
- A long-press text over 16 characters is no longer cut silently: it is not added, and the page says so.
- iPhone and HarmonyOS: a restore clears the custom phrases, common words, rare characters, quick phrases and punctuation settings (标点等配置) the backup has none of, and on HarmonyOS the voice writing too, as Android does; the question says so, and **撤销上次恢复** brings them back. What the backup left out as too large stays, on Android too. A backup made on an iPhone or HarmonyOS by an earlier version clears nothing, as before.
- iPhone: with VoiceOver on, the list a held key opens is read out, and each item as the finger slides to it.
- iPhone: imported words a restore brought past what the keyboard holds are let go also where the keyboard merged it first; where the phone is too full for that it says so and tries again as the app next opens.
- iPhone: turning off following the system's dark mode leaves the keyboard in the theme it shows.
- iPhone: a common word's guessed pinyin is shown first and saved by the next tap; what could not be saved is said, with what you typed kept.
- iPhone: an auxiliary-code table still in iCloud is downloaded and then imported.
- iPhone: quotes, dashes, © and × in text copied from a web page no longer come out as codes such as `&ldquo;`.
- iPhone and HarmonyOS: a theme imported again after a broken-off import no longer leaves a second, identical layout.
- iPhone: the question about a backup made on an iPhone or a computer names the right device, and a backup of the learned words alone, picked under **备份与恢复**, says which page takes it.
- iPhone: the settings of English words in pinyin, abbreviations and character parts now tell how to type them in 双拼 and on the 14 and 18 keys.
- A skin named as a built-in theme can be imported, with 「（皮肤）」 after its name; the return key of Trime and other skins has the function keys' colour.
- Quick input and Unicode input are no longer open at once.
- Android: deleting every input method leaves Pinyin and English.
- Screen readers name the tone keys of the Zhuyin keyboard.
- "自定义词组" in a candidate's long-press menu is now "自定义短语", as in Settings.
- HarmonyOS: with a Bluetooth keyboard put away after use, neither the touch keyboard nor the small window by the cursor came up in a field once another app or the home screen had been open. The keyboard icon is now by the cursor there, and a tap on it brings the touch keyboard back; with the candidate window set to off the touch keyboard comes back by itself.
- HarmonyOS: of several word lists picked one after another for the user dictionary only the last was imported, and nothing said so. They are now imported in turn when the keyboard next opens, each with its result.
- HarmonyOS: the learning backups page says how a restore or a revert went when you come back to it. While a restore waits, going back to before the last one is not offered: it undid the one still waiting.
- HarmonyOS: the pet moves at once when its place is reset in the settings or a backup is restored, and the floating and the docked keyboard each keep a place of their own.
- HarmonyOS: with the screen reader on, a double tap on the arrows and ⌫ in text editing works. Key effects and the pet hold still when the system's animations are off.
- HarmonyOS: a clipboard suggestion that could not go in stays on the bar, to be tapped again.
- HarmonyOS: a word list that could not be merged into the base dictionary, the phone being full, no longer leaves half of one behind.
- HarmonyOS: keys changed on the key characters page are no longer lost when a pet gesture is set and another key changed without leaving the page; a gesture chosen after undoing 全部恢复默认 keeps the others.
- HarmonyOS: a pet dragged on the keyboard can be put back at once in the settings; the entry was often greyed out.
- HarmonyOS: with a learning backup's restore or revert still waiting, backing up or restoring everything asks you to open the keyboard first; it left that learning out of the backup, or undid the restore. A clear is no longer undone by a restore asked before it.
- HarmonyOS: a restored backup with more imported words than the keyboard holds leaves out those past it and says how many, and the phone's own stay; all of the backup's stayed before, and no other word list could be imported after.
- HarmonyOS: picking the wrong kind of backup (of the learned words, or of everything) says which page restores it.
- HarmonyOS: items moved in a scrolling column on the keyboard while another column's editor is open in the settings are no longer put back by its save.
- HarmonyOS: a screen reader says what the ＋ at the foot of a page adds, and each row of the address endings has 上移 and 删除, so they can be put in order and removed with it on.
- HarmonyOS: a custom phrase, common word or spoken form that could not be saved keeps its form open with what was typed.
- HarmonyOS: a clip deleted in the clipboard panel is no longer offered on the candidate bar, and with the history limit at 0 the panel says that nothing copied is kept.
- HarmonyOS: a double-pinyin scheme half written is kept when a file is opened from another app; of two quick inputs that differ by their notes alone, editing one from the keyboard opens that one.
- HarmonyOS: the corners and edges of a theme's very large key pictures are drawn as they should be.
- HarmonyOS: changing the input method while text that did not go in is offered keeps the offer; the line that the learned words could not be read no longer covers it either.
- HarmonyOS: the tab, the input method chosen and 确定 on the keyboard's panels are readable in light themes too; a screen reader says which input method is chosen and whether 选择 in text editing is on.
- HarmonyOS: **关于 → 使用说明** opens the manual of the version installed.
- Android: when you tap send in the middle of a talk, what you say after it goes on into the field. Before, if the words already sent were written another way in the end, you had to tap a notice to put the rest in.
- The toolbar's **Hide keyboard** is **收起键盘** in Chinese now, as elsewhere (Android). While you speak, the cover says to wait for all the text, then tap it or the microphone to stop (Android, HarmonyOS).
- Android: a restore of a backup from 0.7.1 or before names the custom layouts it could not restore.
- A tone tapped after characters were looked up by strokes or parts in pinyin keeps those read in it; it took them all away. On Android, HarmonyOS and iPhone.
- In a table's look-up by pinyin, the codes beside the candidates stay after a word is deleted or that is undone. On Android, HarmonyOS and iPhone.
- A held word's card counts each character's strokes as the character's own card does (籠 23). On Android, HarmonyOS and iPhone.
- Rare characters looked up by strokes or parts (𠮨) show their readings too, and those looked up by parts can be blocked. On Android, HarmonyOS and iPhone.
- iPhone: an imported Rime dictionary (`.dict.yaml`) is no longer named with `.dict` at its end.
- HarmonyOS, iPhone: **清掉最近** also takes what was used in that time out of 最近 in the emoji, emoticon and symbol panels, as on Android; it stayed before.
- HarmonyOS: with **宽屏时窄键盘旁边** on 两侧符号栏 the nine keys between the columns could not be seen or tapped.
- HarmonyOS: emoji, emoticons and symbols tapped in the app's own boxes (the settings search, an entry being edited) no longer go into 最近, as on Android.
- HarmonyOS: opening the **基础词库** page mends a damaged file of the merged dictionaries whose words could not be typed; some damage went unseen before.
- A character half written by hand in a box of a web page no longer goes on in another box whose text is as long. Android only.
- **Theme and layout maker pages**: a file dropped in while the page is still reading its draft is no longer replaced by the draft or a new one.
- Android: with the input engine not loaded, the home page and **Resource packs** no longer say there is no text pack; a backup restored while that page asks whether to replace a pack says to answer it first.
- iPhone, HarmonyOS: a swipe for 收起键盘 or 切键盘 over half-typed pinyin puts its first candidate in; it was lost before. Changing between 26 keys and nine from ⋯ mid-word no longer drops the letters into the box: the word is cleared, as on Android, and so for any other keyboard.
- iPhone: while the keyboard says a notice (that Allow Full Access is off, for one, 8 seconds), the toolbar under it stays and is tapped, ⋯ too; it used to go till the notice did.
- **HarmonyOS, iPhone: quick input opened on Zhuyin, stroke or Luan17 keys changes to the 26 keys**, so its English keywords can be typed, and goes back when you leave it. As on Android.
- **HarmonyOS, iPhone: more keys of an imported layout work when tapped**: choosing an input method, quick input, Unicode, a new line, and a key that types one character as it is (`code:`, whatever Shift is). A scroll list that goes left and right is drawn that way too, no longer up and down.
- HarmonyOS, iPhone: Wubi's **全部字根** at the **紧凑** keyboard height shows the key names, where the roots were squeezed together; at any other height the roots are back. As on Android.

---

## 0.8.0（2026-12-23）

### 主要变化

- **码表、笔画和拼音用同一套学习，共用一份你的词**：五笔、二笔、自然码等码表里一个字一个字打出来的词自动学会，不再弹出「要记住…吗？」，也不用点。打过一次就记住、排第二，三次排第一（常用的词会更早）。词库里没有的说法，在两个不同的地方都见过才记，半句话不会记成词。笔画用 **分词** 打出的新词和拼音一样，上屏两次学会（五个字以上的，一段段选出来的，一次就学会）。在哪儿学到的都一样：拼音、码表、笔画都能打。不想要的长按 **删除**，所有输入法里一起删掉，以后逐字打也不会再学回来。密码框、无痕框、终端里打的不学。
- **码表的重码跟着前面的词排**：同一个编码，「我要」后面 `fcu` 第一个是「去」，「蓝天白」后面是「云」。连着选两次的，以后在同一个词后面排第一，不影响别处；一、二码没学过时照码表原来的顺序。码表设置里的 **调频**、**恢复码表顺序** 和 **逐字打出后给出组词** 去掉了：要某个字一直第一，长按它选 **固定首位**；要回到码表原来的顺序，长按选 **忘掉学到的**，或者用 **清空学到的**（现在连码表里学到的顺序一起清）。
- **导入的词和手动加的词排前面了**：都没选过时，你的词（手动加的和学成的一样）最前，接着是导入用户词库的词，再是词库自带的；第一个候选照旧。导入的词只排到字数一样的同音词前面，只打声母时照旧排在后面。以前导入的词排在词库自带的后面，所以大而杂的词库请并入「基础词库」。五笔等码表一样：码表的第一个照旧，接着是你的词、导入的词，再是码表其余的。
- **在键上划笔画也能选声调，两指一滑就切换**：拼音开着 **在键上划 → 笔画筛选** 时，在键上画的一笔可以当声调：ˉ ˊ ˇ ˋ 各是一到四声，从哪一头起笔都行，只留第一个字是这个声调的候选。新的 **两指手势**（**设置 → 按键 → 手势**，默认开）：两根手指在字母键上往同一个方向滑，左右滑在 **笔画筛选** 和 **声调筛选** 之间切换，下滑打开 **⋯** 面板（工具栏那些按钮带名字的一页，主题、单手、悬浮和设置都在），上滑默认不做事；每个方向都能换成别的快捷命令，开着读屏时不起作用。展开候选下面的 **调 / 笔** 用的是同一个选择，默认改成了笔画。安卓、鸿蒙、iPhone 都有。
- **工具栏按钮直接在栏上改**：**设置 → 按键 → 工具栏按钮** 上面就是那条栏，栏上的按钮直接拖，**⋯** 面板里的按住再拖，或点一下选 **放到左边**、**放到右边**、**展开后显示**、**放回面板**、**隐藏**；不想要的能彻底藏起来，在同一页找回；**⋯** 按钮也一样能挪、能藏。两边的按钮能放满整条栏；剪贴板提示和算式结果盖在栏上显示，走了按钮还在原处。改错了一步步 **撤销**，**恢复默认** 也能撤销。在键盘上长按栏里或 **⋯** 面板里的按钮是同一个菜单。升级后栏和面板跟原来一样。**显示展开按钮** 可以关掉，之后在栏上横滑或用快捷命令 **展开/收起工具栏** 打开；关掉以后还能打开 **按钮均匀排开**，栏上的按钮从左到右隔开一样宽。新加了 **切换输入法**（🌐）按钮，**输入法设置** 换了自己的图标。安卓、鸿蒙、iPhone 都有（iPhone 上 **工具栏设置…** 只提示到 App 里改）。
- **选错了的词能回去重选**：整句打到一半、前面选错了，点编码行里已经选好的词（或在空格上滑，把光标移回去），候选就是那个词的，字数一样的只换这一个，后面选好的不动；在那里按退格只撤销这次选择，不删字母。点编码行时它会放大，长按再滑能一格一格移光标，带放大镜。安卓、鸿蒙、iPhone 都有；笔画用 **分词** 打的也行，所以一段段选时选好的先留在编码行里，选完一起上屏。
- **中间哪个音节都能单独改**：还没选的也行。点编码行里的一个音节，候选就是它一个音节的字，九键左边列出它的别的读法（6442662 点 `hao`：gao、gan、han……），选一个只改这一个，前后都不动；接着按退格就撤销。九键、18 键、14 键、乱序17、双拼、注音都行，全键盘只改字；安卓、鸿蒙、iPhone 都有（[帮助](docs/pinyin.md#打字)）。
- **主题能给每个按键配自己的声音**：钢琴、打字机这样的主题能做了，A 一个声音、S 一个声音。在网页主题制作页的 **按键音** 里点一个键选文件，或者一次选多个文件按名字配（`a.wav` 放到 A）；没单独配的键照旧按字母、功能键、空格、回车、退格五类放。安卓、鸿蒙、iPhone 都能导入和播放。旧版本也能导入这样的主题，只放五类的声音。一个主题最多 64 个声音文件，解码后 8 MB。少数不寻常的 Ogg 文件不再收：第一页的编号不是 0 的，和剪掉了开头、整段解码出来超过 1 秒的；重新导出一次就行。

### 小改动

- **密码框里能打中文了**：密码框打开时还是英文，点地球键（或长按选输入法、滑动切换、实体键盘的 Ctrl+空格、Shift、Ctrl+Shift）就换成中文，选字和平时一样，再点一下回到英文。只管这一个密码框，下一个又从英文开始，别的框不受影响。打的字照样不学、不记、不出联想。数字密码框不变。只有安卓有：鸿蒙和 iPhone 的密码框由系统换成自己的键盘。
- 升级前在码表里记住的词都成了你的词，拼音里也能打；开着 **调频** 的码表，原来排第一的照旧第一，直到你改选别的；没开 **调频** 的，升级后第一次用这个码表（或关过调频的笔画）时键盘上方提示一次候选现在怎么排。旧版本的备份照常恢复。
- 学到的词也会占原本打满码就自动上屏的编码：这个编码从此要按空格、选字或接着打下一个码才上屏。
- **屏蔽** 一个词（两个字以上）在拼音、码表、笔画里都算数，码表自带的词也不再出现；单个的字照旧只管当时的编码或笔画。笔画里 **删除**、**屏蔽** 的词换一种打法也不再出来。有几个读音的词（「大夫」）在码表、笔画、手写里屏蔽，或者从联想里屏蔽，每个读音一起屏蔽，撤销时一起恢复；拼音打出来的照旧只屏蔽打的那个读音。以前在码表里按编码屏蔽过的照旧只管那个编码。
- 笔画里没用 **分词**、一个字一个字打出来的新词，之后用分词也打得出：打过「甜王来了」，再打 `丿一'一` 就有「甜王」，每个字打几笔都行。它排在词典的前五个后面，只在笔画里；用分词选一次以后就排最前，选两次成你的词；30 个打字日不用就忘。
- **笔画用分词能打一整句了**：每个字打头几笔，中间按 **分词**，「晚上回家吃饭」这样最多十二个字的句子也拼得出；每个字打三笔，四句里约一句整句第一个就对，打四笔约一半。只打两笔时，先列前几个字的词（「晚上」「早上」），再列一个整句，和拼音一样，选了词，剩下的笔画留着接着选；这时打标点或 0，上屏的是整句。以前五个字以上词典里没有的，只有第一个字的候选。
- 笔画键盘上能手写了：点工具栏的 **手写**，在中间九个键上写字，和九键一样；再点一下关掉，照旧打笔画。以前按钮能点亮，却写不出字。安卓、鸿蒙都有（iPhone 没有手写）。
- 笔画设置里的 **调频** 去掉了，一直按你的选择排，和拼音、码表一样；以前关着的，升级后会用上已经学到的顺序，不想要的长按选 **忘掉**。用分词打时，打过一样多次的词最近打的在前；带「𬌗」这类手机上要两个编码单元的字的词（你打过的、手动加的）也能用分词打出；**为什么排在这** 写明「你打过的词，按每个字的笔顺认出来」。
- 笔画打错了能在中间改：点编码行（或在空格上滑）把光标移过去，接着点的笔画、**通配**、**分词** 插在那里，退格删光标前的一笔，和五笔这些码表一样。安卓、鸿蒙、iPhone 都有。
- 设置里对笔画没有用的项写明了「不适用：笔画」（**在键上划**、**只从没有下滑命令的键起笔**），并入基础词库时也说明笔画打不出那些词。
- 导入的词库里的词，笔画用 **分词** 也打得出了，排在词典的词后面；上屏两次就成了你的词。并入基础词库的大词库不在内。
- 笔画的候选里也有表情、符号和日期了，跟拼音、码表用同样的开关：打全 丶乛丶丶「心」后面有 ❤️，「日期」后面有今天的日期。
- 整句和候选里，近几年的新词比以前容易出来一点；常用词几乎不受影响。要导入新的文字包。
- 联想干净多了：自带的模型里去掉了大部分色情、赌博网页带进来的搭配，常见的词、「姑姑的」这类说法后面很少再跟出脏词。词库补进五笔、自然码、二笔码表的词，词库里清掉了，码表里也一起去掉；码表自己带的词除了下一条说的错字词都不动。你自己打过的不受影响。也要导入新的文字包，旧的照样能用。
- 拼音里打英文词，一个词只出一种写法：普通词小写（hello、store、hot、apple，不再有 Hello、HOT），名字和缩写照本来的写法（Google、iPhone、Nike、IT），空出来的位置还给中文候选。你固定过的、英文词库里手动加过的其他写法还在。也要导入新的文字包。
- 词库逐词核对过一遍，要导入新的文字包：约 1,200 个词改了读音（「雪佛兰」按 `xue'fo'lan` 打得出了；「戛纳」「卡住」「剥开」这类正音和常见的读法都能打）；拿掉了约 4,000 个错字词、残缺的词和不规范写法（「自已」「做为」「什麽」「过份」「帐号」），其中 2,500 个是五笔、二笔、自然码码表自带的。原来打错字词的编码现在给出对的词（`cuo'bu'ji'fang` 是「猝不及防」）。你打过、加过的词不受影响。
- 乱序17 有了音节条：编码右边列出这两个键能读成的音节，点一个就定下来；鸿蒙、iPhone 的 14 键、18 键也有了。
- 从键盘上打开 App 的页面（**⋯** 面板的 **主题**、**输入法设置**、**按键** 等）没打开时，键盘上方说一声、告诉你怎么办：多半是被手机系统拦下了，可以从桌面的图标打开，小米、OPPO、vivo 也可以允许「后台弹出界面」；手机锁着时提示解锁后再打开。以前点了什么都不出现。鸿蒙上系统拒绝打开时也会提示。见[常见问题](docs/faq.md#遇到问题)。
- **回车键直接发送**（**通用输入** 里的新开关，默认关）：聊天时点回车直接发送，长按回车换行。支持 QQ、Telegram 和微信，其他应用的支持可能不完全。只有安卓有。
- 鸿蒙：装好就能打字。文字包随应用一起装，不用再下载、导入；应用更新时文字包一起更新。从 0.7.3 更新来的马上用新的，以前导入的那一份自动删掉，空出约 330 MB，学到的词都在。更新的文字包照样能自己导入。应用因此大了约 330 MB。
- iPhone：装好、加上键盘就能打字。文字包在 App 里，不用自己导入（更新的照样能导入）；不开 **允许完全访问** 也能打字，你加的、固定的、屏蔽的词和导入的辅助码码表照样管用，只是不学新词、用不了剪贴板、没有振动和按键音，键盘上改的设置不保存，用到时写明为什么、在哪里打开，什么时候打开都马上生效。App 有了图标。
- iPhone 的 App：首页最上面是「开始使用」三步：添加键盘（按钮直接打开系统设置）、允许完全访问（可选，写明开了多什么）、试打字；做完收成一行。最下面多了 **关于**：版本、使用说明、隐私政策、开源软件许可、反馈问题。**外观** 页重新排过；**编码行** 只留 iPhone 上有区别的 **矮一点**、**高一点**；每种输入法的设置页最下面能进 **通用输入设置**。
- iPhone：要数字和标点的框先出数字键盘，点返回换到字母。长按候选的菜单是一张浮起来的卡片，小屏上也看得全。
- 第一个候选后面，读完更多键的词排在前面：打了一长串时，长词先出，只对得上前几个键的短词往后。拼音、双拼、九键、14 键、18 键、注音和码表里用拼音反查都这样，第一个候选不变。
- **展开候选分左右两半**：开着笔画筛选（或声调筛选）打字时，展开的候选页左边七成画笔画或声调来筛，右边上下滑翻看。第一次打开时盖一层说明，**手势** 页的 **再显示一次候选页分区提示** 能再看一次。安卓、鸿蒙、iPhone 都有。
- **候选栏最多显示几个词**：新设置，在 **外观 → 大小与样式**，自动或 3～8 个，默认自动；和 **每页候选数** 是两回事。iPhone 上一格太窄放不下时照旧左右滑。
- **工具栏占满编码行**：新开关，在 **外观 → 大小与样式**，默认关。编码行嵌在键盘里时，不打字那一行空着，图标看着偏低；打开后工具栏把那一行也用上，图标上下居中，也更好点。打字时和以前一样，键盘高度不变。安卓、鸿蒙、iPhone 都有。iPhone 的工具栏以前总是占着两行，现在和安卓一样，默认只在候选栏那一行，想要原来的样子就打开它；打字时右边的 **⌄** 也和候选对齐了。
- **算式不用打等号了**：打 `3+3`，栏上就有「6」和「3+3=6」：点前一个，整个算式换成结果；点后一个，结果接在算式后面。没打 `=` 时要有加号或乘号才出，日期、电话、版本号这些不出。设置 **点算式结果时替换整个算式** 去掉了，点哪个就是哪种。
- 符号面板多了 **网址** 一栏：`www.`、`https://`、`.com`、`.com.cn`、`@qq.com` 这些点一下整段打出来，总是半角。安卓、鸿蒙、iPhone 都有。
- 符号面板多了 **拼音** 一栏：带声调的字母 `ā á ǎ à` 等，一行一个元音的四声。安卓、鸿蒙、iPhone 都有。
- 键的上滑、下滑和宠物能设的快捷命令多了：打开 ⋯ 面板、符号面板、数字键盘、拆字、全角、中英文标点、候选词注音、展开/收起工具栏、切换笔画/声调筛选、全/单（和展开候选底栏那个键一样，不展开也能让候选栏只列单字）、一声到四声，还有手写、悬浮键盘（iPhone 没有这两个）。选命令时一组一个标签页（编辑、光标、面板、键盘、开关、笔画声调），打开就在现在选中的那一页。
- 快速输入显示成列表时，条目分在几个文件夹里的，上面有一排 **全部**、各文件夹、**未分类**，点一个只看那一个。安卓、鸿蒙、iPhone 都有。
- 乱序17 能用辅助码了：自然码辅助码按字母代表的声母打（v 是 Zh、i 是 Ch、u 是 Sh），候选上面提示按哪个键。自己导入的辅助码表要是按声母编的才能用。
- 九键、九键双拼也能用辅助码了：点 **形** 后按字母所在的键，一个键上的字母都算，候选上面照样写着字母。安卓、鸿蒙、iPhone 都有（[拼音 · 辅助码](docs/pinyin.md#辅助码)）。
- 笔画、声调、辅助码三种筛选都能选 **首字**、**逐字**、**任意字**：都筛第一个字，一个字对一个，或者候选里哪个字对上都行。比如辅助码选了逐字，打 `zhending` 点 形 打 `jb` 就留下「镇定」。三项各自设：**笔画筛选方式**、**声调筛选方式** 在 **通用输入**，**辅助码方式** 在 **辅助码** 下面；默认和以前一样。安卓、鸿蒙、iPhone 都有（[三种筛选方式](docs/pinyin.md#三种筛选方式)）。
- **自定义短语**、长按和滑动的文字里能用农历变量：`$lunar_year_cn`（丙午）、`$zodiac_cn`（马）、`$lunar_month_cn`、`$lunar_day_cn`；打 `rq` 多了一行农历日期，自己加过或删过 `rq` 短语的不变。1900 到 2100 年能用。
- 退格左滑选中删除时，手指再往上挪，一次多选上一行，往下挪退回来，松手一起删。安卓、鸿蒙有，iPhone 没有。
- **最下一排不好按，可以自己抬高键盘了**：**外观 → 大小与样式 → 键盘底部边距** 里新加 **自己调**，横屏、竖屏各一条滑块，调键离屏幕底边多远（0～100），换导航方式后距离不变；只拖一条，另一条管的方向键盘不动。安卓上拖的时候上面的预览跟着动，点确定才生效；鸿蒙上松手就生效。**跟随主题**、**贴底** 照旧；原来的 **无**、**少**、**多** 换成了滑块，以前选过的位置不变。没改过这一项的，键盘还在原处。安卓、鸿蒙都有（鸿蒙最低到系统那一行上面）。
- 安卓：在 Termux、ConnectBot、远程桌面这类终端里，标点默认是半角（在那里切换只管终端），英文按键直接上屏，不自动配对括号，打的不学；**粘贴** 能用了，好几行的内容不打进去，提示改用终端自己的粘贴；**撤销** 不再把 Ctrl+Z 发给终端。见[常见问题](docs/faq.md#在终端里)。
- 语音：刚打开键盘就说话、模型还在载入时，说的话不再丢，载入后照样识别，这时显示「识别中…」；还没出字就离开了输入框的，说一声「上次说的没有上屏」。安卓、鸿蒙都有。安卓上没有麦克风权限时，键盘上方写明为什么用不了、去哪里打开。
- 网页主题制作页和键盘布局页最上面多了一条 **让 AI 替你做**：下载技能包，照三步说明交给 Claude、Codex、Cursor 或聊天 AI，说想要什么就行。
- 网页主题制作页和键盘布局页更好上手了：太大的图自动缩小，裁切松手就用上，问题用白话说、缺的颜色点一下补上，满的一排加键时自动收窄，图标写着中文名字，触屏上点 **加选** 能选几个键。
- 网页上做主题和做键盘布局成了两个标签：页面最上面的 **做主题**、**做键盘**，电脑和手机上都在同一个地方，点一下就换。换过去之前先把做到一半的存进草稿，点回来直接接着做，不再问要不要恢复；存不下时先问再换。原来顶栏和 **文件** 菜单里的链接去掉了，两个网址不变。
- 网页主题制作页能设空格键上写什么（**空格上显示**）：输入法名、自己写的字、图标，或什么都不写。
- 鸿蒙：设置和安卓一样分了类，首页有「开始使用」几步和试一试，支持深色模式和系统大字。提示条移到键盘上方，不再盖住工具栏和按键。浏览器地址栏、邮箱框里能打中文了，`/`、`@`、`.`、`.com` 这几个键先把打着的字母原样上屏；应用自己的邮箱框打开时是英文。语音识别快了，**关于 → 诊断** 里能看上一次识别用了多久、**测速**。
- 隐私政策补全了：写明从 Google Play 装的版本由 Google Play 下载文字包、带着 Google 的下载库、比 GitHub 版多哪五个权限，也写了测试中的 Windows 版。应用自己照旧没有网络权限。
- 鸿蒙：**键盘底部边距** 里的 **贴底** 去掉了：键盘下面那一行是系统自己的（🌐、收起），输入法用不了，选了和没选一样。选过它的键盘位置不变。
- 打到一半在 **⋯** 里切换 **用我的输入习惯**，正在打的不再丢，打完这个词再按新的来，这个词不学；打到一半点 **清掉最近**，正在打的先上屏再清。安卓、鸿蒙、iPhone 都有。

### 修复

- 语音：选中着字说话，取消后选中的字还在，说完上屏才换掉它（以前一出字选中的就没了，取消也回不来）。说着时换到网页里的另一个框，说的不会再打进新框（包括密码框），没进原来那个框的在键盘上方提示「刚才没上屏的」，点 **放到这里** 才上屏。说着时应用重新开始输入，前后两句之间的标点不再丢。增强语音说完停顿时把消息发出去，最后半句不再又出现在空框里；写成「12.3万」「1/3」的数字后整理失败，也不再把这句重打一遍。安卓、鸿蒙都有。
- 鸿蒙：打着的拼音还没上屏就说话，先上屏，说的接在后面；以前拼音会丢掉。说得长时，语音那一层显示最后说的几行，不再停在开头。
- 鸿蒙：说着话时按返回收起键盘，框里只留下当时显示的半句，后面的没了也不说；现在下次打开键盘时提示「刚才没上屏的：…」，点 **放到这里** 补上后半句，已经在框里的不会再来一遍。**诊断** 里这一次也不再写「没出字」。
- 从备份恢复后，导入的词库有时在键盘里不生效：安卓上偶尔出现，鸿蒙上要打开一次 **基础词库** 页才生效；备份里还没转换的 `.txt` 词库也一样。现在恢复完就能用。
- 英文：句首打 `iphone` 不再变成 IPhone，这样中间有大写的名字照本来的写法（iPhone）；九键、滑行也一样。
- iPhone：打字时候选栏右边的 ⌄ 和没打字时的 **隐藏键盘** 在有些屏幕宽度上错开 1–2 点，现在在同一个位置。
- 九键左列（数字键盘左列、宽屏侧区的符号列也是）滑过以后，点最上面一项上方的空隙，选中的是滚出去、看不见的那一项；现在选看得见的、挨着的那一项，下边的空隙也一样。鸿蒙上剪贴板的卡片滚到半截时一直画到标题行下沿，不再有一条看着空、点了却会粘贴的边。
- 鸿蒙：App 没在运行时从键盘打开它的页（**主题**、**设置**、**编辑这一列…** 等），首页会盖在那一页上面，要按返回才看到；现在直接就是那一页。
- 安卓、鸿蒙：打完算式再按 ⌫，剩下的已经不是算式（比如 2+）时，栏上还留着刚才的结果；现在跟着收起。
- 展开候选右边那一列的 ⌫ 跟着键盘走，鸿蒙、iPhone 也和安卓一样了：打开它的键盘 ⌫ 在最上一行（九键、注音九键、笔画、数字键盘）时，⌫ 放到这一列最上面，在同一个角上。鸿蒙上以前总在第三个；iPhone 上挪过 ⌫ 的自己做的布局以前不跟，现在看它的 ⌫ 在哪一行。
- iPhone：用着自己做的 26 键布局时，展开候选、表情、颜文字、表情搜索打开来还是字母键，用不了；现在能用了。
- 鸿蒙：**按键字符和快捷键** 的对话框里，命令旁边的 **换** 伸出了卡片边框；现在在框里。
- 剪贴板搜索出来的条目能长按了：和列表里一样的菜单（收藏、切词、编辑、存为快速输入、分享、删除；已经收藏的是取消收藏），做完还在搜索里，结果跟着更新，也能撤销。以前长按什么都不出现。安卓、鸿蒙、iPhone 都一样（iPhone 的键盘里没有分享，编辑和存为快速输入只提示到 App 里做，搜索还开着）。
- 有些应用每打一个字就重新开始一次输入，这时手指还按着的键会丢字，两个拇指打得快时也会；现在照常打出来。在键上手写，写到一半的字也不再丢掉已写的笔画，也不会先把认了一半的字打出来。安卓。
- iPhone：双拼九键、英文九键左边那一列是空的，现在和拼音九键一样有标点，打双拼时列出音节；邮箱、网址框里栏上的后缀在边上会发虚；小屏手机上 **⋯** 面板的 **关闭** 在屏幕外面、点不到；剪贴板、文本编辑、快速输入打开时，旁白还会读到下面的字母键；**工具栏按钮** 页开着时在键盘上固定的按钮，回到这一页再改别的就被改回去；在 App 里打字时从系统键盘换到幽默输入法，输入框会被挡住。
- iPhone：没开 **允许完全访问** 时、在用户名框里，滑行输入用不了，现在能用；没开时候选也看光标前的文字了（密码、用户名、验证码、卡号框里照旧不读）；候选栏放不下的几个候选，点 ⌄ 展开后也找不到，现在接着往下列；从网页复制的内容有时粘贴出来是乱码；很长的内容（几十万字，最多约 1 MB）也能整段粘贴，超过 10 万字的不记进剪贴板；导出备份时手机锁屏，不再导出失败。
- 安卓 14 及更早：应用藏起了状态栏时，键盘弹出来屏幕顶上多一条浅色的边（0.7.3 才有）；现在没有了。
- 安卓 12 及更早：横过来再转回竖屏，英文键盘还是分体的，悬浮键盘被切掉一截，打到一半的拼音没了；现在都对。
- 安卓：**外观** 页的键盘预览，键下面留的空白和真键盘一样高了；手势条很细或隐藏了的手机上，以前预览里多空出一条。
- 逐字选字时，选好前几个字以后，后面的字画过的笔画、声调还算数，不用重画。
- 换输入法的一瞬间，键盘上方的提示会往上跳一下，这时点 **撤销** 会点到后面的应用；现在不跳。
- 手动加的词，在码表和笔画里长按也有 **删除** 了。
- 长按屏蔽了一个英文词，再点 **撤销**，词其实还被屏蔽着；现在真的放回来。句首长按屏蔽 Hello 这类词也管用了，以前它照样出现。
- **退回恢复前** 会弄丢词：恢复以前就学到（或导入）的词，如果备份的 **手动添加的词** 里也有，退回时会被忘掉，以后逐字打也学不回来；备份带来的词退回以后，再从别的备份恢复也回不来。现在退回后和恢复前一样。
- 长按 **删除** 固定过的你的词，词删了，固定还在，它照样排第一；现在固定一起取消，点 **撤销** 一起回来。
- 屏蔽了只在导入的词库里的词，或者「我的iPhone」这样汉字夹英文的候选，重启后又出现；现在一直屏蔽着，在 **屏蔽的词** 里也能恢复。
- 导入 **用户词库** 时，第三列是百分数（Rime 词库的 `5%`）或 `6.1e-05` 这样的数的词会漏掉；现在都导入。
- 英文：删掉自动加的空格接着打（inform 后面打 ation），或者点到半个词后面接着打，后半截不再当成另一个词去改（以前会变成 informaction），也不学进词库；改正被退格撤回以后，删光另打一个词照常改正，不会被记成以后都不改。
- 英文：九键在句子中间打普通词，先出小写（may、school），不再是 May、School 排在前面；前面的话明显要大写时照旧先出大写（from the 后面的 US），Google 这类名字照本来的写法。关掉 **句首自动大写** 后，句首联想的词也是小写（名字除外）。全大写打字时长按屏蔽 IPHONE，屏蔽的是 iPhone，以前屏蔽了没用。
- 手写：少见的字（忐、囹 等）屏蔽后不再出现；和打字混着用时，删掉的字、标点前面的字不再影响后面的候选，上屏的句子后面打了标点再退格，也不会把学到的句子忘掉。
- 语音输入后在同一处改两次词，以前手动加好的词不会再被删掉（安卓）。
- 安卓：导入了特别大的词库，键盘会因为内存不够反复关掉；现在用的内存少多了，合并时连着两次把键盘关掉的词库先跳过，不影响打字。
- 鸿蒙：**按键** 里的 **滑动方向** 打开是空白；宠物站在键盘上面、拖到别处以后点不到；双拼在网址、邮箱框里 `;` 不按方案来。现在都好了。
- 笔画：打了几画按回车上屏、再退格删掉，前面刚学会的词不再跟着忘掉；用 **分词** 打到一半就放进符号或表情时，后面没见过的字不再和前面的连成你的词。
- 五笔拼音：带 `z` 的拼音（`zai`、`zhong`、`xianzai`）按拼音算，不再当成万能键：「在」排在五笔猜出来的字前面，选过的会往前排，长按也有 **固定首位**、**往后排**、**屏蔽**。
- 滑行输入：移动过光标以后再点另外的读法，不再把原来的拼音留半截在后面；码表里点一个打满就自动上屏的，后面照样给联想和表情；**拼** 开着时划的按拼音查，不再当成码表的编码。
- 候选词注音和词卡：小女儿、试管婴儿、幸运儿、弄潮儿这些词的「儿」读 ér，不再当成儿化。
- 候选词注音和声调筛选：多少年、流量计、供应商、理发师、正因为这些词的声调标对了，按对的声调筛选不再被去掉。要导入新的文字包。
- 简拼：九键、14 键、18 键上 z、c、s 也当 zh、ch、sh 读，18 键打 `zg` 有「中国」、`zd` 有「知道」、`sj` 有「时间」，不用再加分词键；14 键的 AS 键除外。
- 鸿蒙：导入别的输入法的皮肤时图片能读出来了，没加密的搜狗皮肤能导入；加密的导入不了，会说明原因（iPhone 也一样）。
- 备份里带上了关掉的词库和快速输入的开关：关掉的词库以前只有安卓自己恢复得了，恢复到 iPhone、鸿蒙就没有了；快速输入里关掉的自带表、条目的使用顺序，从 iPhone、鸿蒙的备份恢复后都不见了。现在恢复后词库还是关着的，自带的表该关的关着，顺序也在。0.7.3 及以前的版本恢复新的备份时会跳过这些，并说一声。
- 在很多键的长按里加了很多字符或短语、加起来超过 4 KB 时（比如 26 个字母每个十条），备份里没有它们，也不说；从 iPhone 自己的备份恢复，还会把所有键的长按变回自带的。现在带到 16 KB，滑动列也一样；再多就不让存，提示删短一些。备份里没带上的设置，备份完会点名说。安卓、鸿蒙、iPhone 都一样。
- 复制的链接里有像跟踪参数、后面却不是网址的一段（比如 Instagram 分享链接的 `igsh=…U=`）时，**去除链接中的跟踪参数** 会把整条链接换成一两个字符，甚至清空；现在只有后面真是一个网址时才换。Google 的 AMP 链接换成原网页时补上 `https://`。安卓、鸿蒙都一样（iPhone 没有这一项）。
- 鸿蒙、iPhone：键盘上长按自定义短语、常用词，菜单里不再有 **从自定义词组中删除**、**从常用词中删除**：点了会说删好了，其实没有删，下次打开又出来。要删到 App 的 **词库与短语** 里删；安卓不变。
- 鸿蒙、iPhone：存储满了、没存下时照实说。键盘上屏蔽、固定一个词没存下，提示「没存下：腾出空间，再试一次」，词还在候选里，不再说做好了；学到的词存不下时在键盘上说一声；鸿蒙 App 里加、删、屏蔽的词没存下，那一条写着「没全存下」。iPhone 上学习记录有一部分读不出来时，键盘和 App 的词库页也会说，告诉你去 **学习备份** 里恢复。
- 安卓：在终端（如 Termux）里，英文九键用默认的 **预测** 打法什么都打不出来；现在和网址框一样，连按选字母。用 **连按** 打法（或连按 1 键选标点）时，以前每按一下多出一个（两下 5 打出 `jk`），现在换掉前一个。
- 安卓：手写还没上屏的字，直接点到别的输入框时会写进新点的那个框；现在不会自己写进去，键盘上方提示一声，点 **放到这里** 才写。这时没有键盘、切到桌面或点到没有输入框的地方，都先留着（最多 5 分钟），下次在输入框里弹出键盘时再提示，说话没进原来那个框的也一样。密码框、无痕输入和终端不提示，直接丢掉。
- 安卓剪贴板：手机时间往回调以后，新复制的排不到最前，历史满了还会马上被删；从剪贴板的编辑页复制密码，会在历史里多出一条不遮住的。都修好了，个别应用复制的没有类型的文字也能记下。
- 安卓：一个框里打了前引号「“」没打后引号，换到别的框，第一个引号变成了后引号；现在从前引号开始。
- 安卓：打着五笔等码表时折叠手机、换键盘样式，回车键上的 **确定** 变回了换行；手指在滑选、编辑菜单上时被系统打断，之后滑行输入打不出字；整框删除、剪切、清除后，联想和选字还按删掉的字来；导入备份失败后键盘要换个应用才能打字。都修好了。
- 安卓设置：长短、快慢这类几档可选的设置，点 **默认** 选成了第一档；键盘样式点 **默认** 存成了 **普通**，横屏不再自动分体；导出主题时转了屏，导出的是空文件；出过错的主题改过深浅色后没换回默认主题。都修好了。
- 导入故意做坏的词库、皮肤和主题，不再卡住很久、占满内存或闪退：太大、太复杂的马上拒绝并说明原因；从备份恢复的词库里有长得没有尽头的一行，跳过它，别的词照常能用。平常的文件离这些上限很远。
- 导入 FlorisBoard、同文的皮肤，字体文件太大或包里没有时，说明里写的是字体没带过来，不再说成调整了字号。FlorisBoard 扩展里两个主题都是深色背景时，写明不是夜间的那个当浅色版，不再丢掉。
- iPhone：导入带键位的皮肤，不再叫你勾一个没有的 **一起导入**，改为写明键位没有带过来。
- iPhone：拼音打到一半时点符号、表情、颜文字，粘贴，或点左边一列的符号，它们跑到正在打的词前面（「★你」）；现在和安卓一样，先上屏第一个候选，再接上它（「你★」），每种输入法都是；邮箱、网址框里先上屏的是打的字母（baidu★）。打到一半在数字键盘上点数字是选候选，邮箱、网址框里则是打出这个数字（zhang1），`_`、`?` 这些符号也原样打出。
- iPhone：打字打到一半拉下控制中心、或弹出系统的提示再回来，打的拼音和候选还在，能接着打；以前全没了。回到桌面再回来还是清掉，密码框里打到一半的也清掉。
- iPhone：用户名、验证码、银行卡号框里点过的符号，不再记进符号面板的「最近」；打字中途变成密码框的也一样。
- iPhone：数字键盘能锁了：长按 **返回**，角上出来一把小锁，换到别的普通框、收起再弹出都还是数字键盘；不锁时，键盘没收起就换框也留着数字键盘，和安卓一样。从数字键盘打开符号面板，返回还是数字键盘。
- iPhone：九键、数字键盘左边一列里加的快捷命令（复制、粘贴、打开 ⋯ 面板等）以前不出现，现在画成图标，点了就做；`https://` 这样带冒号的几个字点了能打出来；标了 **不转中文标点** 的标点照原样打出。
- iPhone：展开的候选跟 **候选字号** 和 **候选词注音** 了：字一样大，读音标在同样的位置，每行和候选栏里那一行一样高。以前总是 20 号字、不注音。
- iPhone：在五笔、笔画这类里长按屏蔽的单字，App 的 **词库与短语** 里现在有 **码表里按码屏蔽的**，能看、能恢复。
- 鸿蒙、iPhone：英文下打开 **快速输入**，打了一半再点符号、表情或粘贴，会先上屏第一条，再接上它；以前那一条丢了。
- iPhone：拖着宠物时被来电打断或收起了键盘，宠物不再停在那一帧、打字也不动。
- 读不出来的自动备份，**清空学到的** 和 **全部清空** 现在都删掉；**全部清空** 还会删掉恢复时没读出来、另放一边的那份备份，和读不出来的「语音以后总是写」的词，删不掉会说一声；存到一半被系统关掉的自动备份，清空学到的、清掉最近时也一起删。手机时间调快过几天又调回来的，**清掉最近** 现在清得掉调回来以后打的字。
- 写好放了半小时以上才发出的消息，发出后接着打字，不会再把发出去的词当成打错的、忘掉；九键、14 键、18 键、乱序17 上 U 直接上屏后删掉它，也不会忘掉前面选的字。
- 添加输入法的框里，名字和上一个输入法的说明挤在一起，分不清谁是谁的；现在一个一行，中间空开。新增主题、新增布局、插入变量、导入的词的列表也一样。安卓。
- 鸿蒙、iPhone：主题给某块键盘的键单独设的样子（比如 `k18/r1c1`），在从那块键盘改来的自己的布局上也算数了，和安卓一样。
- 鸿蒙、iPhone：主题只给某块键盘写的样子（`@keyboard=k18` 这样的）现在在那块键盘上算数了，从它改来的自己的布局也一样，和安卓一样。
- 鸿蒙：数字键盘能锁住了，和安卓一样：长按 **返回** 锁上（角上出现小锁），换框、收起再弹出都还是数字键盘，点 **返回** 或再长按解开。点 123 打开的数字键盘，换到下一个普通框也留着；从它打开的符号面板返回时回到数字键盘。
- 鸿蒙：展开候选后，候选旁边的小字也在了（五笔等码表还要打什么、快速输入的注释），不再只有字。快速输入显示成列表时，长按一条有菜单（上屏、复制、编辑、删除），第 17 条起也有注释。
- 鸿蒙：输入框收下了字却没写进去时（网页里的框转屏后最常见），字不再不声不响地丢掉：键盘上方写着「没写进去：…，点一下输入框」，点那一行再写一次。候选、手写、剪贴板、快速输入都一样，框只是慢的话不会写两份。
- 鸿蒙：手写还没上屏就点到别的框或收起了键盘，写的字以前会丢；现在下一个框里提示「刚才没上屏的：…」，点 **放到这里** 才写，最多留 5 分钟。密码、数字、电话、日期的框里不提示，也不写。鸿蒙不告诉输入法一个框是不是无痕的，那里照样提示。
- 鸿蒙：备份、主题、布局、词库和短语导出到一半没写全（存储满了、网盘断了）时，现在说没写全，不再当成已保存。空间不够时先说，不动原来的文件；覆盖到一半失败的，写明原来的文件已经没了。
- 鸿蒙：**基础词库** 里坏掉的或没转换成的词库，以前照样写「已开启 · N 个词」；现在写明读不了或可能不全，叫你删掉后重新导入。
- 鸿蒙：点候选、工具栏按钮、符号、表情、左边的滑动列、文本编辑、剪贴板和快速输入的条目，现在和按键一样振动、出按键音，照同样的设置。语音变成「正在听…」时振一下，按着空格不看屏幕也知道能说了；手指滑进、滑出取消区时也振。
- 鸿蒙：设置里的开关，点整行都能开关，不用对准右边那个小开关；读屏念出是哪一项、开着还是关着。
- 鸿蒙：**大小与样式** 最下面多了 **动画** 两项，和安卓一样：**禁用动画** 关掉键盘里的动画，**键盘动效** 只管主题的（按键渐变、缩放、涟漪、粒子和宠物）。从安卓恢复来的照样算数，以前鸿蒙上没有地方改。
- 鸿蒙：**文本编辑** 里点 **复制** 以后，有的框还选中着那段字，接着打字会把它换掉；现在光标放到这段字的后面。
- 打辅助码时，候选栏第一页（7 个）以后的候选和展开的候选，上方也写出辅助码了；以前只有第一页的有。
- 打辅助码时，第一个字的几个码都写在第一个字上方；以前两个字的词碰上两个码（「今天」的 `ra rv`），会一个字上写一个，看着像第二个字的码。
- 安卓：自己做的布局是从乱序17 或注音键盘改来的，打开 **快速输入** 时还是那块键盘，打不了关键词的字母；现在和自带的一样，换成 26 键，退出后换回来。
- 在点 123 打开的数字键盘上用 **切输入法**、**选输入法**、**切键盘**（键上的滑动，或工具栏的 🌐），换过去的字母键盘被数字盖着看不见；现在回到字母键盘。数字框自带的数字键盘、长按 **返回** 锁住的数字键盘照旧不动。安卓、鸿蒙、iPhone 都一样。

### Main changes

- **Tables and strokes learn as pinyin does, into one list of your words**: a word typed a character at a time in Wubi, Erbi, Ziranma and the other tables is learned by itself; the 「要记住…吗？」 prompt is gone and there is nothing to tap. Once keeps the word and puts it second, three times puts it first (common words sooner). Words the dictionary lacks are kept only once seen in two different places, so half sentences do not become words. A new word typed in strokes with **分词** is learned as in pinyin, the second time it is put in (one of five characters or more, picked piece by piece, the first time). Wherever a word was learned, pinyin, tables and strokes all type it. Long-press **删除** removes it from every input method, and typing it by characters does not bring it back. Nothing is learned in password fields, incognito fields or terminals.
- **Words sharing a table code follow the text before them**: `fcu` gives 去 first after 我要 and 云 after 蓝天白. One picked twice in a row comes first after that same word and nowhere else; one- and two-key codes keep the table's order until you pick otherwise. The table settings **调频**, **恢复码表顺序** and **逐字打出后给出组词** are gone: long-press **固定首位** to keep a character first, **忘掉学到的** to go back to the table's order, or use **清空学到的**, which now clears the tables' learned order too.
- **Imported and hand-added words come earlier**: among words not picked yet, yours (added by hand or learned alike) go first, then words imported into the user dictionary, then the built-in ones; the first candidate stays. An imported word goes ahead only of words of the same pinyin and length, and under initials alone it comes late as before. Imported words used to come after the built-in ones, so merge a large mixed list into the base dictionary instead. Tables do the same: their first stays, then your words, imported ones, the table's others.
- **Strokes drawn on the keys can pick a tone, and two fingers switch between the two**: with **在键上划 → 笔画筛选** on, a stroke drawn on the keys can be read as a tone, ˉ ˊ ˇ ˋ for the first to the fourth, drawn from either end, and only candidates whose first character has it stay. The new **两指手势** (**设置 → 按键 → 手势**, on by default): two fingers swiped the same way on the letter keys. Left or right switches between **笔画筛选** and **声调筛选**, down opens the **⋯** panel (the toolbar's buttons with their names: themes, one hand, floating and the settings), up does nothing by default; each way can be given another quick command, and none works with a screen reader on. The **调 / 笔** choice under the expanded candidates is the same one, strokes by default now. On Android, HarmonyOS and iPhone.
- **The toolbar is arranged on the bar itself**: **设置 → 按键 → 工具栏按钮** shows the bar at the top. Drag a button on it, hold and drag one in the **⋯** panel, or tap one and choose **放到左边**, **放到右边**, **展开后显示**, **放回面板** or **隐藏**; one you never use can be hidden for good and found again on the same page; the **⋯** button moves and hides like the others. The two sides may fill the whole bar; a clipboard suggestion or a sum's result is shown over the bar, and the buttons are back in their places after it. Changes are undone step by step with **撤销**, **恢复默认** too. A long press on the keyboard, on the bar or in the **⋯** panel, has the same menu. After the update bar and panel look as before. **显示展开按钮** can be turned off; the toolbar then opens with a sideways swipe on the bar or the quick command **展开/收起工具栏**, and **按钮均匀排开** then spaces the bar's buttons evenly from end to end. There is a new **切换输入法** (🌐) button, and **输入法设置** has an icon of its own. On Android, HarmonyOS and iPhone (where **工具栏设置…** only points to the app).
- **Go back and pick again**: a wrong pick earlier in the sentence is put right by tapping the word in the code row (or moving the cursor back to it with a swipe on the space bar): the candidates are that word's, and one of the same length replaces it alone, the later picks staying. Backspace there undoes the pick and deletes no letters. The code row grows when tapped, and a long press and slide moves the cursor step by step under a magnifier. On Android, HarmonyOS and iPhone; for strokes split with **分词** too, whose picks now wait in the code row and go in together.
- **Any syllable in the middle changed alone**, picked or not: tap one in the code row and the candidates are its characters, with its other readings in the nine keys' left column (6442662, tap `hao`: gao, gan, han …); choosing one changes only that syllable, and Backspace right after takes it back. On the nine, 18, 14 and 乱序17 keys, Shuangpin and Zhuyin; characters only on the full keyboard. On Android, HarmonyOS and iPhone ([help](docs/pinyin.md#打字)).
- **A theme can give each key a sound of its own**, for a piano or a typewriter: one for A, another for S. In the web theme maker's **按键音**, tap a key and choose a file, or choose several at once, matched by name (`a.wav` to A); keys without one play their kind's (letters, function keys, space, enter, backspace) as before. Android, HarmonyOS and iPhone import and play them. Older versions import such a theme too and play the five kinds. A theme takes up to 64 sound files, 8 MB decoded. A few unusual Ogg files are no longer taken: those whose first page is not number 0, and those trimmed at the start that decode to over a second in all; exporting them again mends them.

### Smaller changes

- **Chinese in password fields**: a password field still opens in English; the globe key (or its picker, a swipe that switches, or Ctrl+Space, Shift and Ctrl+Shift on a hardware keyboard) switches to a Chinese input method there, with candidates as usual, and back. It holds for that one field: the next one opens in English again and other fields are not affected. Nothing typed there is learned or kept, and nothing is predicted. PIN fields are unchanged. Android only: HarmonyOS and iOS put up the system's own keyboard in password fields.
- Words a table remembered before the upgrade are yours everywhere now, pinyin included; a table that had **调频** on keeps its old first candidates until you pick others; one that had it off (and strokes, where you had turned it off) says once above the keyboard, as you first use it, how candidates are ordered now. Older backups restore as before.
- A learned word may take a code that used to commit itself when complete; that code then waits for space, a pick or the next code.
- **Blocking a word** (two characters or more) now holds in pinyin, the tables and strokes alike, a table's own words included; a single character is still blocked only under the code or strokes typed. A word deleted or blocked in strokes no longer comes back when spelled with other strokes; a word with several readings (大夫) blocked in a table, in strokes, in handwriting or among the predictions is blocked under all of them, and undone under all; one typed in pinyin is still blocked as it was typed. Blocks made under one code before the upgrade stay as they were.
- New words typed in strokes a character at a time, without 分词, can be recalled with it afterwards: after typing 甜王来了, `丿一'一` has 甜王, however many strokes each character gets. They come after the dictionary's first five and stay in strokes only; picked once with 分词 they come first, picked twice they become your words. They are forgotten after 30 typing days unused.
- **Whole sentences in strokes with 分词**: the first few strokes of each character with **分词** between them now make sentences of up to twelve characters (晚上回家吃饭); with three strokes each the whole sentence is right and first about one time in four, with four about half the time. With only two each, the words of the first characters are listed first (晚上, 早上), then one sentence, as in pinyin; picking a word leaves the other strokes to go on with, and a punctuation mark or 0 puts in the sentence. Before, five characters or more that the dictionary lacks listed the first character alone.
- The stroke keyboard can be written on: tap **手写** on the toolbar and write over its nine middle keys, as on the nine keys; tap it again to type strokes as before. The button used to light up there while nothing could be written. Android and HarmonyOS (iPhone has no handwriting).
- The strokes' **调频** switch is gone: their candidates always follow your picks, as pinyin's and the tables' do (if it was off, what was learned meanwhile shows after the upgrade; hold a candidate and choose **忘掉** to drop it). With 分词, words typed equally often are listed last typed first; your words with a character such as 𬌗, two code units long, can be typed too; and **为什么排在这** says when a word was recognised by its characters' strokes.
- Strokes can be put right in the middle: tap the code row (or slide on space) to move the cursor there; strokes, 通配 and 分词 go in at the cursor and backspace takes the stroke before it, as in the tables. On Android, HarmonyOS and iPhone.
- Settings that do nothing for strokes say so (**在键上划**, **只从没有下滑命令的键起笔**), as does merging a list into the base dictionary, whose words strokes cannot type.
- Words of the lists you imported can be typed in strokes with **分词**, after the dictionary's; put in twice they are yours. Dictionaries merged into the base one are not among them.
- Strokes list emoji, symbols and dates too, by the same settings as pinyin and the tables: ❤️ after 心, today's date after 日期.
- Recent words come up a little more readily, in sentences and among candidates; common ones hardly move. This comes with the new text pack.
- Cleaner next-word predictions: most of the word pairs and phrases that porn and gambling pages brought into the built-in model are gone, so everyday words are seldom followed by obscene ones any more. Words the dictionary had added to the Wubi, Ziranma and Erbi tables and no longer has go from them too; the tables' own words stay, but for the wrong ones of the next line. What you have typed yourself stays. This too needs the new text pack; the old one goes on working.
- English words in Chinese typing: each word comes in one form. Everyday words are in lower case (hello, store, hot, apple, with no Hello or HOT beside them), names and abbreviations as they are written (Google, iPhone, Nike, IT), and Chinese candidates get the places back. Another form you have pinned, or added to the English dictionary, stays. This comes with the new text pack.
- The dictionary was gone through word by word (this needs the new text pack): about 1,200 words have their readings put right (雪佛兰 types as `xue'fo'lan`; words such as 戛纳, 卡住 and 剥开 by the right reading and the one people commonly use), and about 4,000 typos, broken pieces and non-standard spellings are gone (自已, 做为, 什麽, 过份, 帐号), 2,500 of them the Wubi, Erbi and Ziranma tables' own. The code a wrong form was typed under now gives the right word (`cuo'bu'ji'fang` types 猝不及防). Words you have typed or added stay.
- 乱序17 has a syllable bar: beside the code are the syllables the two keys can be read as, and a tap settles on one; the 14- and 18-key layouts on HarmonyOS and iPhone have it too.
- When a page of the app does not open from the keyboard (**主题**, **输入法设置**, **按键** and others of the **⋯** panel), a line above the keyboard says so and what to do: most likely the phone's system blocked it, and the app's icon opens it; on Xiaomi, OPPO and vivo you can also allow 「后台弹出界面」. With the phone locked it says to unlock first. Before, the tap did nothing. HarmonyOS says it too when the system refuses. See the [FAQ](docs/faq.md#遇到问题).
- **回车键直接发送** (a new switch in **通用输入**, off by default): Return sends your message in a chat, and a long press on Return starts a new line. Works in QQ, Telegram and WeChat; other apps may not be fully supported. Android only.
- HarmonyOS: the keyboard types as soon as it is installed. The text pack comes with the app, with nothing to download or import, and is updated with it. After an update from 0.7.3 the new one is used at once and the one imported before is deleted (some 330 MB back); the words learned stay. A newer pack can still be imported. The app is some 330 MB larger for it.
- iPhone: the keyboard types as soon as it is added. The text pack comes inside the app, with no import (a newer one can still be imported), and typing no longer needs **Allow Full Access**: without it the words you added, pinned and blocked and an imported aux code table still apply, but the keyboard learns no new words, has no clipboard, vibration or key sounds and does not keep settings changed on it, and says why and where to turn it on; turned on later, it takes effect at once. The app has an icon.
- The iPhone app: its first page opens with three steps (add the keyboard, with a button to the system's settings; Full Access, optional, and what it gives; try typing), folded into a line once done. A new **关于** page at the bottom has the version, the help, the privacy policy, the licences and where to report a problem. The **外观** page is laid out anew; **编码行** offers only the two heights that differ on iPhone; every input method's page ends with a link to the settings they share.
- iPhone: a field for numbers and punctuation opens on the number pad, the letters a key away. A held candidate's menu is a floating card, whole on small screens too.
- After the first candidate, words that read more of the keys come first: with a long code typed, long words lead and short ones that match only its first keys follow. So in pinyin, shuangpin, nine, 14 and 18 keys, zhuyin and the tables' pinyin lookup; the first candidate stays.
- **The expanded candidates in two halves**: with the stroke (or tone) filter on and something typed, the left seven tenths of the page take strokes or tones to filter by, and the right scrolls. A note covers it the first time; **再显示一次候选页分区提示** on the **手势** page shows it again. On Android, HarmonyOS and iPhone.
- **候选栏最多显示几个词**: a new setting under **外观 → 大小与样式**, automatic or 3 to 8, automatic by default; it is not **每页候选数**. On iPhone the bar still scrolls where a cell would be too narrow.
- **工具栏占满编码行** (Toolbar fills the code row): a new switch in **外观 → 大小与样式**, off by default. With the code row in the keyboard, that row is empty while you are not typing and the icons sit low; on, the toolbar takes it too, its icons centred and easier to tap. Typing looks as before, and the keyboard's height never changes. On Android, HarmonyOS and iPhone. The iPhone's toolbar used to take both rows always; it is now on the candidates' row by default, as on Android, and this switch brings the old look back. The **⌄** beside the candidates is level with them there too.
- **Sums need no equals sign**: type `3+3` and the bar offers 「6」, which replaces the sum, and 「3+3=6」, which adds the result after it. Without `=` it takes a plus or a times sign, and dates, phone numbers and versions offer nothing. The setting **点算式结果时替换整个算式** is gone: the one you tap decides.
- The symbol panel has a **网址** page: `www.`, `https://`, `.com`, `.com.cn`, `@qq.com` and others typed whole with a tap, always half width. On Android, HarmonyOS and iPhone.
- The symbol panel has a **拼音** page: the letters with tone marks, `ā á ǎ à` and so on, a vowel's four tones to a row. On Android, HarmonyOS and iPhone.
- More quick commands for a key's up and down swipes and for the pet: the ⋯ panel, the symbol panel, the number pad, typing by parts, full width, Chinese or English punctuation, readings on candidates, opening the toolbar, switching the stroke and tone filters, 全/单 (the key under the expanded candidates: single characters only, on the folded bar too), the four tones, and handwriting and the floating keyboard (not on iPhone). Commands are picked from a tab a group (editing, cursor, panels, keyboard, switches, strokes and tones), opened on the one chosen now.
- Quick input shown as a list has a row on top, **全部**, each folder and **未分类**, when entries are in more than one folder; a tap shows that one alone. On Android, HarmonyOS and iPhone.
- 乱序17 takes aux codes: 自然码's by the initial each letter stands for (v is Zh, i is Ch, u is Sh), the key to press shown above the candidates. A table you import works if it is coded by initials.
- Aux codes on the nine keys, pinyin's and 双拼's: after **形** press the key a letter is on; any letter of the key counts, and the letters are still shown above the candidates. On Android, HarmonyOS and iPhone ([拼音 · 辅助码](docs/pinyin.md#辅助码)).
- Strokes, tones and aux codes each filter one of three ways: **首字**, all of the first character; **逐字**, one per character; **任意字**, whichever character fits. With aux codes 逐字, `zhending`, 形, `jb` keeps 「镇定」. Each has its own setting, **笔画筛选方式** and **声调筛选方式** in **Shared typing** and **辅助码方式** under **辅助码**, and starts as before. On Android, HarmonyOS and iPhone ([三种筛选方式](docs/pinyin.md#三种筛选方式)).
- Lunar dates in **自定义短语** and in long-press and swipe texts: `$lunar_year_cn` (丙午), `$zodiac_cn` (马), `$lunar_month_cn`, `$lunar_day_cn`; `rq` offers a lunar date too, unless you have added or deleted an `rq` phrase of your own. For 1900 to 2100.
- While swiping left from backspace to select and delete, move the finger up to take in the line above, one at a time, and down to give it back; lifting deletes it all. On Android and HarmonyOS, not iPhone.
- **Raise the keyboard yourself when the bottom keys are hard to reach**: **外观 → 大小与样式 → 键盘底部边距** has **自己调**, a slider each for portrait and landscape that sets how far the keys are from the edge of the screen (0–100); the distance stays when the navigation mode changes, and if you move only one slider the keyboard stays where it was the other way up. On Android the preview above follows as you drag and OK applies it; on HarmonyOS it applies as you let go. **跟随主题** and **贴底** are as before; the slider replaces **无**, **少** and **多**, and a position chosen earlier stays where it is. If you never touched this setting, the keyboard does not move. Android and HarmonyOS (there no lower than just above the system's row).
- Android: in terminals (Termux, ConnectBot, remote desktops) punctuation is half width by default (switching it there holds for terminals alone), English keys are typed as they are, brackets are not paired and nothing is learned. **粘贴** works, but several lines are not typed in: a line above the keyboard says to use the terminal's own paste; **撤销** no longer sends the terminal Ctrl+Z. See the [FAQ](docs/faq.md#在终端里).
- Voice: speak right after the keyboard opens, while the models load, and what you said is no longer lost: it is recognised once they are in, 「识别中…」 shown meanwhile. Leave the field before anything is typed and a line says that it was not. On Android and HarmonyOS. On Android, without the microphone permission, a line above the keyboard says why voice does not work and where to allow it.
- The web theme maker and keyboard layout maker have a line at the top, **让 AI 替你做**: download the skill, give it to Claude, Codex, Cursor or a chat AI in three steps, and say what you want.
- The web theme maker and keyboard layout maker are easier to use: pictures that are too big are shrunk by themselves, a crop is used as you let go, problems are said in plain words and missing colours filled in with a press, a full row makes room when a key is added, icons have their names in words, and **加选** selects several keys on a touch screen.
- Making a theme and making a keyboard layout on the web are two tabs now: **做主题** and **做键盘** at the top of the page, in the same place on a computer and a phone, a press to change. What is half made is kept as a draft first and gone on with when you come back, with no question whether to restore it; where it cannot be kept, you are asked before the change. The links in the top bar and the **文件** menu are gone; the two addresses are the same.
- The web theme maker sets what the space bar shows (**空格上显示**): the input method's name, words of your own, an icon, or nothing.
- HarmonyOS: the settings are sorted as Android's, the first page has the steps to start and a field to try typing in, and dark mode and the system's large text are supported. Notices stand above the keyboard and no longer cover the toolbar and keys. Chinese can be typed in a browser's address bar and in email fields, where `/`, `@`, `.` and `.com` first commit the letters as typed; an app's own email field opens in English. Voice is recognised faster, and **关于 → 诊断** shows how long the last talk took, with a speed test (**测速**).
- The privacy policy is complete: the version from Google Play has its text pack downloaded by Google Play, carries Google's download library and has five permissions more than the one from GitHub, all named there; the Windows version in testing is covered too. The app itself still has no network permission.
- HarmonyOS: **贴底** is gone from **键盘底部边距**: the row under the keyboard is the system's own and no input method can use it, so the choice did nothing. The keyboard of those who chose it stays where it is.
- Switch **用我的输入习惯** in **⋯** half way through a word and what you are typing is no longer lost: that word is finished as it was and not learned, and the next follows the switch. **清掉最近** half way through a word puts it in first, then clears. On Android, HarmonyOS and iPhone.

### Fixes

- Voice: speaking with text selected no longer loses it when you cancel; it is replaced only when what you said goes in. Moving to another box of the same web page while talking no longer types into that box (a password one included): what did not go into the first is offered above the keyboard, and **Insert here** types it. The mark between two clauses is no longer lost when the app restarts input while you talk. With the enhanced voice, a message sent in the pause after a sentence no longer leaves its last clause in the empty box, and a failed clean-up after a number written as 12.3万 or 1/3 no longer types the sentence again. Android and HarmonyOS.
- HarmonyOS: pinyin still being typed when you start to talk goes in first, with what you say after it. It was lost before. In a long talk the voice layer shows the last lines, not the first.
- HarmonyOS: pressing back while you talk left only the half sentence shown by then in the box, and the rest was lost unsaid. The next time the keyboard opens it now offers the rest above the keys (**放到这里** puts it in), never what the box already has, and the diagnosis page no longer says that nothing came.
- Dictionaries you imported did not always work in the keyboard after restoring a backup: now and then on Android, and on HarmonyOS until the base dictionaries page was opened; `.txt` ones not yet converted neither. They work right after the restore now.
- English: `iphone` at the start of a sentence no longer turns into IPhone; names with a capital inside keep their own spelling (iPhone), on the nine keys and when gliding too.
- iPhone: on some screen widths the ⌄ at the right of the candidates stood 1–2 points off **Hide keyboard**, whose place it takes while you type; they are in the same place now.
- Once the nine keys' left column (or the number pad's, or a wide screen's symbol column) had been scrolled, a tap in the gap above its top item picked the one scrolled out of sight; it picks the visible one beside the gap now, at the bottom too. On HarmonyOS, clipboard cards scrolled half out are drawn up to the header, without the strip that looked empty and still pasted.
- HarmonyOS: a page of the app opened from the keyboard (**主题**, **设置**, **编辑这一列…** and others) while the app was not running came up under the home page, seen only after Back; now it is the page shown.
- Android and HarmonyOS: when ⌫ left what is no sum any more (such as 2+), the bar still showed the result worked out before; it goes now.
- What a clipboard search finds can be long-pressed: the same menu as in the list (favorite, split, edit, save as quick phrase, share, delete; remove from favorites for one that is there already). The search stays open, its results follow, and undo works. A long press did nothing before. The same on Android, HarmonyOS and iPhone (where the keyboard cannot share, and edit and save as quick phrase only point to the app, the search staying open).
- Some apps start the input anew after every letter: a key still held at that moment, or one of two fast thumbs, lost its letter; it is typed now. A character half written on the keys keeps its strokes too (Android).
- iPhone: the left column of the nine-key Shuangpin and English keyboards was empty; it has punctuation as the nine-key Pinyin's, and the syllables while Shuangpin is typed. The suffixes on the bar in email and URL fields blurred at its ends. On small phones the **⋯** panel's **关闭** was off the screen. With the clipboard, text editing or quick input open, VoiceOver still read the letter keys beneath. A button pinned on the keyboard while the **工具栏按钮** page was open went back once something else was changed on the page. Changing from the system's keyboard to this one while typing in the app hid the field behind it.
- The ⌫ in the right column of the expanded candidates is where the keyboard has it on HarmonyOS and iPhone too, as on Android: at the top, in the same corner, when that keyboard has ⌫ in its top row (nine keys, nine-key Zhuyin, strokes, the number pad). On HarmonyOS it was always third; on iPhone a layout of your own with ⌫ moved was not followed, and now goes by the row its ⌫ is in.
- iPhone: glide typing did not work without **Allow Full Access** or in user name fields; now it does. Without full access, candidates follow the text before the cursor too (still not read in password, user name, one-time code and card number fields). Candidates the bar had no room for were missing behind ⌄ too; its list goes on from the last one in view. Text copied from a web page could paste as garbage. Very long text (up to about 1 MB) pastes whole, though the clipboard does not keep more than 100,000 characters. A backup being exported no longer fails when the phone locks.
- iPhone: with a 26-key layout of your own, the expanded candidates, emoji, kaomoji and emoji search opened with the letter keys still in place and could not be used; they work now.
- HarmonyOS: in the dialogs of **按键字符和快捷键**, **换** beside a command stuck out of its card; it is inside now.
- Android 14 and older: over an app that hides its status bar, the keyboard put a light strip at the top of the screen (new in 0.7.3); it is gone.
- Android 12 and older: turned to landscape and back upright, the English keyboard stayed split, the floating keyboard was cut off and half-typed pinyin was lost; all three are right now.
- Android: the keyboard preview on the **外观** page leaves the same room under the keys as the keyboard does; on phones with a thin or hidden gesture line it used to show an empty strip more.
- Picking character by character, the strokes and tones drawn for the later characters still hold after the first ones are picked.
- Changing the input method made the notice above the keyboard jump up for a moment, and a tap on **撤销** then reached the app behind; it stays put.
- A word added by hand can be deleted by a long press in the tables and strokes too.
- **撤销** after blocking an English word left it blocked; it comes back now. Blocking a word such as Hello at the start of a sentence works too; it kept coming up before.
- **退回恢复前** (undoing a restore) could lose words: one you had learned or imported before the restore was forgotten if the backup had it among its hand-added words, and typing it again did not bring it back; one only the backup had brought did not return from another backup either. Everything is as it was before the restore now.
- Deleting a word of yours that was pinned left the pin, so it still came first. The pin goes with it now, and **撤销** brings both back.
- A blocked word that only an imported list has, or a blocked mix of Chinese and Latin letters (我的iPhone), was offered again after a restart. It stays blocked now, and can be restored from the list of blocked words.
- Importing into the user dictionary left out words whose third column is a percentage (Rime's `5%`) or a number like `6.1e-05`; they are imported now.
- English: going on with a word after deleting its automatic space (inform, then ation), or after tapping behind half a word, no longer has the rest corrected as a word of its own (it gave informaction) nor learned; and after a correction is taken back with a backspace, another word typed in its place is corrected as usual, not marked never to be.
- English: on the nine keys, an ordinary word in the middle of a sentence comes in lower case first (may, school) instead of May or School, unless the words before clearly ask for the capital (US after "from the"); names (Google) keep their own spelling. With **句首自动大写** off, the words predicted at a sentence's start are in lower case too, names apart. Blocking a word while typing in capitals (IPHONE) blocks iPhone; it did nothing before.
- Handwriting: a less common character (忐, 囹 and others) stays away once blocked; written and typed by turns, what was deleted or stands before a mark no longer sways what comes next, and a mark typed after a written sentence and deleted again no longer makes it forget the sentence.
- Correcting the same place twice after voice input no longer deletes a word you had added by hand (Android).
- Android: a very large imported dictionary made the keyboard run out of memory and close again and again. Merging takes far less memory now, and a dictionary that closes the keyboard twice running is skipped, typing going on.
- HarmonyOS: **滑动方向** under **按键** opened blank; a pet standing on the keyboard could not be tapped once dragged elsewhere; in URL and email fields shuangpin's `;` did not follow the scheme. All are right now.
- Strokes: a few strokes put in with Enter and then deleted no longer take back the word learned just before them; with a **分词** pattern half picked, a symbol or an emoji put in no longer makes a word of yours out of characters you never saw.
- Wubi Pinyin: a `z` in pinyin (`zai`, `zhong`, `xianzai`) is a letter, no longer the wildcard. 在 comes before the characters guessed from Wubi codes, picks move up, and a long press has **固定首位**, **往后排** and **屏蔽**.
- Glide typing: tapping another reading after moving the cursor no longer leaves part of the old pinyin behind; in the tables, one whose code commits itself is followed by its predictions and emoji; and with **拼** on a glide is looked up as pinyin, not as a table code.
- Readings beside candidates and on word cards: the 儿 of 小女儿, 试管婴儿, 幸运儿 and 弄潮儿 is read ér, not as the r of 儿化.
- Readings beside candidates and the tone filter: 多少年, 流量计, 供应商, 理发师, 正因为 and words like them have their right tones, so filtering by the right tone no longer drops them. This comes with the new text pack.
- Initials alone: on the 9, 14 and 18 keys z, c and s stand for zh, ch and sh too, so on the 18 keys `zg` gives 中国, `zd` 知道 and `sj` 时间 without a separator; not on the 14 keys' AS key.
- HarmonyOS: the pictures of other keyboards' skins are read on import, so unencrypted Sogou skins can be imported; encrypted ones cannot, and the app says why (the same on iPhone).
- Backups now carry dictionaries you turned off and quick input's switches. A dictionary turned off came back only from Android to Android, never on an iPhone or HarmonyOS; built-in quick input tables you had turned off, and the order your phrases were used in, were lost from a backup made on iPhone or HarmonyOS. After a restore the dictionary is there, still off, the tables that were off are off, and the order is kept. Versions up to 0.7.3 skip these in a new backup and say so.
- Long-press lists on many keys that came to more than 4 KB together (ten phrases on each of the 26 letters, say) were left out of a backup without a word, and restoring an iPhone's own backup put every key's long press back to the built-in one. Up to 16 KB is carried now, for the scrolling columns too; past that the edit is not saved and the app says to shorten some. A setting a backup had to leave out is named once it is made. On Android, HarmonyOS and iPhone.
- A copied link with a part that only looks like a wrapped address (the `igsh=…U=` of an Instagram share link, say) was replaced by a character or two, or by nothing, when tracking parameters are stripped. Now it is replaced only when what follows is an address. A Google AMP link becomes its page's address with `https://` in front. The same on Android and HarmonyOS (iPhone does not have the setting).
- HarmonyOS and iPhone: the menu of a held custom phrase or common word no longer offers **从自定义词组中删除** (delete from custom phrases) or **从常用词中删除** (delete from common words): it said the word was deleted, but it was not and came back at the next opening. Delete them in the app, under **词库与短语**; nothing changes on Android.
- HarmonyOS and iPhone: with the storage full, what was not saved is said not to be. Blocking or pinning a word on the keyboard says so instead of saying it is done, and the word stays in the list to try again; words learned that cannot be saved are told of on the keyboard, and in the HarmonyOS app a word added, deleted or blocked says it was not all saved. When part of what was learned cannot be read, the iPhone keyboard and the app's word pages now say so too, and point to **学习备份** (learning backups) to restore it.
- Android: in a terminal (Termux and the like) nine-key English with its default setting, **predictive**, typed nothing; it types letters by multi-tap there now, as in a URL field. With **multi-tap** on (or 1 tapped again for its next mark), each tap added a character (5 twice typed `jk`); it replaces the one before now.
- Android: handwriting not yet put in went into the next box when you tapped one; now nothing is written by itself: a line above the keyboard offers it, with **Insert here**. With no keyboard up, on the home screen or outside any box, it is kept for up to 5 minutes and offered when the keyboard next comes up in a box; speech that missed its box is treated the same. From or to a password, incognito or terminal box it is dropped.
- Android's clipboard: with the phone's clock set back, a new copy was not listed first and a full history deleted it at once; copying a password from the clipboard's editor added a copy that was not hidden. Both are fixed, and text some apps copy with no type is kept too.
- Android: an opening quote left open in one box made the first quote of the next box a closing one; each box now starts with an opening quote.
- Android: folding the phone or changing the keyboard's style while typing a table code turned **确定** back into Return; a swipe selection or edit menu interrupted by the system stopped glide typing; after deleting, cutting or clearing a whole box, predictions still followed the deleted text; and after a failed import the keyboard typed nothing until you changed apps. All fixed.
- Android settings: **Default** picked the first level of settings with a few levels, and stored the normal keyboard style, so a phone on its side no longer split the keys; turning the screen while exporting a theme left an empty file; and a theme that failed to draw was not always replaced by the default one. All fixed.
- A dictionary, skin or theme made to be harmful no longer hangs the import, fills the memory or crashes: one too large or too tangled is refused at once, with the reason, and an endless line in a dictionary brought back by a backup is skipped while its other words work. Ordinary files are nowhere near these limits.
- Importing a FlorisBoard or Trime skin whose font file is too large or not in the package says that the font was left out, not that text sizes were adjusted. Where both themes of a FlorisBoard extension have a dark background, the one that says it is not the night's becomes the light version instead of being dropped.
- iPhone: importing a skin that has key positions no longer tells you to tick a **一起导入** that is not there; it says the positions were left out.
- iPhone: a symbol, emoji, kaomoji, paste or a mark from the left column put in with pinyin half typed went in before the word (★你). As on Android, the first candidate now goes in first and the symbol after it (你★), with every input method; in email and URL fields it is the letters typed (baidu★). A digit on the number pad with something half typed picks a candidate, but in email and URL fields it is typed (zhang1), as are marks like `_` and `?`.
- iPhone: pulling down Control Center, or a system alert, with something half typed no longer drops it: the letters and candidates are there when you are back. Going to the home screen still clears them, and what is half typed in a password field is cleared too.
- iPhone: symbols picked in user name, one-time code and card number fields are no longer kept among the recent ones, nor once a field turns into a password while you type.
- iPhone: the number pad can be locked: hold **返回**, a small lock shows in its corner, and the pad stays for other ordinary fields and when the keyboard is put away and shown again. Unlocked, it stays from field to field while the keyboard is up, as on Android. The symbols opened from it go back to it.
- iPhone: commands added to the column left of the nine keys and the number pad (copy, paste, the ⋯ panel and so on) did not show; they are there as icons now and a tap runs them. Items with a colon such as `https://` are typed, and marks set to **不转中文标点** stay as they are.
- iPhone: the expanded candidates follow **候选字号** and **候选词注音**: the same size, the readings in the same place, each row as high as the candidates' line on the bar. They were always at 20 points with no readings.
- iPhone: characters blocked under a code in Wubi, strokes and the like are listed under **词库与短语 → 码表里按码屏蔽的**, where they can be given back.
- HarmonyOS, iPhone: with **快速输入** opened from English and half typed, a symbol, emoji or paste now puts its first entry in first; it was lost.
- iPhone: a pet being dragged when a call came in or the keyboard closed no longer stays frozen while you type.
- **清空学到的** and **全部清空** both delete automatic backups that cannot be read now; **全部清空** also deletes a restored backup that could not be read and was set aside, and a list of words voice always writes that cannot be read, and says so if it cannot. Every clear deletes an automatic backup cut short halfway. After the phone's clock ran days ahead and was put right, **清掉最近** clears what was typed since.
- The words of a message sent more than half an hour after it was written are not unlearned at the next key, nor is the word before a lone U put in and deleted on the nine-, 14- and 18-key and 乱序17 layouts.
- Android: in the box for adding an input method, a name stood closer to the description of the one above than to its own; each is a row of its own now, with space between. So are the lists for a new theme, a new layout, inserting a variable and imported words.
- HarmonyOS and iPhone: a theme's styles for one keyboard's keys (such as `k18/r1c1`) now also reach a layout of your own made from that keyboard, as on Android.
- HarmonyOS and iPhone: styles a theme gives only on one keyboard (`@keyboard=k18`) now apply on it, and on a layout of your own made from it, as on Android.
- HarmonyOS: the number pad can be locked as on Android: hold **返回** (a small lock appears) and it stays through other boxes and hiding, till you tap **返回** or hold it again. Opened with 123, it also stays for the next ordinary box, and symbols opened from it go back to it.
- HarmonyOS: the expanded candidates keep the small text beside each (the rest of a table's code, quick input's notes). With quick input shown as a list, holding an entry opens its menu (put in, copy, edit, delete), and entries past the 16th have their notes.
- HarmonyOS: text a box accepted but never put in (a web page's box after the screen turned, most often) is no longer lost without a word: the line above the keys says 「没写进去：…，点一下输入框」, and a tap on it writes the text again. So for candidates, handwriting, the clipboard and quick input; a box that is only slow does not get it twice.
- HarmonyOS: handwriting not yet put in was lost when you tapped another box or put the keyboard away. The next box offers it now (「刚才没上屏的：…」); it is written only when you tap **放到这里**, and kept for five minutes at most. Never offered in password, number, phone or date boxes. HarmonyOS does not tell a keyboard that a box is incognito, so there it is offered.
- HarmonyOS: a backup, theme, layout, word list or phrase list that could not be written whole (storage full, a cloud folder cut off) is said so, not called saved. With too little room it says so first and leaves the old file alone; one that fails while overwriting says the old file is gone.
- HarmonyOS: under **基础词库**, a dictionary that is damaged or was not converted said 「已开启 · N 个词」 all the same; its row now says so and what to do.
- HarmonyOS: candidates, toolbar buttons, symbols, emoji, the side columns, text editing, clipboard and quick input entries vibrate and click as keys do, by the same settings. Voice vibrates once as it says 「正在听…」, so with the space held you know when to speak, and as the finger enters or leaves the cancel zone.
- HarmonyOS: a switch in the settings is turned by a tap anywhere on its row, and a screen reader says which setting it is and whether it is on.
- HarmonyOS: **大小与样式** has Android's two animation switches at its end: **禁用动画** turns the keyboard's animations off, **键盘动效** only the theme's (keys fading and scaling, ripples, particles, the pet). What an Android backup brought was already followed, with nowhere to change it.
- HarmonyOS: after **复制** in the text editing panel, some boxes keep the text selected and the next key replaced it; the cursor now goes to its end.
- While an aux code is typed, the candidates past the first page (seven), on the bar and in the expanded list, show their codes too; only the first page's did.
- All of the first character's aux codes stand over that character; a word of two whose first has two (「今天」's `ra rv`) had one over each, as if the second were the next character's.
- Android: with a layout of your own made from 乱序17 or a zhuyin keyboard, **快速输入** stayed on it, short of the letters its keywords take; it now gives way to the 26 keys as the built-in ones do, and comes back after.
- **切输入法**, **选输入法** and **切键盘** (a key's swipe, or 🌐 on the toolbar) used on a number keyboard opened with 123 left the letters they switched to hidden under the numbers; the letters now show. A number box's own number keyboard, and one locked by holding **返回**, stay. On Android, HarmonyOS and iPhone.

---

## 0.7.3（2026-12-15）

### 主要变化

- **在常用的两个输入法之间切换**：隔一会儿（1.5 秒以上）再按地球键，回到上一个用的输入法，像电脑的 Alt+Tab；紧接着再按，从开始的那个起按列表顺序往下换、跳过刚回到的那个，每个输入法都按得到。学五笔、双拼时和拼音来回切不用再绕过英文。滑动的 **切输入法**、长按空格轮换、实体键盘的 Ctrl+Shift 也一样，**选输入法** 滑出来时手指先对着它会换到的那个。在 **输入法** 页最上面的 **在常用的两个之间切换** 关掉就和以前一样。安卓、鸿蒙、iPhone 都有（[设置 · 输入法](docs/settings.md#输入法)）。
- **鸿蒙版有语音输入了**：语音包（基础或增强，和安卓版同一个文件）在 App 首页导入、替换、删除，导入后在那一栏允许麦克风。点工具栏的麦克风说话，或按住空格说话、松开上屏、上滑取消；**设置 → 语音输入** 里有怎么开始说话、说话时暂停播放、句末句号和语音写法（单位写成符号、你定的「说法 → 写法」，可导入导出），语音写法跟着备份走，三个平台互相恢复。增强语音学到的这台手机的速度重开键盘后还记得。和安卓版不一样的地方见[鸿蒙版和 iPhone 版](docs/platforms.md)。
- **展开候选的底栏**：点 ⌄ 展开候选后，表格下面一排键筛候选：**全/单**（只列第一个音节的单字）、**调/笔**（四个声调或五个笔画换着用）、声调或笔画、**×**（清掉）。点声调按读音筛，第一下对第一个字、第二下对第二个字；单字照它这个音节的所有声调算，轻声字哪个调都留着；声调、笔画、单字可以一起用。不用开笔画筛选就能用；码表只有笔画，笔画输入法只有 **全/单** 和 **×**，英文没有底栏；联想时底栏是空的，筛得一个不剩时写「没有符合的候选」。原来在展开的候选上画笔画去掉了，候选区上下拖就是翻页（[拼音](docs/pinyin.md#笔画筛选)）。
- 打拼音时，字母键和九键数字键上的全选、复制、剪切、粘贴、撤销、重做、清除、移光标、编辑菜单和自己设的文字、短语这类滑动不再触发，**所有人都一样**，不管开没开笔画筛选：没开笔画筛选时这一划什么也不做（要粘贴、全选就先上屏再划）；开了笔画筛选时这一划当笔画。上屏、删空以后马上划就照常粘贴、全选。被挡下时不出提示。上滑打「？」这类长按首选、切换输入法、收键盘、打开面板照常，空格、退格的滑动也照常。开着笔画筛选时，打着拼音在 a、x、v 上往下画，也就不再误触全选、剪切、粘贴；刚点了第一个字母、拼音还没出来时马上画，也认作笔画。不想要的在 按键 → 长按和滑动 里关掉 **打字时不触发编辑类滑动**。三个平台都一样。
- **笔画筛选灵敏度** 改按按下的那个键的高度算：高 0.32 个键高、中 0.48 个键高、低 0.8 个键高（不短于 16dp、不长于 64dp），横屏、悬浮、九键都跟着变。竖屏默认键盘（键高约 50dp）上是 16 / 24 / 40dp：中档和原来固定的 24dp 一样，高档更短（原来 20dp）、短笔画更好画，低档更长（原来 28dp）、手指带出去一点的点按更不容易被当成笔画；键盘调高、九键这种高键要划得长一点，悬浮缩小、横屏这种矮键短一点。选的档位照旧，旧备份照样恢复。
- **语音灵敏度**：**设置 → 语音输入** 多了 **灵敏度**：标准（默认，和以前一样）、高（小声说话也能听到）、很高（很小声时用，适合安静的地方），两种语音包都管。下面一行 **试一试灵敏度**：对着手机说一句，三档里能听到的那几档后面写「听到了」，点一档就用它。安卓和鸿蒙都有，跟着备份走。
- **标点换成空格**：**设置 → 语音输入** 的新开关（默认关）：语音写出来的逗号、句号、问号这些都换成一个空格，句末不加标点；引号、括号、书名号和 3.5、10:30 这样数字里的点照旧，你在 **语音写法** 里定的写法也不动。开着时 **句末句号** 一行灰掉。安卓和鸿蒙都有。
- **辅助码**：打完拼音点候选栏的 **形**，再打一两个字母，候选里只留第一个字的辅助码对得上的（`zhen` 点 形 打 `jv`，「镇」第一），编码行写 `zhen ·jv`，候选上方标出每个字的码。在 **通用输入 → 拼音 → 辅助码** 里选 **自然码**（万象拼音的码表，CC BY 4.0）或 **导入的码表**（每行一个 `字=码`，鹤形等自己导入）；默认关。全拼、双拼的全键盘和 14 键、18 键有；安卓、鸿蒙、iPhone 都有，安卓、鸿蒙的实体键盘按 `` ` `` 也行（[拼音 · 辅助码](docs/pinyin.md#辅助码)）。
- **左滑和右滑**：字符键（字母、九键数字、14/18 键、注音、笔画键）除了上滑、下滑，还能设左滑、右滑，同样是长按首选、命令或一段文字，在 **按键字符和快捷键** 里每个键设。**按键** 里原来的四行（上滑、上滑图标位置、下滑、下滑图标位置）合成两行：**滑动方向** 勾上 / 下 / 左 / 右（默认上、下，左右默认关）；**滑动图标位置** 点开是一个放大的键，选一个方向再点位置，多了 **左侧**、**右侧**，别的方向占着的位置灰掉，写「上滑在这里」。横着滑多过竖着算左右滑。**在键上划** 选了滑行输入时左右滑不生效（横着一划就是滑行）；空格移光标、退格左滑删除照旧。开了笔画筛选时，设了左右滑命令或文字的键上横着起笔走这个命令，没设的照旧画「横」；**只从没有下滑命令的键起笔** 也把开着的左右滑命令算进去。左右的标记一直画在键左边、右边的中间，不挪到角上：文字放不下时先压窄，再画一个字加「…」，再只画一个字；图标只缩小；都不压着键上的字和别的标记。开着读屏时，键上设了命令或文字的每个滑动方向（上下左右）是这个键的读屏动作（「右滑：粘贴」）。所有键的滑动加起来太长、备份后恢复不了时，保存前提示，不保存。不升级设置，旧备份恢复后左右关着、上下照旧。三个平台都有。
- **展开的折叠屏、平板上九键旁边有了侧区**：屏幕短边 600 dp 以上、分体靠一边时，九键、14/18 键、笔画、注音九键的另一边默认放一块 **数字侧区**（数字、点、一列符号），点侧区的 7 和切到数字面板点 7 一样，两块中间的箭头把键盘和侧区一起换边。**外观 → 大小与样式 → 宽屏时窄键盘旁边** 还可以选 **两侧符号栏**（键盘居中、左右各一列标点，像微信输入法展开的样子）或 **空着**（和以前一样）。手机横拿、外屏、单手、悬浮不出侧区。主题包可以带 `layouts/wide-pad.xml`、`layouts/wide-columns.xml` 换掉这两块。（安卓、鸿蒙；iPad 不变）
- **折叠、展开、转屏时打到一半的拼音还在**：拼音和候选不再被清掉，接着打或选就行；应用为新尺寸重建页面、同一个框重新开始时也一样。按着的键、长按弹出（包括 emoji 肤色）、滑行这时取消（不上屏、不删字），候选的长按菜单、展开的候选关掉；内外屏密度不同的折叠屏也一样。编码行选 **输入框里** 时照旧。（安卓、鸿蒙）
- **笔画统一成大陆笔顺**：笔画输入、拼音里的笔画查字和笔画筛选用同一份笔顺，每个字只有一种，按大陆的写法（「必」丶乛丶丿丶，草字头三笔）；以前也能打的台湾写法不再出这个字，笔画筛选和笔画输入不会再一个留一个不留。能打的字没有少（共 27,863 个），还多了通用规范汉字表里手机上要两个编码单元的 196 个字（「𬌗」这样）。要导入新的文字包（v3）；旧的文字包（v2）照旧能用、不用重新下载，但笔画输入和筛选按它里面的全部写法，台湾写法也算，筛选比 0.7.2 宽一些。0.7.2 及以前的 App 不收 v3 文字包，会提示先更新 App。三个平台一样。
- **手写能写《通用规范汉字表》的全部 8,105 个字**：以前手写只认约 7,000 个字，缺了一千多个规范字，犇 玥 旻 珺 璟 赟 这些人名常用字写不出来；现在 8,105 个字都能写，和笔画输入、笔画筛选收的规范字一样。手写模型是新训练的，常用字的整句首选准确率 91.0%，比以前（91.4%）低不到半个百分点。新模型在新的文字包里，导入新文字包后才有。（安卓、鸿蒙；iOS 没有手写）

### 小改动

- **输入法** 页：添加输入法时每个下面一行写着它是什么（「字形码，86 版或 98 版」这样），页面上写明列表顺序就是地球键的顺序。
- 英文多了一个 **自动加空格** 开关（**输入法 → 英文**，默认开，和以前一样）：关掉后点候选上屏、打完词接标点都不再自动加空格，空格自己按。按空格上屏、连按两下空格打句号、滑行输入不变。三个平台都有，备份里也带着。
- 笔画筛选多了一个选项 **只从没有下滑命令的键起笔**（默认关，在 通用输入 → 在键上划 下面）：开了以后 a、c、x、v、z、y 这类下滑设了命令的键上不画笔画、只用它的命令，从别的键起笔。
- 九键、14/18 键、九键双拼的左列（14/18 键是音节条）在音节和声母后面列出这个键上的字母，大写（`A B C`）：逐个点就把键定成这个字母，`abd`、`ing`、`vb` 这样的字母串也打得出，全定完时候选第一个就是这串字母，空格上屏；退格还原，不学。
- 乱序17 也能用自己改的布局：网页布局编辑器多了「乱序17」这块底稿（挪键、改大小、加别的键，每个键发的字母不改），导入后 **用在…** 双拼，方案是乱序17 时双拼的 **键盘** 和 **⋯ → 键盘** 里能选它；换成别的方案时双拼用全键盘，选择留着等换回来；反过来，别的方案下选的导入布局在乱序17 下不列出，选「乱序17」也不会把它换掉，换回那个方案还是它。布局页的字母键盘段也列出 App 自带的乱序17。
- 自己的布局也能从注音全键盘、注音九键改了：网页布局编辑器多了这两块底稿，导入后在 外观 → 布局 的字母键盘段里，**用在…** 拼音，拼音的 **键盘** 选它时按注音打；布局页也列出 App 自带的这两块。注音九键的分组不能改，只能挪位置、改大小、加别的键。
- 主题：同一块 26 键能按输入法分开设，比如只给拼音的切换键换一张图，英文的不变。网页主题制作页的 **按键**、**字和图标** 多了一项 **输入法**（写成 `@im=pinyin qwerty/lang`），**画的图标** 旁的 **选一张图…** 给一个键单独换图；**环境** 的输入法多了五笔拼音、自然码、二笔、笔画。鸿蒙版、iPhone 版的键盘和安卓一样按码表名（`@im=wubi`）和各双拼方案（`@im=shuangpin`）选中主题样式。旧主题不用改（[主题格式 · 选择器](docs/theme-format.md#选择器)）。
- 新设置 **笔画筛选方式**（**通用输入**）：「首字笔顺」照旧；「逐字（每字一笔）」时第一笔对第一个字的第一笔、第二笔对第二个字的第一笔，适合打词。
- 笔画筛选在网址、邮箱框里打着拼音时也能在键上划（有的文件重命名框就是这种框），只有密码框里不能；滑行输入照旧在网址、邮箱、密码框里不起。三个平台一样。
- 码表（五笔、二笔、仓颉、自然码、五笔拼音）的「只有一个候选时直接上屏」拆成两项：**打满码只有一个字时直接上屏** 和 **再按接不上的键时顶第一个上屏**，默认都开。只关前一项就是"五码顶字"：四码唯一的字不马上上屏，打下一个编码的第一个键时才上屏。以前关掉了这一项的，升级后两项都是关，和原来一样。
- 笔画分词打词最多十二个字（以前四个）：五个字以上的词出词典里有的（「中华人民共和国」每个字一笔就出）。用户词库里手动加的词刚加好就能用笔画打出；笔画、五笔这些码表整个打出过的词，下次按笔画分词打时不管每个字打了几笔都排在前面（码表里打过的也算，排在拼音里学到的词前面）。
- **长按回车换行**：长按回车弹出两格，按住不动松手是换行，聊天框里回车是「发送」时也只换行、不发送（安卓上发的就是 Shift+回车，网页里回车发送的聊天框也只换行；回车是「发送」的文字框没说能写几行也当聊天框，比如开着「回车发送」的 QQ）；只能写一行的框里（如搜索框）和点回车一样；滑到旁边的表情图标松手照旧打开表情面板。鸿蒙版、iPhone 版也有（iPhone 系统只有一种回车，回车会发送的框里也会发送；鸿蒙上回车是「发送」的文字框（聊天框）里插入换行、不发送，打着拼音时先上屏首选，多行（MULTILINE）的框里回车是完成、前往时也插入换行，回车是搜索、完成、前往这类的别的框和邮箱、网址、数字框里和点回车一样（聊天框和一行的框鸿蒙报得一样，只看回车）；鸿蒙网页里回车是「发送」的框收不到插入的换行）。
- **连按两下空格打出标点**：通用输入 → 中文输入法里新增 **连按两下空格打出**，可选「。」「，」「、」「！」「？」，默认关。中文输入法里很快地连按两下空格，第一下打出的空格换成选的标点；第一下上屏了候选的，标点接在候选后面。切到英文标点时打半角的 `.` `,` `!` `?`；网址框、邮箱框和密码、数字、电话、日期框里不管；英文不变。鸿蒙版、iPhone 版也有。
- **工具栏的按键音、振动开关**：工具栏按钮里新增 **按键音**、**振动**（默认不放），和设置里的是同一个设置；图标照键现在响不响、振不振画（「跟随系统」看系统自己的开关），点一下总是反过来，提示当前状态。鸿蒙版、iPhone 版也有。
- **键上滑的文字整段画出**：上滑、下滑设成文字时，键上不再只画前两个字，整段画出来，地方不够先压窄，再画前两个字加「…」，再画一个字加「…」（和 0.7.2 一样），最后画图标；「显示为」写的别名勾了 **使用变量** 时也换成当前的值（如 `${fullhour}:${minute}` 画现在的时间）。鸿蒙版、iPhone 版一样。

- 剪贴板面板贴完不收起时（锁着，或关掉了「粘贴后回到键盘」），栏上多一个 ⏎（iOS、鸿蒙上写着「换行」），哪种输入框里都有，解锁后没有。点它和长按回车的「换行」一样：能写几行的框里换一行，连着贴的几条就各占一行，聊天框里也不会把贴的发出去；只有一行的框里和点回车一样。iPhone 系统只有一种回车，回车会发送的框里点它也会发送。

- 快速输入可以显示成列表：在 设置 → 词库与短语 → 快速输入 最下面打开「列表」，进快速输入时键盘的位置换成一条条的列表（和剪贴板面板一样，注释在上、内容在下），点一条上屏；要打关键词点栏左边的 ← 回到键盘。默认还是候选栏的样子。三个平台都有，跟着备份走。

- 工具栏能放 **向左移动光标**、**向右移动光标** 两个按钮（箭头加光标竖线的图）：点一下光标移一个字，按住一直移，和文本编辑面板的箭头一样，不用开面板。默认不放，在 设置 → 按键 → 工具栏按钮 里勾上。三个平台都有。
- 新设置 **符号候选**（**通用输入**，默认关）：前五个候选里有符号的名称时，候选里跟着给出这个符号：`sheshidu` 出「摄氏度」和 ℃、`budengyu` 出 ≠、`pingfang` 出 ²、`yuedengyu` 出 ≈；名称不用是第一个候选，`dayu` 第一个是「大雨」时，「大于」在前五个里也出 ＞。收了两百多个名称（运算、上下标、单位、货币、箭头、序号、希腊字母、常见记号），一个名称最多三个符号，几个名称都有时按候选的排位给、合起来最多三个，排法和表情候选一样（第三个起、在表情前面），不学进词库，长按能屏蔽。拼音、双拼、九键和码表都有，三个平台都有。
- **表情候选** 也不再只跟着第一个候选：前五个候选里有表情名字的词（读完全部拼音的）就给出它的表情，按排位合起来至多两个，`mao` 第一个不是「猫」时也出 🐈。三个平台都有。
- 鸿蒙版的按键振动换成短促的单击：先用华为键盘自己的触感效果（`haptic.virtual_keyboard`、`haptic.grade`），没有才退到通用效果和很短的振动，不再有一段发嗡的持续振动；**振动强度** 的轻、中、强分得更开，长按重一档，滑到位、在长按的键里移动选中是更轻的一下，宠物也一样。机器不支持的效果试一次就不再用。

### 修复

- 鸿蒙上 **分体** 真的分体了：横屏键盘样式是分体（展开的折叠屏、平板上没设过时就是，或恢复了带分体的安卓备份）时，以前鸿蒙按普通键盘画。展开的折叠屏、平板竖拿时，键盘样式和悬浮键盘的大小、位置现在和安卓一样读横屏那份：以前在这类屏上竖拿设过悬浮或单手的，升级后看到的是横屏那份的样式；现在和安卓一样全键盘字母分成两半，九键、数字键盘、符号、表情、剪贴板按 **分体时其他面板** 靠一边，旁边的箭头换边。**外观** 里多了 **分体时其他面板**、**宽屏时窄键盘旁边** 两项，备份带着它们（iOS 只带前一项）。鸿蒙的折叠屏折起、展开后，按键的滑动、长按判定也跟着换了的屏幕密度算（以前只在键盘第一次出现时读一次）。
- 横屏的 **悬浮键盘** 拖不到下面：手势导航时最低只到离底边约五分之一屏高的地方（导航栏那一条上面又叠了一条落点框的空位，共约 80 dp）。现在手势导航时落点框画在导航栏那一条里，键盘能拖到导航栏上沿，竖屏也一样（三键导航时框仍在导航栏上方，免得被导航栏的底色盖住）；鸿蒙同一条规则。
- **手动添加的词**、**固定** 的多字词，和在同一个前文后面改选过两次的多字词，以前打到它们的拼音时会放进每一个整句，同音的别的整句就没了：比如加了「油墨后」再打 `youmohou`，只剩「油墨后」，「幽默后」没了；打 `youmohoule` 也只剩带「油墨后」的整句。现在带这个词的整句最多 2 条排在最前，后面跟一部分同音的别的整句（总数最多比以前多 2 条）；本来排第一的整句就带这个词时，候选和没加这个词时一样。拼音切分和本来第一的整句不一样的不提前：读成 guo xi an 的词，打 `guoxian` 时排在后面，打 `guo'xi'an` 才排第一。
- 基础语音包的 **生僻字屏蔽** 0.7.1 起对语音不起作用（识别器字表里的字都带了词首记号，一个也没认出来），现在挡得住了。
- 上滑、下滑设成的一对符号（比如 `“”`、`（）`），长按列表里正好是一对的项，上屏后光标停在两个中间，和符号面板里点的一样：接着打右边的会跨过，紧接着退格一起删；上滑、下滑设成的单个左括号也会补上右边的。安卓上正好是一对的候选、自定义短语、快速输入的项上屏也一样。
- iOS 和鸿蒙上粘贴的括号照原样上屏：从剪贴板面板（鸿蒙还有候选栏上复制的提示）贴一对 `（）`，光标在两个后面；贴单个 `（` 不再补上 `）`。iOS 的「粘贴」命令和「恢复」也一样。安卓本来就是这样。
- 开着笔画筛选在九键上快打，手指在前一个键上朝下一个键带出去一段（比如打「好不好用」，2 上往 8 带了一下，出来「昊天宗」），也还是点按：又快又短的一笔（按下到抬手不到 0.2 秒、不到 0.75 个键高）抬手后约 0.15 秒内点了字母键，就算点按，两个键按顺序打出；接着又画了一笔，前一下照常是一笔，连着快画几笔不受影响。代价是这样又快又短的笔画筛选要晚约 0.15 秒出现。三个平台都一样。
- 带刘海或挖孔的手机横过来时，刘海那一边不再露出一条后面的应用：默认按键让开刘海，那一条用键盘背景填上；在 **外观 → 大小与样式** 打开新的 **横屏时铺到刘海下面**（仅安卓，默认关），按键就铺到刘海那一边的屏幕边上。
- 从别的输入法切回来（或输入法的进程被系统结束后），键盘一出来就是原来的样子（比如乱序17、九键、五笔），不再先闪一下 26 键、空格上写「（不可用）」。
- 九键左边一列、数字键盘的左列滑到一半停下时，自己对齐到整项，上下两头不再露半个；安卓上键盘高度变了也还从同一项开始。
- 乱序17 上打不出输入码里有 p、r、k（以及 WZ、CF、MS 键上的 z、c、s）的自定义短语：现在按键上写的声母打，`rq` 是 NR Q，`zd` 是 WZ D。
- 长按 **123** 进 Unicode 输入时，候选区是空的，打字才列出找到的字符；不再一打开就把剪贴板里最近复制的字逐个列出来（安卓上密码框、无痕框里也会列）。
- 九键框里什么都没有时点 **重输**，不再往框里打进一个看不见的字符（U+001B，有的手机上显示成方块）。实体键盘的 Esc 照旧交给应用；自定义布局里放的 Esc 键（`sym:Escape`）没在打字时也作为 Esc 键交给应用（Termux、vim 用得上），不再打出那个字符。
- Unicode 输入里汉字的名字写对了：「中日韩统一表意文字-4F60」，不再是「中日韩统一表意文字-%X」（谚文、西夏文的名字也一样）。三个平台都改了。
- 英文只把网址、邮箱、密码框（包括显示明文的密码框）当特殊的框：那里不提示单词、不改正、不自动大写。其他框一律照设置来：Chrome 的多行框、聊天软件里说了「不要提示」的框、终端、数字类的框里切到英文，以前直接上屏、不出单词提示，现在和普通框一样提示和改正；九键英文在这些框里也照常预测，不再总是连按。**句首自动大写** 也不再只在应用要求时才开：除了网址、邮箱、密码框，句子开头都大写。三个平台都改了（鸿蒙的数字、电话、日期框仍是纯输入框，按键直接上屏）。
- 拼音按分词（全键盘打字时 ⇧ 位置上的「分词」、14/18 键的分词键、九键的 1）后，编码行马上显示 `'`（以前要等后面打了字才出来，按下和退格删它时都看不出）；紧挨着再按一次分词、或前面没有拼音时按分词，什么都不做，不再多出一个看不见、要多退一次格的分词。
- 鸿蒙和 iOS 九键左边的音节栏不再超出它的灰色底：以前字画到了键与键之间的空隙里，上面一项露半截压到候选栏下沿、下面一项探进「符」键（iOS 上是列滑动途中），鸿蒙上打新的拼音时栏也停在上次滑到的地方；现在和安卓一样只在底色里画、每次换了音节都从第一个（如 426 的 hao）开始，数字键盘、宽屏侧区的滑动列也一样。
- 安卓上导入 **自定义短语**、**常用词**、**语音写法** 和辅助码码表时，有的手机（比如三星）的文件选择器只让选 `.txt` 文件，别的名字的是灰的，要改名成 `.txt` 才导得进；现在什么文件都能选，看内容不看名字，选了照片这类不是文本的提示「没有导入：这不是文本文件」（辅助码码表提示「没有导入：不是 UTF-8 文本文件」）。在「我的文件」这类文件管理器里点 `.youmopack`、`.youmobackup`，也能选用幽默输入法打开了：资源包问一句后在 **资源包** 页导入，备份打开 **备份与恢复** 页照常先确认；文件管理器给的地址里没有文件名、不认识文件类型时也认得出；用幽默输入法打开别的不能导入的文件，提示「不是能导入的文件」（[#18](https://github.com/Sraw/youmo-ime/issues/18)）。
- 注音键盘的声调键（ˉ ˊ ˇ ˋ ˙）和笔画键盘的 乛、丶 在键上上下居中了，以前偏在键的上半部。
- 在数字键盘或符号面板上进 **快速输入**（工具栏的按钮、设成快速输入的滑动、数字键盘长按「符」）时，键盘停在原处，打不了关键词；现在换到当前输入法的字母键盘（九键就是九键），退出快速输入后留在字母键盘，显示成列表时点 ← 也回到字母键盘。快速输入里自己点 **123** 照样打数字进关键词。安卓、鸿蒙（iPhone 本来就是这样）。
- 开着 **候选词注音**（拼音）时，一个词上方的拼音连成一行：音节之间空得一样宽，每个音节尽量在它那个字的正上方，字不再被拉开（以前「候选池」的 hòu、xuǎn 挤在一起，「后宣称」的 宣 和 称 之间空出一截）；拼音比字宽时整个候选两边一样加宽。常读错的词、拆字的读音提示也这样排。三个平台都改了。
- 候选栏 ⌄ 左边的辅助码 **形** 画成一块和 分词、⌫ 同色的圆角小方块，字小一点，不再像又一个候选；打辅码时这块换成主题色。三个平台都改了。

### Main changes

- **Switching between the two input methods in use**: 🌐 pressed after a pause (1.5 s or more) goes back to the input method used before, as Alt+Tab does; pressed again soon it goes on down the list from where it began, past the one it went back to, so every one is still reached. Learning Wubi or 双拼 beside pinyin no longer means going round English. A swipe's 切输入法, the space's long press set to go round, and a hardware keyboard's Ctrl+Shift do the same, and 选输入法 opens with the finger on where it would go. **在常用的两个之间切换** at the top of the **输入法** page turns it off. On Android, HarmonyOS and the iPhone ([设置 · 输入法](docs/settings.md#输入法)).
- **Voice input on HarmonyOS**: the voice pack (basic or enhanced, the same file as Android's) is imported, replaced and deleted on the app's home page, where the microphone is then allowed. Tap the bar's microphone to talk, or hold the space, let go to type and slide up to cancel; **设置 → 语音输入** has how a talk starts, pausing playback, the closing full stop and the voice writing (units as symbols and your own rules, imported and exported), which backups carry between the three platforms. What the enhanced voice learns of the phone's speed is kept across restarts. Where it differs from Android: [鸿蒙版和 iPhone 版](docs/platforms.md).
- **A filter bar under the expanded candidates**: 全/单 (single characters of the first syllable only), 调/笔 (tones or strokes), the four tones or five strokes, and × to clear. A tone filters by reading, the first tap the first character, the second the second; a single character by every tone of its syllable, a neutral one by any; tones, strokes and singles combine. Works without 笔画筛选; tables and 笔画 have strokes only, English no bar. Drawing strokes on the expanded page is gone: dragging it scrolls.
- While pinyin is typed, the letter keys' and the nine keys' digits' swipes that select all, copy, cut, paste, undo, redo, clear, move the cursor, open the edit menu, or type your own text or phrase no longer run, **for everyone**, stroke filter or not: without the stroke filter that swipe does nothing (pick first to paste or select all); with it, the swipe is a stroke. Right after a pick or after deleting it all, a swipe pastes or selects all at once. A swipe held back shows no notice. The long press's first by a swipe up (？ and the like), switching input methods, hiding the keyboard and opening panels work as before, and so do the space's and ⌫'s swipes. With the stroke filter on, a stroke drawn on a, x or v while typing pinyin so no longer selects all, cuts or pastes; a stroke drawn right after the first letter, before its pinyin shows, is read as a stroke. Keys → Long press and swipes → **No editing swipes while typing** turns it off. The same on all three platforms.
- **Stroke filter sensitivity** goes by the height of the key pressed: high 0.32 of a key's height, medium 0.48, low 0.8 (never under 16 dp nor over 64 dp), so it follows landscape, the floating keyboard and the nine keys. On the default portrait keyboard (keys about 50 dp tall) that is 16 / 24 / 40 dp: medium as the old fixed 24 dp, high shorter than the old 20 dp so short strokes come easier, low longer than the old 28 dp so a tap that slides is less often a stroke; a taller keyboard or the nine keys want a little longer, a shrunk floating keyboard or landscape a little shorter. The level chosen stays and old backups restore as they are.
- **Voice sensitivity**: **Settings → 语音输入** has **灵敏度**: standard (the default, as before), high (soft speech heard too) and higher (very soft speech, for a quiet room), for both voice packs. **试一试灵敏度** under it listens while open: say something and each level that heard you says so; tap a level to use it. On Android and HarmonyOS, and in backups.
- **Punctuation as spaces**: a new switch on **Settings → 语音输入** (off by default): the commas, full stops, question marks and the like that voice writes each become one space, with nothing at the end; quotes, brackets, 《》 and the points in numbers such as 3.5 and 10:30 stay, and so does what your **语音写法** writes. With it on, **句末句号** is greyed. On Android and HarmonyOS.
- **Aux codes**: after the pinyin, tap **形** on the candidate bar and type a letter or two: only the candidates whose first character's aux code matches stay (`zhen`, 形, `jv` puts 「镇」 first); the code line reads `zhen ·jv` and each character's code is marked above it. Choose **自然码** (Wanxiang pinyin's table, CC BY 4.0) or **导入的码表** (one `字=码` a line, for 鹤形 and the like) in **Shared input → Pinyin → 辅助码**; off by default. On the full keys and the 14 and 18 keys of full pinyin and Shuangpin; on Android, HarmonyOS and iPhone, and `` ` `` on a hardware keyboard on Android and HarmonyOS ([拼音 · 辅助码](docs/pinyin.md#辅助码)).
- **Left and right swipes**: a character key (letters, the nine keys' digits, the 14 and 18 keys, zhuyin, the stroke keys) can now be swiped left and right as well as up and down, each set to the long press's first, a command or a text on **Key characters and shortcuts**. Under **Keys**, the four rows (swipe up, its icon's place, swipe down, its icon's place) are two: **Swipe directions** ticks up / down / left / right (up and down by default, left and right off), and **Swipe icon places** opens a big key: pick a direction, then a place, now with **left side** and **right side**; a place another direction holds is greyed and named. A swipe more across than up or down is a left or right one. With glide typing picked under **Drawing on keys**, left and right swipes are off (a sideways stroke glides); the space's cursor and backspace's swipe left are as before. Under the stroke filter, a key with a left or right command or text swiped across runs it, other keys still draw 横; **Strokes only from keys without a swipe-down command** counts left and right commands that are on. A left or right mark always stays at the middle of its side, never moved to a corner: a text with no room there is squeezed, then drawn as one character and "…", then as the character alone; an icon only shrinks; neither covers the key's label or other marks. With a screen reader on, each direction of a key set to a command or a text (up, down, left, right) is an action on that key ("Swipe right: Paste"). Swipes on all keys together too long to restore from a backup are refused on save, with a note. Nothing to migrate: an older backup restored leaves left and right off and up and down as they were. On all three platforms.
- **A side area beside the nine keys on unfolded foldables and tablets**: with a short side of 600 dp or more and the split docked to a side, the nine keys, 14/18 keys, strokes and zhuyin nine keys get a **number pad** on the other side by default (digits, a dot, a column of marks; its 7 types as the number panel's 7), with the swap arrow between them. **Look → Size and style → Beside a narrow keyboard on a wide screen** also offers **symbol columns** (the keyboard centred, a column of marks each side, as WeChat's keyboard unfolded) or **nothing** (as before). Phones turned, outer screens, one-handed and floating have none. Theme packs may replace them with `layouts/wide-pad.xml`, `layouts/wide-columns.xml`. (Android and HarmonyOS; iPad unchanged)
- **Half-typed pinyin stays through a fold, an unfold or a turn**: the code and the candidates are no longer cleared, so typing or picking goes on; also where the app remakes its screen for the new size and starts the same field again. A key held, a long-press popup (an emoji's skin tones too) or a glide is cancelled then (nothing typed, nothing deleted), and a candidate's menu or the expanded candidates close; on a foldable whose two screens differ in density too. With the code row **in the field** it is as before. (Android and HarmonyOS)
- **One stroke order, the mainland's**: stroke input, pinyin's stroke lookup and the stroke filter share one order per character, written the mainland's way (必 as 丶乛丶丿丶, 艹 in three strokes); a Taiwan order that also typed a character before no longer does, and the filter and stroke input no longer disagree. No character typed before is lost (27,863 in all), and the 196 of the 通用规范汉字表 outside the BMP (such as 𬌗) are added. It comes with the new text pack (v3); the older one (v2) still works without a new download, but stroke input and the filter then take every order it has, Taiwan's too, so the filter keeps a little more than 0.7.2's. Apps up to 0.7.2 refuse the v3 text pack and ask to be updated first. The same on all three platforms.
- **Handwriting reads all 8,105 characters of the 通用规范汉字表**: it knew about 7,000 before and missed over a thousand standard characters, names' characters such as 犇 玥 旻 珺 璟 赟 among them; now every one of the 8,105 can be written, as stroke input and the stroke filter have them. The recognizers are trained anew; on common characters a sentence's first choice is right 91.0% of the time, under half a point below before (91.4%). They are in the new text pack, there once it is imported. (Android and HarmonyOS; iOS has no handwriting)

### Smaller changes

- The **输入法** page: adding an input method shows a line under each saying what it is, and the page says its order is 🌐's.
- English has an **Auto-space** switch (**Input Methods → English**, on by default, as before): off, a word picked from the bar or typed right before punctuation takes no space after it; type spaces yourself. The space key, the double-space full stop and glide typing are unchanged. On all three platforms, and kept in backups.
- The stroke filter has a new option, **Strokes only from keys without a swipe-down command** (off; under Shared input → Drawing on the keys): on, keys with a swipe-down command (a, c, x, v, z, y and the like) draw no strokes and keep their command; strokes start on the other keys.
- The nine keys', the 14/18 keys' and Shuangpin nine keys' syllable column (bar) lists the key's own letters last, in capitals (`A B C`): tapped one by one, a key becomes that letter, so `abd`, `ing` or `vb` can be typed; once all are letters the string is the first candidate and Space commits it. Backspace gives the key back; nothing is learned.
- Luan 17 can be typed on a layout of your own: the web layout maker has Luan 17 as a base (keys can move, resize and be added; what each key sends stays), and once imported **Use for…** Shuangpin lists it under Shuangpin's **Keyboard** and **⋯ → Keyboard** while the scheme is Luan 17; under another scheme Shuangpin is on the full keyboard and the choice waits for Luan 17; the other way round, a layout chosen under another scheme is not listed under Luan 17, and picking 乱序17 there leaves it for that scheme. The Layouts page lists the app's Luan 17 among the letter keyboards.
- Your own layouts can start from the zhuyin keyboards too: the web layout maker has the full zhuyin and the zhuyin nine keys as bases; once imported they are listed under the letter keyboards in Appearance → Layouts, and **Use for…** pinyin types zhuyin on them. The Layouts page lists the app's two as well. The zhuyin nine keys' groups stay as they are: keys can move, resize and be added.
- Themes: the same 26 keys can look different per input method, say a picture on pinyin's switch key and English's as it was. The web theme maker's **按键** and **字和图标** have an **输入法** choice (written `@im=pinyin qwerty/lang`), and **选一张图…** beside **画的图标** gives one key a picture of its own; **环境** offers 五笔拼音, 自然码, 二笔 and 笔画 too. The HarmonyOS and iPhone keyboards pick theme styles by a table's name (`@im=wubi`) and by every 双拼 scheme (`@im=shuangpin`), as Android does. Old themes need no change ([主题格式 · 选择器](docs/theme-format.md#选择器)).
- New setting **笔画筛选方式** (stroke filter mode): the first character's stroke order as before, or one stroke per character.
- The stroke filter draws on the keys in URL and email fields too while pinyin is typed (some file-rename boxes are such fields); only password fields have none. Glide typing stays off in URL, email and password fields. The same on all three platforms.
- Tables (Wubi, Erbi, Cangjie, Ziranma, Wubi-pinyin): 「只有一个候选时直接上屏」 is now two switches, **打满码只有一个字时直接上屏** and **再按接不上的键时顶第一个上屏**, both on by default. With the first off alone it is 五码顶字: a lone full code waits and the next code's first key commits it. Whoever had turned the old switch off has both off after the update, as before.
- 笔画's split typing takes words of up to twelve characters (four before): those of five or more come from the dictionary (中华人民共和国 with a stroke each). Words added by hand in the user dictionary are typed at once; words put in whole in 笔画 or a table (Wubi and the like) come first the next time, however many strokes each character has (a table's count too, ahead of words learned in pinyin).
- **Long-press Return breaks the line**: holding Return offers two cells; let go without moving for a line break, which in a chat whose Return is Send only breaks the line and sends nothing (on Android it is Shift+Enter, so a web chat whose Return sends breaks the line too; a text field whose Return is Send counts as a chat even when it does not say it takes lines, as QQ's with 回车发送 on); in a field of one line (a search box) it is Return. Slide onto the emoji cell for the emoji panel as before. On HarmonyOS and the iPhone too (the iPhone has one Return, so where it sends this sends too; on HarmonyOS a text field whose Return is Send (a chat) gets a line break and never sends, what is typed committed first, while one whose Return searches, is done or goes, and an email, address or number field, take Return, as HarmonyOS tells a keyboard only the Return, not whether a field holds lines; a HarmonyOS web page's field whose Return is Send drops the inserted line break).
- **A quick double space types a mark**: Shared typing → Chinese input methods gains **Double-tap space types** (「。」「，」「、」「！」「？」, off by default). Two quick taps of the space in a Chinese input method put the mark in place of the first's space, or after the candidate the first committed. With English punctuation on it is the half-width `.` `,` `!` `?`; URL, email, password, number, phone and date fields are left alone; English is unchanged. On HarmonyOS and the iPhone too.
- **Key sound and vibration on the toolbar**: two new toolbar buttons, **Key sound** and **Vibration** (not shown by default), the same settings as on the settings page. The icon shows whether the keys sound or buzz now (Follow system by the system's own switch), a tap always turns that over and says which. On HarmonyOS and the iPhone too.
- **A swipe's text drawn whole**: a key's swipe set to a text shows all of it, squeezed where the key is short of room, then its first two characters and 「…」, then one and 「…」 as in 0.7.2, then the icon; a **Display as** label with **Use variables** ticked is filled in too (`${fullhour}:${minute}` shows the time now). The same on HarmonyOS and the iPhone.

- The clipboard panel, staying open after a paste (locked, or with "Back to the keyboard after pasting" off), has a ⏎ in its bar (换行 on iOS and HarmonyOS) in every field, none once unlocked. A tap does what long-press Return's 换行 does there: a new line in a field of lines, so pastes in a row go on lines of their own, never sending a chat; Return in a field of one line. The iPhone has one Return, so where Return sends this sends too.

- Quick input can show as a list: turn on 列表 at the bottom of Settings → Dictionaries and phrases → Quick input, and entering it puts the phrases one to a row in place of the keys (as the clipboard panel lists its entries, the note above the text); a tap commits one, ← on the bar gives the keys back for a keyword. The bar stays the default. On all three platforms, kept in backups.

- Two toolbar buttons, cursor left and cursor right (an arrow by a text caret): a tap moves the cursor one character, held it goes on, as the editing panel's arrows, with no panel to open. Not on the bar by default; tick them in Settings → Keys → Toolbar buttons. On all three platforms.
- A new setting, **Symbols among the candidates** (**Shared typing**, off by default): a symbol's name among the first five candidates offers the symbol, `sheshidu` (摄氏度) ℃, `budengyu` (不等于) ≠, `pingfang` (平方) ², `yuedengyu` (约等于) ≈; the name need not be first, so `dayu` offers ＞ with 大雨 first and 大于 among the five. Some two hundred names (operators, super- and subscripts, units, currencies, arrows, numbered marks, Greek letters, common signs), at most three symbols each and three in all when several names have some, by the candidates' order, placed as emoji are (from the third candidate, before the emoji), never learned, blockable by a long press. In pinyin, shuangpin, the nine keys and the tables, on all three platforms.
- **Emoji among the candidates** no longer follow the first candidate alone: a word among the first five that reads the whole input and names an emoji brings it, at most two in all by the candidates' order, so `mao` offers 🐈 when 猫 is not first. On all three platforms.
- On HarmonyOS a key buzzes with a short click: Huawei's keyboard effects first (`haptic.virtual_keyboard`, `haptic.grade`), the general effects and a very short buzz only where those are missing, never a humming continuous buzz; **Vibration strength**'s light, medium and strong are further apart, a long press one step stronger, a slide reaching its place or the selection moving in a long press's keys a lighter one, the pet's too. An effect the phone refuses is not tried again.

### Fixes

- On HarmonyOS **split** splits: with the landscape style split (the default on an unfolded foldable or a tablet, or restored from an Android backup), HarmonyOS drew a normal keyboard. Held upright, an unfolded foldable or a tablet now reads the landscape style and the floating keyboard's landscape size and place, as Android does: one who set floating or one-handed there upright before sees the landscape style after the update; now, as on Android, the letters split in halves and the nine keys, number pad, symbols, emoji and clipboard dock to the side **分体时其他面板** says, the arrow beside them swapping sides. **Look** has **分体时其他面板** and **宽屏时窄键盘旁边**, carried by backups (to iOS, the first alone). After a fold or an unfold, a HarmonyOS key's swipes and long presses go by the new screen's density (before, the density read when the keyboard first showed).
- In landscape the **floating keyboard** could not be dragged low: under gesture navigation it stopped about a fifth of the screen's height above the bottom (the docking zone's band was stacked on the navigation bar's, some 80 dp in all). Under gesture navigation the zone's mark now goes over the navigation bar's band, so the keyboard goes down to the bar, upright too (above a three-button bar the mark stays above it, where the bar's scrim cannot hide it); HarmonyOS by the same rule.
- A word added by hand, a pinned word of two or more characters, or one of two or more characters picked twice after the same word before used to be put into every sentence its pinyin was typed in, and the other sentences of the same pinyin were gone: with 油墨后 added, `youmohou` showed only 油墨后 (幽默后 gone), and `youmohoule` only sentences with 油墨后. Now at most 2 sentences with the word come first, followed by some of the other sentences of the same pinyin (at most 2 more sentences than before in all); where the usual first sentence already has the word, the candidates are the same as without it. A sentence whose pinyin splits otherwise than the usual first one's does not go first: a word read guo xi an stays behind on `guoxian` and leads on `guo'xi'an`.
- Since 0.7.1 **生僻字屏蔽** held nothing back from the basic voice pack (its recognizer's characters all carry a word-start mark and none was read); it does again.
- A pair of marks set as a key's swipe (`“”`, `（）`), or an item of a long-press list that is a whole pair, goes in with the cursor between, as the symbol panel's does: the closing one typed next is stepped over, Backspace right after takes both; a swipe set to one opening bracket now adds its closer too. On Android a candidate, a custom phrase or a quick-input item that is exactly a pair goes in so too.
- On iOS and HarmonyOS a pasted bracket goes in as it is: a pair `（）` pasted from the clipboard panel (on HarmonyOS also from the copy's hint on the candidate bar) leaves the cursor after both, a lone `（` no longer gets a `）`. iOS's Paste command and Restore likewise. Android already did so.
- With the stroke filter on, typing fast on the nine keys while the finger slides from one key toward the next before it lifts (2 toward 8 in 好不好用, which came out as 昊天宗) is still a tap: a quick short stroke (under 0.2 s from down to lift, under 0.75 of a key's height) followed within about 0.15 s by a tap on a letter counts as a tap, both keys typed in order; followed by another stroke it stays a stroke, so strokes drawn quickly one after another are not affected. The cost: such a quick short stroke filters about 0.15 s later. The same on all three platforms.
- On a phone with a notch or a hole in the screen turned sideways, no strip of the app shows beside the notch any more: by
  default the keys keep clear of it and the keyboard's background fills the strip; turn on the new **Keys under the cutout
  in landscape** (Appearance → Size and style, Android only, off by default) and the keys reach the screen's edge there.
- Coming back from another keyboard (or after the system ended the app's process), the keyboard shows its own layout (乱序17, the nine keys, 五笔) from the first frame, not 26 keys with 「（不可用）」 on the space bar for a moment.
- The nine keys' left column and the number pad's come to rest on a whole item after a scroll, no half item at either end; on Android a new keyboard height keeps the same item at the top.
- 乱序17 could not type a custom phrase whose key has p, r or k (or z, c, s on WZ, CF, MS): a key now types the initials written on it, `rq` is NR Q, `zd` is WZ D.
- A long press on **123** opens Unicode input with nothing listed, characters found as you type; it no longer lists the characters last copied to the clipboard (on Android, in password and incognito fields too).
- 重输 on the nine keys with an empty field no longer types an invisible character (U+001B, a box on some phones). A hardware Esc still goes to the app, and so does an Esc key (`sym:Escape`) in a layout of your own when nothing is typed (for Termux or vim), as the key rather than the character.
- Unicode input names a Han character as 「中日韩统一表意文字-4F60」, not 「中日韩统一表意文字-%X」 (Hangul and Tangut names likewise). On all three platforms.
- English treats only URL, email and password fields (shown passwords included) as special: no word hints, no correction, no capitals there. Every other field goes by your settings: Chrome's multi-line boxes, chat boxes that ask for no suggestions, terminals and number fields switched to English used to type letters as they are, with no hints, and now suggest and correct like any field; the nine keys' English predicts there too instead of always multi-tapping. **Capitalize sentences** no longer waits for the app to ask: every sentence start gets a capital except in URL, email and password fields. On all three platforms (HarmonyOS's number, phone and date fields stay plain: keys go in as they are).
- In pinyin a syllable separator (the 分词 in ⇧'s place while typing, the 14- and 18-key separator, the nine keys' 1) shows as `'` at once (before, only once more was typed: neither the press nor the backspace deleting it showed); another one right beside it, or one with no pinyin before it, does nothing, no longer an unseen separator costing one more backspace.
- HarmonyOS and iOS: the nine keys' syllable column no longer draws outside its grey face: its items spilled into the gaps between keys (half of the top one under the candidate bar, the bottom one into the 符 key; on iOS while it scrolled) and, on HarmonyOS, new syllables kept the place it was scrolled to; now, as on Android, they stay in the face and every new list starts at its first syllable (hao for 426); the number pad's and the wide side's scrolling columns too.
- On Android the imports of **自定义短语**, **常用词**, **语音写法** and an aux-code table let some phones' pickers (Samsung's) offer only `.txt` files, others greyed out till renamed to `.txt`; any file can now be picked, read by its content, not its name, and one that is no text (a photo) is refused with 「没有导入：这不是文本文件」 (the aux-code table's import says 「没有导入：不是 UTF-8 文本文件」). A `.youmopack` or `.youmobackup` tapped in a file manager (Samsung's My Files and the like) can now be opened with the app: a pack is asked about, then imported on the **资源包** page; a backup opens the **备份与恢复** page with its usual question; told apart by content, also where the file manager's address has no file name or a type it does not know; any other file opened with the app is answered 「不是能导入的文件」 (not a file that can be imported) ([#18](https://github.com/Sraw/youmo-ime/issues/18)).
- The zhuyin keyboards' tone keys (ˉ ˊ ˇ ˋ ˙) and the stroke keyboard's 乛 and 丶 are centred top to bottom on their keys; they sat in the upper half.
- **Quick input** (快速输入) opened on the number keyboard or the symbols panel (the toolbar's button, a swipe set to it, the number keyboard's long-press 符) left the keyboard there, where no keyword could be typed; it now shows the current input method's letters (the nine keys for 九键), which stay once quick input ends, and shown as a list its ← goes back to them too. **123** tapped within quick input still types digits into the keyword. Android and HarmonyOS (iPhone already did this).
- With **候选词注音** in pinyin a word's readings run as one line: the same gap between syllables, each as near the middle of its character as that allows, and the characters never pulled apart (候选池's hòu and xuǎn touched, 后宣称 had a gap between 宣 and 称); readings wider than the word widen it evenly on both sides. The hint readings of misread words and of 拆字 are laid out the same. On all three platforms.
- The aux-code **形** left of ⌄ on the candidate bar is a small rounded block in the colours of 分词 and ⌫, its glyph a little smaller, so it no longer looks like one more candidate; while a code is typed the block is the theme's accent. On all three platforms.

---

## 0.7.2（2026-12-12）

### 主要变化

- **鸿蒙版**（华为应用市场邀请测试，HarmonyOS 6.0 以上）：和安卓版同一套输入引擎，同样打几个键出同样的候选、同样地学词。全拼、双拼（各方案和乱序17）、全键盘、九键、14 键、18 键、注音、五笔等码表、笔画、英文（含滑行输入）、手写（默认关）都有；剪贴板（允许读取剪贴板后自动记录，栏上提示刚复制的内容，点一下上屏）、快速输入、表情和符号、Unicode 输入；主题（含按键音、宠物、按键特效）、键盘大小与样式、单手和悬浮键盘、实体键盘；用户词库、导入词库（含并入基础词库）、自定义短语、常用词、学习备份、备份与恢复。文字包和安卓版是同一个文件，在 App 里导入。没有语音输入。和安卓版不一样的地方见[鸿蒙版和 iPhone 版](docs/platforms.md)。
- **iPhone 版**（iOS 15 以上，还没上架 App Store）：同一套引擎和同样的输入法、键盘、主题（不显示背景图）、剪贴板和快速输入、词库与备份；键盘要「允许完全访问」才能打字（文字包和学到的词放在 App 和键盘共用的文件夹里）。没有语音输入和手写，也没有悬浮键盘、滑选、撤销重做，都是系统给键盘扩展的接口所限（[鸿蒙版和 iPhone 版](docs/platforms.md)）。
- **输入引擎换成 Rust**：安卓版的拼音和各输入法的引擎、Fcitx5 框架那一层、按键和手势的判断、候选栏和各面板的规则，都换成三个平台共用的同一份 Rust 代码。打出的候选、学到的东西和原来的引擎逐个对过，一样；不用重新导入资源包，学到的词照旧。引擎出错时只丢那一下按键，接着能打（**⋮ → 开发者** 里有出错次数）；引擎没能加载时键盘上方提示「输入引擎加载失败」，这时只能打字母，重新安装应用就好（见[常见问题](docs/faq.md#遇到问题)）。
- **新的备份文件 `.youmobackup`**：**备份全部** 现在存成 `youmo_<时间>.youmobackup`，安卓、鸿蒙、iPhone 做的都能互相恢复（各自恢复自己有的那些）。剪贴板只带收藏（标了敏感的不带），不再带最近记录。**从备份恢复** 先选文件，确认框里列出会换掉、会合并、会跳过的，再决定；以前的 `.zip` 备份照样能恢复。恢复后 7 天内可以 **撤销上次恢复**，换回恢复前的样子。**0.7.2 做的备份，0.7.1 及更早的版本恢复不了**：要装回旧版，用升级前做的 `.zip` 备份，或用户词库里导出的学习备份。
- 网页的主题制作页和布局制作页也用这份引擎（WebAssembly），检查和转换的结果和 App 一样。要较新的浏览器：Chrome、Edge 97，Firefox 113，Safari 16.4 或更新，更旧的会显示一行提示。

### 小改动

- 还没导入文字包时，用户词库等词库页提示「先导入文字包，词库才打得开：设置 → 资源包」，不再打开空页面；**备份全部** 照样能存学到的词。
- **备份全部** 时有恢复时会跳过的东西（比如超过 16 MB 的自定义短语），备份完点名说；没能核对写完整时也会说。

### 修复

- 长按候选删除你的词、或对词库自带的词 **忘掉学到的** 以后，这个词还会因为以前一个字一个字点出来的习惯排回第一：现在拼出它的那几段的选字习惯一起忘掉（每个字自己的习惯不动）。

### Main changes

- **A HarmonyOS version** (an AppGallery invitation test, HarmonyOS 6.0 and later): the same input engine as on Android, so the same keys give the same candidates and the same learning. Full pinyin, 双拼 (every scheme and 乱序17), the full, nine, 14 and 18 keys, zhuyin, Wubi and the other tables, strokes, English (with glide typing) and handwriting (off by default); the clipboard (recorded once reading it is allowed, with the last copy offered on the bar), quick input, emoji and symbols, Unicode input; themes (with key sounds, pets and key effects), keyboard size and style, one-handed and floating keyboards, hardware keyboards; the user dictionary, imported dictionaries (into the base dictionary too), custom phrases, common words, learning backups and full backups. The text pack is the same file as Android's, imported in the app. No voice input. Where it differs from Android: [鸿蒙版和 iPhone 版](docs/platforms.md).
- **An iPhone version** (iOS 15 and later, not yet on the App Store): the same engine with the same input methods, keyboards, themes (without background pictures), clipboard and quick input, dictionaries and backups; the keyboard needs Full Access to type (the text pack and what it learns live in a folder the app and the keyboard share). No voice input or handwriting, and no floating keyboard, swipe selection or undo and redo, all limits of what iOS gives a keyboard extension ([鸿蒙版和 iPhone 版](docs/platforms.md)).
- **The input engine is now Rust**: on Android the engine of pinyin and the other input methods, the Fcitx5 framework's layer, the decisions on keys and gestures and the rules of the candidate bar and panels are one body of Rust code shared by all three platforms. Candidates and learning were checked one by one against the old engine and are the same; no pack needs importing again, and learned words stay. An engine error drops only that key and typing goes on (the count is in **⋮ → 开发者**); an engine that does not load says 「输入引擎加载失败」 above the keyboard and types letters alone until the app is reinstalled ([常见问题](docs/faq.md#遇到问题)).
- **A new backup file, `.youmobackup`**: **备份全部** now saves `youmo_<time>.youmobackup`, and one made on Android, HarmonyOS or an iPhone restores on the others (each restoring what it has). The clipboard brings its favourites only (not those marked sensitive), no longer the recent entries. **从备份恢复** asks for the file first and shows what will be replaced, merged and skipped before you decide; older `.zip` backups still restore. For 7 days after a restore, **撤销上次恢复** puts things back as they were. **Backups made by 0.7.2 do not restore on 0.7.1 or earlier**: to go back, use a `.zip` made before upgrading, or a learning backup exported from the user dictionary.
- The web theme and layout makers run the same engine (as WebAssembly), so their checks and conversions match the app's. They need a recent browser: Chrome or Edge 97, Firefox 113, Safari 16.4 or later; older ones show a line saying so.

### Smaller changes

- Without the text pack, the dictionary pages say 「先导入文字包，词库才打得开：设置 → 资源包」 instead of opening empty; **备份全部** still saves what was learned.
- **备份全部** names what a restore would skip (such as custom phrases over 16 MB), and says so when it could not check that the file was written whole.

### Fixes

- After deleting one of your words from a candidate's long press, or **忘掉学到的** on a built-in word, the word could come back first through the habit of picking it a character at a time: the habits of the pieces it was spelled from are forgotten with it now (each character's own habits stay).

---

## 0.7.1（2026-12-04）

### 主要变化

- **五笔 98 版**：五笔和五笔拼音的设置里新的 **版本** 选 86 版（默认）或 98 版，两个输入法跟着同一个选择，改了马上生效。98 版的码表来自 98五笔小组的 98wubi-tables（含词组）；组词规则、万能键 `z`、拼音反查、按偏的键、自动上屏、逐字打出后记住成词都和 86 版一样，**按键显示** 选键名或全部字根时画 98 版自己的键名和字根。两个版本学到的（记住的词、调频的顺序、固定首位、往后排、按码屏蔽）各记各的，来回换都还在；用户词库里 98 版学到的写「五笔98」。98 版的码表在新的 **文字包 v2** 里：不用 98 版不必更新文字包，v1 照常能用，这时 **版本** 里写「98 版（需要文字包 v2）」。
- 长按候选多了 **往后排**：常出又用不上的词，在这串键下挪到第一页后面（默认从第 8 个起，按 **每页候选数** 算），不屏蔽、还打得出。只在第一页的候选上有；拼音的各种键盘、码表、笔画都能用。在这串键下选它一次或固定它就恢复；**用户词库 → 往后排的词** 里能取消；清掉最近不清它，备份恢复带上它。
- 滑行划出的词也按学到的排：固定首位、用过的顺序、往后排在滑行里和点着打这串全拼时一样生效（双拼、九键也是）。
- 新开关 **简拼**（**通用输入 → 拼音**，默认开，和以前一样）：关掉后只打声母不再出词，只按完整的音节和最后一个没打完的音节读（`zhongg` 照旧是「中国」，`zg` 不再出「中国」）；双拼只打声母、九键拼不成音节时按声母读、乱序17 两个键读成两个声母（x f「相反」）都跟着关，长句联想只打声母的那条、常用词的首字母键也不再出。全拼、双拼、九键、14 键、18 键、注音都管，码表的拼音反查不管。
- 双拼新开关 **按偏到键中间也纠**（**双拼** 页，默认关，关掉简拼后才能开）：两个键按原样拼不成音节时，点在旁边那个键的正中也按旁边的键读（小鹤 `xoxp` → 谢谢，`jbrm` → 今天）。
- 密码框里栏上是工具栏，不再被 1–0 数字行占满：要输数字点工具栏第一个按钮 **数字行**，在数字行上往右划回到工具栏。
- 数字键盘只有一种：电话、日期时间框也打开和 **123**、别的数字框同一块数字键盘，左列都是 `+ - * / % , : ( ) #`，不再有空着的格子。**按键字符和快捷键 → 滑动列** 拿掉了 **电话**、**日期时间** 两类（七类变五类），数字框里九键左列和布局的滑动列也不再按框换；这两类里改过的不再保留，备份里的也不恢复，要用的符号请加到 **数字键盘** 那一类。
- 点麦克风说话结束得更快：说完点麦克风或这一层，屏上已经显示的字（带下划线的待定文字也算）马上上屏、这一层马上收起，不再多录一会儿、等最后一次识别。所以说完要等最后几个字显示出来再点，还没显示的不会上屏。按住空格说话不变。

### 小改动

- 工具栏能放 **全角** 和 **中英文标点**（**设置 → 按键 → 工具栏按钮** 里勾上，默认不勾），图标跟着开关变，和 ⋯ 面板里的一样。
- 长按地球键弹出的 **选择输入法** 框下面多了 **系统输入法设置**，打开系统的输入法设置；引导的「选为默认输入法」页下面也多一行 **打开系统的输入法设置**，系统的列表弹不出来或里面没有幽默时用它。
- 剪贴板新开关 **点过的条目移到最前**（**剪贴板与表情**，默认开，和以前一样）：关掉后点了粘贴不挪位置，最近只按复制的先后排；开着时点栏上的剪贴板提示粘贴、切词上屏也算点过。
- 栏上的剪贴板提示长按打开这一条的 **切词**（和剪贴板面板里长按 → 切词一样），返回和上屏后都回到键盘；以前长按是打开编辑页。
- 编码行里纠过的地方颜色淡一些（用主题里候选注释的颜色）：拼音、双拼按纠错读出的音节，码表按偏的键改读的那个键。输入框里的编码不变色。
- 内置的注音全键盘、注音九键的键分了组（`initial` 声母、`medial` 介音、`final` 韵母、`tone` 声调），主题写一条 `zhuyin/*.initial` 就给一组键上色。
- 主题制作网页：键盘的选择从「环境」里挪到预览上方的一排按钮，加了 **乱序17**（布局制作页也有）；**按键** 的范围能多选（按住 Shift 点，或点 **加选**），还能选 **一组键**（按上面的分组）。
- 主题可以在部位后面写状态：`picker categories:selected` 和 `picker:selected categories` 一样（这样写的主题要 0.7.1）。

### 修复

- 展开候选或往后翻以后点一个词，上屏的是另一个：乱序17 打 `xiu tian` 点「秀」上屏「相反」，双拼点「断」上屏它上面的字，全拼点导入的词也会错位；分页时按数字键也会选到别的词，长按候选的删除、固定有时没反应。现在已经显示出来的候选位置不再变，点的、按数字选的、长按的就是看到的那个。
- 搜索框和带下拉补全的框里，英文不出单词提示、不纠错，九键英文变成连按：这两种框现在和普通输入框一样。应用明确要求不提示的框照旧不提示。
- 有背景图的主题，键盘下面导航栏那一条和键盘颜色不一样（一条色带）：导航栏和键盘左右留的边现在接着键盘最下面的颜色。系统自己给导航栏上色的手机（以前只认三星 One UI）也一样：用主题写的导航栏颜色，没写时用背景图最下面一行的颜色，再没有用键盘的颜色。主题里三个以上色标的渐变按写的百分数位置画（以前位置会错）。
- 开着繁体输出时屏蔽「臺」没用（打 tai 照样出「臺」）：现在转出来的繁体字被屏蔽（或被生僻字屏蔽挡着）时，保留原来的简体字（「台」）。
- 键上自己设了上滑或下滑（比如下滑 = 笔画：横），开着笔画筛选打拼音时一滑却画成了笔画（「竖」）：现在键上设了的优先，没设的照旧画笔画。
- Android 14 起，系统的切换输入法框里幽默按语言列了两三项：现在只列一项，升级后旧的几项自己清掉。
- 符号面板顶上的分类栏看不出选中的是哪个：内置主题都给选中的一个垫了底色，表情栏、剪贴板的页签也一样；导入的皮肤用它的选中颜色。
- 站在键盘上面的宠物脚下离键盘上沿空着几个像素：现在脚踩上沿。

### Main changes

- **Wubi 98**: a new **版本** setting on the 五笔 and 五笔拼音 pages picks 86 (the default) or 98, one choice for both, taking effect at once. The 98 table is the 98 Wubi group's 98wubi-tables (with phrases); the word rules, the `z` wildcard, the pinyin lookup, slipped keys, committing when complete and keeping a word typed a character at a time all work as in 86, and **按键显示** on key names or all roots draws 98's own. What each version learns (kept words, 调频 order, pins, 往后排, blocks by code) is its own and survives switching back and forth; the user dictionary names 98's 「五笔98」. The 98 tables are in the new **text pack v2**: without 98 there is no need to update the pack, v1 still works, and **版本** then says 「98 版（需要文字包 v2）」.
- A long press on a candidate offers **往后排**: a word that keeps coming up unwanted moves past the first page under the keys typed (from the 8th place by default, by **每页候选数**), not blocked and still typeable. Offered on the first page only, in pinyin on every keyboard, the tables and strokes. Picking it once under those keys, or pinning it, lifts it; **用户词库 → 往后排的词** lists them to undo; clearing the recent history keeps them, and backups carry them.
- A glided word ranks by what was learned too: pins, the order of use and 往后排 work on a glide as on tapping the same full pinyin (in 双拼 and on the nine keys too).
- A new switch, **简拼** (**通用输入 → 拼音**, on by default as before): off, initials alone no longer give words, only whole syllables and the last syllable begun do (`zhongg` is still 「中国」, `zg` no longer); 双拼's initials, the nine keys' initials where no syllable is spelled and 乱序17's two keys read as two initials (x f 「相反」) go with it, as do 长句联想's initials and a 常用词's initials key. It covers full pinyin, 双拼, the nine, 14 and 18 keys and zhuyin, not the tables' pinyin lookup.
- A new 双拼 switch, **按偏到键中间也纠** (the **双拼** page, off by default, only with 简拼 off): where two keys spell no syllable as typed, a tap even in the middle of a key is read as its neighbour (小鹤 `xoxp` → 谢谢, `jbrm` → 今天).
- A password field's bar shows the toolbar, no longer covered by the 1–0 number row: for digits, tap **数字行**, the toolbar's first button; swipe right on the number row to get the toolbar back.
- One number pad: phone and date-time fields open the same pad as **123** and the other number fields, with the left column `+ - * / % , : ( ) #` everywhere and no blank places. **按键字符和快捷键 → 滑动列** loses its **电话** and **日期时间** categories (seven become five), and a number field no longer switches the nine keys' column or a layout's scroll column; changes made in the two are dropped, backups' too, so put the symbols wanted in **数字键盘**.
- Tap-to-talk ends at once: a tap on the microphone or the layer types what shows (the underlined pending text too) and closes the layer, with no tail recorded and no last recognition waited for. So wait for the last words to show before tapping; what has not shown is not typed. Holding space is unchanged.

### Smaller changes

- **全角** and **中英文标点** can go on the toolbar (tick them in **设置 → 按键 → 工具栏按钮**; unticked by default), their icons following the switch as in the ⋯ panel.
- The **选择输入法** dialog of a long press on the globe has a **系统输入法设置** button opening the system's input method settings; the guide's page for choosing the default keyboard has a line **打开系统的输入法设置** too, for when the system's list does not come up or lacks youmo.
- A new clipboard switch, **点过的条目移到最前** (**剪贴板与表情**, on by default as before): off, a pasted entry stays where it is and 最近 keeps the order of the copies; on, pasting the bar's clipboard suggestion and committing from 切词 count as pasting too.
- A long press on the bar's clipboard suggestion opens its **切词** (as the panel's long press → 切词 does), going back to the keys after; it used to open the edit page.
- The code row draws what was corrected in a lighter colour (the theme's candidate comment colour): syllables pinyin and 双拼 read through a correction, and a table's key read as its neighbour. The code in the field keeps its colours.
- The built-in zhuyin full keyboard's and nine keys' keys are grouped (`initial`, `medial`, `final`, `tone`), so a theme colours a group with one rule, `zhuyin/*.initial`.
- The web theme maker: the keyboard choice leaves the 环境 dialog for a row of buttons over the preview, with **乱序17** added (on the layout maker too); the **按键** range takes several keys (Shift-click, or **加选**) and **一组键** (by the groups above).
- A theme may write a state after a part: `picker categories:selected` is `picker:selected categories` (themes written so need 0.7.1).

### Fixes

- A word tapped after expanding the candidates or scrolling on was not the one typed: 乱序17 `xiu tian` with 「秀」 tapped typed 「相反」, 双拼 typed the word above 「断」, and full pinyin's imported words could shift; a page's digit could pick another word too, and a long press's delete or pin sometimes did nothing. Candidates shown now keep their places, and what is tapped, picked by digit or long-pressed is the word seen.
- In search boxes and fields with a drop-down of completions, English offered no words and corrected nothing, and the nine keys typed by multi-tap: these fields now work as plain ones. Fields an app marks for no suggestions still get none.
- Under a theme with a picture, the navigation bar's strip below the keyboard differed from it (a band of colour): the bar and the keyboard's side margins now carry on the keyboard's bottom colour. Where the system paints the bar itself (One UI only, before), it takes the theme's navbar colour, else the picture's bottom row, else the keyboard's colour. A theme's gradients with three stops or more are drawn at the percentages written (they could land wrong).
- With traditional output on, blocking 「臺」 did nothing (tai still gave 「臺」): a converted form that is blocked, or held back by the rare-character filter, now stays simplified (「台」).
- A key's own up or down swipe (such as 下滑 = 笔画：横) drew a stroke instead (「竖」) while typing pinyin under 笔画筛选: the key's own setting now wins; unset ways still draw.
- From Android 14, the system's input method picker listed youmo two or three times, once per language: it lists it once now, the old entries cleared on the upgrade.
- The symbol panel's category bar did not show which category was open: every built-in theme fills the open one, as do the emoji bar and the clipboard's tabs; an imported skin uses its selection colours.
- A pet standing on the keyboard hovered a few pixels above its top edge: its feet are on it now.

---

## 0.7.0（2026-12-01）

### 主要变化

- 新装后第一次打开有完整的引导：欢迎、启用、选为默认、导入文字包、选中文输入法（勾上要用的，勾的先后就是切换顺序；拼音选键盘、双拼选方案），再用几页图文介绍笔画筛选、拆字、上滑和下滑这些不容易发现的功能（只讲你勾的输入法用得到的）。每页都能跳过，中途离开下次从那一页接着走。升级上来的第一次打开介绍这一版的新功能，勾上 **以后不再显示** 以后不再弹；看过的在 **关于 → 版本介绍** 里还能打开。
- 新的 **增强语音包**（Fun-ASR-Nano，可选，单独下载，约 590 MB）：认得更准，尤其是新词和长句。在 **设置 → 资源包** 导入，和基础语音包一次只装一个：确认框写明会替换现在的那个，新的装好以后才删旧的，导入失败或空间不够时原来的照常能用。要近几年的手机（arm64、CPU 有 dotprod 指令、内存 6 GB 左右起），装不了的导入时直接拒收；0.6.x 的应用导入它会提示先更新应用。边说边出字：每 2 秒起，手机慢时间隔自动拉长，发热或开着省电模式时这次说完一段出一段。识别自己写的标点保留，写成阿拉伯数字的也保留；一整段重新识别时，把读音和这一段对得上的你的词（最多 5 个）告诉模型；屏蔽的词不上屏（换成同音的另一种写法，或重新识别这一段），生僻字屏蔽挡掉的字换成同音的常用字。跟不上时状态行说一句：「手机有点热，说完一段出一段」「识别跟不上，说完会慢一些」或「识别跟不上太多，已停止收音」。**语音输入** 页最上面的 **语音包** 写着现在用的是哪一种，增强包说过几次话以后还写这台手机估计「说话时就出字」还是「说完一段出一段」。
- 语音没听出人声就不上屏：声音不小、却只有水声风声这类噪音的一段，识别成什么都不打（基础和增强语音都一样）。干脆地只说一个字（「好」「对」，0.16 秒起）照常上屏，代价是咳嗽、打喷嚏这类短促的声音偶尔也会打出字；增强语音要连着约 0.25 秒的人声才开始认。
- 开车时也听得出：判断有没有人声之前先滤掉 150 Hz 以下的低频（只是判断用的那一份，识别听的声音不变），发动机、路面这种低沉的轰鸣比说话还响时，说的话照常上屏，不再一松手就是「没有听清」；只有轰鸣、没人说话时照样不打字。轰鸣比人声高 30 dB 左右时约一半听不出，高 35 dB 就听不出了；风噪、空调这类沙沙的噪音滤不掉。判断人声换成 silero VAD v6.3，比之前少把杂音打成字。
- **语音写法**（**语音输入 → 语音写法**，两种语音包都有，只管语音）：**单位写成符号**（默认关）把阿拉伯数字后面的单位写成符号，「五十毫克」→「50mg」、「3公里」→「3km」；还能自己加「说法 → 写法」（「微信 → WeChat」），最多 500 条，可勾 **只在数字后面换**，能导入、导出成 txt；**备份全部** 也带上它。
- 设置里新增 **语音输入** 页：语音的设置从 **按键** 搬过来（**改错后问要不要记住** 从用户词库搬过来），上面写着现在用的语音包和怎么开始说话；没导入语音包或包用不了时几行灰掉，顶上一张卡片说为什么、点一下去导入。**按键** 页分成键面、长按和滑动、空格和语言键三组，常去的 **按键字符和快捷键**、**工具栏按钮** 放到最上面；几行改了名（**长按空格**、**滑动空格移动光标**、**中文键盘字母大小写**、**句末句号**、**说话时暂停播放**），搜旧名照样找得到。
- 主题的宠物可以站在键盘上面：脚踩键盘上沿、身子探到 App 上，只挡画出来的地方，输入框的光标走到它身后时淡下去、手指穿过它；可以往下沉进候选栏的一头，站在 ⌄（或菜单键）里侧，不盖按钮。长按拿起来拖到别处，靠近边上会吸过去，位置按竖屏、横屏 × 贴底、悬浮各记一份，**按键字符和快捷键 → 宠物 → 宠物位置恢复默认** 回到主题定的位置；读屏也能挪它。上面放不下（横屏多半如此）或关掉 **外观 → 大小与样式 → 宠物可以站到键盘上面**（默认开）时，它回到候选栏右边。主题要写 `place="above"`，这样的主题要 0.7.0。
- 点宠物能做事：**按键字符和快捷键 → 宠物** 给轻点、双击、划一下各选一个命令（和滑动列能加的命令一样），角上、候选栏右边、站在键盘上面的宠物都接，一个都没设时角上和候选栏右边的宠物不挡按键。打字时扫到不算：按键前后 300 ms 内或别的手指还按着时碰到它，照样是下面的键。主题可以给宠物加被点了（`tap`）和被拖着（`drag`）时的动作。
- 双拼新增两个方案：**首道**（zh 在 V、ch 在 I、sh 在 E），全键盘、18 键、14 键、九键都能用；**乱序17**（百度「新17键乱序双拼」）用它自己的 17 键键盘，一个键上两个声母、两三个韵母，键上只写声母（HP、Sh、Zh…），点一下，两个键一个字，按整句判断，没有音节条；每个键的韵母见文档里的表。
- 乱序17 的键有自己的长按、滑动和角标：方案选了乱序17 时，**按键 → 按键字符和快捷键** 里多一页乱序17，改它不影响全键盘，改全键盘也不影响它；升级时全键盘上改过的设置复制过来一次。
- 双拼也能中英混输：自然码、微软、小鹤、首道在全键盘、18 键、14 键、九键上和全拼一样直接打英文词。**中英混输** 开关挪到 **通用输入**，全拼和双拼共用一个，原来的值不变。
- 全键盘双拼也能拆字和笔画查字：先打大写 **U**（⇧ 再按 u，或长按 u 选 U；实体键盘 Shift+U），再打各部分，双拼或全拼都行，自然码 `Unqnqnq` 和 `Uniuniuniu` 都出「犇」；U 后面打笔画键是笔画查字（`Uhsp` 出「才、本、村…」）；都不是时交回双拼（`Upj` 出「U盘」）。
- 九键、14 键、18 键（全拼和双拼）和乱序17 也能拆字：长按带 U 的键选 U（九键 8、14 键 UI、18 键 U、乱序17 D），再用这个键盘的键打各部分，九键 `U` 再按 `648 648 648` 出「犇」。**拆字** 开关从拼音页、双拼页挪到 **通用输入**，全拼和双拼共用一个，以前关掉的仍是关的。
- 新输入法 **笔画**（在 **输入法** 里添加，默认不加）：给不会拼音的人，按笔顺点横、竖、撇、点、折出字，常用的在前；`、` 键（打字时写「分词」）分开每个字的头几笔打词（词典里没有的说法如「能不能」由句子模型拼出，排在词典的词后面；词后面跟着第一个字，选了它接着打下一个字），记不清的一笔点 `*`（打字时写「通配」）；和码表一样调频，逐字打出的词可以点提示条记成你的词。键盘是九键的样子，中间九个键的长按、上下滑和角标默认和九键同一位置的键一样：角标是数字，长按弹出字母和数字，上滑打数字（打着笔画时选第几个候选），下滑是九键的快捷键；右列有 0（打着笔画时和 ，。 一样先结束输入再打 0）；这些键在 **按键字符和快捷键** 的 **笔画** 卡片里单独改，和九键互不影响。
- **长句联想**：你词库里 5 个字以上的句子（手动添加的、导入的、成了你的词的长词），打了它前 3 个音节的拼音就整句排在第二，「苍茫的天涯是我的爱」打 `cangmangde` 就出，点一下整句上屏；空格还是上屏第一个。全拼、双拼、九键、14/18 键、注音都有，没有开关。
- 剪贴板面板栏上加了 **锁** 和 **放大镜**：锁上后点条目粘贴也留在面板里，可以连着贴几条，收起键盘或换输入框后解开（**粘贴后回到键盘** 关着时本来就留在面板里，没有锁）；放大镜按拼音搜剪贴板，全拼、首字母或混着打都行（`gy` 找到「公园」），英文字母照原样找，最近和收藏一起搜，收藏里有的带一个星。
- **工具栏的单词提示**：工具栏按钮里新的 **单词提示**（默认不放；设置 → 按键 → 工具栏按钮 里勾上），只在英文里出现，点一下在提示单词和逐个字母直接上屏之间切换，提示「单词提示：开」或「单词提示：关（逐个字母上屏）」；和 **输入法 → 英文 → 单词提示** 是同一个开关。网址、邮箱、密码框里不出现。

### 小改动

- 新开关 **首选加底色**（**外观 → 大小与样式**，默认关）：打字时按空格会上屏的那个候选垫一块浅底色，底色取主题色调淡，字要还看得清，不够就不垫。
- 上滑、下滑设成命令时可以勾 **显示成文字**：键上不画命令的图标，画它的短名（复制、粘贴、全选……）。
- 展开候选右边那一列：打开它的那块键盘 ⌫ 在最上一行时（九键、注音九键、笔画、数字键盘，自己做的布局也一样看），⌫ 放到这一列最上面，和键盘上的 ⌫ 在同一个角上。
- 点按时手指滑出了键（手指已经朝下一个键动身才抬起）：打字的键只要离按下的地方不到一个键远，照样打出按下的那个键；滑出超过一个键远才取消。功能键滑出照旧取消。另一个手指还按着的键保持按下的样子。
- 搜索框、网址框、邮箱框、数字框和普通输入框一样学习、出联想；打的号码、网址、邮箱本身照旧不学。密码框、无痕模式和本应用的框不变。
- 普通文本框里打邮箱、网址时，`.` 不当句号：光标前这一串含 `@` 或 `://`，或是 `www` 开头时，`.` 后面不加空格（`me@qq.com`），地址里的词不改正、也不学进英文词库。
- 码表：你的词（手动加的、学成的、导入后上屏过两次的）也能占原本只有一个字词、打满码自动上屏的编码，这个码从此要按空格或选字上屏；调频开着时，打到前几码时选过的更长编码的词也和这几码的候选一起排（五笔打 `qgl` 选过两次「鲸园」，以后打 `qgl` 它排第一）。
- 增强和基础语音都只在模型读好、麦克风真正开始收音后才显示「正在听…」；模型还没读进来时显示「加载中…」（刚导入、应用刚启动或 2 分钟没用过以后，增强语音包 1 分钟）。
- 语音的 **句末句号** 选「按输入框」（默认）时，一次只说了很短的一句（五个字或数字以内，如「好的」「明天见」）或只有数字的一句（验证码、门牌号），句末也不加句号或分号；说了两句以上的照说的保留。
- 联想时栏上的 **×** 放在 ⌄ 左边（开着手写时在手写左边），⌄ 一直在最右边不动。
- 设置搜索里，和查询同名的设置页排在同名的设置项前面。
- **按键字符和快捷键** 的键盘卡片和页签上的小图，按键盘真实的列对齐；分体键盘画成一整块。
- 密码管理器等自动填充的建议出来时，栏右边的表情、手写、语音先让开，建议一直排到 ⌄ 前面，⌄ 不挪；建议多时左右滑，内容跟着手指走，下面不再有滚动条。
- 悬浮键盘的拖动条、生僻字屏蔽页的字母条要拖过一小段才动：点一下、手指抖一下不再挪键盘或跳字母。拖动条放在上面时，贴着工具栏的一窄条不从这里开始拖，在工具栏上滑得偏上一点也不会拖动键盘。
- 角标按键上图标画出来的线条让开，不按图标四周的方框：默认位置下，悬浮的大千、注音九键的退格也画得下清除和恢复两个。字母靠角对齐的主题（如全键盘字母左上）和横屏分开的注音，为留住快捷键图标字母小一点（最多 6%）、角标缩到约 0.9；小屏上调到紧凑的全键盘也为留住快捷键图标，字母小一点（最多 6%）。
- 主题制作、布局制作网页的 **打开文件…** 列出所有文件，不再因为安卓不认得 `.theme`、`.layout` 后缀而变灰；选了太大或打不开的文件，先提示原因，不去读它。
- 布局和主题：键上的 `label` 写 `&#10;` 就画成几行（0.7.0 以前的 App 画成一行）；主题可以带笔画（`stroke.xml`）和乱序17（`luan17.xml`）的布局；新图标名 `clipboard-search`、`word-hint`、`word-hint-off`；换了 `lock`、`lock-open` 图标的主题，剪贴板栏上的锁也换成主题的图。
- **开发者 → 实时日志** 导出的日志开头写着装了哪些资源包、语音用的是基础还是增强、语音的几项设置。

### 修复

- 横屏全屏的应用（如 B 站全屏视频发弹幕）里第一次弹出键盘会盖住输入框，第二次才正常：第一帧按留着状态栏估的高度画，状态栏被全屏应用藏起来，下一帧键盘又长高一截，按第一次的高度摆好的输入框就被盖住。现在第一帧就按窗口实际的高度排好。
- 在 Chrome 这类应用里打着拼音转屏，输入框可能变空：给导航栏预留的高度估得太高。
- 数字键盘调矮、退格的清除和恢复一个放顶部一个放底部时，⌫ 被挤到一边（0.6.0 起就有）。
- 语音整理会删掉隔开又说一遍的同一个词（「这个东西可能有两三种可能吧」少了后一个「可能」）：20 个字以内、中间隔着别的字的不再删，紧挨着的重复（「可能可能」）照删。两种语音包都改了。
- 一整句停一下又说一遍（「发微信给我。发微信给我。」）只打出一遍：现在两遍都留。两种语音包都改了。

### Main changes

- A new install's first start walks a full guide: welcome, enabling, choosing as the default, importing the text pack, picking the Chinese input methods (those ticked are used, in the order ticked; 拼音's keyboard and 双拼's scheme chosen there), then a few illustrated pages on features easy to miss: 笔画筛选, 拆字, swiping up and down (only those the methods ticked use). Every page can be skipped, and one left midway is where the next start picks up. An upgrade's first start shows this version's new features; tick **以后不再显示** and they no longer pop up, and **关于 → 版本介绍** opens them again.
- A new **enhanced voice pack** (Fun-ASR-Nano; optional, a separate download of about 590 MB) hears more accurately, new words and long sentences above all. Import it under **Settings → 资源包**; one voice pack is installed at a time, so the confirmation says it replaces the current one, which is deleted only once the new one is in, and stays usable if the import fails or space runs out. It needs a recent phone (arm64, a CPU with dotprod, about 6 GB of memory or more) and is refused at import otherwise; a 0.6.x app asks to be updated first. Text comes while you talk, every 2 s at first, less often on a slow phone, and a block at a time when the phone is hot or in power saving. The recognizer's own punctuation is kept, and so are the digits it writes; when a whole block is heard again, up to 5 of your words that sound like it are told to the model; a blocked word is never typed (another spelling of the same sound takes its place, or the block is heard again without it), and a rare character held back becomes a common one of the same sound. When it falls behind, the status line says so: 「手机有点热，说完一段出一段」, 「识别跟不上，说完会慢一些」 or 「识别跟不上太多，已停止收音」. **语音包** at the top of the **语音输入** page says which pack is in use, and after a few talks on the enhanced one, whether this phone keeps up (「说话时就出字」) or gives a block at a time (「说完一段出一段」).
- Voice types nothing when it hears no human voice: a loud stretch of only water, wind or the like gives no text (both packs). A crisp single word (「好」, 「对」, from 0.16 s) is still typed, at the cost of a cough or a sneeze being typed now and then; the enhanced voice starts at about 0.25 s of continuous voice.
- Voice hears you in a car: before deciding whether someone speaks, sound below 150 Hz is cut (from the copy used to decide only; the recognizer hears the sound unchanged), so an engine's or the road's low rumble louder than the voice no longer turns a talk into 「没有听清」, and the rumble alone still types nothing. With the rumble about 30 dB above the voice about half is missed, at 35 dB all; a broad hiss (wind, air conditioning) is not cut. The voice detector is now silero VAD v6.3, which types fewer noises.
- **语音写法** (**语音输入 → 语音写法**, both packs, voice only): **单位写成符号** (off by default) writes the unit after a number as its symbol, 「五十毫克」 → 「50mg」, 「3公里」 → 「3km」; and rules of your own, 「说法 → 写法」 (「微信 → WeChat」), up to 500, each optionally **只在数字后面换**, imported and exported as a txt; **备份全部** includes them.
- A new **语音输入** page in Settings: voice's settings moved there from **按键** (**改错后问要不要记住** from the user dictionary), with the voice pack in use and how a talk starts at its top; without a voice pack, or with one that cannot run, its rows are greyed and a card on top says why and leads to the import. **按键** is in three groups (key faces, long presses and swipes, space and the language key), with the often-used **按键字符和快捷键** and **工具栏按钮** at the top; some rows are renamed (**长按空格**, **滑动空格移动光标**, **中文键盘字母大小写**, **句末句号**, **说话时暂停播放**), and searching their old names still finds them.
- A theme's pet can stand on the keyboard: its feet on the keyboard's top edge and its body over the app, blocking only what it draws, fading and letting touches through while the field's cursor is behind it; it can sink into one end of the candidate bar, inside the ⌄ (or the menu key), covering no button. Long-press to pick it up and drag it elsewhere; it snaps to the edges near them, and its place is kept for portrait and landscape × docked and floating; **按键字符和快捷键 → 宠物 → 宠物位置恢复默认** returns it to the theme's place, and a screen reader can move it too. Where there is no room above (mostly in landscape), or with **外观 → 大小与样式 → 宠物可以站到键盘上面** (on by default) off, it goes back to the bar's right end. Themes write `place="above"` and need 0.7.0.
- A pet does something when touched: **按键字符和快捷键 → 宠物** sets a command each for a tap, a double tap and a swipe (the commands a scroll column takes), taken by the corner, bar-end and standing pets alike; with none set, the corner and bar-end pets block no key. Brushing it while typing does not count: within 300 ms of a key, or while another finger is down, the key below gets the touch. Themes can give a pet a touched (`tap`) and a dragged (`drag`) animation.
- Two new 双拼 schemes: **首道** (zh on V, ch on I, sh on E), on the full, 18, 14 and nine keys; and **乱序17** (Baidu's 「新17键乱序双拼」) on a 17-key keyboard of its own, two initials and two or three finals on a key, the keys showing the initials only (HP, Sh, Zh…); a tap per key, two keys per character, read as a whole sentence, with no syllable bar; the docs have each key's finals.
- 乱序17's keys have their own long presses, swipes and corner marks: with 乱序17 chosen, **按键 → 按键字符和快捷键** has a 乱序17 tab, its changes leaving the full keyboard alone and the other way round; the full keyboard's changed settings are copied over once on the upgrade.
- 双拼 mixes in English: 自然码, 微软, 小鹤 and 首道 type English words directly on the full, 18, 14 and nine keys, as full pinyin does. The **中英混输** switch moved to **通用输入**, one for both, keeping its value.
- 拆字 and 笔画查字 on the full-keyboard 双拼: type a capital **U** first (⇧ then u, or long-press u for U; Shift+U on a hardware keyboard), then the parts, in 双拼 or full pinyin, so 自然码 `Unqnqnq` and `Uniuniuniu` both give 「犇」; stroke keys after the U look a character up by its strokes (`Uhsp` gives 「才、本、村…」); anything else goes back to 双拼 (`Upj` gives 「U盘」).
- 拆字 on the nine, 14 and 18 keys (pinyin and 双拼) and 乱序17 too: long-press the key with U and pick U (the nine keys' 8, the 14 keys' UI, the 18 keys' U, 乱序17's D), then type the parts with that keyboard's keys; on the nine keys `U` then `648 648 648` gives 「犇」. The **拆字** switch moved from the pinyin and 双拼 pages to **通用输入**, one for both, off still where it was turned off.
- A new input method, **笔画** (add it in **输入法**; not added by default): for those who write but have no pinyin, a character typed by its strokes in order (横 竖 撇 点 折), the common ones first; a word by the first strokes of each character, split with the `、` key (分词 while typing; a phrase the dictionary lacks, such as 能不能, made by the sentence model after the dictionary's words, and the first character after them, picked to type the next), a stroke not known being `*` (通配 while typing); it learns from picks as the tables do, and a word typed a character at a time can be kept as your word from the notice bar. Its keyboard is the nine keys' frame, and its nine middle keys hold, swipe and mark as the nine-key key in the same place by default: the digit in the corner, the letters and digit held, the digit swiped up (picking that candidate while strokes are typed), the nine keys' shortcut swiped down; the right column has a 0 (while strokes are typed, it ends them as ， does, then types 0); these keys are changed on their own 笔画 tab of **按键字符和快捷键**, apart from the nine keys.
- **Long-sentence suggestions**: a sentence of 5 or more characters in your dictionary (added by hand, imported, or a long word that became yours) is offered whole in second place once the pinyin of its first 3 syllables is typed; 「苍茫的天涯是我的爱」 comes at `cangmangde`, a tap types it all, and space still types the first. In full pinyin, 双拼, the nine, 14 and 18 keys and zhuyin, with no switch.
- The clipboard panel's bar has a **lock** and a **magnifier**: locked, a pasted entry keeps the panel open for the next, until the keyboard hides or the field changes (with **粘贴后回到键盘** off the panel stays anyway, and there is no lock); the magnifier searches the clipboard by pinyin, full, initials or mixed (`gy` finds 「公园」), Latin letters as they are, recent and favourites together, a favourite marked with a star.
- **单词提示 on the toolbar**: a new toolbar button (not placed by default; tick it in 设置 → 按键 → 工具栏按钮), shown in English alone, flips between suggesting words and typing letter by letter, saying 「单词提示：开」 or 「单词提示：关（逐个字母上屏）」; it is the same switch as **输入法 → 英文 → 单词提示**. Not shown in address, e-mail and password fields.

### Smaller changes

- A new switch, **首选加底色** (**外观 → 大小与样式**, off by default): while typing, the candidate space will type sits on a light block of the theme's colour, lightened; where the words would not stay readable, no block.
- A swipe set to a command can be ticked **显示成文字**: the key draws the command's short name (复制, 粘贴, 全选…) instead of its icon.
- The expanded candidates' right column puts ⌫ at its top when the keyboard that opened it has ⌫ in its top row (the nine keys, 注音九键, 笔画, the number pad, and your own layouts by the same rule), in the same corner as the keyboard's ⌫.
- A tap whose finger rolls off the key (already heading for the next one): a typing key still types the key pressed while the finger is less than a key away, and cancels only further out; function keys still cancel. A key another finger still holds stays drawn pressed.
- Search, address, e-mail and number fields learn and suggest next words as plain fields do; numbers, addresses and e-mails typed are still not learned. Password, incognito and this app's own fields are unchanged.
- Typing an e-mail or a web address in a plain text field, `.` is no full stop: where the run before the cursor has `@` or `://`, or starts with `www`, no space follows the `.` (`me@qq.com`), and the address's words are not corrected nor learned into the English dictionary.
- Tables: your words (added, learned, or imported and typed twice) may take a code that had one entry and committed itself when complete; that code then commits on space or a pick. With 调频 on, a longer code's word picked while typing its first keys ranks with those keys' candidates (五笔 `qgl` with 「鲸园」 picked twice there puts it first).
- Both voices show 「正在听…」 only once the models are loaded and the microphone really listens; until the models are in, 「加载中…」 shows (just imported, the app just started, or after 2 minutes unused, 1 minute for the enhanced pack).
- With **句末句号** on 「按输入框」 (the default), a talk of one very short sentence (five characters or digits at most, such as 「好的」, 「明天见」) or of digits alone (a code, a house number) gets no closing full stop or semicolon either; two sentences or more keep theirs as said.
- With next-word suggestions on the bar, the **×** sits left of the ⌄ (left of handwriting when that is shown), and the ⌄ stays at the far right.
- Settings search puts a page before settings of the same name.
- The keyboard cards and tab pictures of **按键字符和快捷键** line up with the keyboard's real columns; a split keyboard is drawn as one.
- When a password manager or another autofill app offers logins, the bar's emoji, handwriting and voice buttons on the right make way and the logins run up to the ⌄, which stays put; many logins scroll sideways with the finger, with no scrollbar under them.
- The floating keyboard's handle and the letter strip of the rare-character page move only after a short drag: a tap or a shaking finger no longer moves the keyboard or jumps a letter. With the handle on top, its narrow strip along the toolbar starts no drag, and a swipe on the toolbar slightly too high drags nothing.
- Corner marks keep off the lines a key's icon draws, not the square around it: at the default positions the floating 大千 and 注音九键 draw both of ⌫'s marks. Themes with letters set in a corner (such as the full keyboard's top-left) and 注音 split in landscape shrink their letters a little (6% at most) and the marks to about 0.9 to keep the shortcut icons; so does a compact full keyboard on a small screen, its letters up to 6% smaller.
- **打开文件…** on the theme maker and layout maker pages lists every file, no longer greyed because Android does not know the `.theme` and `.layout` endings; a file too large or not readable is refused with the reason, before it is read.
- Layouts and themes: a key's `label` with `&#10;` is drawn as several lines (one line in apps before 0.7.0); a theme can bring layouts for 笔画 (`stroke.xml`) and 乱序17 (`luan17.xml`); new icon names `clipboard-search`, `word-hint` and `word-hint-off`; a theme that replaces the `lock` and `lock-open` icons has its lock on the clipboard bar too.
- The log exported from **开发者 → 实时日志** starts with the packs installed, whether voice is basic or enhanced, and voice's settings.

### Fixes

- In a full-screen app held sideways (sending a 弹幕 on a Bilibili video), the keyboard's first show covered the input box and only the second was right: the first frame was laid out in a room guessed with the status bar, which the full-screen app hides, and the keyboard grew a strip the next frame over a box placed by its first height. The first frame now has the window's own height.
- Turning the phone while typing pinyin in an app such as Chrome could leave the field empty: the room kept for the navigation bar was guessed too tall.
- On a short number pad with ⌫'s 清除 at the top and 恢复 at the bottom, ⌫ was shoved to one side (since 0.6.0).
- Voice polishing deleted a word said again apart (「这个东西可能有两三种可能吧」 lost its second 「可能」): within 20 characters, with other words between, it is now kept; a repeat said straight after (「可能可能」) still goes. Both voice packs.
- A whole sentence said again after a pause (「发微信给我。发微信给我。」) was typed once; both are kept now. Both voice packs.

---

## 0.6.3（2026-11-24）

### 主要变化

- 语音输入时暂停别的应用在放的音乐、视频，免得被当成说的话听进去：麦克风一开就暂停，说完交还，它们通常自己接着放。说着时来电话、响闹钟就当作说完，已经说的照常上屏。**语音输入 → 说话时暂停播放** 可以关掉。
- 双拼可以让编码行显示按下的双拼字母，不显示完整拼音：双拼设置里打开 **编码行显示双拼按键**（默认关），小鹤打 `nihc` 编码行就是 `ni hc`。全键盘、18 键、14 键、九键和每个方案都能用；18 键、14 键、九键显示每个键读出的那个字母（九键自然码 6 4 4 5 显示 `ni hk`），按回车上屏的也是这些字母；音节条和九键左边的音节列也显示成双拼字母（自然码 sha 是 `ua`，声母 sh 是 `u`）。
- 剪贴板加了 **收藏**：面板栏上分「最近」「收藏」两页，在最近里长按一条选 **收藏**，它就一直留着，不算进上限，清空最近也不影响；收藏里能 **取消收藏**（可撤销）、**移到最前**。以前置顶的条目升级后在收藏里。恢复备份时收藏和手机上的合并，手机上的收藏（包括敏感的）都留着。关掉「记录剪贴板历史」后收藏照样能用。
- 九键、14 键、18 键的拼音也能中英混输了：按英文词每个字母所在的键，比如九键 `474663` 出 iPhone，`9633474663` 出「我的iPhone」，和全键盘一样由 **中英混输** 开关管，也打得出英文里学到的词。编码行上英文那段显示小写字母，按回车上屏的就是它（`iphone`）。
- 语音把听到的换成你的同音词时看整句：说得通才换，不再一见到同音就换。加了「攻势」，「敌人的公式很猛」打成「敌人的攻势很猛」，「推导这个公式」照样是「公式」；手动加的词比打字学成的更容易换。语音在那儿不肯换、你删掉重打成你的词时，会问「以后总是把『公式』写成『攻势』？」（语音在那儿会换的，问「记住」），点 **总是换** 以后这个词不看整句、总是换；在 **用户词库 → 手动添加的词** 里点这个词选 **取消语音总是换** 可以取消。用了很少见的字的词（比如名字「徐竫」）语音一开始可能不换，重打一次点 **总是换** 就行。
- 码表（五笔、二笔、五笔拼音等）逐字打出一个词后停一下，键盘上方的提示条给出「记住：汪小明 iije」，点了才记住，以后按组词规则的编码打得出；不点什么都不存，提示条在接着按键、换输入框、收起键盘时收起。记住的词在自动学到的词里带日期，长按选 **为什么排在这** 写着「你在五笔里记住的词」。码表里的 **忘掉学到的** 只忘掉这个编码下学到的顺序，不再连拼音里学到的一起忘掉；**清掉最近** 也删掉这段时间里记住的词。点错了可以在提示条上撤销，长按这个候选选 **删除**，或在 **用户词库 → 自动学到的词** 里删掉。每个码表的设置里有 **逐字打出后给出组词**，默认开。
- 新开关 **空格上屏联想词**（**通用输入**，默认关）：开着时上屏后的联想第一个词画成首选的样子，按空格上屏它，不加空格。
- 候选不再在停顿后跳动：同样的输入总给出同样的候选。
- **性能档位** 新增「自动」并设为默认，按本机处理器定一次，选项上写着本机定成哪档；原来没改过档位或选的是高档的，都会变成自动，想固定高档请重新选一次。
- 导入别的输入法的皮肤转得更全：百度皮肤的按键图标（彩色的图，按下时换的图或颜色）、画成图片的字母、字号和粗细、角标颜色、按下缩放、深色版的背景图，搜狗皮肤带的字体，都转过来。新支持加密的搜狗手机皮肤、讯飞的 `.it`、同文用 `__include`、`__patch` 写的主题，百度新引擎的 `.bda` 初步支持。皮肤里画的 26 键、九键、18 键、14 键可以勾上 **一起导入**，放进 **外观 → 布局**（默认不勾，用 App 自己的键位；放进去的要在那里 **用在…** 打开才能选）。网页制作页也能打开这些皮肤（**打开文件…** 或拖进页面），转成主题接着改。转出来的主题用到这些 0.6.3 才有的东西时最低版本是 0.6.3，没用到的照旧是 0.6.0，在 0.6.0–0.6.2 上也能导入。
- 主题可以带一只小宠物，待在键盘角上或候选栏右边：按字母、退格、回车、空格时各做一个小动作，久不按会睡着。由「键盘动效」开关管。在网页制作页里可以给自己的主题加宠物。
- 数字键盘换成九键的样子：左边是一条能上下滑的符号列（`+ - * /` 一开始就看得到，往下滑是 `% , : ( ) #`），`=` 挪到 9 右边，0 在 8 下面、和上面的数字对齐，底排不再有 `,` 和 `=`。
- 九键、数字键盘左边的滑动列能自己改：**按键字符和快捷键** 里多了一张 **滑动列** 卡片，九键、九键英文、数字键盘、电话、日期时间、网址、邮箱七类各改各的，能加字、加命令（画成图标）、删、拖动排序、恢复默认；电话、网址这类框里自动换成那一类。在键盘上长按列里的一项弹出菜单（系统菜单的样子，图标加文字，松手后点一项才执行）：**移到最前**、**编辑这一列…**、**删除「。」**（写出要删的那一项）；删除和移到最前在键盘上方提示，3 秒内能撤销。
- 自定义键盘布局、网页布局编辑器里能放横的或竖的滑动列（`<slot kind="scroll">`），内容用上面那七类；用了滑动列的布局要 0.6.3。
- 在普通框里点 123 打开数字键盘后，键盘没收起时跳到同一个 App 的下一个文字框还是数字键盘（邮箱、网址、密码框除外）；数字键盘加了锁：长按 **返回** 锁住（返回 右上角出现一把小锁），锁上后收起再弹出也还是数字键盘，点 返回、在别的 App 的输入框里弹出键盘，或再长按 返回 后收起键盘，才解开。
- **键盘选单只列你打开的导入布局**：各输入法的 **键盘** 和打字时 **⋯ → 键盘** 只列 App 自带的，加上你在 **外观 → 布局** 点卡片 → **用在…** 给这个输入法打开的导入布局（导入 `.layout` 后「现在就用在…」点了用也算）。主题、皮肤带的布局只放进 布局 页，不再自动出现在选单里，也不换上去，要用时在那里 **用在…**；卡片下的「用在：」写的就是哪些输入法的选单里有它。**升级后** 每个输入法只留下正在用的那个导入布局（主题带的、自己导入的都一样），其余的在 布局 页再打开；从 0.6.0 直接升级、恢复 0.6.1 以前的备份时照 0.6.1 换上的那块就是正在用的，留在选单里。重新导入同一个布局时给哪些输入法打开着照旧，点「先不用」不再把正在用它的输入法换回去。

### 小改动

- 五笔、五笔拼音键盘上原来「拼」键的位置换回 ⇧，五笔照样用 z 反查拼音；五笔拼音本来就能直接打拼音，不再有反查。二笔、仓颉、自然码的「拼」键不变。以前做的主题包（已装的、备份里的、再导入的）也这样画。
- 添加词的拼音框下面说明：码表里也能打这个词，编码自动算。
- 导入手心（`.sxi`）、Gboard、仓输入法（`.cskin`）、安装包（APK）里的主题和搜狗的自制皮肤时，说出是哪一种「暂不支持导入」，不再说只能导入主题文件；读不出来的搜狗皮肤提示「这个搜狗皮肤读不出来（文件可能不完整或是新的格式）」，不再说是加密的。
- 主题的 **信息** 写出它需要的最低版本（需要 0.6.0 以后的版本时，如「主题格式 4.0，需要 0.6.3 或更新的版本」）。
- 主题的按键可以加 **贴纸**（画在键面上的图，可以顶替字），图标可以用 PNG、WebP 的位图图标，深色版可以另有一张背景图，网页制作页里都能直接改；保存时自动写上需要的最低版本，用了这些或宠物时是 0.6.3，旧版 App 导入时提示要更新，不会画坏。
- 0.4 及更早的版本不能再直接升级到这一版：先覆盖安装 0.6.2，弹出键盘打几个字、停一下，再装这一版。直接升级的话，码表里存的词等会丢掉，也没有提示。
- 0.6.0 测试版里改过的长按和滑动不再带过来：回到从 0.5 带过来的设置，没有的用预设；测试版里清空过的列表也不再是关着的。0.6.0 正式版及以后改的照旧都在。
- 网页上 0.6.0 之前的主题制作页（原来顶栏的 **旧版**）去掉了。它做的 3.0 主题 App 照样能导入，也能在现在的制作页用 **打开文件…** 打开接着改。
- 纯数字、小数、能填负数、数字密码这些框都用完整的数字键盘（和点 123 打开的一样），不再按框说的类型去掉 `-`、`.` 等键：框说的常和它收的不一样，比如记账应用的金额框说是小数，却能填负数，原来打不出 `-`。框不收的键点了由框自己滤掉。电话、日期时间框照旧是自己的符号键。导入过的数字键盘布局里写着这几种框的（`pads=` 的 `digits`、`signed`、`decimal`、`signed-decimal`）照样能读、能导入，算作完整的那种；布局编辑器的示例「大按键数字键盘」加了 `-` 键：导入过旧版这个示例的，重新导入新版，能填负数的框才打得出 `-`。导入数字键盘布局时，完整的那种缺 `-` 或 `.` 会提示；写着上面那几种框的键（`when="pad=decimal"` 等）不再显示，网页编辑器里会提示。
- 导入自定义键盘布局只拦读不出、排不下、超出上限、不安全的；缺 ⌫、回车、返回、地球键、某个数字或字母、九键左列这些 App 自带那块有的键，改成在要注意的地方说一句缺了会怎样（「没有 ⌫：删不了字……」「没有数字键 0」），照样导入、照样画出来，从备份恢复也一样；分组键盘缺字母时照样用自己的分组。数字键盘上有键打出字母的也提醒一句。符号面板、九键左列的位置按 `kind=` 找，`id` 随便起；没有那个位置时那一块不显示。网页布局编辑器保存这样的布局时写 `min-app="0.6.3"`。替换正在用的布局、新的这版某个输入法用不了时，确认框里说一句，导入后那个输入法换回 App 自带的键盘。主题包里带的键盘布局（导入主题时放进 外观 → 布局 的那几块）也按这个规矩：缺键的照样转（数字键盘也是），导入确认里列出每块缺了什么。已经装着、转过的主题不重转，重新导入就会；从 0.6.0 直接升级或恢复 0.6.1 以前的备份时，缺 ⌫、回车、地球键、数字这类、0.6.0 本来不用（画的是 App 自带的）的那块只放进 布局 页，不换成输入法正在用的键盘，也不进键盘选单。
- 语音打出词库里的常见词（「莉莉」），你删掉重打成同音的「丽丽」，现在也问「让语音记住『丽丽』？」；你的词（手动加的、点了 **记住** 的、打字学成的）也可能换掉同音的常见词（见上）。
- 九键、14 键、18 键双拼每按一个键更快：0.6.1 起这几种键盘把单个键也当声母读（读你打过的词），每键慢了不少，现在编码行和候选的计算少做了大部分重复的工作，候选和以前完全一样。
- 注音键盘打不打声调学的是同一份：带声调选过两次的词，不带声调打也排第一，反过来也一样；打了声调时，学到的第一和固定的词只在声调对得上时才提前（在 ㄇㄚ 下选惯了「马」，打 ㄇㄚˉ 第一个还是「妈」）。0.6.3 以前带着声调学到的顺序和固定不再起作用，要重新学，已学条目里旧的带声调固定标成「旧记录，已不起作用」。
- 新快捷键 **选中至文首** 和 **选中至文尾**，能设在任意键的上滑或下滑：从光标选到整个输入框的开头、结尾（和 |< >| 到的同一处）；已有选区时留着离那头远的一端接着选过去。
- 新快捷键 **切输入法** 和 **选输入法**，能设在任意键的上滑或下滑：切输入法和点地球键一样，这样关掉 **显示语言切换键** 也能换输入法；选输入法像编辑菜单那样弹出一排启用的输入法（最后一格 **更多…** 打开输入法选择框），左右挪选、松开就换，滑出直接松开是地球键会换到的那个。
- 关于页显示本机处理器和自动档在本机定成的档位（「中档 · 8 核（4 大）· 无 dotprod · 内核 MLAL」）。
- 手写高档不再在停笔后重排，和中档相同。
- 数字键盘的运算符从键变成列里的项，字号和颜色跟着变；主题里给 `+`、`,` 这些运算键单独设的样子不再起作用。

### 修复

- 手动加了叠字的词（「方方」），语音会把「芳芳」听成「方方方方」：叠字的热词接着自己又算了一次。现在只打一遍。
- 下滑弹出的编辑菜单难用：手指滑出后再往下多走一点（约 4 dp）菜单就没了，往上滑回键上反而会执行。现在下滑弹出的菜单（编辑菜单、选输入法）和上滑的反过来：接着往下走多远都不取消，往上滑回键上才取消，左右挪法和上滑一样；上滑的照旧。
- **已学条目** 里注音键盘上固定的词标成了「码表」，按键是空白：现在标「注音九键」「注音全键盘」，按键显示成注音符号（注音九键显示每个键上的那组符号），以前带着声调的显示声调符号。
- 在音节条或九键左边的拼音选择栏点定的音节和声母、九键连按和滑行定下的字母、注音九键长按选的符号，不按开着的模糊音读：开了 in ↔ ing，点 jing 不出「金」。现在照样按模糊音读，九键上 u ↔ v 也在这些地方起作用。
- 长按候选打开的词卡比弹窗高、上下滑过以后，点字的那几行、**上屏**、**复制**、返回都没反应。现在滑过也一点就开。
- 上滑、下滑设成只有一个字的文字（比如九键 1 键上滑「1」、空格上滑「0」），键角画得比别的键角小、细。现在和长按首选的键角一样大、一样粗，窄的键上放不下时照旧画成原来的样子。

### Main changes

- Voice input pauses music and videos playing in other apps, so they are not heard as speech: paused as the microphone opens and handed back once you finish, the apps usually going on by themselves. A call or an alarm while you speak ends the talk as if you had finished, what you said typed. **语音输入 → 说话时暂停播放** turns it off.
- 双拼 can show the keys pressed in the code row instead of the full pinyin: turn on **编码行显示双拼按键** in 双拼's settings (off by default) and 小鹤's `nihc` shows `ni hc`. On the full, 18, 14 and nine keys and with every scheme; on the 18, 14 and nine keys each key shows the letter it was read as (自然码's 6 4 4 5 on the nine keys shows `ni hk`), and Enter puts in those letters; the syllable bar and the nine keys' column show their syllables as keys too (自然码's sha as `ua`, the initial sh as `u`).
- The clipboard has **Favorites**: its panel has two pages, Recent and Favorites. Long-press an entry in Recent and pick **Favorite** to keep it: it does not count against the limit and clearing Recent leaves it. In Favorites, **Remove from favorites** (undoable) and **Move to top**. Pinned entries are favorites after the upgrade. Restoring a backup merges the favorites with the phone's, every one on the phone kept, sensitive ones too. With clipboard history off the favorites still work.
- 中英混输 on pinyin's nine, 14 and 18 keys: tap the keys of an English word's letters, as `474663` for iPhone or `9633474663` for 我的iPhone on the nine keys, under the same **中英混输** switch as the full keyboard, words learned in English included. The code row shows such a word in lower case, and Enter commits that (`iphone`).
- Voice now looks at the whole sentence before writing one of your homophones for what it heard: it replaces only where the sentence reads right, not every time it hears a word read alike. With 攻势 added, 「敌人的公式很猛」 is written 「敌人的攻势很猛」 while 「推导这个公式」 keeps 公式; words added by hand go in more readily than words learned from typing. Typed again as your word where voice left it, it asks 「以后总是把『公式』写成『攻势』？」 (where voice would write it, it asks to remember it, 「记住」): tap **总是换** and voice always writes the word; tap it in **用户词库 → 手动添加的词** and choose **取消语音总是换** (Stop always writing it in voice) to stop. A word with rare characters (a name like 徐竫) may not be written at first: type it again once and tap **总是换**.
- In a table (Wubi, Erbi, Wubi-Pinyin and the others), a word typed a character at a time is offered on the notice strip above the keys after a pause, as 「记住：汪小明 iije」. It is remembered only when tapped, under the code its rules give, and nothing is kept otherwise; the strip goes at the next key, a field change or the keyboard closing. A remembered word shows its date in the learned words, and **为什么排在这** names it remembered. A table's **忘掉学到的** forgets the order under that code alone, no longer what pinyin learned; **清掉最近** (clear recent) also deletes the words remembered in that time. A mistaken tap is undone on the strip, or deleted by long-pressing the candidate (**删除**) or in **用户词库 → 自动学到的词**. Each table's settings have **逐字打出后给出组词**, on by default.
- A new switch, **空格上屏联想词** (**通用输入**, off by default): the first word predicted after a commit is drawn as the first choice and Space puts it in, with no space after it.
- Candidates no longer jump after a pause: the same input always gives the same candidates.
- **性能档位** has a new **自动** (auto), now the default, set once from this device's processor, the choice saying which level it is here. Who never changed the level or chose high gets auto; to keep high, choose it again.
- Other input methods' skins come over more fully: a Baidu skin's key icons (colour pictures, a pressed picture or colour), letters drawn as pictures, text size and weight, mark colour, press shrink and dark background, and a Sogou skin's font. New: encrypted Sogou phone skins, iFlytek's `.it`, Trime themes written with `__include` and `__patch`, and, as a first step, Baidu's new-engine `.bda`. A skin's 26, nine, 18 and 14 keys can come too as layouts in **外观 → 布局** with **一起导入** ticked (unticked by default: the app's own keys; to type on one, turn it on there with **Use for…**). The web theme maker opens these skins as well (**打开文件…** or a drop on the page) and turns them into a theme to go on editing. A converted theme needs 0.6.3 where it uses one of these 0.6.3 things, else still 0.6.0, and imports on 0.6.0–0.6.2.
- A theme can carry a little pet, sitting in a corner of the keys or at the end of the candidate bar: it does a small move for letters, backspace, Return and space, and falls asleep when no key is pressed for a while. With 「键盘动效」 off it stands still. The web theme maker adds one to your own theme.
- The number pad looks like the nine keys now: a column of symbols on the left that scrolls (`+ - * /` in sight, `% , : ( ) #` further down), `=` right of 9, 0 under 8 and in line with the digits above, and no `,` or `=` on the bottom row.
- The scroll column left of the nine keys and the number pad can be changed: **按键字符和快捷键** has a **滑动列** card, its seven categories (nine keys, nine keys English, number pad, phone, date and time, address, email) each your own, with texts and commands (drawn as icons) added, deleted, dragged and put back; a phone or address field switches to its own category. Long-press an item of the column on the keyboard for a menu drawn as a system menu (icons and names, the menu staying when the finger lifts, an item run by a tap): **移到最前** (move to the front), **编辑这一列…** (the column's editor), **删除「。」** (naming the item it deletes); deleting and moving to the front are said above the keys with an undo for 3 seconds.
- Custom keyboard layouts and the web layout maker can hold a scroll column, vertical or horizontal (`<slot kind="scroll">`), its items from the seven categories above; a layout with one needs 0.6.3.
- 123 opened in a plain field stays on for the same app's next text field while the keyboard stays up (not an email, address or password field); the number pad has a lock, long-press **返回** (a small lock shows in its corner), that keeps it through hiding and showing the keyboard, let go by tapping 返回, the keyboard shown in another app's field, or 返回 long-pressed again and the keyboard hidden.
- **The keyboard choice lists only the imported layouts you turned on**: an input method's **Keyboard** and **⋯ → Keyboard** list the app's keyboards and the imported layouts turned on for that input method with a card's **Use for…** in **Look → Layouts** (or "Use it now" after importing a `.layout`). A theme's or a skin's layouts only go to the Layouts page, no longer listed nor switched to on their own: turn one on there with **Use for…**; a card's "Used for" names the input methods listing it. **After the upgrade** each input method keeps only the imported layout it is on (a theme's or your own alike); turn the others on again on the Layouts page. Upgrading straight from 0.6.0 or restoring a backup from before 0.6.1, the board switched to as in 0.6.1 is the one in use and stays listed. Importing a layout again keeps the input methods it is on, and "Not now" no longer turns back those using it.

### Smaller changes

- Wubi and Wubi-Pinyin have ⇧ again where the 拼 key was. Wubi still looks pinyin up behind z; Wubi-Pinyin types pinyin directly and has no lookup. Erbi, Cangjie and Ziranma keep the 拼 key. Theme packs made earlier (installed, restored or imported again) draw it the same way.
- The pinyin field of the add-word dialog says that the tables type the word too, with its code worked out.
- Importing a 手心 (`.sxi`), Gboard, 仓 (`.cskin`) or APK theme, or a Sogou DIY skin, says which it is and that it is not supported yet, no longer that only theme files import; a Sogou skin that cannot be read says 「这个搜狗皮肤读不出来（文件可能不完整或是新的格式）」 instead of calling it encrypted.
- A theme's **信息** names the app version it needs where that is past 0.6.0 (「主题格式 4.0，需要 0.6.3 或更新的版本」).
- A theme's keys can have a **贴纸** (sticker, a picture on the face that can stand for the letter), its icons can be PNG or WebP pictures, and its dark version a background picture of its own, all edited on the web theme maker; saving writes the lowest app version needed, 0.6.3 with these or a pet, so an older app asks to be updated instead of drawing it wrong.
- 0.4 and earlier no longer upgrade straight to this release: install 0.6.2 over it first, type a few characters on its keyboard and pause, then install this one. Upgraded directly, the phrases saved in the tables, among others, are lost without a word.
- Long press and swipe lists edited in the 0.6.0 betas are no longer carried over: they go back to what 0.5 left, or else the presets, and a list emptied in a beta is no longer turned off. Edits from 0.6.0 on stay.
- The theme maker of before 0.6.0 (**旧版** in the top bar) is gone. The 3.0 themes it made still import into the app, and the current maker's **打开文件…** opens them to go on editing.
- Number, decimal, signed and numeric password fields all get the full number pad (the one 123 opens) instead of one trimmed to the field's declared type: what a field declares is often not what it takes (a bookkeeping app's amount, declared decimal, takes a minus, which could not be typed). A key the field refuses is dropped by the field. Phone and date-time fields keep their own signs. Imported number layouts naming those fields (`digits`, `signed`, `decimal`, `signed-decimal` in `pads=`) still read and import, as for the full pad; the layout maker's 大按键数字键盘 example gains a `-` key: whoever imported the old one imports the new one again for a minus in signed fields. Importing a number layout whose full pad lacks `-` or `.` says so; a key written for those fields (`when="pad=decimal"` and the like) no longer shows, and the web maker says so.
- Importing a custom keyboard layout refuses only what cannot be read or laid out, goes past a limit or is unsafe; a layout lacking a key the app's board has (⌫, Return, back, the globe key, a digit or a letter, the nine keys' left column) is told in the notes, each with what it costs (「没有 ⌫：删不了字……」, 「没有数字键 0」), and imported and drawn as it is, from a backup too; a grouped one lacking letters keeps its own groups. A number layout with a key typing letters is told too. The symbol panel's and the nine keys' places are found by `kind=`, the `id` any; a place the layout has not is not shown. The web layout maker saves such a layout with `min-app="0.6.3"`. Replacing a layout in use with a version an input method cannot use says so in the confirmation, and that input method goes back to the app's own board after the import. A theme pack's layouts (the boards an imported theme puts in 外观 → 布局) follow the same rule: one lacking keys is converted all the same (a number pad too), and the confirmation lists what each lacks. A theme installed and converted earlier is not converted again until imported again; upgrading straight from 0.6.0 or restoring a backup from before 0.6.1, a board lacking ⌫, Return, the globe key, a digit or the like that 0.6.0 did not use (drawing the app's own) only goes into the Layouts page: it neither replaces the board an input method uses nor is listed in its keyboard choice.
- A common dictionary word voice wrote (莉莉), deleted and typed again as a homophone (丽丽), is now asked about too (「让语音记住『丽丽』？」), and the user's words (added by hand or **记住**, or learned from typing) may now replace a common homophone in voice too (see above).
- 双拼 on the nine, 14 and 18 keys is quicker a key: since 0.6.1 those keyboards also read a key alone as an initial (for words you typed), which made each key much slower; the code row and the candidates now skip most of the work repeated from key to key, the candidates exactly as before.
- The zhuyin keyboards learn a word as one whether its tones are typed or not: picked twice with tones, it is first without them too, and the other way round; with a tone typed, a learned first or pinned word comes forward only where the tone agrees (马 picked under ㄇㄚ, ㄇㄚˉ still gives 妈 first). Orders and pins learned with tones before 0.6.3 no longer apply and are learned anew; in **已学条目** an old toned pin is marked 「旧记录，已不起作用」.
- Two new shortcuts for any key's swipe, **选中至文首** and **选中至文尾**: select from the cursor to the start or the end of the whole field (where |< and >| go); with text selected, its end farther from that edge stays and the selection reaches the edge.
- Two new shortcuts for any key's swipe: **切输入法** does what a tap of the globe key does, so input methods still switch with **显示语言切换键** off; **选输入法** pops a row of the enabled input methods where the edit menu goes (its last cell, **更多…**, opens the input method picker), picked by sliding left or right and switched to on release, the one the globe would go to under the finger.
- The about page shows this device's processor and the level Auto picks here (「中档 · 8 核（4 大）· 无 dotprod · 内核 MLAL」).
- Handwriting at the high level no longer reorders after the pen stops: it is the same as medium.
- The number pad's operators are items of the column now, not keys, in its size and colour; a theme's own style for an operator key such as `+` or `,` no longer applies.

### Fixes

- With a reduplicated word added (方方), voice wrote 芳芳 as 方方方方: the hotword counted again right after itself. It is written once now.
- The edit menu a swipe down opened was hard to use: a few more dp down after it opened took it away, and sliding back up onto the key ran the cell instead. A menu a swipe down opens (the edit menu, 选输入法) now mirrors the swipe-up one: going on down never cancels it, back up onto the key does, and left and right pick as on a swipe up; the swipe-up menus are unchanged.
- In **已学条目**, a word pinned on a zhuyin keyboard was labelled 「码表」 with blank keys: it now says 注音九键 or 注音全键盘 and shows its keys in zhuyin (each 注音九键 key as its group of symbols), an older code's tones as their marks.
- A syllable or initial picked in the syllable bar or the nine keys' pinyin column, letters typed by 连按 or a glide on the nine keys, and a symbol long-pressed on 注音九键 did not read the fuzzy pairs on: with in ↔ ing, picking jing gave no 金. They read them now, and on the nine keys u ↔ v applies there too.
- After scrolling a word card taller than its popup (long-press a candidate), its characters' rows, **上屏**, **复制** and back did nothing when tapped. They open at the first tap now.
- A swipe set to a text of one character (1 up on the nine keys' 1, 0 up on the space bar) drew its corner smaller and thinner than the other corners. It is drawn as large and bold as a long-press first now, as before where a narrow key has no room.

---

## 0.6.2（2026-11-18）

### 修复

- 笔画筛选后点候选，偶尔上屏的是别的词（比如点「好看」上了「估计」，上的词可能连笔画都不符）：画完笔画停一下，高档会把候选再精挑一遍、重新排序，排序变在第一页之后时，筛出来的候选还记着旧的位置，点下去按旧位置取词。现在候选重排后会重新筛，点候选时也按字核对，对不上就按字重新找，找不到就不上屏。0.6.1 起就有，和键盘布局无关。

### Fixes

- After a stroke filter, a tapped candidate sometimes committed another word (tapping 好看 committed 估计, a word the strokes do not even keep): at a pause the high performance level picks again among the candidates and reorders them, and where that reorder fell past the first page, the filtered candidates still pointed at the old places. The filter now looks through the candidates again after a reorder, and a tap checks the word itself, finding it again where it moved and committing nothing when it is gone. In since 0.6.1, with any keyboard layout.

---

## 0.6.1（2026-11-17）

### 主要变化

- **键的上滑、下滑能设成笔画**：**按键字符和快捷键** 里的命令多了 **笔画：横 / 竖 / 撇 / 点 / 折**（键上画 一丨丿丶乛），打着拼音时滑这个键就发出这一笔筛候选，和在键上画一笔一样（比如九键把 1 到 5 的上滑设成五种笔画）。不用选 **在键上划 → 笔画筛选** 也能用，快打时的短划就不会被当成笔画；没打字时滑了什么也不打。退回 0.6.0 时设了笔画的槽回到预设，别的槽照旧。
- **长按和上下滑的文字能用日期时间变量**：**按键字符和快捷键** 里添加字符时勾输入框旁的 **使用变量**，整段（如 `$month月$day日`）算一项，和自定义短语同一张变量表（`$year`、`${minute}`，`$$` 打出 `$`）；长按弹出、键角显示今天的值，选了打出选的那一刻的值。上滑、下滑的文字也能勾。编辑处有 **插入变量** 列表、「现在打出：…」预览，写错的名字标红说会被去掉；这样的项键帽下写「变量」。不勾的照原样打出。
- **长按里的标点能不转中文标点**：长按列表里的英文标点（比如逗号键的 `.`）开 **不转中文标点**（按钮排的开关，或添加时勾输入框旁的勾选框）后，中文标点下也照原样画、原样打出 `.`，打着拼音时先上屏候选；键帽下写「原样」。只对中文标点会转的英文标点（含标点设置里自己加的）有；英文输入法不受影响。
- 退回 0.6.0：只要有一项长按带「变量」或「原样」，0.6.0 里**所有键**的长按都按自带的，不只是带标记的那几个（它认不出整份长按设置；不坏、不覆盖，升级回来都还在）；用了变量的上下滑文字槽在 0.6.0 里回到预设，别的槽照旧，**但在 0.6.0 里改过任何一个滑槽后，升级回来那个槽也是预设**。
- **笔画筛选更分得清点按和笔画，画完第一页就有单字**：打着拼音时，手指离按下的地方划得不到 **笔画筛选灵敏度**（**通用输入** 新增：高 20dp、中 24dp（默认）、低 28dp）就算点了按下的那个键，点在键边上滑出键外也一样，不再当成一笔或什么也不打；手指划出 12dp（哪个方向都一样）就开始画，慢慢画也不会变成长按，线过了这段距离才画出来。画了笔画后，第一个候选不动，紧跟着放几个单字（**首页至少几个单字**，**通用输入** 新增：关或 1–5，默认 2），被挪开的词按原来的次序排在后面：打一整句再画一笔时，要的字不再排在很多词后面。选了笔画筛选、或有键的滑动设成笔画时才显示这两项（灵敏度只在笔画筛选时）。
- **展开的候选上也能画笔画**：打着拼音点 ⌄ 展开所有候选后，在候选区任何地方画一笔，和在键上画一样筛候选，这一页留着显示筛完的，可以接着画。这时上下拖不再翻页，用右边的 ↑ ↓ 翻（鼠标滚轮、触控板照旧能翻）；点候选照旧选它，长按照旧弹出菜单；划出一点但没到 **笔画筛选灵敏度** 就抬手，什么也不发生，不会选上候选。筛完一个都没有时这一页留着，用右边的 ⌫ 撤回这一笔。读屏的触摸浏览开着时不画；注音键盘（键上本来不画笔画）下也不画。头 3 次展开时键盘上方的提示条说一声「这里划笔画，翻页用右边 ↑↓」，停 2 秒。
- 语音打错的词改对以后问一句要不要记住：把语音写错的词（「徐静」）整个删掉、用拼音或手写重打成读音一样的字（「徐婧」），键盘上方问「让语音记住『徐婧』？」，点 **记住** 才加进用户词库（读音按你打的拼音），下次语音就写对；不点就什么都不记，3 秒或接着打字就消失。只改一个字时第一次提示怎么让语音记住。用户词库页顶新开关 **改语音的字后问是否记住**（默认开）。语音打的字只在内存里跟着看，离开输入框就丢掉；密码框、不记录的框里不跟。
- **编码行** 多了 **输入框里（实验性）**（设置 → 外观 → 大小与样式）：拼音带着下划线直接出现在输入框里，选了字才换成字，键盘上方不再有拼音条。应用这时能看到你正在打的拼音（搜索框会按拼音搜，按发送键发出去的就是拼音）；转屏、点另一个输入框、切到别的应用时，拼音可能留在原来的框里变成普通文字，要自己删掉。密码、数字、终端一类的框，和会改写你打的字、每打一个字就重开输入的应用，拼音仍在键盘上方。选它时先弹说明，点确定才改；默认仍是浮在键盘上方。
- **生僻字屏蔽**（**词库与短语 → 生僻字屏蔽**，默认关）：不想在候选里看到的生僻字一次挡掉，所有中文输入法的候选、联想、整句、手写、笔画查字、拆字、滑行和语音结果里都不出现，含它的词也不出。按《通用规范汉字表》分四组：三级字、繁体字、其它表外字、扩展区；一级、二级常用字永远不挡。打开后默认只挡扩展区（扩展 B 及以后），常用的字词一个不少；每组可以整组挡，也可以在网格里一个个挡、放行（按住拖动连选，能撤销），能按拼音搜、粘贴一个字定位。你的词里有挡掉的字时不给出但不删，用户词库里标着「含屏蔽的字」，点一下就能放行。跟着「备份全部」走，恢复一份没有它的备份后回到关。
- 优化了双拼的简拼。
- **长按任何中文候选，菜单最上面一行是它的读音**，点开看字卡或词卡（8 个字以内；更长的只显示读音）：词卡有整个词的拼音和注音、每个字的读音、部首和笔画，点一个字看它的完整字卡（多音字在这个词里的读音排第一），点字、返回时卡在同一个弹窗里一下换好，不闪也不从候选重新长出来。以前只有手写、拆字和笔画查字的字有字卡。在不学习的输入框（无痕模式等）里长按只出读音和卡，没有菜单项。
- **手写并入工具栏**：工具栏右边新的 **手写** 按钮（新装时钉在常驻区：表情、手写、语音、收起；从 0.6.0 升级、改过工具栏按钮的，也加在右边表情后面），点一下就在当前键盘的字母上写字，字母变淡、按钮亮起；再点一下关掉。拼音（全拼、双拼，各种键盘）、五笔等码表、注音的键盘上都能写，英文和密码框里不能写（按钮留在原处、变灰）。开着时字母区（字母键、Shift、键之间的缝）只写字，点一下是一个点；⌫、空格、标点、回车照常是键；打字时候选栏 ⌄ 左边也有亮着的手写按钮，点它关掉。开关记着，换输入框、换输入法、重启都还开着。停笔时间挪到 **通用输入** 的「手写」一节。输入法列表里不再有「手写」，**在键上划** 也去掉了「键盘手写」（只剩滑行输入、笔画筛选）：原来把手写放在第一个的，升级后换成拼音、手写开着；放在别处或用键盘手写的，按钮钉上、关着；都提示一次。0.6.0 的备份恢复后也一样。
- **折叠屏展开、平板竖拿算横屏**：屏幕宽 600 dp 以上，横拿竖拿都按横屏排：用横屏那份键盘高度、间距、候选栏高度和展开候选列数，主题的横屏样式和横屏裁剪的背景图；展开竖拿和转过来一样高（见下一条）。升级后折叠屏展开、平板竖拿时用 **横屏键盘样式**，没设过时分体，不想要就选普通；上滑、下滑图标位置选「底部」「顶部」的改画在角上，长按字卡读音显示 3 行后滚动，都和手机横拿一样。折叠屏外屏、手机竖拿不变。折叠、展开时键盘马上按新屏重排。**按键字符和快捷键** 里「画不下」的灰字说两种拿法时改叫「竖拿…，横拿…」（以前是竖屏、横屏）。
- **横屏键盘按每行按键的高度定，并给应用留出地方**：横屏（含折叠屏展开、平板竖拿）的键盘高度不再按屏幕的百分比，而是每行按键的高度：手机「标准」每行 48 dp（常见手机三键导航时和以前一样），平板和折叠屏内屏「标准」每行 56 dp（以前 80–100 dp，变矮约三成，应用多出 100 多 dp），横拿竖拿一样高；五档依次是手机 34/41/48/54/59 dp、大屏 48/52/56/60/64 dp。原来「键盘最多占屏幕约七成」改成「键盘上方至少给应用留 120 dp」：手势导航、小屏上横屏的按键会压矮，输入框露得出来；按键每行最矮 36 dp（注音这类 5 行的按 5 行算），压到这里还不够时应用那块少一些。设置里显示的档不变；主题里的横屏高度也按同一张表理解（49 就是标准）。悬浮键盘大小和 0.6.0 一样。剪贴板空着时的图标在矮的键盘上变小，提示字不再被截掉。降级回 0.6.0 回到原来的高度。
- **竖屏、横屏键盘样式**：**分体键盘**、**单手模式**、**悬浮键盘** 三项合成 **竖屏键盘样式** 和 **横屏键盘样式**（设置 → 外观 → 大小与样式），各从 **普通**、**分体**、**悬浮**、**单手** 里选一种，竖拿横拿各记各的：比如竖着普通、横过来悬浮。在键盘上（工具栏 **⋯**、工具栏按钮、拖动条）切换悬浮、单手，只改当时那个方向的；悬浮拖回底部、退出单手，回到原来的普通或分体（横屏分体时悬浮再放回，还是分体）。横屏分体时也能用单手。打着拼音时换样式，拼音和候选都还在。横屏没设过时，屏幕宽 600 dp 以上分体，不到就普通。升级后竖拿横拿的样子和 0.6.0 一样，只有一种例外：开着单手模式、分体键盘是「屏幕够宽时」，横拿时屏宽又不到 600 dp 的手机（Android 14 及以下带三个按钮的导航栏），横拿时是普通，不再单手。单手旁边的斜箭头改叫「退出单手模式」。退回 0.6.0 时用升级前 0.6.0 的设置；在 0.6.0 里改了再升回来，用的是退回前 0.6.1 的样式。
- **按偏的键看点在哪儿**（**纠正错拼和按偏的键**，默认开）：点在一个键的边上、靠着旁边哪个键，就也按那个键读，点在键的中间不改；按原样也拼得成的（`ta` 的 `t` 点在靠 `y` 的边上）也认，点得越靠边越靠前，全拼和注音全键盘除外（只认拼不成的）；每种键盘纠得多宽，都按「点在键中间一带打的句子一句也不改错」定（模拟：σ 0.15 的手，约一千句 × 6 跑，0 句变错）。以前只有全拼认按偏，而且只认拼不成的；现在双拼（全键盘和 18 键、14 键、九键）、九键、拼音 14 键和 18 键也认，编码行上显示纠正后的拼音，注音全键盘（大千）和注音九键也认（声调键不算邻键；注音九键只在按原样拼不成时才认）；双拼的分组键盘只纠按偏的键，j、q、x、y 后的 u 按成 ü 的键照旧只在全键盘上认。一串声母（`nkwl`、首字全码后面声母）不再被读成按偏。实体键盘没有落点，全拼照旧只认拼不成的，也不再把一串声母读成按偏，代价是按偏一处时首选对的从 51.9% 降到 44.1%（按偏后成了一串声母的不再纠）。按偏读出来的词按纠正后的键学（置顶也是）：`nihso` 选了「你好」学到的是 `nihao`，同样打偏时不再因此提前。
- **英文按偏的键也看点在哪儿**：全键盘英文按偏一个键，不再按一张固定的相邻键表算，改看落点：点在键靠着旁边哪个键的边上，更可能当成那个键、改成那个词，点在键的正中就很少当成按偏（实体键盘没有落点，照旧按相邻键）。九键英文以前不认按偏，现在点在数字键贴着旁边键的边上（离边 1/10 键宽以内），也按那个键猜词（when 的 4 点到 5 靠 4 的边上，`9536` 仍给出 when）；按原样就对得上词的，按偏的词通常不给。模拟（english.txt 19669 个词，手的散布 σ 为键宽的 0.2）：全键盘每个词按偏一个键时上屏对的从 80.2% 升到 82.7%，按准打的错词从 87 个减到 71 个（改对 26 个、新错 10 个，如 rammy 改成 army）；九键每个词按偏一个键时从 0% 到 72.9%，按准打的词一个也没变。滑行输入不变。
- **码表也纠按偏的键，只在接不上时**（五笔、仓颉、自然码、二笔、五笔拼音；同一个开关 **纠正错拼和按偏的键**）：按在键的边上、按原样打下去会成空码（没有以它开头的编码）时，改按旁边接得上的键读，编码栏显示改过的键；要把显示的第一个字顶上屏的键（打完简码，或打到想要的字排第一），只在按得更靠边、而且旁边那个键打出的首选是别的字、又不比要顶出的字少见时才改读。按原样有字的编码从来不改，点在键中间不改；五笔拼音只改读成五笔编码。改读过的编码只剩一个字、按原样本会自己上屏时，不马上上屏，先让你看到，接着按一个接不上的键时把它顶上屏（仓颉、二笔也这样），也可以按空格或选字；改读出的字也会学到。模拟打字（按偏一个键，测试那一半，手偏 σ 0.2）：按偏成空码的字，仓颉改对 1890/5161（改错 38），二笔 234/992（改错 16），五笔 126/787、五笔拼音 122/821、自然码 123/1199（这三个读邻键几乎都要顶字，只在靠边时才改）；点在键中间打的字（手偏 σ 0.15，整码或打到首选、三个种子、两半、五个码表，共 28 万字）一个也没被改，手更偏时（σ 0.2、0.3，五笔、五笔拼音、自然码共 31 万字）改了 9 个。
- **悬浮键盘能调大小**：按住拖动条左端的新按钮（斜双箭头，指着当时变大的方向）往外拖变大、往里拖变小，右边的一个角不动（停在屏幕底部时是右下角，键盘往上长）；键、键上的字、角上的小字和圆角按同一比例变，键的形状不变，工具栏、候选栏只变宽，高度和候选字号不变。最小 260 dp 宽，最大到停靠键盘那么宽或屏幕高度放得下为止，碰到屏幕边停住，到头振一下。大小和位置竖屏、横屏各记各的，放回底部再悬浮还是这个大小；没调过的和 0.6.0 一样大，升级后竖屏、横屏都先停在 0.6.0 最后停的地方。读屏时按钮叫「调整悬浮键盘大小」，有 **放大**、**缩小** 两个操作。主题能用 `floating-resize` 换它的图标（往左上长时左右翻过来画）。右边放回底部的按钮换成往下到底的箭头，不再是斜箭头。退回 0.6.0 时用回 0.6.0 的大小和升级前最后停的位置。
- **设置里的搜索能搜选项、按键命令和别的叫法**：搜「笔画筛选」第一条就是 **在键上划** 的那个选项（下面写「· 选项」，点了跳到那一行闪一下，不替你改）；搜「复制」「横竖撇点折」能找到上滑下滑能设的命令，点了打开 **按键字符和快捷键**，底部提示怎么设；「震动」「夜间模式」「罕见字」这些常见叫法也找得到对应的设置（写「· 也叫 …」）；首页每行下面那句说明里的词也算；**界面语言** 也能搜到。结果按和查询多接近排：完全一样的最前，其次开头一样或别名一样，再其次名字里有，最后只在说明里有；同一档名字短的在前。还没添加的输入法的选项写「· 未添加」。全角字母数字当半角搜。手画的页上的东西也搜得到：按键字符和快捷键的每块键盘和按钮、生僻字屏蔽的开关和四组、快速输入的内置表、内置主题的名字、词库与短语和资源包等页上的每一行，点了打开那一页、换到那块键盘或回到那几张卡片、那一项闪一下；↶ 和 ⋮ 里的项写着它在哪。
- **导入自己的键盘布局**（第一步）：**外观** 新的第三页 **布局** 按字母键盘、数字键盘、符号面板列出 App 自带的布局和导入的布局，卡片按当前主题画出按键，点一下在上方预览。右下角 **+** 可以导入 `.layout` 布局文件，或用浏览器打开网页上的布局编辑器；导入前先检查，不合格的列出前 5 处问题（哪一行、什么问题），合格的显示预览、作者、版本、能用在哪、要注意的地方和会直接打出写好文字的键，确认后才存下，同一个 id 的替换旧的。长按导入的布局可以看信息、导出成 `.layout`、删除。导入的布局随 **备份全部** 备份、恢复时和手机上的合并。导入的字母键盘布局能用来打字（第二步）：拼音、双拼、英文的 **键盘** 和 **⋯ → 键盘** 里接着列出能用的（「17 键（自定义）」），五笔等码表在有带 `;`、`*` 键的布局时多出 **键盘** 一项；导入后问一句要不要现在就用，点卡片有 **用在…** 勾选，卡片下写「用在：拼音、英文」；删掉正在用的布局，那个输入法换回它改自的键盘（确认框里写清楚）；文件不见或读不出时设置不改，先画改自的键盘，选项里写「读不出，暂用 18 键」。分组键盘也能用：分组和 18 键或 14 键一样、只换了键的位置的（每个键的字母和键内先后不变），拼音、双拼都照 18 键、14 键打，学到的顺序和 App 自带的通用；分组不一样的（比如 17 键）拼音按它自己的分组打。**按键字符和快捷键** 里每块在用的字母布局多一张卡片；布局里用了 App 自带键名字的键就是 App 的那个键，长按、键角、滑动跟自带的同名键走（键帽下写「共用」），布局里给它另写的不起作用，导入时提醒。数字键盘、符号面板也能换成导入的布局（第三步，所有输入法共用一个）：点它们那段的卡片有 **数字键盘用这个 / 符号面板用这个**（点 App 自带的那张换回），导入后问要不要现在就用；数字键盘布局只管它写的那几种（`pads=`，没写就只管 123 打开的那块），电话框、小数框等其余的照样用 App 自带的；删掉正在用的就换回内置的，读不出时先画内置的。字母键和空格不能放 App 自带键盘同一个键上没有的命令（切换输入法、选择文字等），打出的文字里不能有换行、Tab 和看不见的字符。
- **主题带的键盘布局放进 外观 → 布局**：主题包里的 26 键、14 键、18 键、九键、数字键盘、符号面板不再顶替 App 自带的那块，而是变成布局列表里的布局（「主题名 · 布局名」），和自己导入的一样选、用、导出、删除，删主题不删它们。导入主题时确认框列出它带的布局，**一起导入** 默认勾着，不勾就只导入主题；同一个主题导入新版，列表里的跟着更新。**升级后**：已经装着的主题带的这几块放进列表，正在用这个主题、选着被它顶替的那块键盘的输入法换成用它，看到的和 0.6.0 一样，提示一次「主题「薄荷」带的17 键已放进 外观 → 布局，拼音正在用」；双拼用不了分组不同的 17 键这类布局，照旧是自带的 18 键（0.6.0 里也是这样画的）；浅色、深色主题带了同一块时用当时显示的那个，另一个只进列表。恢复 0.6.1 以前做的备份也这样。注音键盘、表情面板等照旧由主题顶替。
- **网页上做键盘布局**：[键盘布局页](https://sraw.github.io/youmo-ime/theme-maker/layout/)（主题制作页顶栏的 **键盘布局**）从 App 自带的 26 键、14 键、18 键、九键、数字键盘、符号面板，或三个示例（**17 键**：H 和 JK 并成一个键；**AZERTY**：法语字母排法，拼音、双拼、英文、码表都能用；**大按键数字键盘**：一行四个键、回车竖跨两行）开始，拖键、改宽、合并分组键、改每个键打什么，按 App 导入时的规则检查，存成 `.layout` 导入 App；页面有 **帮助**，格式见[布局格式参考](docs/layout-format.md)。主题制作页的预览也能 **打开 .layout…**，看主题画在自己的布局上的样子；反过来布局页也能打开 `.theme`，预览按这个主题画，也能从它带的布局开始改。

### 小改动

- **拼音 18 键看点在键的哪一半**：两个字母的键（WE、RT、IO、SD、FG、JK、XC、BN）和 14 键一样，点在左半边优先读成左边的字母、右半边读成右边的（你教过的顺序照旧在前）；按偏到旁边两个字母的键上时，也看落在那个键的哪一半。一个字母的键不分，双拼 18 键不分。模拟（983 句，测试那一半）：照着字母所在的半边点，首选对的从 67.0% 到 69.5%（30 句变对、5 句变错）；不看半边、总点在键中间时，点在中间一带（σ 0.15）首选对的从 66.4% 降到 66.1%（5823 句里 52 句变错、35 句变对），手更散（σ 0.2）时降 0.1–0.7 个百分点。从 0.6.0 的 18 键布局改出来的自定义布局（比如主题网页「薄荷」例子做的主题）每个键都带着 `lean="off"`，在那里 18 键照旧不看落点，要看的话在布局里删掉 `lean="off"`。
- **语音包**：仍是 0.6.0 的语音包 v2，从 0.6.0 升级不用重新导入。测试版装过语音包 v3 的，v3 还能用；要换回 v2，在 **设置 → 资源包** 导入 0.6.0 的 `youmo-voice-v2.youmopack`，问要不要替换时点 **替换**。语音整理模型的训练用了只许非商业使用的数据，所以语音包单独授权、仅供非商业使用（CC BY-NC-SA 4.0），应用代码的许可不变；用了哪些数据写在许可页和 README「许可与数据」。
- 语音不再偏向说了一半的热词：语音包里有很多以「酒店」开头的词（酒店管理、酒店预订……），一段话停在「酒店」上时，以前也算着这些词的加分，「九键」常被写成「酒店」。现在没说完的词不加分：在用户词库里手动加了「九键」后，测试录音（合成的 396 句「切换到九键」一类）写对的从 283 句增到 306 句，打过「九键」的从 67 句增到 97 句；只说「酒店」「订一个酒店」的 134 句里，加了「九键」时写成「酒店」的从 130 句变成 127 句。六组标准录音的识别错字率从 6.96% 降到 6.88%（fleurs 一组从 4.65% 到 4.68%，在波动之内），写出的错字率没有一组变差。
- **数字键盘和九键同一副格子**：从九键点 123，1–9、⌫（挪到右上角）、回车都在原位不动；底行左边两格和字母键盘一样是 **符**、**返回**（返回在 123 的位置），原来的 ABC、!?# 换成这两个。原来在右上角的 `/`（电话的数字键盘是 `-`）挪到 9 右边。数字密码、小数、带负号、日期时间这些框的数字键盘，用不上的位置不再画成空白键，直接空着，露出键盘底色（点了照旧没反应）。主题自带数字键盘、符号面板布局的，照主题写的位置。
- **符号面板** 底行第二格是 **123**（字和灰底同字母键盘的 123），锁挪到第三格；读屏念「123」（以前念「数字键盘」）。
- 数字键盘、表情、颜文字面板上回字母键盘的键都写 **返回**（以前写 ABC），和符号面板一样，读屏也念「返回」。
- **设置里三处改成卡片**：**生僻字屏蔽** 一进页是四张卡片，两列两行，默认屏蔽的 **扩展区** 排第一（一打开开关它就写着挡了多少字），然后三级字、繁体字、其它表外字；每张写着这一组是什么和几个样字，下面一条勾选条整组挡或放行，写「已屏蔽 N/总数」。点卡片进去才是这一组的字（顶上那条勾选条滚动时不走），返回回到卡片；标题栏的 ↶ 撤回上一步（存过以后，比如转屏，就撤不了）。开关关着时只有勾选条变淡，卡片照样能进去看。**按键字符和快捷键** 顶上的八个键盘排成两行卡片（横屏一行），不用左右滑找，改过键的卡片右上角写改了几个键；功能键 12 个四个一行，一屏看全；**撤销** 挪到标题栏的 ↶，**全部恢复默认** 在右上角菜单；多选时每张键盘卡片下面多一条勾选条，整块键盘全选或全不选。点一个键弹出的编辑框分成 **长按菜单**、**上滑**、**下滑** 三张卡片，一次展开一张，收起的写着现在设的是什么（「长按首选 @」「命令：全选」），三个标题和 **确定** 一直在屏幕里；确定时哪张有错就自动展开哪张；横屏和键盘弹出时三张先都收起，整块一起滚。
- 符号面板：还没在左边点过分类时，用过符号就打开在「最近」，没用过打开在「常用」；点过分类以后打开上次点的，重启后也记得。「英文」一栏去掉了开头的 1–0 十个数字，补上了英文的 `,` `.`，图标从「1?#」改成「!?#」。
- 从备份恢复选了条目极多（超过 10 万个）的 zip 时马上提示不是本应用的备份；以前要先「加载中」半分钟左右。误选了照片、视频或残缺的 zip 也马上提示「这个文件不是本应用的备份」，不再先把整个文件复制一遍。
- 上滑图标位置、下滑图标位置多了「顶部」：画在键的上边中间，字母不挪；横屏、紧凑时改画在角上：先挑上边的角（右上、左上），再挑下边的；一个顶部一个底部时顶部的在右上、底部的在右下。画在上、下边中间的文字只占两个角标记中间，放不下就缩短，不会和角上的小字连在一起。
- 联想时候选栏最右边多了 ×：点了只收起这一次的联想，「联想下一个词」设置不变。
- 长按弹出的项太长、窄屏上缩到最小字号也放不下时，末尾显示「…」，不再挤出格子；读屏照样念全文。
- 在拼音等键盘上手写的字，候选词注音标出全部读音（和原来的手写输入法一样）；语音改写记录里手写的字不再带上拼音的读音。
- 原来只给手写开的繁体，升级后带给顶替它的拼音；手写不在第一个时，手写的字跟着所在输入法的简繁。
- 给书写板配了笔迹颜色的主题照样能导入，键上手写用它的笔迹颜色（和按键颜色对比不够时用按键文字的颜色）；书写板的其它样式、`@im=handwriting` 和手写布局不起作用，导入时提醒。
- 和 0.6.0 不同：写好还没上屏的字显示在键盘上方的编码行里（和拼音一样），不再像 0.6.0 的手写输入法那样带下划线出现在输入框里（编码行选了 **输入框里（实验性）** 时照样在框里）；在输入框里点别处时，写好的字上屏到新的光标处。
- **主题只管样子**：主题自带的键盘布局里写的长按列表、键角小字、上滑、下滑、双击和长按菜单不再起作用，这些都跟着键的名字，用输入法自带的同名键的，在 **按键 → 按键字符和快捷键** 里改；键的位置、样子、点了打什么照旧按主题的。导入这样的主题时提示一行「主题自带的布局里有 N 处……写法不起作用」，网页主题制作页在问题列表里列出行号。已经装着的主题也一样：主题写的默认首选不再生效，自己设过的不变。合并了键的 17 键这类布局，分组键的角标按键的名字取，不再因为前面少了一个键整体错一位。
- 主题自带布局里跨几行的键（`rows=`）可以放在一行的中间，下面的行绕过它排；按下时的气泡对着它最上面那一行，不再对着整个高键（见主题格式）。
- **主题能换工具栏和面板的图标**：主题的 `<icon>` 除了键上，也换候选栏、工具栏、剪贴板条、悬浮键盘的条、单手模式旁边退出单手的按钮、接实体键盘时浮动候选窗的按钮和翻页箭头、状态面板（⋯）和编辑面板里的图标；只有设置页面不换。一个名字一个意思：做同一件事的按钮和快捷键的命令同名，`undo` 换了，键上的撤销和工具栏的撤销一起换；新名字有菜单键收着和展开的 `toolbar-expand`、`toolbar-collapse`，简繁的两个状态 `trad-simp`、`trad-simp-off`，状态面板的 `app-settings`、标点和全角等开关的开、关两个名字（全表见主题格式）。主题写了菜单键的图标时，菜单键不再转，两个状态淡入淡出。工具栏按钮开着时用 `toolbar:selected` 的 `icon-color`。键盘刚打开时，栏上主题的图标读完才画，不会先闪自带的图（排在背景图前面读）。**升级后**：0.6.0 的主题若换了 `undo`、`redo`、`clipboard`、`emoji`、`voice`、`cursor-move`、`quick-input`、`hide-keyboard`、`choose-keyboard`、`trad-simp`，工具栏上做同一件事的按钮也跟着换成主题的图。网页主题制作页的图标按画在哪里分组，候选栏预览画出工具栏按钮的真图标。
- 空格上滑的编辑菜单看得清选了哪一格：没选的格子是长按弹出的颜色，手指所在的那一格是回车键的颜色；以前每格都是回车的颜色，选中的只深一点。自己的 4.0 主题里写了 `menu`、`menu:selected` 的照旧按主题的。
- 全键盘打拼音、双拼时 ⇧ 变成 **分词**（和 14/18 键的分词键一样）：`xi` 分词 `an` 打出 `xi'an`，选「西安」；拼音上屏或清空后变回 ⇧，开着的大写照旧。以前打字中按 ⇧ 再按字母，会先上屏第一个候选再打出大写字母；现在要打大写，先按空格上屏。英文、码表、注音不变。升级时已装的主题包、恢复 0.6.1 之前的备份带进来的主题包，自带的全键盘也改成这样（改的是包里的布局文件，导出也带着）；之后导入的、自定义布局的全键盘没写分词键的，⇧ 照旧是 ⇧；布局里键的 `composing` 条件在打拼音、双拼时也为真了（以前只在码表打字时）。
- 工具栏分成一样宽的格子（约停靠竖屏时的按钮宽，栏多宽就分几格）：最左的菜单键占第一格，右边常驻的按钮占最后几格，展开的工具栏按钮和 **⋯** 从菜单键后面一格挨一格排；展开、收起时菜单键和右边的按钮不挪、不变宽（横屏格子多，工具栏和 **⋯** 靠左、右边的按钮靠右，中间空着，正好两手分开按）。放不下的工具栏按钮不再左右滑，按顺序收进 **⋯** 面板最前面，点了和在工具栏上一样。栏窄时（悬浮键盘、候选字号大）格子跟着变窄，图标太大时跟着变小；右边常驻的按钮一个不少（以前悬浮键盘调小、候选字号大时，放不下的挪进展开的工具栏，最右的收起按钮就看不到了）。英文和密码框里 **手写** 按钮变灰，点了提示这里不能手写；英文里它留在原处，中英切换时栏上的按钮不挪。工具栏那段勾的按钮在当时一个都显示不了时（一个都没勾，或勾的都用不上），最左的菜单键就是 **⋯**，点了直接打开面板，没有展开的工具栏（灰着的手写算显示得了）。
- 提示收得更快：键盘上方只说一句的停 1 秒（以前 2 秒），带 **撤销**、**记住** 等按钮的停 3 秒（以前 6 秒），输入法报的「没做成」停 2 秒（以前 6 秒）；应用弹出的 toast 1 秒、2 秒就收起（系统自带的是 2 秒、3.5 秒）。在系统无障碍里调长了提示时间的，照系统建议停得更久。
- 打拼音时按住 ⌫ 删完正在打的拼音就停，不再接着删框里已经有的字；要接着删，松手再按住。双拼、九键、14/18 键、形码的编码、笔画筛选、英文在框里打着的词一样；没在打字时按住照旧连删，实体键盘按住 Backspace 也一样。
- **括号成对推广**：符号面板里点的括号、引号也成对出现、光标停在中间，紧接着退格一起删（以前只有键上打的成对）；勾了「不转中文标点」的长按项、网址和邮箱框里原样打出的也一样。电话号码框里不成对。新加 〖〗〘〙❨❩❲❳❴❵⟨⟩❛❜❝❞ «» ‹› 成对；全角 `＂` 和 `"` 一样。
- **删掉「中文标点」设置页**：中文标点一律用自带的表。升级到 0.6.1 时删掉以前改过的标点表（只删一次，别的不动）；从备份恢复时备份里改过的标点表也不用。
- **纵向间距** 多了一档 **很紧凑**（设置 → 外观 → 大小与样式 → 按键样式，排在紧凑前面）：每个键上下各留 2 dp（横屏也是），和 **横向间距** 的紧凑一样宽，两项都选它时上下左右的缝一样，键也高一些；**键盘高度** 是紧凑时缩到 1 dp。原来选的档不变。
- **空格键长按行为** 选了 **轮换输入法**、只启用了一个输入法时，长按空格提示去添加，和语言键一样。
- 自定义短语、快速输入的 **导入** 最多加到 5000 条，超出的不导入，提示里写着另有几条没导入；以前就超过 5000 条的不删，手动添加不受这个限制。
- **提示条一样高**：带「撤销」的提示条和只说一句的一样高（不再大一圈），撤销两侧的留白也对齐了。

### 修复

- 学到的词没能存下来时（比如存储出了问题），键盘上提示一次，告诉你该怎么办；以前只记在内存里，什么都不说，输入法被系统停止后就全丢了。一直存不下时，用户词库页顶上和工具栏 **⋯** 面板最上面一直写着一行，存得下了自动消失，不用重启；这时 **清掉最近**、**清空学到的**、从备份恢复做不成就直说，什么都不清。学习记录坏了一部分时，读得出的照用，整份文件另存一份。手机重启后、第一次解锁前学到的词不保存（解锁后照常），这时也提示一次。
- 笔画筛选画的撇、横少被认成折：拐角两边要各是直的，弯成弧线的撇、末尾带个小钩的横按整体方向算。
- 九键上笔画筛选能从 1 键起笔了（以前从左上角的 1 往右划一横什么也不出）：能起笔的是 1–9 这九个键，和工具栏手写写字的地方一样；只点不划 1 照旧是分词。所以打着拼音时在 1 上滑也算画一笔，不再选第一个候选，给 1 设的上滑、下滑这时用不到（没打拼音、或 **在键上划** 没选笔画筛选时照旧）。
- 繁体输出时，手写、拆字、笔画查字的字长按也有字卡了。
- 输入框收了字却没写进去时不再悄悄丢字：网页里的输入框在横屏、转屏时可能被键盘几乎盖满，这时它不再接收文字，以前上屏的字就没了。现在键盘上方写「没写进去：……，点一下输入框」，点一下输入框、再点这一行，字就写进去；接着打别的字、换输入框或收起键盘，这一行消失。密码框和要求不记录的输入框不检查。
- 14 键上往没设字的方向划，打的是手指按下的那半个键，和点一下一样（以前按抬手的地方算）。
- 有的应用只给输入法光标一侧的文字（另一侧给不出），以前在这种框里 **退格上滑**（清除）、**退格下滑**（恢复）什么也不做；现在给不出的一侧当成空的：清掉读到的那部分，恢复时放回光标处。
- 从备份恢复时正赶上后台在转换导入的词库，那份词库可能被写空、里面的词没了；现在恢复等转换做完再写。
- 语音识别本身出的错不再说成「无法使用麦克风」，改说「语音识别出错」。
- 打开 **自定义短语** 或 **常用词** 页时，底部会弹「已添加 N 个项目 / 撤销」，点了撤销就把已有的短语、常用词全删了（0.6.0 就有）。现在打开不再弹；常用词导入后也不再弹那个连导入前的词一起删掉的撤销。
- 导入比手机上旧、这个版本又用不了的资源包（比如手机上是语音包 v2，选了 0.6.0 测试版 1 的 v1）时，会先问要不要替换，点了 **替换** 才说用不了；现在不问，直接说需要哪一版。
- 笔画筛选按大陆规范笔顺筛（和字卡上的笔顺一样）：以前也算笔画表里的台湾笔顺，九键打 wang 画一撇还留着「艳」（大陆一横起笔），画一折会留下「小」「少」这类字，常用字里约 470 个这样多出来。表里没有大陆笔顺的一些字（大多是繁体和生僻字）照旧几种笔顺哪种都算。
- 剪贴板是空的时候打开剪贴板，不再先闪一下「清空」按钮再出「试着复制些东西」。

### Main changes

- **A key's swipe up or down can be a stroke**: **Key characters and shortcuts** has the commands **Stroke: horizontal / vertical / left-falling / dot / turning** (drawn 一丨丿丶乛 on the key); swiped while pinyin is typed, the key sends that stroke to filter the candidates, as one drawn on the keys does (the nine keys' 1 to 5 set to the five strokes, say). It works without **Drawing on keys → Stroke filter**, so fast short swipes are no longer taken for strokes; with nothing typed the swipe types nothing. Going back to 0.6.0, a slot set to a stroke returns to its preset and the others stay.
- **Long press items and swipe texts can fill in the date and time**: in **Key characters and shortcuts**, tick **Use variables** by the add box and the whole text (as `$month月$day日`) is one item, with the custom phrases' variables (`$year`, `${minute}`; `$$` types `$`); the long press and the key's corner show today's value and picking it types the value of that moment. A swipe's text can be ticked too. The editor has **Insert a variable**, a 「Types now: …」 preview, and names it does not know marked as dropped; such an item's cap says var. Unticked text is typed as written.
- **A long press's punctuation can stay English**: turn on **Keep English punctuation** for an English mark of a long press list (the comma key's `.`, say), on the button row or by the add box, and it is drawn and typed as it is under Chinese punctuation, the candidate committed first while pinyin is typed; its cap says as is. Only for marks Chinese punctuation converts (your own punctuation table's too); English is unchanged.
- Going back to 0.6.0: once any long press item is marked (variables or as is), **every key's** long press is the built-in one there, not only the marked ones (0.6.0 cannot read the whole list; unharmed, never written over, all back on upgrading); a swipe text of variables is its default there, the other slots kept, **but once any slot is changed in 0.6.0 that slot is its default after upgrading again**.
- **The stroke filter tells a stroke from a tap better, and puts characters on the first page**: while pinyin is typed, a finger that slid less than **Stroke filter sensitivity** (General input, new: high 20dp, medium 24dp by default, low 28dp) from where it came down is a tap of that key, near its edge and sliding off it too, no longer a stroke or nothing; a stroke starts at 12dp any way, so a slow one is never a long press, and its trail shows only past that distance. After a stroke, the first candidate stays first and right after it come characters alone (**Single characters on the first page**, General input, new: off or 1–5, 2 by default), the words they passed after them in their order: with a whole sentence typed, the character wanted is on the first page instead of behind many words. Shown while the stroke filter is chosen or a key's swipe is a stroke.
- **The stroke filter draws on the expanded candidates too**: with all candidates opened (⌄) while pinyin is typed, a stroke drawn anywhere on them filters as one drawn on the keys does, and the page stays open with what is left, ready for the next stroke. A finger dragged up or down no longer turns the page then: the ↑ ↓ beside the candidates do (a mouse wheel and a trackpad still scroll it). A tap still picks a candidate and a long press still opens its menu; a stroke started but lifted short of **Stroke filter sensitivity** does nothing, nothing picked. A stroke that leaves no candidate keeps the page, empty, and its ⌫ takes the stroke back. Not while a screen reader explores by touch, nor over 注音's keyboard (its keys draw none). The first three times the page opens so, the notice above the keyboard says so for two seconds.
- **Code row** has a third place, **In the text box (experimental)** (Settings → Look → Size and style): the pinyin goes straight into the text box, underlined, and turns into characters as you pick them; no pinyin strip over the keyboard. The app sees what you type meanwhile (a search box searches for the pinyin, its send button sends it); rotating the screen, tapping another text box or switching apps may leave it in the box as plain text, to delete yourself. Password, number and terminal fields, and apps that rewrite what you type or restart input at each letter, keep it over the keyboard. Picking it shows a note first and takes effect on OK; the default is still over the keyboard.
- After you correct a word voice got wrong, the keyboard asks whether voice should remember it: delete the word (徐静) whole and type it again in pinyin or handwriting as one that reads the same (徐婧), and it asks “Have voice remember 徐婧?”; only **Remember** adds it to your words, so voice writes it right next time. Not tapped, nothing is kept, and it goes in 3 s or once you type on. One character changed, it says once how to have the word remembered. A new switch on top of the user dictionary page, **Ask after fixing voice's words** (on). What voice typed is followed in memory only, dropped once you leave the field; password and no-learning fields are not followed.
- **Rare characters** (**Words and phrases → Rare characters**, off by default): hold back the rare characters you never want among the candidates, in one go; they then never show in any Chinese input method's candidates, predictions, sentences, handwriting, stroke and parts look-up, glide typing or voice results, nor does any word with one. Four groups by the Table of General Standard Chinese Characters: level 3, traditional, other unlisted, and the extensions; levels 1 and 2 are never held back. Turned on, only the extensions (B and later) are held back at first, every common character and word still there; each group can be held back whole, or a character at a time in the grid (drag to set many, with undo), searched by pinyin or found by pasting it. Your words with a character held back are not offered but kept, marked 「含屏蔽的字」 in the user's words, let through with a tap. It goes with "Back up all"; restoring a backup without it turns it off.
- Improved 双拼 abbreviations.
- **A key tapped off-centre is read by where it fell** (**Fix typos and slipped keys**, on by default): a tap at a key's edge, by the key next to it, is read as that key too, one in its middle as typed; a slip that also spells as typed (`ta` with the `t` tapped by `y`) is read too, the nearer the edge the higher, except on full pinyin and 注音全键盘 (only where the keys spell nothing); how far each keyboard reads is set so that no sentence typed in the keys' middle goes wrong (simulated: a hand of σ 0.15, about a thousand sentences × 6 runs, 0 wrong). Before, only full pinyin read slipped keys, and only where the keys spelt nothing; now 双拼 (the full keyboard and the 18, 14 and nine keys), the nine keys and pinyin's 14 and 18 keys read them too, the code row showing the pinyin as meant, and so do 注音全键盘 (大千) and 注音九键 (a tone key is no key next to another; 注音九键 only where the keys spell nothing as typed); 双拼's grouped keyboards read slipped keys only, the u after j, q, x, y typed with ü's key still on the full keyboard alone. Initials alone (`nkwl`, a first syllable typed whole and initials after it) are no longer read as slips. A hardware keyboard gives no place, so full pinyin there reads a slip only where the keys spell nothing, as before, and no longer reads initials alone as slips; the cost: with one key slipped the first candidate is right 44.1% of the time, down from 51.9% (a slip that leaves initials alone is no longer corrected). A word read through a slipped key is learned (and pinned) under the keys meant: `nihso` picked as 你好 is learned as `nihao`, and no longer comes up earlier when the same slip is typed again.
- **English reads a slipped key by where it fell too**: on the full keyboard a key typed for the one beside it costs by where the tap fell, no longer by a fixed table of neighbours: a tap at a key's edge by another key is likelier that key, the word with it; one in the key's middle seldom is (a hardware keyboard gives no place, and still reads keys next to each other as slips). English's nine keys read no slip before; now a digit tapped right at its edge by the key next to it (within a tenth of the key's width) is read as that key too (when's 4 tapped as 5 at its edge by 4: `9536` still gives when); where the keys as typed spell a word, the word through the slip is usually not offered. Simulated (english.txt, 19669 words, a hand's spread σ 0.2 of a key's width): on the full keyboard with a key of each word slipped, committed as meant up from 80.2% to 82.7%, and words typed on target committed wrong down from 87 to 71 (26 put right, 10 newly wrong, as rammy to army); on the nine keys with a key of each word slipped, from 0% to 72.9%, not a word typed on target changed. Glide typing is unchanged.
- **The tables read a slipped key too, only where it leads nowhere** (五笔, 仓颉, 自然码, 二笔, 五笔拼音; the same switch, **Fix typos and slipped keys**): a tap at a key's edge that would make an empty code (one no code starts with) is read as the key next to it that leads on, the code row showing it; a key that would commit the first candidate shown (顶字: after a short code, or once the character wanted is first) only nearer the edge and where that key's code's first is another character, no rarer than the one it would commit. A code with entries is never changed, a tap in a key's middle never; 五笔拼音 reads a slip as a 五笔 code only, never as pinyin. A code so read with one candidate left, where that would have committed itself, does not commit at once, so you see it; the next key that cannot go on commits it (仓颉 and 二笔 too), as a space or a pick does; what such a code commits is learned as any commit. Simulated (one key of each word slipped, the held-out half, a hand's spread σ 0.2): of the words a slip made an empty code, 仓颉 puts right 1890 of 5161 (38 wrong), 二笔 234 of 992 (16 wrong), 五笔 126 of 787, 五笔拼音 122 of 821, 自然码 123 of 1199 (there nearly every neighbour would 顶字, read only near the edge); of 285 000 words typed in the keys' middle (σ 0.15; whole codes or the part that shows the word first, three seeds, both halves, the five tables) not one is changed, and with a looser hand (σ 0.2 and 0.3; 五笔, 五笔拼音, 自然码) 9 of 315 000.
- **Hold any Chinese candidate: the menu's first line is its reading**; tap it for the character's card or, for a word of up to eight characters, a word card (longer candidates show the reading only): the whole word in pinyin and zhuyin, each character's reading, radical and strokes, and each character's full card a tap away (a polyphone's reading in this word first), the card changing in place, not blinking out and growing again from the candidate. Before, only handwritten characters and those looked up by parts or strokes had cards. In a field that learns nothing (an incognito tab and the like) the hold shows the reading and the cards alone, no menu items.
- **Handwriting moves onto the toolbar**: a new **手写** (handwriting) button at the toolbar's right (pinned for a new install: emoji, handwriting, voice, hide; added after the emoji at the right of a toolbar arranged in 0.6.0 too) writes on the letters of the keyboard in use, the letters faded, the button lit; tap it again to stop. It writes on pinyin (full and 双拼, every keyboard), the tables and zhuyin; not in English nor a password field (the button greyed in its place there). While on, the letter area (the letters, Shift, the gaps) only writes, a tap a dot; ⌫, space, punctuation and enter stay keys; while typing, the candidate bar has the lit button too, left of ⌄. The toggle is kept across fields, input methods and restarts. The pen-up pause moved to **通用输入**'s 手写 section. Handwriting is no longer an input method, and **在键上划** loses 键盘手写 (glide and strokes left): handwriting first in your list becomes pinyin with handwriting on; listed elsewhere or 键盘手写 chosen, the button is pinned and off; you are told once. A 0.6.0 backup restored goes the same way.
- **A foldable unfolded and a tablet upright are landscape**: a screen 600 dp wide or wider is laid out as landscape held either way up: the landscape keyboard height, gaps, candidate bar height and expanded candidates' columns, the theme's landscape styles and its landscape-cut picture; a foldable upright is as high as turned (see the next entry). After the upgrade a foldable unfolded and a tablet upright take **Landscape keyboard style**, which splits the letters where not set (pick Normal to keep them whole); a swipe mark at 底部 or 顶部 moves to a corner and the character card shows 3 readings' rows before it scrolls, as on a phone turned. A foldable's outer screen and a phone upright are unchanged. Folding or unfolding lays the keyboard out again at once. In **Key characters and shortcuts**, the grey note on what a key cannot fit says 竖拿 … 横拿 … (held upright, held sideways) where it said 竖屏, 横屏.
- **The landscape keyboard is rows of a set height, and leaves the app room**: in landscape (a foldable unfolded and a tablet upright too) the keyboard's height is no longer a share of the screen but a height per row of keys: 48 dp at 标准 on a phone (as before on a common phone with three-button navigation), 56 dp on a tablet or a foldable's inner screen (80–100 dp before: about a third lower, the app 100 dp and more taller), the same held either way; the five levels are 34/41/48/54/59 dp on a phone, 48/52/56/60/64 dp on a large screen. "At most about 70% of the screen" is now "at least 120 dp left to the app above the keyboard": with gesture navigation or on a small screen the keys in landscape get lower so the field shows; a row is never under 36 dp (注音's five rows counted as five), and past that the app gets less. The level shown in the settings is unchanged; a theme's landscape height reads by the same table (49 is 标准). The floating keyboard keeps 0.6.0's size. The empty clipboard's icon gets smaller on a low keyboard, so its hint is no longer cut off. Going back to 0.6.0 brings back its heights.
- **Portrait and landscape keyboard styles**: **Split keyboard**, **One-handed mode** and **Floating keyboard** are now **Portrait keyboard style** and **Landscape keyboard style** (Settings → Look → Size and style), each one of **Normal**, **Split**, **Floating** and **One-handed**, kept apart for each way the phone is held: normal upright and floating turned, say. Turning floating or one-handed on or off on the keyboard (the toolbar's **⋯**, its buttons, the handle) changes the way it is held then; docking the floating keyboard or leaving one-handed goes back to normal or split as it was (split turned, floated and docked again, is split). One-handed works while split too. Changing the style while typing pinyin keeps the pinyin and its candidates. Landscape not set splits on a screen 600 dp wide or wider and is normal below. After the upgrade the keyboard looks as in 0.6.0 both ways up but for one case: one-handed mode on with split on a wide screen, on a phone under 600 dp wide turned (Android 14 and before, beside a navigation bar of three buttons), is normal turned, no longer one-handed. The slanted arrow beside one-handed now says Exit one-handed mode. Back in 0.6.0 the settings are 0.6.0's from before the upgrade; changed there and upgraded again, the styles are 0.6.1's from before going back.
- **The floating keyboard can be resized**: hold the new button at the strip's left end (a slanted double arrow along the way it grows then) and drag it out to make the keyboard bigger, in to make it smaller, a right corner staying put (at the bottom of the screen the bottom one, so it grows upwards); the keys, their text, corner characters and rounding all scale together, so the keys keep their shape, while the toolbar and candidate bar only get wider, their height and the candidate text size unchanged. From 260 dp wide up to the docked keyboard's width or as tall as the screen allows, stopping at the screen's edges, with a buzz at either end. Size and place are kept for portrait and landscape each, and kept when docked and floated again; never resized, it is 0.6.0's size, and after the update both portrait and landscape start where 0.6.0 last left it. With TalkBack the button is 调整悬浮键盘大小 (Resize the floating keyboard), with the actions **Bigger** and **Smaller**. A theme can replace its icon as `floating-resize` (mirrored where it grows up and left). The button back to the bottom at the right end is now an arrow down to a bar, no longer a slanted arrow. Back on 0.6.0 it is 0.6.0's size, where it was last left before the update.
- **Settings search finds choices, key commands and other names**: 笔画筛选 (stroke filter) finds **Drawing on keys**'s choice first (marked · choice; it opens that row and flashes it, changing nothing); 复制 (copy) or 横竖撇点折 finds the commands a swipe can run, opening **Key characters and shortcuts** with a hint how to set one; everyday names (震动 for vibration, dark mode, rare characters) find their settings (marked · also called …); the home page's lines under each row count too, and **App language** is found. Results are ranked by how near they are: the very name first, then names that start with it or another name that is it, then names that have it, then the rest; the shorter name first among equals. Options of an input method not added say so. Full-width letters and digits are searched as half-width. What the hand-drawn pages hold is found too: **Key characters and shortcuts**'s keyboards and buttons, **Rare characters**' switch and four groups, quick input's built-in tables, the built-in themes' names, and each row of **Words and phrases**, **Resource packs** and the other such pages; a result opens that page, turns to that keyboard or back to its cards, and flashes the item; the items of ↶ and ⋮ say where they are.
- **Import your own keyboard layouts** (first step): **Look** has a third tab, **Layouts**, listing the app's layouts and the imported ones by letters, number pad and symbols, each card drawn in the current theme; tap one to see it in the preview. **+** imports a `.layout` file or opens the web layout editor in a browser. A file is checked first: one that fails lists its first 5 problems (line and what), one that passes shows its preview, author, version, what it can be used for, its warnings and the keys that type text written in it, and is kept only when confirmed; one with the same id replaces the old. Long press an imported layout for its info, to export it as `.layout`, or to delete it. Imported layouts go in **Back up everything** and a restore merges them with the phone's. An imported letters layout types (second step): the **Keyboard** option of pinyin, shuangpin and English and **⋯ → Keyboard** list the usable ones after the app's ("17 keys (custom)"), and Wubi and the other tables get a **Keyboard** option when a layout has the `;` and `*` keys; after an import the app asks whether to use it now, a card's **Use for…** ticks the input methods, and the card says which use it. Deleting a layout in use turns that input method back to the keyboard the layout is based on (the confirmation says so); a file gone or unreadable leaves the setting as it is and draws the keyboard it is based on, the option saying "unreadable, 18 keys for now". Grouped layouts type too: one whose groups are the 18 or 14 keys' own, only moved (each key's letters and their order unchanged), types as those keys for pinyin and Shuangpin alike, its learned orders shared with the app's; one of other groups (the 17 keys, say) types by its own groups for pinyin. **Key characters and shortcuts** gets a card for each letters layout in use; a key a layout names as one of the app's is the app's key, its long press, corner and swipes those of the app's key of that name (its cap says 共用, shared), what the layout writes for it doing nothing, as the import warns. The number pad and the symbols can be an imported layout too (third step, one shared by all input methods): their cards have **Use for the number pad / Use for the symbols** (the app's card turns it back), and an import asks whether to use it now; a number pad layout serves only the kinds it names (`pads=`, none named: only the pad 123 opens), phone, decimal and the other fields keeping the app's; deleting the one in use turns back to the built-in, and an unreadable one draws the built-in for now. Letter keys and the space cannot hold a command no key of the app's own board has in that place (switching input methods, selecting text and the like), and the text they type cannot hold a line break, a tab or an invisible character.
- **A theme's keyboard layouts go to Look → Layouts**: a theme pack's 26 keys, 14 and 18 keys, nine keys, number pad and symbols no longer replace the app's; they become layouts in the list ("Theme · Layout"), chosen, used, exported and deleted like imported ones, and kept when the theme is deleted. Importing a theme lists its layouts, with **Import its layouts too** ticked; a new version of the same theme updates them. **After the upgrade** the installed themes' layouts are put in the list, and each input method that was on a keyboard the theme in use replaced is switched to that layout, so the keyboard looks as in 0.6.0 (told once); Shuangpin is not switched to a 17-key layout of other groups (0.6.0 drew the app's 18 keys for it too); where the light and dark themes both have one, the one shown is used and the other only listed. Restoring a backup made before 0.6.1 does the same. Zhuyin, the emoji panel and the like are still replaced by the theme.
- **Make keyboard layouts on the web**: the [layout maker](https://sraw.github.io/youmo-ime/theme-maker/layout/) (**键盘布局** in the theme maker's top bar) starts from the app's 26 keys, 14 keys, 18 keys, nine keys, number pad or symbol panel, or from one of three examples (**17 键**, H and JK as one key; **AZERTY**, the French letters, for pinyin, 双拼, English and the tables; a **big-key number pad**, four keys a row and enter two rows tall); drag keys, change widths, merge letter keys into a group, set what each key does, check it by the app's import rules and save a `.layout` to import. The page has **帮助** (help); the format is in [docs/layout-format.md](docs/layout-format.md). The theme maker's preview can **open a .layout** to show a theme on it; the layout maker in turn opens a `.theme`, drawing its preview in that theme and offering the theme's layouts to start from.

### Smaller changes

- **Pinyin's 18 keys go by which half of a key was tapped**: a key of two letters (WE, RT, IO, SD, FG, JK, XC, BN) favours the letter of the half tapped, as on the 14 keys (orders you have taught still come first), and a tap slipped onto such a key goes by the half it fell on too. Keys of one letter, and Shuangpin's 18 keys, are read as before. Simulated (983 sentences, the held-out half): tapping the letter's half, sentences first right rise from 67.0% to 69.5% (30 more right, 5 turned wrong); tapping every key in its middle regardless of halves, at a tight hand (σ 0.15) they fall from 66.4% to 66.1% (52 of 5823 turned wrong, 35 right), at σ 0.2 by 0.1–0.7 points. A layout of your own made from 0.6.0's 18 keys (a theme made from the theme maker's 薄荷 example, say) has `lean="off"` on every key, and there the 18 keys still read no halves; delete `lean="off"` from the layout to have them.
- **Voice pack**: still 0.6.0's voice pack v2, nothing to import when upgrading from 0.6.0. Test builds' voice pack v3 keeps working; to go back to v2, import 0.6.0's `youmo-voice-v2.youmopack` under **Settings → Resource packs** and choose **Replace** when asked. The voice polish model is trained on data allowed for non-commercial use only, so the voice pack is licensed separately, for non-commercial use only (CC BY-NC-SA 4.0); the app's code keeps its licence. The data used is listed on the licences page and in the README's "Licences and data".
- Voice no longer leans toward a hotword said only in part: the voice pack has many words that begin with 酒店 (酒店管理, 酒店预订…), and a segment that stopped at 酒店 used to keep their bonus, so 九键 was often written 酒店. A word not finished now adds nothing: with 九键 added by hand to the user dictionary, 306 of 396 synthetic test clips (「切换到九键」 and the like) come out right, up from 283, and 97 rather than 67 with 九键 typed before; of 134 clips saying 酒店 or 订一个酒店, 127 rather than 130 still write 酒店 with 九键 added. On the six standard sets the recognizer's error rate went from 6.96% to 6.88% (fleurs from 4.65% to 4.68%, within the noise), and the written error rate is worse on none.
- **The number pads sit on the nine keys' frame**: tapping 123 on the nine keys leaves 1–9, ⌫ (now top right) and enter where they were; the bottom row starts as the letter boards' does, with **符** (symbols) and **返回** (back, where 123 was) in place of ABC and !?#. The `/` that was top right (the phone pad's `-`) is right of 9. On the pads of PIN, decimal, signed and date or time fields, a place without a key is no longer drawn as a blank key: it is left empty, the keyboard's background showing (tapping it does nothing, as before). A theme with its own number pad or symbol panel layout keeps its places.
- The **symbol panel**'s bottom row has **123** second (its text and grey as the letter boards' 123), the lock third; a screen reader says 123 (it said Number pad).
- The key back to the letters on the number pads and the emoji and emoticon panels says **返回** (Back), no longer ABC, as on the symbol panel; a screen reader says Back.
- **Three settings pages are cards**: **Rare characters** opens on four cards, two by two, the extensions, held by default, first (turned on, it says at once how many it holds back), then level 3, traditional and other unlisted; each says what its group is and shows a few of its characters, and a strip under it holds back or lets through the whole group, saying 「已屏蔽 N/all」. A tap on a card shows its group's characters (the strip on top stays as they scroll), Back the cards again; the title bar's ↶ takes back the last step (not once saved, as a turn of the screen saves). With the switch off only the strips fade; the cards still open to look. **Key characters and shortcuts** shows its eight keyboards as cards in two rows (one on the side), no row to swipe, a card with keys changed saying how many in its corner; the function keys' 12 are four to a row, all on one screen; **Undo** is the title bar's ↶ and **Reset all** is in its menu; selecting keys, each keyboard's card has a strip that selects all its keys or none. A key's editor is three cards, **Long press**, **Swipe up** and **Swipe down**, one open at a time, a folded one saying what is set (长按首选 @, Command: select all), the three titles and **OK** always on screen; OK opens the card with an error; on the side, or with the keyboard up, all three start folded and the whole scrolls.
- Symbol panel: till a category is picked on its side, it opens on 最近 (recent) once a symbol was used, else on 常用 (common); once one is, on the one picked last, kept across restarts. The 英文 (ASCII) tab no longer starts with the digits 1–0 and has the English `,` and `.` it lacked; its icon reads 「!?#」, not 「1?#」.
- Restoring from a zip of far too many entries (over 100 000) says at once that it is no backup of this app; before, it showed 加载中 (loading) for about half a minute first. A photo, a video or a cut-short zip picked by mistake is likewise refused at once as no backup, without being copied first.
- 上滑图标位置 and 下滑图标位置 have 「顶部」 (top): the top edge's middle, the letter where it was; on landscape and 紧凑 keys a corner, the top's first (top right, top left); one at 顶部 and one at 底部: top right and bottom right. A text at an edge's middle keeps between the corner marks, shortened where it does not fit, never running on into a corner's symbol.
- With 联想 (next-word predictions) shown, the candidate bar has a × at its far right: it puts away these predictions alone, the setting unchanged.
- A long press item too long for a narrow screen, even at the least text size, ends in 「…」 instead of running out of its cell; TalkBack still reads it whole.
- Characters handwritten on the pinyin keyboard and the others show all their readings with 候选词注音 on (as the handwriting input method did); voice's edit record no longer gives them pinyin's reading.
- Traditional characters turned on for handwriting alone go to pinyin where it takes handwriting's place; elsewhere what you write follows the input method you write in.
- A theme that gave the handwriting pad an ink colour still imports, and the ink on the keys takes that colour (the key text's colour where it would not stand out); the pad's other styles, `@im=handwriting` and a handwriting layout do nothing, and the import says so.
- Unlike 0.6.0: written characters not yet put in show in the code row above the keys (as pinyin does), no longer underlined in the text box as with 0.6.0's handwriting input method (still in the box where the code row is set to **In the text box (experimental)**); tapping elsewhere in the box puts them in at the new cursor.
- **A theme sets only the look**: what a theme's own keyboard layouts write of a key's long press list, corner character, swipes up and down, double tap and long-press menu no longer takes effect; these follow the key's name, the app's own key of that name, and are changed in **Keys → Key characters and shortcuts**. Where keys are, how they look and what a tap types stay the theme's. Importing such a theme says so in one line (N settings in its layouts do nothing); the web theme maker lists the lines among its problems. Themes already installed are the same: a default first the theme wrote no longer holds, one you set yourself stays. In a layout that merges keys, such as the 17 keys, a group key's corner goes by its name and no longer shifts one along for the key gone before it.
- In a theme's own layouts a key across rows (`rows=`) may sit in the middle of its row, the rows under it laid out around it; its pressed bubble shows over its top row, no longer over the whole tall key (see the theme format).
- **A theme can replace the toolbar's and the panels' icons**: a theme's `<icon>` now replaces, besides the keys', the icons of the candidate bar, the toolbar, the clipboard strip, the floating keyboard's strip, one-handed mode's button back to the full width, a hardware keyboard's floating candidate window's button and page arrows, the status panel (⋯) and the editing panel; only the settings pages keep theirs. One name, one meaning: a button doing a shortcut command's job has the command's name, so a theme's `undo` replaces the key's undo and the toolbar's alike; new names include the menu key's `toolbar-expand` and `toolbar-collapse` (toolbar shut, open), 简繁's two states `trad-simp` and `trad-simp-off`, the status panel's `app-settings`, and an on and an off name for each toggle such as punctuation and full width (the whole table is in the theme format). With a theme's menu key icon the key no longer turns: its two states crossfade. A toolbar button that is on takes `toolbar:selected`'s `icon-color`. As the keyboard opens, a theme's bar icon is drawn once read, never the app's first (read ahead of the background picture). **After the upgrade**: a 0.6.0 theme that replaced `undo`, `redo`, `clipboard`, `emoji`, `voice`, `cursor-move`, `quick-input`, `hide-keyboard`, `choose-keyboard` or `trad-simp` now changes the toolbar's button for the same job too. The web theme maker groups the icons by where they are drawn, and its candidate bar preview draws the toolbar buttons' real icons.
- The space's swipe-up edit menu shows plainly which cell is picked: the others take the long press popup's colours, the one under the finger Return's; before, every cell was Return's colour and the picked one only a little darker. A 4.0 theme of your own that styles `menu` or `menu:selected` keeps its look.
- On the full keyboard, ⇧ is **分词** (the syllable separator, as the 14 and 18 keys have it) while pinyin or 双拼 is typed: `xi` 分词 `an` types `xi'an`, for 西安; once the pinyin is put in or cleared it is ⇧ again, Shift as it was left. Before, ⇧ then a letter while typing put in the first candidate and then the capital letter; for a capital now, put the pinyin in with Space first. English, 形码 tables and 注音 are as before. The theme packs installed when you upgrade, and those a backup made before 0.6.1 brings back, get the same on their own full keyboard (their layout file is changed, and an export carries it); one imported after, or your own layout's full keyboard, without the 分词 key keeps its ⇧ as ⇧; in such a layout, a key's `composing` condition is now also true while pinyin or 双拼 is typed, not only while a table's code is.
- The bar is split into slots of one width (about a docked portrait button's, as many as the bar has room for): the menu key in the first, the right's always-there buttons in the last, the open toolbar's buttons and **⋯** one slot after another from the menu key; the menu key and the right's never move nor change width as the toolbar opens and shuts (in landscape, with more slots, the toolbar and **⋯** keep to the left and the right's to the right, the middle left empty for two hands apart). The toolbar's buttons that have no slot no longer scroll: they come first in **⋯**'s panel, in order, and do there what they do on the bar. On a narrow bar (the floating keyboard, large candidate text) the slots narrow, the icons with them where too big; every one at the right stays (before, a small floating keyboard or large candidate text moved the ones with no room onto the open toolbar, so the hide button at the far right was gone). In English and a password field **手写** is greyed, a tap saying handwriting isn't available there; in English it stays in its place, so switching 中/英 moves nothing on the bar. When none of the toolbar's ticked buttons can show (none ticked, or none of use there), the menu key is **⋯** itself, opening the panel at a tap, with no toolbar to open (a greyed 手写 counts as showing).
- Notices go sooner: above the keyboard, a line said stays 1 s (was 2 s), one with a button (Undo, Remember) 3 s (was 6 s), a failure the input method reports 2 s (was 6 s); the app's toasts go after 1 s and 2 s (Android's own lengths are 2 s and 3.5 s). With longer timeouts asked of the system (accessibility), they stay as long as asked.
- Holding ⌫ while typing pinyin stops once what is typed is deleted, no longer going on into the text already in the box; let go and hold again to delete that. The same for 双拼, the nine, 14 and 18 keys, a 形码's code, the stroke filter and an English word being typed in the box; a hold with nothing typed deletes on as before, and a hardware keyboard's held Backspace does the same.
- **Paired brackets everywhere**: a bracket or quote tapped on the symbol panel comes in pairs too, the cursor between, Backspace right after taking both (before, only those typed on the keys did); so do long press items marked 不转中文标点 (as they are) and what a URL or email field takes as it is. A phone number's field pairs nothing. 〖〗〘〙❨❩❲❳❴❵⟨⟩❛❜❝❞ «» ‹› pair now; a full-width `＂` is a `"`.
- **The 中文标点 (Chinese punctuation) page is gone**: Chinese punctuation is the built-in table. An edited table is deleted on the upgrade to 0.6.1 (once, nothing else touched), and one a backup brings is not restored.
- **Key spacing, up and down** has a tighter level, **Very compact** (Settings → Look → Size and style → Key style, before Compact): 2 dp above and below each key (in landscape too), as wide as **Key spacing, across** at Compact, so with both at it the gaps are alike every way and the keys a little taller; at the keyboard height Compact it is 1 dp. The level picked before stays as it was.
- **Space key long press behavior** at **Enumerate input methods** with only one input method enabled: a long press on space says to add one, as the language key does.
- An **import** of custom phrases or quick input fills the list to 5000 entries at most, the rest not imported and the notice saying how many; a list already longer is not cut, and adding by hand is not limited.
- **Notices are one height**: a notice with Undo is now as tall as one that only says something (no longer a size bigger), and Undo keeps even room on both sides.

### Fixes

- When learned words cannot be saved (a storage problem, say), the keyboard says so once, with what to do; before, they were kept in memory alone, nothing said, and lost once the system stopped the keyboard. While they still cannot be saved, a line on top of the user dictionary page and of the toolbar's **⋯** panel says so, gone by itself once they can, no restart needed; **Clear recent**, **Clear what was learned** or a restore that cannot be done then says so and clears nothing. A learning record partly damaged is used for what reads, the whole file kept aside as a copy. Words learned after a restart and before the first unlock are not saved (they are again after it), and the keyboard says so once.
- A 撇 or 横 drawn for the stroke filter is less often read as 折: a corner's two arms must each be straight, so a bowed 撇 or a 横 with a tick at its end is read by its overall direction.
- On the nine keys, a stroke for the stroke filter can start on the 1 key (a 横 drawn rightwards from the top left gave nothing): strokes start anywhere on keys 1–9, where the toolbar's handwriting writes; a tap on 1 is still the separator. So while pinyin is typed a swipe on 1 draws a stroke too and no longer picks the first candidate, and a swipe set on 1 is not reached then (it is as before with nothing typed, or with 在键上划 not on the stroke filter).
- With traditional output, a handwritten character (or one looked up by parts or strokes) has its card again on a long press.
- Text a text box took and never wrote is no longer lost in silence: a web page's box almost covered by the keyboard in landscape, or as the screen turns, may stop taking text while the keyboard stays up, and what was typed was gone. The keyboard now says 「没写进去：…，点一下输入框」 (Not typed in: …. Tap the text box) above the candidates; tap the box, then that line, and the text goes in. Typing something else, another box or the keyboard put away clears the line. Passwords and boxes that ask not to be recorded are not checked.
- On the 14 keys, a swipe toward a side with nothing set types the half of the key where the finger came down, as a tap does (before, where it lifted).
- Some apps give the input method the text on one side of the cursor only; there **Backspace swipe up** (clear) and **swipe down** (restore) did nothing. The side not given now counts as empty: what was read is cleared, and restored at the cursor.
- A restore that came while an imported dictionary was being converted in the background could leave that dictionary empty, its words gone; the restore now waits for the conversion.
- A failure of recognition itself no longer says 「无法使用麦克风」 (microphone unavailable); it says 「语音识别出错」 (Speech recognition failed).
- Opening **Custom phrases** or **Common words** showed "Added N item(s) / Undo" at the bottom, and Undo deleted the phrases or words already there (in 0.6.0 too). Opening them no longer shows it, nor does importing common words, whose Undo deleted the words there before the import as well.
- Importing a resource pack older than the phone's that this version cannot use (0.6.0 test build 1's voice pack v1 over v2) first asked whether to replace it, and said it could not be used only after **Replace**; it now says at once which version is needed.
- The stroke filter goes by the mainland's stroke order (the one the character card shows): it used to take the stroke table's Taiwan orders as well, so on the nine keys wang with a 撇 still kept 艳 (whose mainland order starts with 横), and a 折 kept 小, 少 and the like, some 470 common characters in all. Characters with no mainland order (most of them traditional or rare) still count in any of their orders.
- Opening an empty clipboard no longer flashes the clear button before the "Try copying something" hint.

---

## 0.6.0（2026-11-12）

从 0.5.x 直接覆盖安装，设置、学到和添加的词都在；升级后**键盘会提示导入文字包**，导入后照常打字（要用语音的再导入语音包）。装过 0.6.0 测试版的也直接覆盖安装：设置、自己改的长按和滑动都带过来，导入过的资源包不用重新导入（只导入过测试版 1 语音包的，要重新导入语音包）。从正式版退回测试版 3 不支持改长按：退回后长按全按自带的、编辑器只读，再升级回来就照旧。

Installing 0.6.0 over 0.5.x keeps settings and learned and added words; after the upgrade **the keyboard asks for the text pack**, then types as before (import the voice pack too for voice). A 0.6.0 test build (beta) is also simply installed over: settings and your own long-press and swipe lists carry over, and imported packs stay (only those who imported beta 1's voice pack must import the voice pack again). Going back from 0.6.0 to beta 3 does not support long-press edits: beta 3 then uses the built-in long presses with a read-only editor, and upgrading again brings yours back.

### 主要变化

- **资源包**：安装包里不再带词库和模型，拼音、英文、码表、句子模型、手写放在**文字包**（必须有），离线语音识别放在**语音包**（可选）。在 **设置 → 资源包 → 导入资源包** 选 `.youmopack` 文件（可以多选）；没导入文字包时键盘上会提示，点一下到这一页。资源包没有新版本时，升级只要下安装包；覆盖安装资源包还在，卸载会一起删掉。
- **语音输入重做**：边说边识别，说着的内容以带下划线的待定文字出现在输入框里。**按住空格说话**（默认，松开上屏，上滑取消）；**点麦克风说话**（点工具栏的麦克风，不用一直按着，前面定下来的部分边说边上屏）。**语音整理** 总是开着：去掉"嗯""那个"等口头禅、重复和改口，加标点，数字按习惯写（二零零二年 → 2002年，十点十五 → 10:15）。**语音句末句号**（**按键 → 语音句末句号**）默认聊天框里不加句号。说出的词和你词库里的词同音时换成你的词。声音小时自动放大，安静时不凭空打出字；说完后最后几个字出来得更快。
- **长按、上滑下滑、键角小字统一**：所有键盘（全键盘、14/18 键、九键、注音键盘、数字键盘、功能键、手写）的这些都在 **设置 → 按键 → 按键字符和快捷键** 一处改，一个键改一次，用到它的键盘都跟着变；原来 **九键 → 按键长按** 那一页并进来了，新加 **数字键盘** 页。每个键的长按列表最多 16 项，键自带的字母、数字也能移动、删除、设为首选；长按弹出时手指下就是首选。太长的长按首选、上滑下滑文字在键上画成前两个字加「…」，还放不下就画一个两条横线的图标。英文键盘的长按、滑动、键角和拼音一样。长按、键角、按下的气泡显示的都是中英文标点转换后真正打出的字符。从 0.5 升级时原来的设置自动搬过来，搬不过来或变了的见下面「长按和滑动统一后的变化」。
- **每个键的上滑、下滑**：每个键各设一个上滑和一个下滑：长按首选、快捷键、一段文字或空。新快捷键 **滑选**：滑过以后左右挪一个字一个字地选中，再上下挪按屏幕行跨行选，和空格滑动移光标一样。符号、表情、颜文字面板和展开候选上的退格、空格、回车也能上滑下滑。
- **键盘新画法**：键盘、候选栏、工具栏、编码行和各个面板都用新的引擎按主题画，改键盘设置只重画键，不再重建整个键盘。
- **主题**：在网页 [主题制作页](https://sraw.github.io/youmo-ime/theme-maker/) 上做（App 里只导入、导出、删除），能做渐变、半透明键、动画 WebP 动态背景、按键状态过渡和按下动效、每类键各自的**按键音**、自己的 **SVG 图标** 和布局；导出的主题都是 4.0 格式，旧主题导出时转成 4.0，样子不变。**12 个新内置主题**：简蓝、橙风、素雅、清心、墨灰、液态玻璃、霓虹赛博、国风·天青（后三个带动态背景）、机械键帽（带按键音）、奶油、护眼·纸色、多巴胺。主题列表每张卡片下写主题名。
- **导入别的输入法的皮肤（初步支持）**：**导入主题文件** 也收百度（`.bds`、`.bdi`）、搜狗手机版（`.ssf`，没加密的）的皮肤，同文（Trime）和 FlorisBoard 的主题，导入前先确认。现在还是初步支持，有的皮肤可能显示得不对或导入不了。
- **在键上划**（**通用输入 → 在键上划**，默认关，三选一）：**滑行输入**、**笔画筛选**，以及新的 **键盘手写**：没打字时直接在拼音、码表、注音的键盘上写汉字，不用换到手写输入法。
- **常用词**（**词库与短语 → 常用词**）有了自己的页面，能改、导入、导出，排在替换前面；替换项可以和原词一样（把原词排到最前）。
- **按键音音量** 改成 0–100 的滑块，最左是「系统默认」，松手时按这个音量响一声。

### 小改动

- **快速输入** 的条目可以写备注、放进目录。
- 空格横滑移过光标后再上下挪，光标走一行。
- 左右和上下的键距分成两个设置；紧凑高度下行挨得更近、键更高。
- 很长的内容分段送进输入框，不再被截断。
- 键盘边上的键长按时，弹出的那排往里滑。
- 没导入语音包时，点工具栏的 **麦克风** 会提示导入（密码框里没有麦克风）；空格长按默认是按住说话，导入了语音包时空格上有麦克风角标。
- 长按候选 **屏蔽** 对英文、笔画查字、滑行、手写、表情和拆字的候选也管用：英文词屏蔽后不再补全、联想，也不再改成它；整句候选整句屏蔽。
- 编辑长按列表的对话框显示在键盘上方，打了字直接点 **完成** 也会加进去；列表满了会说出来，不再悄悄丢掉。
- 新设置 **拼音键字母大小写**：中文输入法键上的字母总是小写、跟随 Shift 或总是大写。
- 九键 1：英文没打字时点 1 和拼音一样是 `, . ? !`；拼音的 1 关掉中文标点时打 `, . ? !`，键上也跟着变。
- 功能键的上滑、下滑标记各画在自己的位置，设置里会说明哪个键上画不下；退格、空格的标记跟着上滑、下滑图标位置走。
- 读屏和设置里 Shift 键叫「大小写」。
- 主题画键盘出错时当场退回内置主题；下次启动发现上次没画完，也改用内置主题并提示。

### 修复

- **修复全新安装后学到的词不保存**（0.5.x 就有）：全新安装后存学习记录的目录没建出来，学到的词只在内存里，切到别的输入法后进程被系统回收，词就全没了。现在会建出目录、照常存盘；从 0.5.x 升级的，从升级后第一次打字起正常保存（之前丢的找不回）。
- 打字很快时，手指抬起算在按下的位置，不会算到下一个键上。
- 双拼 18 键、14 键不再把用 ü 键打的音「纠错」成别的。
- 紧凑单手模式下全键盘有些键角小字（w 的 2、a 的 @）放不下就不画：现在都画得出来。
- 键角圆的主题，左上角的小字不再伸出圆角；导入的皮肤键面上不再有 1 像素的细线。
- 字比键宽、或字形超出键的位置时，缩小或挪回键里。

### 长按和滑动统一后的变化

从 0.5 升级时你原来的设置会自动搬过来，下面这些是搬不过来或者变了的：

1. 全键盘页「其它键」里给 `, . ? ! ~` 以外的键设的长按不再生效，包括符号面板里符号的长按：符号面板的格子只用内置的长按。
2. 单独给大写字母设的、和小写不一样的长按列表没有了；按 Shift 时显示小写列表的大写形式。
3. 改全键盘的 q、w 不再影响 14 键、18 键 QW 的长按：要改就在 14 键、18 键页改。
4. 一个键超过 16 项的长按，按列表顺序留前 16 项。
5. 手写键盘的 ， 长按换成和其它键盘一样的列表（没有了 `、` `…`）；手写的 。 也有长按了。注音九键 ㄖㄥㄩ 右边那个键的长按换成和逗号一样的列表（没有了 `、`，可以在功能键页的 ， 里自己加）。
6. 九键、14/18 键长按里点数字：正在打字时和数字键盘一样是选第几个候选，以前是直接打出数字。
7. 逗号、句号的上滑下滑设成「长按首选」的，现在会画出首选、滑一下就打出它；滑向空着的方向等于点一下。
8. 从 0.6.0 退回 0.5：在 0.6.0 里改的长按不会带回去；在旧版里又改了的，再升级也不会带过来（以 0.6.0 里的为准）。

### Main changes

- **Resource packs**: the APK no longer carries dictionaries and models. Pinyin, English, tables, sentence models and handwriting are in the **text pack** (required), offline voice in the **voice pack** (optional). Import `.youmopack` files in **设置 → 资源包 → 导入资源包** (several at once); without the text pack the keyboard says so, and a tap opens that page. When a release has no new pack, only the APK is needed; packs survive installing over and go with an uninstall.
- **Voice input rebuilt**: recognized as you speak, shown in the field as underlined pending text. **Hold space to talk** (default; release to commit, swipe up to cancel) or **tap the microphone** (no holding; settled parts are committed as you go). **语音整理** is always on: drops fillers, repeats and restarts, adds punctuation, writes numbers as usual (二零零二年 → 2002年, 十点十五 → 10:15). **语音句末句号** (**按键 → 语音句末句号**) leaves the full stop off in chat fields by default. A word sounding like one in your dictionary becomes yours. Quiet voices are amplified, silence types nothing, and the last words arrive sooner.
- **Long press, swipes and corner hints in one place**: for every keyboard (full, 14/18 keys, nine keys, zhuyin, number pad, function keys, handwriting) they are edited in **设置 → 按键 → 按键字符和快捷键**, once per key, and every keyboard using that key follows; the nine keys' **按键长按** page is merged in, and a **数字键盘** page is new. A key's long-press list holds at most 16 items; the key's own letters and digits move, delete and become first like any other; the popup opens with the first under the finger. A long first item, or a long swipe text, is drawn on the key as its first two characters and 「…」, or as an icon of two lines when even that does not fit. English's long press, swipes and hints are pinyin's. Long press, hints and the key bubble show what is really typed after the Chinese/English punctuation switch. Settings from 0.5 move over by themselves; what does not, or changes, is listed under "After long press and swipes were unified".
- **A swipe up and a swipe down on every key**: each one the long-press first, a shortcut, a text or nothing. A new shortcut **滑选**: after the swipe, slide sideways to select character by character, then up or down to extend by screen lines, as space's cursor slide does. Backspace, space and enter on the symbol, emoji and kaomoji panels and the expanded candidates swipe too.
- **New drawing**: the keyboard, candidate bar, toolbar, code row and panels are drawn by a new engine from the theme; a keyboard setting redraws the keys instead of rebuilding the keyboard.
- **Themes**: made on the web [theme maker](https://sraw.github.io/youmo-ime/theme-maker/) (the app imports, exports and deletes): gradients, translucent keys, animated WebP backgrounds, key state transitions and press motion, **key sounds** per kind of key, your own **SVG icons** and layouts; themes export as format 4.0, older ones converted with the same look. **12 new built-in themes**: 简蓝, 橙风, 素雅, 清心, 墨灰, 液态玻璃, 霓虹赛博, 国风·天青 (the last three animated), 机械键帽 (with key sounds), 奶油, 护眼·纸色, 多巴胺. Each card in the theme list carries its name.
- **Other keyboards' skins (early support)**: **导入主题文件** also takes Baidu (`.bds`, `.bdi`) and unencrypted Sogou mobile (`.ssf`) skins and Trime and FlorisBoard themes, after a confirmation. Support is early: some skins may look wrong or fail to import.
- **在键上划** (**通用输入 → 在键上划**, off by default, one of three): **滑行输入**, **笔画筛选**, and the new **键盘手写**: with nothing typed, write characters straight on the pinyin, table or zhuyin keyboard, no switch to handwriting.
- **常用词** (**词库与短语 → 常用词**) has its own page to edit, import and export, ranked before replacements; a replacement may equal the word itself (to put it first).
- **按键音音量** is a 0–100 slider whose far left is 「系统默认」; letting go plays a click at that volume.

### Smaller changes

- **快速输入** entries can carry a note and go into folders.
- After space's sideways cursor slide, moving up or down moves the cursor a line.
- Horizontal and vertical key gaps are two settings; at 紧凑 rows sit closer and keys are taller.
- Very long text is sent to the field in parts, no longer cut off.
- An edge key's long-press row slides inward.
- Without the voice pack, the toolbar's **microphone** asks for it (no microphone in password fields); space's long press is hold-to-talk by default, with a microphone hint once the voice pack is in.
- Long-press **屏蔽** works on English, stroke lookup, glide, handwriting, emoji and 拆字 candidates too: a blocked English word is no longer completed, predicted or corrected to; a sentence candidate is blocked whole.
- The long-press list editor's dialog sits above the keyboard, and **完成** adds what you typed; a full list says so instead of dropping it.
- New setting **拼音键字母大小写**: letters on Chinese keyboards always lower case, following Shift, or always upper case.
- Nine keys' 1: with nothing typed in English it is `, . ? !` as in pinyin; pinyin's 1 with Chinese punctuation off types `, . ? !`, and the key shows it.
- Function keys' up and down marks each sit at their own place, and settings say which key has no room; backspace's and space's marks follow the icon position settings.
- Screen readers and settings call Shift 「大小写」.
- A theme that fails to draw falls back to a built-in theme at once, and on the next start if the last drawing never finished, with a notice.

### Fixes

- **Words learned after a fresh install were not saved** (since 0.5.x): the learning folder was never created, so learned words lived only in memory and were lost when the system reclaimed the process after switching to another input method. The folder is created now; after upgrading from 0.5.x words are saved from the first key typed (those lost before cannot be recovered).
- Fast typing: a lifted finger counts where it came down, not on the next key.
- Shuangpin's 18 and 14 keys no longer "correct" syllables typed with the ü key.
- In the compact one-handed mode some full-keyboard corner hints (w's 2, a's @) were left out for lack of room: all are drawn now.
- Top-left hints stay inside rounded corners; imported skins lose a 1-pixel line on the key faces.
- Text wider than its key, or outside it, is shrunk or moved back in.

### After long press and swipes were unified

Settings from 0.5 move over by themselves; these do not, or change:

1. Long presses set on the full keyboard's 「其它键」 for keys other than `, . ? ! ~` no longer apply, nor do those of symbol-panel symbols: the panel uses the built-in ones.
2. Separate capital-letter lists differing from the lowercase are gone; Shift shows the lowercase list in capitals.
3. Changing the full keyboard's q and w no longer changes 14/18 keys' QW: edit those on the 14/18-key pages.
4. A key's long press longer than 16 items keeps its first 16.
5. Handwriting's ， long press is the same list as other keyboards' (no `、` `…`), and its 。 has a long press now. 注音九键's key right of ㄖㄥㄩ gets the comma's list (no `、`; add it under the function keys' ，).
6. A digit picked from the nine keys' or 14/18 keys' long press while composing picks that candidate, as the number pad does; it used to type the digit.
7. A comma or full stop swipe set to the long-press first is now drawn and types it; a swipe towards an empty way is a tap.
8. Going back from 0.6.0 to 0.5 does not take long presses changed in 0.6.0; ones changed again in 0.5 are not brought back on the next upgrade (0.6.0's win).

---

## 0.5.2（2026-11-04）

0.5.1 同一天发出，替换成了 0.5.2：0.5.1 在 Android 10–12 上会崩溃（打出带读音的候选时输入法崩溃，例如读音纠正的 jiaose → 角色 jué sè；存过快速输入条目后打开 **快速输入** 管理页时应用崩溃）。装过 0.5.1 的直接覆盖安装 0.5.2。下面是相对 0.5.0 的变化。

0.5.1 went out the same day and was replaced by 0.5.2: on Android 10–12 it crashed (the keyboard on a candidate with a reading, such as a misreading's hint; the app opening the 快速输入 page once it had an entry). Install 0.5.2 over 0.5.1. Below: the changes since 0.5.0.

### 主要变化

- **滑动快捷键**：每个键（全键盘、14/18 键、九键、注音键盘、数字键盘、功能键）上滑或下滑可以执行快捷键，默认上滑是快捷键、下滑是符号，标在键上（**按键 → 滑动**、**快捷键图标位置**、**标点位置** 可以改）。**按键 → 按键字符和快捷键** 一页里改每个键的字符和快捷键。
- **编辑菜单、清除和恢复**：空格上滑弹出全选、剪切、复制、粘贴、撤销，不松手左右挪选一格；退格上滑 **清除**（正在打的、选中的或光标前的全部文字，可撤销）；退格下滑 **恢复** 最近一次清除或连着按退格删掉的一段，放回原处。
- **快速输入可以存自己的条目**：什么都不打时候选栏列出你存的，最近用过的在前，点一条整段上屏；在 **设置 → 词库与短语 → 快速输入** 里加、改、删、搜索、导入导出 `.mb`，剪贴板里长按一条也能 **存为快速输入**。长按"符"在九键和手写上也能进，工具栏可以放 **快速输入** 按钮，快捷键也能设成它。
- **候选词注音**（设置里，默认关）：在中文候选的字上标出拼音，或在右边竖排注音符号，各中文输入法、码表、手写都标，每个字标它自己的声调。
- **注音键盘**：拼音的 **键盘** 多了 **注音九键** 和 **注音全键盘**（大千），用注音符号打拼音的词库，声调可打可不打。
- **主题文件改成新格式 3.0**：主题导出、导入都是 `.theme` 文件（里面仍是 zip，只认 `.theme`）；0.5.0 及更早版本导出的 `.zip` 主题改名成 `.theme` 再导入；更早的版本导入不了 0.5.1 导出的主题。按键的圆角、边框、间距存在主题里，**大小与样式** 里也可以自己设，盖过主题（默认 **跟随主题**）；升级时原来的设置存进正在用的主题（内置主题先复制一份，提示一次）。App 里不再做主题、改主题：0.5.0 的"选择图片…""复制内置主题…"和主题上的编辑按钮没有了，只列出、使用、导入、导出和删除；做主题以后的版本再提供。已有的自己的主题都保留，照常能用。
- **手写的注键和字卡**：手写键盘右边多了 **注** 键，开关候选词注音；手写的单字标出全部读音。长按手写候选里的单字（拆字、笔画查字出的也一样）先显示**字卡**：读音和例词、部首、笔画、拆字、笔顺，下面有 **上屏** 和 **复制**。
- **联想整段话**：完整上屏过 3 次的整段话，打出它的开头就接着给出剩下的部分，各输入法和手写都有；长按可以不再联想或删除。只由中文数字组成的（电话号码、金额）不学。
- **键盘高度「紧凑」**：比「矮」更低（竖屏 20%、横屏 34%），键上的字小一号；五笔的全部字根在紧凑时显示成键名。
- **编码行浮在键盘上方**（默认）：打字时才出现一小条，键盘少一行、按键高度不变，换 14 键、18 键时键盘高度不变；悬浮键盘、单手模式时跟着键盘走。**外观** 里可以改回 **嵌在键盘里**。

### 小改动

- **读音纠正**的读音标在候选的字上方，一字一音，候选栏高度不变；拆字、笔画查字的读音也标在字上方，带声调。
- 有些框只是少学：网址、邮箱、数字框只学词，不学前后搭配；搜索框不出联想、不学联想。本输入法自己的输入框（加词、自定义短语、设置里的搜索）什么都不学。
- 从剪贴板面板粘贴的条目挪到最前（置顶的不动），不再先被条数上限删掉。
- 悬浮键盘的编码行贴在键盘左上角外面，拖到屏幕最上面放不下时换到键盘下边。
- 双拼的 18 键、九键只在微软双拼时显示 `;`。
- 按键对话框的「重置」改叫「恢复此键默认」。
- 0.5.1 以前的备份没有快速输入：恢复它会删掉自己加的快速输入条目，恢复前的确认框里会说。用更早的版本恢复这一版的备份，主题看不到，换回默认主题。

### 修复

- 从最近任务换应用后，键盘留着上一个应用打到一半的拼音和候选：现在跟着清掉。
- 换应用时新应用的输入框有时没拿到焦点，按键变成原样字母进了框：现在只结束换走的那个应用的输入。
- 分屏时接着实体键盘按 Ctrl+空格（或别的让屏幕键盘收起的键），输入法会崩溃：现在不再崩溃。
- 从上游 Fcitx5 for Android 的备份恢复后，输入法列表只剩英文，拼音、双拼和五笔等码表都没了，繁体也关了（0.5.0 起）：现在列表和繁体都恢复。上游的拼音、双拼方案、码表等设置仍不带过来，恢复后到设置里重新选。

### Main changes

- **Swipe shortcuts**: every key (full, 14/18 keys, nine keys, zhuyin, number pad, function keys) can run a shortcut on a swipe up or down; by default up is the shortcut and down the symbol, both marked on the key (**按键 → 滑动**, **快捷键图标位置**, **标点位置**). **按键 → 按键字符和快捷键** edits each key's characters and shortcuts on one page.
- **Edit menu, clear and restore**: swipe up on space for select all, cut, copy, paste and undo, picked by sliding sideways; swipe up on backspace to **清除** (what is typed, the selection or all text before the cursor, undoable); swipe down on backspace to **恢复** the last clear or run of backspaces, put back in place.
- **Quick input keeps your own entries**: with nothing typed the bar lists yours, recent first, a tap types one whole; add, edit, delete, search and import/export `.mb` in **设置 → 词库与短语 → 快速输入**, or long-press a clipboard entry for **存为快速输入**. Long-pressing 符 works on the nine keys and handwriting too; a **快速输入** toolbar button and shortcut are available.
- **候选词注音** (a setting, off by default): pinyin above each Chinese candidate's characters, or zhuyin beside them, in every Chinese input method, tables and handwriting included, each character in its own tone.
- **Zhuyin keyboards**: pinyin's **键盘** adds **注音九键** and **注音全键盘** (大千), typing the pinyin dictionary in zhuyin, tones optional.
- **Theme files are a new format, 3.0**: themes are exported and imported as `.theme` files (a zip inside; only `.theme` is imported). Rename a `.zip` theme from 0.5.0 or earlier to `.theme`, then import it. Earlier versions cannot import 0.5.1's themes. Key corners, borders and gaps are stored in the theme, and **大小与样式** can override them (default **跟随主题**); on upgrade the old settings are saved into the theme in use (a built-in one is copied first, with one notice). The app no longer makes or edits themes: 0.5.0's "选择图片…", "复制内置主题…" and the edit button are gone; it lists, applies, imports, exports and deletes them, and making themes returns in a later version. Your existing custom themes are kept and keep working.
- **Handwriting's 注 key and character card**: a **注** key on the handwriting keyboard toggles 候选词注音; handwritten characters show all their readings. Long-pressing a handwritten character (or one from `u` 拆字 or stroke lookup) opens its **card**: readings with example words, radical, stroke count, parts and stroke order, with **上屏** and **复制**.
- **Whole-phrase prediction**: a phrase committed whole 3 times is offered in full once its start is typed, in every input method and handwriting; its long press turns it off or deletes it. Phrases of Chinese numerals alone (phone numbers, amounts) are not learned.
- **Keyboard height 紧凑**: lower than 矮 (20% upright, 34% turned), with smaller key text; Wubi's full roots show as key names at 紧凑.
- **Code row floating over the keyboard** (default): a strip shown only while typing, so the keyboard is a row shorter with keys the same height and keeps its height on 14 and 18 keys; it follows the floating and one-handed keyboards. **外观** can set it back to **嵌在键盘里**.

### Smaller changes

- The **misreading hint**'s reading sits above the candidate's characters, one syllable each, the bar's height unchanged; 拆字 and stroke lookup readings sit above too, with tones.
- Some fields learn less: URL, email and number fields learn words but not what goes with what; search fields neither predict nor learn predictions. The app's own fields (adding words, custom phrases, settings search) learn nothing.
- An entry pasted from the clipboard panel moves first (pinned ones stay), no longer the first the limit drops.
- The floating keyboard's code row sits outside its top left corner, below it when dragged to the top of the screen.
- Shuangpin's 18 and nine keys show `;` only under 微软.
- The key dialog's 「重置」 is now 「恢复此键默认」.
- A backup from before 0.5.1 has no quick input: restoring it deletes your own quick input entries, as the confirmation says. Restoring this version's backup in an earlier version loses its themes and goes back to the default theme.

### Fixes

- After switching apps from recents, the keyboard kept the previous app's half-typed pinyin and candidates: they are now cleared too.
- Switching apps sometimes left the new app's field unfocused, its keys typed as plain letters: only the app switched away from has its input ended now.
- In split screen with a hardware keyboard, Ctrl+Space (or another key that hides the on-screen keyboard) crashed the input method: it no longer does.
- Restoring a backup from upstream Fcitx5 for Android left only English in the input method list, pinyin, shuangpin and the tables (Wubi and the like) gone and 繁體 off (since 0.5.0): the list and 繁體 are restored now. Upstream's pinyin, 双拼 scheme and table settings are still not carried over: choose them again in settings.

---

## 0.5.0（2026-11-02）

### 主要变化

- **笔画筛选**（设置里的开关，和 **滑行输入** 二选一，开一个自动关另一个）：打了拼音后在键盘上画一笔（横、竖、撇、点、折），只留第一个字这样起笔的候选，再画就按这个字的笔顺往下筛。
- **打字更快、占内存更少**：引擎少做重复的查找和计算，九键尤其明显；改了设置后头几个键不再变慢；学到的词多了以后每按一个键占的内存少了很多，不再越用越慢。
- **拼音、双拼、英文各一个输入法，键盘自己选**：每个输入法的设置页有 **键盘** 一项（拼音：全键盘 / 18 键 / 14 键 / 九键；双拼：全键盘 / 18 键 / 14 键 / 九键；英文：全键盘 / 九键），打字时也能在 ⋯ → **键盘** 里切换，工具栏还可以放一个 **键盘** 按钮。
  **九键拼音并入了拼音**：升级后原来用九键拼音的，拼音的键盘自动设成九键，键盘上提示一次「九键拼音已并入拼音，在 ⋯ → 键盘里切换」；两个都启用过的，按已启用列表里靠前的那个定键盘。九键的设置在拼音设置页里单独一栏「九键」。
  **双拼也有 14 键了**（微软双拼除外）。**英文的九键也在英文的「键盘」里选**：九键拼音上不再有【中/英】键，去英文统一用地球键。
- **双拼只留小鹤、微软、自然码**：紫光、智能ABC、中文之星、拼音加加、国标去掉了，用这些方案的升级后改成小鹤并提示一次；新装默认小鹤，升级时没选过方案的仍是自然码。学到的词原样保留。微软双拼照旧没有 14 键，选了 14 键时按 18 键显示。
- **工具栏按钮可以自己定**（设置 → 按键 → **工具栏按钮**）：拖动排顺序、勾选要显示的，分成展开的工具栏里和一直在栏右边的两组；⋯ 和菜单键固定不能去掉，右边放不下的按钮挪进展开的工具栏。
- **剪贴板切词**：长按一条选 **切词**，把它切成一块块（邮箱、网址、数字、英文单词、中文词），点一块选中，按点的先后编号，点 **上屏** 按这个顺序拼起来输入，**重选** 清空所选；从一块横着滑过去可以一次选中一串，像相册里选照片。返回键回到剪贴板列表。
- **剪贴板历史可以不限条数**：条数上限里多了 **无上限**；把上限调低会删掉条目时先问一句。
- **按输入框换键盘**：数字、电话、日期时间框直接打开数字键盘，旁边的键按框要的换掉；网址框、邮箱框的候选栏给出常用后缀和 **记住打过的邮箱地址**（设置 **网址和邮箱**，可以改后缀、关掉记忆、全部清空），记住的地址跟着学习备份走。
- **码表的细节**：码表多了「拼」键，按下后用拼音查字，查到的字上屏、不学字母；仓颉的键上可以显示字根、五笔的键上显示字根或键名（在各自的设置页里选）；打字时回车键显示「确定」；分体键盘上码表多出的键也在 L 后面。

### 小改动

- **读音纠正**的提示在简拼、只打了一部分或混打时也出（`xxxuez`、`xinxinxuez` 都标出「莘莘学子」的正确读音）；只给已有的候选标注，不改排序；双拼不提示。
- 九键打字时按 0，先上屏第一个候选再输入 0。
- 拼音 18 键上显示 L，键上和长按都不再有 `;`。
- 码表和英文里也能用自定义短语，最多排第二，空格照旧上屏编码或单词的第一个；内置的 rq/sj/xq（日期、时间、星期）在全拼的各种键盘上都有，双拼没有。
- 改了要重建键盘的设置（主题、候选设置等）：没选的拼音清掉不上屏；英文打到一半的词、手写还没上屏的字照样上屏留下。
- 不再转换 0.3.0 及更早版本学到的词：从这些版本升级，先升到 0.4.x，打几个字、停一下，再升到新版；直接升级的话以前学到的词不再读进来，手动添加的词、屏蔽的词和码表（五笔等）保存的词照样保留，码表的「调频」回到默认（关，到码表设置里打开），从 0.3.0 直接升级也一样。上游 Fcitx5 拼音（libime）学到的词也不再读进来。0.3.1 到 0.4.0 期间一次也没打开过的码表，以前保存的词仍在这个码表里，但不再同时加进拼音。
- 在新版里恢复 0.3.0 及更早版本导出的备份 zip 会被拒绝，并提示先在 0.4.x 里恢复、打几个字、停一下、重新备份。

### 修复

- 自定义短语在 14 键、18 键、九键和双拼九键上不起作用（内置的 rq/sj/xq 也不出）：现在按设定的位置出。
- 打到一半改键盘设置、换主题后，候选栏和拼音栏卡住或空着：现在改这类设置先清掉没选的拼音，重建的键盘接着显示引擎的候选。
- 「通用输入」的设置（联想、档位、模糊音等）、已启用的输入法和标点，在清理软件清掉 `Android/data` 或启动时外部存储不在之后悄悄回到默认：现在存在应用自己的目录里，升级后第一次启动自动搬过去，读不出来会提示、不再用默认值覆盖。

### Main changes

- **Stroke filter** (笔画筛选, a switch exclusive with 滑行输入): after typing pinyin, draw one stroke on the keyboard to keep only candidates whose first character starts with it; further strokes follow its stroke order.
- **Faster, lighter typing**: the engine repeats fewer lookups, the nine keys most of all; the first keys after a setting change no longer lag; with many learned words each key allocates far less, so typing no longer slows down as it learns.
- **One pinyin, one shuangpin and one English input method, each with a keyboard to choose**: each input method's page has **键盘** (pinyin: full / 18 keys / 14 keys / nine keys; shuangpin: full / 18 / 14 / nine keys; English: full / nine keys), switchable while typing in ⋯ → **键盘**, and the toolbar can carry a **键盘** button.
  **九键拼音 is merged into pinyin**: whoever used it gets pinyin on the nine keys and one notice on the keyboard; with both enabled, the one earlier in the enabled list decides. The nine keys' settings are a section 「九键」 on pinyin's page.
  **Shuangpin gets the 14 keys** (not 微软). **English's nine keys are chosen in English's 键盘**: pinyin's nine keys lose the 中/英 key; English is reached by the globe key.
- **Shuangpin keeps 小鹤, 微软 and 自然码**: 紫光, 智能ABC, 中文之星, 拼音加加 and 国标 are gone; their users are moved to 小鹤 with one notice. New installs start on 小鹤; an upgrade that never picked a scheme stays on 自然码. Learned words are kept. 微软 still has no 14 keys and shows the 18 keys when 14 is chosen.
- **Toolbar buttons of your own** (Settings → 按键 → **工具栏按钮**): drag to order, tick to show, in the expanded toolbar or always on the bar's right. ⋯ and the menu key stay; buttons without room move into the expanded toolbar.
- **Clipboard 切词**: long-press an entry, pick **切词** to split it into pieces (emails, URLs, numbers, words, Chinese words); tap pieces to pick them, numbered in tap order, **上屏** types them joined, **重选** clears; swipe sideways across pieces to pick a run at once, as in a photo grid. Back returns to the clipboard list.
- **Unlimited clipboard history**: the limit has a **无上限** value; lowering it asks first when entries would be deleted.
- **Keyboards by field type**: number, phone and date/time fields open a number pad with keys suited to the field; URL and email fields offer suffixes and **记住打过的邮箱地址** on the candidate bar (setting **网址和邮箱**: edit suffixes, turn memory off, clear all); remembered addresses travel in the learning backup.
- **Table details**: a 拼 key looks up characters by pinyin (the pick goes in, no letters learned); 仓颉's keys can show roots and 五笔's roots or key names (chosen on their pages); enter shows 确定 while composing; a table's extra key sits after L on the split keyboard too.

### Smaller changes

- The **misreading hint** also shows on 简拼, half-typed and mixed input (`xxxuez`, `xinxinxuez` mark 莘莘学子's reading); it only labels candidates already shown and changes no order; not in shuangpin.
- 0 on the nine keys while typing commits the first candidate, then 0.
- Pinyin's 18 keys show L, with no `;` on the key or its long press.
- Custom phrases in tables and English too, at most second, so space still commits the code's or word's first; the built-in rq/sj/xq on every full-pinyin keyboard, not in shuangpin.
- A setting that rebuilds the keyboard drops unpicked pinyin; a half-typed English word or a handwritten character not yet committed is committed and kept.
- What 0.3.0 and earlier learned is no longer converted: upgrade to 0.4.x, type a few characters and pause, then upgrade further; upgraded directly, the words learned before are not read; words added by hand, blocked words and the phrases a table (Wubi and the like) saved are kept, and a table's 调频 (order by use) goes back to its default, off (turn it on in the table's settings), straight from 0.3.0 too. What upstream Fcitx5's pinyin (libime) learned is not read either. A table never opened from 0.3.1 to 0.4.0 keeps the phrases it saved before, but no longer adds them to pinyin as well.
- A backup zip exported by 0.3.0 or earlier is refused, with a note to restore it in 0.4.x, type a few characters and pause, and back up again first.

### Fixes

- Custom phrases did nothing on the 14, 18 and nine keys and 双拼九键 (nor the built-in rq/sj/xq): they now come at their set position.
- The candidate and pinyin bars stuck or empty after changing a keyboard setting or theme mid-typing: such a change now drops unpicked pinyin, and the rebuilt keyboard shows the engine's candidates.
- 通用输入's settings (联想, 档位, fuzzy pinyin…), the enabled input methods and punctuation quietly reset after a cleaner emptied `Android/data` or a start without external storage: they now live in the app's own storage, moved on the first start, and one that cannot be read is reported, never overwritten with defaults.

---

## 0.4.0（2026-10-26）

### 主要变化

- **导入的词库占的空间少了六成**：导入的词库压缩存放，合成的文件也更紧凑。导入雾凇拼音（rime-frost）后占用从约 190 MB 降到约 75 MB，打字速度不变。
  从 0.3.1 或 0.3.2 升级后第一次启动会在后台转换一次（雾凇拼音约一两分钟），空闲栏显示「正在升级词库格式」和进度，这期间打不出导入的词。
  **装回 0.3.2 时**，并入基础词库的导入词库在 0.3.2 里看不到、打不出；文件还在，再升级回来就又有了。
- **始终显示悬浮条**（设置 → 外观，默认关）：键盘停在底部时也有那条拖动条；长按条中间的短横，键盘就变成悬浮键盘停在手指下面，不松手可以接着拖，拖回底部松手又放回去。
- **拼音 14 键**（输入法 → 拼音 → **键盘**）：两个字母一个键，键大一倍，和讯飞的「拼音双键」一样。点在键的左半或右半，优先读成那一边的字母，已经学到的顺序仍然优先；编码行右边有音节条，从左往右点音节定下来。这是初步支持，欢迎反馈。
- **双拼 18 键和九键双拼**（输入法 → 双拼 → **键盘**）：每个方案都能用分组的 18 键或九宫格；音节条上也有声母，点一个就定下这个字的声母。九键双拼重码很多，要多选几次。这是初步支持，欢迎反馈。
- **语音说到最后一个字就松开也不丢字**：松开后再录 0.3 秒；声音小时自动放大再识别。

### 小改动

- **候选字号**可调 14–28 sp：候选栏、联想和展开的候选跟着变，按键高度不变。实体键盘候选窗的字号改名为 **浮动候选窗字号**。
- **键盘底部边距**多了「贴底」：隐藏了手势条、键盘下面却还空着一条的手机，键盘可以贴到屏幕最下面。
- 复制、删词、屏蔽等的提示合成一种提示条：能撤销的停 6 秒，连着做几次时计数累加，不再一条盖一条。
- 动画都更短（最长 150 ms）；**禁用动画** 和系统的"移除动画"现在关掉键盘里的全部动画。
- 全拼打过两次、在简拼下提到第三的词，遇上表情候选时仍是第三，表情往后挪一位（全拼打过两次「售价」后，`shouj` 出「手机、收集、售价、📱」；0.3.3 是表情第三、这个词第四）。
- 快速输入（长按「符」）不再给英文单词提示；颜文字、`:表情名:` 和 `\符号名` 照旧。
- 系统「文件」应用里不再显示幽默输入法的数据目录。
- 输入法框架换成了本项目按 Fcitx5 用 Kotlin 重写的版本，安装包里不再带原生的 Fcitx5。打字、设置、标点、繁体、快速输入和 Unicode 输入照旧，
  设置文件原样沿用，升级后不用重新设置。想装回旧版本，先「备份全部」再卸载、装旧版、从备份恢复（见使用说明的常见问题）。
- 实体键盘上去掉了几个原生 Fcitx5 自带、本来就少有人用的快捷键：Ctrl+; 剪贴板历史、韩文的 Hangul_Hanja / Hangul_Romaja 键、Super+空格切换输入法组（只有一个组，原来也不起作用）。
  Ctrl+.（中英文标点）、Ctrl+Shift+F（简繁）、快速输入和 Unicode 输入的快捷键照旧。
- 语音开始时先显示「准备中…」，麦克风真正开始收音才变成「正在听…」并轻震一下；2 秒收不到声音时显示「麦克风没有声音」（多半是麦克风开关关了或别的应用在录音）。
- 语音面板上松开后马上点回车：等这句上屏后再回车，发出去的不是空消息；退格照常马上删。
- 候选之间的空隙跟着候选字号变，字小时一页放得下更多候选；单个字仍不窄于 32 dp，便于点。
- 拼音 14 键、双拼 18 键和九键双拼上没有中/英键，空格更宽；到英文按 🌐。
- 手工改配置文件才能改的几项不再生效：`config/config` 里的全局项（比如 `DefaultPageSize`），`chttrans.conf` 里的 `Engine=Native` 和自定的 OpenCC 配置（只有从上游 fcitx5-android 带来的配置才会有）。界面上能改的设置都不受影响。
- Unicode 输入（长按 123）不带 `U+` 也能按编码找字，比如 `4e2d` 出「中」（14 键上打不出 `+`）。
- **备份全部** 完成后提示「已备份到 <文件名>」。

### 修复

- 从备份恢复时，设置、自定义短语和标点现在完全以备份为准：备份之后在手机上新加的自定义短语、改过的标点会被去掉，不再和备份混在一起。
- 语音输入时咳嗽、清嗓子、喘气不再打出「咳咳」「哼哼」「Huh」。
- 按住说话时，0.3.3 在麦克风还没开始收音时就显示「正在听」，刚开口的约 1 秒会丢；现在等真正收音才提示开始说。
- 开着英文标点时，用 TalkBack 按地球键切回拼音，读到的输入法名不再在一秒多里还是「英文」。
- 在键盘上改的设置（比如切到繁體）现在马上保存，切完立刻强行停止应用也不会丢。

### Main changes

- **Imported dictionaries take 60% less space**: they are stored compressed, and the compiled file is more compact. With rime-frost
  imported, storage goes from about 190 MB to about 75 MB, with typing as fast as before. The first start after upgrading from 0.3.1 or 0.3.2
  converts them in the background (a minute or two for rime-frost); the idle bar shows 「正在升级词库格式」 and its progress, and imported
  words cannot be typed until it ends. **Going back to 0.3.2** hides dictionaries imported into the base dictionary there: the files stay,
  and they return when you upgrade again.
- **始终显示悬浮条** (Settings → 外观, off by default): the drag strip shows while the keyboard is docked too; long-press the
  handle in its middle and the keyboard floats under your finger, to drag on without lifting, and docks again when dropped at the bottom.
- **Pinyin 14 keys** (输入法 → 拼音 → **键盘**): two letters a key, keys twice as wide, like iFlytek's 拼音双键. Tapping the left or right
  half of a key favours that half's letter, while orders you have taught it still come first; a strip of syllables on the code row fixes the
  reading left to right. This is preliminary support; feedback welcome.
- **Shuangpin 18 keys and nine keys** (输入法 → 双拼 → **键盘**): every scheme works on the grouped 18 keys or the nine-key grid; the
  syllable strip also shows initials, and tapping one fixes that character's initial. Nine-key shuangpin has many clashes, so expect to pick more.
  This is preliminary support; feedback welcome.
- **Voice keeps the last word**: it records 0.3 s more after you let go, and quiet speech is boosted before recognition.

### Smaller changes

- **候选字号** (candidate text size) is adjustable, 14–28 sp: the candidate bar, predictions and the expanded list follow, keys keep their
  height. The hardware keyboard's candidate window setting is renamed **浮动候选窗字号**.
- **键盘底部边距** (bottom padding) gains 「贴底」 (flush): on phones that hide the gesture bar yet leave a strip under the keyboard, the
  keyboard can sit at the very bottom.
- Notices for copy, delete, block and the like are one kind of notice bar: one that can be undone stays 6 seconds, and repeating the
  action adds to its count instead of covering it with another.
- Animations are shorter (150 ms at most); **禁用动画** and the system's "Remove animations" now turn off every animation in the keyboard.
- A word typed twice in full and lifted to third under its initials stays third when an emoji candidate shows: the emoji moves a place down
  (售价 typed twice in full, `shouj` gives 手机, 收集, 售价, 📱; 0.3.3 put the emoji third and the word fourth).
- Quick input (long-press 「符」) no longer suggests English words; kaomoji, `:emoji-name:` and `\symbol-name` work as before.
- The system Files app no longer shows Youmo's data folder.
- The input method framework is now this project's Kotlin port of Fcitx5; the APK no longer carries native Fcitx5. Typing, settings, punctuation,
  traditional output, quick input and Unicode input work as before, and the settings files are kept as they are: nothing to set again after
  upgrading. To go back to an older version, 「备份全部」 first, then uninstall, install the old version and restore the backup (see the manual's FAQ).
- A few hardware-keyboard shortcuts native Fcitx5 brought along, rarely used, are gone: Ctrl+; (clipboard history), the Korean Hangul_Hanja /
  Hangul_Romaja keys, and Super+Space to switch input method groups (there is only one group; it did nothing before either).
  Ctrl+. (Chinese/English punctuation), Ctrl+Shift+F (simplified/traditional) and the quick input and Unicode shortcuts stay.
- Voice shows 「准备中…」 first and 「正在听…」 with a short vibration once the microphone really delivers sound; after 2 s without sound
  it shows 「麦克风没有声音」 (the microphone switch is likely off, or another app is recording).
- On the voice panel, Enter pressed right after letting go waits for the text, then acts, so a chat does not send an empty message; delete acts at once.
- Candidate spacing follows the candidate text size, so small text fits more candidates on a page; a single character stays at least 32 dp wide to tap.
- Pinyin 14 keys, shuangpin 18 keys and nine-key shuangpin have no 中/英 key, and a wider space bar; 🌐 gets to English.
- Settings that only a hand-edited config file could change no longer apply: global items in `config/config` (such as `DefaultPageSize`), and
  `Engine=Native` or a custom OpenCC profile in `chttrans.conf` (found only in configs carried over from upstream fcitx5-android). Every setting
  the app shows is unaffected.
- Unicode search (123 held) finds a code without `U+` too, `4e2d` giving 中 (the 14 keys have no `+`).
- **备份全部** says which file it wrote once done.

### Fixes

- Restoring a backup now takes settings, custom phrases and punctuation wholly from the backup: phrases added or punctuation changed on the
  phone after the backup are dropped instead of mixed in.
- In voice input, coughs, throat clearing and breathing no longer type 咳咳, 哼哼 or "Huh".
- Hold-to-talk: 0.3.3 showed 正在听 before the microphone was on, and about the first second was lost; it now says so only once sound comes in.
- With English punctuation on, TalkBack no longer reads the old input method's name for over a second after the globe key
  switches back to pinyin.
- Settings changed from the keyboard (such as switching to 繁體) are now kept even if the app is stopped right away.

---

## 0.3.3（2026-10-24）

### 修复

- 全拼打过的词，简拼下也会往前排：完整拼音打过两次的词（比如「奉化」），在简拼 `fh` 下排到第三；简拼下改选过的词，打完整拼音时至少排第二。简拼的第一个照旧按你在简拼下的选择。双拼、九键里是完整的和打一半的互相带，只在各自的键盘里。

### Fixes

- Words typed in full pinyin now move up under their abbreviation too: a word typed in full twice (奉化, say) comes third under `fh`; a word picked over the first under an abbreviation is at least second when typed in full. The first under an abbreviation still follows your picks there. In 双拼 and on the nine keys, keys typed in full and keys typed in part lift each other the same way, each keyboard on its own.

---

## 0.3.2（2026-10-23）

### 主要变化

- **导入大词库不再崩溃**：导入的词库现在在导入时整理一次，存成本应用自己的词库文件，弹出键盘时不再整个读一遍。导入 190 万词的词库（比如 rime-frost）后，
  键盘的内存占用和没导入时差不多。0.3.1 里导入过词库的，升级后第一次打开会在后台转换一次，空闲栏显示「正在升级词库格式」和进度。
- **导入前先看格式**：导入时先分析文件：编码（UTF-8、GBK、UTF-16）、表头、哪一列是词、哪一列是拼音、第三列是概率、代价还是词频。确认框里写明认出了什么；
  看不准的就说「格式不支持」和原因，不会导错。第三列按认出的含义参与排序。导入有进度条，可以取消。
- **最低系统版本改为 Android 10**：Android 6–9 的手机装不了这个版本。

### 小改动

- 几个基础词库开关、删除时会重新整理，词库页上这一行显示「正在更新」。
- 并入用户词库的词表最多 10 万词（导入过的加起来算），更大的请并入基础词库；自己导出的备份不受限。
- 关掉「用我的输入习惯」时，开着的基础词库照常出词，五笔等码表和拼音一样。

### 修复

- 修复导入很大的词库后，每次弹出键盘都内存不足、输入法反复崩溃的问题。

### Main changes

- **Large dictionaries no longer crash the keyboard**: an imported dictionary is now converted once, at import, into the app's own dictionary file, and showing
  the keyboard no longer reads it whole. With a 1.9-million-word dictionary (rime-frost, say) the keyboard uses about as much memory as without it.
  Dictionaries imported in 0.3.1 are converted once in the background on the first start after the upgrade; the idle bar shows 「正在升级词库格式」 with its progress.
- **The format is checked before an import**: the file's encoding (UTF-8, GBK, UTF-16), header, which column holds the word and which the pinyin, and whether the third
  column is a probability, a cost or a frequency. The confirm dialog says what was found; a file it cannot read with confidence is refused with the reason, never
  imported wrongly. The third column ranks words by what it was found to mean. Imports show their progress and can be cancelled.
- **Android 10 or later is now required**: phones on Android 6–9 cannot install this version.

### Smaller changes

- Turning a base dictionary on or off, or deleting one, rebuilds them; its row on the dictionary page shows 「正在更新」 meanwhile.
- A word list merged into the user dictionary may hold at most 100,000 words (all such imports together); larger ones go into the base dictionary. Your own exported backup is exempt.
- With 「用我的输入习惯」 off, the turned-on base dictionaries still offer their words, in 五笔 and the other tables as in pinyin.

### Fixes

- Fixed the keyboard running out of memory, and the input method crashing again and again, after a very large dictionary was imported.

---

## 0.3.1（2026-10-22）

### 主要变化

- **九键英文**：九键拼音的底排多了 **中/英** 键（和搜狗一样），切到九宫格的英文。按完一个词的键就出候选（`4663` 是 good、home、gone），空格上屏第一个；
  1 键打词时是撇号（don't），⇧ 在原来"重输"的位置。长按选的字母定进正在打的词，词库里没有的词这样打出来就记住；
  没有词对得上时显示每个键的第一个字母，不打出数字。九键拼音的设置里可以改成连按（像老式手机）；网址、邮箱框里总是连按。
  输入法列表里的"英文"照旧是全键盘。
- **学词更稳、更快**：输入法学你的词的方式重写了。学到的顺序更稳定，不会因为偶尔选错一次就乱掉；常用的词更快排到前面、更快成为你的词；
  置顶按输入方式分别记住。旧版本学到的东西第一次打开时自动转过来。
- **导入的词**：从别的输入法导出的词表、搜狗细胞词库（.scel）导进用户词库时，不再算你加的词，而是"导入的词"：只在一段输入的开头出现，
  排在词库同音词后面，不进整句、不进语音、不出联想，上屏两次才成为你的词；五笔等码表也能打出它们，排在码表自己的词后面。
  词库与短语 → 导入的词 里按批列出，可以整批撤掉（马上能撤销）。导入大词表时不再提示改导基础词库。
- **学习的控制**：工具栏 **⋯** 里有 **不用我的输入习惯**（借手机时键盘像刚装好，不学也不用你的记录）和 **清掉最近**（10 分钟、1 小时、今天）；
  用户词库里的 **清空学到的** 逐项写明清什么、留什么，可以选全部清空。
- **学习备份**：用户词库 → 学习备份。默认开着自动备份（第一个打字日一份，之后每 7 个打字日一份，留最近 2 份），能另存一份到看得见的文件夹；
  恢复（包括 **备份全部** 的恢复）改为和手机上的合并，恢复前自动存一份，可以 **退回恢复前**。用户词库的 **导出** 改存成 `.fxlb` 备份文件，不再导出纯文本。
- **长按候选的菜单**：改为 **删除**（你的词、导入的词）、**忘掉学到的**（词库自带的词）、**固定首位**、**屏蔽**、**不再联想**；码表里屏蔽只对这串码生效。
  硬件键盘上在高亮的候选上按 Shift+Delete 也是删除或忘掉学到的。手写和联想也从你的选取中学习。
- **码表**：去掉"自动造词"和它的两个设置，一个字一个字打的不再自动成词；"常用字词排前面"改名 **调频**，新装时关（升级前用过的码表照旧开着）。

### 小改动

- 应用界面只保留简体中文、繁体中文和英文。
- 英文：只是打过几次的词不再免于自动改正；改回过一次或手动添加的词才不再被改。
- 九键长按数字键：弹出一行「大写字母 数字 小写字母」（2 键是 `A B C 2 a b c`），选哪个直接上屏哪个；符号在上面，不再用横线隔开。
- 九键在网址、邮箱输入框里，左边那一列换成 `/`（邮箱是 `@`）、`.`、`.com` 等网址邮箱用的符号；底排和平常一样，地球键还在。
- 长按弹出的字符框变小了，九键的也和字母键一样小，浮在键的上方。手指稍微挪一点就换一个字符（不用挪到它正上方），换时轻振一下（跟随「按键振动」）；挪过头停在头尾，挪到空位选最近的；往下滑出键再松开是不选。
- 悬浮键盘的四角跟着「按键圆角」：选直角时悬浮键盘也是直角。
- 悬浮键盘的拖动条变窄了，默认放在键盘下面（设置里 **悬浮键盘拖动条** 可以改回上面）。拖到最低处，底部展开一条框并振一下，松手就放回底部；拖回去再松手照常悬浮。

### 修复

- 修复了一些学习前文（前面打的词）时的问题：输入框里原有文字后面选的词，现在也会记住和前面那个词的搭配。
- 键盘里的提示（复制、剪切、清掉最近的结果等）改为显示在键盘上方。以前用的是系统提示，Android 13 起没开通知权限时不显示。

### Main changes

- **English on the nine keys**: the nine-key pinyin layout gains a **中/英** key for nine-key English. A word's keys offer candidates (`4663` gives good, home, gone),
  space commits the first; 1 is an apostrophe inside a word, ⇧ sits where 重输 was. A letter picked by long press is fixed in the word, so a word the
  dictionary lacks is typed and remembered that way. Multi-tap is an option, and always on in address and email fields. The English input method stays a full keyboard.
- **Steadier, faster learning**: how the keyboard learns your words was rewritten. What it learned stays steady instead of shifting after one odd pick,
  the words you use come up and become yours sooner, and pins are kept per input method. What an older version learned is carried over on first start.
- **Imported words**: word lists and Sogou .scel files imported into the user dictionary become imported words, behind the dictionary's words of the same
  reading until you use them, and yours after two commits. 词库与短语 → 导入的词 lists each import, which can be taken back as a whole.
- **Learning controls**: the toolbar's **⋯** has **不用我的输入习惯** (a borrowed phone gets a fresh keyboard) and **清掉最近** (10 minutes, an hour, today);
  **清空学到的** says what it clears.
- **Learning backups**: automatic backups on by default, a copy saved where you can see it, and restores that merge with the phone, with **退回恢复前**.
  The user dictionary's export is now such a backup file (`.fxlb`).
- **Long press on a candidate**: **删除**, **忘掉学到的**, **固定首位**, **屏蔽** and **不再联想**, each with an undo. Handwriting and 联想 learn from your picks too.
- **Code tables**: 自动造词 is gone; 常用字词排前面 is now **调频**, off on new installs (kept on for tables used before the upgrade).

### Smaller changes

- The app's interface is in Simplified Chinese, Traditional Chinese and English only.
- English: a word only typed a few times is no longer spared autocorrection; one you reverted once or added yourself is.
- Nine keys: a digit key's long press shows `A B C 2 a b c`; address and email fields put `/` or `@`, `.` and `.com` in the left column.
- Long-press popups are smaller and float above the key; a small move changes the pick, with a light vibration; sliding down off the key picks nothing.
- The floating keyboard follows 按键圆角, has a slimmer handle below it by default, and docks when dropped at the bottom.

### Fixes

- Several fixes to learning the word before: a word picked after text already in the field now learns its pairing with that text.
- What the keyboard tells you (copied, cut, what 清掉最近 did) now shows above the keys. It used system toasts, which Android 13 and later hide while the app may not post notifications.

---

## 0.3.0（2026-10-19）

### 主要变化

- **滑行输入**：手指在字母上划过一个词，抬起就出候选。英文、全拼、双拼、九键和码表都能滑（手写除外），自己加的词也能滑出来，
  屏蔽的词不会出现。网址、邮箱和密码框里不能滑：这些内容不是词，滑行只会猜出错的词，密码框里也看不见滑错了什么。默认关，在「通用输入」里打开。
- **表情候选**：打出的字词有对应表情时，候选里从第三个起给出至多两个，全拼、双拼、九键、码表都有；码表编码打满直接上屏时，表情改在联想栏最前面，点了替换刚上屏的词。
  表情面板可以按拼音搜索（`xiao` 找笑、`dz` 找点赞）。
- **拆字**：不会读的字按部件打：先按 u，再打各部分的全拼，`uniuniuniu` 出「犇」，`ushuishuishui` 出「淼」。只有全拼有，可以关掉。
- **算式结果**：打完算式再打 =，候选栏上给出结果（0.1+0.2 是 0.3）；除以零、太大的数这类算不了的不给。
- **自带的日期时间**：打出「日期」「时间」「星期」时，第三个候选起给出今天的日期、现在的时间、星期几，全拼、双拼、九键、码表都有；全拼里 rq、sj、xq 也行。
  删掉的自带短语不再出现，开关在「通用输入」。
- **单手模式和悬浮键盘**：键盘可以缩到一边单手打，再打开时回到上次的那一边；悬浮键盘缩成小窗浮在应用上面，按住顶上的横条拖到哪里就停在哪里，下次打开还在。
- **设置重新整理**：首页铺平成 10 项；各输入法共用的选项（联想、表情、滑行、模糊音、标点、性能档位）都放在「通用输入」，
  每个输入法的页面只留自己的选项。词库分成「用户词库」和「基础词库」，导入只有一个入口，导入时问放进哪一个。
- **语音识别更懂口音**：识别模型为带口音的普通话做了微调。

### 小改动

- 往用户词库导入超过 1000 个词时，提示建议改放基础词库，并说明两者的区别（导入自己导出的文件不提示）。
- 导出用户词库时标出学到的词，再导入时仍算学到的词；旧的导出文件导回来算手动加的词。
- 导入的词全部进码表；导入的词在拼音里打过一次，就算你自己的词。
- 语音：手动加的词和导入的词优先识别，学到的词照顾得轻一些，屏蔽的词不照顾。
- 九键：打字时长按数字键，直接选对应序号的候选。
- 九键「连按选字母」改成严格：打开时快速连按就是第几个字母（44 是 h），关着时每按一下都是一个键；1 键连按换标点也跟着这个设置。
  **默认改为关**，没改过这个设置的用户升级后是关。
- 剪贴板里点一条粘贴后回到键盘（「剪贴板与表情」里的「粘贴后回到键盘」，默认开）。
- 有候选或联想时，长按 ⌄ 收起键盘（点一下仍是展开）。
- 文本编辑面板复制、剪切后提示「已复制」「已剪切」，复制后退出选择；隐藏的密码框里复制不提示。
- 本应用自己的输入框什么都不学。
- 手写连写多个字后选词，整段记成一个词（和拼音一样）。
- 滑行出的英文词跟点击一样大写：输入框要求才大写，专有名词保持原样；在词或标点后面滑会自动补空格，撤回滑出的词连空格一起删。
- 语音版的许可页补上 LibriSpeech 的署名。
- 帮助文档补全。
- 粗俗的词等第一页之后才出，多收了一些这类词。
- 「忘记词汇」只在有东西可忘的候选上出现。
- 点自定义短语打开编辑框，里面可以删除。

### 修复

- 九键切到数字键盘后，点数字键打出的是字母（ABC），现在打的是数字。
- 九键打字时在数字键上滑，数字接在拼音后面（「你2」），现在是选对应的候选。
- 微软双拼、紫光双拼的 ; 被当成标点打出来，现在是键。
- 横屏把键盘高度调到「很高」时会挡住输入框，现在键盘最高约占屏幕 70%。
- 拼音：上屏的字被退格删掉后，下一个词的排序还按删掉的字算（删了「你」再打 riqi，「脾气」排在「日期」前面）。
- 设置搜索：点搜索结果打开的页面不会滚到那一项。
- 有滑动符号的键，往别的方向滑时打出了不该打的字符，现在打出键本身。
- 空格长按设为「无」时，慢慢拖空格不能移动光标；会连发的键横着拖时还会触发长按。
- 逗号的长按列表不对；两行的长按弹出框里，下面一行选不到。
- 文本编辑面板的 |< >| 现在跳到输入框的开头、结尾。
- 数字键盘的空格可以左右拖动光标。
- 手动加的词如果基础词库里已经有，码表里打不出来。

### Main changes

- **Glide typing**: slide across a word's letters and lift; in English, full pinyin, shuangpin, nine keys and the code tables
  (not handwriting). Your own words glide and blocked words never come out. Glide typing is off in address, email and password fields: their text is no word (a glide could only guess a wrong one, unseen in a password). Off by default; turn it on in 通用输入.
- **Emoji among the candidates**: up to two from the third candidate on, in every pinyin layout and the code tables (after a code that commits itself, first in the next-word bar, a tap replaces the word); the emoji panel searches by pinyin.
- **拆字**: in full pinyin, u then the pinyin of each part types a character you cannot read (`uniuniuniu` gives 犇).
- **Sums**: type a sum and = and the result is offered on the bar (0.1+0.2 is 0.3); nothing for what cannot be worked out.
- **Built-in date and time**: typing 日期, 时间 or 星期 offers today's date, the time or the weekday from the third candidate on, in every pinyin layout and the code tables; rq, sj, xq in full pinyin too. A deleted one stays gone; the switch is in 通用输入.
- **One-handed and floating keyboard**: one-handed comes back at the side last used; the floating keyboard is a small window over the app that stays where you drag it.
- **Settings rearranged**: a flat home of 10 entries; options all input methods share on one 通用输入 page; two dictionaries,
  用户词库 and 基础词库, with one import entry that asks which one a file goes into.
- **Voice**: the recognizer fine-tuned for accented Mandarin.

### Smaller changes

- Importing more than 1000 words into the user dictionary suggests the base dictionary and explains the difference; an export marks learned words and restores them as learned.
- Imported words reach the code tables, and count as your own once typed in pinyin; voice favours words you added or imported, learned words less, blocked words not at all.
- Nine keys: long-press a digit key while typing to pick that candidate; 连按选字母 is strict
  (on: quick presses pick the nth letter, 44 is h; off: each press is a key, the 1 key's marks too) and **now off by default**, also for users who never set it.
- A clipboard item tapped goes back to the keyboard (粘贴后回到键盘, on by default); long-press ⌄ hides the keyboard while candidates show;
  copy and cut say so and end the selection (not in hidden password fields).
- The app's own fields learn nothing; several handwritten characters picked together are learned as a word.
- Glided English words are capitalised as tapped ones are, with a space before them after a word or punctuation;
  the voice build credits LibriSpeech; the manual is complete.
- Coarse words wait past the first page; 忘记词汇 shows only where there is something to forget; tapping a custom phrase opens it for editing, with 删除.

### Fixes

- Nine keys: on the number board the digit keys typed letters (ABC); they type digits. A digit key slid while typing added the digit to the pinyin (你2); it picks that candidate.
- 微软 and 紫光 shuangpin typed ; as a punctuation mark instead of a key.
- In landscape, keyboard height 很高 covered the field; the docked keyboard now takes at most about 70% of the screen.
- Pinyin: a character committed and then deleted with Backspace still steered the next word (你 deleted, riqi gave 脾气 before 日期).
- Settings search opened a result's page without scrolling to it.
- A key with a swipe symbol typed the wrong character when swiped another way; it types the key.
- With the space's long press set to 无, a slow drag on the space did not move the cursor; a sideways drag on a repeating key still fired its long press.
- The comma's long-press list; in a two-row popup the bottom row could not be picked.
- The edit panel's |< >| go to the start and end of the field; the number board's space drags the cursor.
- A word added by hand that the base dictionary already had could not be typed in the code tables.

---

## 0.2.0（2026-10-16）

### 主要变化

- **手写输入**：新的"手写"输入法，一次写一个字，停笔自动接着写下一个。写好的字像拼音一样按整句来读，后面写的字能把前面认错的改过来；
  用你的用户词库，上屏后给联想，有性能档位。识别模型是本项目自己训练的，全部在手机上运行。
- **横屏分体键盘**：横屏且屏幕够宽时，字母键分成左右两半，方便两个拇指打字；数字、九键、手写、符号、表情、剪贴板这些面板缩成单手宽，
  点箭头可以换到另一边。也可以在设置里关掉分体，或让其他面板铺满。
- **实体键盘**：接上蓝牙或 USB 键盘时屏幕键盘收起，拼音和候选显示在光标旁的小窗里。单按 Shift 或 Ctrl+空格切中英，Ctrl+Shift
  轮流切换输入法，`-` / `=` 翻页（快捷键可以在设置里关掉）。手写和九键里按实体键盘的字会改用拼音打。小窗上的键盘图标点一下叫回屏幕键盘，
  图标可以拖到别处；不告诉输入法光标位置的应用里，它放在右上角。
- **码表输入法（五笔、仓颉、自然码、二笔、五笔拼音）有了和拼音一样的能力**：重码按前文排（五笔的一、二级简码顺序不动，也可以关掉）、
  上屏后联想、长按联想词忘记或屏蔽、性能档位；和拼音、手写共用一个用户词库，在拼音里打过、加过的词，码表里也能按规则打出来。
- **编码行**：正在打的拼音或编码显示在候选栏上方单独的一行。点一下就能把光标放到编码中间，接着打的键插在那里、退格删前面的键；
  全拼、双拼、九键、笔画和码表都支持。

### 小改动

- 手动添加的词（包括"导入词表"导入的）从一开始就按同字的常用词排，不再要先选过一次；导入词库里的词仍要选过才提前。
- 联想里同一个词不会出现两次，联想能填满。
- 码表里单个编码自动上屏后，紧接着（1 秒内）按的空格才会被吃掉，停一下再按的空格照常打出。
- 九键关掉"连按选字母"后，1 键的标点每按一次就是一个，不再快按两下变成"。"；九键自定义字母后，两个键字母相同时气泡不再认错键。
- 网址、邮箱输入框里打数字和符号原样上屏（`xiaoming2026@` 不再变成"小明026@"）。
- 英文：括号、引号会占掉单词后自动加的空格（`above.)` 而不是 `above. )`）；开着自动配对时 `(see)` 不再多出一个括号；
  句首大写的词、`dont` 这类写法后面也能预测下一个词；手动加的英文词不会被慢慢忘掉；英文词表页不再把只打过一次的词标成"不会被纠正"。
- 英文里不再出现中文输入法的简繁、中文标点、全角开关；之前在拼音里开着全角，切到英文（包括密码框）会打出全角字母。
- 屏幕旋转后，地址栏这类输入框的光标位置不再错乱。
- 长按屏幕边上的键（比如九键的 9），弹出的候选不再跑出屏幕。
- 第一次解锁前改的"连按选字母"和英文自动大写，立刻生效。
- 安装后的引导页在设置好或你跳过之前，每次打开应用都会出现。
- 只用英文或码表时，不再在后台加载拼音数据，占用内存更少。
- 英文数据按新规则重新统计：we'll 和 well 分开记，带撇号的写法要足够常见才算一个词。
- 语音版的帮助页打开对应版本的说明；语音识别模型的解码器改为 int8，更小更快。
- 文字版只申请振动权限（构建时检查，防止依赖库带进录音权限）。

### Main changes

- **Handwriting**: a new input method, one character at a time, read as a sentence the way pinyin is, so a later character puts an
  earlier misread right; your user dictionary counts, next words are suggested. The recognizers are this project's own, run on the phone.
- **Split keyboard in landscape**: on a wide enough screen the letters split in two halves; the other boards shrink to one hand's width, at either side.
- **Physical keyboards**: candidates in a small window by the cursor; Shift alone or Ctrl+Space switches Chinese and English, Ctrl+Shift
  the input method; the window's keyboard icon brings the touch keyboard back and can be dragged away.
- **Code tables** (Wubi, Cangjie, Ziranma, Erbi, Wubi-Pinyin) do what pinyin does: candidates ordered by the text before, next-word
  suggestions, performance levels, one user dictionary shared with pinyin and handwriting.
- **Code row**: the code being typed has its own row above the candidates; tap it to put the cursor inside and edit there, in pinyin, shuangpin, nine keys, strokes and the code tables.

### Smaller changes

- Words added by hand (an imported word list too) rank as the common word of the same characters from the start.
- A next-word suggestion appears once; Wubi's lone-code space is taken only within a second; nine keys' 1 key with 连按 off types one
  mark a press, and with custom letters two keys of the same letters no longer confuse the popup; digits and symbols in URL and email fields go in as typed.
- English: brackets and quotes take the space added after a word; auto-paired brackets no longer double; words after a capitalised
  sentence start are predicted; words added by hand are kept; the English word list no longer marks a word typed once as never corrected; the Chinese toggles (full width among them) no longer reach English.
- The cursor is kept after a screen turn; an edge key's long-press popup stays on screen; settings changed before the first unlock apply at once;
  the welcome pages come back each time the app opens until set up or skipped.
- Pinyin's data is not loaded for a user who types only English or a table; English data counted again by the current rules;
  the voice build's help opens its own manual, its decoder in int8; the text build asks only for vibration.

---

## 0.1.0（2026-10-12）

第一个公开版本：完全离线的拼音、九键、双拼、五笔等码表和英文输入，自己训练的拼音和英文语言模型、两个句子模型，近年新词词库；
语音版有离线的普通话和英语语音输入。

The first public release: offline pinyin, nine keys, shuangpin, Wubi and other code tables, and English, with this project's own
language models, two sentence models and a dictionary of recent words; the voice build adds offline Mandarin and English voice input.
