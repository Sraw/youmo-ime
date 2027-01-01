# 安装与平台

## 去哪下载，下哪个文件
问法：在哪下载；下载哪个；要下几个文件；文字版和语音版有什么区别；text.zip 怎么没了；unsigned.zip 是什么；我的手机能用吗；华为手机怎么装；苹果能用吗；有电脑版吗；Windows 能用吗
答：安卓（Android 10 以上、64 位 ARM 手机）：在 GitHub Releases 最新版页面下面的附件里下两个文件：安装包 youmo-<版本>.apk 和文字包 youmo-text-v<N>.youmopack；先装安装包，再打开应用在 设置 → 资源包 导入文字包。要语音输入再下一个语音包（youmo-voice-basic 或更准的 youmo-voice-enhanced，二选一）同样导入。0.8.1 起不再有 -text.zip（文字版）、-voice.zip（语音版）两个合在一起的压缩包，0.8.0 及以前的页面上还有。也可以从 Google Play 安装（2027 年 1 月起公开）：https://play.google.com/store/apps/details?id=io.github.sraw.youmo ，文字包由 Play 自动装好，不用另外下。
鸿蒙：HarmonyOS 6.0 以上的手机，已在华为应用市场上架（中国大陆）：在应用市场搜「幽默输入法」，或打开 https://appgallery.huawei.com/app/detail?id=io.github.sraw.youmo 安装；0.8.0 起文字包随应用自带，装好就能打字，不用下载和导入（0.7.3 要在 App 首页自己导入，更新到 0.8.0 就不用了，以前导入的会自动删掉）。GitHub 上的 youmo-harmony-…-unsigned.zip 没有签名，不能直接装到手机上，给会自己签名的人用。
iPhone：iOS 15 以上，已在中国大陆以外的 App Store 上架，免费：用这些地区的 Apple ID 打开 https://apps.apple.com/app/id6850463436 安装。中国大陆还没上架，大陆的 Apple ID 暂时装不了。
Windows、macOS、Linux：公开测试版（beta），在 GitHub 的 v0.8.1 发布页下载：Windows 11（Intel、AMD 处理器）、macOS 14 以上（Apple 芯片）、Linux。
文档：getting-started.md#下载什么 platforms.md#现在能不能用 play.md#安装和文字包 platforms.md#windows-测试版 macos.md#安装 linux.md#安装

## 资源包是什么，怎么导入
问法：资源包怎么导入；youmopack 是什么；装好了打不了字，提示需要导入文字包；数据包；语音包怎么导入
答：词典和模型不在安装包里，在资源包（.youmopack）里：文字包必须有，没有它键盘不能打字；语音包、增强语音包可选，二选一。安卓：设置 → 资源包 → 导入资源包，选下载的 .youmopack（可多选）；也能在文件管理器里点它，选用幽默输入法打开。导入完原文件可以删；升级应用不用重新导入，卸载会一起删掉。
鸿蒙：0.8.0 起文字包在 App 里，不用导入；有比自带的更新的，可以在 App 首页点「导入更新的文字包」，一样的或更旧的不收。语音包在首页「语音包」一栏导入，导入后点「允许使用麦克风」。
iPhone：文字包在 App 里，不用导入；有更新的可以打开 App 点「导入文字包」。没有语音包。
设置：pack_import
文档：getting-started.md#导入资源包 platforms.md#鸿蒙版装好之后 platforms.md#iphone-版装好之后

## 第一次打开怎么启用
问法：装好了怎么用；怎么设为默认输入法；启用输入法；键盘不出来
答：打开 App 跟着引导走：去启用（系统「屏幕键盘」里打开幽默输入法）→ 选择输入法（设成当前键盘）→ 导入文字包 → 勾要用的中文输入法。系统提示「可能收集您输入的所有文字」是所有第三方输入法都有的固定提示，幽默不联网。鸿蒙版和 iPhone 版也有引导（0.8.1 起），没有导入文字包那步：文字包在 App 里。
鸿蒙：设置 → 系统 → 输入法 里打开幽默输入法，选「完整体验模式」，再选作当前输入法；基础访问模式下键盘起不来。
iPhone：打开 App，首页「开始使用」点「打开系统设置」，在幽默输入法那一页点「键盘」打开它（或 设置 → 通用 → 键盘 → 键盘 → 添加新键盘）就能打字，文字包自带。要学词、用剪贴板、保存键盘上改的设置、按键振动和出声，再在那里打开「允许完全访问」（不开也能打字；照样不联网）。
文档：getting-started.md#第一次打开 platforms.md#鸿蒙版装好之后 platforms.md#iphone-版装好之后
