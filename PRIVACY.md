# 隐私政策 · Privacy Policy

[中文](#隐私政策) · [用户权利](#用户权利) · [English](#privacy-policy) · [Your rights](#your-rights)

## 隐私政策

本政策适用于幽默输入法的 Android 版（GitHub 上发布的和 Google Play 上的）、鸿蒙（HarmonyOS）版、iOS 版（从 0.8.0 开始），以及测试中的 Windows 版、Mac 版和 Linux 版。

你打的字、说的话、学到的词和剪贴板内容，幽默输入法都不收集，也不上传给我们或任何第三方。各个版本自己都不联网，不含广告、统计或崩溃上报；除了 Google Play 版，也不发通知、不含第三方 SDK。Google Play 版的文字包由 Google Play 下载，为此带着 Google 的一个下载库，见 [Google Play 版](#google-play-版)。

### Android

不申请网络权限，无法联网。申请两个权限（Google Play 版另有五个，见下面）：

- **振动**（android.permission.VIBRATE）：用于按键振动。
- **录音**（android.permission.RECORD_AUDIO）：你第一次用语音输入，或第一次点 设置 → 语音输入 → 试一试灵敏度 时才问。只在两种时候录音：语音输入进行时（按住空格到松开；或点麦克风到再点一下结束、收起键盘、60 秒没听到说话），和「试一试灵敏度」的框开着时（只看听不听得到，关掉框就停）。语音在手机上识别，录音不保存、不发送。

另外：

- **剪贴板**：「记录剪贴板历史」开着时（默认开着，在 设置 → 剪贴板与表情 里），输入法运行期间你每复制一次，它就当场读一次，记进剪贴板历史，键盘收起时也一样。历史只存在手机上。应用标为敏感的内容（比如密码管理器复制的密码）也会记，默认显示成圆点，不进备份。关掉这个开关，就不再自动读，也不再记。点键盘上的「粘贴」时会读一次，关了历史也一样：在终端里是为了把内容打进去，在别处是为了「重复上屏」能再打一遍刚贴的内容。读到的只留在内存里，键盘收起就忘。密码框和不让记录的输入框里，不为「重复上屏」读。
- 改语音打错的词时问要不要记住：语音打进来的字只在内存里跟着，看你怎么改，离开输入框就丢掉，不存盘；点「记住」才把那个词存进用户词库。密码框等敏感输入框里不跟。问过几次、记住过几次这两个数只存在手机上，跟着「备份全部」走。
- Android 12 及以上系统自带的换机迁移（新旧手机直连）会把设置（连同记住的邮箱地址）、学到和添加的词、自动备份、自定义短语、导入的词库、主题和资源包一起搬到新手机，剪贴板记录不会。应用不使用云端备份。

#### Google Play 版

从 Google Play 装的版本和上面写的一样，只多了下载文字包这件事：

- **谁来下载**：装好或更新应用后，Google Play 会在后台下载文字包（约 250 MB）；手机上没有能用的文字包，或者有的比这一版带的旧时，应用也会请 Google Play 下载。下载的是 Google Play，应用自己仍然没有网络权限。下载好的文字包，应用检查签名后复制到自己的目录，再让 Google Play 删掉它那一份。
- **Google 的下载库**：应用通过 Google 的 Play Asset Delivery 库和 Google Play 打交道。这个库会把设备信息和应用的版本号发给 Google Play，用来选对要下载的文件、在应用更新后保留已经下载的；按 [Google 的说明](https://developer.android.com/guide/playcore/asset-delivery)，传输时加密，不转给第三方，保存一段固定的时间后删除。里面没有你打的字、学到的词、录音或剪贴板内容，我们也收不到。
- **多出的五个权限**：都是这个库和它用的 WorkManager（Android 的后台任务库）带来的，安装时就有，不会弹框问你，也都不能用来联网：
  - **前台服务**（android.permission.FOREGROUND_SERVICE）和 **数据同步类的前台服务**（android.permission.FOREGROUND_SERVICE_DATA_SYNC）：Google Play 下载好文字包后，解压时不被系统中断。
  - **防止手机休眠**（android.permission.WAKE_LOCK）：后台任务做到一半时，手机先不睡。
  - **查看网络状态**（android.permission.ACCESS_NETWORK_STATE）：WorkManager 用来看有没有连上网，只能看。
  - **开机后运行**（android.permission.RECEIVE_BOOT_COMPLETED）：WorkManager 留着，手机重启后接着做没做完的任务。
- **通知**：下载和解压时，这个库可能显示一条下载通知，做完就消失；应用不申请通知权限，所以 Android 13 及以上的通知栏里看不到它。

### 鸿蒙（HarmonyOS）

不申请网络权限，完全离线。申请三个权限：

- **振动**（ohos.permission.VIBRATE）：用于按键振动。
- **麦克风**（ohos.permission.MICROPHONE）：你在应用首页（导入语音包后）或 设置 → 语音输入 里点「允许使用麦克风」，或在那一页开始「试一试灵敏度」时，由系统询问，启动时不问。只在语音输入进行时，和试灵敏度时（点「停止」或离开那一页就停）录音。语音在手机上识别，录音不保存、不发送。
- **读取剪贴板**（ohos.permission.READ_PASTEBOARD）：只在你允许了这个权限、键盘弹出、你正在输入时读，键盘收起时不读。「记录剪贴板历史」开着时，读最近一次复制的内容；点键盘上的「粘贴」命令时也读一次，关了历史也一样，为了「重复上屏」（在终端里也为了把内容打进去），留在内存里，键盘收起就忘，密码框里不读。刚复制的文字在候选栏上提示、点一下就能输入，并记进本机的剪贴板历史。在密码框里读到的当作密码：不记，提示显示成圆点。这个权限只在你打开剪贴板设置页（「记录剪贴板历史」开着时第一次）、打开「记录剪贴板历史」或点页面上的提示时由系统询问，启动时不问；不允许的话，仍能用系统的「粘贴」手动粘贴。

另外：

- 设置 App 和键盘是同一个应用的两部分，通过系统的「应用数据组」共用设置、学到的词、短语和剪贴板历史；这个数据组只属于本应用，其他应用读不到。
- 改语音打错的词时问要不要记住：语音打进来的字只在内存里跟着，看你怎么改，离开输入框就丢掉，不存盘；点「记住」才把那个词存进用户词库。密码框等敏感输入框里不跟。问过几次、记住过几次这两个数只存在手机上，跟着「备份全部」走。
- 应用不使用云端备份，也没有接入系统的备份恢复扩展。

### iOS

不联网，不收集任何数据。键盘装好就能打字，不用打开「允许完全访问」：没打开时，键盘只读应用和键盘共用的 App Group（设置、你加的和学到的词、主题等），不往里面写任何东西，也不学词、不读剪贴板。打字时，词库在键盘自己的临时目录里抄一份来读，键盘收起时删掉；键盘被系统突然结束、来不及删的，留到下次弹出键盘时先删（在那之前，App 里清空词库也清不到这一份；删除 App 会一起删掉）。

「允许完全访问」由你在系统设置里决定开不开，随时能关；关掉不会删掉已经学到的词。完全访问在 iOS 上也允许键盘联网，但幽默输入法不联网、不发送任何内容；它只用于：

- 写 App Group：键盘把学到的词、在键盘上改的设置、剪贴板历史存进去，设置 App 在里面查看、修改和删除它们。
- 按键振动和按键音。
- 剪贴板：你在键盘上用复制、剪切、粘贴时读写一次；「记录剪贴板历史」开着时，你打开键盘里的剪贴板面板时读一次，把刚复制的文字记进剪贴板历史；点面板里的「粘贴」、候选栏上的剪贴板提示，或没选中文字时点快速输入里的「＋添加」（刚复制的文字存成快速输入）时读一次（「记录剪贴板历史」开着时也记进历史）。系统可能会先问你是否允许粘贴。「显示剪贴板提示」也开着时，刚复制了东西，候选栏上会提示，提示时不读内容：键盘只向系统问剪贴板变过几次、放的是哪种东西（文字、图片，有没有标成保密、临时或自动生成），和系统判断它像不像号码、链接或地址，提示上写的也只是这个。标了保密的内容（比如密码管理器复制的密码）也会记，默认显示成圆点，不进应用的备份；标了临时或自动生成的只在你点的时候粘贴，不记。密码框里，剪贴板面板不读，候选栏不提示；你点键盘上的「粘贴」命令时还是会读一次，把内容粘进那个框，不记进剪贴板历史。

通过 TestFlight 试用时，苹果自己会收集一些测试数据并转给我们：装的是哪一版、哪天装的、打开过几次、崩溃过几次、崩溃记录，和你主动发的反馈、截图、设备型号和系统版本；用邮件邀请的还有你的姓名和邮箱，用公开链接加入的我们看不到这两样。这是 TestFlight 的做法，不是应用发的，里面也没有你打的字（你自己写进反馈、截进图里的除外）；我们只用来改进应用。见 [TestFlight 的说明](https://testflight.apple.com/)。

另外：iPhone 的 iCloud 备份和电脑备份会按系统规则带上应用的数据（设置、学到和添加的词等），剪贴板历史和日志不会。应用自己不使用云端备份。

### Windows（测试版）

程序不联网。安装时要管理员权限，平常打字和设置不用。不读剪贴板。

- **麦克风**：导入了语音包、按语音键（默认是右 Ctrl）说话时才用。Windows 对桌面程序不逐个询问，「设置 → 隐私和安全性 → 麦克风」里能一起关掉。只在说话时录音：按住语音键到松开；或短按一下，到再按一下、打字、换到别的输入框为止。松开或再按一下以后，最多再录 1 秒，把最后一个字听完。60 秒没听到说话、说满 10 分钟，也会停。密码框里不录。语音在这台电脑上识别，录音只在内存里用，不保存、不发送。
- 设置、学到的词、文字包和语音包都在 `%LOCALAPPDATA%\Youmo` 里，同一台电脑上每个用户各有一份。
- 测试版（版本号带 `test`）会在电脑上记日志：时间、长短、错误代码和出错的位置，没有打过的字、候选和词，也没有说过的话；安装日志里有电脑上各个用户的编号（SID）。日志不会自动发给任何人。你点「导出诊断信息」时，日志和这台电脑上输入法的设置情况（Windows 版本、处理器、装了哪些输入法等）存成桌面上的一个 zip，发不发由你。
- 设置窗口用系统里微软的 Edge WebView2 显示，它的后台联网已经关掉。电脑上没有它时，设置会在你点「确定」后用浏览器打开微软的下载页。

### Mac（测试版）

程序不联网。安装和卸载时要管理员密码，平常打字和设置不用。不读剪贴板。

- **麦克风**：导入了语音包、第一次用语音键（默认是右 Option）说话时，由系统询问。只在说话时录音：按住语音键到松开；或短按一下，到再按一下、打字、换到别的输入框为止。松开或再按一下以后，最多再录 1 秒，把最后一个字听完。60 秒没听到说话、说满 10 分钟，也会停。密码框里不录。语音在这台 Mac 上识别，录音只在内存里用，不保存、不发送。
- 设置、学到的词、文字包和语音包都在 `~/Library/Application Support/Youmo` 里，同一台 Mac 上每个用户各有一份。
- 引擎出错时在系统的日志里记下：出了什么错、在程序的哪一处，没有打过的字，也没有说过的话。
- 卸载时默认留下学到的词和短语，勾选「学到的词和短语也删除」才全删。

### Linux（测试版）

程序不联网。安装和卸载时要管理员密码，平常打字和设置不用。还没有语音输入，不用麦克风。不读剪贴板。

- 设置、学到的词和文字包都在 `~/.local/share/youmo` 里（设了 `XDG_DATA_HOME` 的在那里面），同一台电脑上每个用户各有一份，别的用户读不了。
- 程序说明是密码框的，按键原样交给程序，不学，也不读框里的字；说明是无痕窗口的，打的字不学，也不读光标前的文字。认得出的终端也一样不学、不读。程序或桌面没有告诉输入法的，幽默认不出来，打的字可能会学，比如用 IBus 时 Konsole 这类终端。浏览器的无痕窗口也常常没有告诉输入法，在那里打的字可能会学。
- 设置窗口用系统的 WebKitGTK 显示，网页是程序自带的，打不开别的网址，也不在硬盘上留网页数据；在里面打的字不学。点下载按钮时，由你的浏览器打开下载页。首页会看一下系统的版本、桌面和输入法框架的设置，告诉你还缺什么。
- 你在设置里打开「单按 Shift 由幽默管」或「让候选窗用幽默的主题」时，会改 fcitx5 的设置，原来的记在上面那个文件夹里，关掉时还原；主题另放在 `~/.local/share/fcitx5/themes` 里。
- 引擎出错时在系统的日志里记下：出了什么错、在程序的哪一处，没有打过的字。引擎和设置程序崩溃时，不留带内存内容的转储。只有内部测试版（版本号带 `test`）另外记日志，在 `~/.local/state/youmo/logs`：时间、长短和错误，没有打过的字、候选和词。
- 你按的键先经过 fcitx5 或 IBus 才到幽默。它们是别的程序，不归我们管；它们或正在打字的程序自己崩溃时，系统留下的崩溃报告里可能有当时正在打的字。
- 卸载时学到的词、设置和文字包都留下；不要了，自己删掉 `~/.local/share/youmo`，用过内部测试版的还有 `~/.local/state/youmo`。「单按 Shift 由幽默管」和「让候选窗用幽默的主题」开着的，卸载前先在设置里关掉：卸载时不会还原 fcitx5 的设置，主题也会留下。

### 各个版本都一样

- 词典和模型在你自己导入的资源包（文字包）里；iPhone 版和鸿蒙版（0.8.0 起）的文字包在安装包里，Google Play 版的由 Google Play 下载，都不用自己导入。导入时，应用只读你在文件选择器里选的、或从别的应用里用幽默打开的那个文件，检查签名后复制到自己的目录，不删也不改原文件。
- 拼音解码、句子模型以及其他输入方式的识别都在你的设备上运行。
- 你输入的内容、学到的词和词频、剪贴板记录、设置，都只存在你的设备上这个应用自己的存储空间里。
- 为了按前文给出更准的候选，引擎会读输入框里光标前后的文字（Windows、Mac、Linux 版只读光标前的），和你打的字一样只在你的设备上处理。密码框等敏感输入框里的字不拿来选词，也不学。复制、剪切、清除这类命令会读选中的字，没选中时读整个输入框；安卓上移动光标时，会读光标旁边的字来判断是不是到头了，密码框里也一样，只用来判断，不存、不写进日志。在密码框里换成中文打的字也一样，不学、不记、不写进日志，离开那个框就忘。
- 在邮箱框里打过的完整邮箱地址会记在你的设备上（Windows、Mac、Linux 版没有），下次在邮箱框里打出开头就能点出来：默认开着，最多 50 个，也跟着自动备份和「备份全部」走。密码框里不记；Android 版在应用要求不记录的框（浏览器的无痕模式）里也不记。在 设置 → 通用输入 → 网址和邮箱 里关掉「记住打过的邮箱地址」就不再记。网址不记，只记各个后缀（比如 .com）用过几次。
- 只有你主动导出时（备份，用户词库、自定义短语、主题的导出；Android 还有日志和堆内存转储，鸿蒙和 iPhone 还有日志），这些数据才会写成文件，存到你选的位置。
- 卸载应用会删除它的全部数据；电脑上不一样：Windows 版默认留下，勾选「同时删除……」才删；Mac 版默认留下学到的词和短语，勾选「学到的词和短语也删除」才全删；Linux 版都留下，要自己删。
- 应用商店（Google Play、华为应用市场、App Store）自己会统计安装和崩溃的数据给开发者看；那是商店按它们自己的隐私政策做的，不是应用收集或发送的。

本政策如有变动，会在这个文件里更新。

## 用户权利

幽默输入法存在你的手机或电脑上的只有这些：设置（连同按键和工具栏的安排、语音写法、各种提示出过没有这类小记录）；学到的词、词频和前后搭配；你加的、固定的、往后排的、屏蔽的词，选了不再联想的搭配，不再自动改的英文词；导入的词库和码表，自定义短语、常用词和快速输入；记住的邮箱地址，和各个网址、邮箱后缀用过几次；最近用过的表情和符号；剪贴板历史（最近和收藏）；导入的资源包、主题和布局；自动备份；从备份恢复后，被换下的旧数据留 7 天，供「撤销上次恢复」用（学习备份恢复前另存的那份供「退回恢复前」用，留到下次恢复或清空学到的）；测出来的这台设备跑语音识别的快慢；鸿蒙版上一次语音识别的记录：时长、用时、线程、处理器频率、电源模式、温度这些，没有说的内容；鸿蒙版的日志：出了什么事、什么时候，每次进输入框的时间和框的种类（输入类型、回车键类型这类编号），没有你打的字、词、剪贴板内容，也没有是哪个应用，键盘和 App 各最多留约 256 KiB，满了丢掉最旧的；引擎出错的记录，另外一个文件，每次只记出错在程序的哪一处，最多约 128 KiB；打开「编辑器信息检查器」时（默认关），最近一个输入框的说明：所在应用的包名和页面名、输入框的提示文字、上面那些编号，和这个框的其他技术属性（窗口方式、窗口和屏幕的编号这类），只留最近一个，密码框不记；iPhone 版的日志（0.8.1 起）：出了什么事、什么时候，只有事情的名字、错误代码和数字，打开「详细记录日志」后（默认关）还有引擎更细的步骤，和每次进输入框的时间、框的种类（键盘类型、回车键类型这类编号），没有你打的字、词、剪贴板内容，也没有是哪个应用，键盘和 App 各最多留约 256 KiB，满了丢掉最旧的，键盘的只在打开「允许完全访问」时才记；iPhone 版引擎出错的记录，另外一个文件，每次只记出错在程序的哪一处，最多约 128 KiB；Mac 版和 Linux 版引擎出错时，系统日志里的记录；Linux 版替你改 fcitx5 设置前，那几项原来的值；Windows 和 Linux 的内部测试版（版本号带 `test`）还有日志。全部数据只在你的设备上，所以你可以直接在应用里查看和删除，不用找我们（电脑上有两样例外：系统日志里的记录由系统保管和清理；内部测试版的日志，要自己删掉它的文件夹）：

- **查看和删除剪贴板历史**：键盘里的剪贴板面板，或设置里的「剪贴板」页，可以删单条，也可以全部清空。关掉「记录剪贴板历史」后不再记新的。
- **查看和删除学到的词**：设置里的词库和「学到的词」页能看到和删掉单个词；「清空学到的」一次清掉学到的顺序和次数，选「全部清空（回到刚装好）」连你加的词一起删。
- **查看和删除记住的邮箱地址**：设置 → 通用输入 → 网址和邮箱 → 记住的邮箱地址，点一个删一个，「全部清空」删掉所有的。
- **最近用过的表情和符号**：「清空学到的」会一起清掉。
- **自定义短语、常用词、主题、资源包**：在它们各自的页里删除。
- **鸿蒙版的日志**：设置 → 关于 → 开发者 → 实时日志 里能看，「清空」连引擎出错的记录一起删掉；关掉「编辑器信息检查器」就删掉记下的那个输入框。「导出」的文件里除了日志，还有手机型号、设备类型、系统版本、处理器、应用版本、构建的提交和时间、内置数据的版本、资源包版本和引擎出错的次数，存到你选的位置，你不发给别人就不会离开手机。
- **iPhone 版的日志**：设置 → 关于 → 开发者 → 实时日志 里能看，「清空」连引擎出错的记录、上次导出留在应用里的那一份一起删掉。「导出」的文件里除了日志，还有手机型号、系统版本、应用版本、构建的提交和时间、内置数据的版本、文字包版本和引擎出错的次数，打开系统的分享面板由你选存到哪或发给谁，你不发给别人就不会离开手机。「编辑器信息检查器」（默认关）只在键盘上把现在这个输入框的说明显示给你看，不存下来，也不写进日志。
- **带走你的数据**：用「备份与恢复 → 备份全部」（各个平台一样）或词库、短语、主题的导出，存成文件。
- **撤回授权**：
  - Android：系统设置 → 应用 → 幽默输入法 → 权限，关掉「麦克风」。
  - Windows：设置 → 隐私和安全性 → 麦克风，关掉「让桌面应用访问你的麦克风」（对所有桌面程序一起关），或在设置的「快捷键」页把语音键选成「不用」。
  - Mac：系统设置 → 隐私与安全性 → 麦克风，关掉「幽默输入法」。
  - 鸿蒙：系统设置 → 应用和元服务 → 幽默输入法 → 权限，关掉「麦克风」「读取剪贴板」；或在应用里关掉「记录剪贴板历史」。
  - iOS：系统设置 → 通用 → 键盘 → 键盘 → 幽默输入法，关掉「允许完全访问」（关掉后照样能打字，只是不再学词、不能用剪贴板、没有振动和按键音）；或在应用里关掉「记录剪贴板历史」。
- **删除全部数据**：卸载应用；Windows 版卸载时勾选「同时删除……」，Mac 版勾选「学到的词和短语也删除」，Linux 版卸载后再删掉 `~/.local/share/youmo`。

### 联系我们

对本政策或你的数据有任何问题，可以在 GitHub 项目页 https://github.com/Sraw/youmo-ime/issues 提 Issue，或到 Telegram 交流群 https://t.me/+ntPcjrpS1441NWEx 、QQ 交流群（群号 1072603549，https://qm.qq.com/q/4ZGwvCI8OA ）里问。

## Privacy Policy

This policy covers the Android version of Youmo IME (from GitHub and from Google Play), the HarmonyOS version, the iOS version (from 0.8.0 on), and the Windows, Mac and Linux versions now in testing.

Youmo IME collects nothing you type, say, teach it or copy, and uploads none of it to us or to anyone else. No version goes online itself, and none has ads, analytics or crash reporting; but for the Google Play version, none posts notifications or has third-party SDKs. The Google Play version's text pack is downloaded by Google Play, for which it carries a download library of Google's: see [From Google Play](#from-google-play).

### Android

It asks for no network permission and cannot go online. It asks for two permissions (the Google Play version for five more, below):

- **Vibrate** (android.permission.VIBRATE): for key feedback.
- **Microphone** (android.permission.RECORD_AUDIO): asked for only when you first use voice input, or first tap Settings → Voice input → “Try the sensitivity”. It records at two times only: while voice input runs (from holding the space to letting go, or from tapping the microphone till you tap again, hide the keyboard or 60 s pass with nothing said), and while the sensitivity test's box is open (it only tells whether you are heard, and stops as the box closes). Speech is recognized on the phone, and the recording is neither kept nor sent.

Also:

- **Clipboard**: with “Clipboard listening” (in Settings → Clipboard and emoji) on, as it is by default, the running keyboard reads each copy as you make it and keeps it in the clipboard history, also while the keyboard is hidden. The history stays on the phone. What an app marks as sensitive (a password copied from a password manager, say) is kept too, shown as dots by default and left out of backups. With the switch off, it no longer reads copies by itself or keeps them. Tapping the keyboard's paste reads the clipboard once, also with the history off: in a terminal to type it in, elsewhere so that “重复上屏” (repeat) can type again what was just pasted. What is read stays in memory only and is forgotten as the keyboard is hidden. In password fields and fields that ask for nothing to be recorded, it is not read for “重复上屏”.
- When you correct a word voice got wrong, the app asks whether voice should remember it: what voice typed is followed in memory only, to see how you change it, dropped once you leave the field and never saved; only tapping “Remember” saves that word to your user dictionary. Password and other sensitive fields are not followed. How often it asked and how often you tapped “Remember”, two counts, stay on the phone and go with “Back up everything”.
- The phone-to-phone transfer of Android 12 and later moves the settings (with the email addresses remembered), the words learned and added, automatic backups, custom phrases, imported dictionaries, themes and resource packs to the new phone, but not the clipboard history. The app uses no cloud backup.

#### From Google Play

The version from Google Play is as above, and differs only in how the text pack comes:

- **Who downloads it**: after the app is installed or updated, Google Play downloads the text pack (about 250 MB) in the background; when the phone has no usable text pack, or an older one than this version brings, the app asks Google Play for it too. It is Google Play that downloads; the app itself still has no network permission. The app checks the signature of what was downloaded, copies it into its own directory and has Google Play delete its copy.
- **Google's download library**: the app talks to Google Play through Google's Play Asset Delivery library. The library sends device information and the app's version to Google Play, to pick the right files and to keep those already downloaded when the app is updated; by [Google's account of it](https://developer.android.com/guide/playcore/asset-delivery), it is encrypted on the way, not passed to third parties and deleted after a fixed time. Nothing you type, no learned words, recordings or clipboard contents are in it, and none of it reaches us.
- **Five more permissions**: all come with this library and the WorkManager it uses (Android's library for background work). They are given at install without asking you, and none of them lets the app go online:
  - **Foreground service** (android.permission.FOREGROUND_SERVICE) and **foreground service for data sync** (android.permission.FOREGROUND_SERVICE_DATA_SYNC): so that the system does not interrupt the unpacking of the text pack Google Play downloaded.
  - **Keep the phone awake** (android.permission.WAKE_LOCK): while background work is under way.
  - **See the network's state** (android.permission.ACCESS_NETWORK_STATE): lets WorkManager see whether there is a connection, and no more than see it.
  - **Run after a restart** (android.permission.RECEIVE_BOOT_COMPLETED): WorkManager has it to go on with unfinished work after the phone restarts.
- **Notifications**: while downloading and unpacking, the library may show a download notification, gone when done. The app does not ask for the notification permission, so Android 13 and later do not show it among the notifications.

### HarmonyOS

It asks for no network permission and works fully offline. It asks for three permissions:

- **Vibrate** (ohos.permission.VIBRATE): for key feedback.
- **Microphone** (ohos.permission.MICROPHONE): asked for by the system when you tap “允许使用麦克风” on the app's home page (once the voice pack is imported) or in Settings → Voice input, or start “Try the sensitivity” on that page, never at start. It records only while voice input runs and during that test (till you tap “停止” or leave the page). Speech is recognized on the phone, and recordings are neither kept nor sent.
- **Read pasteboard** (ohos.permission.READ_PASTEBOARD): read only once you have granted it, while the keyboard is up and you are typing; never while the keyboard is hidden. With “Record clipboard history” on, what was copied last is read; tapping the keyboard's “粘贴” (paste) command reads it once too, also with the history off, for “重复上屏” (repeat) and, in a terminal, to type the text in: it stays in memory, is forgotten as the keyboard is hidden, and is not read in password fields. What you just copied is offered on the candidate bar, typed with a tap, and kept in the clipboard history on the phone. What is read in a password field is treated as a password: not kept, and shown as dots. The system asks for it only when you open the clipboard settings page (the first time, with “Record clipboard history” on), turn “Record clipboard history” on, or tap the notice on that page; never at startup. Without it you can still paste with the system's “Paste”.

Also:

- The settings app and the keyboard are two parts of the same app. They share the settings, learned words, phrases and clipboard history through the system's app data group, which belongs to this app alone; other apps cannot read it.
- When you correct a word voice got wrong, the app asks whether voice should remember it: what voice typed is followed in memory only, to see how you change it, dropped once you leave the field and never saved; only tapping “Remember” saves that word to your user dictionary. Password and other sensitive fields are not followed. How often it asked and how often you tapped “Remember”, two counts, stay on the phone and go with “Back up everything”.
- The app uses no cloud backup and does not take part in the system's backup and restore.

### iOS

It does not go online and collects no data. The keyboard types as soon as it is added, without “Allow Full Access”: without it the keyboard only reads the App Group the app and the keyboard share (settings, words you added and words learned, themes and so on), writes nothing there, learns no words and does not read the clipboard. While you type, it reads your words from a copy in its own temporary directory, deleted as the keyboard hides. If the system ends the keyboard before it can do so, the copy stays until the keyboard next opens, which deletes it first; until then clearing your words in the app does not reach that copy (deleting the app does).

Whether to turn on “Allow Full Access” in the system settings is up to you, and you can turn it off at any time; the words already learned are not deleted. On iOS full access would also let a keyboard go online, but Youmo IME does not go online or send anything; it uses full access only for:

- Writing to the App Group: the keyboard keeps learned words, settings you change on the keyboard and the clipboard history there, where the settings app lists, changes and deletes them.
- Key vibration and key sounds.
- The clipboard: it is read or written once as you copy, cut or paste with the keyboard; with “Record clipboard history” on, the pasteboard is read once as you open the keyboard's clipboard panel, to keep what you just copied in the clipboard history. It is also read once, with that on or off, as you tap “Paste” there, the clipboard offer on the candidate bar, or, with no text selected, “＋添加” (add) in quick phrases, which saves what you just copied as a quick phrase; with “Record clipboard history” on, what is read so goes into the history too. The system may first ask you whether to allow pasting. With “显示剪贴板提示” (clipboard offer) on too, the bar offers what you just copied without reading it: the keyboard asks the system only how many times the pasteboard has changed, what kind of thing is on it (text, a picture, marked as concealed, transient or auto-generated or not) and whether the system finds that it looks like a number, a link or an address, which is all the offer says. What is marked as concealed (a password copied from a password manager, say) is kept too, shown as dots by default and left out of the app's backups; what is marked as transient or auto-generated is only pasted as you tap, and not kept. In a password field the clipboard panel does not read it and the bar offers nothing; the keyboard's “粘贴” (paste) command, when you tap it, still does once, putting the text into that field and not into the clipboard history.

When you try the app through TestFlight, Apple itself collects some testing data and passes it on to us: the version installed and the day it was, how often it was opened and how often it crashed, crash logs, and the feedback, screenshots, device model and system version you choose to send; for those invited by email also your name and email address, which we do not see if you joined by a public link. TestFlight does this, not the app, and nothing you type is in it (but for what you write in the feedback or show in a screenshot); we use it only to improve the app. See [TestFlight's own account](https://testflight.apple.com/).

Also: iCloud and computer backups of the iPhone take the app's data along by the system's rules (settings, words learned and added and so on), but not the clipboard history or the log. The app itself uses no cloud backup.

### Windows (in testing)

The program does not go online. Installing it needs an administrator; typing and the settings do not. It does not read the clipboard.

- **Microphone**: used only once a voice pack is imported and you speak with the voice key (right Ctrl by default). Windows does not ask for each desktop program; Settings → Privacy & security → Microphone turns it off for all of them. It records only while you speak: from holding the voice key to letting go, or from tapping it to tapping it again, typing or moving to another field. After letting go or the second tap it records for up to one more second, to hear the last word out. It also stops after 60 seconds in which no speech is heard, and after 10 minutes. It never records in a password field. Voice is recognised on this computer; the recording is only in memory, never saved or sent.
- The settings, learned words, text pack and voice pack are in `%LOCALAPPDATA%\Youmo`, apart for each user of the computer.
- Test versions (with `test` in the version) keep a log on the computer: times, lengths, error codes and where an error happened, never what was typed or said, candidates or words; the installer's log has the ids (SIDs) of the computer's users. The logs are sent to no one by themselves. When you tap 「导出诊断信息」 (export diagnostics), they and how input methods are set up on this computer (the Windows version, the processor, the input methods installed and so on) are saved to a zip on your desktop; sending it is up to you.
- The settings window is shown by the system's Microsoft Edge WebView2, with its background networking off. If the computer lacks it, the settings open Microsoft's download page in your browser once you click OK.

### Mac (in testing)

The program does not go online. Installing and removing it needs an administrator's password; typing and the settings do not. It does not read the clipboard.

- **Microphone**: asked for by the system when you first speak with the voice key (right Option by default), once a voice pack is imported. It records only while you speak: from holding the voice key to letting go, or from tapping it to tapping it again, typing or moving to another field. After letting go or the second tap it records for up to one more second, to hear the last word out. It also stops after 60 seconds in which no speech is heard, and after 10 minutes. It never records in a password field. Voice is recognised on this Mac; the recording is only in memory, never saved or sent.
- The settings, learned words, text pack and voice pack are in `~/Library/Application Support/Youmo`, apart for each user of the Mac.
- When the engine fails, it is noted in the system's log: what failed and where in the program, never what was typed or said.
- Removing it keeps the learned words and phrases unless you tick 「学到的词和短语也删除」 (also delete learned words and phrases).

### Linux (in testing)

The program does not go online. Installing and removing it needs an administrator's password; typing and the settings do not. It has no voice typing yet and does not use the microphone. It does not read the clipboard.

- The settings, learned words and text pack are in `~/.local/share/youmo` (in `XDG_DATA_HOME` where that is set), apart for each user of the computer and closed to the others.
- In a field the program says is a password's, keys go to the program as they are; nothing is learned and the field's text is not read. In one it says is a private window's, what you type is not learned and the text before the cursor is not read; the same goes for the terminals it can recognise. Where the program or the desktop does not tell the input method, it cannot know, and what you type may be learned, as in Konsole and terminals like it with IBus. A browser's private windows often do not tell it either, and what you type there may be learned.
- The settings window is shown by the system's WebKitGTK. Its page comes with the program, can open no other address and leaves no web data on the disk; what you type in it is not learned. The download buttons open the download page in your browser. The first page looks at the system's version, the desktop and how the input method framework is set up, to tell you what is missing.
- When you turn on 「单按 Shift 由幽默管」 (Shift alone is Youmo's) or 「让候选窗用幽默的主题」 (Youmo's theme for the candidate window), it changes fcitx5's settings, notes what they were in the folder above and puts them back when you turn it off; the theme itself is in `~/.local/share/fcitx5/themes`.
- When the engine fails, it is noted in the system's log: what failed and where in the program, never what was typed. A crash of the engine or the settings program leaves no dump of its memory. Only internal test versions (with `test` in the version) also keep a log of their own, in `~/.local/state/youmo/logs`: times, lengths and errors, never what was typed, candidates or words.
- The keys you press go through fcitx5 or IBus before they reach Youmo IME. Those are other programs, not ours; if one of them, or the program you type in, crashes, the crash report the system keeps may hold what was being typed.
- Removing it keeps the learned words, settings and text pack. To be rid of them, delete `~/.local/share/youmo` yourself, and `~/.local/state/youmo` if you used an internal test version. If 「单按 Shift 由幽默管」 or 「让候选窗用幽默的主题」 is on, turn it off in the settings before removing: removal does not put fcitx5's settings back and leaves the theme.

### On every version

- The dictionaries and models are in the resource packs (text pack) you import yourself; on the iPhone the text pack comes inside the app, and from Google Play it is downloaded by Google Play, neither needing an import. When you import one, the app reads only the file you pick in the file picker, or open with it from another app, checks its signature and copies it into its own directory, never deleting or changing yours.
- Pinyin decoding, the sentence models and the recognition of the other input methods run on your device.
- What you type, the words and frequencies it learns, the clipboard history and the settings stay in the app's own storage on your device.
- To suggest better candidates from what comes before, the engine reads the text before and after the cursor in the input field (on Windows, Mac and Linux only before it). Like what you type, it is handled on your device only. The text in password and other sensitive fields is not used to choose candidates, nor learned from. Commands such as copy, cut and clear read the selected text, or the whole field when nothing is selected; on Android, moving the cursor reads the text beside it to tell whether it is at the end, in password fields too, for that alone: it is not kept or written to logs. Chinese typed in a password field is treated the same: not learned, not recorded, not written to logs, and forgotten once you leave the field.
- Full email addresses you type in email fields are remembered on your device (not on Windows, Mac or Linux), to be offered when you begin one in an email field again: on by default, up to 50, and part of the automatic backups and of “Back up everything”. Not in password fields, nor on Android in fields whose app asks for nothing to be recorded (a browser's private mode). Turn off “Remember email addresses typed” in Settings → Shared typing → Web and email addresses to keep no more. Web addresses are not kept, only how often each ending (.com, say) was used.
- Your data is written to a file only when you export it yourself (a backup, your word list, custom phrases or a theme; on Android also the log or a heap dump, on HarmonyOS and iPhone the log), to a place you choose.
- Uninstalling the app deletes all of its data, but for computers: on Windows it is kept unless you tick 「同时删除……」 (also delete) as you uninstall; on the Mac the learned words and phrases are kept unless you tick 「学到的词和短语也删除」; on Linux all of it is kept, for you to delete.
- The app stores (Google Play, Huawei AppGallery, the App Store) gather install and crash figures of their own and show them to developers; the stores do that under their own privacy policies, and the app neither collects nor sends them.

Changes to this policy will be made in this file.

## Your rights

All Youmo IME keeps on your phone or computer is: the settings (with how keys and the toolbar are arranged, how voice writes words, and small notes such as which hints were shown); the words, frequencies and word pairs it learns; the words you add, pin, move back or block, the pairs not to be suggested again and the English words no longer corrected; the dictionaries and code tables you import, custom phrases, common words and quick phrases; the email addresses remembered, and how often each web or email ending was used; the emoji and symbols used last; the clipboard history (recent and favourites); imported resource packs, themes and layouts; automatic backups; for 7 days after a restore, the data it replaced, so that it can be undone (what was learned before a backup of it was restored is kept for the learning backups page's “Undo the last restore” until the next restore or until learned words are cleared); how fast this device was measured to run voice recognition; on HarmonyOS a record of the last voice recognition: its length and timings, threads, processor speed, power mode, temperature and the like, not what was said; the HarmonyOS version's log: what happened and when, the time each input field was entered and the kind of field (numbers for its input type, Enter key and the like), with nothing you typed, no words, no clipboard contents and not which app it was in, up to about 256 KiB each for the keyboard and the app, the oldest dropped first; a record of engine failures, a file of its own, with only where in the program each one was, up to about 128 KiB; while the “editor info inspector” is on (off by default), a description of the last input field: the bundle and ability names of its app, its placeholder text, those numbers and other technical attributes of the field (window mode, window and display ids and the like), only the last one kept and never a password field; the iPhone version's log (from 0.8.1): what happened and when, by the event's name, error codes and numbers alone, and, with “详细记录日志” (verbose log) on (off by default), finer steps of the engine and the time each input field was entered and the kind of field (numbers for its keyboard type, Return key and the like), with nothing you typed, no words, no clipboard contents and not which app it was in, up to about 256 KiB each for the keyboard and the app, the oldest dropped first, the keyboard's only with “Allow Full Access” on; the iPhone version's record of engine failures, a file of its own, with only where in the program each one was, up to about 128 KiB; on the Mac and Linux, what is noted in the system's log when the engine fails; on Linux, what the fcitx5 settings it changed for you were before; and the logs of an internal test version (with `test` in the version) on Windows and Linux. It is all on your device, so you can see and delete it in the app yourself, without asking us (with two exceptions on computers: what is noted in the system's log is kept and cleared by the system, and an internal test version's log goes when you delete its folder):

- **See and delete the clipboard history**: in the keyboard's clipboard panel or the “Clipboard” settings page, one item at a time or all at once. With “Record clipboard history” off nothing new is kept.
- **See and delete learned words**: the dictionary and “Learned words” pages in the settings list them and delete single words; “Clear learned” clears the learned order and counts at once, and “Clear all (as newly installed)” also deletes the words you added.
- **See and delete remembered email addresses**: Settings → Shared typing → Web and email addresses → Remembered addresses; tap one to delete it, or “Forget all”.
- **Emoji and symbols used last**: “Clear learned” clears them too.
- **Custom phrases, common words, themes, resource packs**: delete them on their own pages.
- **The log on HarmonyOS**: see it in Settings → 关于 (About) → 开发者 (Developer) → 实时日志 (Live log); 清空 (Clear) deletes it together with the record of engine failures. Turning the editor info inspector off deletes the input field it described. Besides the log, a file saved with 导出 (Export) holds the phone's model, kind of device, system version, processor, the app's version, its build's commit and time, the versions of the built-in data, the resource packs' versions and the number of engine failures; it is saved where you choose and leaves the phone only if you send it to someone.
- **The log on iPhone**: see it in Settings → 关于 (About) → 开发者 (Developer) → 实时日志 (Live log); 清空 (Clear) deletes it together with the record of engine failures and the copy the last export left in the app. Besides the log, a file made with 导出 (Export) holds the phone's model, system version, the app's version, its build's commit and time, the versions of the built-in data, the text pack's version and the number of engine failures; the system's share sheet then asks where to save it or whom to send it to, and it leaves the phone only if you send it to someone. The editor info inspector (off by default) only shows you, on the keyboard, how the current input field describes itself; that is neither stored nor written to the log.
- **Take your data along**: “Backup and restore → Back up everything” (the same on every platform) or the export of your word list, phrases or themes saves it to a file.
- **Withdraw a permission**:
  - Android: system Settings → Apps → Youmo IME → Permissions, turn off “Microphone”.
  - Windows: Settings → Privacy & security → Microphone, turn off “Let desktop apps access your microphone” (for all desktop programs at once), or set the voice key to “Off” on the settings' Shortcuts page.
  - Mac: System Settings → Privacy & Security → Microphone, turn off “幽默输入法”.
  - HarmonyOS: system Settings → Apps & services → Youmo IME → Permissions, turn off “Microphone” or “Read pasteboard”; or turn off “Record clipboard history” in the app.
  - iOS: system Settings → General → Keyboard → Keyboards → Youmo IME, turn off “Allow Full Access” (the keyboard still types, but learns no more words, cannot use the clipboard and has no vibration or key sounds); or turn off “Record clipboard history” in the app.
- **Delete all of your data**: uninstall the app; on Windows, tick 「同时删除……」 as you do, on the Mac 「学到的词和短语也删除」, and on Linux delete `~/.local/share/youmo` afterwards.

### Contact

For any question about this policy or your data, open an issue at https://github.com/Sraw/youmo-ime/issues, or ask in the Telegram group https://t.me/+ntPcjrpS1441NWEx or the QQ group (1072603549, https://qm.qq.com/q/4ZGwvCI8OA).
