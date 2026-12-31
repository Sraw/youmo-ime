# The app (`app/`)

This page has what is common: the packages, the clipboard and the imported dictionaries, the device's processor, the guide,
the settings, persistence and backups, permissions, languages. The rest is by area, each on all three platforms:

| Page | Read it before changing |
|---|---|
| [keyboard.md](keyboard.md) | the service and `InputView`; notices, motion and the pet; height, 横屏, 键盘样式, one-handed, floating; the candidate bar and the toolbar; a hardware keyboard; the code row |
| [keys.md](keys.md) | a key, its swipes, long press, marks and commands; glide, strokes and writing on the keys; how the scene draws a keyboard; layouts, the user's own too; which keyboard a field and an input method get |
| [themes.md](themes.md) | theme files and packs, what a theme draws, importing and exporting, skins of other input methods |
| [voice.md](voice.md) | voice input: the start, streaming, the polish, the enhanced pack, playback paused, the gain and the quiet |

Android glue, kept thin: read Android state and preferences, pass values to the Rust crates through
`lib/engine-binding`, apply what comes back. If a change adds an `if` that decides behaviour, ask whether it belongs in
`lib/engine-rs/board` with a test ([architecture.md](architecture.md#where-logic-goes)).

Of many a class named here and on those pages ime-core has only the values and constants: what it decides is the board crate's file of the
same name (`CodeRowHeight`, `FloatingKeyboard`, `KeyboardHeightLevels`: `keyboard_sizes.rs`, `floating.rs`), which the app asks
through engine-binding's `Rust…` of it (`RustCodeRowHeight.showsStrip`, `RustFloating`).

## Packages (`app/src/main/java/org/fcitx/fcitx5/android/`)

| Package | Holds |
|---|---|
| `core/` | The host's Android side: `KotlinHost` (the `HostApi` over the Rust host, engine-binding's `RustHostDoor` behind `HostSeam`; its lifecycle and config files, [host.md](host.md#the-apps-side-kotlinhost)), `HostDispatcher` (the host thread and clock), `AppHostStrings` (the host's texts from app resources), `HostApi` (suspend calls into the host; its `eventFlow`, the host's own `HostEvent`s out of it), `EngineBridge` (the Rust engine, `RustEngines`, with its Android side: assets, user dir, saves), `SubtypeManager` (the system lists the keyboard once, by input_method.xml's one subtype; on Android 14+ the service's start clears the subtype an input method each that 0.7.0 and before added, which the system keeps), `InputMethodNames`, `NativeCpu` (the `CpuNative`), `CpuProbe` and `ThisDevice`; the Android-free DTOs of the same package (`KeySym`, `KeyStates`, `CandidateWord`, `InputMethodEntry`, `FormattedText`) are in ime-core, their `KeyEvent` conversions here (`KeySymEvents.kt`, `KeyStateEvents.kt`) |
| `daemon/` | `HostDaemon`: the one fcitx instance, shared by connections (`HostConnection`) |
| `input/` | The `InputMethodService` (`FcitxInputMethodService`), `InputView`, and what the keyboard shows: `bar/` (the candidate bar / toolbar, `KawaiiBarComponent`), `candidates/` (horizontal bar, expanded grid, floating window for physical keyboards), `keyboard/` (`TextKeyboard`, `T9Keyboard`, `NumberKeyboard`, `KeyDef`/`SceneKeyDef`, `CustomGestureView` and `KeyWakeTimer` (the platform of a key's gesture, `RustKeyGesture`), `CommonKeyActionListener`, `canvas/`: the scene drawing), `picker/` (symbols, emoji), `popup/` (key previews, long-press keyboards), `clipboard/` (the panel's two pages, 最近 and 收藏, and 切词: [The clipboard panel](#the-clipboard-panel)), `editing/` (text editing panel, `InputConnectionEditor`), `status/` (the "more" panel), `preedit/`, `broadcast/`, `wm/` (`InputWindowManager`), `handwriting/`, `floating/` (the floating keyboard), `dialog/`, `editorinfo/` (the `EditorInfo` inspector), `learning/` (a candidate's long-press menu worded by the app from the engine's `LearningResult.Menu`, `CandidateLearningMenu`; its head, `BaseInputView.showCandidateActionMenu`, the engine's `CandidateCard` stepped through by ime-core's `CardNav`: the reading line `CompactLineView`, `WordCardView`, `CharCardView` (`candidates/`), each a view tapped on its own in the list's first row, one column in the floating candidates window; the undo chip, `UndoChip`, the keyboard's one notice: see [Notices](keyboard.md#notices)) |
| `data/` | File-backed managers: `pack/` (the resource packs: `PackStore` the installed shelf and its state, `PackImports` an import from the picker in the app's scope with its progress and results, `AppData` every data file's door, a pack's file or the APK's asset; data-and-build.md#resource-packs), `prefs/` (`AppPrefs`, the managed preference framework), `theme/`, `clipboard/` (Room), `pinyin/` (imported dictionaries, custom phrases: [Imported dictionaries](#imported-dictionaries)), `punctuation/`, `quickphrase/` (`QuickPhraseManager`: the user's quick input, `mine.mb` (entries with notes, and folders) and `mine.used` read, changed and written whole under one lock, the settings page and the keyboard both writing; files of before read converted and written as version 2 at the next change, host.md `QuickPhraseFiles`; backups take `data/quickphrase.d` as a followed directory, an old backup restored read the same way), `layout/` (`CustomLayouts`: the user's own layouts, `files/layouts/<id>.xml`, written through `<uuid>.saving` and a rename under the lock the list clears a kill's `.saving` under (one over a minute old: a save of another process is younger), listed parsed once a file (path, mtime, size; its text not kept, a throw reading one makes it 读不出), names shown without `LayoutCheck.hidden` characters, the `.converted` record of theme packs' layouts turned into custom ones; the rules, ime-core `input/layout/`: `CustomLayoutFiles` names and limits, `LayoutImport` an import's verdict; a card's keys are engine-binding's `LayoutThumbnail`, read off the Rust scene (`RustScenes.build`); 061-custom-layout §4), `UserDataManager` (backup/restore; `layouts/` goes in a backup, a restore lays the backup's over the phone's by id, each held to `CustomLayoutFiles.restorable` (the non-strict check, a family of the list, no app id or key-name prefix) and the phone kept within 100, its own first; `.converted` merged; best effort: a failure is logged, the restore goes on) |
| `ui/` | Settings: `main/` (`MainActivity`, `MainFragment` = the home page, `settings/` pages and `SettingsRoute` (外观 is `theme/ThemeFragment`: the preview over three tabs, 主题, 大小与样式 and 布局, `layout/LayoutListFragment`, whose card tapped shows in the preview till the tab is left), `settings/search/`), `setup/` (the first-run wizard), `common/` |
| `utils/` | Small helpers (`AppUtil`, `KeyboardPages`, `Const`, extensions) |

### The clipboard panel

`input/clipboard/`:
- The panel's two pages, 最近 and 收藏, picked and laid out by the board's `clipboard_pages` (the page it opens on: the remembered one unless `ClipboardManager.copies`, a count in memory, grew since it was left; each entry's menu; the empty favourites' hint; whether a paste goes back to the keys, from the list, the search or 切词 (`ClipboardWindow.returnsAfterPaste`): not while the bar's lock is on, a flag in memory `InputView.finishInput` clears, so hidden keys or another field find it open). The user's own folders of 收藏 are the board's `clip_folders`: the row's buttons (收藏 always has the row, 全部 and ＋ with nothing kept, so a folder can come first and nothing moves as the first favourite does; 最近 only where some entry is of a kind; the search, 最近 with recording off, a clipboard that cannot be read and iPhone without full access, none), the second menus, a folder's menu, how a backup's join the phone's.
- A paste moves a recent entry first (`ClipboardManager.used`) unless 点过的条目移到最前 (`clipboardMoveUsedFirst`) is off: the panel's when it closes (moved under the finger, another would be tapped), the bar's suggestion's and 切词's at once.
- The search (`ClipboardSearchUi` over the lists, as the emoji's: `EmojiSearchUi.Keyboard`'s letters into `EmojiSearchQuery`) matches with the board's `clipboard_search::ClipboardSearch`, Latin letters as written and a Han character by any reading in full or its start (`HostApi.charSyllables`, the engine's shared map), over both pages read whole (`ClipboardManager.entries`; the page it opened on first, 最近 only with the history on, dotted ones left out) on `Dispatchers.Default`.
- A result's long press is its own page's card's menu (`ClipboardAdapter.offerMenu`; a starred one of 最近 has 取消收藏 for 收藏), and each action and undo reads the entries anew under the same letters (`searchAgain`).
- A favourite is a copy, a row with `pinned=1` (`ClipboardEntry.favorite`), ordered by its `timestamp`, untouched by the limit, the trash and a paste.
- A copy looks for its text among the recent alone.
- Unfavouriting one with no recent copy moves it to 最近 first, untrimmed till the next copy (最近 may show one over its limit meanwhile: a trim would take what the undo gives back) (with the history off or a limit of 0, which keep none, it is marked deleted instead, the undo's to give back).
- 「切词」, `ClipboardChunksWindow`, from an entry's menu (back to its page) or the bar's suggestion held (`ClipboardSuggestionUi.offerSplit`; back to the keys; not offered on a dotted one), shows ime-core's `ClipboardChunks` pieces, picked by tap or by a sideways sweep (the board's `clipboard_chunks::SwipePick`), Chinese split by `HostApi.wordBoundaries`, committed or copied (「复制」: a clip like any app's, marked sensitive when the entry is, so the history and the bar's suggestion take it by the listener).
- The history at scale measured by `ClipboardScale`, JVM and device: on redroid at 10 000 entries opening ~30 ms, clearing ~0.2 s; at 100 000 opening ~0.1 s, a page half way down ~0.35 s, clearing ~1.5 s.

### Imported dictionaries

`data/pinyin/`:
- Imported dictionaries, custom phrases.
- Sources are `<name>.txt.gz[.disable]`, named through `SourceNames`.
- `MergedDictionary` compiles the dictionaries turned on into `merged.ymd` on one `dictionary-compile` thread, keyed by a stamp of the sources, the base data and a compiler revision.
- The engine maps the file, uses a stale one until the new one is made, and is reloaded through `made`.
- An older build's plain `.txt` is work by itself (`SourceNames.unconverted`: `current()`, `pending()`, `mergedWords` count it): the next compile gzips it first (`Step.CONVERT`, the progress's first share, 正在转换 on the 词库 page, the idle bar's 正在升级词库格式) through `<name>.txt.gz.convert.tmp`, and is an upgrade (UPGRADE) only by what it finds: a text converted or not, a v1 `merged.ymd` dropped, or `.merged.upgrading` (written before the first conversion or the drop, deleted when a non-import compile ends, so a kill in between is still an upgrade at the next start); never by files' times.
- A text that cannot be read, or a `.gz` that is not gzip or is cut short, is skipped and listed in `.merged.unreadable` (the page: 读不了 / 文件损坏，可能不全, delete and import again; a damaged `.gz` keeps what was read before the damage).
- A text whose gzip cannot be written (the disk full) stays as it is, listed in `.merged.unwritten` (the page: 没转换成, free space and reopen).
- A text converted whose delete is refused is listed in `.merged.left`: not converted again while its `.gz` of the same state is there (its words are in it).
- Each compile tries its delete again (no reconversion, no UPGRADE) and drops the entry once it is gone, or once that `.gz` is (deleted outside the page, or a restore left only the other state), the text then converted like any other.
- The entry is the text's name on, length and mtime (`leftKey`), so a turn keeps it.
- Listed files are skipped at each start and reload till they change.
- Only a `.merged.left` text leaves `pending()` false, an unreadable or unwritten one keeps it true (its words are owed).
- `.merged.failed` holds the stamp of a compile that failed and is written before one starts, deleted as it ends well or is cancelled: a process killed in it (by the user, a reboot, its memory) makes it once more at the next start, the stamp then followed by `once` (which 0.7.3, comparing the whole text, does not take for a failure), and one killed twice has failed and is not made by itself again, as the words may be what ended it.
- The last `merged.ymd` goes on being used, the page says 词库没能更新.
- An older version's `.dict` being read into text is named in `.reading` in its folder in the same way, with how often it was begun: one found there at the next start is read first, once more, and after a second kill put aside as too large, not read again.
- Opening the 词库 page (`retry`) clears `.merged.failed`, `.merged.unwritten` and `.merged.unreadable` (but a damaged `.gz`'s entry), never `.merged.left`.
- Imported words are missing until it ends.
- `turn`/`delete` resolve a dictionary by name under the sources lock, never the `File` the page listed, and act on all its files together: `turn` renames a text and its `.gz` both (the text turned back if the `.gz`'s rename is refused), `delete` deletes the text first and keeps the `.gz` if that is refused, so the two never split.

## This device's processor (`core/CpuProbe.kt`, ime-core `device/`)

`ThisDevice.profile` is the one `DeviceProfile` of the process, which the 性能档位's 自动 (`ModelChoice.AUTO`,
the default), the engine's matrix kernel and the pinning read, and the settings and 关于 show (关于 the kernel that runs,
`ThisDevice.kernelName`: `JVM` where the library did not load):

- `CpuProbe` reads raw facts alone under an injectable root: `possible` cores, each one's MIDR
  (`regs/identification/midr_el1`, else `/proc/cpuinfo`, which lists the online alone), `cpu_capacity`,
  `cpufreq/cpuinfo_max_freq`, HWCAP/HWCAP2 through `CpuNative`; `Cpus_allowed_list` for the log only.
- `Profile::of(facts)` decides (`lib/engine-rs/settings/src/device.rs`, through `RustDeviceProfiles`), pure: LOW when every core was read and all are little (first: A510 and A520
  have i8mm); else HIGH for i8mm (HWCAP2 bit 13) or a big
  core A77 or newer (`new_big`); MEDIUM otherwise, never LOW with a core unread (it may be a big one).
  The kernel is SDOT where HWCAP says dotprod, MLAL on other arm64, the portable one elsewhere; a dotprod
  known by MIDR alone (pytorch/cpuinfo's list) runs MLAL until tried. The big cores are those above the midpoint of
  `cpu_capacity`, else of the top frequency; none where all are alike.
- `youmo-settings` decides (engine-binding's `RustDeviceProfiles`) in
  two steps on Android: Kotlin reads the store and hands it and the CPU facts to `device_profile_open`, writes what it says
  and the trial's mark, runs the trial, and writes back what `RsDeviceTrial.tried` returns (`load`, which takes no
  callback, is for the other Rust callers); a trial's crash safety rests on Kotlin writing the mark synchronously first. It
  decides once per key (`Build.FINGERPRINT`, version code, commit) and keeps it in
  device-protected preferences (`device_profile`, `PrefsProfileStore`, so before the first unlock too); `MainActivity`
  starts it on a thread of its own (`ThisDevice.warm`; none once decided, as a rotation calls it again), so a page finds it decided or waits for the rest. Without the engine's library nothing is decided: the level row's 本机 says 引擎加载失败, the about page's processor row that the engine failed to load. A trial
  that died is recorded by `Build.FINGERPRINT` (`sdot_died`), so an app update does not retry it; a system update
  does. The SDOT trial for a MIDR-only dotprod writes `sdot_trial`
  (`commit()`) before running `CpuNative.sdotSelfTest` pinned to each core in turn, the thread put back on every
  possible core after (as `BigCorePin` does): a trial left behind is a process killed by SIGILL, MLAL for good; a core it could not reach, or whose
  kernel ran the test elsewhere, is tried by the next process, MLAL for good after three. `sdotSelfTest(cpu)` answers
  in three: `SDOT_ELSEWHERE` when `sched_getcpu()` is not `cpu` before or after the sum (core_ctl may run an isolated
  core's thread elsewhere despite the mask), `SDOT_FAILED` for a wrong sum (always on x86_64), else `SDOT_PASSED`.
- The engine is told the profile's kernel as it is made (`lib/engine-rs/kernel`); SDOT is
  taken only where HWCAP says dotprod or the trial passed, else MLAL, and x86_64 is always portable. Each call is
  dispatched:

  | Kernel in force | m = 1 | m ≥ 2 |
  |---|---|---|
  | SDOT, `columns % 16 == 0` | SDOT | SDOT |
  | SDOT, other column counts | portable | MLAL |
  | MLAL (arm64 without dotprod) | portable | MLAL |
  | MLAL due and −128 in the activations (MLAL's int16 would overflow) | portable | portable |
  | x86_64 | portable | portable |

  Every kernel gives the same bits, so the choice changes speed alone.
- `BigCorePin` (a `CorePin`) pins a stretch of the engine's computation to the big cores and then puts the thread
  on every possible core (`DeviceProfile.possibleMask`; every bit where that is refused), which the kernel cuts to
  the cpuset, once for nested stretches; refused (EINVAL, a cpuset without them), it is not tried for 10 s. Never
  the mask read before: `sched_getaffinity` leaves out the cores offline or core_ctl-isolated then (the 6T's 4 and 6
  idle), so restoring it shrank the thread a little more each key, and from Linux 6.2 a mask set outlives a cpuset
  change.
  Pinning and the kernel change speed alone, never a candidate. `BigCorePin.enabled` is off for measurements
  (`EngineEvalRunner`'s `-e pin off`).
- Wiring: `EngineBridge` hands `RustEngines.Parts.pin` `ThisDevice`'s `BigCorePin` (none without the library): the Rust host's keys (not a release) and other typing entries (`RustHostDoor.sendKey`,
  `enterPinned`), the context, its reading ahead and warming up, ink and glide run pinned, the host's other entries not
  (settings and modules sent may start a thread, which would inherit the mask). A thread made on demand within a stretch
  calls `CorePin.unpin` first (`engine-phrases`, made again at a deletion from the candidate menu); Unicode's index thread,
  started by a key at its first use, keeps the mask for its one job;
  `KotlinHost` opens the host with `autoLevel = ThisDevice.profile.autoLevel`. `HostTest` pins to the cpuset's
  last core through `ThisDevice`'s test setter (the emulator has no big cores), checks that it did, typing alone too, a pick and a phrase deleted from the candidate menu, and that no
  thread is left off the process's cpuset after a sentence. Under Robolectric (`Build.FINGERPRINT` `robolectric`)
  the profile is `ThisDevice.TEST_FACTS`'s, MEDIUM, never the build machine's `/sys`.

## The guide and the version intros (`ui/setup/`, `ui/guide/`, ime-core `guide/`)

What a user sees: docs/getting-started.md 「第一次打开」, 「从旧版本换过来」. What is decided is `youmo-settings`' guide and
`youmo-pack`'s `guide_page`, through engine-binding's `RustGuide`/`RustGuideOpening`; who a feature is for (`GuideFeature.availableTo`)
and the input method page's picks (`ImPicks`) are still ime-core's on Android; the board crate's `guide_picks` is the same
rule for HarmonyOS and iPhone, whose pages come from `youmo-settings`' `guide::intros` (a page added to `IntroPages.kt` is
added there: its test compares the two). The app reads prefs and the engine, passes values in, and
shows what comes back. Without the engine's library there is no guide: nothing is judged (judged at a start that has it) and
the launcher opens the settings' home, which says the engine failed.

- **New install or upgrade** is judged once, in `FcitxApplication.judgeGuide` after the retired prefs are dropped, and only
  while `intro_seen` is absent: data from before (`first_run` stored false, `files/engine`, a pack in the device-protected `files/packs`)
  means an upgrade (`intro_seen=""`, the newest intros due), none a new install (`guide_pending=true`, `intro_seen` the newest:
  the guide's feature pages stand in for them). Direct boot reads and writes nothing; the unlocked start judges.
- **Four keys** in the default prefs: `guide_pending`, `guide_step` (the page left on), `intro_seen`, `intro_never`. They go
  with a whole backup (`UserDataManager` exports every prefs file): restoring a 0.7.0 backup brings back what was seen, a
  0.6.x one has none, so the restart judges it an upgrade. A learning-only restore touches no prefs.
- **Entry**, set once by `MainActivity`: `LAUNCHER` (the guide, else the intros due), `PACK_GATE` (the keyboard's
  「需要导入文字包」: the guide's pack page even after a back this process), `KEYBOARD_ROUTE` (a page opened from the keyboard,
  or a file opened to import: nothing pops; a file not opened is the launcher's). A file opened (`ACTION_VIEW`: the dictionary
  extensions, `.youmopack`, `.youmobackup`, `.theme`, `.layout`, or any `content:` URI of `application/octet-stream`, as file managers send one without
  its name) is told by its first zip entry (a layout by its root element), then its name's extension (`youmo-backup`'s `opened_file`, every platform's; `RustOpenedFile` here): a pack is asked
  about and goes to `PackImports` on the packs page, a backup to `SettingsRoute.Backup(uri)` (with a restore pending, the page
  alone: no restart from another app's intent), a theme or a layout to `SettingsRoute.OpenedLook` (外观, whose own import checks
  and asks, a 3.0 theme too: `Opened.Unasked`), anything else to the dictionary's question when its name is a dictionary's
  (`OpenedFile.DICTIONARY`: the base's extensions, Rime's, `.fxlb`), else 「不是能导入的文件」 (octet-stream offers the app for every
  file of no known type). The import pickers ask for `*/*`
  and read the content (a text one refuses a NUL, Rust's `picked_text`). The entry is decided at an opening and at
  a return after the user left the app (`onUserLeaveHint` not from a page `MainActivity` opened, followed by a stop; a rotation
  keeps what was due), never back from a picker, a permission's dialog or the system's settings opened from a page (`RustGuideOpening`,
  `youmo-settings`' `RsGuideOpening`, holds when, told the activity's lifecycle). The intros wait for the engine's read of the input methods in use without a
  limit while the home page stays resumed; a page opened, a pause or a leave meanwhile drops it (not seen) until the next return.
  `Timber.i` lines `guide: …` say which: the read dropped and why, the decision, and a none for a skip this process. A back on the first page sets `SetupActivity.skipped` for the process: no
  guide and no intro again in it (an intro left on its system steps is not seen), the next process decides again.
- **Pages** are ids: `welcome`, `enable`, `select`, `pack`, `ims`, and `f:<id>` for a feature page. `IntroPages.PAGES` registers each
  feature page (title, body, alt text, image, and the `GuideFeature` a user must have for it); `GUIDE` lists the guide's, `INTROS`
  each version's, old to new. From 关于 a version opens every page with its stand-ins (`IntroPages.whole`), as each user may
  have seen theirs. A page once released is not edited: a later version adds its own. Which pages a user gets is
  `GuideFeature.availableTo` against the input methods ticked (the guide) or enabled (the intros); at most `GuidePolicy.CAP` show.
- **No version parsing**: the order of `INTROS` is the order; `intro_seen` holds the last version seen, one this build does
  not list (a downgrade, a newer backup) counts as all seen. A test build that showed 0.7.0's intros keeps the release from showing them again.
- **One look for every page**: left-aligned, 24 dp in, every heading the same row (`guide_heading.xml`: the app's icon at
  36 dp beside the title), the welcome and the system steps from the top, a feature page's under its picture. The text-pack page says the pack in use once: its status line, the import
  results without the one that only repeats it, and the 「不导入的话…」 note only while the pack is not usable (`youmo-pack`'s `guide_pack_warns`/`guide_pack_restates` through `RustGuide`).
  Each listed input method has its own line (`ImPicksFragment.DESCRIPTIONS`).
- **The input method page** reads the engine each time it is entered (a restore may have changed
  the list): changed since it was last read, it takes the picks' place, touched or not, as they would be written over it; else they are kept,
  in the `SavedStateHandle` too. 下一步 writes only what changed
  (`ImPicks.after`), after `HostConfigDir` says the config is writable; nothing ticked writes nothing. 下一步 waits while the
  list is read and the bar while it is written. A write the engine has not answered in 10 s is said not saved but is finished
  when it answers (the keyboard), and the next 下一步 waits for that one instead of writing again, then writes what was picked since; no read is started while it lands. What is then the
  user's is the list as the engine kept it. Read again with a keyboard layout of the user's come or gone, the keyboard choices
  are built anew. A guide resumed on a feature page lands on it once the list is read.
- **Images**: `uat/tools/intro_shots.py` makes `intro_<id>.webp` in `drawable-nodpi` and `drawable-night-nodpi` from an
  emulator (720 px wide, WebP 80), committed; `IntroPagesTest` holds each at 60 KB at most and a version at three pages, and refuses a `--placeholder` picture (marked in its XMP).

### On HarmonyOS and iPhone

The same rules through `ffi-ohos`' and `ffi-ios`' `guide_door`; the shells hold when to ask and the four keys, in the app's
settings (`common/Guide.ets`, `pages/Guide.ets`, `pages/Intros.ets`; `App/Guide/GuideModel.swift`, `GuideView.swift`).

- **Pages**: `guide::intros::setup` is each platform's list. No `pack` page: the text pack comes with the app. iPhone has no
  `select` either (🌐 is how one changes there) and no page of voice (`NOT_ON`).
- **Used before** is what stands there without the guide: any setting written, words the keyboard answered with. On
  HarmonyOS the keyboard on, or having written, says it only in an app updated since it was installed: chosen in the
  system's settings it writes at once, and a new user may do that first.
  Judged before the app writes its first setting, so the look at the settings comes first at a start. Such a user is taken to have seen `SEEN_BEFORE_INTROS`: 0.8.0's intro comes, 0.7.0's is under 关于 alone.
- **When**: at a start and a return to the front, over the home page only (an iPhone's
  guide stands in the pages' place, as VoiceOver reads what is under a view drawn over them). A page the keyboard asked for
  and a file opened with the app come first, and nothing pops over them.
- **iPhone cannot know** whether the keyboard is on or has 允许完全访问: ours seen in the page's own field is the only sign, so
  outside the guide the step is never said to be missing. The page says what 允许完全访问 gives and that typing works without it.
- **HarmonyOS** asks `getInputMethodState`: the basic mode does not count as on, as the keyboard does not start in it.
- **Restore**: 备份全部's file goes to 备份与恢复 and a `.fxlb` to its import, over the guide, which reads the settings anew after, by
  the rule of Android's input method page. On iPhone, where a backup opened from elsewhere is restored over any page of the guide, none is
  turned and nothing written while the backup's work runs, whether it ends well or fails.
- **Images**: `ios/tools/intro-shots.py` (`testIntroPictures`'s screenshots, `ios/App/Guide/pictures`) and
  `harmony/tools/intro-shots.py` (an emulator, `resources/{base,dark}/media`), with Android's limits. A page added to
  `intros.rs` needs its picture on each: `GuideTests` fails without, and HarmonyOS's `PICTURES` names each.

## Settings

Two stores, deliberately:

1. **App preferences** (`SharedPreferences`), through the managed preference framework in
   `data/prefs`: a `ManagedPreferenceCategory` (`AppPrefs.Keyboard`, `Candidates`, `Clipboard`,
   `Symbols`, `Advanced`; `ThemePrefs`) declares each preference with its UI in one line
   (`switch`, `int`, `enumList`, `twinInt`, `levels`). A page is a `ManagedPreferenceFragment` over
   a category, or some sections of it (`createUi(group, section)`: of `Keyboard`, 按键 draws three, 语音输入 two,
   声音与振动 one; each page's `build` draws only those, as search reads it, the rows a page adds in its fragment).
   These are what the keyboard reads. When a row is greyed out (`enableUiOn`) or an input method page's row or section
   is shown (`shown`, `Unless`), the shared schema says (`SettingConditions` over ime-core's `SettingsSchema`, the
   resource `/settings/schema.json` that `lib/engine-rs/settings` exports, the platform's facts passed in); every key's
   type, default and range in `AppPrefs`, `ThemePrefs` and `EngineOptions` is held to the schema by `SettingsSchemaTest`
   and `EngineOptionsSchemaTest`, so a new or changed setting goes into the Rust table first (`SETTINGS_RECORD=1
   cargo test -p youmo-settings` writes the export anew).
2. **fcitx config** of the input methods: `conf/androidengine.conf`, its options in ime-core's
   `EngineOptions` (the former addon's table), read by the engine (`EngineSettings`). The pages for the app's own input
   methods are built by `InputMethodSettings` from a list of `Item`s (`Toggle`, `Choice`, `Flags`,
   `Page`, and `AppChoice`/`AppToggle` for the few app preferences that belong to one input method,
   such as 九键's multi-tap or English's auto-caps, or to all of them on the shared page, such as
   glide typing, paired brackets and replacing a sum), over `HostApi.imOptions`/`setImOptions` (a page's options by path).
   The options every input method shares are one group in `EngineOptions`, so they are on one page,
   通用输入 (`InputMethodSettings.SHARED`, `SharedInputFragment`, saved through pinyin's config),
   each saying which input methods it is no use to (`notFor`); 每页候选数 is on 实体键盘
   (`HARDWARE_KEYBOARD`). An option no use to pinyin on the 14 keys names `InputMethodCatalog.PINYIN_KEYS`
   in `notFor` (said 「拼音 14 键」, `InputMethodNames`), shown whichever keyboard is chosen, not
   hidden: the hardware keyboard types full pinyin still. 拼音's 键盘 (`AppChoice` over
   `pinyinKeyboard`) is the first row of 拼音's page, in no section. 双拼's 键盘 (`AppChoice` over `shuangpinKeyboard`) is in its 方案 section, nothing on the page hidden; glide says not for 「双拼 18 键」 and 「九键双拼」 (`SHUANGPIN_KEYS18`, `SHUANGPIN_NINE`: neither glides), fuzzy u↔v not for 「九键双拼」 (`SHUANGPIN_NINE`, u and v one key). A page saves only the paths it shows (`InputMethodSettings.only`), so one
   left open behind another cannot write back the shared options it read before. A `Toggle` with an `Unless` (双拼's 按偏到键中间也纠,
   unless 简拼 is on; a table's 直接上屏 and 顶字 unless its 整句连打 on the same page is, `Unless.group`) is greyed, shown off and says why while the option holds,
   at once where it is on the page. HarmonyOS does the same (`inSentences` in `InputMethods.ets`); iPhone's greyed switch shows what is stored
   (`InputMethodSettings.commitsItself`). The page reads other pages' options
   again each time it is come back to (`HostPreferenceFragment.readAgain`) and is made anew where one changed.

Rules for settings, all decided:

- **Few settings.** The home page is one flat list without headers, each row a title and a line of
  what is in it (`MainFragment.HOME`: 输入法 / 通用输入 / 词库与短语 / 外观 / 按键 / 语音输入 / 声音与振动 /
  剪贴板与表情 / 实体键盘 / 备份与恢复 / 资源包, then 界面语言), each page's toolbar title is its row's (语音输入's line,
  on purpose, says why voice cannot run while it cannot: search keeps its fixed `home_voice_summary`); each
  input method's page has only its own options under a first row to 通用输入; fcitx's global
  options and addon list are not shown. Before adding a setting, ask whether a good default would do.
- **语音输入** (`VoiceSettingsFragment`). Whether voice runs is ime-core's `VoiceAvailability.of(PackStore.status(VOICE),
  VoiceFeature.lastFunLoads)`: no pack, one to update, damaged, for a newer app, or the enhanced pack whose runtime does
  not load; `funLoads` not read yet (null) counts as loading, so a page is never greyed then lit. While it cannot run,
  a card on top says why (its button 导入语音包 for no pack, else 去资源包) and the rows of `settings` are greyed (every row but
  语音包 and 怎么开始说话; a new row goes in that list), 句末句号 also while 标点换成空格 is on; an import going on (`PackImports.running`, any pack's) changes only the
  card's words where voice cannot run, the greying by the status alone. The page and the home row follow
  `PackStore.state` while started and read again on resume; the runtime is read on IO (`VoiceFeature.funLoads`) once
  a process, as it does not change in one, and kept for the next page; an import redraws the page as it starts and ends,
  not at each percent. 怎么开始说话 says `VoiceStart.of(hold, micOnBar)` (ime-core) and opens 按键 with
  长按空格 pointed at (`SearchHighlight.point` on the new entry before its fragment is made). A search's flash of a
  disabled row, which draws no pressed state, lays `SearchHighlight`'s VEIL over it for the flash, lifted
  at once if the row's view is recycled meanwhile.
- **One concept, one setting.** Do not split what the user sees as one thing into two knobs (the
  long-press character is the swipe character is the corner label).
- **Levels over numbers.** Sizes, delays, vibration and volume are shown as a few named levels
  (`levels(...)`, e.g. 紧凑/矮/标准/高/很高) over the int preferences, which are declared in `hidden {}` (shown only through the levels).
  The level shown is the nearest to what the preferences hold, each key's distance over its levels'
  span (`LevelPick` in ime-core); the level itself is not stored, so adding one can show an old odd
  value as a neighbouring level, its numbers unchanged. 键盘高度's levels are `KeyboardHeightLevels`'
  (ime-core), as the keyboard reads 紧凑 by the same numbers. Two exceptions. 按键音音量: a
  0–100 slider (0 = 系统默认), its sound played as the finger lifts, the levels it replaced gone.
  键盘底部边距 (`ManagedPreferenceUi.BottomPadding`, `BottomPaddingPreference`): 跟随主题, 贴底 and 自己调, whose dialog
  has a slider each way up, dp from the screen's edge. It is stored as 贴底's flag with the numbers
  (`keyboard_bottom_flush` 1, `keyboard_bottom_padding*` N), which Android 0.7.3 already placed N dp from the edge, so a
  backup to it keeps the place (HarmonyOS and iOS before 0.8.0 do not). A slider not moved leaves its way up where it
  was: `keyboard_bottom_over*` M (default -1, none) keeps it M dp over the bar, whatever that turns out to be, and its N,
  worked out over the bar last known there, is only for versions without the key. On a screen 600 dp wide the landscape
  number is the upright keyboard's too, which the dialog says. With the flag 0 the numbers are over the navigation bar:
  无, 少 and 多 of older versions, listed as 以前选的 till another is picked. The sums are the board crate's `keyboard_sizes`
  (`bottom_px`: what is in the bar's place, what is over it; `kept_over_dp`: what an unmoved slider keeps;
  `from_edge_dp`: where the sliders start; `bottom_choice`). The live preview and 确定 are Android's; HarmonyOS stores a
  slider as it is let go, over the system's row its keyboard was last told of each way up (`system_row*`, the keyboard's
  file). `InputView` works them out again as the bar's inset changes; the page's preview has the inset the keyboard's
  window was last told (`KeyboardArea.navUnder`), as an activity is told of a thinner strip. HarmonyOS and iOS cannot
  draw in the system's row: `over_row_dp` takes it off.
- **跟随主题 of the keyboard's size** (060-render-p3 T5). 键盘高度, 两侧边距 and 底部边距 have 跟随主题 first
  (`levels(..., follow =)`: a `PBool` of `AppPrefs.Keyboard`, `keyboard_*_follow_theme`, default true,
  declared in `hidden {}`): picked, it is set and the ints are removed (their defaults); a level
  picked unsets it. `KeyboardArea.sizes()` (ime-core `KeyboardSizes`) is the theme's size
  (`Theme.keyboardSizes`, `keyboard { height; side-padding; bottom-padding }`, of the theme in use as
  `SceneThemes` reads it; a test's `KeyboardArea.themeSizes`) where a setting follows and the theme sets
  one, else the ints; 紧凑 and 贴底 are read from it too (a theme's bottom padding followed is no
  贴底), `KeyboardHeightCap` after it as before, floating still without paddings. A theme 3.0 and the
  built-in ones set no size. `ThemePrefs.migrateSizeFollow` (from `ThemeManager.prefs`) once moves an
  upgrade's sizes: each at its defaults (贴底's flush is not) follows, one set does not; the mark
  `keyboard_sizes_follow_migrated` is a key of no preference: an older
  version's backup brought back, which has none, is moved again. The mark is copied to device-encrypted
  storage with the theme preferences, and a stored `keyboard_*_follow_theme` counts as done too (only
  0.6.0 writes one), so a start before the first unlock never makes a default level picked follow; a
  number that is no int is taken as set. The three flags are listened to as the ints are (the service's
  紧凑 check, `ThemeFragment`'s `SIZE_KEYS`, the preview's), since a level whose ints are stored already
  changes only its flag; the preview measures itself again on a theme switch. `TextKeyboard.widthDp`
  (floating's width, the split placement) reads the side padding from `KeyboardArea.sizes()` too.
  `ThemePrefsMigrationTest`, `KeyboardAreaTest`, `ThemeSizesUatTest`, `youmo-board`'s `keyboard_sizes`.
- **`hidden { }`** marks a preference a levels row sets (an input method's page or the shared one) and that
  has no row of its own. The settings that had no UI at all are constants since 0.6.3 (063-slim RU1).
- **Searchable**. `SettingsIndex` builds the search from
  `SettingsPages`, one line for each `SettingsRoute` in the home page's order saying how it is read: `Managed`
  (its category's `build`, walked, never shown), `Listed` (the input methods' pages, read from
  `InputMethodSettings`), `Hand` (a page drawn by hand: its companion is a `SearchablePage`, whose
  `searchEntries` names its rows by `pref:<key>`, its controls by `view:<page>/<name>`, the View's tag, and an
  action with no View, ↶ or an item of ⋮, by `where`, said under the result), `Index`, or `Elsewhere` /
  `NotSearched` with the reason. A page drawn by hand whose rows are preferences gives each a key
  (`addPreference(..., key = …)`); one with controls is a `SearchAnchors` and calls `SearchHighlight.ready`
  once what it shows is there (its cards made, its table read): `reveal` does what a tap would to bring the
  control into sight (picks the keyboard, closes a group's grid, scrolls a list) and gives it to be scrolled to
  and flashed 250 ms later (the page fades in over 150 ms), its own ripple pressed (through the parent whose
  state it shows: 外观's card) or, with none or disabled, a 12% veil of `colorControlHighlight`; logged at INFO,
  `search: flashed <id>`, which the device UAT shoots on. An id is waited for 5 s, or up to 30 s by a page that
  is `ReadyLater`, whose rows or controls come after a read (every `SearchAnchors`, the rare page reading the
  engine's table; 词库与短语, 实体键盘 and the engine's option pages, `HostPreferenceFragment`): it says
  `SearchHighlight.ready` once it has them, which points only the page on top (its back stack entry's id, the
  fragment's tag); `SettingsPagesTest` waits for that too. Every entry has an
  id, the same in every language: `page:<route class>` (an input method's page `/uniqueName`;
  a route opened by a uri or the user's data is its parent page's), `pref:<key>`,
  `value:<key>=<value>` for a list's choice, `cmd:<KeyCommand.key>` (the five strokes one,
  `cmd:stroke`), `view:<page>/<name>`; an input method's page adds `@<uniqueName>` to its settings' and choices'. Results
  are kept once by id. A choice is in the index if its label is worth one (`RustSettingsSearch.isWorthAValue`: not one Han character, two Latin letters or a number) and found only
  when a word of the query is in its own name; it opens its setting's row. A command opens 按键字符和快捷键
  and says how to set it in a Snackbar. Pages carry the home page's line under them as their summary;
  界面语言 pops back to the home page already under the search. Other names a user may type are
  `SearchKeywords` (id → `R.array.kw_*`, in `res/values*/search_keywords.xml`, three languages); a
  parent's or group's name is no other name. Ranking (`youmo-settings`' search through engine-binding's
  `RustSettingsSearch`, held to ime-core's `SettingsSearch` by the parity files; NFKC and
  `lowercase(Locale.ROOT)` on both sides): the title is the query; it starts with it, or another name
  is it; the title has every word; other names have every word; the rest (summary, path); among equals
  the shorter title, then the index's order, entries of one title and tier kept together where the first of them
  stands, a page first among them (搜「语音」: 语音输入 the page ahead of the 语音输入 value and command, 语音写法 not moved); a `demoted` entry a tier lower. `SearchHighlight` keeps
  the id whole in its three slots; a preference page reads `pref:` ids, leaves `view:` ones to the page drawn
  by hand around it (外观's tabs: a built-in theme's card is on the first), and lets any other go. Where the
  engine's library does not load the page finds nothing and says so in one line (`search_settings_engine_failed`).
  `SettingsIndexTest` holds each id unique, every `SearchKeywords` id indexed in the three languages and
  the arrays in all three files, and 笔画筛选's results in order in each language. `SettingsPagesTest`
  keeps the rest in step: every route registered; every titled preference of a `Managed` page and each of
  its list's choices worth one indexed; each `Hand` page opened with no data of the user's, every button and
  switch with words on it, tagged control, item of its menu and row a tap does something on said by the page
  (or by another page's title, or in its `notSearched`), and everything it says there, a row by its key, a
  control revealed and shown (按键字符和快捷键 in its 多选 state too); every bold name of a table's first column
  in docs/settings.md and docs/words.md found by that name. Its bound: what shows only with the user's data or
  in a dialog is not seen, and a key cap or a card has no words of a TextView's.
  The index is built on `Dispatchers.Default` (`SettingsIndexModel`, the page's ViewModel: kept over a rotation,
  built again in another language, cancelled with the page; checked between pages): 84 ms the first time on
  the 6T. It may because it reads only what is safe from any thread and writes nothing: resources, and
  SharedPreferences (Levels, Choice, StringList and `enableUiOn` read what is stored; Choice the window's
  size too); the preferences it makes are never attached (`onAttached` registers `ManagedPreferenceUi`'s
  listeners) and store through a `DiscardingDataStore`, and Levels and Choice, stored nowhere of their own, write
  nothing as they open (`OpeningWritesNothingTest`: what they read may change before they would write it back).
  No View is made; a PreferenceGroup's main-looper Handler is, safe from any thread. What is typed before the
  index lands is searched when it does.
- **Listeners see a snapshot.** `ManagedPreference.fireChange` and
  `ManagedPreferenceProvider.fireChange` walk a copy of their listeners: a listener may make views
  anew that unregister and register others in the same set (a theme change makes the input view
  anew, and `InputView` listens to `splitDock`), which threw ConcurrentModificationException.
- **Direct boot.** Preferences the keyboard needs before the first unlock (in a password prompt)
  are copied to device-protected storage (`AppPrefs.syncToDeviceEncryptedStorage`, all at a start), each again as it changes:
  the keyboard changes some itself (九键英文, the toolbar's buttons), and the settings page alone copied its own. A new
  keyboard-facing category belongs in `readLocked`.
- **生僻字屏蔽** (`RareCharsFragment`, 词库与短语's row after 常用词)
  is neither store: its file `pinyin/rarechars.txt` (`RareCharsManager`, engine-binding's `RareChoice` over the core's `rare_choice.rs`) is read
  by the engine at `reloadEngine`. The page copies the grid off the engine in one `HostApi.rareGrid`,
  drops what `Paint.hasGlyph` cannot draw and sorts it off the main thread (`RareCharsViewModel`,
  kept over a turn), and lays the search's groups out off it too: the core's `rare_grid.rs` holds the cells, sorts and searches
  them (engine-binding's `RareCells`), the page draws. It keeps its edits in engine-binding's `RareEdits` (the core's `rare_edits.rs`; `DragRange` for the drag, `RareLayout`
  for the rows; `RareLayout.ORDER` lists the groups held by default first, 扩展区, so the page turned on shows
  a group with characters held at its top; the file and the grid keep `Level.GRID`'s order), and saves them laid over the file as it then is at `onStop`, then reloads the
  engine; no edit, no save. A later version's file, or one not read, makes the page read-only. The
  user-word lists mark a word with a character held (`CharGate.heldIn`) and offer 「放行」 through
  `RareCharsManager.allow`. JVM tests have no APK assets: `RareCharsManager.useLevels` takes
  `TestCharLevels`. The page opens on the four groups' cards (one `GroupCard` each, samples from ime-core
  `RareSamples` where the window is 600 dp high); a card's body opens its group's grid under a fixed strip,
  Back the cards again; the title bar's ↶ takes back the last step till a save (`onStop`, so a turn too).
- **Cards** (`ui/main/settings/cards/`): the shared look of the card pages.
  `settingsCard` the card; `CheckStrip` the strip under a card, one node read as a checkbox, its box a
  picture (never a target), a tap asking the owner; `CardGrid` the grid, columns from ime-core `CardColumns`
  (`n` columns of at least a width × the font scale), a row as high as its highest. Three kinds: `GroupCard`
  (生僻字屏蔽: a body that opens, a strip that checks the group; a tap on one never does the other's job),
  `ChoiceCard` (按键字符和快捷键's keyboards: a radio button named by the keyboard, the keys changed said in its
  stateDescription and drawn as a badge hung over its corner, `ChoiceCard.OVERHANG_DP` the room kept above a row;
  the 滑动列 card counts the lists changed instead, `editedSaid` = `scroll_lists_card_edited`),
  `FoldCard` in `AccordionLayout` (the key editor: one card open at a time, ime-core `Accordion`; the titles stay
  put with the open one capped while it has `Accordion.MIN_CONTENT_DP` × the font scale, else the whole scrolls,
  all folded at the start; the first bounded measure decides; one view tree that never changes, so a focused
  field keeps its input connection; a card folded over a focused field hides the keyboard and lets the focus go). A card's body and its strip are two nodes read one after the other.

### Dialogs of a page, and what is typed on it

- **A dialog goes with its page.** A page's dialogs are shown through `PageDialogs.own` and dismissed in `onDestroyView`: a plain
  `AlertDialog` outlives the fragment, stays over the next page, and crashes or saves nothing once answered.
- **Typing is asked about before another page takes its place.** The keyboard's ⋯, a file opened from another app and the
  dictionary's own import go through `MainActivity.leavePage`, which asks 放弃这次的修改？ while the page shown `HoldsTyped.typed`: a
  field of an owned dialog changed since it was shown, or the page's own answer (quick input's, custom phrases' and the suffixes'
  editors). Anything new that navigates from outside the page goes through it too. Tests: `PageLeftWithTypingTest`.
- **A page made again** (a rotation) shows the dialog again with its typing: `PageDialogs.save` in `onSaveInstanceState`, `askAgain` once
  the page's list is read (custom phrases, the suffixes, common words, 语音写法, the user words, the nine keys' letters). What is searched for and the
  lists' filters are kept too.
- **A list kept in the engine's own file** (custom phrases, common words) reads, saves, imports and exports by `KeptList`: one at a
  time, what was read taken as the base of the save, a save that failed made again at the next leave, nothing written over a
  file that did not read. A new such page goes by it.
- **A row told to a screen reader**: a list's buttons name their row (`a11y_edit_x`, `a11y_settings_of_x`), and moving, a drag by hand,
  is also two actions on the row (上移, 下移). A move ends the undo offered before it, whose places it changes.
- **A password on iPhone**: a hidden one, and a web page's shown by its eye, is the system's keyboard's. A native app's shown one is ours
  and known by its `textContentType` alone (`FieldTraits.password`), or, of a field that turned secret under the keys, by `seenSecret`
  (nothing learned in the rest of the page, as iOS does not tell its fields apart; the number row, `inPassword`, only while the field's
  kind is the same). One whose app sets no content type is any field to us. The rules are Android's hidden password's, since here it is the
  only one there is: `IdleBar` through ffi-ios `BarFold` (`offers_number_row`, `ask_number_row`), `bar_slots(digits)`. The row is a second
  `SceneView` on `Toolbar` (board `SceneView.numberRow`, layout `number-row.xml`, the theme's where it brings one), made as it is asked for and dropped as it goes; its
  digits go as the number board's (`SceneView.digit`), so the nine keys do not take them for codes; a theme's
  other keys there act as the keyboard's (`SceneView.acts`). `SceneTouches.putAway` is
  Android's `checkGesture`. 快速输入 and Unicode open there; the use of a phrase is not kept (typist, by `learning`). Tests:
  `panels_door/tests.rs`, `BarUatHarnessTests`, `QuickInputHarnessTests`, uat PR-05, QU-13.
- **iPhone's 分享** (`KeyboardViewController.share`): `UIActivityViewController` presented by the keyboard's controller, which iOS draws
  in the keyboard's frame. Nothing of the keyboard's is under a finger meanwhile; another field, or the text around the cursor changed, dismisses it (`endShare`). The sheet's own 拷贝 puts plain text, so a marked clip's is put
  again with its mark as the sheet tells that it copied. The app's page uses the same sheet
  (`MarkedCopy.sheet`). Android's chooser tells nothing: `ClipboardManager.sharedSensitive`, for the next copy alone. Test: uat TB-486.
- **iPhone's clipboard** (`ClipOffer`, `ClipTake`, `SystemPasteboard`, `PasteMarks`): iOS tells the user of each read of the pasteboard,
  so it is read only as the panel opens and at a tap (粘贴, the bar's offer). The offer asks what the system answers unsaid, off the main
  thread: `changeCount`, `types`, `detectPatterns` (which match; never `detectValues`, a read). It looks as a field starts; another app's copy
  sends the keyboard no `changedNotification`, so `changeCount` is asked again as the bar comes to rest and as the field tells of anything. It says the kind, not the text, and lasts
  the board crate's 30 s from when the keyboard first saw the change (`PasteMarks.offered`, kept across fields and processes: when a copy was
  made is not told). What a read or a use has marked is not offered again; a password's field, one not learned from, the settings off and no
  full access offer nothing. The tap types that very change or none (`tapped(only:)`). A copy with a concealing type is kept `sensitive`; a transient or auto-generated one is typed by a tap and never kept. Dots
  by `clipboard_mask_sensitive`, no search, no kind, no favourite in a backup, as Android's, by `youmo_kept::clips` for iOS and HarmonyOS both.
  A link is kept cleaned (`youmo_kept::trackers`, with data-and-build.md's own table); 粘贴 types it as copied, a clip or the offer cleaned.
  Change together: Android's `ClipboardManager`, `clips.rs`, `panel.rs`, PRIVACY.md. Held by `ClipTakeTests`, `ClipOfferTests`, `ClipOfferHarnessTests`.
- **iPhone's tap feel** (`TapFeel`): one passive recognizer on the keyboard's root view sounds and buzzes as a finger comes down on a button or
  a cell, as `CustomGestureView` does, so no panel does it itself; the scene's keys, no controls, feel by `SceneTouches` alone. Menus, dialogs
  and shades are silent, as on Android; long presses that open something buzz at their own place (`buzz(longPress:)`). Nothing without full
  access. Held by `TapFeelTests` and `ClipOfferHarnessTests`.
- **The clipboard entry's editor** (`ClipboardEditActivity`) closes only once `ClipboardManager.updateText` says `Saved`; with
  something typed it stays when left (back in the recent apps, a password's excepted) and asks before 取消, back, a tap beside it or
  another entry. Back goes by `onBackPressedDispatcher`: targeting 36, Android 16 never calls an activity's `onBackPressed`. Each entry
  shown takes the window out of the recent apps again, and a password's is `FLAG_SECURE`; one gone meanwhile stays a password.
- **A file export** is made whole in the cache first and then copied (`exportTo`), so one that fails does not empty the file it was
  to replace.

### Adding a setting, the usual way

1. Decide the default first; the setting exists only if a user will want both values.
2. App-side behaviour: add it to the right `AppPrefs` category (title and summary in strings);
   pass its value to the Rust that decides (`lib/engine-rs/board`), never read `AppPrefs` from ime-core.
   First comes its row in the shared schema (`lib/engine-rs/settings`): key, default, range, when it shows, its platforms. HarmonyOS
   reads it by `common/Settings.ets` and shows it on its page under `pages/`; iPhone reads it by `ios/Keyboard/KeySettings.swift` (or
   `ios/Shared/KeyboardSettings.swift`) and shows it in `ios/App/Settings/`. One a platform lacks is a line of
   `lib/engine-rs/platforms/platforms.tsv`, or `cargo test -p youmo-platforms` fails.
   `SETTINGS_RECORD=1 cargo test -p youmo-settings` writes the schema's export anew. A backup carries the row by itself.
3. Engine behaviour: add an option to `EngineOptions`, a field of `EngineSettings` it fills in `toSettings`, show it
   with an `Item` in `InputMethodSettings`; `nearest` maps old or odd stored values to a shown one. In Rust: the host's
   `engine_options.rs`, the core's `runtime/settings.rs` and `runtime/factory.rs`, `ffi/src/convert.rs` with the binding's `RustConvert.kt`,
   its row in `settings/src/engine.rs`; then HarmonyOS's `common/InputMethods.ets` and iPhone's `InputMethodsView.swift`.
   The INI goldens take it by hand ([host.md](host.md)).
4. Strings: `values/strings.xml` (English) and `values-zh-rCN`, `values-zh-rTW`, all three;
   there are no others. Write the summary as what the user gets, not how it works.
5. Test the decision beside it. A new page is a line in `SettingsPages`; a row or control on a page drawn by
   hand is named in that page's `searchEntries` (`SettingsPagesTest` fails until it is). Words a user may
   search it by that are not in its title go in `SearchKeywords` (and the three `search_keywords.xml`).
   HarmonyOS and the iPhone search `lib/engine-rs/settings`' own index: a row in `search/rows.rs` and its place in
   `search/pages.rs`, in Android's words (`search/words.tsv`, written by a test from Android's strings).
   HarmonyOS's page of it is `common/SearchPlaces.ets`'s.
6. Describe it in `docs/settings.md`, then write the bot's list anew: `./gradlew :app:testDebugUnitTest --tests
   '*BotKbSettingsExportTest' -PupdateBotKb` (without it that test fails), and check `python3 docs/kb/tools/build_kb.py --check`.
   The columns, and what there is written by hand: [docs/kb/README.md](../docs/kb/README.md).

**开发者 on HarmonyOS** (`pages/Developer`, `pages/Logs`, from 关于; ffi-ohos `journal.rs`). An app cannot read hilog back, so
the app and the keyboard each keep a log of their own in the data group, two halves of 128 KiB, and 实时日志 shows both by
time. It is made to be sent to us, so a line is a fixed event name or an error's class and numbers: never a message that
could quote text, a word, a clip, or which app a field is in. The hilog lines go through the same door, stripped alike. What
an app says of a field is written, for 编辑器信息检查器, only while that is on, never a password field's, and deleted when it is turned off (again at the app's start and at 开发者, as the keyboard may write meanwhile)
(`FieldInfo.ets`). Panics are counted by a hook in either process into one file. A new log line: `journalNote` with numbers.
Tested by `journal.rs` and `FieldInfo.test.ets`.

**And on iPhone** (`DeveloperView`, `LogsView`, from 关于): the same journal, `youmo_kept::journal`, by ffi-ios `journal_door`,
in the App Group, so the keyboard keeps its half only with 完全访问. `Journal.note` and `.error` take a `StaticString` and
numbers, an error its code: text cannot be given them; `.detail` (each field's start) is kept with 详细记录日志 alone. Its directory
is out of iCloud's and a computer's backups. 编辑器信息检查器 is an ⓘ in ⋯ (`FieldInfoPanel`, `FieldTraits.lines`),
shown over the field itself, so nothing of it is written. 关于's data, commit and time are Info.plist keys that
`ios/tools/version.sh` fills in; `data_age::stale` with them is the home page's 这一版已超过半年. Tests: `JournalTests`, `AboutTests`,
`FieldTests`, `BoardsHarnessTests.testTheFieldInspector`.

**The iPhone app's import questions** (`ThemeImportSheet`, `LayoutImportSheet`) are sheets with the picture as the keyboard will
draw it: the theme's from what `ThemePrep.run` made ready, before it is stored. Only their buttons close them. The app turns on
its side; a page with a preview pinned over its rows has it beside them then.

## Persistence and backups

A restore goes through youmo-backup's journal (`PhoneBackup`), done whole or not at all, and is undone for 7 days: an old
zip and Android's own `.youmobackup` by the old rules as steps (`RestorePlan` in ime-core), another platform's item by item,
its settings and input methods by `PhoneSettings`. `RestoreAtStart` finishes a committed one before the settings are read;
`Restores` undoes, gives up, and drops the undo when the clipboard or the learning is cleared.

Android's start copies the 26 keys' settings to 乱序17's own keys and the nine keys' to 笔画's, once (youmo-board's `renamed_keys`), where
`key_lists` and `key_swipes` have no `#copied` mark; a phone from before those keys were named needs it. HarmonyOS and iPhone
never had that phone, copy nothing at start, and 0.8.0 wrote no mark there. So youmo-backup's `data::settle_keys` goes by the
platform the backup is from: another platform's is marked, uncopied, as it is restored and, for an Android of 0.8.0, as it is
written (a text with no room left for the mark under `LONG_TEXT_MAX` is marked on Android alone, whose store has no
limit); Android's without a mark is copied where it is restored on another platform, and left to Android's start on Android.
A new pair of names in `KeyCopy` (youmo-board) needs nothing more there. Tests: `export/tests.rs`, `PortableRestoreTest`
with a backup an iPhone simulator made.

The input methods in use are merged by youmo-backup's `merged_input_methods` on every platform: the backup's in their order,
then the phone's others in theirs, those the platform lacks dropped. None that the user put there is taken away, though the
backup's writer had it off. A phone's list exactly as installed (`im::INSTALLED`; HarmonyOS's and iPhone's own are held to it
by `platforms.rs`) nobody chose, and it gives way to one of the backup's that types Chinese; with nothing but English left of
that (0.4's 九键拼音 is gone) the two are merged. The keyboard stays on the one it is on; started anew it is on the first, the
backup's. `offered` in `input-methods.json` decides nothing now, but 0.8.0 reads no file without it. An undo puts the stored
list back as it was. An Android backup on Android has the list in fcitx's `profile`: `UserDataManager.mergedProfile` asks the
same rule for the current group's and keeps the rest of the backup's; one with no profile, or none that reads, leaves the
phone's, as `Profile.load` would make up a list of English alone. 0.6.0's handwriting is let through there, for the start to
change to pinyin. Tests: `data.rs`, `PortableRestoreTest`, iPhone's `BackupTests`.

`PortableBackup.export` (备份全部) writes a `.youmobackup` alone, in `cache/export/` first (what a kill leaves there goes at
the next start), then to the picked file. `PortableBackup.picked` lists every file 0.7.1's zip had but the clipboard, by its
name there; youmo-backup puts those that are items of their own in the part every platform reads and the rest under
`android/`, each once. A theme made in the App goes as its own files and as a pack (`ThemeFilesManager.packInto`) for the
other platforms. Of the clipboard only the favourites not marked sensitive go, to Android too (user 2026-12-07), and a
restore merges them, 最近 left as the phone has it, and an undo leaves them in (on HarmonyOS and the iPhone those still waiting wait on beside it, `Clips::keep_restored`). The preview's 详情 calls a setting as its page
does (`setting_titles`, the search's table), and only counts those with no row there, on all three platforms. After a restore
or an undo HarmonyOS's app asks the keyboard for the lists of words (`WORDS_ASKED`), which only the keyboard makes, where it ever made them. What a restore will lack (a file past its limit, a name) is told once it is
written (`RestoreTexts.lacks`). A write that fails deletes the picked file only where the save page made it, listed as 0 bytes
and read as empty before the open; any other stays, and once opened is told as maybe damaged (`PickedSave`), in a dialog, or first in a toast
where the page is away. `LegacyBackupGoldenTest` holds it to 0.7.1's: every file, and the same phone after a
restore. A debug build with `files/debug-one-volume` gives youmo-backup the external storage as the first volume's, for a
device's check that a restore across mounts is refused.

A 0.7.1 zip, which a restore still takes, has `shared_prefs`, the clipboard database (less what an app marked
sensitive; a restore replaces 最近 and merges 收藏: the phone's favourites, the sensitive ones too, are
kept in `databases/favorites-to-merge.json` before anything is replaced (written whole through a `.tmp`; not written, the import fails, and so does a library that will not open for a passing reason (I/O, locked, disk full, permission): nothing replaced, try again later; a corrupt one, or no database at all, holds nothing to keep and the restore goes on), never exported nor taken by a device transfer, and merged back at the next open, `mergeKeptFavorites`), the host's config, fcitx's data and the themes (`files/host-config`, `files/host-data`,
`files/host-theme`, under `external/config`, `external/data`, `external/theme`, by which names `picked` still has them; settled first by `HostConfigDir.inUse`,
so an export takes, and a restore writes into, what is read: an older build's moved in before a restore
can pass it over; an old copy not yet deleted (named by the home's `ConfigHome.MOVED`, deleted at a later start) is not taken), the rest of the external
files dir; in the data, custom phrases and imported dictionaries as their `.txt.gz` sources (the compiled `merged.ymd`/`.ymc`, any `.txt.gz.tmp`/`.txt.gz.convert.tmp` and the markers `.merged.failed`, `.merged.unreadable`, `.merged.unwritten`, `.merged.left`, `.merged.upgrading`, `.reading`, and an unfinished compile's `merged.ymd.tmp` and `.merged.ymd.build/` are left out (`MergedDictionary.isCompiled`) and made again after a restore). A restore overlays the dictionaries directory, the data copied under the sources lock (a conversion on the compile thread commits after the copy, never a text half written): an older backup's `.txt` is converted again over a same-name `.gz`; both `.gz` states of one name keep the newer (equal mtimes: the one turned on)
and the engine's `files/engine/` (learned words, word lists).
Restoring stops the host, closes the clipboard database, replaces the files, then restarts the
process (`AppUtil.restart`); a failed restore reopens what it stopped (`restartAfterFailedImport`).
`ReplaceFile` replaces a directory in one rename so a kill leaves the old or the new, never half.
New user data must be added to the export, and must survive a restore made by an older version
(missing files mean defaults).
The learning is merged, not replaced (U-100, `RestorePlan.stash`): the phone's
`learn.log`, its word lists (`words.added`, `words.blocked`, and English's blocked words
`words.en.blocked`, `EnglishBlocks.FILE`, a word a line, no reading), its old `*.user` logs and its backups stay; what the backup has of
learning (the backup's copy, or its record (an older build's logs beside it are not read), with its
lists, `words.en.blocked` with them: `RestoreStash.read` reads it into the blocked words, no reading to
them, as a backup's bytes carry them) is moved into a directory of its own under `RestoreStash.DIR`, and the engine merges it as it
next starts (beside any stash not merged yet); one that does not read is set aside in `RestoreStash.UNREADABLE`
and told as `RestoreStash.Unreadable` (Rust's `ErrorKind.RESTORE_UNREADABLE`), which `EngineBridge.userDataFailed` says once above the keyboard. An emoji blocked in its word's reading (👍🏻 hao) is a
line of `words.blocked` like any, its syllables not one per code point (`WordLists.blocked_entry`). Every `learn.log.unreadable[.N]` (`RecordStore.isAside`: a later build's log, or a garbled one, kept
aside) is the phone's own: importing a backup does not overwrite it, an export with the learning leaves it out, and 全部清空 and clearing a time span both delete it.

`learn.log.kept` (`learn/kept.rs`) has the words deleted and the tables' firsts-moved mark again, as 0.7.3's 清空学到的 takes their rows out of the record: written into the record again as it is opened (a word the user's again, imported again or remembered by a table is not), so that a rewrite keeps them, and written itself with each deletion, import and rewrite, gone with 全部清空 here (0.7.3's leaves it). `learn.log.staged`, words 0.8.0 had waiting to be learned, is read by nothing: each start and every clear deletes it with its `.new`.

A clear deletes what it takes of the two, with the `.new` a write killed halfway leaves, before it rewrites the record (`LearnLog::clear_beside`), so that a kill leaves no word to come back; one not deleted fails the clear, nothing cleared. 全部清空 takes the stashes not merged yet and the one set aside unread (`RestoreStash.UNREADABLE`) too (`restore_stash::drop_pending`); one not deleted fails it. Every clear deletes the `.new` a write killed halfway left among the backups (`Backups::invalidate`), and one of all that is learned this install's automatic ones that do not read; one not deleted is told. A clear of the word lists deletes theirs (`words.added.new` and the like).

The word lists (added, blocked, English's) are files of their own, cleared after the record: `learn.clearing` stands from before the first deletion to the end, done or failed, and an engine that starts with it there does the whole clear again (`Engines::finish_clear`), so a kill between leaves no hand-added word. It, `learn.order-notice`, `learn.log.kept` and `learn.log.staged` are this phone's alone: in no backup, and put in place by none (`LearningFiles.isThisPhones`). An export with the learning as a backup leaves out the files it is made of and the old
logs (`*.user`, `*.user.told`) and `learn.table-logs-read`, the phone's own as the record is; with
that mark (the old logs read into the record) an export without the learning leaves the old logs out
too, and the mark goes with the record into the stash. A zip of this app from before 0.3.1 (its metadata's `versionCode`),
or with old logs but neither the record nor a backup, is refused before anything is copied
(`exception_user_data_too_old`); one from before the renaming is not, having none of the engine's
learning.
The users' text files in `UserDataManager.FOLLOWED` (custom phrases, `commonwords.txt`,
`rarechars.txt`, `voice/writing.txt`, the quick phrases) follow the backup: one the backup lacks is deleted from the
phone, so a backup from before 0.6.1 (or made before 生僻字屏蔽 was ever turned on) leaves it off. A punctuation
table is still backed up but none is restored: after the copy `PunctuationMaps.dropEdited` deletes it (this app's
backups and upstream's alike), since 0.6.1 has no page to edit it and uses the built-in table.
The imported 辅助码 table (`files/engine/auxcode.txt`) is a `.youmobackup` item of its own on every platform (`auxcode`,
`engine/auxcode.txt`), so `picked` leaves it (and an import's `.part`) out of `android/engine/`, and Android's own restore takes it by the old rules as an engine file (`oldPath`): a backup with it replaces
the phone's, one without it leaves the phone's (unlike the files above, no writer's `owns` clears it; `owns` names what the writer keeps, and leaves out a kind it had but could not take, too big: a restore clears the phone's of what it names and lacks), and the undo puts back
what was there or takes the restored one away.
双拼's schemes are items too (`shuangpin`, `engine/shuangpin/<id>.youmosp` and `engine/shuangpin/known.tsv`), left out of
`android/engine/` alike. A restore merges: a scheme with the phone's id takes its place, the others stay, `known.tsv`'s rows
join, a name another has here is numbered, more than 20 or one that does not read is skipped and said. The one the backup
types with is taken first; skipped all the same, its `ShuangpinProfile` is not restored (Android's own restore, which takes
`androidengine.conf` whole, keeps the phone's in it). 0.8.0 does not know the kind: it skips the files, drops
the `ShuangpinProfile` it does not offer, and takes the learning.
Quick input's switches and order are an item of their own (`quickphrase-state`, `quickphrase/state.json`: `off`, the
built-in tables turned off, and `used`, `mine.used` as it is), as 0.7.3 drops the whole phrases item for a file of another
name in it; it skips this one and says so. Only another platform's restore reads it: Android's own has the files under
`android/`. A backup without it leaves the phone's switches. A dictionary turned off is a dictionary item by its own name
(`<name>.disable`), which 0.7.3 skips and says so.

The word pages of all three list through the core's `lexicon_view::WordPlaces`: search, sort and the long-unused filter are its.
Android asks it by engine-binding's `WordPlaces`, off the main thread; iPhone and HarmonyOS (`WordListView`, `pages/WordList.ets`)
through `typist::word_rows::WordRows`, which says each row too. A removal
(`Typist::remove_words`) gives a text that undoes it (`runtime/removal.rs`): the log records it wrote, the words' rows as they
were, and the places of what it took off the word lists. `undo_removal` rewrites the log without those records wherever they
lie, so what was learned since stays; once the hourly fold has taken them in, the rows are put back beside the deletion; after
a clear it says it cannot. A 撤销 the disk refuses stays offered, with why. An edit puts the new word in first and takes the old
off once that is kept (`Engines::edit_word`). The iPhone app does all this on the shared store. On
HarmonyOS the store is the keyboard's: the page queues `remove`, `edit` and `undo` (`common/Words.ets`), shows them as if done,
and the keyboard does them at its next field, keeping the last removal's text in the lists it writes, for a 撤销 tapped within the hour whenever it comes to it; a removal and its undo
both still queued cancel out. 英文词库 goes the same way (`forget_english`, `Engines::forget_english_kept`), but English leaves
no mark of a word forgotten: after a fold the rows go back for the words the snapshot has not (`remember_english`), and a clear since is
known by `clearedAt` alone. The English words' page on iPhone is the same `WordListView` over another `WordSource`:
`WordRows::english` says the rows, and the undo is this one.

The other lists on HarmonyOS (自定义短语, 常用词, 语音写法) are files the app alone writes, each saved whole. `common/ListUndo.ets` offers a
deletion or an import back: `turnedBack` reads the file anew and turns back only what that change did, so an edit made since stays.
The pages share their rows, 全选 and 撤销 in `common/ListParts.ets`; tests: `ListUndo.test.ets`.

**HarmonyOS: what a page asks of the keyboard.** The learning is in the keyboard's own sandbox, which the app cannot open, so a
page writes a request into the app's settings file and the keyboard does it at its next field and writes back what it came to
(`common/Settle.ets`; each side writes its own file alone). Android and iPhone do the same things on the spot, so what the
user is told and what is kept must come out as there. At a field's start, in this order, each step waiting for the one before:
an export, a clear, 学习备份's requests, the words' (`Words.ets`), the imports.
The words' lists asked for with no change to make first are written after the keyboard shows (`listLater`): 20,000 words take some
frames. They wait again while a word is being typed, and are left for the next field when an export or a clear waits. After a clear, a
restore or an import they are written at once, those there being of before it, but where a key was typed as an import ended. A page
looks again every second while shown and not answered (`AnswerWatch`).

- 学习备份 (`common/KeptBackups.ets`, `pages/KeptBackups.ets`). A request is *waiting* (its id past the keyboard's `done`), then
  *done* (its result beside `done`), then *said* (its line shown on the page), then gone. The page takes the done ones off its
  queue only as it opens or asks again, and keeps their lines for as long as it is open: the user has to leave it to type, so
  a result would else be dropped before anyone saw it. A restore takes the place of the copy 退回恢复前 goes back to, so while
  a restore or a revert waits 退回恢复前 is grey: it would undo the restore still waiting, not the one its question names, and
  the older copy would be lost. `done` is also in `requests-done.json`, beside the learning: the keyboard's settings may be lost
  or put back to an older copy, and a restore done again would take that copy's place, a revert undo a later restore.
- Imports (`common/WordFiles.ets`, `pages/WordFiles.ets`). `words_import_asked` holds those asked, in order; each file waits in the
  data directory as `import-<id>` until its own request is done. The keyboard does one after another: marked begun on the disk,
  imported, its result written, its file removed, and only then the next. One that ended the keyboard is not begun again, and
  those after it go on. After one the disk took only part of, the next waits for an engine opened anew. A new request keeps those
  waiting and drops those done, and the results stay until then, a line each. 0.8.0 wrote a single request, not a list, and is read too.
  An import takes the engine's sessions and what is typed in them, and its marks reach the disk while the keys go on: it begins only
  with nothing typed, one typed into as its mark is written is let go and tried again (`importLater`, each `LIST_MS`), its mark
  taken back in the settings of a field begun meanwhile too (read as begun, it would be given up), and what is
  typed is dropped the moment it is imported (`Imports.run`'s `changed`), so a key after that is the next word's.
- 清空学到的 with imports waiting drops those it would undo, each named in its question: a plain one the backups (it leaves imported
  words, so word lists go on waiting), 全部清空 all of them. One begun is let go if it is dropped before its mark is on the disk. One
  being imported ends first, the clear coming at the next field: of a backup a plain clear then leaves the imported words, the pinned
  and the blocked, as its question says of one that has begun. Those asked for after the clear wait for it.
  The queue is read anew before each import, so none dropped comes in between.

Tests: `KeptBackups.test.ets`, `WordFiles.test.ets`, `Settle.test.ets` (both processes on one pair of disks).

No key pressed is lost to an engine closed or opened under it. A restore or a backup has the keyboard let go of the learning
(`StoreCalls.ets`), which it does only with nothing typed and no finger down (`Typing.idle`); so do a closed engine's learning
being free again (`PackSession.keepSoon`) and the sweep of a pack. A pack replaced, a dictionary and a clear are taken up at a
field's start, before its keys, and a key where there is no engine opens one before it is typed. Such an opening holds the main
thread, so a new field's first `selectionChange` may come after its first keys: the first reads the cursor (`Editing::place`), and
what the field then tells to have selected, that cursor an end of it, is no move that ends the code (`begun_at`). An app that
selects as its field is focused has the cursor told first and the selection 18 to 55 ms after (measured), so for
`BEGINS_WITHIN_MS` from the first told that is no move either, but with the code in the field. With 编码行「输入框里」 a code begun
before anything is told is on the strip (`blind`), as over a selection known: in the field it would take what is selected. Tests:
`TypingHarness/keysTypedAsTheEngineIsLetGoAreKeptInOrder`, `TypingHarness/keysTypedBeforeTheFieldTellsItsCursorAreKept`,
`TypingHarness/theFirstKeyBeforeAFieldTellsItsSelectionIsKeptWithTheCodeInTheField`, `editing.rs`'s
`what_a_new_field_has_selected_told_after_a_code_was_begun_is_no_move`, `what_an_app_selects_as_its_field_is_focused_is_no_move`,
`field_code.rs`'s `a_code_begun_before_the_field_tells_what_it_has_selected_is_on_the_strip`.

A new HarmonyOS keyboard process knows its data directory, and with it the pack, before its keys can be pressed: `YoumoIme.onCreate`
asks for it (`Typing.setStore`) before it makes the panel, whose page comes only after `createPanel` and `setUiContent`. Nothing
enforces it: on the emulator, in ten starts, four with the machine loaded, it was known 76 ms or more before the keys were drawn. So no
key waits for it.

A text file the user picks is read by `text::picked` of the engine's core, whatever imports it: UTF-8, UTF-16 (by its byte order mark, or
without one where its first 4 KB plainly are: ASCII letters and line ends every other byte a zero, no control characters), else GB18030.
Big5 cannot be told from GBK and is not guessed at. A NUL shows it is no text. Two readings: `picked_text` for lists read line by line
(phrases, common words, spoken forms), where a broken byte costs its character (quick phrases in UTF-8 lose that line); `whole_text` for what is taken whole or not at all (an
auxiliary code table, a 双拼 scheme, a layout), which refuses a broken byte, and UTF-8 with a few of them, which GB18030 would read as
other characters. UTF-8 is told from GBK by its characters of three bytes, two or more to each broken byte. In both readings a lead
byte 0x80 is €, as Windows' code page 936 has it; dictionaries, whose charset is read in a stream, do not take it. Left as they are: a
very short UTF-16 file without its mark, or one with next to no ASCII, is refused as no text or read as GB18030, since a looser test would
take a UTF-8 file with a stray NUL for UTF-16; and a NUL refuses any of these files, where a table once lost only its line. What is
stored is UTF-8; a layout's XML declaration naming another encoding is changed to say so (`layout_page::picked`).

An import on iPhone runs in the app, never in the keyboard, whose memory is small. `typist::import_work::ImportWork` is what the
page and the import share: the step and percent it draws (`ImportProgress`, Android's lines) and 取消, taken till the import
`settle`s, just before the one write or rename that makes it so. A base import is that far only once compiled
(`Dictionaries::import_made`): cancelled or failed, the dictionary goes and the compiled file is the one before. An import into the
user's words is one append, so it can be cancelled only while its file is read and until that. Leaving the page cancels only while the file
is read: one confirmed goes on, into the user's words or the base (`ImportRun.confirmed`), and what goes wrong then is told over whatever is
shown. A batch's undo that would pass the 100,000 imported words is refused (`TakenBack::Full`), and an import confirmed takes the offer away.
撤掉这批 on iPhone (`Typist::remove_import`) purges the batch from the record at once, so its undo carries the batch's own log
records (`Removal::imports`) and `import_again` appends them, those the batch has already left out; a batch whose number
another import has taken gets a new one. 自定义短语 and 常用词 are picked from through the same `PickBar` as the word pages; their
undo writes the file as it was, refused where anything wrote it since (`TextPage.takeBack`), offered still where the write failed, and no
longer offered after another edit.
The 基础词库 page makes what is owed as it opens and, where nothing is by the files' names, sizes and times, looks at them whole
(`Dictionaries::make`, off the main thread), so one damaged in place is made again; HarmonyOS's `BaseShelf.updateOwed` then says
nothing of 正在更新, a start of the app or a restore does only what is owed. A picked file is read where it is, with seeks:
the iPhone's picker gives one coordinated to be there whole, HarmonyOS's one of its file system, neither a pipe as an Android provider may. `-importBase` and `-holdImport <file>` (Debug) are the UI test's.
Tests: `base_dictionaries_tests.rs`, `RestoresHarness/theBasesPageMakesADamagedFileAgain`, `tests/word_pages.rs`, `import_work.rs`, `WordPagesTests`, and SettingsUITests'
testEnglishWords, testPhrasesPickedDeletedAndTakenBack, testWordFiles, testABaseImportCancelled.

### Where the keyboard was last at

A system stops the keyboard's process often, so where a panel was left is a setting, not a field of the panel: the symbol
panel's lock (`symbol_panel_locked`) and category (`symbol_panel_category`), the clipboard's page (`clipboard_page`), which
of emoji and emoticons the emoji button opens (`last_picker_type`: moved by a key that names its panel, `picker:Emoticon`,
not by the 表情 and 颜文字 commands), and the lone hardware keyboard button's place where no cursor is told
(`keyboard_button_x`, `_y`, fractions of the screen). Each is written as the user changes it, never at a key, and says
nothing of what was typed, so any field may write it. The lock and the button's place are the user's choice and are in a
backup; the others are this install's own (`plain.rs`'s `LOCAL`), 展开候选's filter kind with them.

The clipboard opens on the page kept unless something was copied since it was left (`clipboard_pages::opening`; both counts
begin again with the process): Android and HarmonyOS. iPhone turns to 最近 as it reads a new copy.

HarmonyOS's two processes each write a file of their own: the lock and the button go by `KeyboardPicks` (the app takes them
over as it writes one of those keys, a backup reads them through), the page and the panel are the keyboard's file's alone
(`IME_KEYS`). Tests: `KeyboardPicks.test.ets`, `float_door.rs`, PAN-190, PAN-191.

What is picked in this app's own boxes is not among the recently used (`CapabilityFlags.forField`, HarmonyOS's
`Typing.keepsRecent`), as nothing there is learned.

## Permissions and privacy

The app asks for `VIBRATE` and `RECORD_AUDIO` (the latter at runtime, on first voice use only); Google Play's build also for the five
that Play's asset delivery and its WorkManager merge in (`PLAY_ALLOWED`), none of them the network. The build fails
if the merged manifest asks for anything more, or for less (`PermissionCheckTask` in `build-logic`), so a
dependency cannot add or drop one unnoticed, and `PrivacyPolicyTest` there holds both halves of `PRIVACY.md` to the same lists
(and to HarmonyOS's `module.json5`): if a feature needs a new permission, that is a product
decision for the owner, then the allowlist and `PRIVACY.md` change together. No network
permission, ever: no cloud features, no analytics, no crash upload. No notifications.

`FieldPolicy` (the board crate's `policy.rs`, for all three platforms) decides what may be done with a field: a password or a field that asks not to be
learned from is *sensitive* (its text is never read for context, nothing is learned or counted in
`FieldWritten`, voice never types into a password). A field of this app itself (its settings, the dictionary
editors: told by `CapabilityFlags.forField` on Android) is sensitive too, so what is
typed there is never learned. Any new feature reading the editor or
remembering text goes through it. One exception: in an email's or a URL's field the address bar
(`AddressStrip`) reads at most 256 units either side of the cursor of a sensitive field too, to offer
an address's end there, and keeps nothing of it (not even to compare: `AddressLearning` holds no text
of a field not learned from).

## Strings and languages

The app speaks 简体中文, 繁體中文 and English (`AppLanguage`, chosen in the settings, independent of
the phone's language; below Android 13 appcompat gives it to the activities alone, so `FcitxApplication.getResources` and the service's
have it from the app's own copy, `Locales.picked`, as the settings' row does, and are told of a pick before appcompat, which takes the application's languages for the phone's when the
phone's are picked again; a backup restores the app's copy, not appcompat's own, so each start hands appcompat the app's, `AppLanguage.handStored`) and nothing else: `androidResources.localeFilters` drops libraries'
other translations. The host's own texts (the status area's toggles, tips, the input method name
overlay, the default group's name) are app string resources too (`AppHostStrings`); there is no gettext.
HarmonyOS and iPhone speak 简体中文 alone, their words written in the ArkTS, the Swift and the Rust that says them
(ffi-ohos, ffi-ios, `themes/src/said.rs`), not in resource files: look for a sentence in all three.
