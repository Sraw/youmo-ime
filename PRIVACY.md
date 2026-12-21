# 隐私政策 · Privacy Policy

[中文](#隐私政策) · [用户权利](#用户权利) · [English](#privacy-policy) · [Your rights](#your-rights)

## 隐私政策

本政策适用于幽默输入法的 Android、鸿蒙（HarmonyOS）和 iOS 三个版本。

幽默输入法不收集任何数据，也不上传给我们或任何第三方。三个版本都不联网、不发通知，不含广告、统计、崩溃上报或第三方 SDK。

### Android

不申请网络权限，无法联网。申请两个权限：

- **振动**：用于按键振动。
- **录音**：只在你第一次用语音输入时才问；只在语音输入进行时录音（按住空格到松开；或点麦克风到再点一下结束、收起键盘、60 秒没听到说话），语音在手机上识别，录音不保存、不发送。

另外：

- 改语音打错的词时问要不要记住：语音打进来的字只在内存里跟着，看你怎么改，离开输入框就丢掉，不存盘；点「记住」才把那个词存进用户词库。密码框等敏感输入框里不跟。问过几次、记住过几次这两个数只存在手机上，跟着「备份全部」走。
- Android 12 及以上系统自带的换机迁移（新旧手机直连）会把设置、学到和添加的词、自定义短语、导入的词库和主题一起搬到新手机，剪贴板记录不会。应用不使用云端备份。

### 鸿蒙（HarmonyOS）

不申请网络权限，完全离线。申请三个权限：

- **振动**（ohos.permission.VIBRATE）：用于按键振动。
- **麦克风**（ohos.permission.MICROPHONE）：导入语音包后，你在应用首页点「允许使用麦克风」时由系统询问，启动时不问；只在语音输入进行时录音，语音在手机上识别，录音不保存、不发送。
- **读取剪贴板**（ohos.permission.READ_PASTEBOARD）：只在「记录剪贴板历史」开着、而且你允许了这个权限时才读；只在键盘弹出、你正在输入时读，键盘收起时不读。刚复制的文字在候选栏上提示、点一下就能输入，并记进本机的剪贴板历史。在密码框里读到的当作密码：不记，提示显示成圆点。这个权限只在你打开剪贴板设置页（「记录剪贴板历史」开着时第一次）、打开「记录剪贴板历史」或点页面上的提示时由系统询问，启动时不问；不允许的话，仍能用系统的「粘贴」手动粘贴。

另外：

- 设置 App 和键盘是同一个应用的两部分，通过系统的「应用数据组」共用设置、学到的词、短语和剪贴板历史；这个数据组只属于本应用，其他应用读不到。
- 应用不使用云端备份，也没有接入系统的备份恢复扩展。

### iOS

不联网，不收集任何数据。键盘装好就能打字，不用打开「允许完全访问」：没打开时，键盘只读应用和键盘共用的 App Group（设置、你加的和学到的词、主题等），不往里面写任何东西，也不学词、不读剪贴板。打字时，词库在键盘自己的临时目录里抄一份来读，键盘收起时删掉；键盘被系统突然结束、来不及删的，留到下次弹出键盘时先删（在那之前，App 里清空词库也清不到这一份；删除 App 会一起删掉）。

「允许完全访问」由你在系统设置里决定开不开，随时能关；关掉不会删掉已经学到的词。完全访问在 iOS 上也允许键盘联网，但幽默输入法不联网、不发送任何内容；它只用于：

- 写 App Group：键盘把学到的词、在键盘上改的设置、剪贴板历史存进去，设置 App 在里面查看、修改和删除它们。
- 按键振动和按键音。
- 剪贴板：你在键盘上用复制、剪切、粘贴时读写一次；「记录剪贴板历史」开着时，你打开键盘里的剪贴板面板时读一次，把刚复制的文字记进剪贴板历史；点面板里的「粘贴」时读一次。系统可能会先问你是否允许粘贴。密码框里不读。

另外：iPhone 的 iCloud 备份和电脑备份会按系统规则带上应用的数据（设置、学到和添加的词等），剪贴板历史不会。应用自己不使用云端备份。

### 三个版本都一样

- 词典和模型在你自己导入的资源包（文字包）里，iPhone 版的文字包在安装包里、不用导入：导入时，应用只读你在文件选择器里选的那个文件，检查签名后复制到自己的目录，不删也不改原文件。
- 拼音解码、句子模型以及其他输入方式的识别都在手机上运行。
- 你输入的内容、学到的词和词频、剪贴板记录、设置，都只存在手机上这个应用自己的存储空间里。
- 为了按前文给出更准的候选，引擎会读输入框里光标前的文字，和你打的字一样只在手机上处理。密码框等敏感输入框不读、不学；在密码框里换成中文打的字也一样，不学、不记、不写进日志，离开那个框就忘。
- 只有你主动导出时（备份，用户词库、自定义短语、主题的导出；Android 还有日志和堆内存转储），这些数据才会写成文件，存到你选的位置。
- 卸载应用会删除它的全部数据。

本政策如有变动，会在这个文件里更新。

## 用户权利

幽默输入法存在你手机上的只有这些：设置；学到的词、词频和前后搭配；你加的词、导入的词库、自定义短语和常用词；剪贴板历史（最近和收藏）；导入的资源包、主题和布局；自动备份。全部数据只在你的手机上，所以你可以直接在应用里查看和删除，不用找我们：

- **查看和删除剪贴板历史**：键盘里的剪贴板面板，或设置里的「剪贴板」页，可以删单条，也可以全部清空。关掉「记录剪贴板历史」后不再记新的。
- **查看和删除学到的词**：设置里的词库和「学到的词」页能看到和删掉单个词；「清空学到的」一次清掉学到的顺序和次数，选「全部清空（回到刚装好）」连你加的词一起删。
- **自定义短语、常用词、主题、资源包**：在它们各自的页里删除。
- **带走你的数据**：用「备份与恢复 → 备份全部」（三个平台一样）或词库、短语、主题的导出，存成文件。
- **撤回授权**：
  - Android：系统设置 → 应用 → 幽默输入法 → 权限，关掉「麦克风」。
  - 鸿蒙：系统设置 → 应用和元服务 → 幽默输入法 → 权限，关掉「麦克风」「读取剪贴板」；或在应用里关掉「记录剪贴板历史」。
  - iOS：系统设置 → 通用 → 键盘 → 键盘 → 幽默输入法，关掉「允许完全访问」（关掉后照样能打字，只是不再学词、不能用剪贴板、没有振动和按键音）；或在应用里关掉「记录剪贴板历史」。
- **删除全部数据**：卸载应用。

### 联系我们

对本政策或你的数据有任何问题，可以在 GitHub 项目页 https://github.com/Sraw/youmo-ime/issues 提 Issue，或到 Telegram 交流群 https://t.me/+ntPcjrpS1441NWEx 、QQ 交流群（群号 1072603549，https://qm.qq.com/q/4ZGwvCI8OA ）里问。

## Privacy Policy

This policy covers the Android, HarmonyOS and iOS versions of Youmo IME.

Youmo IME collects no data, and uploads none to us or to anyone else. None of the three versions goes online or posts notifications, and none has ads, analytics, crash reporting or third-party SDKs.

### Android

It asks for no network permission and cannot go online. It asks for two permissions:

- **Vibrate**: for key feedback.
- **Microphone**: asked for only when you first use voice input; used only while voice input runs (from holding the space to letting go, or from tapping the microphone till you tap again, hide the keyboard or 60 s pass with nothing said); speech is recognized on the phone,
  and the recording is neither kept nor sent.

Also:

- When you correct a word voice got wrong, the app asks whether voice should remember it: what voice typed is followed in memory only, to see how you change it, dropped once you leave the field and never saved; only tapping “Remember” saves that word to your user dictionary. Password and other sensitive fields are not followed. How often it asked and how often you tapped “Remember”, two counts, stay on the phone and go with “Back up everything”.
- The phone-to-phone transfer of Android 12 and later moves the settings, the words learned and added, custom phrases, imported dictionaries and themes to the new phone, but not the clipboard history. The app uses no cloud backup.

### HarmonyOS

It asks for no network permission and works fully offline. It asks for three permissions:

- **Vibrate** (ohos.permission.VIBRATE): for key feedback.
- **Microphone** (ohos.permission.MICROPHONE): asked for by the system when, after importing the voice pack, you tap “允许使用麦克风” on the app's home page, never at start; used only while voice input runs; speech is recognized on the phone, and recordings are neither kept nor sent.
- **Read pasteboard** (ohos.permission.READ_PASTEBOARD): read only while “Record clipboard history” is on and you have granted it, and only while the keyboard is up and you are typing; never while the keyboard is hidden. What you just copied is offered on the candidate bar, typed with a tap, and kept in the clipboard history on the phone. What is read in a password field is treated as a password: not kept, and shown as dots. The system asks for it only when you open the clipboard settings page (the first time, with “Record clipboard history” on), turn “Record clipboard history” on, or tap the notice on that page; never at startup. Without it you can still paste with the system's “Paste”.

Also:

- The settings app and the keyboard are two parts of the same app. They share the settings, learned words, phrases and clipboard history through the system's app data group, which belongs to this app alone; other apps cannot read it.
- The app uses no cloud backup and does not take part in the system's backup and restore.

### iOS

It does not go online and collects no data. The keyboard types as soon as it is added, without “Allow Full Access”: without it the keyboard only reads the App Group the app and the keyboard share (settings, words you added and words learned, themes and so on), writes nothing there, learns no words and does not read the clipboard. While you type, it reads your words from a copy in its own temporary directory, deleted as the keyboard hides. If the system ends the keyboard before it can do so, the copy stays until the keyboard next opens, which deletes it first; until then clearing your words in the app does not reach that copy (deleting the app does).

Whether to turn on “Allow Full Access” in the system settings is up to you, and you can turn it off at any time; the words already learned are not deleted. On iOS full access would also let a keyboard go online, but Youmo IME does not go online or send anything; it uses full access only for:

- Writing to the App Group: the keyboard keeps learned words, settings you change on the keyboard and the clipboard history there, where the settings app lists, changes and deletes them.
- Key vibration and key sounds.
- The clipboard: it is read or written once as you copy, cut or paste with the keyboard; with “Record clipboard history” on, the pasteboard is read once as you open the keyboard's clipboard panel, to keep what you just copied in the clipboard history, and once as you tap “Paste” there. The system may first ask you whether to allow pasting. It is not read in password fields.

Also: iCloud and computer backups of the iPhone take the app's data along by the system's rules (settings, words learned and added and so on), but not the clipboard history. The app itself uses no cloud backup.

### On all three

- The dictionaries and models are in the resource packs (text pack) you import yourself; on the iPhone the text pack comes inside the app and needs no import. When you import one, the app reads only the file you pick in the file picker, checks its signature and copies it into its own directory, never deleting or changing yours.
- Pinyin decoding, the sentence models and the recognition of the other input methods run on the phone.
- What you type, the words and frequencies it learns, the clipboard history and the settings stay in the app's own storage on the phone.
- To suggest better candidates from what comes before, the engine reads the text before the cursor in the input field. Like what you type, it is handled on the phone only, and it is neither read nor learned from in password or other sensitive fields. Chinese typed in a password field is treated the same: not learned, not recorded, not written to logs, and forgotten once you leave the field.
- Your data is written to a file only when you export it yourself (a backup, your word list, custom phrases or a theme; on Android also the log or a heap dump), to a place you choose.
- Uninstalling the app deletes all of its data.

Changes to this policy will be made in this file.

## Your rights

All Youmo IME keeps on your phone is: the settings; the words, frequencies and word pairs it learns; the words you add, the dictionaries you import, custom phrases and common words; the clipboard history (recent and favourites); imported resource packs, themes and layouts; automatic backups. It is all on your phone, so you can see and delete it in the app yourself, without asking us:

- **See and delete the clipboard history**: in the keyboard's clipboard panel or the “Clipboard” settings page, one item at a time or all at once. With “Record clipboard history” off nothing new is kept.
- **See and delete learned words**: the dictionary and “Learned words” pages in the settings list them and delete single words; “Clear learned” clears the learned order and counts at once, and “Clear all (as newly installed)” also deletes the words you added.
- **Custom phrases, common words, themes, resource packs**: delete them on their own pages.
- **Take your data along**: “Backup and restore → Back up everything” (the same on all three platforms) or the export of your word list, phrases or themes saves it to a file.
- **Withdraw a permission**:
  - Android: system Settings → Apps → Youmo IME → Permissions, turn off “Microphone”.
  - HarmonyOS: system Settings → Apps & services → Youmo IME → Permissions, turn off “Microphone” or “Read pasteboard”; or turn off “Record clipboard history” in the app.
  - iOS: system Settings → General → Keyboard → Keyboards → Youmo IME, turn off “Allow Full Access” (the keyboard still types, but learns no more words, cannot use the clipboard and has no vibration or key sounds); or turn off “Record clipboard history” in the app.
- **Delete all of your data**: uninstall the app.

### Contact

For any question about this policy or your data, open an issue at https://github.com/Sraw/youmo-ime/issues, or ask in the Telegram group https://t.me/+ntPcjrpS1441NWEx or the QQ group (1072603549, https://qm.qq.com/q/4ZGwvCI8OA).
