# The app (`app/`)

Android glue, kept thin: read Android state and preferences, pass values to the Rust crates through
`lib/engine-binding`, apply what comes back. If a change adds an `if` that decides behaviour, ask whether it belongs in
`lib/engine-rs/board` with a test ([architecture.md](architecture.md#where-logic-goes)).

Of many a class named below ime-core has only the values and constants: what it decides is the board crate's file of the
same name (`CodeRowHeight`, `FloatingKeyboard`, `KeyboardHeightLevels`: `keyboard_sizes.rs`, `floating.rs`), which the app asks
through engine-binding's `Rust…` of it (`RustCodeRowHeight.showsStrip`, `RustFloating`).

## Packages (`app/src/main/java/org/fcitx/fcitx5/android/`)

| Package | Holds |
|---|---|
| `core/` | The host's Android side: `KotlinHost` (the `HostApi` over the Rust host, engine-binding's `RustHostDoor` behind `HostSeam`; its lifecycle and config files, [host.md](host.md#the-apps-side-kotlinhost)), `HostDispatcher` (the host thread and clock), `AppHostStrings` (the host's texts from app resources), `HostApi` (suspend calls into the host; its `eventFlow`, the host's own `HostEvent`s out of it), `EngineBridge` (the Rust engine, `RustEngines`, with its Android side: assets, user dir, saves), `SubtypeManager` (the system lists the keyboard once, by input_method.xml's one subtype; on Android 14+ the service's start clears the subtype an input method each that 0.7.0 and before added, which the system keeps), `InputMethodNames`, `NativeCpu` (the `CpuNative`), `CpuProbe` and `ThisDevice`; the Android-free DTOs of the same package (`KeySym`, `KeyStates`, `CandidateWord`, `InputMethodEntry`, `FormattedText`) are in ime-core, their `KeyEvent` conversions here (`KeySymEvents.kt`, `KeyStateEvents.kt`) |
| `daemon/` | `HostDaemon`: the one fcitx instance, shared by connections (`HostConnection`) |
| `input/` | The `InputMethodService` (`FcitxInputMethodService`), `InputView`, and what the keyboard shows: `bar/` (the candidate bar / toolbar, `KawaiiBarComponent`), `candidates/` (horizontal bar, expanded grid, floating window for physical keyboards), `keyboard/` (`TextKeyboard`, `T9Keyboard`, `NumberKeyboard`, `KeyDef`/`SceneKeyDef`, `CustomGestureView` and `KeyWakeTimer` (the platform of a key's gesture, `RustKeyGesture`), `CommonKeyActionListener`, `canvas/`: the scene drawing), `picker/` (symbols, emoji), `popup/` (key previews, long-press keyboards), `clipboard/` (the panel's two pages, 最近 and 收藏, and 切词: [The clipboard panel](#the-clipboard-panel)), `editing/` (text editing panel, `InputConnectionEditor`), `status/` (the "more" panel), `preedit/`, `broadcast/`, `wm/` (`InputWindowManager`), `handwriting/`, `floating/` (the floating keyboard), `dialog/`, `editorinfo/` (the `EditorInfo` inspector), `learning/` (a candidate's long-press menu worded by the app from the engine's `LearningResult.Menu`, `CandidateLearningMenu`; its head, `BaseInputView.showCandidateActionMenu`, the engine's `CandidateCard` stepped through by ime-core's `CardNav`: the reading line `CompactLineView`, `WordCardView`, `CharCardView` (`candidates/`), each a view tapped on its own in the list's first row, one column in the floating candidates window; the undo chip, `UndoChip`, the keyboard's one notice: see [Notices](#notices)) |
| `data/` | File-backed managers: `pack/` (the resource packs: `PackStore` the installed shelf and its state, `PackImports` an import from the picker in the app's scope with its progress and results, `AppData` every data file's door, a pack's file or the APK's asset; data-and-build.md#resource-packs), `prefs/` (`AppPrefs`, the managed preference framework), `theme/`, `clipboard/` (Room), `pinyin/` (imported dictionaries, custom phrases: [Imported dictionaries](#imported-dictionaries)), `punctuation/`, `quickphrase/` (`QuickPhraseManager`: the user's quick input, `mine.mb` (entries with notes, and folders) and `mine.used` read, changed and written whole under one lock, the settings page and the keyboard both writing; files of before read converted and written as version 2 at the next change, host.md `QuickPhraseFiles`; backups take `data/quickphrase.d` as a followed directory, an old backup restored read the same way), `layout/` (`CustomLayouts`: the user's own layouts, `files/layouts/<id>.xml`, written through `<uuid>.saving` and a rename under the lock the list clears a kill's `.saving` under (one over a minute old: a save of another process is younger), listed parsed once a file (path, mtime, size; its text not kept, a throw reading one makes it 读不出), names shown without `LayoutCheck.hidden` characters, the `.converted` record of theme packs' layouts turned into custom ones; the rules, ime-core `input/layout/`: `CustomLayoutFiles` names and limits, `LayoutImport` an import's verdict; a card's keys are engine-binding's `LayoutThumbnail`, read off the Rust scene (`RustScenes.build`); 061-custom-layout §4), `UserDataManager` (backup/restore; `layouts/` goes in a backup, a restore lays the backup's over the phone's by id, each held to `CustomLayoutFiles.restorable` (the non-strict check, a family of the list, no app id or key-name prefix) and the phone kept within 100, its own first; `.converted` merged; best effort: a failure is logged, the restore goes on) |
| `ui/` | Settings: `main/` (`MainActivity`, `MainFragment` = the home page, `settings/` pages and `SettingsRoute` (外观 is `theme/ThemeFragment`: the preview over three tabs, 主题, 大小与样式 and 布局, `layout/LayoutListFragment`, whose card tapped shows in the preview till the tab is left), `settings/search/`), `setup/` (the first-run wizard), `common/` |
| `utils/` | Small helpers (`AppUtil`, `KeyboardPages`, `Const`, extensions) |

### The clipboard panel

`input/clipboard/`:
- The panel's two pages, 最近 and 收藏, picked and laid out by the board's `clipboard_pages` (the page it opens on: the remembered one unless `ClipboardManager.copies`, a count in memory, grew since it was left; each entry's menu; the empty favourites' hint; whether a paste goes back to the keys, from the list, the search or 切词 (`ClipboardWindow.returnsAfterPaste`): not while the bar's lock is on, a flag in memory `InputView.finishInput` clears, so hidden keys or another field find it open).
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

## The input view

`FcitxInputMethodService` owns the editing session (`RustEditing`: the board crate's `EditingSession`, `KeptCommits`, `ArrowKeys`, `LastPosted` and `SettleWaiters`; over
`InputConnectionEditor`), decodes `EditorInfo` into `EditorTraits` and `FieldPolicy`, and makes an
`InputView` per configuration. `InputView` is a tree of components (`dependency/`, a small
`UniqueViewComponent` injection) under one `InputWindowManager`, which shows one window at a time
in the keyboard area: `KeyboardWindow` (the layouts), `PickerWindow` (symbols / emoji),
`ClipboardWindow`, `TextEditingWindow`, `StatusAreaWindow`, and `EditorInfoWindow` (debug, `internal.editorInfoInspector`). Voice has no window: its two ways in (the space held, the bar's microphone tapped) put an overlay over the keys as the keyboard view's own child (`InputView.overKeys`: `VoiceHoldOverlay` over all of it, `VoiceTapOverlay` from under the bar to the keys' bottom), so it moves and scales with a floating keyboard; the window under it left as it was.
The bar above is `KawaiiBarComponent`: idle (toolbar, number row, the result of a sum just written, clipboard suggestion, inline
autofill (shown, it takes the right's pinned buttons' room but the end one's, `IdleUi.sizeCells`, so ⌄ stays put), decided by the board crate's `IdleBar` through engine-binding's `RustIdleBar`
(a password field's bar is its toolbar, open unless the menu key folded it during this input (open again at the next input start), `idle_bar.rs`'s `toolbar_shut`; the number row is
shown only when asked for, by the toolbar's first button there, `ToolbarButton.NumberRow` (`Situation.numberRow`, the board crate's `offers_number_row`, `idle_bar.rs`:
a password field on a keyboard without digits; never stored nor on the buttons page; first on the open toolbar; with none to open beside the left's in a free slot, `Slots.digits`, else first in ⋯'s panel), or ⌄ swiped
sideways, and goes as the row is swiped right, `NumberRow.checkGesture`); the sum is read off the field when what the service commits
ends with a digit, `)`, `%` or `=` (`Calculation.mayEnd` in ime-core) or, after a Backspace, once the field has told of the last one (`selection.current == selection.latest`; a held one 200 ms after it), worked out by the board crate's `calculation` (with no `=` typed,
nothing that may be a date, a phone number, a range, a size or an id; the text after the cursor read only for a sum found, none where it goes on with it), shown as 「6」 (`CalculationUi.resultView`, replacing the sum) beside 「3+3=6」
(`writtenView`, appended), and dropped as the cursor leaves the sum's end or that read after a Backspace finds no sum) or candidates (the board crate's bar states through engine-binding's `RustBarState` and
`RustExpandButton`; with 联想's words, `HostEvent.Candidates.predicting` as the engine's snapshot says, a ×, `CandidateUi.dropPredictionsButton`, left of the ⌄ (and of 手写 while on), so neither moves as it comes: tapped,
`FcitxInputMethodService.dropPredictions` → `HostCore.dropPredictions`, `EngineEvent.DROP_PREDICTIONS` while the list
shown is still 联想's: `Action.DropPredictions`, the list alone put away, the session's context, own space and correction's undo
kept; Escape's reset lost them, and the context told again after it had English offer a correction's typed word; 0.6.1). Its buttons besides the menu key are the user's
(`internal.toolbarButtons`, one string: `toolbar,|,right[,|,left]`, the third section only when something is at the
left, `-name` for one off the bar; after the list `+name` for one put in ⋯'s panel, the newest last, and `!name` for one hidden; off the bar with
neither mark it is in the panel where the platform's own panel has it, else hidden; `+` alone once the user has moved a button, `++` after it while none has been put on a side:
from then on each has one place, till then the panel repeats its own that are on the bar. So what 0.7.3 wrote looks as it did, and 0.7.3 skips the marks and keeps every
button; a name this version does not know is kept in its section): the board crate's `toolbar::ToolbarConfig`
parses it through `RustBarRules` (empty is the v0.4 bar; 🌐 `globe` put in once, shown, after the toolbar's last shown; ⋯ `more` is a button like the others but for its own panel, and a list without it has it last on the toolbar; ime-core's `ToolbarConfig` holds the values alone) and, given the situation (not a password, chttrans, fullwidth, punctuation offered (the engine's status area has the action), one-handed
offered, the input method with keyboards to pick from: `KeyboardPicker` through `PanelActions.chooseKeyboard`, the ⋯ panel's 切键盘 too), says which go on the opened toolbar,
which at the left (after the menu key, or in its slot where 显示展开按钮, `internal.toolbarExpandButton`, is off and no screen reader
is on: `Situation.menuHidden`, `Layout.menu`) and which at the right, every one of those however narrow the bar, 手写 where it is not written (English, a password field)
kept in its place greyed (`Layout.unavailable`, `ToolButton.available`; its tap says why), so nothing moves as 中/英 switch;
`IdleUi.arrange` places them. The bar is split into slots of one width, `Layout::slots` (the board crate's `toolbar.rs`), again as its width
changes: as many as fit at about a bar button's own width, narrower for at least seven and for every button at the sides, ⋯ and a pet's room; the sides may take every slot but ⋯'s once the user put a button on one in 0.8.0 (`Layout.arranged`, the list's `+` without `++`), before that two stay between them as ever and a pet takes the toolbar's (`Layout::slots`); the
menu key in the first, the right's in the last, open or shut alike, so they never move; open, the toolbar's in the slots
between, none scrolled (`ButtonsBarUi`); the ones with no slot (`Slots.overflow`; never ⋯: past the last slot it takes that one), then the panel's own (`Layout.panel`, the crate's order), are the ⋯ panel's entries
(`StatusAreaWindow.entryOf`; a button on the bar is there again only till the user moves one, `toolbar::Own.repeated`; one that is only the bar's is `StatusAreaEntry.Bar`, tapped through `KawaiiBarComponent.press`; 手写 lit and greyed there
as on the bar, `KawaiiBarComponent.lit`/`available`; a two-picture button's picture by its state from `BarIcons.of(button, on)`, the one rule for the bar's button and its cell); icons shrink in a slot too narrow for them. With 按钮均匀排开 (`internal.toolbarEvenSpacing`, off)
and no menu key by the switch, the bar at rest (`Display.Empty`) has its buttons, the left's then the right's, evenly over its whole width (`toolbar::spread`: spots in px, a touch
between two the nearer's, a pet's reach left out; one alone on its side); `IdleUi.Body` slides such a touch onto its button and takes a swipe across begun anywhere but on 收起 (its own swipe) and on ← / → (they move the cursor). There being no middle, the address suggestions are then
`Display.Addresses`, which covers the bar as a clip does, till the arrow or till others are offered; the dictionaries' progress has the middle, so the buttons go to the sides for it. A landscape bar's slots
past the toolbar's last stay empty, the toolbar at the left and the right's at the right (the user's call). With nothing of the toolbar's to
show but ⋯ (`Slots.moreOnly`: none ticked or none of use; a greyed 手写 counts) the menu key is ⋯ itself (`IdleUi.showMenuKey`,
read 「更多」), a tap opening the panel, the toolbar never opened (`evalIdleUiState` passes no expansion); with ⋯ elsewhere or hidden too there is no menu key (`Slots.menu`, counted with its slot taken, so the freed one does not bring it back) nor
a swipe, and the 工具栏 command opens the panel.
What covers the bar (`Display::covers`, `IdleUi.covered`: a clipboard suggestion, a sum's result, a password manager's logins) takes both sides' room
too, all but the first slot, always the arrow then: it opens the toolbar, or with nothing to open goes back to the bar at rest (read 「返回工具栏」; `IdleBar::menu_tapped`), and the right's last; the buttons are in their slots
after it. The address suggestions, there for the whole field, cover nothing: shown where the empty middle has two slots (`Slots.addresses`).
A long press on a button of the bar's or of the panel's (`ToolbarButtonMenu`, `RustBarRules.toolbarMenu`) opens a menu (`IconMenu`) of the crate's
`ToolbarConfig::menu`: the places it is not in (left, right, on the toolbar, the panel, hidden), greyed where the bar has no room, and 工具栏设置…; saved at once with an undo
chip that says whom it sent to the panel (`toolbarMoved`: a full toolbar's last shown makes way). The same menu is the settings page's. The gear has none but the way to that page, so
nobody locks himself out. Pinned 🌐 (the input method
picker) and the cursor arrows (their repeat) keep their own long press; on the toolbar every button has the menu
(`toolbar::long_press_is_menu`). With the menu key taken off, the toolbar opens by a swipe across the empty bar or the open
toolbar (`IdleUi.onSwipedAcross`, intercepted from a button it began on, `idle_bar::swiped_across`; not over the address
row, which scrolls), the `toolbar` key command (`KawaiiBarComponent.toggleToolbar`) — both the
menu key's tap (`IdleBar::swiped`). The `panel` command (`CommonKeyActionListener.togglePanel`, two fingers down by default) opens
⋯'s panel whatever the bar shows and whether ⋯ is there, what is typed left as it is. The settings page (`ToolbarButtonsFragment`) is the bar itself, shut and open at the screen's width
in the theme's colours, over the panel's buttons and the hidden (`ToolbarEditor`; `ToolbarRow`, `ToolbarGrid`): the crate's `page` says what is where, `held_over` where a held button would go, `moved` and
`stepped` what is stored, `ToolbarPlaceMenu` does by taps all a drag does. The editor follows the finger in its own `dispatchTouchEvent`, for the view a drag began on is laid anew under it;
a bar's button lifts as it is moved, one in the panel by a long press, for a move there scrolls. Undos go with the page, and when the stored list changed beside it.
A bar arranged before 手写 was on the list (0.6.0's, `RustBarRules.handwritingNeverOffered`) gets it after 表情 at the start (`PrefsMigration.offerHandwriting`, in `AppPrefs.dropRetired`). It asks the library only for a bar that was arranged and does not answer by itself, so a default install does not load it on the main thread. The ⋯ panel's own actions live in `PanelActions`, called by
`StatusAreaWindow` and the bar's buttons alike. A new panel entry that should be a button too is a
`ToolbarButton`, its `ToolbarButtonLooks`, its icon in `BarIcons.of` (a name a theme may replace; `Icons.TOOLBAR` if new), its action in `PanelActions`, and a branch in
`KawaiiBarComponent.tap` (the bar's button and its row in ⋯'s panel press the same), and its place in the crate's `toolbar::PANEL` (each platform's own list) if the panel has it from the start.
On the other two: the key in the crate's `toolbar::Button` (`ALL`) and its picture in `bar_icons.rs`; HarmonyOS's `BAR_NAMES`
(`common/BarButtons.ets`) and `ime/Toolbar.ets`, which does it; the iPhone's `ToolbarWorks.names` and `KeyboardPanels.act`. A platform
without it needs a line in `platforms.tsv`, or `every_button_works_or_is_answered_for` fails.
简繁, 全角 and 中英文标点 (`TradSimp`, `FullWidth`, `Punctuation`, in the panel by default) activate the engine's status action of their name and are drawn by its state (`lit`, `BarIcons.of(button, on)`, the same pictures as the panel's engine cells).
单词提示 (`ToolbarButton.WordHint`, not on the bar by default) is English's `EngineSettings.ENGLISH_SUGGEST` flipped from the bar: ime-core's `WordHint` says where it is offered (`Situation.wordHint`: English, not where youmo-host's `input_context::NO_WORD_HINTS` keeps English from suggesting anyway, the mask `KeyRouter` reads: the board's `english_field`, a password, URL, email or terminal; `CapabilityFlags.fromEditorInfo` sets NoSpellCheck for a shown password alone, Terminal for a field of no class, and reads no `TYPE_TEXT_FLAG_NO_SUGGESTIONS` or number class, which go by the settings) and what a tap writes; the tap commits a half-typed word as typed (`commitAndReset`, the engines' sessions being made anew) and sets the English page through `HostApi.setImOptions`, the settings page's own switch. Its state, icon (`word-hint`/`word-hint-off`) and lit are `EngineState.englishSuggests`, a flow the bar collects (set from the settings page with the keyboard up too); the toolbar buttons page's menu says it is English's alone (`ToolbarPlaceMenu.note`).
The toolbar's 手写 (061-handwriting-toolbar) is such a button, pinned by default (the crate's default: 表情, 手写,
语音, 收起; `RustBarRules.withHandwritingPinned` for a bar arranged before, `PrefsMigration.pinHandwriting`), offered where
`HandwritingMode.offered` (not English, not a password). There it keeps its place whatever is shown, but is lit or tapped only while
`HandwritingMode.writable` (youmo-board's `handwriting::writable`, HarmonyOS's `Shown.handwritable`): letters on the keys, no quick input or
Unicode over them, no touch exploration; else greyed, the tap saying which (HW-54). Both are held to `board/tests/data/handwriting_writable.tsv`. On Android
`KeyboardWindow.tellKeys` tells the bar's `HandwritingButton` the letters and the mode, which adds the symbols and emoji (`PickerWindow`) and a
screen reader's start and end, and has ⋯'s panel drawn again; on HarmonyOS `KeyboardActs.rebuild` tells
`Typing.boardShown`. A new board or mode the keys are not written on goes through these. Its state is `Internal.handwritingOpen`, kept across
keyboards, input methods and restarts; lit (`ToolButton.setOn`, checkable for TalkBack) while on, and as
`CandidateUi`'s `candidate_handwriting_btn`, left of ⌄, while candidates show. Turned on it warms the recognizer;
turned off it finishes the character being written and leaves what it read typed.
The panel (`StatusAreaWindow`) is a notice line above the grid: as it attaches it asks the host for
`statusArea()` and `learning(LearningOp.Saving)` on the fcitx thread (that flag alone, not the whole `Overview` with every
list counted), and shows `learning_not_saving` (the 用户词库 page's sentence) while `LearningResult.Saving.saving` is
false (`StatusAreaNotSavingTest`). `LearningOp.Saving` has a second reader, `input/learning/LearningCleared.kt`: a
learning act that failed (`clearAndTell` for 清掉最近 and 清空学到的; `failedMessage` for a backup's restore and its
revert) asks it then, and tells `learning_clear_failed_not_saving` / `learning_try_again_not_saving`
(restart the keyboard, then again) only while `LearningResult.Saving.rewrites` is false: the record takes no rewrite
till the process starts anew, a write having failed and the record not opened again. Storage full (not saving, the
record still open) and no answer tell the plain `learning_clear_failed` / `learning_try_again`: space freed, the same
act works with no restart. A backup op that does not rewrite the record (a copy, made in memory) always tells
`learning_try_again` (`LearningClearedTest`). The undo chip's failed undo (`BaseInputView.learningUndo`, `Failed`: the act on disk, the rewrite
dropping it failed; an act never written is taken back in memory, its undo `Done`, when nothing else is unwritten,
else `Unavailable`, `learning_undo_gone`) says `learning_undo_failed`, the chip
then with no 撤销, no retry nor restart told (`CandidateMenuUatTest.anUndoThatFailedSaysWhatToDo`). Whether a toggle entry is on is the
host's `StatusEntry.active` (each toggle's `ActionLook::active`, worked out as its icon is), never read from the icon name's suffix.
繁体, 全角 and 中文标点 keep one name in both states (`ToolbarButtonLooks.toggle`; HarmonyOS's `TOGGLE_NAMES`, iPhone's `Toolbar.toggles`), lit in ⋯ while on: a cell that said 简体 read as what a tap would do. On the bar HarmonyOS and iPhone change their icon alone (`barLit`), the user's choice; Android's has always had the lit colour too.
A switch whose name does not change is said on or off by a screen reader, alike on the bar and in ⋯ (`StatusAreaEntry.checked`, `ToolButton.setOn`; HarmonyOS's `barStateSaid`, iPhone's `Toolbar.onSaid`), one-handed mode and the floating keyboard among them.
iPhone's panels take the system's text size up to 1.45 times (`UIFont.panel`): more would not fit over the keys. Left at their own size: the clipboard's row of up to eight buttons (at 1.45 times they do not fit 375 pt), its letters for the search and a card's number, 文本编辑's arrows and the emoji page, which are keys or signs. ⋯'s cells, its line and 关闭 are whole at the largest (`testTheMorePanelIsWholeInTheLargestText`).
Its 输入法 page reads each setting through `SettingValues.now`, so a default is the table's, as the keyboard has it.
The grid (`StatusAreaGrid`) makes its rows lower, to `StatusAreaEntryUi.minHeight` at the least, where that shows all of them, and else keeps 96 dp and scrolls; a name is one line, smaller where it is long (`LooksScreenshotTest`). HarmonyOS's (`moreRow`) by the same rule from 72 vp down to a 30 vp ground over one line (`TypingHarness/everyCellOfMoreIsReachedHoweverLowTheKeys`, by real fingers); the notice that nothing is saved takes its height off and is scrolled with them (no test). iPhone's too (`MorePanel.rowHeight`), from a row of two lines' names; its `ButtonScroll`, which every keyboard list of buttons that takes a touch at once is, is scrolled by a drag that starts on a button (`testMoresRowsAreLowerWhereThatShowsThemAll`, `testTheMorePanelIsScrolledByAFingerOnAButton`).
Where `IdleUiPolicy` shows nothing (`IdleUi.emptyBar`), an email's or a
URL's field gets its address suggestions (`input/address/AddressStrip`, the choice the board's `address_suggestions`:
the field, the text around the cursor, the two lists, the counts in; the text to put in, what it replaces, the cursor out).
A field left for another (`AddressLearning`, kept by the service: the keyboard hidden, the view rebuilt, the same field
restarted do not leave it; the same field is the same `FieldWritten.field` name *and* the text last read, as a Compose
screen's or a web page's fields share their view's name; the service destroyed learns the last one; a 「全部清空」 since
the field started, `AddressStore.forgotten`, keeps what it held then from being learned again), `AddressBook.left` learns from the text it was left with, if it changed while the keyboard was up
(the whole text as the field started, its selection too, is what a change is told by):
the suffixes' counts and the whole email addresses (`keyboard.rememberAddresses`; off, none offered nor learned, those kept kept),
never in a password's or an incognito field (`CapabilityFlag.PasswordOrSensitive`), before the first unlock, or with the habits off
(`internal.useHabits`, which also hides what was learned). The book goes with the learning backups (`learn_backup`
`ADDRESS_COUNTS`, `ADDRESSES`, opaque to the engine: `Engines(addresses, putAddresses)` → `AddressStore`), merged in
on a restore by `RustAddressBook.merged`, put back whole by 退回恢复前; a backup without them (v0.4.0's) leaves them as they are.
A 「备份全部」 backup carrying a learning backup keeps the phone's two prefs over the backup's (`UserDataManager.withPhonesAddressBook`):
the backup's book comes in through the stash's merge, so 退回恢复前 holds the phone's.

Work tied to the view runs in the view's scope (`dependency/Functions.kt`): a theme or layout
change replaces the view and must cancel what touched the old one. Work that must survive it goes
on the service's scope.

A view made anew (A2) takes the engine's whole state as it starts handling events
(`BaseInputView.onStartHandleFcitxEvent`, run once subscribed to `eventFlow` so no event between the
read and the collector is lost): the input panel, input method and status area, and the last
candidate list (`HostApi.candidatesCached`; `CandidatesView` the page, `pagedCached`), never only
what later events bring. `KotlinHost.stop` empties the caches, so a view made after a restart shows
no dead engine's state. Why it is made anew is `ViewRebuild` (ime-core): a setting
(`KeyboardRebuilds`: `recreateInputViewPrefs`, the candidates' prefs, any theme pref but floating) first ends what was
typed as leaving the field does (`focusOutIn`: pinyin's code dropped, the field's composing text,
English's word committed, what is written over the keys put in; user, 2026-10-27 and 2026-10-31), so no code typed on the
14 keys reaches the full keyboard's session and no code row is left over an empty bar; then it tells
the engine its context again, as the field stays and no input restarts to. `onConfigurationChanged`
ends it the same way, so of dark mode's two (it and the theme's rebuild, in either order) the last
tell follows the last end. Not a change of size alone (`Resized.only`: folded, unfolded, turned, and the field holding no composing text of its own): the views are made anew for the new size (`RESIZED`, keeping the code as `board::resized` says, the old views' touches cancelled and menus closed as they detach) and super, whose `resetStateForNewConfiguration` restarts input, is not called. An app that remakes its screen for the size finishes the input and starts its same field again within some 300 ms (measured on an API 36 emulator); `RustResizeKept` (board's `resized::Kept`) leaves out the engine's focus out for 2 s after the resize, so the same field (package, field id, input type) picks the code up again and another field drops it then. A 键盘样式 changed so the views are made anew (`STYLE`: floating or split into or
out of, from wherever; the service's own listener on the two style keys, against the shape and style the views
were made for), the system's `onCreateInputView` and a language picked anew keep it.

The iPhone keeps the same rules with its own calls, all in `KeyboardViewController`. The app left (the home screen, another
app) is a field finished: what is typed is dropped, nothing of it written to disk, and the keyboard shown again starts empty;
控制中心 or an alert over the app (`hostLeaves` without the background's note) keeps it, a password's excepted. Another keyboard
picked in ⋯ (`keyboardPicked`) drops it as `ViewRebuild::Setting` says, the one already ticked does not; the commands 切键盘 and
收起键盘 put the first candidate in before they run (`typedIn`, Android's `afterPendingInput`). A new command that takes the keys
away needs that call too. HarmonyOS does the same in `KeyboardActs.command` (`typedIn`) and `KeyboardPicker.pick`
(`Typing.retype` before the setting is written; the ticked one writes nothing). Held by `TypingHarnessTests`, `OverlayHarnessTests`, `KeyboardActs.test.ets` and LC-03, LC-68, KB-518. 数字键盘's lock is in the
process's memory on every platform and goes with it; on the iPhone, which names no app, `StickyPad` (ffi-ios `sticky_door`) lets
it go once the host was left, no word came of its return and a field not seen before starts.

A setting only the keys read (`KeyboardRebuilds.remakeKeyboardsPrefs`: each input method's keyboard, 九键's letters and
symbols, the marks' places, the long presses, the letters' case) does not make the view anew: `InputView.remakeKeyboards` ends what was typed the same way, drops
`KeyboardWindow`'s keyboards and the bar's number row (`IdleUi.remakeNumberRow`) and shows the letters as a new view does, folds the bar's toolbar, starts the
field again and replays the engine's state (`onStartHandleFcitxEvent`), which picks the letters and the
code row's height (060-render-perf-2 #1; `RemakeKeyboardsTest` holds it to what a view made with the setting shows).
The bar's `ToolButton`s are made as they are first placed (`IdleUi.button`, wired and lit by
`KawaiiBarComponent`'s `onButtonMade`), the toolbar's as it first opens. A component's scope key
(`UniqueComponent.type`, the library's kotlin-reflect walk) is found once per class (`ComponentTypes`,
`TypedComponent`).

### Notices

What the keyboard says goes in one place, `UndoChip` (`input/learning/`), reached through
`FcitxInputMethodService.say` (a string, optionally an `UndoChip.Undo`), `BaseInputView.say`, or
`core.EngineNotices` from the engine's own threads (`tip`, a 1 s line; `failed`, steady, 2 s).
Its lifecycle (shown, lapsed, typed away, put away, undone) is the board crate's `NoticeState` (`notice.rs`), which
`UndoChip` calls through `RustNoticeState`; the window, animation and rows stay in `UndoChip`. Where it goes is ime-core's
`UndoChipPlacement`: docked above the keyboard (a long press's chip over the bar while it shows no
candidates; below a window with no room above when it fits), floating on the keyboard's side
toward the screen's middle (`floating`, fed the keyboard's rect and the room by
`InputView.undoFloating`). The rules, which a review checks every new switch or act against:

1. **A state the keyboard does not show is said when it changes, both ways**: 不用我的输入习惯
   off and back on each say so. A switch said one way only is half done.
2. **What the keyboard shows is not said**: one-handed, floating, a theme, another input method.
   The keyboard changing is the notice.
3. **A result that lands elsewhere is said**: copied, cut, cleared, a report copied, could not undo.
4. **A failure is always said** (a disk that failed, an engine that cannot load, the list changed
   under a menu).
5. **One at a time**: a new notice takes the shown one's place in the same box (words crossfaded,
   size eased); the one replaced lapses, its act standing. With a button (撤销, 记住) it stays 3 s (`UNDO_MS`), a line
   said 1 s (`SAID_MS`; the user, 2026-11-15) (longer as accessibility asks); a tap puts it away, typing too, except a failure `EngineNotices.failed` says
   (`steady`): the key it failed on reaches the keyboard after it; said once, it stays 2 s (`STEADY_MS`).
   The edit menu opened over the notice's window (`UndoChip.covered` with the menu's box,
   `NoticeState::cover`) puts away what typing would; a steady one is hidden, its time stopped, and
   back for its 2 s as the menu goes (`uncover`). One said while the menu is up where it meets it is
   hidden from the start (`show(hidden)`), shown and timed as the menu goes; one elsewhere (over
   the bar) is left alone. A
   replaced row's 撤销 takes nothing back, and the fading row swallows taps (none reaches the box).
   Every notice is its words' height, with a button or not: the button takes the row's height,
   its touch area under 48 dp (the user, 2026-11-17).
6. **In the keyboard only this notice**: no `Toast` (Android 13 drops an input method's, see
   [pitfalls](pitfalls.md)), no `Snackbar`. A toast only when no keyboard is shown to say it on.

What a focus out commits (handwriting not yet put in) after another field has started is written into neither: the old
field's connection is dead by then, the new one was not asked. `FcitxInputMethodService.focusOut` ties the commits to the
field the focus out was posted for (`FieldRun`) and offers them with 放到这里, 8 s; dropped where either field is sensitive.
A restart is the same field only where `FieldRestart` can tell (of a web page's or a Compose screen's, the cursor where it was
reported; with ink half drawn also the text before it, read off the main thread as the character's first stroke began,
`InkField`: not known, or not there yet, the ink stays; a page that rewrites its text during the character loses it); in doubt it is offered. HarmonyOS writes before its field
goes where IME Kit tells it so; what did not go in is offered the same (`Typing.offerAtNext`), never written at the
start of a field: IME Kit gives a field no id, and tells no end between two boxes of one window.

How long one stays is `NoticeState::show`'s on every platform: 1 s said, 3 s with a button, 2 s for a failure the engine reports,
which typing does not put away (the iPhone's, which covers the code, goes as a code is typed). The iPhone asks `notice_ms` (`Notices.swift`); what is said once and is long to read names
its own time (`lasts`), and VoiceOver has 30 s. `OrderNoticeHarnessTests` holds the times.

A page opened from the keyboard (`AppUtil`'s launches, the clipboard's share, the picker's system settings) goes through
`utils/KeyboardPages.open`, since a system may drop it with no error (`startActivity` returns as if it had started; MIUI's, vivo's
and OPPO's 后台弹出界面). Whether one of the app's own came is ime-core's `PageOpening`: an activity created, started or resumed (one
already in front is only resumed for its new intent), or the keyboard's window hidden, ends the wait of 1.5 s; after it
`EngineNotices.failedIfShown` says `page_not_opened` for 6 s (`page_not_opened_pop_up`, naming the permission, only where
`Build.MANUFACTURER` is one whose settings are known to have it), over `PackGateView` too. It says 可能: all that is known is that no
page was seen, and a slow one may still come after it. Asked again meanwhile, the first wait stands; nothing with the screen off.
Another app's page (the share sheet, the system's settings) is not waited for: no sign of it reaches an input method for certain. A
sheet whose window takes no input focus from the field leaves the keyboard, the editor and the window as they are, as a refusal does,
and the chooser's callback tells a pick only; a false notice over an open sheet is worse than none.
Locked, no page is asked for, the app's or another's (it would come up behind the lock and put the field away):
`page_not_opened_locked` at once. An exception is said at once in its own words: a `SecurityException` as a refusal, no such activity,
a text too long for the intent, anything else as just not opened. Each logs one `page not opened: <why>, <maker>`.
The microphone's page keeps its own wait and words (`VoicePermissionActivity`): they lead to the microphone's permission, which needs
no page. To see a refusal: `am task lock <task>` refuses new tasks with no error (LC-52).
On HarmonyOS `Typing.openApp` is told of a refusal by `startAbility`'s error, and says it in the same one notice.
The page asked for waits (`common/AskedPage.ets`) until the app's first page shows: `loadContent` answers before that page is
made, and one pushed then ends up under it.

A toast anywhere goes through `utils/Toast.kt` (`Context.toast`, `Toast.showBriefly`): Android's 2 s and
3.5 s are longer than the user wants, so it is cancelled after 1 s (short) or 2 s (long), later as
`AccessibilityManager.getRecommendedTimeoutMillis` asks (the system lengthens a toast by the same timeout
itself, Android 10 on). The newest cancels one still shown, as the notice replaces its row: the system
queues toasts, and one waiting behind another would spend its time, counted from `show()`, in the queue.
No bare `Toast.makeText(…).show()`. The notice asks for the time to read (`FLAG_CONTENT_TEXT`), and with a
button the time to act too (`FLAG_CONTENT_CONTROLS`).

Its colours are the theme's: `popupBackgroundColor` under a `dividerColor` hairline, 撤销 a text
button in `accentKeyBackgroundColor` kept at 4.5:1 on it (ime-core's `Contrast.legible`, blended
toward `popupTextColor`; `UndoChipColourTest` checks every preset) with a rounded
`keyPressHighlightColor` ripple, a thin line between it and the words. 撤销 takes the chip's end and,
by a `TouchDelegate`, the line beside it: a near miss is not a tap that lapses the act.
On HarmonyOS (`OverApp.ets`) the words give way to the button at any text size, wrapping and then ending in …: they lie in a `Flex`
of width `auto`, as ArkUI's `Row` without a width shrinks nothing in it
(`TypingHarness/aNoticesButtonIsWholeOnTheScreenAtTheLargestText`).

### Motion

Every animation takes its length and curve from ime-core's `Motion` (Short 100 ms, Medium 120,
Long 150: nothing longer than 150 ms, the owner's rule of 2026-10-23; going is three quarters of coming) and `utils/Motion.kt` (`motionSettings()`, the
curves' interpolators): no literal durations. Android's 移除动画 or 禁用动画 makes each instant. What
typing does is never animated: a key's preview, the candidates changing, a layout switched (the
pickers included), the bar going from idle to candidates. Short: the long-press keys and a
candidate's menu growing out of what was pressed (the board's `popup_motion`, below), a notice replaced. Medium: a
notice coming, one window for another (`InputWindowManager`, unless the window sets its own), the
idle bar's views and the ⋯ icon. Long: the candidates expanded (`GridExpandedCandidateWindow`'s
slide from the top) and the whole keyboard moving.

A theme's own key motion (060-render-p3 A1) is apart from these: a key's `Motion` in the scene (its look's
`transition`, 0–600 ms, CSS's five curves; the pressed look's `press-scale` 85–110% and `press-sink` 0–4dp, their
`transition` no longer than 80 ms), drawn by `KeyboardCanvasView` on the two nodes each key has. The pressed face is
shown whole at its first frame (CanvasFrame's alpha swap, never faded in); only its scale (about the key's middle) and
sink move. Let go, the pressed node fades out over the normal one, scale and sink back; a state change (Shift, locked)
where the key was draws the face it had over the new one, fading (from where a release fade had it); a key laid out
anew (a size, one-handed) or relabelled in its state is shown at once, and a held key keeps its press scale. A `ValueAnimator` each (`Moving`), its frames setting the nodes'
`alpha`/`scaleX`/`scaleY`/`translationY` alone and asking a frame (trace section `canvas anim`): nothing recorded or
laid out; ended, nothing asked. A press while it moves jumps to pressed, and any key's press ends the other keys'
release fades and crossfades (typing fast, a key's frame draws no fade with it). A key pressed sooner after the last
key's press than its own `transition` (typed fast) does not move at all: pressed at its press scale at once, let go
with no fade, as with motion off; so a long `transition` plays only on keys typed slower than it. The nodes have no overlapping rendering, so a fading
one is drawn at its alpha straight, not through a layer each frame. `KeyMotionSwitch` says whether keys may move
now, asked at each press of a key that has motion: 键盘动效 (`AppPrefs.advanced.keyboardMotion`, default on) on, 禁用动画
off, battery saver off (kept from `ACTION_POWER_SAVE_MODE_CHANGED`, not asked of `PowerManager` on a keystroke) and
`ValueAnimator.areAnimatorsEnabled()`; not, or a theme without motion (every built-in one), no `Moving` and no animator
is made and the keys draw as before. Detached or its window hidden (the keyboard hidden keeps the view attached), every animation stops; a key's motion not carried into a new scene stops too. `KeyMotionTest`.
A theme 4.0's animated `<picture animated="true">` (A4, `input/AnimatedPicture.kt`): InputView's base is a
`PictureBaseView` whose background is the still picture till `AnimatedBoardDrawable.later` has read the file once
(`ThemeAssetLimits.animated(File)`: the header walk bounded, a padded file refused) and decoded it by `ImageDecoder`, off
the main thread, sized to the board, into an `AnimatedImageDrawable` (RenderThread steps its frames: no main-thread
frame); `PictureHost.play` then puts it under the keyboard, the views showing the picture drawn again see-through and
the keys' canvas on a hardware layer. It is laid as `PictureWindow.centerCrop` lays
it (the `src`, not a cut: the cuts are its still picture), black over it at the picture's brightness, never blurred. It
plays only while the view is shown (`onVisibilityAggregated`: the window hidden, the view detached as a theme changes,
it stops) and `KeyMotionSwitch.on` (键盘动效, 禁用动画, battery saver, the system's animations); the prefs and battery
saver turned while shown (`KeyMotionSwitch.listen`) stop or start it at once. A key, the bar or anything else showing the
picture (`Op.Picture`, `ThemePictureDrawable`) over it draws no picture of its own: see-through, only black over it to
take it from the board's brightness to its own (`PictureWindow.seeThroughDarken`; never lighter). One past
`ThemeAssetLimits`' animated limits (4 MB, 720 px a side (decoding is most of the cost and goes with the pixels: 060-render-perf, 2026-11-10), 300 frames, a frame under 50 ms; read from its chunk heads,
`AnimatedWebp`), or not decoded as an animation, is drawn as a still picture (its cuts, as any picture), a warning as the
pack is imported (`theme_pack_animated_still`). Elsewhere (the settings' preview, thumbnails, the voice glass, the
floating code strip) it is still. `AnimatedPictureTest`.
HarmonyOS (`ime/MovingPicture.ets`): `MovingGround` lies under the bar and the keys, whose canvases draw nothing of the picture
but the darkening (`ThemeFiles.seeThrough`) once a frame is there. One frame at a time is decoded by the file's own times
(`animated_webp.rs`: Kotlin's limits and `seeThroughDarken`, the delays and the loop count besides), on the system's image
threads, and only while the keyboard shows and the scene's own ground is the picture (`KeyboardActs.rebuild` tells it each
scene built, so at each field too, its settings just read: `@floating` or `@landscape` may give another ground); it stops and
starts as `KEY_EFFECTS.on` allows. The theme's guard (`themes/src/guard.rs`) trusts a theme at its first frame, seconds before
the last one here is decoded, so the picture has a mark of its own (`theme-moving-drawing`) through its first loop, taken away as
the keyboard hides or its page goes (`YoumoIme`); two starts in a row that find one leave that file still (`theme-moving-stopped`) till the
theme is imported anew, and nobody is told. Measured on
the emulator, 2026-12-25, the keyboard's process with 720x600: 152–153 MB with the still picture, 158–162 MB with 24 frames,
162–166 MB with 300; 17–60 % of a core while shown, against none, and none hidden or with the screen off. ArkUI's own `Image` of the file took the same, but cannot be stopped.
`BoardsHarness`, `guard.rs`'s tests, `Themes.test.ets`.

A theme's `<pet>` (063, `input/pet/`, docs/theme-pet.md): `PetHost` puts a `PetView` of its own box over a corner of the keys or at the bar's end (the bar given the room by a margin), told each key through `CommonKeyActionListener.pet` (`PetTriggers`); `PetFrames` decodes the sheets once off the main thread within 6 MB (3 MB on `LowMemory`), `PetMachine` (keyboard-scene) picks each frame, and it stands still with `KeyMotionSwitch` off, hidden over other windows, with the keyboard (the window visibility told, pitfalls.md "A hidden keyboard is told GONE by hand") and as input finishes (not between fields), and till the next start: a keys' window remade with the keyboard down (a setting changed) leaves it hidden. No `<pet>`, nothing made.

A pet with `place="above"` (070) stands on the keyboard's top edge over the app. `PetHost` is the component (lifecycle,
the cursor fade, the screen reader's node); `PetPlacer` places it and `PetTouch` turns its touches into what the board crate's
`PetTouchOwner` and `PetTouchGate` (`pet_touch.rs`) decide. `PetHost` adds its view to `InputView`
itself (between the keys and the code strip), placed in the same pre-draw pass as the strip (`codeStripPlacer`:
`abovePet?.placeAbove` before `placeCodeStrip`, redone only when what it reads changed) by ime-core's `PetPlacement`: the
theme's end and offsets or the user's dragged spot (`PetSpotStore`, in `AppPrefs.internal.petSpots`, one per
portrait/landscape × docked/floating). Its frames stand on its box's bottom (`PetFrames.fit(stands)`, the drawing and the
hit cells alike), so the feet are on the keyboard's top edge whatever whole-number scale leaves over; elsewhere a pet's frames
are at its box's middle. Sunk into the bar, only at an end, it stands just inside the end slot's button
(`PetPlacement.Dock`, the slot `KawaiiBarComponent.endSlotPx`), wherever its offset or drop put it: ⌄ and the menu key never
move, the words end before it (`CandidateUi.petRoom`, a spacer before ⌄) and the idle middle gives it whole slots
(`IdleUi.petRoom`, `ToolbarConfig.Layout.slots(reserved)`). Where the room above is short of `ROOM_TIMES` × its height it is
back at the bar's end the same way, scaled to the bar; with `ThemePrefs.petAbove` off it is a bar-end pet (past the bar's
end, the bar given the room by a margin). `contentTopInsets` stay the keyboard's top; the window's touchable region adds the
pet's drawn cells only (`PetHitShape`, 4 dp cells of every frame, found as `PetFrames` decodes, for every place), none while it is faded.
While it stands above and shows, `PetHost.followsCursor` has the service ask for the insertion marker only
(`monitorCursorAnchor(insertionOnly)`, no character bounds) and `FcitxInputMethodService.petCursor` fades it to 35% while
the marker is under it; it stops asking when the pet goes to the bar's end, hides or the board is a panel. Touches go through `PetTouchOwner`
(ime-core: whose a finger is, where it takes touches, its drawn cells) and its `PetTouchGate` (the gestures): a tap, double tap or swipe runs the `KeyCommand` the user set in `PetActionStore` (`petActions`, the 宠物
card of 按键字符和快捷键, `PetActionsCard`, greyed only for a theme with no pet) as a keyboard shortcut, not within 300 ms
of a key or of any finger going down or up that the pet did not take (`InputView.dispatchTouchEvent` tells
`PetTouchOwner.handedOn` after the board had the event: ink, glide and stroke paths, bar touches), nor with another finger down;
a second finger landing on it cancels the touch (the finger it went down with is read by pointer id). The tap it plays on
any gesture it takes; standing above, a long press lifts it to be dragged (12 dp snaps, haptics) and the
drop is saved. At a corner or the bar's end (a bar-end pet's, or one above sent there) it takes the same gestures on its
drawn cells, its view's `onTouchEvent` declining a down where the pet has no action set, while the keys take handwriting
(`KeyboardWindow.writes`), off its cells or brushed by typing, so the key or bar under it gets it; a long press there is
nothing (`PetTouchGate.held(lifts = false)`), and its `drag` state is dropped as it is made. A tap waiting out the double
tap goes on waiting while a second finger that came down in time is still down (its lift says it was a double tap; one that moves or is held is none, and the tap runs before what it does: `PetTouchGate.timeout` asked again then); it is dropped as another window attaches or the view detaches, and runs at once as a key or a finger the pet did not take goes down (`PetTouch.tapNow`): no second tap can follow, and its command comes before theirs. `PetAccessibility` gives the screen reader the set gestures
as custom actions wherever it takes touches, the moves only standing above, set again as `petActions`, its place (above,
sunk, the bar's end), its fade, the keyboard shown or the keys' writing (`KeyboardWindow.writesChanged`) change; the node is
the pet's whole box, so TalkBack exploring over a corner pet's see-through part finds the pet, not the key. A corner or
bar-end pet decodes its `tap` sheet and cells with no gesture set too, the gestures being settable with the keyboard up;
`tap` is the first state dropped under the frame budget after `drag`.
The iPhone's `PetView` (`ios/Keyboard/KeyboardPet.swift`) keeps the same rules by the same owner and gate
(`ffi-ios/src/pet_door.rs`): `coverPet` hides it with every timer of its own while a panel or the gate has the keys' place,
`TapFeel` tells it of the fingers that are not its own (`other_finger`), a key or such a finger runs a tap that waits before what
they do (`tap_now`), and a second finger on it cancels (uat MN-105).

A theme's popups move too (060-render-p3 A2), asked of the engine (`SceneBuilder.popupMotion`, a `PopupMotion`):
`appear` on `popup`, `preview` or `menu` (`fade`, `scale` from 60% or `rise` 12dp, each faded in, 0–250 ms, the
app's enter curve) and `transition` on `popup` or `preview`, the fade it goes in. `PopupComponent` plays them by the
view's `animate()` (`PopupMoves`: alpha, scale about the key's middle, translation; nothing drawn again); a focus
moved is a new scene in the same view and plays nothing again, and a finger slides over a long press's keys while
they come up (focus follows the finger's position, not the view's scale). Without `appear` a long press's keys and a
menu grow from 90% over Short and a bubble shows at once; without `transition` a popup goes at once. A bubble
replaced by a long press's keys or a menu goes at once. Like keys typed fast, a bubble that comes up sooner after the
last than its own motion (the longer of its `appear` and `transition`) neither comes up nor goes moving, and a new
bubble ends any fading out at once. With TalkBack's touch exploration on, a popup goes at once (a fading one would take the hover over it). The engine is asked only where a style sets popup motion (`PopupScenes.moves`, once a theme), and `KeyMotionSwitch` only then; off, everything as before.
`PopupMotionTest`.

What moves, from where, how long and by which curve is one table for the three platforms (`board/src/popup_motion.rs`,
over `youmo_scene::wire::popup_motion`, which keeps each theme's by its environment); a platform only plays the `Move` it is
given on the popup's own layer: Android `RustPopupMotion` → `PopupMoves`, HarmonyOS `popup_moves` → `PopupMotion.ets` and
`KeyboardActs.ets` (a frame callback while one moves, the popups' canvas alone drawn), iPhone `popup_moves` →
`Scene/PopupMotion.swift` and `SceneTouches.swift` (Core Animation on the layer as drawn once: the keys' scene is not drawn for a
frame of it, for the extension's memory). A bubble let go of stays its least time (`popup_layout::preview_left`) and then goes; the next bubble never
waits for it, and nothing is asked, timed or kept with none up. Change the table and all three move with it; tests: the board's
`popup_motion::tests`, `PopupMotionTest`, HarmonyOS `KeysHarness`, iPhone `MotionHarnessTests` (uat MN-102, MN-103).

A key's press effect (A3, `effect=` on its pressed look: `ripple-image(file, radius%, ms)`, the radius of the face's half
diagonal, 10–200%; `particles(file, count ≤ 12, spread ≤ 64dp, ms)`; 1–600 ms; `none`) is the scene's `Motion.effect`
(`KeyEffect`, px), played by `KeyEffects` over every key at each press, from where the finger came down (`SceneKey.hotspot` →
`touchedAt`; a press without a touch, the key's middle). Each image (a pack's file, ≤ 256 px a side, ≤ 128 KB, PNG or WebP,
`ThemeAssetLimits`; decoded with the key images, `ThemePackFiles.images`) is recorded once into a node; a ripple is a node at the
key's face clipped to it (a rounded rectangle of one radius by its outline, `RenderNode.setClipToOutline`; another shape by its
path, even-odd, recorded in the node at each press: an outline's path clips from API 33 alone) round a node drawing the image (filtered), scaled 0 → the radius (ease-out) and fading; a particle is a node drawing the image (3 of
its file's px a dp, however it was decoded) flying to its end (`KeyEffect.Particles.ends`, seeded by the view's press count: the same presses, the same flights) and fading. Pools of at most 8 ripples and 48 particles, the one taken longest ago taken past them; the fading nodes drawn with no layer
of their own (`setHasOverlappingRendering(false)`); made at the first effect played (none for a theme without effects); one `TimeAnimator` while any
plays whose frames set alpha, scale and translation alone (trace `canvas anim`), ended when none does. Effects play on every press,
typed fast too (unlike the press scale and the release fade: the pools bound them), where `KeyMotionSwitch` says keys may move;
hidden or detached, they stop (detached, every node's drawing let go). `KeyEffectTest`.

### Keys

The commands that are a bar button too (简繁, 全角, 中英文标点, 手写, 悬浮) are that button's tap (`KawaiiBarComponent.press`), its name and its
icon, so neither says nor does anything else where it cannot act. What is typed goes in first on every platform (the bar's buttons are
not there while typing), but for 简繁 on iOS and HarmonyOS, which leaves it. 符号面板 is 符's `KeyboardWindow.switchLayout`, remembered as its is. 拆字 asks `letter_board::chaizi_key` what opens it on the keyboard the
input method types on: u on full pinyin's, 双拼's U, or a grouped keyboard's code as a long press's U sends; none is said
(`chaizi_not_here`), nothing put in. Its letter is sent in the job that puts in what is typed, so a key pressed straight after comes after it. 笔画查字 has no command: the same u or U opens it. 候选词注音 writes pinyin's `CandidateReading` by
`toolbar::reading_flipped`, the style turned off kept in `candidate_reading_last`. What a platform has not (`touch_door::DONE`, `scene::DONE`: HarmonyOS's IME Kit undoes nothing)
is not offered there (`offered_here`) and does nothing, the line kept (the iOS and HarmonyOS pickers still list the one stored). `SwipeSlots` keeps a line whose value is of a command's shape but
unknown (from 0.8.0; 0.7.3 drops it as it saves) till that way of the key is set (a dialog's OK writes the ways changed alone) or the key reset, and a key renamed takes it along; the pet's and the scroll lists' stores always have.
Every platform's command pickers (a way's, a scroll list's 加命令…) show a tab a group, the board crate's `shortcut::Group`s
(编辑, 光标, 面板, 键盘, 开关, 笔画声调; Android's `CommandPicker` for all its users; `shortcut::grouped`, each group's in `KeyCommand::ALL`'s order), from its doors:
keys_door's op 33 (`RustCommandGroups`, ime-core's `KeyCommand.group` its mirror), iOS's `swipe_command_groups`/`scroll_command_groups`,
HarmonyOS's `SwipePageDoor.commandGroups`. The pet's shows those of them it runs (`pet_stores::offered`), 不做什么 over the tabs.

#### The commands and how one is added

`board/src/shortcut.rs`'s `KeyCommand` with its table `ALL` (stored key, group, name, the short mark a key draws; a group's name is `Group::name`) is the one list: pickers, checks of what is stored, the
typing guard (`edits`), the pet's list and 设置's search all read it, and any later door (a voice window's 打开, a keys page) is to.
A command is added there, then where each platform says and does it, each of which a test or the compiler asks for:

- its mirror in ime-core's `KeyCommand` (same order), its icon in `scene/src/icons.rs` and `Icons.kt`
  (`slot_defaults::icon` where its name differs), its key in `check/features.rs`'s and `LayoutCommands.kt`'s newest list, so an older app says which version a layout needs;
- its name and mark in Android's `KeyShortcutLooks` and strings, which are English too (`KeyShortcutLooksTest` holds the Chinese to Rust's), and the name in the web's `layout-edit.js`. HarmonyOS (`CommandNames.ets`)
  and iOS (`CommandNames.swift`) read Rust's once through `command_names`; a key they do not find is a later version's;
- what it does: `KeyShortcutRunner.passOn` or `CommonKeyActionListener`, `KeyboardActs.command`, `KeyboardGestures.gesture`; then the platform's `DONE`.
  One a platform cannot do, or does not yet, stays out of `DONE` and gets a line with why in `platforms/platforms.tsv`.
  HarmonyOS's `DONE` is in `ffi-ohos/src/scene.rs`, iPhone's in `ffi-ios/src/touch_door.rs`. Android has none: its pickers
  offer every command, so one is made for Android too before it ships, or Android gets such a list first.

An app that does not know a stored key does nothing for it and keeps the line, so a newer backup goes through an older app and back.

What the rules are, in Rust for all three:

- 第 2 / 3 个候选: `shortcut::picks`, of what is typed alone. Predictions and English's words come and go unasked, so a swipe there would put in a word not looked at; fewer candidates do nothing.
- 中英切换: `InputMethods::switch_language`, a hardware Shift's `hardware_keys::toggle` with its memory of the Chinese one left, after a start in English the one 切换输入法 goes back to (`last_other_input_method`). 切到…: `switch_named`; `KeyCommand::method`
  names each, and `a_command_goes_to_each_input_method_there_is` holds the two lists together. One not in the user's list is said, never added for them. What is typed is left to the switch, as 🌐's.
- 回车键直接发送: `field::return_sends`, by the application's Android name; HarmonyOS's names are mapped to it in `ffi-ohos/src/newline.rs`, a chat told by its box having no hint. `Typing.tellAction` keeps the action for the key to show and do; 换行 and held Return go past it (`Typing.breaksLine`).
- 换行: a break where `field::newline_commits` allows one, never the field's own Return, which may send: said otherwise. On HarmonyOS and iOS it is marked text let stand, not a "\n" typed or a key pressed: a page, and a one-line field on iOS, takes those for Enter however plain its Return. On iOS where Return is the default one or sends, in a field of text (no password, address or number, `takes_new_line`), for the command, held Return and the clipboard's 换行 alike; elsewhere the two last are Return's own. Seen on the simulator, not told by Apple's documents: marked text never comes to a `shouldChangeTextIn`, so a chat that sends on "\n" there does not send; one that looks for "\n" in its text after the change does, and nothing the keyboard can write avoids that. A one-line field tells the same traits as a chat: the break is a space there. In an emoji or clipboard search it does nothing. On Android it is Shift+Enter, so a page that sends on Enter with Shift too still sends.
- 删除前一个词: `word_before.rs` over at most `READ` units before the cursor. A 汉字 run is split by the pinyin model (`asks` the run, then `word_before` with its bounds), a
  run of letters and digits is one word, as 切词 has it, with `_` between them (`user_name`), an address by its parts, spaces go with the word before them, a mark, an emoji or a line break is one. It is deleted as ⌫'s swipe selects and deletes, on HarmonyOS
  straight (`delete_word`: a selection it has not told yet cannot be deleted), so 恢复 brings it back. A selection goes alone; what is typed is dropped as at ⌫'s swipe, English's word deleted as the field's text; in a search 清空, 删除前一个词 and 恢复 are its query's (`EmojiSearchQuery::command`); where the text is not read (a password, a terminal; on Android and HarmonyOS, which tell the cursor's place, an app that says "" past its start) it is one ⌫.
- 单手模式, 按键音, 振动: the bar's buttons' taps. The two feedbacks turn from what keys do now, so 跟随系统 becomes a fixed on or off, and the notice says which.

Tests: board's `shortcut`, `word_before` and `press_key.rs`, typist's `methods`, `ShortcutCommandsHostTest`, HarmonyOS's `KeySwipesHarness`, iOS's `BoardsUatHarnessTests`.

A key's `KeyDef` is made from its layout's node by `SceneKeyDef` (the scene draws it): its name, its
shortcut, its long press and behaviours (`Press`, `LongPress`, `Repeat`,
`Swipe`, `DoubleTap`), each a `KeyAction` (`HostKeyAction`, `SymAction`, `CommitAction`,
`LayoutSwitchAction`, `QuickPhraseAction`, `UnicodeAction`, `LangSwitchAction`,
`SpaceLongPressAction` …). `CommonKeyActionListener` performs them. A key's long press is one model for every keyboard (060-keys-unify). Every
editable key has a `KeyId` (`full/q`, `t9/5`, `g18/we`, `zy9/3`, `zyfull//`, `num/0`, `fn/comma`; `KeyId.of`, called once
by `LayoutReader` filling `KeyNode.shortcut`, is the only place a bare `comma` becomes `fn/comma`). The defaults live in
keyboard-scene `keys/` (commonMain, so the theme maker's page draws the same marks: `DefaultMarks` when the env
gives none): `KeyDefaults.of(id, KeyboardVariant, NodeFacts)` gives a `DefaultList` of a row (made per variant, never
stored: the nine keys' and grouped keys' letters and digits, `;`) and a symbols layer, each an `Item` with a `Commit`
(`AsKey` through the keyboard's own resolve as `Source.Popup`, `AsIs`, `Keypad(n)` the number pad's meaning, `Action`
from a layout's `<item send=…>`), and a first; `KeyDefaults.function` (`COMMA`, `PERIOD`) the one comma and period list and `KeyDefaults.FUNCTION_ACTIONS` the
action long presses (符 quick phrase, 123 Unicode, opening with nothing listed, never the clipboard; 🌐 the picker, ⇧ caps lock, space), the same on every keyboard and panel;
`SlotDefaults` the default slots. A layout's own `swipe-up`/`alt` is its default first (`NodeFacts.layoutFirst`) in the app's own boards alone: a theme pack's and a custom layout's never reach it (KeyData, "What a layout says of a key" below); a group key's corner is the built-in table's at `NodeFacts.place`, the place of the app's key of its name (KeyData), none for a name of its own;
the grouped keys read only the built-in symbols, never the full keyboard's user lists. The user's layer is ime-core
`input/keys/`: `KeyLists` parses and writes `key_lists` (`@2` then `keyid\toff` or `keyid\tset\t<*|!|:item>\t…`, at most
16 items of 16 code points (every built-in default fits, the longest 13; the popup ≤ 4 rows; the editor adds no 17th and says so), 128 KB in all (16 before 0.8.1, which leaves a longer one of a backup out and says so), as `key_swipes` (the schema's `LONG_TEXT_MAX`, what a backup carries: 0.7.3 takes 4 KB of it; the editor refuses to grow past it, `tooLong` and the shared page's `too_long`); an item past its length is not added and the page says so (`PopupEditor::add`, `too_long_in`), and a literal first is cut as its item was, 0.8.0's stored whole beside a cut item with it (`KeyLists.cleaned` on both sides, held to `board/tests/data/long_press_firsts.tsv`), `KeyShortcuts.escape`d, bad lines skipped, a line equal to the editor's default dropped; a list with any item marked is
written `@3` (061-text-variables §4.1), every item its marks' letters, `|` and the item (`v|$year年`, `|,`): `v`
(`ItemMark.Variables`, 使用变量: a text of `TextVariables`, at most 64 code points, filled in as the key resolves and
again as it is picked, `KeyResolver.output`), `r` (`ItemMark.AsIs`, 不转中文标点: committed as it is where the engine's
punctuation converts its text, typed as the key elsewhere: English, punctuation off); 0.6.0 reads `@3` as a newer
version's, its defaults, and never writes over it. Unmarked lists stay `@2`:
its items and its first as resolved, `UserList.firstOf`, the one rule of a first: `*` the list's first item, `!` none,
`:x` that item); it holds a key's whole list, its row's letters and digit as any item (060-row-unlock), one list by
the key's name shared by every input method, so a key edited shows the same on pinyin, 双拼 and English; a key never
edited shows its keyboard's default, its row by the input method. The one exception: 18 键's L skips `:` where the
scheme types no `;` (`KeyResolver.make`, the condition `KeyDefaults` drops `;` by). The popup's row is the list's
leading items of the default's row or single ASCII letters and digits (`inRow`, -1 for none); an emptied list is
`off`. `KeyResolver(variant, lists, slots, layout).resolve(id, KeyState)` gives the
popup, the first (what an up or down way that types the first, the focus, the corner, the bubble's corner and TalkBack all read), the
slots and marks, cached per variant and `KeyLists.version`, the state (Shift, a table's roots, the punctuation map,
password, ways, places) mapped on top; an item's commit is the default item's of the same text, else the key's default
symbols' (the nine key 1's are `AsKey` too, through the punctuation map as the comma's). `KeyOutput.of(item)` → `KeyOutput.toKeyAction()` (app, `KeyOutputs.kt`) is the one commit path
for `PopupKeyboardUi` and `KeySwipes`. `KeyListsCache` (app) reads `key_lists`; `PrefsMigration`'s
`migrateKeyLists` (`key_lists_migration`, pure) makes it once from 0.5's `popup_overrides` and
`t9_symbols` when it is missing or has no `@n` head (or beta3's `@1`, no longer upgraded: migrated over), through `@1` to `@2` (`key_lists_migration::upgrade`:
九键's symbols put under its row as the editor shows it, by the user's 按键字母, the first 16 items kept in list order; its first its default's;
`KeyLists.needsMigration`: a later version's `@4` is kept as it is, read as no lists, never migrated over), leaving the old keys for a downgrade (not in `PrefsMigration.RETIRED`: a 0.5 backup may still bring them); `key_lists` is a
plain `string` (not `hidden`, or a backup's import would reset it and the old keys come back) and is copied to device
encrypted storage, where before the first unlock the cache migrates the old keys in memory. The settings' editor
(按键字符和快捷键, eight keyboards' cards over one card of the picked board's keys, the 九键 one replacing 0.5's 按键长按) draws the current theme's layouts,
starts a key from the resolver (`SceneBoard.resolver` with the variant given: `semicolon = true`, the user's 按键字母,
so 18 键's L shows its `:`), every item moved, deleted and made the first alike. What the page's own actions make of the settings
(预设, 翻转上下滑, 多选's, a key's 确定 and 恢复, 全部恢复默认, 撤销; refused past what a backup restores) is `youmo-board`'s
`swipe_editor` on all three: Android's through `RustKeyPage`, given the settings as stored each time, writing those that changed. A long press is edited where it pops up (`MenuStage`, HarmonyOS's `MenuStage.ets`, the iPhone's `MenuStage.swift`):
its rows laid out by the keyboard's own popup over the key on the ordinary upright board, drawn pale. What an action does is
`youmo-board`'s `menu_editor` on all three (Android through `RustListEditor`): it keeps the places seen and works back the order to
store that pops up so, so a swap or a step moves the two alone; letters and digits (the row under the finger) and symbols do not
change places. `columns`, then `place` with the key width the engine gives, before the items are read: an addition settles there and
may reorder them. A scroll list keeps its own order in a column (`ListEditing::Scroll`). The symbol picker's cells keep a built-in long press, outside the model.
What the page says besides the keys is the same on the three platforms. A tab of 乱序17's own keys stands while 双拼 is on with
that scheme, 笔画's while it is added, then one of each user layout typed on: their keys are named apart from the 26 and the
nine keys', which are edited on tabs of their own (iPhone: ffi-ios `own_boards`, `layouts_typed_on`, given to `SwipeEditor`). A
swipe up or down that a key has no room for is told, under the keys and in the key's dialog: every keyboard the input methods
show is built upright and turned as the keyboard builds it, off the main thread, and the scene's `MarkFate`s are read
(`SwipeFates` on Android; HarmonyOS's `KeySwipes.ets`; iPhone's `SwipeFates.swift` with `ThemeDrawing.fates`, the rule in
youmo-board's `swipe_fates`). Told of are the ways the user set alone (`SwipeSlots::is_set`; else a table's
roots would have a line for every key), none that is off or placed 无, and nothing where a scene was not made. What goes into
the keyboard's env (roots, compact, key style, places, 单手's side) has to go into the page's too, or the page says another thing than the
keys show. 使用变量's help, 插入变量, 现在打出 and what is not filled in, is one part under any field (`TextVariableHelp`, Kotlin and
Swift): the table and the mistakes are the engine's `TextVariables`, only the words for each variable are the platform's, in
the table's order.

What the keyboard shows of variables is kept current (N67): corners and labels, the popup under a finger, a swipe's bubble, the
scroll column, the bar's and the expanded candidates, quick input's list, the hardware keyboard's window, 现在打出. When a turn is due
and which shown texts it changes is `youmo-board`'s `LiveTexts` (`live_texts.rs`) on all three: a place says what it shows
(`show`), a template with `second` turns each second, any other variable each minute, `$$` or an unknown name never. A platform
keeps one one-shot timer and sets it again as it goes off (Android `LiveVariables.kt`, HarmonyOS `LiveVariables.ets`, iPhone
`LiveVariables.swift`; `wakeups` and `waits` are for the tests), because a timer that runs with no variable in sight, or while the
keyboard is hidden, costs battery for nothing. A turn redraws the texts that differ and moves nothing: a cell keeps its width until
the next key and the text narrows into it, a popup its count, order and what is picked (the pencil, or nothing off the key), a column its place, or a finger on its way down picks another
one than it saw. It says nothing to a screen reader; what is under the finger is read as at that moment. Whatever is picked is filled
in again from its template then, never read off the screen. The page's own drawn keyboard (按键字符和快捷键) does not turn. What
changes together: a new place that shows a template tells `LiveTexts`, stops telling as it goes out of sight, and fills in at the
pick. Tests: `live_texts.rs`, `board/tests/live_variables.rs`, `VariablesKeptCurrentUatTest`, HarmonyOS's `Variables.test.ets`,
`VariablesHarnessTests.swift`.

The scroll lists (the nine keys' and the number pads' left column, five categories of keyboard-scene's `ScrollDefaults`: `nine`, `nine-english`, `number`, `url`, `email`; 0.7.0's `phone` and `datetime`, merged into `number` in 0.7.1 (071-plan M4), are dropped as read, a backup's too: `ScrollDefaults.MERGED`) are the user's in `scroll_lists`, read and written by ime-core's `ScrollListStore`: `@1`, then a line a category, `id\t<t|r|c|v>|item\t…` (`t` a text, `r` one 不转中文标点, `c` a `KeyCommand`'s key, `v` a text of variables, and the head is `@2` while there is any, `@1` again without: 0.8.0 reads `@2` as a later version's, its defaults, never written over), at most 24 items, a text 16 code points (of variables 64), a command whole; a category equal to its default, empty or unreadable is no line (the default), an unknown command kept as it is and written back, a later head (`@3`) read as no lists and never written over (the editor read only).

Kept out of `key_lists`: a layout may name a key `scroll/x`, an older version rewrites all of `key_lists` (16 items) on any long press edit, and a `UserList`'s items are bare texts, a command and a text of its name one item. Like `key_lists` a plain `string`, not `hidden`, so a backup brings it; 0.6.2 never reads it.

Its editor is 按键字符和快捷键's 滑动列 card (`ScrollListsCard`, before 功能键; not a page of `KeyShortcutPages`, so presets, flip, multi-select and undo never reach it), the same `chars()` and `PopupEditor` with no first, items dragged (`View.startDragAndDrop`; a long press's are never), commands added and drawn as their icons (an editor item `\u0000`+key, `ScrollListStore.editorItem`), 不转中文标点 on `nine` and `nine-english` alone, 使用变量 on all five; saved by itself, no undo step; 全部恢复默认 resets it too, and that step alone records it (`Snapshot.scroll`), so its undo brings the lists back (voided once they change after).

In `syncToDeviceEncryptedStorage`'s list and followed there on every change (`AppPrefs.followKeyboardEditsInDeviceEncryptedStorage`, the keyboard's menu writing it with no settings page to stop): before the first unlock the column reads that copy and its menu is all disabled, a write there being lost to the next sync. `SettingsRoute.ScrollList(id)` opens a category's editor, a launch route for the five ids alone (`AppUtil.isLaunchRoute`, `launchMainToScrollList`).

Every key has two slots, up and down, and a character key two more, left and right (`SwipeWay`; `SwipeSlots.typesAChar` and no function key, the comma and stop not; lines `key.left`, `key.right` under the same `@1` head, which 0.7.2 skips)
(060-swipe-slots; `SwipeSlots` in ime-core, `KeyDef.shortcut` naming the key, `fn/<name>` a function
key; stored in `key_swipes` as `@1\t<first-up|first-down>` then a line a slot over `SwipeSlotPreset`'s),
each the long press's first, a command, 按键 (`press_<letter>`, `press_u003b` and the like: another key's tap, code and all, `SwipeSlot.Press`; no key shared with the nine keys offers it), a text or nothing (left and right empty in every preset). A character a swipe or a long press picks is sent with `KeyState.Picked` (iOS and HarmonyOS name it `picked:`): while typing, letters, digits and marks go in after the first candidate, no code and no pick, but 注音's symbols and tones (`Typist`'s rule; English as before); 滑动方向 (`SwipeWaysRow`, one multi-select over `swipe_up`, `swipe_down`, `swipe_left`, `swipe_right`, the last two off by default)
switches a way on or off; 滑行输入 picked in 在键上划 takes left and right (`KeySwipe.Ways.effective`, by the setting, not the keyboard shown). 0.5's 滑动 (`SwipeLayers`), `key_shortcuts` and the two places are migrated
once (the board crate's `swipe_slots`, from `PrefsMigration`; an upgrade keeps 0.5's default, shortcuts up; where the Rust library does not load
they wait for a start that does, nothing stored over them meanwhile).
`KeySwipe` (the board crate's `key_swipe.rs`, through `RustKeySwipes`) decides the lift: an empty slot, a first with no character, or a way off, is a
tap; swiped past and back, a cancel. A tap that slides off its key, swipes on or off: a key that types
(`SwipeSlots.typesAChar`: not 笔画's `stroke/0`, as the nine keys' `fn/zero` it stands for; its 3×3 as `t9/1–9`) is still the key pressed until the finger has been a key from where it came down
(`KeyGestureRecognizer` is the board crate's `recognizer.rs`, through `RustKeyGesture`: `cancelDistanceKeys`, 1 from `KeySwipes.attach`, in the key's width across and height
down, each finger from its own down point; the lift's own point counts as a move, `KeyGestureRecognizer.liftAt`),
its place the down point. That far with no swipe step to type instead (or both ways off,
`KeyGestureRecognizer.swipesOff`) it is `tapGone`: the key shown pressed no more, its bubble dismissed, both back
with a step reached after (`press_again`, `KeySwipes.bubble`), and kept while another finger is down on the key. A
function key (and a key of no name) slid off, or pressed on its cell and lifted off it, is taken back. Function
keys (space, backspace …) reach their own up and down slots, nothing there leaving them as they were;
the way slid, the axis, the steps, whether it slid a step (`swipe_repeated`: space, backspace) and whether a listener took the gesture
(`consumed`: a swipe's text, a long press), either of which leaves no tap at the lift,
are each finger's own (`Finger` in `recognizer.rs`: two thumbs on one wide key are two taps, with the swipes across on too, and one that swipes
leaves the other's tap); only a long press's popup takes every finger on the key, one down later too (`under_popup`), so none types under it;
space and backspace lock a touch to one axis (`KeyGestureRecognizer.axisLock`); in a multi-line field the
space slid sideways then moves a line a vertical step (`KeyGestureRecognizer.crossStepY`, `SpaceCursor`,
060-space-2d): not while composing, and no Up at the field's very start nor Down at its end, so focus never
leaves the field. `KeySwipes` (app)
wires it on every key with a name, by that name (`BaseKeyboard.wire`), buzzes at the threshold, opens the edit menu
(`EditMenuLayout`, `PopupMenuUi.Fixed`) there: up where a notice its size goes (`EditMenuLayout.place`
on `UndoChipPlacement`'s place, which `InputView` hands `PopupComponent.menuRoom`; over the bar where
that is off the view), 粘贴 across from the key, not under the finger (the user, 0.5.1's test build),
picked by how far the finger moves (`PopupFocus`), a notice shown put away or, a failure, hidden till the menu goes (`onMenuShown`, `onMenuGone`,
`UndoChip.covered`/`uncovered`). 选输入法 (`KeyCommand.ChooseInputMethod`) opens the same fixed row
(`PopupComponent.showFixedMenu`), its cells `InputMethodMenu`'s: the enabled list read from
`HostApi.enabledImeCached` (no time to ask the host at the threshold), the current one disabled, where
the globe would go under the finger (`InputMethodMenu.toward`). Where the globe goes (🌐, a swipe's 切输入法, 长按空格
轮换, Ctrl+Shift) is `InputMethodQuickSwitch`'s, one per process (`shared`), over the board crate's `quick_switch`
(`RustQuickSwitch`, KeyPolicyDoor op 29): pressed after 1.5 s it goes back to the one used before (Alt+Tab), within
it on down the list from where it began, past the one gone back to till round at the start, the changes the
presses made told late not taken for other switches (`Burst.pending`); told every change by `HostEvent.InputMethodChanged` (a password field's English as the field's own, `field_put`: not counted, nor when the host tells it again under the next field's flags as the field is left), the one before kept in
`last_other_input_method` (local, not backed up). A password field has one of its own (`forPassword`, `FcitxInputMethodService.quickSwitch`),
its way back the method other fields are on (none told yet where the process starts in a password: the next in the list), kept nowhere; there `service.switchable` adds English to the enabled list for
🌐, the menu, the picker and the hardware keys, whose own memory is not told either. The choice goes on through a restart of
the same field (`PasswordField.goesOn`: emptied by its app it is the same one, but where a view may hold several, as Compose, Flutter and web pages do) and a screen made anew within 2 s of a configuration change (`passwordKept`):
`CapabilityFlag.SameField` with the flags (host.md). iOS and HarmonyOS reach the same through typist's
`InputMethods::switch_quick`. 长按空格 (`space_long_press_behavior`) and 显示语言切换键 (`show_lang_switch_key`) are Android's settings on all
three, by the same names, order and defaults (语音输入, on). What a held space does is the board crate's `hold::SpaceHold`
(`taken`: none where nothing would happen, so the hold is still a tap): a value no version here knows is 语音输入, and 语音输入
where nothing can be said (no pack, a password, an iPhone, whose keyboard has no microphone) is a plain space, the stored
value kept for the phone it came from. The iPhone's page offers the other four. 在当前输入法和第一个输入法之间切换 is typist's
`InputMethods::switch_first`; Android's host does its own (`toggleIme`). The shells only ask and do: HarmonyOS
`KeyboardActs.spaceHeld` (doors `spaceHeld`, `switchFirst`), the iPhone `SceneTouches` (`spaceHeld`, `Typing.switchFirst`).
The microphone on the space is the scene's `holdVoice`, true only where the hold would talk. 🌐 off is the scene's
`langKey` false: the layouts mark the key `when="lang-key"` and the row's flexible keys take its room, a user's layout made
from them alike; a key a user's layout holds without the condition stays. The iPhone keeps 🌐 whatever is set where the
system draws no switch key of its own (`needsInputModeSwitchKey`, `SceneView.needsLangKey`), as the system asks a keyboard
there to always offer a switch; the bar's own switch key to the system's keyboards (`bar.switchKey`) shows there too. Elsewhere the ways that remain are the toolbar's 🌐, 长按空格, the swipes and the app's 输入法 page;
nothing forces one, as on Android. 选择输入法 lists the other apps' keyboards under a line on Android
(`InputMethodPickerDialog`) and HarmonyOS (`ime/OtherKeyboards.ets`: the system's default and those turned on, ours
left out), with 系统输入法设置 at its foot (`common/SystemKeyboards.ets`, the app's page of steps opens the same); an iPhone
app cannot list or choose them, so its foot is the system's own list. HarmonyOS shows 没有输入法可供切换 only for a switch with
nowhere to go, never for a hold. Change a choice: `hold.rs`, `SpaceLongPressBehavior`, `common/Settings.ets` `SPACE_HOLDS`,
`PageTexts.swift`, `search/rows.rs`, platforms.tsv. Tests: `hold::tests`, typist `methods::tests`, `KeyboardActs.test.ets`,
`Boards.test.ets`, `BoardsHarnessTests`, `SpaceLongPressNextImTest`.
滑选 (`KeyCommand.SwipeSelect`) reached there takes the touch
instead: its sideways steps (`SwipeSteps`, the same counting and the same 10 dp threshold the
backspace's selection gets from `KeyGestureRecognizer`) go to `FieldSwipeSelection` (from `CommonKeyActionListener`), over
the `SwipeSelection` (the board crate's, through `RustSwipeSelection`), which begins after what is typed is committed (`afterPendingInput`) and
the editor reported it (`whenSelectionSettled`: `RustEditing.settle`, its time-outs a `MainWake` on the main looper; woken by the report, a fifth of a second at most; the steps meanwhile
kept), reads the field around the selection once (`readAround`, not in a password)
to step a grapheme a step (the read dropped where its cursor is not the tracked one, or is only the
tracked one while a selection predicted is not yet reported), and sets the selection from its anchor (`EditingSession.select`).
Right of what is known to be in the field a step is tried alone, the steps after it kept till the
editor reports it (`reportedSelection`, `selectionSettled`), as one past the end is ignored; one
given up (the finger back off it) or still unreported at the lift is no longer predicted
(`forgetSelection`), one reported by then kept for the next touch's anchor. Slid up or down after its first sideways step, the free end moves a screen line a vertical step (the
space's `CrossSteps` and the board's `Thresholds::line`, gated by `SpaceCursor.vertical` as the space's): the editor
moves it itself, `FcitxInputMethodService.extendLine` sending shift+DPAD (`sendShifted`) through the
space's `sendLine` (its reads, `SpaceCursor.sendable`/`toEdge`, `LineRush`), the selection first set
from the anchor (`EditingSession.selectFrom`) where the free end is the left one and no line is on its
way. At the field's first or last line the selection goes from the anchor to the field's start or end
(`moveToFieldEdge`). Each report not predicted (`unpredictedSelection`) is a line landed
(`SwipeSelection.lineLanded`): the free end where the report has it, the anchor kept (a report of the
selection as it is, the free end not moved, is not one; one not keeping the anchor stops the waiting),
the field read anew around it past what was read; the sideways steps meanwhile wait and go on from
there. None within 300 ms (`SwipeSelection.LINES_WAIT_MS`, its `linesWakeAt` a `MainWake`: an editor ignoring shift+arrow) and the steps go on from
where the end was, the line not moved (no newline fallback), a later report still taken while the
touch lasts and for 300 ms after it ends (lifted or cancelled: `linesAfterTouch`, then
`SwipeSelection.linesForgotten`); from then on a report is the editor's own. Lifted, a
selection a line left the other way round is set in order. Any other key action
or another field (not the same one restarted, `sameField`) cancels it (a second finger); the lift (`EndSwipeSelectAction`) leaves the
selection, the steps moved before it began still taken as it begins. A
shortcut named in the key's bubble (`PopupAction.PreviewUpdateAction.words`) is fitted by
`PreviewLabel`: a function key's size scaled as the keys' text (a letter's too, `engine/Popups.SYMBOL_DP`),
characters counted and cut as seen (`BreakIterator` graphemes: a flag, a family, an accent are one), a bubble five of them wide, smaller
to a least, then cut with an ellipsis; `KeyShortcutRunner` runs a shortcut after what is
typed is in, the field's edits as `EditPlan` steps. 重复上屏 (`KeyCommand.RepeatCommit`) types what last went into a field again: every commit is told to the board crate's `LastCommit` with its voice talk and whether it is hidden (a password's, a private field's, a terminal's, a clip's shown as dots), kept in memory till the keyboard is put away, and typed as a key's text, so a pair has the cursor inside; several lines are not repeated into a terminal, as they are not pasted there (`runsLines`). 光标左移…下移 (`CursorLeft`…`CursorDown`) are the toolbar's and the editing panel's arrows: outside a terminal none is sent at the field's edge, where the app would move the focus (`moveCharacter`, `moveLine`). 选中至文首 / 选中至文尾 (`KeyCommand.SelectToStart`, `SelectToEnd`) send |< >|'s key with Ctrl and Shift, so the editor finds the edge and no length is read; a selection is first collapsed onto its end farther from that edge (`select_to_edge`), as Shift extends from the anchor. A raw-key field is sent nothing and told `cannot_select_here` on the notice bar: a terminal reads Shift+Home as `ESC[1;2H`, selecting nothing. 清除 (`EditPlan.clear`: what is typed, else the
selection, else all before the cursor, else all after) is kept in memory (`ClearedText`, under the EditorInfo input started with, by identity, forgotten as
input starts in another field or finishes; at most 16) with the runs of deletions (`ClearedText.deleting`:
Backspace pressed, held, the panel's, or the backspace swipe's selection deleted, one after another,
from `handleBackspaceKey`, `sendBackspaceKey`, `deleteSelection`; not in a sensitive field nor a
`TYPE_NULL` one). A run's first deletion reads the field (1000 before, 64 after; one round trip,
`getSurroundingText`, from API 31, its offset telling whether the text before is all there is, else
each side and the cursor tracked: `ClearedText.Read.whole`), the rest only counted: a key event takes what the editor calls a character, so what a run took is told when it is
put back, from what is left (`ClearedText.settled`: all of it read, by its length; cut short, the one
place its end meets, each press a code point at least and a character, `BreakIterator`'s, at most;
what follows the cursor unchanged); a selection's deletion in a run reads again and settles it so
far. Whatever else changes the field ends a run and drops the last run and all kept before it, a
clear since kept (`edited`) unless it read short (`Cleared.whole` false: it cannot tell text typed before the cursor, so it goes like a run): the service's editor is a `WatchedEditor` (commits, compositions,
selections, deletions, but a Backspace's or the swipe's own and the 复制 shortcut's, made `quietly`),
and Enter, the arrows, key events sent, the context menu (`changing`), a hardware key, another input
method (not the same one focused again as the screen turns), a preedit shown on the bar tell it too.
A tap on the field the editor tells (`onViewClicked`, not a WebView's or Compose's) closes the run
(`moved`): the next deletion starts another, the last still put back where the field reads as it
left it. An empty pair Backspace takes whole changes what follows the cursor: that run is never put back. 恢复 putting the last clear or run
back first while the field reads as each left it and nothing is typed (a clear that read short
(an app giving less before the cursor than asked) matched by the selection and what is after the
cursor alone, and put back at the cursor, not the field's start; a run's text before the
cursor, where it was; pinyin never reaching the field, a clear of what is typed drops those before it;
a Backspace after one put back starts a run of its own); what was typed is dropped and typed
again by `HostCore.clearTyped`/`retype` (the router's log of the keys since nothing was typed: plain
keys alone, a pick, a key's pick (a digit, space: `Snapshot.picked`) or a candidate's action ending it,
as sent again by its index it could land on another word), on the keyboard it was typed with alone
(`Retyping.keyboard`, the app's `KeyShortcutRunner.keyboardOf`: `ImKeyboards.typedWith`, the
layout shown and 双拼's scheme; another's keys' codes go to a session of their own). A selection the
editor's report lags is cleared, not kept. A field kept from learning (`PasswordOrSensitive`) is cleared with nothing kept;
an app's own `restartInput` is another input, its clears forgotten. The
marks on a key are placed by `KeyMarks` in slots of its face (`KeyMarks.Slot`: the corners, the edges' middles, under the
label), on the keyboard and on 按键字符和快捷键's keys (`KeyCaps`) alike:
滑动图标位置's four settings, one a way, with one list of places (`KeyMarkPosition`, `KeyMarks.At`: 右上 右下 左上 左下 顶部 底部 左侧 右侧 不显示 (左侧 and 右侧, the edges' middles, drawn by the Rust scene alone, as none by keyboard-scene's); 顶部 added in 0.6.1: the top edge's middle for a symbol and a shortcut alike, the label not moved; on low keys a corner as 底部 is (底部 the first of 右上 右下 左上 左下 the other's is not, 顶部 of 右上 左上 右下 左下: `KeyMarks.lowOrder`), a 顶部 and a 底部 there each its own edge's right corner, a character key's and a function key's alike, `KeyMarks.onKeys`. Stored by name: a build before 0.6.1 reads 「Top」 as unknown, the default): up (`AppPrefs.keyboard.swipeUpPosition`, key `swipe_up_position`, top right; once the setting 上滑图标位置), down (`swipeDownPosition`, top left; once 下滑图标位置), left (`swipe_left_position`, 左侧) and right (`swipe_right_position`, 右侧), each way's slot drawn at its own (`SceneMarks.settings`, keyboard-scene's `Content.charSlots`: a first as the corner symbol, a command an icon or its name (显示成文字, below), a text its first two graphemes and 「…」, `KeyMarkText` (a first too: one rule, `SceneMarks.symbol`, the whole typed and said; a 0.5 backup's long presses drew whole over the next keys till R24); a way off draws nothing).

A command set 显示成文字 (`SwipeSlot.Command.asText`) is drawn as its short name, `KeyShortcutLooks.mark` passed in as `KeyState.commandTexts` (`KeyShortcutLooks.markTexts`, one map a language, the last few kept: KeyState is compared on every resolve, and the keyboard and the settings may ask in two languages in turn), drawn as a text is (squeezed to a share of the cell; `Drawn.markAt` squeezes it a hair more where the snapped cell's squeeze comes out wider than the place settled on the loose one, else it met the symbol beside it), `MarkContent.Text.sign` its own icon where the name has no room or would be squeezed under 0.65 of itself (`Content.LEAST_NAME_SQUEEZE`; measured on a 393 dp phone: 「输入法」 0.68 docked, 0.59 floating, 「Paste」 0.80 docked, 0.63 one-handed; 紧凑 「输入法」 0.74 at 0.9 the size (its text scale), landscape 紧凑 0.96, the mark class shrunk on none of them, so the floor is on the width alone; a text the user set is squeezed any amount, as before), then left out; a command with no name in the language keeps its icon (English's strokes: a lone Latin letter in a corner reads as the key's own).
It is stored as a line of its own after the command's, `full/c.down.look<TAB>text`, which 0.6.3 skips (it reads only names ending in .up or .down) and so draws the command's icon.
The editor's box is greyed while no command is chosen, so nothing under it moves, and for a command with no name in the language; 070-swipe-text.

An alias for it, 显示为 under the box (`SwipeSlot.label`, `SwipeSlot.labelOf`: blank is none, clipped to a text slot's 200; its field always there, greyed unless ticked, its hint the short name), and for a text slot too under its field (its own field, so no alias crosses kinds; hint what the key draws now); drawn as a short name is (`MarkContent.Text.named`: whole, squeezed down to 65 %), then `KeyMarkText`'s two graphemes and 「…」 (one and 「…」 for two), then the command's icon or the text's sign (`SceneMarks.of`), not filling in variables; the bubble and the screen reader still say the command's name or the whole text; stored on a line apart again, `full/c.down.label<TAB>`escaped text, so a build knowing `.look` alone draws the short name, 0.6.3 the icon, and older builds a text's first two; 070-cmd-label.


A function key's two each at its own way's place too (`Content.functionSlots`, `KeyMarks.placeFunction`; two in one place, an unsettled import only, read as `KeyMarks.settled`: the up one yields). Till beta2 both were at the place of the way that is not the first's, the down one mirrored: a 下滑 右下 drew ⌫'s 恢复 top right and 清除 bottom right. 底部 is a shortcut's bottom edge middle, a symbol's under the letter; on landscape's and 紧凑's low keys (`KeyMarks.onKeys`) a way's 底部 is the first of 右上 右下 左上 左下 (`LowOrder`) the other way's place is not, whatever its mark (till beta2 the symbol's and the shortcut's went by different orders).

A mark with no room in its slot is not moved to another corner (S4e): it is drawn smaller, else left out (above).

滑动图标位置's page (`SwipeMarkPlacesFragment`, its `SwipePlacesView` a big key) holds the four places (`swipe_left_position` 左侧 and `swipe_right_position` 右侧 too) and never lets two ways on share one but 不显示 (Rust `key_marks::mark_places` through `RustKeySettings.markPlaces`: a place another way on holds greyed and named; a way off holds none); a left or right mark meeting another way's place (an import) is not drawn; two stored in one place (an import, a backup) are read apart by `KeyMarks.settled`, the up (上滑) way's mark yielding top for bottom on its side, 底部 to top right (`swipeSpots()` is what every key and preview reads), and stored so at the next start (`AppPrefs.dropRetired` → `settleMarkPositions`).

All four are in `KeyboardRebuilds.remakeKeyboardsPrefs`: the keyboards (the bar's number row too) are made anew as any changes (`KeyMarksUatTest.eitherChangedTheKeyboardIsMadeAnew`). (0.5.1's testers saw the symbols pushed bottom right, then the shortcuts there after 滑动 changed ways: placement followed the swipe; `KeyMarksUatTest` holds the first open to what any setting change leaves, `KeyMarksTest` every combination.)

我的双拼方案 (`ShuangpinSchemesFragment`, HarmonyOS `pages/Schemes.ets`, iOS `SchemesView`) draws what `board`'s `scheme_page`
says, through each platform's scheme door: rows, key maps, what a file says before it is taken, what an import would replace.
The words of errors and notes are Rust's (Android says in its own language only what an import would replace or repeats). One in use
is deleted after 小鹤 is chosen: the rows add a ready-made one again while the setting names it. `.youmosp` opens there from another app on every platform (`opened_file`), asked about before anything is kept.
A layout's `{sp-keys:qw}` and `{sp-hint:q}` read `Texts.other["sp-hint:q"]`, which each keyboard fills from
`scheme_page::key_hints` while 双拼 is typed; both scene engines compose the second line (`Expand.spKeys`, `expand::sp_keys`).
A layout that does not read is told by its `min-app` first where that is newer (`laterBuild`, `later_build`): 0.8.0 calls
`{sp-keys}` a mistake. The web preview has no typing engine: its table (`SP_KEYS` of layout-maker.js) is held to it by a test of `board`.
中文键盘字母大小写 (`AppPrefs.keyboard.letterCase`, key `letter_case`, `LetterCaseChoice`: 总是小写 / 跟随 Shift / 总是大写, default 跟随 Shift) cases a Chinese input method's letter faces and press bubbles only; what is typed and Shift are untouched. The decision is keyboard-scene's pure `LetterCaseRule` (`forIme`: English always follows Shift, its case being what it types; `upper`: the setting, Shift's state, `shiftless` for 九键 and 14/18 键, which show capitals following Shift; `keepUppercase`, which the app always passes false). The keyboards pass it as `Texts.letterCase`; `Expand` reads it in `{case:x}`, `{nine-letters:N}` and `{group:qw}` (k14/k18's group faces); a key's screen reader text is the label as 跟随 Shift shows it, so it reads the same whichever is chosen. `TextKeyboard`/`GroupedKeyboard`/`T9Keyboard` case their bubbles by the same rule; `KeyCaps.board` (`SceneKeyCell.Board.letterCase`) and the 九键 letters page show it too. A table's letter with no root (`{root:x}` empty in `Texts.other`) falls back to `{case:x}`. In `remakeKeyboardsPrefs`. Held by `LetterCaseRuleTest`, `ExpandTest`, `LetterCaseScreenshotTest`.
五笔's 全部字根 leaves the letters' shortcuts unmarked (`TextKeyboard.charShortcutMarks`: its roots start in the top left corner), shown as 键名 at 紧凑 though (`TableKeyboard.atHeight`, HarmonyOS's and iOS's `Typist::table_board(compact)`, the setting kept); at 键盘高度 紧凑 (`is_compact`, `keyboard_sizes.rs`, read as the keys
are made by `keyboardCompact()`) the symbol never under the letter, the shortcuts drawn as anywhere, smaller, and the keys' text 0.9 (`KeyTextScale`, the smaller of it and floating's, times a resized floating keyboard's `resize`; 大千's symbols 0.9 again, its layout's `compact-text-scale`, cut off on a 360 dp phone otherwise). The service
makes the keys anew only when a height change crosses into or out of 紧凑 (`compactBuilt`; a keyboard style's change
only where it changes the style built, `KeyboardRebuilds.keyboardStyleListener`, `ViewRebuild.STYLE`); the theme page's preview does the same in `recalculateSize`.

A key's glyph (label, icon) and its marks (shortcut icons and texts, a letter's symbol; a text of one grapheme cluster (`clusterEnds`: ❤️ with its VS16, a flag, a ZWJ emoji, a letter and its combining marks) is drawn in the symbol's look and class, left out with the symbols, its text's look the first step down, `Content.marks`, `SceneBuilder.roomless`) keep apart only where their ink meets (an app icon's ink is its paths' bounds, not its square: `Icons.INK`, each drawable's, held to it by the app's `SceneIconsTest.eachIconsInkIsItsDrawablesPaths`; one the theme draws its own of, its whole square, `Content.themed`; so the number pad's ⌫, 18 of its 24 units down, draws 清除 at 顶部 and 恢复 at 底部 over and under it at 矮), worked out by the scene engine as it builds a key's content (`KeyMarkYield`, run from `Content`; 060-render-p2 S4e):

- one size for each class of glyph across a keyboard, no mark moved to another corner;
- a glyph that may move (an icon or a name, not a main character) stepping only straight away from the marks kept when all are on that side of it, never past them (`KeyMarkYield.clearOf`: the number pad's ⌫ at 矮 was shoved 17 dp aside between 清除 at 顶部 and 恢复 at 底部);
- a text that does not fit as the app gives it (two characters and 「…」) drawn a step down on that key alone, at its class's size (one at an edge's middle stepped down too until it fits between the corner marks on its edge, `Content.MIDDLE_GAP_DP`, 1 dp, from each, the corner marks not moved for it: review 061-small S6), its key then asking nothing of the mark classes (`MarkContent.Text.ladder`: its first character and 「…」, then `Icons.SHORT_TEXT`, a two-line icon drawn as the shortcut icons are, its ink the two lines, not its square: a text is here; `SceneBuilder.roomless`, `Member.shortened`; 0.6.0-beta2: the owner's 「现在怎么样了」 on j);
- a mark that cannot fit at its least size left out (one let go for a set way's mark that the glyph then leaves out comes back where it meets nothing kept, `KeyMarkYield.letBack`, else neither was drawn: a's 全选 drawn as text over its @ on the floating keyboard; on the board and again after a theme moves the glyph, `KeyMarkYield.again`; also one the glyph left out first where it met both, the user's going last; a built-in mark let go for another built-in one stays out, so a keyboard with none of the user's is drawn as it was: `BuiltInMarksAsBeforeTest` holds every board, form and pair of places to hashes recorded before 070-swipe-text, re-recorded with the snapshots; a mark wider than its key's face counts as not fitting: a long first the user set, a 0.5 backup's 「5%葡萄糖注射液100ml」, drawn over the next keys till R24; `KeyMarkYield.cornersIn`, `LongMarksStayOnTheirKeyTest`; a built-in one before one the user set, `MarkSettings.user` / `KeyMarkYield.Mark.user`; then the most expendable first: a function key's down shortcut, a shortcut; a symbol last);
- a mark is kept from the glyph by the gap less half a px (`FIT_SLACK`, L62/L65/L72: as L77's half px, too little to see), everywhere, so none jumps where it stops fitting.

`KeyMarksEverywhereUatTest` measures every key of every keyboard (standard, 紧凑, floating, one-handed, landscape; every pair of places the settings allow) for nothing drawn over anything else and prints what was left out; the sweep leaves out no corner symbol (it prints "left out (0)", asserted; with every command's way drawn as its name, a symbol may give way to a name, a set way's mark: at most 206 upright, as measured, none turned, and no name squeezed under 0.65; 060-pending-decisions S4e recorded 22 corner symbols with 紧凑, one-handed and the symbol at 左下, 右下 or 底部 before `FIT_SLACK` and later changes); at nominal height 大千 with 下滑 at 底部 leaves out some preset shortcut icons (`KeyMarksScreenshotTest` zhuyin_full_TopRight_Bottom).

The icon 8 dp at 紧凑. `KeyCaps`' caps are scenes and yield as every scene key does (below, S6). 注音 keyboards name their keys `zyfull/<QWERTY letter>` and
`zy9/1`…`zy9/11`, the groups by their place (`KeyShortcuts.charKey`; the tones and 注音九键's slot none, as 九键's 1). What each punctuation key types (。 or . by the punctuation mode) is the host's (`HostCore.startPunctuationKeys`), kept from the last run in `filesDir/punctuation-start-keys` (`PunctuationStartKeys`, written by the host as it changes, read on a thread of its own at the service's `onCreate`) so the keys show it before the host is up (060-render-p2 S7a); `PunctuationComponent.known` says whether it is known. None kept (a first install, the host not up yet): `KeyboardWindow` holds a punctuation key's tap back (not typed, its bubble not shown) and buzzes once. A long press's keys (`PopupKeyboardUi`, `PopupMenuUi`) are one small size whatever the
key (the scene crate's `Popups`: `KEY_MIN_WIDTH_DP`, `KEY_HEIGHT_DP`, `LIFT_DP`; as wide as the key pressed, 九键's 7 filled the screen; over a key across rows' top row, `KeyNode.head`, not its whole height: `KeyHandle.previewBounds`),
floating above it, the bubble gone; the finger picks by how far it moved since they opened, not
where it is (`PopupFocus` in ime-core: 0.6 of a key a step, held past a row's ends, an empty slot's
nearest key, a little hysteresis, only down off the key cancelling). Every layout's keys are laid as the full keyboard's (060-edge-popup, 用户 2026-11-10): the key's own (`PopupKeyboardUi`'s `inRow`, the 14/18 键 corner or 九键 digit; the first otherwise) on the column nearest under the finger, the rest as listed (`popup_focus::own_first`) right, left, right … round it (the board crate's `popup_layout.rs`), so by the screen's edge the key's own is at that end and the finger only slides inward; each new key a buzz under 按键振动
(`InputFeedbacks.hapticFeedback`). 微软 双拼 gets a `;` key right of L (the board crate's `semicolon_key`, `letter_keys.rs`, which `TextKeyboard.showSemicolonKey` asks through
`RustKeyRules.semicolonKey`); the split halves have none for them, the row's other keys widen to fill,
and `;` comes from l's long press, there 按键's press of it, so the scheme reads ing (`KeyboardVariant.split_semicolon`, which each
platform sets for a board in halves; not `semicolon`, set for whole boards too, where a key pressing `;` hides the `;` key). A list of the user's
types the character, a list's items being what they made them.
Over a long press's list a strip half a key high has a pencil that opens the key's editor in the app, as 编辑这一列… does for
a column (what is being typed stays as it is there). It is the engine's: `popup_layout.rs` puts it on (`PopupKeysLayout::pencil`: `[EDIT]`
alone in the top one of `Placed.rows`, the list where it was without it, none where the strip has no room), `popup_focus.rs` picks
it with the finger on or over the strip as drawn and one whole key over the top row (`PENCIL`; a step is 0.6, and neither a flick up nor a finger
brought onto a character as drawn, further than its step, may leave the app being typed in), wherever across, and
`engine/popups.rs` draws it (`popup/edit`, the icon `edit`). Which keys have it is `shortcut_pages::edits_list` (the page's: not Return, not the space bar),
and where it opens `place_of`; the settings' own preview (`menu_editor.rs`) asks for none. Android: `KeyListPencil.kt`
(also not before the first unlock nor over a later version's `key_lists`), `KeyAction.EditListAction`, `AppUtil.launchMainToKeyList`,
`SettingsRoute.KeyList`, which `PopupOverridesFragment` opens once; HarmonyOS: `KeyboardActs.listEdited`/`editList`, `PanelAsk.list`,
`KeySwipes.openAsked`. TalkBack and HarmonyOS's reader get it as an action of the key. iPhone has none: a keyboard may open no app
(App Review 4.4.1). A change of the rule changes all of these and docs/keyboard.md. Tested by `popup_open.rs`, `edited_from_the_keyboard.rs`,
`scene/tests/popups.rs`, `KeyListPencilTest` and HarmonyOS's `KeysHarness` (KB-550, AX-45). A table's letters keyboard is told by the engine
(`EngineState.tableKeyboard`, ime-core's `TableKeyboard`, set in `EngineBridge.followed` after each
answer and context, not for an input method latched unloadable; its code keys once its session is made,
the roots and 拼 key from the settings alone): a code key of its own that no letter types (`RustKeyRules.tableExtra`: 二笔's `;` in that slot, 仓颉's `*` in the
`*` one next to it; a corner or swipe that types the mark is no code and hides nothing, a key set to 按键 `;`/`*` does; split, the same slots after L in the right half, the
gap between the halves filling what is left, so that half is six keys while one shows), its roots over the letters (`label`, the letter in
the corner; 仓颉's by default, 五笔's 键名 or all its roots as its page says) and on a long press, in
the key's bubble kept inside the keyboard (`rootsOf`), and its 拼 key (shown dark while `lookingUp`) in Shift's place, sending `Keyboard.LOOKUP`. While a code is typed
(`ReturnKeyAppearance.composing`) 确定 (Return's action) stands in Return's place.
While pinyin or 双拼 is typed, or 五笔 or 五笔拼音 with 整句连打 on (the board crate's `shift_separates`, `letter_keys.rs`: the keyboard's input method's own answer in
`EngineState.syllables`, as the nine keys' 1) 分词 stands in Shift's place: qwerty.xml's `apostrophe` key (the 14 keys'
label, reading and `separator` swipes, sending `'`), `TextBoardState.separating`; `TextKeyboard.showSeparator` asks a
scene only when that flips. While the letters are written on (手写) Shift stays, as a stroke may start there: `shift_separates` is not told of typing, and `table_extra` gives a table no `apostrophe`. The scene's `ime` and `composing` of this
on HarmonyOS and iPhone are one function's, youmo-board's `drawn::drawn`. 分词's own `'` (`TextKeyboard.pressed`: the `apostrophe` key's tap, told from then on by identity; a theme's plain `'` key types as any key, Shift once used up) is sent untouched, Shift's
state neither used nor changed, and nothing is sent once nothing is typed any more (`HostKeyAction.whileTyping`: a finger keeps the key it went down on,
SceneTouch's Pointer, and another's space may have ended the typing), so typing done Shift is back as it was left. A tap that went down on Shift before the swap and is
lifted on 分词 is 分词's too, only where the scene shows the `apostrophe` key: a theme's or user's qwerty without it keeps
its Shift Shift (drawn, read, tapped, locked and swiped as ever). 快速输入 run from a shortcut or menu
(`KeyShortcutRunner`) commits what is typed first, as 符's long press does, so its keyword never starts on pinyin.
快速输入 shown as a list (`QuickPhraseListWindow`; iOS's and HarmonyOS's `QuickListPanel`) has a row of folder tabs
where the user's entries are in more than one folder: the host's `quick_list_folders` (none while a key is typed) and
`quick_list_rows(folder)`, the candidates of a folder's entries and ＋添加, which a tap and a long press go by. ＋添加 in a
folder opens the editor in it, as the settings page's ＋ does (`HostApi.quickListShown`, HarmonyOS's `Typing.quickListFolder`).
Its keywords are typed on letters: while it is on, 注音, 笔画 and 乱序17 show the 26 keys, their own again as it ends (`KeyboardWindow.quickInputStandIn`;
HarmonyOS and iOS ask youmo-board's `Layout::in_quick_input`, `quickInputLetters`).
A held entry's menu is `candidate_menu::phrase_lines`, for HarmonyOS and iOS by youmo-kept's `panel::phrase_menu`.

An iPhone's keyboard may not open its app, so nothing there has an editor (`ios/Keyboard/Panels/PhraseActs.swift`): ＋添加
saves the selection, else the pasteboard's text (read by `ClipTake` as 粘贴 reads it, since the newest clip may be older than
the last copy), and 存为快速输入 the clip, by `Phrases::save_text`; 删除 is `Phrases::remove`. Each is one change under the
files' lock (youmo-kept's `Kept::locked`) to what they hold then, the app's page doing the same, and has its 撤销; the open
list is told anew by `Keyboard::phrases_changed`. One saved so has no keyword and must have a note: `mine.mb` keeps no
entry with neither. Without 完全访问 nothing is written and that is said. Tests: `kept/src/phrases.rs`,
`QuickInputHarnessTests`, `PanelsHarnessTests`, `FullAccessHarnessTests`.
The keyboard's height (0.6.1, 061-landscape-height): upright the level's percent of the screen's height; 横屏 four rows
of the level's dp (`KeyboardSizes.heightPx`, `keyboard_sizes.rs`'s `landscape_row_dp`: a phone's 34/41/48/54/59, a large
screen's 48/52/56/60/64, a value between two levels between their rows), a large screen one whose display's short
side is 600 dp or more (`Screen.shortSideDp`, the display's own, not the window's, which below API 35 left a bar out).
The theme's landscape `height` is such a level (the user's Q8). `KeyboardHeightCap` keeps the app 120 dp of the room
over the docked keyboard (its bar, an embedded code row, the bottom padding and a docked handle counted), the keys
giving way, but never under 36 dp a row of the layout's own rows (`KeyboardWindow.rowUnits`: 注音's five), which wins
over the 120 (the user's Q2). The room is `InputView`'s own height less the bar it keeps under the keyboard, from the exact height it is measured to
(`DockedRoom.roomChangedBy`, in `InputView.onMeasure`, so a new view's first frame is its last: a full-screen app hides the
status bar the guess leaves out, and keys grown a frame after the window showed covered a field the app placed by the
keyboard's first height, Bilibili's 弹幕 bar), and before any (the settings' previews) `KeyboardArea.predictedRoom` of the display's height,
its status bar and the input method's navigation bar (`navbarFrameHeight`: 48 dp under gestures), which errs to the
app's side. From API 30 two rules lift that guess: with gestures a bar the window manager measures counts as shown,
whatever config_showNavigationBar says (the emulator's false), and is the frame's height, not apps' thinner strip
(`KeyboardArea.guessOf`); and the way held now, the guess is never under the bar `maximumWindowMetrics` measures at
the bottom (`KeyboardArea.navBelow`: a display landscape at rest keeps it there turned). A large screen's taskbar then
guesses 8 dp over what the input method keeps (apps' 56 dp against its 48), left so: it errs to the app's side and the
height cap is far from binding there. `DockedRoom` works the keys out again where the room moved by more than a dp: in the measure, or after a layout
that changed the view's height or `onApplyWindowInsets` (`post`). The display's numbers are asked of the window manager once a configuration
(`KeyboardArea.display`). Floating takes no room of the app's and keeps 0.6.0's size (`KeyboardArea.floatingBase`, the
percent of the screen either way held) till the user resizes it (`KeyboardArea.floatingSize`).

横屏 (0.6.1, 061-wide-as-landscape) is one answer, keyboard-scene's `ScreenShape.landscape(turned, widthDp)`:
held sideways, or `WIDE_DP` (600) wide or wider either way up (a foldable's inner screen, a tablet upright). Every
portrait-or-landscape setting, the theme's `@landscape` and its landscape cut, the gaps' `vLand`/`hLand`, the bar's
height, the expanded candidates' columns, the low keys' marks (`KeyMarks.onKeys`) and the card's two columns read
it. It is worked out in `KeyboardArea` only: `screen(ctx)`/`landscape(ctx)` from the window's configuration (the
input method's own in the keyboard), and `screensOf` for the display's pair upright and turned (the settings pages'
caps and `SwipeFates`; on a foldable unfolded or a tablet both are 横屏), where the screen held now takes the
configuration's `screenWidthDp` within a dp of the one worked out, so the two agree at 599.5. `displayScreen(ctx)`
is the pair's one held now; `displayContext(ctx)` is a context of its configuration, in which the theme page's preview
makes its keys and bar, so they are 横屏 and split as the keyboard is though the page's window is half a split screen
or upright. A source scan (`LandscapeSourcesTest`) keeps `ORIENTATION_*` and a configuration's `orientation` to
`KeyboardArea`, `ThemeFragment` (the page's own columns) and `DeviceInfo`. A 横屏's height is rows of dp, so a foldable
or a tablet is as high upright as turned. Nothing is kept by orientation: a
fold or unfold remakes the input view as a turn does.

**键盘样式** (061-wide-keyboard-style). Each shape (竖屏, 横屏 as `KeyboardArea.landscape` says: a foldable
unfolded and a tablet are 横屏 either way up) has its own style, 普通 / 分体 / 悬浮 / 单手 (`KeyboardStyle`, ime-core),
and what is under it (`KeyboardStyleUnder`: what turning floating or one-handed off goes back to, so 横屏 split,
floated and docked again is split). `KeyboardStyleState` holds the pair, any of the 16 stored read as one of the 8
that mean something; a shape with no style stored is its default by its width (`KeyboardStyleState.default`:
横屏 `ScreenShape.WIDE_DP` wide or wider splits, as 0.6.0's 屏幕够宽时; else 普通). Stored as four keys,
`keyboard_style_{portrait,landscape}` and their `_under` (`ThemePrefs.StyleKey`: "" is not stored, so a style not
set stays so in the copy before the first unlock and is the default by the width there). `KeyboardStyles` (app)
is the one way in: read by a screen; written by the settings page's two lists (`ManagedPreferenceUi.Choice`, a
list stored nowhere, both keys in one edit) and the keyboard's toggles, which write the shape the view was made
on (`FloatingController.screenBuilt`), not the one there is when they write (a view taken out after a turn).
The service makes the views anew (`ViewRebuild.STYLE`) only where floating or split changes; 普通 ↔ 单手 InputView
slides; `ThemeManager` makes nothing anew for them, and the theme's preview remakes its keys itself. 0.6.0's
分体键盘, 单手模式 and 悬浮键盘 move once (`ThemePrefs.migrateKeyboardStyle`, the table
`KeyboardStyleMigration.from060`, the mark `keyboard_style_migrated` copied before the first unlock too; none of
the three stored, nothing written); their keys stay, for a backup of 0.6.1 brought back into 0.6.0.

Each letter keyboard may have a style of its own, 普通 or 分体, each shape (`board_styles`, a line a board and shape,
`landscape SPLIT nine`; a board not named follows): the rule is the board crate's `board_styles` alone, asked by the
layout id a keyboard is drawn with, a user's layout by its own id and never its base's, one that does not read by its
base's. 悬浮 and 单手 stay one for all. `KeyboardWindow.styleBoard` is the letter keyboard shown or under a panel, so a
panel goes as the keys it came from; a change of keyboard moves and sizes the same InputView in place, and only another
set of splits among the settings (`KeyboardStyles.madeWith`) makes a new one. `BoardStylesFragment` lists the boards.
0.8.0 does not know the key and leaves it. The iPhone's page is `BoardStylesView`, listed by the board crate's
`layout_page::style_boards`. A layout deleted keeps its line for when it is imported
again, and offers nothing meanwhile; no bound on them, as a backup takes 128 KB, some 800 layouts' both shapes. Whether a split leaves
the letters in place or docks them is `KeyboardStyles.inPlace`: a user's layout by its `on-split`, else the 26 keys alone.

Where the style is 分体 the letters split in two (`TextKeyboard.Split`, sized by
`SplitKeyboard` in keyboard-scene `scene/rules/`): Gboard's,
five keys a half, G and V on both (`QWERT|YUIOP`, `ASDFG|GHJKL`, `⇧ZXCV|VBNM⌫`), each half a grid
from the edge to the room between them; that room what ten letters 48 dp wide leave of the keyboard
(the screen less its side padding), 12–40% of it; the space spans it, the rest of the bottom row as
wide in letters as before. The layout's `<gap>`
is the room, which takes no touch. Decided as the keyboard is made: a turn of the screen
makes the input view anew (the theme editor's preview too, `KeyboardPreviewUi`). A first try with
the halves against the gap and T, G, B on both left the edges ragged and empty (2026-10-14).

While the letters split, every other board (number pad, nine keys, the pickers, the
clipboard: anything but the letters, `SplitKeyboard.side`) goes to one side one thumb wide, the bar
over it too, as Gboard's one-handed mode: across a 850 dp screen the number pad's middle was out of
either thumb's reach. `SplitKeyboard.dockWidth`: 42% of the keyboard, 320–420 dp (about a phone
upright). `InputView.placeBoard` gives the window that width at the side and the far padding space the
rest, with an arrow that moves it across (`ThemePrefs.splitDock`: right / left / full, read live —
`ThemeManager` does not make the input view anew for it, which would drop the board shown). It follows
the window attached (`InputBroadcastReceiver.onWindowAttached`, its `DockFollower`, reading
`InputWindowManager.currentWindow`) and the keyboard window's layout
(`KeyboardWindow.onLayoutShown`).

One-handed (the style 单手, read live the same way; the status area's
单手模式 turns it on at the side last used, `ThemePrefs.oneHandedSide`, right at first, or off; that side is internal state with no UI, kept through importing a backup): every board, the letters
too, goes to that side, 80% of the width, a phone's 420 dp at most (`SplitKeyboard.placement`, which
decides both). The room beside it has the arrow, which then sets `oneHandedSide` rather than
`splitDock`, and a button back to both hands (退出单手模式: 普通 or split, as under it). These side buttons, split's and one-handed's, are
drawn as the theme's `side-button` says (060-render-p3 T7a, `SceneWindow.sideButton`; none set: the
function keys' text colour on nothing, a round ripple of the pressed colour, as before; the ripple
`side-button:pressed`'s overlay over `side-button`'s), dressed once a placement (`InputView.dressSideButtons`);
turned to the other side the keys slide and back to both hands they widen, over Long (`floating_switch::board_move`; the
iPhone's `hand_move`, played by `OneHanded.change` on the scene's board layer, the slots and the bar's line, from where a move
still on had them; uat MN-104), and a turned screen or another field moves nothing;
split's room between the halves is filled with the theme's `split-gap` where it sets one (the engine draws it,
`SceneBuilder`), else it shows the keyboard's own. The window's scenes are the screen's and settings' and the
board's placement, `@one-handed` and `@split` (`SceneWindow.placement`, as the engine's `Env.scenes` has them):
`InputView.placeScenes` tells the side buttons, the docked handle (`FloatingHandle.dress`, the look
worked out by `FloatingController.handleLook`: the view reads no settings) and the navigation bar as the
board is placed anew or the keyboard's height changes `@compact`.

The navigation bar under a docked keyboard is the theme's `navbar { color }` where it sets a colour
(T7a; `follow`, the default: the colour under the keys). The keyboard is always drawn behind the bar (the
导航栏背景 setting went in 0.6.3, 063-slim RU1: as its 全部), a strip in the bar's room under the keys having it
(`InputView.navbarStrip`). Following, the keys' fill goes on to the screen's edge: the base (`customBackground`) is
the picture whenever the theme has one, while the `keyboard` fill is drawn on the keys' canvas alone, so the one colour
that fill lays on the board's bottom edge (keyboard-scene `WindowLooks.keyboardBottom`: a solid, a gradient's colour at the
bottom middle, an image's or a picture's own colour; none for the picture seen through) is laid in the bar's room and on
the bottom and side paddings (`SceneWindow.paintUnderKeys`, ime-core `NavbarTint.strip`/`underKeys`; the strip drawn over
the side paddings' corners, so a theme's own bar colour goes the whole width), save where the base is that colour already.
A gradient's stops are read as the theme writes them, percent, made 0..1 for the painters in the written order, each
no nearer than the one before (CSS's rule; `Paint.stops`, which `keyboardBottom` reads too), so the colour laid is the one drawn. `NavigationBarManager` makes the bar's buttons black or white, whichever stands out more on what is under
it (`SceneWindow.darkButtonsOn`; a mid grey's luminance is 0.22, yet black on it stands out more). Where the
system paints the bar itself (ime-core `NavbarTint.systemPaints`: One UI 7, or the bar shown while the window has no
room under it, as the window's insets say, read again on each insets change: `InputView.onApplyWindowInsets` →
`NavigationBarManager.place`) the bar is given the theme's colour, else the keys' bottom edge over what is
under them (`NavbarTint.color`): under a picture the picture's bottom row as the base shows it (`PictureHost.bottom`,
read as the base's blur is placed, by whichever view places it first), else the board's; floating,
the bar is the system's over the app. The hardware keyboard's bar (its candidates alone) is the window's bar colour,
the theme's whatever the floating setting says.

The window's cutout mode (`FcitxInputMethodService.placeByCutout`, at `onCreate` and each configuration) is ALWAYS (API 29:
SHORT_EDGES) turned, or where the display's cutout is beside the keys, so they reach the screen's edge there; upright it is the
default. A shown status bar keeps the window down in either; where the app hides its bar only the default does, else the window
starts at the screen's top with the cutout as its top inset. Below API 35 the system's `DecorView` paints the window's status bar
colour over such an inset, by default the input method theme's light one (a strip over a dark app), so `onCreate` also makes that
colour transparent and takes its contrast scrim off; from API 35 edge to edge makes it transparent itself.

HarmonyOS (`ime/PanelRoom.ets`): the panel is the screen's width either way up, so the strip at a cutout is the page's own
padding. `cutoutsBeside` works its width out of `display.getCutoutInfo`, each cutout being of the edge it is nearest (a top corner's
camera is of the top, a bottom corner's of the side), turned only and with 横屏时铺到刘海下面 off; the system's insets beside the keys
(`getSystemPanelCurrentInsets`) are kept clear of whatever the setting says, the wider of the two winning. The system's row
under the keys is the system's, but its colours are given (`setSystemPanelButtonColor`, API 22): the same rule as above in Rust
(`window_looks.rs` `under_keys`, `navbar`, `dark_buttons_on`, through `systemRowLook`), the page drawing the same ground in the
row's room and the keys' own over it in the bottom padding; floating, both are handed back to the system; before API 22 the ground is the keys' own. Tests:
`Panel.test.ets`, `floating_moves.rs`; LS-58, LS-59, LS-82.

The candidate bar, the expanded candidates and the hardware keyboard's window are drawn by their views
as the theme's `candidate`, `candidates-divider`, `bar` and `candidates-panel` say (060-render-p3 T6a):
the engine works out a `BarLook` (keyboard-scene `engine/BarLook`: per candidate plain, `:first`,
`:selected` and both, its fill, pressed overlay, colours of the words, `label` and `comment`, font and
weight; the corners, the inset from the cell, the padding, the `gap`, `label-style`, the lines' colour,
the bar's base and the panel's) in the window's scenes but floating (`SceneWindow.scenes`), and
`candidates/SceneBar` turns it into drawables, a typeface and px (`(dp × density).toInt()`, as the
engine's sample bar). A theme setting none of it, every built-in one, has the bar as before: no fill,
the pressed colour over the whole cell, 3.0's candidate colours and font (LookTheme writes 3.0's candidate
font and weight as the theme's `candidate` style, its font `<font name="candidate">`; a font's name is read
as the keys' are, `SceneFonts`: `candidate`, `key`, else the system's till a theme's own fonts are, T8a), the padding of 候选字号
(`KawaiiBarComponent.candidatePaddingDp`), the divider's 1 dp line, the panel the bar's colour over flat
keys; a look that made no theme the same of its colours (`SceneBar.plain`). But for the first's block (首选加底色,
`ThemePrefs.candidateFirstBlock`, off by default, as is `BarLook.of`'s `block`, so the web maker's preview has none): where neither `candidate:first` nor `candidate` sets `fill`, `BarLook.blocked`
gives it `accentKey` at 28%, or, under 1.2:1 against what is behind the bar (a translucent or transparent bar over
the keyboard's fill), the candidates' text colour at 14%, each lighter (×0.8, ×0.6) till `:first`'s words on it keep 3:1 or, where they were under that on the bar, no worse than there, and the block still 1.2:1; none where no tint does both; on square, uninset candidates its own 8 dp corners and
5 dp × 1 dp inset (`CandidateLook.radius`/`inset`), else the candidates' shape. The switch is the block's alone: a
theme's own first fill is drawn either way. A candidate's shape is a
`LayerDrawable` inset, not an `InsetDrawable`, whose inset a view takes as its padding. Corners not all the same
(`radius="12 0 0 0"`) are clamped differently: the engine (`Faces.radii`, the sample bar and the web's preview) keeps each
to half the box's shorter side, while `GradientDrawable` (Skia's round rect) keeps them as written unless two on one side add
up to more than it, then scales all down together; so a corner over half the height but not over the side is rounder on the phone
than in the preview (060-render-p3 T6a review L3, kept: the same where every corner fits, as every built-in theme's do). `gap` widens
the horizontal bar's room between two (the line in its middle, `FlexboxVerticalDecoration`); the bar's one row is laid out
by `CandidateRowLayoutManager` (as many as fit, each at least the room over `ThemePrefs.candidateBarCount` (候选栏最多显示几个词, `bar_layout::most_slot`, HarmonyOS's `Bar::row` alike, iOS's faces by Auto Layout at the scroll's width over `bar_most`) where one is set, then the leftover shared: FlexboxLayoutManager's first line to the pixel,
without its lines or caches, the most of a key's layout while typing; 060-perf-cands; a candidate but the first (the bar's first place, and the one space commits) wider than
`BAR_SHARE` (half) of the bar (`barWidth`, measured with its readings; the label and comment drawn in the same view counted in it) shows its start and …, at a
character's edge (an emoji of several code points whole), never fewer than `BAR_LEAST` (5) nor for one character alone (the board crate's `bar_layout::cut_at`, through `RustBar.cut`); its whole text
(and comment) read out and picked, measured anew as the bar's width changes (one-handed, floating: `resized`), so a sentence of the
user's dictionary offered second keeps the rest on the bar), the expanded window is a grid (8 columns in landscape, 6 in portrait), split while strokes or tones filter what is typed and
笔画筛选 draws on the keys (the board crate's `expanded_zones`: its left 70% of the page draws a filter read as 筛选方式 says, past 筛选灵敏度,
its right drags; Android `ExpandedCandidateLayout` intercepts the line and the grid's layout manager stops scrolling, iOS a
`LineRecognizer` and a list whose pan gives way, HarmonyOS the grid's `onTouch` and a rejected built-in pan; the mask naming the
parts the first times, `ZonesHint` in `expanded_zones_hint_seen`, takes no touch); a
transparent divider draws nothing but keeps its room. `label-style` (number: 1 2 3 of the whole list,
the expanded grid's numbers going on from the bar's; dot: •; none, the default) stands before the
words, a space after it; the hardware keyboard's window, whose default is fcitx's own label, shows
fcitx's label for number; a screen reader reads the candidate without the theme's number or dot (the
text's content description). `:first` is the one space commits (`HostEvent.Candidates.lead`): in the bar
the list's first while typing (scrolled, still it, out of sight), the space pick with 空格上屏联想词 (drawn only after `HostEvent.Candidates.leadIn`, the 0.3 s a space is still a space:
`HorizontalCandidateComponent` posts it), none on plain predictions; in the hardware keyboard's window the cursor's (`HostEvent.Paged.cursorIndex`, already
drawn `:selected`, with its own `leadIn`; the iPhone's bar, which is paged too, goes by the two: `KeyReply.lead` and `lead_in`, `CandidateBar.light`); in the expanded grid only past the bar's cells (`PagingCandidateViewAdapter.lead`), so never
while the bar shows it. `gap` is the horizontal bar's alone; `padding` the bar's
alone (the expanded grid and the hardware keyboard's window keep their own); the
hardware keyboard's window has no pressed colour.

The iPhone's bar (`CandidateBar.swift`) is two rows, the code over the words, and its words scroll within a page, so a word past the edge
is dragged to rather than left to ⌄. What a word takes is still the board crate's rule: cut by `bar_word_room` and `bar_cut_at` (the first and
the one space commits whole, drawn smaller where the bar is narrower), English's three places by `bar_english_widths` (`bar_layout::Fit`),
each through `ffi-ios` `sizes_door`. They are worked out for the room the row will have (`wordsRoom`), and once more only if it is laid
out at another (`wordsLaidOut`), so a key measures each word once. The code row is a scroll view that `code_row::scroll_for`
keeps the cursor in sight of when the code is told; a drag stays till the next. A notice is said in the code row, as nothing can be drawn
above the keyboard; the toolbar stays under it (`KeyboardPanels.barIdle`), its touch the whole height but for the notice's own. Rule, `CandidateBar`, `CandidateFace` (what is cut and
drawn smaller) and `BarUatHarnessTests` change together. The expanded page draws a table's hint beside its word (`CandidateRead.hint`)
and counts it in the word's columns.

One BarLook is worked out for a bar and handed to its holders (`HorizontalCandidateViewAdapter.bar`,
`PagingCandidateViewAdapter.bar`, `PagedCandidatesUi`). `CandidateViewHolder` draws a holder bound at another index again where its
look or label differs (the first's own look, its number). The candidate's size is still 候选字号's
(the bar's height and the grid's rows follow it): a theme's `size` there is warned of, not read.
`BarThemeTest` holds the views to the theme, and to `BarSample.scene` (the engine's sample bar, its
snapshots `bar-*.txt`): each candidate's box within a pixel, its fill and colours the same, of a theme of
none of it, pills and a dotted one, a candidate with a comment among them. The sample is the bar at its words'
own widths; with more behind ⌄ (`CandidateSpacing.stretches`), the app stretches each candidate, which the
web's preview does not show.

T6b adds three to `BarLook`. `bar height=` (80%–140%, on a style of bars alone, a scene allowed) scales the
bar 候选字号 gives (`CandidateBarHeight.dp(…, percent)`, rounded to a dp; a line of pinyin readings is added
after, unscaled): `KawaiiBarComponent.heightDp(context)` takes the active theme's in the window's scenes of
that context (`SceneBar.heightPercent`, kept per theme file and scenes), so every view sized by the bar follows,
the expanded grid's rows and a hint reading's baseline (CandidateItemUi, the grid's measure) too; the keys
keep their height, the keyboard grows by the difference (the app's 120 dp, `KeyboardHeightCap`, counts the bar as
before), docked, floating and one-handed alike (`BarToolbarThemeTest`). The bar is one over every window
form (`SceneWindow.scenes` is never floating, split or one-handed), so a bar widget's selector under
`@floating`, `@split` or `@one-handed` never matches and is warned of. `toolbar` (fill, radius, icon-color;
`:pressed` overlay; `:selected`, a toggle on, fill and icon-color) is every `ToolButton`'s (IdleUi works it
out once for the bar's buttons): nothing set, the press highlight's circle and `toolbarIcon`, on `accentKey`,
as before; a state with a fill or a radius is a shape (`SceneBar.shape`; no radius: a circle in the button's
middle, `ToolButton.Circle`) with the overlay over it pressed, a state with neither the press highlight as
ever (`toolbar:selected fill` alone leaves every button off as it was; `ToolButton.setOn`). The candidate bar's 形 (辅助码) is a function key's block
(`ToolButton.setChip`: a 30×28 dp rounded block of `altKey`, its glyph `altKeyText`; lit, `accentKey` and `accentKeyText`), so it
is not read as one more candidate, unless the theme's `toolbar` sets a fill or corners; iOS's and HarmonyOS's bars, which read no `toolbar` style, always draw it. `preedit` (color, cursor-color,
underline) is the code row's, the floating strip's and the hardware keyboard window's code (`PreeditUi`)
and the syllables' text colour: nothing set, `keyText` and fcitx's `UnderlineSpan`; an `underline` of the
theme is drawn by `PreeditUi.PreeditTextView` under each span fcitx underlines (a `TextFormatFlag.Corrected` piece,
read through a slip or a misspelling, a table's key read as its neighbour too, is in the bar's candidate comment colour; not in the app's field), at the font's underline
position (`Paint.underlinePosition`, API 29), to each line's end edge where it wraps (`segments`): no public
API sets an underline's colour or thickness (`TextPaint.underlineColor`, `underlineThickness` are hidden at
every level). `none`, or 0 wide, none. The floating code strip's colour and the settings
page's preview bar (its base and height, of the theme shown) are the theme's `bar` too. A candidate's
`size` stays unread: 候选字号 is the user's setting, and the bar's height the theme's.

`toolbar height=` and `toolbar/<icon name> height=` (80%–140%) are the sizes of the bar's icons, all's and one button's
own (`ToolIconSizes` in both `BarLook`s). A button's two icons take their size from the scene that wins for either
(`bar_look::icon_percent` and `twin`, Rust alone: Kotlin's look carries the matching rules and asks `RustBar.iconPercent`,
the maker `iconTwin`). Any other height there is a warning, as up to 0.8.0. The bar's scenes are the window's, `compact`,
`landscape`, `flat` and the theme's `dark` (`SceneWindow.scenes`; HarmonyOS and iPhone `wire::window_scenes`), so
`@im=`, `@field=`, `@keyboard=` and the window forms warn on it. The spelling is a key's of a board no
app has and a reserved property, so 0.6.0–0.8.0 import such a theme with a warning; an attribute of a new name on a style
is an error there and the whole theme refused, hence no `icon-size` and no `min-app`. The px come from one Rust rule,
`bar_look::icon_side`: the app's size times the percentage, at most the slot and the row less 6 dp. `ToolButton.fitIcon`
(IdleUi's slots, the candidates', title's and panels' bar buttons), `barIconVp` on HarmonyOS and `CandidateBar.iconSide`
on iPhone ask it (up to 100% not cut there; the 29 pt under the code row hold no more than the app's own 24 pt, all 44
with 工具栏占满编码行 on hold 33); the slot, the touch and the fill are not changed. 形's glyph follows `toolbar`, its
block does not.

Floating (the style 悬浮, the status area's 悬浮键盘; the input view is made anew for
it): `keyboardView` is `KeyboardArea.floatingSize(s).widthDp` wide (by default `FloatingKeyboard.widthDp`, 70% of the
screen, 300–420 dp, its boards as much shorter, 85% at least), with `FloatingHandle` at the bottom (24 dp: the resize
button, a short bar and the dock button, an arrow down to a bar (`floating-dock`), no diagonal;
`ThemePrefs.floatingHandle` puts it on top, the view made anew; a drag starts past the touch slop, and on top its 6 dp
against the bar start no drag or hold (its buttons there still work), so a swipe on the bar a little high moves nothing). The dock button is 56×24 dp, a
smaller touch target than 48 dp, traded for a thin handle (review R11). The view is clipped to rounded corners
with a shadow (`FloatingCorners`; users asked for both). Frame and handle are the theme's `frame` and
`handle` (060-render-p3 T7a: radius, border, shadow; fill, grip colour, dock icon colour, grip
width and height), read through `SceneWindow` from the engine's `WindowLooks`, whose defaults are the
rules the app worked out itself before: the radius is the keys' radius plus their
least margin to the edge (`WindowLooks.cornerDp`, held to theme 3.0's `FloatingKeyboard.cornerDp` at
every radius and margin by keyboard-scene's `WindowDefaultsTest`; the nested-corner rule: the curve runs
alongside the corner keys' and clips none), square where the keys are (按键圆角 直角, the owner's one setting for corners); the
handle is a shade of the bar towards the key text (`WindowLooks.handleColor`), as some themes'
bar is the keyboard's colour (on top; at the bottom it is the keyboard's own); the grip 36×4 dp of
the function keys' text colour; the shadow 6 dp. A frame's border is a stroke over the keyboard
(`FloatingCorners.border`), its shadow's colour the outline shadow's (Android 9+; its offset is the
system's, a theme's ignored; the system scales its alpha by its own shadow alphas, ~4% ambient and
~19% spot, so a theme's shadow colour shows faintly). The frame is worked out once a screen (and `@compact`), its corner
once a size too (`FloatingController.frame`, `cornerPx`), as the outline and the border ask for it as they
draw. A look that made no theme (`SceneThemes` refused it) has the window of its keys as before:
`FloatingKeyboard.cornerDp`, the handle's shade of the bar (`SceneWindow`). As Gboard's, its lowest
place leaves room at the bottom for the system's bar (`BaseInputView.floatingBottomInset`: under gestures the IME's own
switch/collapse row, its frame) and the mark's `FloatingPlacer.DOCK_MARK_DP`: under gesture navigation the two share
it, `max(inset, mark)`, the mark drawn at the band's top over the row (bare between its end buttons); above a button
bar, whose contrast scrim would hide the mark, they stack, `inset + mark` (`floating::room`/`mark_margin` in
`lib/engine-rs/board`, HarmonyOS's system row taken as the gesture case); dragged down to that it is in the docking zone (`floating_drag.rs` of the board crate; where a drag began at the bottom, it first
floats there, only a push of `DOCK_SLOP_DP` on down): the mark shows under it (accent, opening up from
the bottom), a buzz under 按键振动, and let go there it docks: only a real lift docks (a cancel or a second finger never does), and docking keeps the last floating place. It is moved by translation
(`FloatingPlacer`) to a spot kept as shares of the room it moves in, 竖屏 and 横屏 each their own
(`FloatingStore`: `AppPrefs.internal.floatingPortraitX/Y`, `floatingLandscapeX/Y`; -1 never kept, then the one place
0.6.0 kept, `floatingKeyboardX/Y`, read for both and no longer written), written for the shape the view was built in
(`FloatingController.screenBuilt`).

Resized (061-floating-resize; the user's choices: all of it in proportion, the bars only wider; each shape its own):
the strip's left button (`floating-resize`, 56×24 dp like the dock button, a diagonal double arrow: ⤢ as it grows
down, its image mirrored to ⤡ as it grows up, `FloatingHandle.showGrowth`, told by `FloatingController` as it is
placed, dragged and a resize ends; the image, not the view, as a mirrored view's touches come mirrored) dragged along the keyboard's diagonal
resizes it about a right corner (`FloatingKeyboard.Resize`; the top one, growing down, with the strip at the
bottom, the bottom one with it on top, but the other way touching the room's edge on the strip's side, where it
first floats, so it can grow at all: `FloatingKeyboard.growsDown`; ime-core: the move's projection on the diagonal,
clamped to `FloatingKeyboard.bounds`, 260 dp (`MIN_RESIZE_DP`) to the docked width or as wide as the room's height
takes, and to the screen's edges from the staying corner, never pushing it along). A width kept
(`floatingPortraitWidthDp`/`floatingLandscapeWidthDp`, dp, -1 never) gives `FloatingKeyboard.size`: its keys'
height and `resize`, its width over the default's (exactly 1 at the default, so a user who never resized has 0.6.0's
size to the pixel). The keys are scaled by the scene's density times `resize` (`SceneEnvs.of`, `SwipeFates`,
`SceneKeyCell.Board`), so gaps, corners, text and marks all keep their shape; the bars (`SceneEnvs.of(resized = false)`
for the number row) and the strip keep their height and only get wider; the frame's corner is as much rounder. Each
move lays it out anew in place (`FloatingController.resizeTo`: `FloatingStore.resizing` holds the width while the
finger is down, the view's width set, `InputView.updateKeyboardSize`), the input view kept, so what is typed stays;
the width and place are kept as the finger lifts. A buzz under 按键振动 at either limit; TalkBack's 放大 and 缩小
(custom actions) step a tenth and say 已是最大 or 已是最小 at the end. `FcitxInputMethodService.onComputeInsets` then gives the app the whole
height (it is not laid out again) and only `InputView.floatingRegion` takes touches
(`TOUCHABLE_INSETS_REGION`). Floating, the letters never split (`TextKeyboard.splits`, `widthDp`).

`ThemePrefs.alwaysShowHandle` (始终显示悬浮条, the view made anew for it) puts the same `FloatingHandle`
on the docked keyboard, top or bottom as `floatingHandle` says, nothing at its right end; with the board
at a side it goes with it as the bars do (`floating/BoardFollowers`), its grip at the board's middle. Its 24 dp
is added to the keyboard: the keys keep their height (the owner's rule, 2026-10-22: keys never give
up room to what is put round them), except where `KeyboardHeightCap` binds (landscape, a tall level):
the strip counts with the bars there and the app's 120 dp wins (the owner, 2026-10-22), so the field still shows,
down to the rows' 36 dp each (the user, 2026-11-14). All of this is
`floating/FloatingController` (the handle, the placer, the dock mark, the switches), the input view
only placing its views and passing its insets, attach and detach on. The grip held for the system's
long-press time (`GripPress`, the board crate's `floating_drag.rs`) buzzes and turns floating on for the shape the view was made on: the service makes the
view anew at once (`ViewRebuild.STYLE`), `setInputView` takes the old one out of the service's input area (the framework
cancels its touch) and the rest of that touch reaches the input area itself, unheld and unsplit.
`FloatingHandoff`, its touch listener till the finger lifts, passes it to the new view's controller
(`carried`), following only the grip's finger in that touch (`HandoffTouch` in ime-core: its pointer
id; a thumb resting on a key is in the same stream). Not the down time: events injected one at a
time (adb's `input motionevent`, as the UAT drives it) each carry their own. A new touch coming down,
unheld at the frame or on the new input view (`InputView.onInterceptTouchEvent` →
`FloatingHandoff.newTouch`), ends a handoff whose end was never seen. Grabbed with the finger below
where the floating keyboard can go (the docked grip is lower), that overshoot is slack in
`FloatingDrag`, taken up first as the finger rises, so the grip comes under it; it is no push into
the docking zone. TalkBack's long press has no touch: the keyboard floats with its grip where
the grip was, and no handoff starts. The new view, once laid out (`FloatingSwitch` in ime-core keeps
the moves till then, and the lift if it came first), puts its grip under the finger
(`FloatingKeyboard.underFinger`, kept within the room; the place is kept as a drag's is, so dragged
straight back into the zone the last floating place stays) and shrinks from the docked keyboard's
bounds about one point (`startScale`, `pivot`), so the drag moving it as it shrinks takes the shrink
along. Switched to floating any other way while shown (the status area's 悬浮键盘), the docked view
leaves its bounds as it is taken out (`DockedBounds`, taken only by the next view put in the same
frame; a shrink not shown before the keyboard hides is dropped) and the floating one shrinks from them
at its kept spot. Docking slides it down (`FloatingSwitch.dock`), its drag over meanwhile; the slide
ended, cancelled or its view made anew under it, it docks. One-handed to a side or across slides the
board and its bars (`floating/BoardMover`, by `RustFloating` and `RustMotion`); back to the whole width they
widen from where they are drawn, about the same pivot; a window or layout putting the board at a
side is never animated, nor a move while the keyboard is hidden.

Glide typing (`keyboard/GlideInput`, held by `TextKeyboard`, `T9Keyboard` and, for strokes alone, `GroupedKeyboard`): it sees every touch
before the keys (`dispatch`), `GlideGesture` deciding when a finger glides; as a glide starts the keys
are cancelled (their preview and swipe with them), other fingers are swallowed until all lift, and on
the lift the path, in key widths over the letters, goes out as `KeyAction.GlideAction`, which
`CommonKeyActionListener` hands to `HostApi.offerGlide` (the engine's side: specs/engine.md).
What a touch on the keys is (a tap, a glide, a stroke and its shape, ink) is the board crate's `BoardTouch` through
engine-binding's `RustBoardTouch` (`GlideInput` its platform side; `RustBoardTouch.strokeOf` reads a stroke's shape).
Glide is off in password, address (URL) and email fields (`BaseKeyboard.glideInput`'s `enabled`): a rule the
owner set (2026-10-19), not a gap. A glide can only be read as a word of the lexicon and their text
is no word (a domain, a user name, a password); a wrong guess in a password is not even seen, and a
password is neither read nor learned; the space a glide puts before its word would break an address.
Keys there are typed as they are, and a finger sliding across them never starts a glide.

The same touch is a stroke or a tone (笔画/声调筛选, any Chinese input method's but 笔画's: `im::filters_by_strokes`) where that is chosen instead: one setting,
`AppPrefs.keyboard.keyDrawing` (`KeyDrawing`: Off, Glide, StrokeFilter; 0.6.0's Handwriting is read as Off,
the toolbar's 手写 pinned and the user told once, `PrefsMigration.migrateKeyHandwriting`), so the two are never both on and English glides none while strokes are
chosen. 0.5's two switches (`glide_typing`, 0.4's key too, and `stroke_filter`) move over at the
start (`PrefsMigration.migrateKeyDrawing`, a backup's at the start after its import): glide if it was on,
else strokes if they were, else off (both on, which only a backup or a hand edit holds, is glide),
the two old keys dropped. The page's row is an `AppChoice` whose summary is the choice alone.
`GlideInput` decides at the finger's down (`strokes`): the switch, a word field, pinyin typed (the board crate's `TypingClock`,
`RustTypingClock`, one per `KeyboardWindow`, told each preedit report (`typed`, not in a temporary mode: its panel alone
has an aux line above) and after every key the host took (`KeyboardWindow.hostTook`, posted by `CommonKeyActionListener`: English typed as is
reports nothing else), a letter tapped before its report (`letter`, from `BaseKeyboard.onAction`, in uptime ms; 500ms at most), reset at a new field; `typing`) and a keyboard whose input method filters (`BaseKeyboard.drawsStrokes`:
the board crate's `Draws::keys` through `RustTypingClock.draws`, with `keysIm`, the one shown, and `strokesDrawn`, on `TextKeyboard`, `T9Keyboard` and
`GroupedKeyboard`, the 14 and 18 keys, which have no glide). `GlideGesture` starts it far sooner than
a glide (`stroke_distance`, 12dp in any direction, `GlideInput.STROKE_START_DP`, before the long press): a
竖 from the bottom row or a short 点 must be one before the key's swipe (36dp) is, so while pinyin
is typed a key's swipe is a stroke (只从没有下滑命令的键起笔, `stroke_plain_keys`: never on a key whose swipe down is a command or
text, nor, while on, whose swipe left or right is, `key_swipe::has_stroke_command`, asked through `GlideInput.keyOnly`), except along a way of the key's own: one the user set to a text or a command
(`KeySwipe.ownWays` of `SwipeSlotsCache.current` and the ways on, asked at the down through `GlideInput.ownWays`; not 长按首选,
empty or a preset; while guarded, below, not a slot that edits), where a start nearer up or down than across (`KeySwipe.Ways.along`) leaves the touch to the key
(`GlideTouch.move` returns `KEYS`, never `CANCEL_KEYS`) and its swipe runs at 36dp. At the lift `GlideTouch` (`lift_distance`) looks at the farthest the finger went from its down:
short of 筛选灵敏度 (`AppPrefs.keyboard.strokeLift`, the board crate's `StrokeLift` 高 0.32 / 中 0.48 / 低 0.8 of the pressed key's
height clamped to 16–64dp, read at each down; design 073-stroke-swipe §5) it is `Route.TAP_KEY` and `GlideInput.tapKey` taps the key under the down point
(the `tapKey` lambda `BaseKeyboard` hands `GlideInput`: `SceneTouch.find`, then `SceneKey.tap`), off its edge or not; the trail is drawn only past it (`GlideTouch.shown`).
A stroke past it but quick and short (`GlideTouch.quick`: under 200ms from its
down and 0.75 of a key's height; none under 低, whose 0.8 is past it) is held 150ms after its lift (`BoardTouch::wake_at`/`wake`, `GlideInput` posts the wake): a letter
(or 九键's 1) down meanwhile is the touch that tells (`BoardTouch::told`): lifted as a tap, or made one by another finger, it
makes the held one its key's tap first; a stroke too sends the held one first; anything else down sends it first, a cancel
or the field's end (`BoardTouch::forget`, from `Touches::cancel` and `GlideInput.forget`) drops it. An app may restart the field's input after
every edit: with a finger or ink on the keys the keyboard is not attached anew then (`KeyboardWindow.keepsTouch`), which would cancel the touch and wipe the ink, and a held one
stays held (`FieldRestartTouchUatTest`). HarmonyOS gives a field no id: `Typing.goesOn` takes it for the same one only with the same
declaration and window, no password's, not hidden since, and the cursor and the text before it as last read or written (`Editing::same_field`: a cursor in the same place alone tells nothing); then no new
field is told to the keys (`shown.fieldStarts`), and the piece goes on through `InkKeys::go_on`, as below. In doubt, a selection too, it is another. Another finger down on a
letter while it is still drawn makes it a tap at once. None is held from the split gap (no key to tap). A fast typist's finger slides toward the next key before it lifts (25–30dp on a nine-key row),
the next key down within ~40ms; iOS and HarmonyOS get the same through `Touches::wake_at`.
Past it, on the lift the path, in key widths both ways, is read by `StrokeShape` (ime-core) and
sent as the engine's stroke key, `KeyAction.SymAction.stroke` (`Keyboard.strokeKey`); a shape it reads
as none (up, up to the left) is dropped. `StrokeShape` reads a 折 only where the turn's two arms are
each straight or bent themselves (issue #4: a bowed 撇, a 横 with a tick, were 折; the golden `lib/engine-rs/parity/touch/stroke-shape.tsv`).
A key's swipe slot may be a stroke instead (`KeyCommand.Stroke*`, `KeyCommand.stroke`; 0.6.1, issue #4):
`CommonKeyActionListener` sends it as the same key whatever `KeyDrawing` is, the engine's `StrokeFilter`
doing nothing with nothing typed; the stroke is the one set, never one chosen from the candidates.
Stored as a command key in format 1 (0.6.0 skips the line, that slot back to its preset). A stroke may also start between a split keyboard's halves
(the board crate's `in_gap`: in a row of letters, room between two of them at least half a key wide, found
from where the letters are, so only the 26 keys split have it), passed to `GlideTouch.down` as
`inGap`, and `GlideInput` keeps that down though no key takes it (else its moves would go nowhere);
a tap there still does nothing, and a glide starts on a letter only. A stroke starts on the keys `BaseKeyboard.glideInput`'s
`writesAlso` adds for 手写 too, Shift's but (`GlideInput.strokeKeys`, by the key's drawn cell, as the letters): `T9Keyboard`'s 1, the 3×3;
a tap there that key's (the separator while typing), a glide never.
两指手势 (0.8.0): the board crate's `two_finger::TwoFinger`, asked first by `BoardTouch::dispatch` where the port says
`two_fingers()` (any way runs a command: the internal pref `two_finger_gestures`, `two_finger::Gestures`, read by
`RustTwoFinger`; none while TalkBack explores by touch, VoiceOver or HarmonyOS's 读屏 runs). Both fingers down on letters
within 250ms, the first still (0.3 key widths) and holding no key, not drawing nor written on; both moved the same way
(35° apart at most) 0.8 key widths across or 0.5 key heights down, their gap changed by under 40%, within a second: the
keys are cancelled (`Out::CancelKeys`), the rest of the touch taken, and the port told the way (`Port::two_finger`;
Android `GlideInputTouch.Port.twoFinger`, act 14 of `board_touch_door.rs`; iOS and HarmonyOS `Act::TwoFinger`, its command's
key). The command runs as a swipe's would (`KeyAction.ShortcutAction`; iOS `KeyGesture.command`; HarmonyOS
`KeyboardActs.command`): `filter_kind` flips 筛选方式 and says which, `toolbar` is the menu key's tap, `panel` (down's default) ⋯'s,
what is typed left (`CommonKeyActionListener.togglePanel`), `singles` 展开候选's 全/单 key by the same call (`flipSingles`; nothing
with nothing typed or no such key in the input method; said to a screen reader alone), `tone_1`–`tone_4`
the bar's tone keys. While the second finger may still make one, the first's tap that `GlideTouch` makes at a second
down waits for the next lift (`BoardTouch.tap_waiting`), so two thumbs typing type in turn and a gesture types nothing;
`board/tests/two_finger_typing.rs` and replay's `no_two_finger_swipe_is_read_in_the_board_scripts` hold that no typing
reads as one. The settings pages (`GestureSettingsFragment`, iOS `GestureSettingsView`, HarmonyOS `pages/Gestures`)
offer `two_finger::offered` (all but 划动选择, of what the platform does) and write through `two_finger::with`.
0.8.0's test packages had down = `toolbar`: a stored text of exactly that default reads as the default now, so
`with` writes those ways, chosen since, with `;chosen` after them.
展开候选's page has a bar of filters under its list and column (`ExpandedCandidateLayout.FilterBar`, the scene's
`expanded-bottom` board, as high as `RustBar.filterBarHeight` of a list row; what it filters by `RustBar.filterBar` of
the input method: tones or strokes for pinyin's and a table's, tones alone for 笔画's, whose typed
strokes already filter, none for English, no bar then).
Its keys (全/单, 调/笔, ˉˊˇˋ or 一丨丿丶乛, ×) go to the engine as keys of the host's own (`Keyboard.FILTER_*`, U+F0120–
U+F012E, through `CommonKeyActionListener`): the filter is the Rust engine's session's alone (specs/rust-engine.md). The bar is drawn as the engine answers (`EngineState.filter`: typing and not 联想, 单
from `Snapshot.singles_only`), so a key the engine does not take changes nothing on it and 联想 shows no key; 调 or 笔
is the internal pref `expanded_filter_kind`, the one 筛选方式 (`filter_kind::FilterKind`, `Stroke` by default): a line drawn on the
keys while 笔画/声调筛选 draws is read by it, `tone_shape::classify` for tones (ˉ level, ˊ lower left to upper
right, ˋ upper left to lower right, ˇ down then up, each from either end; none straight up or down, nor for a leftward ˊ
or ˋ dipping over a tenth: a ˇ with one arm short), sent as the bar's
tone key; the trail is drawn in the keys' text colour then and the candidate bar shows nothing of it: a screen
reader alone hears it there, from an empty view under the first word (`CandidateUi.tonesSaid`, iOS's
`CandidateBar.tonesSaid`, HarmonyOS's `tones-said`). On the page itself a line filters only on its left 70%, while it is split (`expanded_zones`,
above); elsewhere the list scrolls, taps and long-presses. With no candidate left the
page stays, saying 「没有符合的候选」, while the preedit is not empty and the input method has a bar, so the bar's × or
the column's ⌫ takes the filter back. iOS and HarmonyOS read the same from the engine's reply (`singlesOnly`).

打字时不触发编辑类滑动 (`swipe_guard_typing`, on): on a key a stroke starts on (a letter, 九键's digits and 1, 14/18 键's letters;
`GlideInput`'s `strokeKeys`), while `TypingClock::typing` (something in the code area, or a letter's report to come; none the moment it empties),
`key_swipe::guard` turns a swipe of a text slot or a `KeyCommand::edits` command into `Outcome::Swallowed`: nothing is run and
nothing said. `RustKeySwipes` asks it per key (`GUARDED`, `ASK_GUARDED`); with 笔画筛选 the same slots are no own way while guarded, so the swipe is a stroke.

Writing on the keys (the toolbar's 手写; designs 060-kbd-handwriting, 061-handwriting-toolbar) is `BaseKeyboard`'s,
with the glide's touch (`GlideInput`): while `HandwritingMode.writes` (the toggle on, an input method that writes, not a
password field, no temporary mode, TalkBack's touch exploration off, the recognizer loadable), every down on the letter
area (the letter keys by their hit areas, the gaps between them, Shift, a split's gap; 笔画's 3×3, `stroke/1`–`9`, which are letters
only while written on, so the guard above and the two-finger gestures leave them as they were) is a stroke, from the first
pixel: no tap, no long press, no swipe, no glide, a second finger nothing; the other keys stay keys. The letters show
faded (`HandwritingMode.faded`, 35%, no grid, no pad). `KeyInk` (`input/keyboard`, one per keyboard made with its glide)
holds the pad (`InkPad`, ime-core, which also says when the pause is next tried: `wakeAt`/`tick`, a `MainWake` running it) and the ink drawn over the keys after them in `dispatchDraw` (`HandwritingMode.inkColor`,
3.5 dp; faded over 150 ms as a piece ends). The recognizer is the shared one (`HandwritingRecognition.shared`), made
and warmed up as the toggle turns on, never for English. Keys go through `InkKeys` (in order behind the reads,
backspace a stroke first, a key for the engine wiping the piece) while written on. A waiting read is dropped for a
newer one of its piece only where no key is held between them: the key commits what was drawn before it. Readings go out through
`KeyboardWindow` as `HostApi.offerInk`; pieces the engine ended come back through `EngineState.handwritingEnded`.
`restartInk` drops the pad at each new input but the same field's restart: the ink stays. Its focus out would put in
what the engine read of the piece being written and end its number, so as the service starts the restart
(`KeyboardWindow.inputStarting`, which decides the field for the view's start too) the piece goes on under a new number
(`InkKeys.restartSameField`), and the service's job tells the engine to take its reading back (an empty reading of the old
number) before the focus out and gives it again under the new one after; characters finished before it go in. Reads
still waiting are of the new number (`HandwritingRecognition.numbered`). Detaching finishes the ink.
How long the pen stays up before a piece is done (`InkPad.finishMillis`) is the app's setting
`AppPrefs.keyboard.handwritingPause` (`HandwritingPause`, 0.3–1.5 s), on 通用输入's 手写 section, read at each
pen up. The recognizer skips a read only for a newer one of the same piece.

What draws is the Rust scene engine (`lib/engine-rs/scene`): the keys, the key cells and the swipe-fates page by `RustScenes.build`,
the popups by `RustPopups`, a layout's thumbnail by `SceneFiles.layoutCells`. Everywhere on this page `SceneBuilder`, `Content`, `KeyMarkYield`,
`Popups` and `Faces` name the Rust files of those names (`engine/scene_builder.rs`, `engine/content.rs`, `rules/key_mark_yield.rs` …).
keyboard-scene's Kotlin of the same names draws nothing in the app: it checks themes and is held to Rust's by the
tests. Change the Rust, then the Kotlin.

The 060 redraw (`input/keyboard/canvas/`; the only drawing since 060-render-p2 S8a, which deleted the
key views and the 开发者 → 新绘制键盘 switch, its stored key retired): `TextKeyboard` (qwerty.xml) and, since 060-render-p2 S4a, `GroupedKeyboard` (the 14
and 18 keys: k14.xml, k18.xml, their bottom row grouped-bottom.xml), since S4b `NumberKeyboard` (number.xml,
its three pads by `when="pad=…"`) and, since S4c, `ZhuyinKeyboard`'s 大千
(zhuyin.xml) and, since S4d, its 注音九键 (zhuyin-nine.xml) draw their keys with a `KeyboardCanvasView`,
no view a key — the next paragraph but one says how a keyboard moves. The canvas draws the scene the Rust engine makes (`RustScenes`) of its layout in the look converted by keyboard-scene's
`LookTheme` (`scene/look/`) (a 3.0 single key's name the selector of that key, written by `ThemeWriter` with what selectors read escaped: `zhuyin/,` its comma
key, `number/.` the decimal point (a 3.0 theme's `number/*` still reads and, the signs being the column's items since 0.6.3, styles no key); a board's key of a role, `qwerty/shift`, has on its own styles what it does not set of the role's `*/shift`, as 3.0's `KeyStyleResolver` drew it, and a key of a face of its own and no pressed one its kind's pressed face by its name; the look's files named as theme 4 takes a file's name (`LookTheme.fileNames`: `a (1).png` is `a__1_.png`, at most 128 characters, numbered where two meet), the theme's name cut to 64; `ScenePainter`: one `RenderNode` a key a face, both kept in the tree and a press only their alpha, since a node left out of a frame loses its recording; a
software canvas, a screenshot's, gets the ops drawn straight); `TextKeyboard.scene` builds the
`Env` from its state (`TextBoardState`, `SceneMarks`, the texts) through `SceneEnvs.of`, which adds
what every keyboard's has alike (size, density, landscape, compact, floating's text scale in the input
method only, dark, flat; one-handed and dock FULL, InputView having placed the keyboard), asked again on `invalidateScene()`,
which each of its show functions calls. It is made again only when what it is made of changed: the
same theme, layout and measurer (by identity: `SceneThemes`, `SceneLayouts` keep theirs a process)
and an equal `Env` return the last scene, which the view then neither records nor tells TalkBack
again. `composing` reaches the `Input` only with a table, while pinyin or 双拼 is typed (分词 in Shift's place;
qwerty.xml asks it of nothing else), and on
注音九键, its slot's typing (`ZhuyinKeyboard.typing`: the engine's, or a group or symbol just sent to pinyin, not a
tone; `showTyping` calls `invalidateScene()`; zhuyin-nine.xml's `r4c4` variant), and on `StrokeKeyboard` (stroke.xml, 笔画's
only keyboard, the nine keys' frame: `EngineState.syllables` `im == STROKE && composing`; its `any` and `split` keys' variants,
`*` and `、` idle, 通配 and 分词 typing; `action:stroke-h`…`stroke-clear` are `Keyboard.STROKE_KEYS`, not 笔画筛选's
`Keyboard.STROKES`), so
English's first key and its committed word make no scene (pinyin's typing makes one on its first key and its end,
kept after: `SceneBoard`'s last four); in a field with an action, Return's label
changing with the composing (Done to Enter) still does. `AndroidTextMeasurer` keeps the last 512
texts it measured (text, font, weight, size, letter spacing: `Paint.letterSpacing`), so a scene made again measures only what is new.
A text's `text-shadow` and `stroke` (060-render-p3 T4a) `ScenePainter` draws under its fill: the shadow (the glyphs
again, moved, in its colour, the outline's where there is one, blurred by a `BlurMaskFilter` of the blur as its radius,
as a key's `shadow` is, the radius `setShadowLayer` takes too; drawn so, not with `setShadowLayer`, it is sharp where
the blur is 0 and there under a transparent fill as in CSS), the outline at twice its width
(`FILL_AND_STROKE`, its inner half under the fill), then the fill; the mask let go after, so the next op starts clean.
A text in runs (`font-han`/`font-latin`) comes as every run's outline and shadow, then every run's fill (`Paint.content`).
A face's `inner-shadow` (T4b, `Op.InnerShadow`) `ScenePainter` draws clipped to the face (`clipPath`): its ring less its
hole (the face moved by the offset; `Path.op` `DIFFERENCE`, the hole filled by the winding rule as the face is, so a path
crossing itself has no shadow inside its middle) in the colour, blurred by a `BlurMaskFilter` of the blur, as CSS's
inset shadow; the ring reaches far enough past the face that the blur is whole at its edge. `CanvasFrame.extent` takes the
face's bounds for it (nothing of it outside). A cap's band (`depth`) is an `Op.Fill` with `less` the face, drawn by
`Path.op` too, so a translucent face shows none of it through. The blur filters (`Op.Shadow`, `Op.InnerShadow`, a
text's shadow) are kept a radius each, not made every draw (`PopupSceneView` draws its scene straight each frame).
`CapPictureTest` draws a path key with an inner shadow and a depth to build/t4b/cap.png, and checks the band under a
translucent face and a star's inner shadow by pixels.
`Paint.letterSpacing` on Android 10 leaves the last character's spacing out of `measureText` (its ink the same; later
versions keep it), so there a spaced label is that much narrower than the engine's arithmetic has it.
An icon name the app has no drawable of (a layout's) draws nothing and is logged once a process (`SceneIcons.of`).
A theme's `<icon>` (060-theme-sounds-icons §2) is drawn in place of the app's of its name, or under a name of its own:
`PackIcons.of(theme)` of the theme the keys are actually drawn in (`SceneBoard.drawnTheme`; the built-in's, none, where they
fell back), made with the painter in `SceneBoard.drawn` (carried by `KeyboardCanvasView.Drawn`, the painter made anew when the
look or the icons change), `PopupScenes` and `SceneKeyCell`. A file is read the first time an icon of it is drawn, on
`ThemeAssets`' decode thread (`ThemeAssets.runner`): its length checked first (64 KB), then `SceneFiles.iconRead` (`SvgSubset`'s rules in the Rust scene; the import's
checks again: a restored backup's pack was never held to them) and its `IconPath` segments made `android.graphics.Path`s,
kept by path on the main thread (the last 256, every keyboard's). Till it is in, the app's icon of that name is drawn, the
painter `missed` and the view invalidated once it is (as a key image). Gone, too long or broken: the app's icon (none:
nothing), logged once till the icons are let go. `PackIconDrawable` rasters it once at the size it shows (the canvas's
scale applied) in the tint, a path's own colour kept and faded by the tint's alpha, placed by `SvgSubset.Icon.fit`
(uniform, centred) as the web's `CanvasPainter.icon` places it. Why not on the main thread (060-theme-sounds-icons §2.4):
on youmo29 (API 29 emulator, a dex of keyboard-scene run with `app_process`) 15 worst-case icons (64 KB of arcs, 20 000
numbers, 11 400 cubics each) read and made Paths in 786 ms the first time, 220 ms warm, against a frame's 16 ms.
Outside the scene (061-toolbar-icons) the same icons are drawn by `BarIcons` (ime-core `input/bar/`), the one table of
the bar's, the candidate bar's, the clipboard strip's, the floating strip's, the status panel's and the editing panel's
icons: each a `BarIcons.Icon(name, fallback)`, a name among `Icons.ALL` (`Icons.TOOLBAR`, `Icons.PANEL` for those of their
own; a button doing a shortcut command's job has the command's name) and the place's own image (`Fallback`, the drawable of
`ToolbarButtonLooks.drawable`), which may differ from the key's of the name (`hide-keyboard`, `choose-keyboard`).
`BarIconDrawables.of` gives the theme's `PackIconDrawable` in the place's tint and size, the fallback where the theme has
none (or the file is broken), and null while the file is being read: a bar is not drawn the app's icon and then the
theme's (the view rebinds when it is in). `ThemeManager.prefetch` reads ahead every `BarIcons.BAR` name of the theme picked, queued on the one decode thread before the picture and its blurs (behind them the bar waited hundreds of ms). An `ImageView` that is no `ToolButton` (one-handed's side buttons, the floating candidate window's keyboard button and page arrows, the floating strip's dock) is drawn by `BarIconDrawables.show`: the app's resource under a colour filter, or the theme's drawable with none.
`ToolButton(context, icon, theme)` holds the icon and redraws it for `setOn` (the toolbar's `toolbar:selected`
icon-color) and a size change. The menu key turns the app's ⌄ only while the theme has neither `toolbar-expand` nor
`toolbar-collapse`; else it crossfades (`Motion.Long`, halves out and in) and draws a state the theme lacks unturned or
turned as before. The engine's toggles in the status panel are named by fcitx's icon (`BarIcons.engine`, on and off each a name).
The theme's styles matched to a key (`Cascade.of`) are kept by target, a key no selector names
as one with no key (the 26 letters share theirs), with what it inherits; `Cascades` keeps a theme's
cascade by the scenes it names (`flat` and not; what is typed only where the theme names it, so a
theme of no `@im=` makes no more of them; the last `Cascades.KEPT` = 32 used, as a theme naming many
scenes has one for each set of them met together), and a cascade keeps the looks the builder worked out of it for
a key (`Cascade.kept`: by board, id, role, classes and states, a `Cascade.KeptKey<T>` naming what is
kept under it). Kept a process too (main thread), for
a keyboard made again (each theme switch builds the input view): `SceneThemes` the last 4 themes read
and their `Cascades`, `TextKeyboard` a look's `AndroidTextMeasurer` and the last 4 scenes made,
`ScenePainter` the last 64 icons it inflated or rastered (`IconKey`: name, the theme icon's file or none, tint and
sizes), the least used let go first (all let go when night mode, density or font scale changes, not for the rest of the
configuration; with the theme icons read, by `SceneThemes.forgetAll`, when a theme's files are written over in place). A theme switched back to
reads, matches, measures and builds nothing again. The `Env` asked again on every change the views
show (a key typed) makes none of its slow parts again: `TextKeyboard` keeps a layout's shortcut names,
the marks' settings by what they are made of (the shortcuts by identity, the swipe layers, where marks
go, `charShortcutMarks`, the names) and the corners by the resolver and the key state they are read from (a table's labels,
the punctuation map, the user's long presses through the resolver's identity, Shift), so an `Env` equal to the last one is
equal at once. The canvas view keeps a key's pressed state and what its view said of its state with
its nodes, carried to the next scene by id and copy, and `CanvasFrame.faces` hands out its eight
answers made once: a frame allocates nothing a key.
What is kept is kept by the look's value, which names its files by path: a theme's file replaced in
place (a font or image written over under the same path) changes no key, so a kept look's measurer
keeps the old font's typeface and widths, and its kept scenes and themes are the old ones, until the
process ends or four other looks push them out, or a theme's files change: `ThemeManager.filesChanged`
lets them all go (`SceneThemes.forgetAll`: themes, measurers, icons, scenes).
Systrace sections: `scene` (the view asking), in it `theme`, `env`, and the builder's phases
(`expand`, `place`, `cascade.of`, `faces`, `content`, `paint`; `Phases`, `SceneTrace`), `measure
text` under them.

The scene's keys take their touches themselves (060-render-p2 S1): `BaseKeyboard` intercepts every
touch and hands each finger (`TouchTarget`) to the `SceneKey` the scene's
`keyAt` names (`SceneTouch.find`), a key by its `KeyRef` (id, and which copy of a split row's G or V). A
key's touch is the board crate's `KeyGesture` through engine-binding's `RustKeyGesture` (`CustomGestureView`'s state
machine taken out of the view), its platform two
ports: `KeyGesture.Key` (size, pressed look, what a tap or hold does) and `KeyGesture.Platform` (clock, buzz and sound,
`wakeAt`; `wake` returns the next time rather than asking for it, so the timer that fired cannot shadow it); when its
long press and repeat fire is the gesture's own (a time to wake at, `RustKeyGesture.wake`), the app's one timer a key has
(`KeyWakeTimer`, the `Platform`, the window's lifecycle scope found once) waking it. It is read
from the corner of the key's cell as a view's was from its own (a finger in a row's blank end is left of
it, as it was left of A's view). `BaseKeyboard.wire` gives a `KeyHandle` its sound (`SceneBehavior.sound`, the class a theme's `<sounds>` plays,
and `systemSound`, the system click it always had: `InputFeedbacks.soundEffect` → `RustKeySound`, board's `key_sound.rs`; a
key's own file, `<sound key="keys">`'s, is found as its scene is built, `KeyNode.ownSound`, set on its gesture at each touch, and comes before
its class; the theme's samples in `ThemeSounds`, a SoundPool on its own HandlerThread, made anew per theme and stamp, each
file loaded once whoever plays it), the space's and
backspace's swipes, its press, long press, repeat (⌫'s carrying its hold, `BackspaceHold`: one begun with something
typed stops once that is deleted: what is typed as ⌫ goes down told by `KeyAction.BackspaceDownAction` in its turn on the host's thread (another finger's
commit in the long press's wait does not count), each repeat decided in its turn there, both by `HostApi.composingCached`, the ⌫ swipe's test of something
typed (`PreeditEmptyStateComponent` is its main-thread mirror, which lags); a hardware Backspace's auto-repeat the same, in `FcitxInputMethodService.forwardKeyEvent`), double tap, swipes (`KeySwipes`) and popups: the
`SceneKey` made of its node's `SceneKeyDef` (`drawKeysWithScene`), so a key does what its view did
before S8a. Its press is shown by the canvas (`showPressed(KeyRef)`), a popup over it placed
at its face across and its cell down in the window (`popupBounds`), as a view's `bounds` were; glide
typing reads its cell (`KeyPlace`) (`SceneTouchTest`), a letter's key the one that sends it (`send=`), whatever its id
(a pack's layout names its keys as it likes), the first in the layout's order where two send one (`TextKeyboard.sceneLetters`,
R25r3 F7963). Without a scene nothing is drawn and no key
takes a touch (logged). TalkBack reads the canvas's `ExploreByTouchHelper`: a virtual node a key, all it says the scene's (ime-core's
`SceneA11y.of`): its text the label, its description the scene's `a11y` (an `a11y_*` name the app's
string; a letter "q, 1", label then corner), Shift's state (`a11y_state_shift_*`), the old view's
resource name by role (`KeyNames.RESOURCES`: `button_space`, `button_caps`…, what UAT and
`SoftKeyboardTest` find keys by) and in its extras its scene id and corner (`youmo.key`, `youmo.alt`:
not the hint, which TalkBack would read, 060-render-p2 U6); class FrameLayout, as the views', so no
role is read. What it can do is its `SceneKey`'s (`Host.key`): clickable, long clickable where the
key's wiring has a long click, the two actions where enabled, and a click or long click on the node is
the key's own `click`/`longClick`, which tell TalkBack `TYPE_VIEW_CLICKED`/`TYPE_VIEW_LONG_CLICKED`
on the node as a view's performClick/performLongClick did (a split row's second G or V on its own
node, though its wiring is the first copy's: `SceneTouch.click(KeyRef)`). A node with words is read a
character, word or paragraph at a time as a view's description was (`NodeReading`, `TextSegments`:
View.traverseAtGranularity's moves and events, its cursor, `ACTION_SET_SELECTION` a cursor only).
A key whose state changed (Shift) since the last scene is told as `CONTENT_CHANGE_TYPE_STATE_DESCRIPTION`
on its node. A corner not drawn is not told: with 符号位置 无 (`KeyMarks.At.None`) a letter's
`Texts.alts` is empty, so its node says the letter alone, as the view whose corner was hidden. The table of what each key
says, the views' against the nodes', is `SceneSpeechTest`: the same, a letter's two words in either
order (its view had no description, and TalkBack read its texts in the order the view laid them out:
letter first on a device, as the node; corner first in Robolectric at SDK 30 and up).
A scene's key's popups are the engine's too (060-render-p2 S2): `PopupComponent` gives a key the canvas
draws, and a theme that converted (else the built-in theme of its lightness, as a keyboard's), `PopupScenes`, and its bubble
(`PopupEntryUi.showScene`), long press (`PopupKeyboardUi`) and menus (`PopupMenuUi`, the edit menu
too) are a `PopupSceneView` drawing a small scene `SceneBuilder.preview`/`popup`/`menu` makes, its
sizes the engine's (`engine/Popups`: theme 3.0's in dp, its text dp, not sp; its corners the keys'
radius; a theme's `shape="bubble"` (a head over the key, a tail down from it), `path(…)`, `size` and `offset`
(060-render-p3 T4b) all inside the scene, the scene's bottom still the key's, so the placing is unchanged (its width whole
pixels at any `size`); a rectangle or a path moved down by `offset` reaches that much past the scene's bottom, below the
key's, drawn in the `outset`: over a bottom-row key the input view clips what goes past its own bottom (accepted, a
theme's choice to move it down); its shadow drawn, rules D4.7/D4.9, which the views' elevation had and Robolectric never drew
in their goldens; the view as large as the scene and `outset` round it for the shadow, placed
that much up and left of where the views' popup goes; the edit menu's lift, `MENU_LIFT_DP`, wherever
the scenes are). A focus moved is the scene made again, the key
in focus `Selected`; where it goes stays `PopupComponent`'s. The engine's entry points never throw
(`Parsed`); what it could not make is logged (`Timber.w`) and not shown, never a view instead,
and never a popup not drawn that a lift still types: the long press as one with no
popup (`unmade`, not in `showingContainerUi`); a focus it could not draw keeps the scene and the
focus before. A menu's icon is a `SceneIcons` name, a drawable's id read back only as a menu gave it. The symbol and emoji grids'
cells' popups are scenes too since S8a (`SwipePopupScreenshotTest`'s `canvas_*` goldens). A scene's popup has a node
a key for TalkBack (`PopupSceneView`'s `ExploreByTouchHelper`): its words, place, selected, enabled, its
class the view's (a text's TextView, a menu icon's ImageView), read a piece at a time as the views'
text was (`NodeReading`; not a TextView's line or page: one line, no page), and no click, as the views
had none (picked as the finger lifts; `PopupMenuUiTest.onTheCanvasEachCellIsToldAsItsViewWas`). The
harness reads its keys, which is in focus, its cells and text sizes, and a menu's icons from the scene
(`KeyboardHarness.popupChoices`/`sceneChoices`/`shownIcons`).

How a keyboard is drawn by the scene (060-render-p2 S4: the 14/18 keys first, S4b–S5 the rest the same way):
`BaseKeyboard.drawKeysWithScene(layout id)`, last in its init, does it for every keyboard (the only
drawing since S8a: no switch, no key views). A keyboard whose layout does not read still gets the canvas and
draws nothing (logged once; never the views again, U8: `SceneKeyDefTest.aMovedKeyboardWhoseLayoutDoesNotReadDrawsNothing`).
The layouts are read through a `LayoutSource` by id (`BuiltInLayouts`: `lib/keyboard-scene/src/commonMain/layouts/<id>.xml`,
copied by the build as raw resources `scene_layout_<id>`, `-` made `_`; a new one is named in three lists as well:
`lib/engine-rs/scene/src/built_in.rs`, `KeyboardFiles` of `ios/project.yml` and `harmony/tools/build-hap.sh`), each
once a process with the fragments it includes, kept by the source's key and the id: `SceneLayouts.source`'s
first, and where it has none or it does not read, one step back to the app's own (`fallback`);
a new layout's id has a `_`, which the name of a user's never has, so it cannot take one;
`invalidate(key)` has a source's read again. The source is asked each time (`ThemePackLayouts.current`): while a
theme 4.0 pack is in use, `ThemePackLayouts` (key `theme:<file>@<theme.xml's time>`, so a pack imported again is read
again; a theme change makes the input view anew) reads its `layouts/<id>.xml`, only for an id the app has outside the
boards the user picks among their own layouts (`PackLayouts.replaces`, commonMain, the theme maker's rule too: a pack
replaces 注音's, the emoji panel's…, never adds one; since 0.6.1 its `qwerty`, `k14`, `k18`, `nine`, `number`, `symbols`,
`KeyData.LISTED`, are layouts of the user's instead, below), and refuses (`LayoutDrawn.Not`, logged once,
the app's drawn) one that is not as typable as the app's of that id (scene `pack_layouts`: its `id` and `family`,
and every slot kind, function key of role backspace/enter/lang and digit key the app's has, its includes in place:
`LayoutCheck.kept`, and a `letters` board's a–z by id, `LayoutCheck.lettersLacking`; the custom layouts' whole check
`LayoutCheck.check`, the maker's page through the JS `checkLayout`, only warns of what a board lacks (`lacks`, told once
each by `LayoutLacks`, a number board's digits by what they type; such a file is `min-app` 0.6.3); its `Report.commits`, what the import's confirmation lists, are only the `commit:` texts the base does not
type: a key of a base key's id typing a text that key types is left out, another text or a key of its own listed; `LayoutWriter` writes a layout back as canonical text, `writeLayout` on the page); a
fragment it includes that the pack has not is the app's, a fragment of the pack's is read only by the pack's own
keyboards. Block by block: a bad `zhuyin-nine.xml` falls back alone (`ThemePackLayoutsTest`).

Every layout and theme the app has is read by Rust (engine-binding's `SceneFiles`, specs/rust-engine.md); Kotlin's
`LayoutReader`, `LayoutCheck.check`, `KeyData.of`, `PackLayouts.convert`, `PackSeparator` and `ThemeReader` are called by the
tests and the skins alone.
`LayoutSource.drawn(id)` is the one question of a layout to draw, `SceneFiles.layoutDrawn` with where it is from (`From.APP`,
`PACK` with the pack's fragments, `OWN`); its answer has all the app draws and types by (key data, fragments, base, fallback,
form, key nodes, the groups' and tables' keys) and the text given back to `RustScenes`. `SceneLayouts` keeps it, so the
second draw asks nothing; `SceneLayout.rowUnits` keeps the last env's rows, by what a `when=` can ask alone (`Env.placing`).
Where the library did not load (`SceneFiles.loaded`) the user's files are neither read, written nor deleted and not said to be
unreadable: their cards have their id, 信息 says `engine_unavailable_here` and a long press still offers 删除; an import says that too
(`CustomLayouts.Opened.NoEngine`), as does a restore of the layouts it left (`RestoreTexts.layoutsLeft`), and what is done once a phone (`ThemeSeparators`, `ThemeLayoutsToList`) returns before it
touches its markers, for a start that can (`CustomLayoutsTest`, `ThemeSeparatorMigrationTest`, `LayoutListFragmentTest`).

On HarmonyOS and iPhone the same rules are Rust's: board `theme_boards` gives a shell the pack's own layout of a board it
names (`ThemeBoards.layout`, `themeBoardLayout`), judged by scene `pack_layouts::own_board`, or nothing, and then the app's is drawn;
the panels' boards get their panel's place there too, so a pack's emoji board has room for the emoji. The candidates' place
in `expanded` is there whichever of the side's rows show, as Android's list is a view beside them: a page of rows for each way the rows'
`when=`s hold, the app's side where they ask more than two things. A theme's files are a stranger's, and iOS ends a keyboard at
60 to 70 MB: `own_board` takes no board of more than `MAX_BOARD_BYTES` of text, `MAX_BOARD_CELLS` or `MAX_BOARD_SIZE` (`cost`, the
fragment's rows counted at each include, before anything multiplies them; Android has no such bound), so the import refuses it and a
keyboard with the theme there already draws the app's. Raise them only with the memory of a keyboard measured. What is drawn of any
board's texts, the user's own too, is bounded in the scene (`content::share`: 64 characters of one, 500 of a board's
labels, shared evenly; the app's have 62 of labels at most), since iOS draws each character as its outline; a pressed key's bubble
and a menu's words are cut at the same 64, and what is read aloud keeps the whole label. The shells read a board
once, when it is first shown (iPhone `SceneSources.layout(_:of:)`, after the draw guard's `begin` and again for a theme imported anew, whose
`ThemeSource.key` is another; HarmonyOS `KeyboardActs.ofTheme`); a layout no scene can be made of is left for the app's
until the theme changes, and the theme stays: HarmonyOS's areas beside the board (side, filter bar, wide) by `KeyboardActs.areaScene`, on
iPhone by the light and the dark theme apart. A user's own layout comes first. The import's text is themes `layouts::drawn` and `said::confirm`;
`Shows.no_boards` names the boards a shell has no place for (iPhone: the wide screens' and the number row; HarmonyOS: the number row). A board
added to one shell comes off its `no_boards` together with a name in `theme_boards`. Key borders off reaches Rust as the env's
`keyStyle.flat` there; `wire`'s `flat_by_choice` makes of it what Android's `SceneBoard` does (the app's own themes keep the
space and Return, a pack's keys lose every face). A swipe's bubble (`preview_label::ask`) and the menus' cells
(`finger_menu::cells`) are Rust's too. Tests: `theme_boards/tests.rs`, themes `tests/import.rs`, `ThemeBoardsHarnessTests`, harness `KeyboardActs`.

A pack's boards of `KeyData.LISTED` become layouts of the user's (061-custom-layout §11, `ThemeLayoutsToList`, app
`data/layout/`): `SceneFiles.packConvert` (scene `pack_layouts`, the web engine's `convertPackLayout` too) judges one as a layout the user
imports (0.6.3, P9: reads, its includes read, `judge(typable = false)`: id and family; the loose check of §3.2, what it
lacks a `lacks` warning; a number board's pads as written, one without `pads=` those it serves, else `full`), id `t<FNV-1a of the theme name, 8 hex>-<board>`,
`based-on` the board, named 「theme · own name」 within 24, the pack's `grouped-bottom` written in, key names the rule
refuses (a key's, a variant's, a `<defaults>`' of the layout, a row, a pack fragment: `<id>/keys`, `<id>/<row id>`)
renamed `<id>/<key id>`, a group key of one of the app's names writing letters other than that key's (`appKeys`, as
LayoutCheck's held finds it) `<id>/<its letters>` (0.6.0's 17 keys' HJK on `g18/h`: a key of its own, its long press
its letters' as 0.6.0 drew it, since a user's layout's key of the app's name is the app's key), and the user's
`key_lists`/`key_swipes` under the old copied under the new (`RustKeySettings.renamedLists`); not made where its own `<meta min-app>` is newer than the app; a number board's pads as above (`forPads`:
without `pads=` written for `LayoutReader.PADS` but those it lacks a key of, none of them: `full`; with `pads=` as
written; what a pad lacks a warning); `Done.commits` its new `commit:` texts (§13, counted in the import's confirmation). Where it goes:
`CustomLayoutFiles.target` (ime-core, pure; L7 review S2) over the layout the pack's last conversion of the board made
where that file's digest is the one recorded (an update, the confirmation says 「替换已有的『…』」), else the default
id or the first free `-2`, `-3`… (the user's own or changed, another pack's of the same FNV kept; a file already what the board makes under that id is written over, so a run killed between its save and its record does not list it twice). `run(pack)` saves
them (`CustomLayouts.save`; none new past `MAX_LAYOUTS`) and records in `.converted` (`CustomLayoutFiles.record`: a
line `#l7` that 0.6.1 always writes, `file@stamp` a pack, `=<id> <board> <digest> <file>` a layout written; each key's
last line kept, the newest where full): the same pack again does nothing. Three ways: an import whose confirmation's
「一起导入」 is ticked (`ThemeListFragment`, listed alone and on for no input method; unticked, `notListed` records it, so a restore does not list
it; fewer listed than the confirmation said, a toast); at `ThemeManager.init` once an install
(`noBackupFilesDir/theme-layouts-listed`), every user pack; at the start after a restore of this app's backup, the packs it
brought not in its own `.converted` (by file name: a restored pack's stamp is the copy's), recorded by `UserDataManager`
in `noBackupFilesDir/theme-layouts-restored` (first line `switch` where the backup's `.converted` has no `#l7`: 0.6.0's,
a 0.6.1 beta's, none; else `list`). The first two of the start switch: `ThemeLayoutSwitch.plan` (ime-core, pure) chooses for each slot on the
board the pack in use stood for (the shown theme's pack, else the other slot's of 跟随系统深色模式; Q15: where both
have it the shown one's, the other's told as set aside) its layout where `RustImKeyboards.usable` (one not drawn, none; 双拼 not on groups other than
the 14 and 18 keys': 0.6.0 drew the app's there) and it lacks nothing 0.6.0 refused it for (`PackLayouts.Converted.Done.refusedBy060`, by `LayoutCheck.refusedBy060`: a slot,
⌫, 回车, 地球键, a digit, a letters board's letter (0.6.0's reader refused that board); 0.6.0 drew the app's for such a one: listed only, no confirmation there to tell it; one lacking
⇧, the space bar, 返回 or a grouped board's letter 0.6.0 drew, so switched), and the number/symbol prefs where the app's is chosen (a pref of a layout gone or of
another family counts as that, as the app's card says it: `PanelLayouts.missing`, one whose file does not read kept; the number keyboard's takes effect at the next input
start, L5); the notice is kept in
`internal.themeLayoutsUnseen` till it is seen (`ThemeLayoutsToList.tellUnseen`, as the engine starts and as the start
switches; said for its own `NOTICE_MS` 4 s, `EngineNotices.toldUntilSeen(ms =)` → `NoticeState::show` with its `ms`, the kinds'
times unchanged). The start's work is in two stages, begun after `addSeparatorsOnce` (ThemeManager's `packs`): `listAtStart` on a thread
of its own (each pack it takes converted again, `run(again = true)`: one a start that ended in the middle listed is
switched by its recorded id, kept where the user changed it since; saved, recorded, each layout read; seconds for a 26
keys', not on the main thread) under the object's lock, the start's files captured as it began; then `chooseAtStart` on
the main thread (renamed keys' settings copied, `plan` with the prefs, the 双拼 scheme and the themes in use read then,
the prefs written; then its end: the install's marker, the restore's names it took off `theme-layouts-restored`, others
recorded since kept, `theme-layouts-trying` deleted). Till then the keyboards draw the app's boards; the layout prefs
being in `remakeKeyboardsPrefs`, they are drawn anew as it switches. `theme-layouts-trying` holds the count of starts
that tried: one that ended in the middle (killed, as is common; its switch thrown) is tried again, `MAX_TRIES` 3 starts,
then given up (logged). `awaitStart` waits for the start to
end, both stages (`ended`): a theme import (`ThemeListFragment`, before it opens a pack) and 外观 → 布局's list
(`LayoutListFragment.items`). A restore (`UserDataManager.import`, `restoring = true`) waits for the listing alone and
drops a switch not yet made (`dropStart`) only once it is past its checks, just before it copies the backup's settings in;
a refused restore leaves the switch to be made (R26 F8134). A restore's record written
after the first stage is the next start's. `ThemeListFragment`'s 「一起导入」 runs `run` on IO and copies the renamed
keys' settings on the main thread too. The packs installed before 0.6.1 had
their `qwerty.xml` given the app's 分词 once (FB12):
`ThemeSeparators.addSeparatorsOnce`, run by `ThemeManager` before its first `listPacks` (Application.onCreate, main
thread; nothing of a pack read yet, so no cache is stale), at the first start the themes are writable, marked done in
`noBackupFilesDir/theme-separator-added` (not the prefs: a restore writes them over, and a backup of 0.6.1 brings packs
imported after); a restore of this app's backup older than 0.6.1 (`metadata.versionCode` < 5130) adds its packs to
`noBackupFilesDir/theme-separator-restored`, done at the start after (a pack of a name on it imported before then is
taken off; the first start, doing all, clears it). Each pack's file is rewritten in place as text
(`SceneFiles.packSeparator`, scene `pack_separator`: Shift's `when=` and a 分词 key after it, every other byte kept; the XML
reader's `offsets` say where), only where it reads, is judged as before, and drawn in each of composing × table shows
exactly one of the two as wide; staged in `v4/.saving/sep-*`, renamed over. It never throws: a pack that fails is left
as it was and the marker written all the same (`ThemeSeparatorMigrationTest`, `PackSeparatorTest`). One taken is read as the app
takes a theme's (主题只管外观, 061-custom-layout §19; `SceneFiles.From.PACK`, scene `key_data`'s `Mode::Pack`): what its keys do held or swiped (`<popup>`, `<menu>`, `alt=`, `long-press`/`swipe-up`/`swipe-down`/
`double-tap`, on keys, variants and defaults, and the keyboard's `popups=`) is the app's key's of the same name
(`BuiltInKeyData`, generated from the layouts and held to them by `BuiltInKeyDataTest`; a key of no name the app's of its
id on that board), a group key's corner place the app's key's of its name; what is written of them is not taken. Its
place, look, tap, group letters, role, name, `repeat=` and `swipe-axis=` stay the pack's. The boards 0.6.1 moves to
custom layouts (`KeyData.LISTED`) are read as those are, `From.OWN`. `SceneLayouts.of` drops what was
read of other sources once the source's key changes. The keyboard choices (the input method pages, ⋯'s 键盘) name
the theme's layout a keyboard is drawn with (`KeyboardLabels`, `keyboard_themed`, `注音（主题：大字注音）`, the name cut
at 24 characters; since 0.6.1 only 注音's two boards can be a pack's, the others' being layouts of the user's, `PackLayouts.replaces`); ids stay as the theme format names the boards (`k14/r1c1`,
`ThemeKeyNamesTest.everyKeyHasItsBoardsName`). `SceneBoard` makes the canvas view and its scenes
(the U8 fallback, the kept scenes, the marks' settings) for any keyboard; the keyboard gives its state as
`sceneEnv` (its `Input`, texts, marks; `GroupedKeyboard` through `TextBoardState`) and calls
`invalidateScene()` on every change of what the keys show (punctuation, address keys, the language key,
Return, the input method; a keyboard kept while another was shown is told the punctuation as it is now
when `KeyboardWindow.attachLayout` attaches it again, `PunctuationComponent.mapping`). What a key does: a keyboard moved wires each scene key from its node (U4 B; the keys and the touch that
finds them are `SceneKeys`, a node's key kept while it does the same and the layout drawn is the one it was made for:
another layout instance drawn (a pack's refused and the app's own in its place, or back) keeps none, a group's code being
its layout's (R25r3 F7962); a node whose table reads more of it than what it does keeps its key only while that is the
same, `SceneKeyDef.Table.reads`: 注音's `action:zhuyin`, typed as its face): ime-core's `SceneBehavior.of`
reads press, long press, repeat, swipe, double tap, bubble, long-press popup, menu, sound and axes from
the layout (the bubble's corner what a swipe types, or, on a letter key with a shortcut and no swipe of its
own, its own face, so the bubble names the shortcut as it is swiped to: 大千's symbols' `AltPreview(c, c)`; a key's
`preview="on|off"` over its kind, which gives letters and typing roles one: 注音九键's tones and `{punct:?}` `{punct:!}`
`{punct:~}` theirs though function keys, its slot none though a letter, as their views; the key's word over its
`<defaults>`, the board's `preview="off"` the last, `SceneKeyDef.onBoard`; what types and bubbles is what offers
its character's preset long press where none is written; a bubble shown as punctuation maps it, as the key's face
and what it types: `ZhuyinKeyboard.onPopupAction`, as `GroupedKeyboard`'s), and `SceneKeyDef` makes the `KeyDef` the old wiring takes (the `action:` table: `sym:`
keysyms by name, `layout:`, `picker:` (alone, the page shown last), `commit:`, `code:U+…`, `keypad:`,
`caps`, `shortcut:`, `reading`, `emoji-search:`, the bare words `lang`, `ime-picker`, `quickphrase`,
`unicode`, `space-long-press`…; `action:<name>` the keyboard's `sceneTable`: 大千's `action:zhuyin` the
code of the symbol the key shows and `action:tone-1`…`tone-5` a tone's (`ZhuyinKeyboard.placeholder`, which
reads 注音九键's too: a group's code by the symbols it shows, its tones, `zhuyin-slot` the separator while typing and
the comma key else; its groups write no `letters=` but `<popup from="group"/>`, their symbols the long press, made by the key's name `zy9/N` (`KeyDefaults.zhuyinGroup`, through the resolver);
which command a layout's word is and what `code:` types on HarmonyOS and iOS: youmo-board's `layout_tap::of`; the items of Return's `<menu>` there, `layout_tap::menu`); anything
else logged and doing nothing: `code:` a scalar value (U+10FFFF at most, no surrogate), `layout:` a name,
`emoji-search:` on or off, the reader and `SceneAction.of` the same test; a `send=` that reads as nothing
is no tap, not its group's code). A key that does the same in a scene made anew keeps its `SceneKey`.
A group key writes its letters (`letters="qw"`, 060-render-v2 §15): its tap is its group's code (youmo-board's
`LetterBoard`, asked by the keyboard's `sceneTable.group`, and with where the tap fell by `pressed`), its long press the resolver's by the key's name
(`g14/…`, `g18/…`: `KeyDefaults.grouped`, Q W 1 q w, the letters' built-in symbols above); a theme's group of no name gets the same built-in list, none the user can change (`SceneKeyDef.grouped`). The
app collects a layout's groups (`SceneGroups.of`, row by row, a fragment's where included) into a
`NineKeyLetters` and takes it as the keyboard is made (`GroupedKeyboard.grouping`, `SceneGroups.taken`,
060-render-p3 T9b): the keyboard's own groups (G14, G18), in any order (061-custom-layout L4: drawn as the layout
has them, each key its group's code, on 双拼's keyboards too), their codes and learning
unchanged, with each key's letters as the layout writes them, across, or stacked down (`LetterBoard::press` takes the place
of a tap along them; the engine's G14/G18 read a place along a key's letters: across, or down a key the layout stacks; `LetterBoard::typing_mark`, which `typingKeys` asks,
marks the stacked keys around a tap (`Near.stacked`), so a slip onto one is placed down it too, T9Segmenter.placeOn,
and the key tapped (`Touch.stacked`), whose height 双拼 weighs such a place by; the same on all three); on any of these keyboards (`SceneGroups.Typist`, KeyboardWindow: pinyin's, or 双拼's with or without the scheme's `;`) a grouping of its own that makes a
keyboard (`NineKeyLetters.custom` over `SceneGroups.written`, engine.md) is typed as such: each key's code
its key's place among the keyboard's groups (by the node's id; `CUSTOM_BLOCK`,
on 双拼's keyboards `SHUANGPIN_OWN`; a letter, or the same letters, on two keys each key its own), a leaning tap a code of `PLACES` (双拼's `SHUANGPIN_PLACES`) with where across and down its scene cell the
finger came down (`KeyGesture.clickAt`, `clickDown`; a click no touch made, the code alone), and the groups
told the engine as the keyboard is shown, not as it is made (`onAttach`, `EngineState.ownKeys`; the bridge's `syncOwnKeys` before
each key sets `NineKeyLetters.inUse` and `EngineSettings.ownKeys`, `configure` and `reload` keep them: `configure` the ones
synced, not others shown and not yet typed on, review L4 S3; `NineKeyLetters.ownOf`, none for the 14 or 18 keys' groups). Other groups told while
a code is typed on the ones before take over as `KeyboardPair` turns keyboards (ime-core `OwnKeysTurn`, `EngineBridge.turnAt`,
061-custom-layout L4): a key that is no own code (`CUSTOM_BLOCK`, `PLACES`, `SHUANGPIN_OWN`, `SHUANGPIN_PLACES`: a Backspace, space, the separator, a syllable)
stays with the groups before, unsynced, so it edits what they typed; their first code commits the code as Return commits it
(`HostCore.commitCode`, pinyin's letters as typed), not lost with the session made anew, then syncs; no reset, so
the next word keeps its 前文. None told after some (a fallback took them back) waits the same (review L4 N1): its keys
send the built-in groups' codes, which `KeyboardPair` turns at, the groups told before staying as a built-in grouping
leaves them (sticky). The field's composing text (English's word) is no such code and is left alone
(`KotlinHostOwnKeysTest`, `OwnKeysTurnTest`; the whole way, two keyboards to the real engine: `OwnKeysTurnChainTest`).
Anything else is refused, logged with why, and the app's own layout drawn instead (`SceneLayouts.builtIn`):
groups that make no keyboard, the other built-in keyboard's groups, and on 双拼's keyboards a grouping without every
key its scheme types (`GroupedKeyboardOwnGroupsTest`). The theme's board stays `k14`/`k18`.
A layout of the user's refused so (a file of an older build's rules; a pack's in the tests, `SceneLayouts.of` still taking one) is drawn as its base, the app's own (`SceneBoard.ownLayout`), and typed as it: the built-in groups'
letters, codes and leaning (`GroupedKeyboard` by the layout drawn, `BaseKeyboard.drawnLayout`, the settings
preview's `shownAs` too); the pack's groups are not told the engine (`onAttach` only where the pack's own is drawn;
a fallback found after attaching takes back what it told, `ownKeys` null; `PackLayoutRefusedTest`).
The refusal is remembered per layout (one pack's and id) and what of the env its rows are placed by: the size, the form,
the field, the input method, Shift, all a `when=` asks, not the texts, marks or keys' states (`SceneBoard.RefusedIn`,
in `layoutsRefused`, the last 64 used kept (one asked again moved last); a refusal in one field or state is not one in another, R25r3 F7922), cleared
with the scenes (`SceneBoard.forgetScenes`), and logged once: as what the keys show changes (most keys typed) only the app's own is made, the pack's not made to be
refused again.
A group key's long press is made as it opens (the resolver's, cached per variant and `KeyLists.version`); a key
that swipes no corner gets its row with no first. `letters` keep their rows (`"pq rs"` 2 × 2, a space a row):
where a tap leans and, P3, where the default label draws; the built-ins write their labels (`QW`, one
word centred), so no label is drawn by the rows yet. Whether a tap leans (按落点加权) is the layout's:
a group of two letters or more without `lean="off"` (`SceneGroups.leaning`, read whichever draws the
keys; k18.xml wrote `lean="off"` until 061-neighbour-18key); a layout whose groups are not the keyboard's, or none
read, leans as built in (G14's and G18's two-letter groups); the engine places taps of G14's
codes and a layout's own codes as `Keyboard.tapKey` (`Keyboard.tapOn` picks by the code sent alone), pinyin's 18 keys' as `Keyboard.pinyin18Tap` and 双拼's 14
and 18 keys' and its nine keys' digits' as `Keyboard.shuangpinTap`; the built-in 14 keys' taps are their `TAPS`
character, wherever down the key. A key of one letter a–z (`NineKeyLetters.weighs`: L, M, Q, the 18 keys' `l;`, a
layout's own) sends its place too where any group of the layout leans: it weighs nothing of its own, but a slip from it
onto a key of two has that key's letters weighed by where the tap lies on it (T9Segmenter, 061-neighbour-18key S1).

The number keyboard (S4b) is one layout, `number.xml`, for its one pad: `NumberKeyboard` gives `Input.pad` `full`.
Every number field has it (`NumberPad.of`), a phone's and a date's too since 0.7.1 (071-plan M4; 0.7.0 had a pad each
with its own column and gaps): what a field declares (decimal, signed, a PIN, a phone) is often not what it takes, the
one column holds the phone's and the date's signs, and a field drops what it refuses. A user's board naming the older
pads (0.6.2's `digits`, `signed`, `decimal`, `signed-decimal`, 0.7.0's `phone`, `datetime`) in `pads=` is read as for
`full` (`LayoutReader.MERGED_PADS`, with a reader warning); a key `when="pad=…"` of them never holds (a reader warning
too), so an older copy of number.xml lays out as its full pad did; a board lacking `-` or `.` is warned of (`pad-lacks`). The board has one
id, `number`, as the theme names the board (P3 styles `number/<key>`), each pad's
own `NumberKeyboard` drawing it. Its digits, `=` and `.` are `sym:KP_…`: the `action:` table sends
every `KP_` keysym with NumLock (`NumLockState`) (`keypad:`, a typing keyboard's
corner digit, stays Virtual). The board's `preview="off" popups="off"` are applied to each key
(`SceneKeyDef.onBoard`): no bubble, and a key of no name pops up no long press; a named key (`fn/…`, `num/N`)
keeps the resolver's list, the user's data (`KeyResolving.opens` does not read the board: the emoji panel's ，。, the pad's
space and digits); a menu written on a key pops up, so
Return offers Emoji as on every other keyboard (the views swallowed it: rules C 疑问 8, fixed on the
canvas alone, `NumberSceneGesturesTest`). ⌫ is right of 3, as on the nine keys (0.6.1); right of 9 `=` (`kind="letter" class="alt-text"`),
right of 0 `.`; number.xml has no gap since 0.7.1. A place a layout has no key for is a `<gap>`:
drawn nothing, the keyboard's fill showing (0.6.1, user 2026-11-13: 0.6.0 drew a faded key's face there, which
the 按键样式's spacing left bigger than the keys), no touch, no node. A 0.6.0 layout's `<gap look=…>` still reads
and is drawn nothing all the same, a theme pack's number.xml too (`NumberPadsTest`). The space is still `button_mini_space` to TalkBack (`KeyNames.BOARD_RESOURCES`, read by board).
Since 0.6.1 (user 2026-11-14 Q1-A, Q3-1) the pads are on the nine keys' frame,
columns 16 / 22 / 22 / 22 / 18, and the bottom row's first two places are the letter boards': `符` first (the
nine keys' key: `kind="function"`, its look and words), then the way back where the letters have 123 (`返回`,
`label="{back}"`, `Texts.back` = `picker_back`, as the panels'); since 0.6.3 `符 16 | 返回 22 | 0 22 | . 22 | ⏎ 18`,
返回 under 1, 0 under 8, `.` under 9; the lock is 返回 held, `long-press="panel-lock"` (`StickyNumbers`,
below): such a key takes the lock's states (`SceneBuilder.statesOf`), so locked it is `:locked`, draws a small lock in its
top right corner, or its top left where another mark (a swipe's icon) has the top right; with both top corners
taken it goes top left and that mark is not drawn (`Content.lockMark`, part `badge`, the look's `key:locked badge` in the accent) and is said 已锁定 with its
long click worded 锁定 / 解锁 (`SceneA11y`). A user's pad with its own `role="lock"` key works as before. Going 123 from the nine keys moves none of 1–9, ⌫, Return, 符; 返回 sits on 123
(`NumberPadsTest.everyPadSitsOnTheNineKeysFrame`). The symbol panel's row is the other way round (Q4-a):
`返回 | 123 | 锁 | 空格 | ⌫ | ⏎`, its 123 the letters' (words, function face, no `a11y=`, read 123). The emoji's
and emoticons' way back says `{back}` too (Q2; was ABC). A pack's own number.xml or symbols.xml keeps its own row.

Since 0.6.3 the pads' left column over rows 1–3 is a `scroll` slot (`list="number"`), the
pad's signs no keys of their own: one native view for every scroll slot and the nine keys' `nine-side`, `ScrollColumn`
(a `ScrollView`, a `HorizontalScrollView` for `direction="horizontal"`; `show` items in view, 16 dp, `altKeyTextColor`, a
command its `KeyShortcutLooks` icon), over the slot whose face the scene draws. HarmonyOS's `ScrollSide` and iOS's `SlotList` go across by the slot's direction too. `ScrollColumns`, one per keyboard on
`BaseKeyboard`, makes a column per slot by place, lays them out in the canvas's pass (`KeyboardCanvasView.slots`) and
reads what each shows from keyboard-scene's `ScrollLists.shown(kind, list, field, ime, composing)`: an
address field's `url`/`email` on every keyboard, else the slot's `list=` (a phone's or a date's field no longer
changes it, 0.7.1; a layout's `list="phone"|"datetime"` reads as `number` with a reader warning) (`nine-side`: `nine` or `nine-english`, pinyin's
syllables while typing); the items the user's (`ScrollListStore`, `scroll_lists`, above), read again as it changes.
A tap types `ScrollLists.typed`: the pads' `+ - * / , . =` the keypad keys they were (`KP_…` with NumLock, so the engine
commits a candidate first and no input method makes them full-width), the nine keys' marks as the punctuation keys
(held while 中文标点 is not known; English types a single one as its key), a `KeyCommand` run unless it reads the field
in a password. Touches: `BaseKeyboard.findTouchTarget` asks the columns first and hands a finger landing in one to it
alone, as its own target in the keyboard's per-finger dispatch (the keyboard intercepts as before: a child taking the
finger would have the others cancelled); a second finger on a column does nothing and voids the first's tap (not its
drag once the column has moved), one on a key types, a column's finger never glides. A press held `longPressDelay` without passing the touch slop or scrolling opens the item's menu, a non-focusable
`ListPopupWindow` (`IconMenu`, as every menu over the keyboard: a clipboard entry's, 清空最近's question, a toolbar button's, 键盘's and 清掉最近's, each place's one held by an `OpenMenu`; a focusable one, a `PopupMenu`, takes the editor's window focus, and a field that starts its input again on getting it back puts the panel and its undo away; `InputView.dismissMenu` closes them and a candidate's for back) anchored on the item as the candidate menu's, drawn as a system menu (icons and names; 移到最前 / 编辑这一列… / 删除「x」 named as the column shows it,
each a TalkBack action too): the finger's moves and lift after it do nothing, an item is run by a tap, the item stays
`activated` (the pressed colour) while it is open. Back only closes it (the keyboard stays; Android 16 sends no key for it, so `takeBack` registers an `OnBackInvokedCallback` while a menu is up), a tap elsewhere on the
keyboard only closes it (types nothing), a tap on the app closes it and reaches the app too (`ScrollColumnMenuTest.theMenuClosesWhen`). The board crate's `scroll_list_menu.rs` decides (ime-core's `ScrollListMenu` its values): the first has no 移到最前, an only
item no delete, all three faded for a newer `scroll_lists` or before the first unlock; a pick checks the column still shows
that category with the item at that index, else does nothing. Delete and 移到最前 are written back through
`ScrollListStore` and said on the notice bar with an undo (`ScrollListMenu.Undo`: the items before, put back only while the
list is as the change left it). The menu closes on another field (`toStart`), the column's category or items changing
(`update`), the keyboard detached or the input view finishing (`KeyboardWindow.inputFinished`); outside taps and back
are the popup's own. 编辑这一列… is `AppUtil.launchMainToScrollList`. Syllables have no menu.
On iPhone a column is `SlotList`, a scroll view of buttons; `ColumnFingers`, a gesture recognizer that only watches, gives
its touches to the same `ScrollColumnTouch` (`ffi-ios/src/key_lists_door.rs`: `ColumnTouch`, and `column_menu` over
`scroll_list_menu.rs`) and mutes the buttons' taps after a menu or a second finger, since UIKit gives each button its own.
`SceneView.place(column:)` keeps the view of a column drawn again (a drag goes on), and `columnPlaces` its place past a
visit to 123; `columnsToStart` is another field, the turn, a theme. The menu is `ColumnMenuView`, laid over the keys
and the bar both (`KeyboardPanels.lay(overBar:)`), so a tap anywhere else only closes it, and any panel laid closes it;
a keyboard cannot open its app, so 编辑这一列… says the page. Tested by `ColumnListsHarnessTests`, whose
taps go through the recognizer's own entries (`KeyboardHarness.tap`); the recognizer beside UIKit's drag needs a finger.
Where a column sits: another field shows every column from its start, the keyboards kept for later too
(`KeyboardWindow.onStartInput` → `toStart`); the same field keeps it. the board's `field_track::FieldTrack` tells which, the last
start only (a field in between is a new start): the same EditorInfo, else the same app, view id, input type, field name
and hint, a view id unset (a WebView made in code, say) only on onStartInputView's `restarting`, so such a WebView's inputs
alike in all are one and it left and come back to starts anew. A native list's rows sharing a view id (a cart's
quantity fields) are one field too: moving between them keeps the place. A list changed in place (a delete, 中文标点, the items
read again) keeps the place; the nine keys' syllables and a category changed start over. A keyboard remade (a turn,
a theme, a setting) starts over too: its columns are new views.
HarmonyOS (`KeyboardPage.fieldStarted`) and iPhone (`SceneView.fieldStarted`) go by the same rule, and by the last start only, a new
process's first being another field. IME Kit names no field, so there it is the same where all it tells of itself is alike
(`Typing.sameField`, as the number keyboard's keeping): boxes of a page alike in app, kind, Return and placeholder are one. It may tell another field's attributes before that field's
start (`toldAnother`), which alone would find them its own. On iPhone it is the
same document and kind (`StickyPad::same_field`). A list made anew starts where `ColumnPlaces` has it at rest (HarmonyOS), and
`columnsLeft` keeps the places past the controller, each showing being another (iPhone; not a pad's beside the keys).
Tests: `ColumnGap.test.ets`, `TypingHarness/theFieldStartedAgainIsToldFromAnother`,
`ColumnListsHarnessTests.testTheColumnStaysInTheSameFieldShownAgain`.

Any key in the `:disabled` state is faded the same way by the engine (`SceneBuilder.node`: every op of the face,
words and marks at `Popups.DISABLED_ALPHA`), and `SceneTouch.Pointer` takes no press on it (no tap, no long press,
no repeat; TalkBack's double tap does nothing either): 展开候选's page key that cannot turn is the one so far.

The small boards and cells (S6). Three more families: `emoji-search` (表情搜索's letters, its 返回 key
`emoji-search:off` labelled `{back}`, ⌫ `sym:BackSpace` repeating), `expanded-side` (展开候选's column: `page-up`
and `page-down`, `action:page-up|page-down`, then ⌫ and Return with its Emoji menu; ⌫ first, above the
pages, under the flag `backspace-top`, which `GridExpandedCandidateWindow` sets from the keyboard it opens over,
`KeyboardWindow.backspaceOnTop()` → `Scene.backspaceOnTop` (each platform's reader of the scene's bytes has it, youmo-scene's
`Scene::backspace_on_top`: HarmonyOS's `KeyboardActs.sideEnv` asks the keyboard under the page each time the column is built,
iPhone's `KeyboardPanels.toggleExpanded` as ⌄ is tapped): that keyboard's ⌫ in its top row, as 九键's, 注音九键's,
笔画's and the number pad's; only this family is checked with the flag on, elsewhere it is warned of; min-app 0.7.0 either way) and `number-row` (the
password field's bar row, ten digits `sym:0`…`sym:9`, `face="none" margin="false"`); each the keyboard's
`drawKeysWithScene(<id>)` over its `BaseKeyboard`. A keyboard's `sceneTable` is a `SceneKeyDef.Table`: its
`action:` names, and `repeat(press, node)`, a key's repeat as the keyboard has it (表情搜索's ⌫ tells a hold
from a tap: a hold clears the query and stops short of the field). `BaseKeyboard.sceneDrawsBase` (true by
default) says whether the canvas draws the board's base under the keys (`KeyboardCanvasView.drawsBase`): the
three small boards say no and sit on what their panel draws. A picker's bottom row is a layout of
its own (`PickerLayout`: symbols.xml in a panel, emoji.xml with 搜索, emoticon.xml without), its keys the scene's.
`ExpandedCandidateLayout.Keyboard.showPages(up, down)` marks a page key `:disabled` where the list cannot turn
(`GridExpandedCandidateWindow`). While 笔画/声调筛选 draws on the list (above) these keys are its only paging by touch. `NumberRow`'s collapse swipe (`checkGesture`) is still its own, seen before
the scene's touch; a swipe told as one cancels the keys' press.

`SceneKeyCell` (`input/keyboard/canvas`) is one key drawn by the engine on its own: a scene of a one-key layout
the view's size, in the keyboard's theme, its words `attrs`, its `states` and `marks`, no board under it.
It takes the size its `attrs` give, never the keyboard's 紧凑 or floating text scale. The symbol and emoji grids'
cells are these (`PickerGridAdapter`: label, kind letter, the grid's text size, a face and
margin where the grid is bordered, its a11y and `contentDescription` the item, set again on every bind), and a
popup over one is over its face (`SceneKeyCell.bounds`: the face across, rounded as
`KeyboardCanvasView.popupBounds`). In the symbol panel alone (`Density.Panel`) a symbol of 8 characters or more
(`https://`) takes two of the four columns (`PickerGridAdapter.getSpanSize`), as on iOS and HarmonyOS. 按键字符和快捷键's caps (`KeyCaps`) are too: their marks from
`SceneMarks.settings` and the cap's `Shortcut`; a cap whose long press is off fades its words alone
(`SceneKeyCell.labelAlpha`, 0.4, never `:disabled`), and the edited one is outlined along its face
(`SceneKeyCell.outline`, an `Op.Stroke` of the key's shape) in the keyboard theme's accent, so the caps are the
keyboard theme's whatever the settings' own. A label the engine cannot fit across its key's room is shrunk
alone, and one whose ink stands out of it moved back in (060-render-rules B §8a): a long 颜文字 is never cut.

What the scene is given, so it draws what the views would: qwerty.xml is
`lib/keyboard-scene/src/commonMain/layouts/qwerty.xml`, the one file the app copies and the engine's
tests read. A named key's corner is its long press's first as the resolver has it (060-keys-unify §3.4,
`KeyResolver`: the user's `key_lists` over `KeyDefaults`, shown as the punctuation maps it, the letter
itself under a table's labels), drawn as the mark of the way its slot is the first's (`MarkSettings.shortcuts`,
`BaseKeyboard.keyMarks`) and said from `Texts.alts` (`BaseKeyboard.keyReadings`, only where a way draws it);
the layouts write no `alt=` of their own (BuiltInLayoutLintTest); a table's roots or
names replace the letter through `when="roots"` and `{root:x}` (`SceneLetters.roots` of
`TableKeyboard.label`), in two lines at 0.55 above three roots, as the views drew them. A table's 确定
is `{confirm}`, the app's `key_confirm` (OK in English), as the view's text.

The scene is made only as the view draws (`onDraw`, timed at debug level): a touch, a press shown
and TalkBack find keys in the scene drawn last (made on the spot only before the first frame), and a
touch finds only a key whose view is VISIBLE (one hidden since that scene finds nothing). Each key's
node is the size of what it draws (`CanvasFrame.extent`: its cell, its shadow's blur, a stroke), and
which faces a frame draws at what alpha is `CanvasFrame.faces`. A key showing the theme's picture
(`Op.Picture`) is recorded where the view is over the picture's base; a pre-draw listener records it
again when that moves (one-handed to the other side, the floating window dragged). The painter's
`missed` (record again next frame) is set only while an image or the picture is still being decoded
(`PictureHost.decoding`), not for one that never will be (no host, a file that does not read).

No scene of the theme (one the engine refuses or cannot build): the built-in theme of its lightness
(`pixel#light`/`pixel#dark`, 060-render-p2 U8) is drawn instead, the whole of it: its look,
its fonts and measurer, its painter (`KeyboardCanvasView.Drawn`), none of the broken theme's; the
warning logged once a theme's look (`SceneBoard.fellBack`). That failing too (a layout that does not
read, the builder's problems), nothing is drawn and an error logged, never anything else; a new scene is tried as anything changes (`invalidateScene`). `SceneLayouts` keeps a layout
that did not read as such, not read again a frame; `SceneThemes` a look that made no theme (read and
logged once, not again each scene asked).

The row's indent before A and after L is the end key's touch area (the user's P0 decision in
060-render-v2 §3): a finger down there is A's, its swipes and long press A's, though it is outside A's
view (`theIndentBeforeAIsAs`). Before, with `expand_keypress_area` off, it was nothing.

How the canvas compared with the old key views pixel for pixel before S8a deleted them, and the performance gates and measurements of the drawing are no longer run: the old views are gone.

In systrace on the benchmark build (`atrace -a io.github.sraw.youmo.bench view`) a scene made anew is
0.79 ms at the median (`cascade.of` 0.06, `content` 0.14, `paint` 0.15, `measure text` 0.06), one
asked again 0.26; a debug build's was 4.9 ms, 4.2 of it the cascade, before the cascade kept its
matches. Four of 401 took about 21 ms, each in a different phase (a pause of the process, not a
phase's work). Making the scene a key at a time or off the main thread is not needed for its cost.

### Hardware keyboard

A key pressed on one hides the touch keyboard and shows candidates by the cursor; a tap on the field
brings the touch keyboard back (`InputDeviceManager`, upstream's). Chrome's web fields tell no input
method of a tap (no `onViewClicked`, no `onUpdateEditorToolType`), so the floating window
(`CandidatesView`) always shows, a keyboard button at its end — alone when nothing is typed, after the
cursor on its line where it fits, else under it (under it always, it covered a note's next line; in a
corner, an app's send button; before the cursor, what was just typed) — that brings the touch keyboard back (`showTouchKeyboard`), as Gboard's floating button. Where the editor tells no
cursor (no CursorAnchorInfo or a NaN marker: the bottom-left fallback, `CandidatesView.cursorKnown`) the lone
button stands at the top right (in RTL too), and it can be dragged: dropped with no cursor, its place is kept as fractions
of the window (`internal.keyboardButtonX/Y`), with a cursor only as an offset for the field
(the board's `floating_button.rs`); its
touch window follows the lone button once the cursor rests (150 ms), not at every report. The touch
keyboard brought back mid-field is started for that field (`InputView.startInput` from the
`InputDeviceManager` callback). With the touch keyboard up the window is GONE and takes no events
(`handleEvents` false). The host sends the bar's list or the window's page, never both (`setCandidatePagingMode`), and outlives
the service while a page of the app is open (`HostDaemon`), so a new service and a restarted host are told which; the service's news of the code moving into the field or out of it, or of a commit
kept (`codePlaceChanged`), redraws it only while it takes them: redrawn, it was shown, its lone button and
touch window over the app (at the top left where it had never been placed, a chat's back button under it;
LC-37). A new or resized window puts
the candidates in the corner till the field tells its cursor again (`placeCandidates`): the old window's place may be outside
it, and few fields tell unasked. The
keyboard last typed on going away (`InputManager.InputDeviceListener.onInputDeviceRemoved`, the
device id of the last key) brings it back too, hidden or shown: the configuration's `keyboard` cannot
tell, a device with one built in (the emulator's `qwerty2`) reports QWERTY throughout.

`KeyStates.fromKeyEvent` gives fcitx a modifier key's state as X11 does, before the key: Android
sets Shift in its own press and clears it in its release, so a lone Shift never matched itself.

The shortcuts are the app's, not fcitx's (`HardwareShortcuts` in ime-core, `quick_switch::QuickSwitch` in the board,
applied by `HardwareKeyboard` (app, `input/`) from `FcitxInputMethodService.onKeyDown/onKeyUp`, only in
a text field: not `EditorInfo.isTypeNull`, where the host has no focus and every key is the app's): a lone Shift tap (≤250 ms, fcitx's
ModifierOnlyKeyTimeout, nothing pressed between) and Ctrl+Space switch between the Chinese input
method and English, back to the Chinese one left; Ctrl+Shift (either order) goes to the next enabled
one. fcitx's own toggle went to the group's first, which here is pinyin (the first run puts it
first so a field starts in it), so from wubi it went to pinyin; the host ports none of fcitx's hotkeys
(TriggerKeys, AltTrigger, TogglePreedit, the group switch; `config/config` is not read), so the two
never both switch, and the setting below leaves the keys to the app alone. Ctrl+Space is
consumed where it switches: unconsumed, Android goes to the next system input method (seen with Sogou
and Gboard). Where it has nowhere to go (one input method, or English not enabled) it is no shortcut
and goes on, through the host (no hotkeys of its own), to the app (an editor's completion). The setting `AppPrefs.candidates.switchShortcuts` (实体键盘快捷键, on) turns all three off:
the keys then go to the host and the app as any other.
The input method's name flashes by the cursor (fcitx's ShowInputMethodInformation).

With the hardware keyboard every input method types the keys itself (since 0.6.1, handwriting being the
toolbar's switch and no input method, nothing is skipped by Ctrl+Shift nor handed to pinyin): pinyin on the
nine keys types them as full pinyin and the nine keys come back with the touch keyboard (HK-20); with
handwriting on, what is written and not yet put in goes in first, then the key (`InkOver.letter`, HK-48),
and the switch is still on when the touch keyboard comes back (uat/17-hardware-keyboard.md「手写和九键遇上实体键盘」).
`-`/`=` page the candidates while composing (`KeyRouter`, physical keys only).

HarmonyOS (`ime/Hardware.ets`, `ime/HardwarePage.ets`): the one panel turns into the window at the cursor (`FLAG_CANDIDATE`), which
the system does not show again by itself, and back. A tap in the field it is in is told by `keyboardShow` alone, which only shows
the window again, and the keyboard does not hear of a hardware one unplugged, so the window's icon is the only way back: while the
window stands in for the touch keyboard it is shown as each field wants a keyboard, before any key. That is `keyboardShow`, not
`inputStart`: a field an app only gives the focus (`enableKeyboardOnFocus(false)`) has the second alone, and nothing is to come up
there. It has to be shown anew each time: an app switched to hides it with the panel's `hide` alone, no `inputStop`. With 显示候选窗口 at
禁用 the touch keyboard comes back at that field, or at the next key; not where the field has gone while the page loads (HK-54, HK-61,
HK-62, HK-63).
Its candidates have what the bar's have: the code hint, 候选词注音 (`Readings.ets`) and, held, the menu and card (HK-73). The panel is as
big as `windowSize` says, so a line is `candidateHigh` for all alike (room for a reading always, as Android's `LabeledCandidateItemUi`), the
page tells `HARDWARE.widest` for 竖排, and an open menu makes the window `MENU_HIGH` higher: what is drawn in it and `windowSize` change together. The system refuses a panel
higher than 0.7 of the screen, so on its side the menu and 竖排's lines share what there is (`windowShares`) and scroll.

HarmonyOS's own long presses beside the keys (ArkUI's `LongPressGesture`: candidates, bar, clipboard, columns, emoji) take 长按延迟 through
`CandidateBar.ets`'s `holdMs(shown.fieldStarts)`: the argument only has them built again at a field's start, where the settings are read; one
without `duration` waits ArkUI's 500 ms. The clipboard search's ⌫ is handed to the keys' own ⌫ beneath (`ClipboardState.backspaceTouch`), so
that it repeats and swipes as set for that key, and let go as the search ends (`letBackspaceGo`; `KeyboardActs.fieldNow` counts a search as a
field, so no repeat reaches the app); `KeyboardActs` gives the query its ⌫ before the field, as the emoji search's.

The system refuses a `PasteButton` with any part off the screen: the clipboard's bar scrolls everything else and keeps 粘贴 whole beside it,
whatever the text size or the keyboard's width (TB-93).

Testing one (`uat/tools/emu-keyboard.sh`, the cases in `uat/17-hardware-keyboard.md`): the emulator only, never a container device such as redroid (it shares the host kernel, and a uinput
keyboard there is the host's too). The emulator's own `qwerty2` is an ALPHA keyboard (sticky Shift, `unicodeChar` 0
in the IME): register a USB keyboard with `/system/bin/uinput` (JSON `register`, vid/pid unknown so it
reads `Generic.kl`/`Generic.kcm`) and `sendevent` to its `/dev/input/event<n>` as root. Android 10 has no
`uinput` command: there the script registers the same keyboard with `/system/bin/hid` (uhid, a boot keyboard's
report descriptor), whose event node takes the same `sendevent`; `up` fails if no keyboard appears.

A number's, a phone's or a date's field opens the number pad (`NumberPad.of(EditorTraits.number)`:
every number field's, a PIN's, a phone's and a date's, the one pad `FULL`, its column `number`); `FieldPad` in `KeyboardWindow` maps the 123 key and
`Unchanged` to that pad within the field; a pad is never remembered, so the next text field gets its letters unless `StickyNumbers` keeps the number pad, below).

Whether the number pad stays for the next field is `StickyNumbers` (the board crate's, through `RustStickyNumbers`), one instance held by the service,
so replacing the `InputView` (a turn, one-handed, floating, a theme) keeps it; nothing is saved to prefs. Its modes:
- `Off`;
- `Armed`: the user opened the pad (123) in a field without a pad of its own; the next field of the same app keeps it
  while the keyboard stays up and that field is plain text (`EditorTraits.isPlainText`: `TYPE_CLASS_TEXT` but not an
  address, an email or a text password). Hiding (`onFinishInputView(false)`), a hardware keyboard taking over (counted
  as hiding), another keyboard shown, a field wanting letters (an email, an address, a password, a terminal's `TYPE_NULL`)
  or another app's field let go of it;
- `Locked`: the pad's lock (`panel-lock`, taken only while the current keyboard is `NumberKeyboard`; a letter
  layout's `panel-lock` locks nothing). Hiding and letter fields keep it (those fields show letters, the next plain
  field the pad again); 返回 tapped, 返回 held again, or a field of another app let go of it.

Its rules:
- The same field: the same `EditorInfo` object as the last start (`stickyInfo` in the service), or `restarting` with
  `VoiceCommit.sameField`. Started again, a field shows what it showed (`numbers_here`): a locked keyboard's letters in
  an email field stay letters through a turn.
- Another app is judged by the package of the next field that starts with the keyboard shown, not by
  `onBindInput`: the system binds the input method to whichever window has focus, so the home screen, recents or
  another app's dialog bind it without being an app switch to the user. A field in SystemUI (the lock screen's
  password, a notification's reply) is another package and lets go.
- A field's own pad (number, phone, date) shows and the mode stays; its 返回 then 123 does not arm.
- The lock's icon is set only on the current number keyboard (`syncLock`), after each change of mode.
- The emoji and kaomoji panels' 返回 sends `layout:Text` and lets go; the symbol panel's sends `panel-back`, back to
  the keyboard under it, and keeps it.

Address fields swap the comma and the full stop for `/` or `@` and `.com` (`AddressKeys`); a key's
digit or symbol goes in there as it is, what is typed committed as typed
(`RustKeyRules.typesAsIs`, in `CommonKeyActionListener`), but for a key the input method
types with (`InputMethodCatalog.readsAsKey`, HarmonyOS's and iPhone's `pending_input::reads_as_key`: the nine keys' digits, the `;` of every 双拼 scheme whose layout types it (微软), the pinyins' `'` and a
table's keys, 二笔's `;`, while something is typed, the table's from `Engines.tableKeys`); the nine
keys' separator and multi-tap are in `T9Keyboard` with decisions in `MultiTap`, `NineKeys`; its column is the
`nine-side` slot's `ScrollColumn` (above), `T9Keyboard` giving it the syllables and the English state.
A nine key's long press shows one row, its letters in capitals, its digit, its letters (A B C 2 a
b c, `Explicit.inRow` the digit's place: in that order, the digit under the finger, narrower keys
when they don't fit; owner 2026-10-20), each committed as it is (`CommitAction`, after the first
candidate), then in rows of their own above, no line between, its symbols (`KeyDefaults.nine`, `NINE_SYMBOLS`; the user's whole list in `key_lists` under `t9/N`, edited on 按键字符和快捷键's
九键 tab, shared by pinyin, 双拼 and English): by default 2–9's are the full keyboard's corner characters of their
letters, 1's the rest of 搜狗's column. `KeyDef.Popup.Keyboard.Explicit.symbolsFrom` sets them apart: shown
as Chinese punctuation maps them and typed as keys to the engine (`Commit.AsKey`), as the full keyboard's long
press is (the first candidate, then the mark: quotes in turn, brackets paired; `'` while typing is the syllable
separator, as there); 1's too (owner decision: the nine keys' 1 and left column follow the punctuation mode, what
shows is what is typed). With nothing typed 1 shows and types the first of that list (`MarkSettings.nineOne`, `keys/nine_one.rs`'
`face`: at most four marks in four full-width marks' room, `……` two, no `1`, command, variable or text over two characters; of the
defaults not `.`), its `KeyResolver` leaving it empty where the column's list (`BesideOne`) lacks any of ，。？！ (an address's, the
user's own), and the scene drawing it only over `{punct:,.?!}` on a `t9/1` beside a nine keys' column whose label no theme
hides; else ，。？！. What the key is drawn with is what it types: `letter_board.rs` `ones_marks` goes by the drawn
label. After such a tap the candidate bar offers the rest of the long press, ，。？！ after it (the board crate's `mark_offers.rs`; the glues
`MarkOffers.kt`, `Typing.offerMarks` in HarmonyOS's `Typing.ets`, `BarMarks.swift`), drawn as 联想 are with their ×: one picked
goes in place of the mark just typed, through 连按's `replacing`, and may be replaced in its turn; where that is no longer
before the cursor it is only typed. A replaced opener, or a pair typed whole and still empty (`EditingSession::before_cursor`),
takes its closer. Any other key, a write, a cursor moved by the user, ×, another field and the keyboard going end them; a
notice does not. None in a password, nor over a sum's result or what was just copied. The engine is not told, so space and
hardware digits pick none, nothing is learned, and its own candidates end them. A digit or a lone letter is never a symbol: the
long press has those already. In an address field the column offers what addresses are made of
(the `url` or `email` scroll list: `/` or `@`, `.`, `.com` …) in place of punctuation, pinyin's syllables still
while typing, from the same `address` both boards take from `KeyboardWindow`; the bottom row is as
always (keys of their own there left the space an eighth of the width, its label pushed off). (A probe with `adb shell input text` showed the nine
keys committing the pinyin as typed before a mark: that is a hardware key's path, not the screen's.)

Each of 拼音, 双拼 and English picks its touch keyboard. The choice logic is the board crate's `im_keyboards.rs`
(`RustImKeyboards`; ime-core's `ImKeyboards` has the values, and its code that asks, 用在…, the guide, a theme's layouts, is handed
the answers as `ImKeyboards.Rules`: never decide a keyboard in Kotlin again): `ImKeyboard` (`FULL`,
`KEYS18`, `KEYS14`, `NINE_KEYS`), `Chosen(pinyin, shuangpin, english)`, `choices(im, scheme)` (pinyin
all four, 双拼 all four but 14 where `has14(scheme)` is false, i.e. 微软 whose `;` is a
final, English full and nine), `effective` (a 14 chosen under such a scheme shows the 18 keys, the nearest), `fallback` (that
keyboard where it differs from the chosen one: `EngineBridge.configure` stores it as the scheme
changes, and `HostCore.configure` tells 双拼's keyboard anew with an `InputMethodChanged`, so the
view in use changes at once), `layoutOf` → `Layout`, and `session(im, keyboard)`.
The prefs are `AppPrefs.keyboard.pinyinKeyboard` (`PinyinKeyboard`: `Full`, `Keys18`, `Keys14`,
`NineKeys`; `Full`/`Keys14` stored as in 0.4; pinyin's 18 keys show `L`, no `;`, which only
微软 双拼 reads: `GroupedKeyboard(semicolon = false)`), `shuangpinKeyboard` (`ShuangpinKeyboard`, the same
four) and `englishKeyboard` (`EnglishKeyboard`: `Full`, `NineKeys`, key `english_keyboard`, never
following pinyin's); each is in `remakeKeyboardsPrefs`. The router's IM stays `engine-pinyin` on
every pinyin keyboard. The ⋯ panel's 「切键盘」 entry is `KeyboardPicker` (`show(anchor)`): the current
input method's `choices`, the one in use ticked; a pick sets that input method's pref, so the view is
rebuilt at once. No entry where there is no choice (a table with no usable layout of the user's; 双拼 under 乱序17).
乱序17 (`ImKeyboards.ownKeyboard(scheme)`) has no choice: `choices` is empty, `layoutOf` is `Layout.SHUANGPIN17`
whatever is stored, `fallback` null so nothing is written and the keyboard chosen before comes back with another
scheme; `KeyboardWindow.nameOf` makes it `TextKeyboard(board = "luan17")`, the scene layout `luan17.xml` (keys
sending the full keyboard's letters, its keys named `luan17/h` with their own key lists and swipes, D's list `+ D ð U`; `RustKeySettings.copied` (youmo-board's `renamed_keys`) copies the user's `full/*` ones over once at start, after `migrateKeyLists`, never over a `luan17/*` set, marking `#copied\tluan17` in both texts, a line 0.6.x skips, written on a new install too; theme styles by board `luan17`; a pack may carry its own `luan17.xml` as for 注音 (`PackLayouts.replaces`, an old one's `full/*` names read as `luan17/*` by `PackLayouts.aliased`; `judge` asks it for the letters the app's has, its 17),
no user layout stands for it: `ThemeLayoutSwitch.boardOf` null), no glide; the settings row hides where nothing is offered. The settings pages
show a section 「九键」 (`InputMethodSettings.NINE_KEYS`: 连按, 按键字母, one pref each, shared by
pinyin's and English's nine keys; English's 九键英文打法 first in it; 双拼 has no such section, its
letters the scheme's and no multi-tap; every nine key's symbols are on 按键字符和快捷键's 九键 tab) while 九键 is chosen, hidden and shown at once as 键盘 changes
(`Section.shown`, re-run by the page's refreshers; owner 2026-11-01: no row to a page of their own, none
on 按键). A hardware keyboard types full pinyin / the full layout whatever is chosen.

Layouts of the user's as keyboards (061-custom-layout §5, L3; what a platform's page offers its keyboard draws, a test a platform: board's `a_layout_is_drawn_in_every_slot_it_is_offered_for`,
ffi-ohos's `the_slots_offered_are_those_the_keyboard_draws`, ffi-ios's `a_layout_is_drawn_in_every_slot_the_page_offers`). `ImKeyboard.CUSTOM` with a string pref per slot
(`pinyin_keyboard_layout`, `shuangpin_…`, `english_…`, and the tables' one `table_keyboard_layout`, "" the full
keyboard: the tables' only choice); `PinyinKeyboard`/`ShuangpinKeyboard`/`EnglishKeyboard` gained `Custom`. The app's
`data/layout/CustomLayouts.read(file)` asks Rust of a file once while its time and size are the same, and its card, its
choice and its keyboard are all of that one answer (`CustomKeyboardTest.aLayoutIsAskedOfTheEngineOnce`). `CustomKeyboards.choice(id)`
makes it a `CustomChoice` of the stamp `"$mtime-$size"` through engine-binding's `CustomLayoutChoices.of`; Rust holds it
again to scene `layout::user`'s rules (what needs no scene: version,
identity, limits, includes, targets, its base board exists, names, the groups' shape, `hidden-chars`, `command`; a
board lacking keys is drawn as it is, a grouped one lacking letters on its own groups, `Groups.shape` alone asked by
`NineKeyLetters.problem` and `SceneGroups.letters`); one that fails is
`drawn = false`. `usable` is §5.1's table (a table only where a tap types every key of that table's codes: `TableKeys`, below); `effective(…, custom)` draws a layout not usable, not read or refused as its base
(`baseOf`: `based-on` k18/k14/nine, else the full keyboard), the pref left as it is; `shown` gives the built-in
`Layout` it is typed as (`letters` TEXT, `nine` *_NINE, a G18/G14 group set *18/*14, its own groups PINYIN14 or SHUANGPIN14) and the
`CustomChoice`. `KeyboardWindow` names such a keyboard `<built-in name>|<id>@<stamp>` (`KeyboardNames`), its maker
given the `id@stamp`; `TextKeyboard`, `T9Keyboard` and `GroupedKeyboard` draw `SceneLayouts.custom` (source key
`custom:<id>@<stamp>`, `CustomLayoutSource`: `CustomKeyboards.drawn`, none where the file is no longer the stamp's) in place
of their own, the base where it is refused (`LayoutDrawn.Not.fallback`: a board of its family, whatever the input method's
built-in one or its `based-on`; `Not.refused` is the layout as it would be drawn, for its card); `SceneLayout.base` (based-on) is what `ownLayout` and the marks go by, `form` what `KeyboardVariants` does.
双拼 on a reordered G18/G14 set is drawn as the layout has it and typed as the built-in keyboard (L4: `SceneGroups.taken`
takes the set; `grouped_as` asks `SceneGroups.letters`, the one rule). The
picker's `offered()` and the settings' lists add the usable ones as `Custom:<id>` 「17 键（自定义）」, the chosen one
that is not usable 「17 键（读不出，暂用 18 键）」 where its file is gone, does not read or is refused, 「17 键（这里用不了，暂用
18 键）」 where it reads (`drawn`) but this input method cannot use it (`keyboard_custom_unusable`). Only the layouts
turned on for a slot are among them (0.6.3): engine-binding's `OfferedLayouts`, by Rust's rules (youmo-board's `offered_layouts`), stored whole in
`keyboard_layouts_offered` (Keyboard category, so the direct-boot copy has it) as `@1` then a line a slot (`pinyin id id…`;
a later head or slot read as not stored or kept as written), `listed(im, chosen, all)` those on plus the current one,
never hidden. Invariant: `setImKeyboard(…, CUSTOM, id)` (the one writer of the current one: the picker, the settings
rows, 用在…, the 0.6.1 switch-in) turns `id` on for that slot; a keyboard of the app's chosen leaves the group as it is.
Nothing stored ("", a key missing, a later head): each slot's current one alone, written by `dropRetired`
(the first start of 0.6.3, the first after an older backup's restore); a direct boot reads it, writing nothing. A theme's
boards (`ThemeListFragment`, `Put.NEW`) and a `.layout` new under its id are taken off every slot
(`withoutAnywhere`: a restore may leave an id on whose file it could not bring); a delete too. 外观 → 布局: a card of
the user's says `OfferedLayouts.usedBy` (用在：…, on and usable, or current), tapped offers 用在… (`afterTicks`: ticked
anew on and used, left ticked as it is, unticked off and back on its base where in use), an import asks 现在就用在… of
the slots it is not on yet, 先不用 changing nothing (`ask`), a replace saying 「已更新…，拼音 照常用它」,
a delete puts each user on `afterDelete` (its base where it has it, else the full keyboard) and `forget`s the id.
`CustomKeyboards.all()` lists the folder and reads each file new or changed since (parsed, checked, its thumbnail made;
a stat each while unchanged): ⋯ and the settings ask it as they open, on the main thread, a known cost. An input start
reads none: `KeyboardPicker.offers` (the toolbar's 键盘 for a table) asks `CustomKeyboards.listed()`, `all()` as last
listed, listed off the main thread on one daemon thread as the service is created (`relist`) and again after each
save, delete or restore in the app's folder (`changed`, called by `CustomLayouts`). Only that thread writes it (a
main thread's `all()` returns its own), and a listing begun before a change is dropped (a generation count). It is
empty till the first listing ends, so a table's first input start just after the service is made can arrange its
toolbar without 键盘 (the next start has it); the toolbar is not arranged again for it. The settings that go with a
keyboard (the 九键 section of 拼音 and English) go by the keyboard drawn, `ImKeyboards.layoutOf`: a `nine` layout of
the user's shows them.

The number keyboard's and the symbol panel's layout of the user's (061-custom-layout §7, §8, L5): one string pref
each, for every input method (`number_keyboard_layout`, `symbols_panel_layout`, "" the app's; `panelLayout(Panel)`,
`panelLayouts()`). engine-binding's `PanelLayouts` (youmo-board's `panel_layouts`) decides: `drawn(panel, choice)` takes a `CustomChoice` of the panel's
family that is `drawn`, else the app's, the pref left as it is (`unread`: 读不出，暂用内置的); a number board is for
the pad `full` (`CustomChoice.pads`, `full` where it names none or only merged pads, 0.7.0's `phone`/`datetime` among them; `draws`). `AppPrefs.drawnPanelLayout`
reads it through `CustomKeyboards.choice` (a stat while unchanged). `KeyboardWindow.onStartInput` gives it to
`FieldPad.numbers`, and `FieldPad.shown` names the pad's keyboard `Number|<id>@<stamp>` (`KeyboardNames`, moved
to ime-core) where it draws it, the plain name else: one maker per pad (`NumberPad.layout`), given the `id@stamp`,
`NumberKeyboard` drawing `customLayout` in place of number.xml; a file replaced is a new stamp, so a new keyboard (the
older stamp's dropped, `KeyboardNames.stale`; the other pads' of the same stamp kept). The
pref is in `remakeKeyboardsPrefs`. The symbol panel is made once per input view: `PickerWindow` asks the choice as it
is made and at each `onAttached`, `PickerLayout.drawKeys(id@stamp)` putting a new board in place of the one drawn when
it changed (its `symbol-categories` and `symbol-grid` slots placed as the app's; slots, the nine keys' `nine-side`
too, are found by `kind=`, the id the layout's own, and a view whose slot the board has not is hidden). The layout's own pad checks (`pads=`, each pad's
scene, `pad-lacks`, `bottom-left`) are `LayoutCheck`'s at import (L1), as is `split-scaled` (L8: an `on-split="split"`
board's `split="halves"` row with other than 9 or 10 keys to halve in a scene, scaled when split, `ScaledRows`) and the held ones (`gestures`, `held-letters`, `held-popups`, below); the layout page shows the same findings, LayoutCheck run in JS (its 分组字母 box naming a key whose letters leave the app key's `<layout id>/<letters>`, `layout-edit.js`'s `setLetters`, as `merge` and `PackLayouts` do); as it is read only `LayoutCheck.loaded`. 外观 →
布局: a number or symbols card, the app's too, tapped offers 数字键盘用这个 / 符号面板用这个 (one refused under this
version's rules: why, not set), the one in use says 用在：数字键盘 (the app's where none is chosen; `layout_used_by_unread`
where it does not read, a file that does not read at all listed under the panel that chose it,
`PanelLayouts.listedUnder`; the app's card says `layout_used_by_missing` where the choice is no card of the panel's,
`PanelLayouts.missing`: its file gone), an import asks 现在就用作数字键盘吗？ (not where it is the panel's choice already:
said so), a delete puts each panel using it back on the app's. A restore takes no number board a pad of which lacks
what a field of it types (`lacks pad=…`, `CustomLayoutFiles.restorable`): as it is read no pad's scene is built again.

Their key names (061-custom-layout §9, §19.4, L6). 按键字符和快捷键 adds a card per layout of the user's an input method draws (letters, nine or grouped; one with no key of a character's name none)
(`ImKeyboards.inUse`: the slots' `shown(…).custom`, drawn ones, each once) before 功能键, and 乱序17's built-in board the same way while 双拼 is enabled with its scheme (`ImKeyboards.ownKeyboard`, the host's cached enabled list, none known yet counting as on, the tabs made anew once the host is up; its `luan17/*` keys are no other tab's), and 笔画's (`stroke.xml`) while 笔画 is in that list (none known yet: no tab till the host is up, unlike 乱序17's, whose scheme is chosen already: a guess here would flash a tab for an input method most never add; its 3×3 named `stroke/1`…`stroke/9` by the nine key it sits on, `<popup from="nine"/>` so its defaults are the nine keys' of the user's 按键字母, `StrokeKeyboard.onAction` committing a popup's letter or digit as it is, never as a stroke; its right column's 0 `stroke/0`, no popup so its defaults are the nine keys' 0's (none), but a character-form key where `fn/zero` is a function key (its up preset 长按首选, a list the user gives it adds a corner), yet no typing key, as `fn/zero` (`SwipeSlots.typesAChar`: a slide off it or a swipe to an empty way types nothing), sent as `action:stroke-zero`, `Keyboard.STROKE_ZERO`, which ends the input as ，does (`StrokeSession.ended`: each part's first candidate in, then 0), never a digit, which picks the tenth candidate while composing; youmo-board's `renamed_keys.rs` copies `t9/1`…`t9/9` once as luan17's does, marking `#copied\tstroke`, and `fn/zero` under a mark of its own, `#copied\tstroke0`, as 0.7.0's test builds have the first from before the 0): ime-core's
`KeyShortcutPages.of` makes its page from the layout (every named key and own-named variant whatever its `when=`, no
`fn/` names, each once; a built-in name its built-in tab's label, unless a group key's letters differ, an own name the
layout's literal or binding argument, a literal's first line), form `layout:<id>`, titled the layout's name; `KeyShortcutPages.sharedWith`
names the first other tab with the name, whose caps there carry 共用 and whose editor says 和「18 键」共用, its list
started and defaulted on the app's board of the name (`KeyCaps.defaultBoard`). Such a tab draws and resolves on the
layout itself (`SceneLayouts.board`: built-in, else `custom(id, stamp)` where drawn), sized by its base. A key of one of
the app's names is the app's key: a user's layout's `SceneLayout.nodes` are scene `default_marks::own_nodes`, those names'
nodes the app's board's (the fallback's), so its long press and corner never follow its
`letters=` or `alt=` (the layout maker's `defaultMarks` alike). An own name's defaults are the app's
key's of the same letter where its name ends in one (`wubi3/q`, `KeyId::own_letter`), its letters' list for a group key, else none.
`LayoutCheck`'s `gestures` warning says how many keys of the file write any long press, swipe, double tap or corner (one
line for the board), `held-letters` a group key writing letters unlike its key's (a key writing none has the app's),
`held-popups` a `popups=` not taken. Only taps are judged as texts typed (`hidden-chars`, `commit-long`, `commits`). SwipeFates names a custom keyboard by the layout's
name (`Made.custom`).

### What a layout says of a key, and what it may hold

A layout file says where keys are, how they look and what a tap types (`send=`); what a key does held, swiped or tapped
twice is the app's settings alone, on every platform, so that one page says what a key does and a layout shared with others
brings none of its maker's habits. `key_data::of` (keyboard-scene's `KeyData.of`) reads a file's
`long-press=`, `swipe-up=`, `swipe-down=`, `double-tap=`, `alt=`, `<popup>`, `<menu>` and `popups=` and drops them in
`Mode::Own` (a custom layout) as in `Mode::Pack` (a theme's); `alt="{sp-hint:…}"`, a 双拼 key's finals, is a label and stays.
What follows a key's role stays (`by_role`): 🌐's picker, ⇧'s double tap for caps, 返回's lock on the number board, the space
bar's. The app's built-in boards keep what they write: those are the app's defaults. No platform's touch code reads a layout's
gesture past this (Android `RustKeyResolver`, iPhone `SceneTouches`, HarmonyOS `KeyboardActs`/`KeyRules`), and the web layout maker
neither writes nor shows any: `withoutGestures` (`layout-maker.js`) takes them out of a file it opens.

0.8.0 used those of a key with a name of the layout's own. `Mode::Written` reads them once more (`layout::user::written`), and the
board crate's `file_gestures::moved` puts each the user has not set into `key_lists` and `key_swipes`; the layouts in use
first, as two may hold one name. The mark `#copied\tlayouts` in both texts says it is done (`done`): a second run, and a
start after a kill between two writes, changes nothing the user set since. A 0.8.0 backup's texts come without the mark,
so a restore moves again, never over what the backup set. A layout or a directory not read for now stops it without the mark, to be tried
again (Android `CustomLayouts.texts`); a file that is no layout does not. While it does, 信息 of the one unread says that
deleting it lets the others' move (`layout_page.rs` `UNREAD_HOLDS`, Android `layout_info_unreadable_holds`), and a delete runs it. Run by Android
`PrefsMigration.moveLayoutGestures` (each start and restore, both texts in one edit), iPhone `SettingsMigration.moveLayoutGestures`
(the app's start, a restore's end; swipes stored first, then lists; the keyboard only reads, computing the same in memory
till the app has run), HarmonyOS `LayoutGestures.ets` (the keyboard's settings read, the pages, `Restores.over`).

Lost, as CHANGELOG and docs/layout-format.md say, with no notice: what the settings cannot hold (a command on a long press or in a
`<menu>`, a double tap, a swipe's action no shortcut names) and all a key without a name (`shortcut=`) wrote, which the app cannot
set either. The keyboard without 完全访问 keeps what it moved in `ReadOnlySettings`, where any key the app stores since is the
app's again (`reread`). HarmonyOS's keyboard moves once for the same texts (`withLayoutGestures`).
Both texts stop at `MOVED_MAX`, 16 KB short of the 128 a backup carries, so the user can go on setting keys: ten layouts of 300 keys
with a long press and a swipe each fit. On the Mac, a release
build (`what_the_move_costs`): 1, 5 and 100 layouts of 40 keys 0.8, 4.9 and 72 ms, of 300 keys 7, 24 and 68 ms (full by then), and
from then on the two texts, read as a field starts, at most 5 ms, a swipe's lookup 5 µs.

A table may be typed on a `letters` layout with a tap for every key its codes use: `table_keys::TABLES` (Kotlin `TableKeys`):
五笔 and 五笔拼音 a–y, 自然码 and 仓颉 a–z, 二笔 `;`, `,` and `.` as well. Not asked for: `*`, a wildcard no code has, and 二笔's `/` and `'`, which no board of the app's has a key of. The first's
are in all the others', so one line, `table-none`, says a layout is no table's, else `table-some` names each table it is not
for. `im_keyboards::table_lacks` is what 用在… greys and says; a table chosen on a layout lacking its key draws what the layout
stands on (`effective`).

**A keyboard for each table** (N44, 0.8.1; Android, HarmonyOS, iPhone). Every table has the full, 18, 14 and nine keys (`im_keyboards::choices`) and the user's
layouts of `letters`, `grouped` and `nine` with all its keys: a group's letters count (the app's 18 keys' `;` beside l not, `NineKeyLetters::for_table`), a nine-key digit is
its phone letters. One rule for every keyboard, in no way marked as worse on one; the full one stays the default. `Report.tables` has each table and the keys it lacks, and `ims` says
`table` where one at least is typed on it. `layout-check/tables.tsv` holds the Rust check, the Kotlin one and the web page (`LM.tablesWords`) to the same answers: a change of `TableKeys` is one of `table_keys.rs` and of that file.
*Stored*: `wubi_keyboard`, `cangjie_…`, `ziranma_…`, `erbi_…`, `wubipinyin_…` (`Full`, `Keys18`, `Keys14`, `NineKeys`, `Custom`) and each with `_layout` after it, free text, so a later
version's value is carried (Android: `TableKeyboard` in `AppPrefs`; HarmonyOS: `common/Layouts.ets`; Rust: `layout_page::TABLE_KEYS`). "" or none stored: the table never chose, and is on `table_keyboard_layout`, the one all of them shared to 0.8.0, which is never rewritten, so that
0.8.0 finds what it had; nothing is moved over at an upgrade. A value not known, or `Custom` of no valid id, is the full keyboard (`layout_page::chosen`). `keyboard_layouts_offered` keeps its
`table` line and has a line for a table whose list differs (`cangjie id…`, of no id for none), which 0.8.0 keeps as it is. A backup that says anything of the tables' keyboards
says it of each (`settle_tables`): one of 0.8.0 puts them all on its `table_keyboard_layout` again. 五笔 86 and 98 are one choice.
*Drawn*: `shown` answers `Layout::Table18`, `Table14` or `TableNine` (a layout's own groups: `Table14` and the layout) with the app's `k18`, `k14` and `nine`. In a table (`when="table"`) these draw 拼 in 分词's place (the bottom row on the
nine keys), and `;`, `*` right of L or `;`, `,`, `.` in the nine keys' bottom row where the table reads them (`table-extra=`); for anyone else the scenes are as they were. While a code is typed the nine keys' 1 reads 万能 (`one_guesses`), or 1 under 自然码, which has no wildcard; while 拼 looks up by pinyin 分词, as pinyin's: the scene's `table` is the table's name (`wubi`, `ziranma`…). Roots or names on: under each `{group:}` and
`{nine-letters:}` label the engine draws the name of each letter (`expand.rs`, `Expand.kt`), on a user's layout too, never the roots, too many for a key.
*Typed*: `LetterBoard` (Android's `GroupedKeyboard` and `T9Keyboard` through `RustLetterBoard`) sends the core's codes for the board (engine.md, "On keys of several letters"): a tap with its place, a
held key's lower-case letter and a mark the table reads as itself, 拼, and on the nine keys 1 while a code is typed. A mark is sent so only where the table reads it (`TableKeyboard.keys`, asked of that board's session: `EngineState.tableBoard`):
as itself it would else be committed as ASCII.
Tests: board's `tests/table_keyboards.rs`, `letter_board.rs` (its golden rows `table`, which Android's `LetterBoardParityTest` holds its keyboards to), `layout_check.rs`, backup's `a_backup_says_of_every_table_what_it_is_typed_on`;
the harnesses' `aCodeTableTypesOnKeysOfSeveralLetters` and `testTableOnKeysOfSeveralLetters` (TBL-462, TBL-463).

Limits (`layout/check/`, `LayoutCheck.kt`, the reader's in `reader.rs`/`LayoutReader.kt`; the web page takes them from the wasm):
300 keys, 300 texts typed, 128 KB (`PackLayouts.MAX_BYTES`), 10 scroll columns of at most 20 items shown. A row wider than its board
is narrowed to it, indents and keys alike (`place.rs` `squeeze`, `Place.kt`), and told (`row-wide`). A file using what 0.8.0 refuses gets
`min-app` 0.8.1 (`FEATURES`: `limits-081`, `row-wide`), so 0.8.0 answers with 需要幽默输入法 0.8.1 或更新 (past 64 KB too, by the text's size in `check`; 0.8.0 looks at the size first and says it is too big, unless a theme around it says the version); changing a limit
means both `check` files, the reader, the feature, docs/layout-format.md and `web/theme-maker/skill/SKILL.md`.
On an arm64 emulator (benchmark build, medians, layouts of `uat/fixtures/layouts/many.py`, whose texts all shrink to fit; the
Mac busy) at 100, 200 and 300 keys: the import's check 332, 737, 740 ms; first drawn 75, 88, 96 ms, or 501, 718, 867 ms where no
text was measured yet; a scene made again 8, 9, 17 ms (4 at 40 keys); a key's press drawn after 50, 74, 49 ms.
`wire.rs`'s `Sizes` keeps a measurer's text sizes up to twice what one scene needed, not only `KEPT_SIZES`: 300 keys of
different texts that shrink to fit ask for some 12,000, and with a fixed cap every build measured them again (815 ms, not 17).
Tests: `layout_check.rs`, `key_data_of.rs`, `file_gestures.rs` and the first two's Kotlin twins, `AppPrefsTest`, `PrefsMigrationTest`, iPhone `SettingsMigrationTests`, uat KB-495, ST-600 to ST-602.

The 14 keys (`GroupedKeyboard`, `GroupedKeyboard.Name14`) are 拼音's touch keyboard when
`pinyinKeyboard` is `Keys14`.
A tap sends its key's code (`SymAction`, as a syllable is), on a key of two letters with where the
finger came down: `KeyGesture.downAt` (x / the key's cell width, `KeyGesture.Key.keyWidth`) at ACTION_DOWN,
made `clickAt` at ACTION_UP before `resetState` (NaN if the touch left the key or swiped past the
threshold; a few pixels' MOVE keep it), cleared once the click returns and at DOWN and CANCEL;
`BaseKeyboard.pressed(clickAt, action)`, which `GroupedKeyboard` overrides, sends `Keyboard.tapKey`
for it where k14.xml has the group lean (its `lean=`, above); pinyin's 18 keys `Keyboard.pinyin18Tap` where k18.xml does. TalkBack's click and a swipe's own Tap send the code alone (L and M their place too, above); a swipe its corner (1–0, `~ ! @ ?`), a
digit as a keypad key; a long press one row as the nine keys' (`Q W 1 q w`), the letters' full
keyboard symbols above. `'` is the separator key, ⌫ backspace, no ⇧, no glide. No 中/英 (R16 F4346,
owner 2026-10-26): English is the language key's round or the space's long press, as on the full
keyboard (with the language key off and the long press at its default, none: not handled, owner
2026-10-26); the bottom row's space takes what is left, ≥ 0.15 in every field. The syllables of the leftmost keys not yet taken are on the composing row's right
(`SyllableStrip`, id `code_row_syllables`, at most 60% of the row; the preedit is `code_row_text`),
from `EngineState.syllables` for the current input method; a tap takes one, backspace at the end
gives the last back. The composing row is 32 dp only while the input method shown has the strip
(`CodeRowHeight.showsStrip(layout)`: pinyin's and 双拼's 14 and 18 keys, 乱序17, 九键双拼; pinyin's nine keys
show their syllables in the column) and 18 dp in every other (`CodeRowHeight` in
ime-core, through `KawaiiBarComponent.preeditHeight(im)`); `InputView` sets it anew on each
`HostEvent.InputMethodChanged` and recomputes the keys' cap (`KeyboardHeightCap`), so the keyboard changes by 14 dp
between the two kinds (accepted, the user 2026-10-26) and never while typing in one; where the cap
binds (landscape, 很高) the area stays put and the keys give up the 14 dp instead. The settings
preview draws the full keyboard, with the thin row. The prefs are in `recreateInputViewPrefs`. The
bar's buttons keep their own 40 dp floor (`MIN_TOUCH_DP`), a different thing.

That is the embedded row (`ThemePrefs.codeRow` = `CodeRowStyle.Embedded`, 0.5.0's). With
`ThemePrefs.toolbarFillsCodeRow` (工具栏占满编码行, off) the toolbar stands over it too while it is empty: the board
crate's `code_row::toolbar_fills` says when (HarmonyOS asks the same), `ToolbarOverRow` moves the bar's top to the
row's and its height by the row's in the same layout pass, asked as the row's text (`PreeditComponent.onShown`), the bar's
face (`KawaiiBarComponent.onToolbarShown`) or the row's height changes. Only `IdleUi` empty or open fills; a suggestion or
the numbers do not. Its buttons are as tall as the bar, their fills no taller than ever (`ToolButton.backgroundMaxPx`).
The keys' cap and the keyboard's height do not know of it. On HarmonyOS `KeyboardPage.filled` does the same, not while
floating, where the row lies outside the frame. The iPhone's `Toolbar` covers the whole bar and
starts its row under the code's or, filling, at the top; a touch over the row is its buttons' either way. Its code row is
always in the keyboard, which the schema's fact `code_row_inside` says. The default,
`Floating`, puts the same `CodeRowUi` (wrapped: as wide as its text) in a `FloatingCodeStrip` over
the app, while there is a code: `InputView` adds it to itself, not to `keyboardView`, which floating
clips to its outline (`FloatingCorners`), and places it each frame from a pre-draw listener
(`CodeStripPlacement` in ime-core: outside the board's top-left as drawn, the bar's left less its
padding, so one-handed and floating it follows; under the board where there is no room above; at
most the board's width), hidden while a floating keyboard is dragged or scaled
(`FloatingController.moving`). The keyboard keeps no row for it (`CodeRowHeight.keyboardDp` 0, the
cap counting the bar alone); the strip is 24 dp, 32 with the syllables (`stripDp`). Whether the
syllables show is asked of the layout (`syllablesOwned(owns, showsStrip)`), no longer of the row's
height. Docked the service's touchable insets become a region, the keyboard's band ∪ the strip
(`InputView.codeStripRegion`), the content insets still the keyboard's top so the app never moves;
floating, the strip is added to the keyboard's region. The undo chip keeps off it
(`UndoChipPlacement` `stripTop` / `strip`) while it holds a code. With none (`PreeditComponent.label`: the input
method's name, up for a second after a switch, or a prompt, quick input's for one, whose code is in the app's field) the chip stays, its button under the finger going for it, and the strip
makes way (`notice_place::label_top`): at its usual place beside a short chip, past a wide one, hidden with no room there. The physical keyboard's `CandidatesView` is unaffected.

The row also says what a field took and never wrote (`FcitxInputMethodService.keptLine`, `RustEditing.kept` timing and writing it, woken by a `MainWake`, put after the
panel's line below by `forStrip`; [pitfalls.md](pitfalls.md#a-field-that-takes-a-commit-and-drops-it)):
`CodeRowUi.notice` (its length) makes a tap on that part of the line, and a screen reader's click on
the row, `writeKept`. The physical keyboard's `CandidatesView` shows the line and takes no tap.

`InField` (输入框里, 实验性, 0.6.1) keeps the floating layout
(`KawaiiBarComponent.codeRowFloats()` is `!= Embedded`, the same heights) and writes the session's code
(`InputPanel.code`) into the field as composing text: `FcitxInputMethodService.placeCode` asks
`CodeInField` (the board crate's, in `RustEditing`) where each code goes, decided as it starts and kept till it ends (field to
strip only), and `EditingSession.writeCode` writes it (`FieldCode`: a probe read before the first
letter, a read at its first report, read before each write an editor has not reported, four unreported
writes and it is out). The field takes it unless it is raw keys (TYPE_NULL), a password or a number's
(`CodeInField.takes`). Even then a code goes on the strip when it starts over a selection or with no
known cursor, or while voice's text is composing; and one with a private-use character in it (a
keyboard's own glyph, not text) floats from there on. A field that let it down
(rewritten, unread, input restarted by the app) floats it for the rest of its input (`CodeInField.fallBack`,
kept across restarts). Then the strip draws none of the code (`service.forStrip`), only the syllables
and hints, and the physical keyboard's `CandidatesView` none either; the address strip stays empty.
Every place that ended the engine's preedit in the field goes by `EditingSession.kind`
(`leaveComposition`): English's word finished as text, voice's taken away, the code taken away proven
ours or let go of. The engine's context reads leave the code out (`beforeCode`/`afterCode`). The
setting asks first (`ManagedPreferenceUi.Confirm`, the list's OK/Cancel note).

A tap on the code in the field picks its syllable out as one on the row does (PY-430,
dev/design/081-inline-syllable.md). The editor only reports a cursor amid the composing text that no write of ours
predicted; one an app put there by `setSelection` reads the same and is taken alike, while space's swipe and the
arrows move the engine's cursor first and are predicted. `code_row::field_tap_lists` (board; both platforms) decides:
before the code's end the syllable is listed (`tapCode`), at it the whole code comes back (`moveCursor`), as nothing
tells a tap past the end from one at it. A second tap where the cursor stands moves none and is not reported:
`onViewClicked` is what tells of it (`codeClicked`, at the row's own cursor: the strip may have moved it since), which
WebView and Compose do not send, so there the end, another syllable or the strip lets go. The syllable listed has the
highlight's background in the field (`FormattedText.highlighted`), which `EditText` and WebView draw and Compose and
Flutter do not, so the strip shows the code beside the field's while one is listed (`forStrip`). HarmonyOS's preview
text takes no styles, and its cursor goes to the end as it is written: `Editing::code_tap` tells a tap from the places
the writes passed. The field tells each once, in order (measured in ArkUI's fields and a web page; ArkUI's skip the
code's start at a commit), so one told tells of all before it and is free for a tap at once; one not told is waited
for 6 s (an app held up), and the place told last is the same telling for 1 s more. No place of the code's end is a
move of the user's till 1 s after it was told; where no code is and a commit left the cursor, it is the commit's. An
app that empties its field tells such a place too, so `Editing::code_tapped` takes the tap only where the code is
still read around it. The preview is written anew after it (a read before the cursor and the next tap want it at the
end), and the strip shows the code for the cursor amid it too (`code_row::beside_field`, `Editing::code_on_strip`).
iOS has no `InField`: a tap in marked text removes it all and tells the keyboard nothing.
Tests: `code_row`, `code_in_field` (board), `field_code` (ffi-ohos), `CodeInFieldUatTest`, `CoreTypesTest`, `PanelsHarness` (`aTapInTheFieldsCodeListsItsSyllable` and the three after it).

Pinyin's 18 keys (`Keys18`) are the grouped keyboard over `G18`, sending `Keyboard.pinyin18Key(code)`, a tap
`Keyboard.pinyin18Tap(code, at)` (a key of one letter too, its place for a slip from it; L; is just L on pinyin); 双拼's 18 keys (`shuangpinKeyboard == Keys18`) the same keyboard with 双拼's
codes, and 双拼's 14 keys (`Keys14`) the 14 keys' groups sending `Keyboard.shuangpin14Key(code)`, their taps `Keyboard.shuangpinTap(code, at)`; each
with the syllable strip and the 32 dp row. 九键双拼 (`NineKeys`) is `T9Keyboard`
built for 双拼: its digits send `NINE_SP`'s codes, its 1 key `'` while typing, a wider
space, no 连按 or custom letters; its syllables in its own left column, the strip off
(`ownsSyllables`; its 123 shows the strip), the row 32 dp as the 18 keys'.

Pinyin's nine keys send their own codes, `Keyboard.pinyinNineKey(digit)` (plane 15, 0xF0400+), for
2–9, and for every digit while typing: 1 the separator; 0 (and a key emptied of letters) ends the
input as 0.4's 九键拼音 did, the first candidate then the digit, which `Keyboard.char` commits after
it (the host swallows a code handed back; sent as a plain digit, the pair would read it as a
hardware digit and pick the tenth candidate). With nothing typed 0 is a plain `0`. Because the keys are codes, not
digits, a digit typed from elsewhere (the number row) in an address field goes in as it is even on
the nine keys. No key of the nine keys switches language: 🌐 runs the enabled list
(`enumerateIme`) as on every keyboard, the space shows 「拼音」.

九键英文 (`T9Keyboard.EnglishName`, a second `T9Keyboard` built with `english = true`) is fcitx's
English shown on the nine keys, whenever `englishKeyboard` is `NineKeys` and English is
however reached; the 九键英文打法 row is on English's page, shown only then. Its keys send
`Keyboard.nineKey(digit, upper)` (predictive, the engine's `Action.NineKey`) where
`ImKeyboards.spellsWords` says English suggests
(`t9EnglishTyping` Predictive, not a password, an address or NoSpellCheck, English's suggestions
on, read from `EngineState.englishSuggests`), a long press's letter then pinned into the word
(`Keyboard.nineLetter`, owner 2026-10-20), else commit letters by `MultiTap` themselves
(`CommitAction` replacing the last of a run), a long press's as it is. Whether a word is being spelled, for 1 (an
apostrophe then, else `. , ? ! ' -` in turn) and the column, comes from
`EngineState.englishTyping`. ⇧ stands where 重输 is, its state `NineKeyShift` (the board crate's, through `RustNineKeyShift`), lit by
auto-caps through `AutoCapsKeys`, which both boards implement. No glide on it.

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
   unless 简拼 is on) is greyed, shown off and says why while another page's option holds; the page reads those options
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

## Theme files (`data/theme/`)

A custom theme is `files/host-theme/<name>.json` and the files it names beside it, by file name
(a picture's source and its portrait and landscape cuts, key images, fonts). The json is format
**3.0**: `version` first, then `name`, `isDark`, `palette` (24 colours: the 21 of 2.1 and
`keyBorderColor`, `keyHintColor`, `toolbarIconColor`), `picture` (or null), `base`, `bar`, `keys`,
`text`. It is keyboard-scene's `ThemeLook` (`scene/look/`, with `LookDefaults` and `LookTheme`: the web converts 3.0 with the same code) one to one, read and written by the Rust scene's `look/`
(`CustomThemeSerializer` over `SceneFiles.lookRaised` and `lookSaved`): no field has a default, a field
missing or not known is an error, and so is a value out of range (`ThemeLook`'s own rules). The text is read as JSON
first (a key twice: the last; a byte order mark refused; what is none is refused in kotlinx's words, read again for them),
then its fields (a number in quotes or `8e0` for an int refused), within limits (1,000,000 characters, a string 4,096,
32 deep), which saved themes and imports all pass. In a Parcel it is `LookBytes`, the values alone. `keys.overrides` maps a key's name
(`KeyNames`: `<board>/<key>`, `*/<role>` for a function key on every board) to its own fill,
pressed face and label; a name no board here has (a later build's board) is read, kept and drawn
by none. A key's style is its board's own name, then `*/` (roles only), then its kind's; each field
falls through by itself (`KeyStyleResolver`). Every key a theme can reach has `KeyDef.name`, its
keyboard the board (`BaseKeyboard.themeBoard`, the scene key's id); `ThemeKeyNamesTest` holds the
two to `KeyNames`.

Reading an older json (`CustomThemeSerializer`, newest first: 3.0 ← 2.1 ← 2.0 ← 1.0): 2.1 → 3.0
keeps the colours and the picture (one portrait cut, its rect and turn, brightness; no blur), and
gives the default keys, text and a transparent bar (`LookDefaults.look`). The key style settings
before 3.0 were global (`ThemePrefs`' border, radius and gaps as the page's levels set them; the
stroke, ripple and the two panels' radii were hidden, never set by a user, so read as the defaults
whatever an old backup has, and removed with the rest); `ThemeLookMigration`
moves them into the themes by one rule: **a theme read in an older format gets the settings as its
keys** (`LegacyLook.applyTo`, while they are in the prefs and not the defaults), saved again as 3.0 with
its mtime kept. A 3.0 theme is never changed by them, so a backup from before restored (the
settings come back with it) leaves the themes made since as they were. `ThemeLookMigration.settle`
(copy a built-in theme in use with them, once a theme however many slots have it, a failed save
too; put the copy in its place, remove the settings, tell once) runs at `ThemeManager`'s start (`settleKeyStyle`), not while the themes are not
settled or a migration's write-back failed this start (`ThemeFilesManager.rewriteFailed`): a copy
not saved leaves its slot and every setting for the next start. A Monet theme in use is not copied
(its colours follow the wallpaper): the settings are kept, encoded, as hidden `monet_key_style`
(`ThemeLookMigration.MONET_KEY`), and Monet's look (`Theme.Builtin.followsSystem`) is the defaults with them
(`ThemeLookMigration.monetLook`). The page's 按键样式 has four settings of its own, new keys (`key_border_choice`, `key_h_spacing_choice`, `key_v_spacing_choice`, `key_radius_choice`; not 0.5.0's, which the migration reads): each 跟随主题 (the default) or a value over the theme's `blocks`, the across or the up-and-down half of `gap` (`h`/`hLand`, `v`/`vLand`), `radiusDp` (ime-core's `KeyStyleChoice`; a block theme made flat gets a transparent bar's colour, as `LegacyLook.applyTo`); then a line on what following means (标点位置 moved to 按键).

0.5.2 had one spacing, `key_spacing_choice`: `ThemePrefs.migrateKeySpacing` (from `ThemeManager.prefs`, at every start, so a restored backup's too) moves it into both, each the same level by name, a stored one kept, the old key dropped (`KeySpacingMigrationTest`). The levels are stored by enum name, so one added keeps the others' meaning: 纵向's 很紧凑 (`VeryCompact`, 0.6.1, `KeyStyleChoice.V_VERY_COMPACT`, 2 dp upright and on its side, as 横向's 紧凑) is up and down only, and a version without it reads it as following and writes 跟随主题 back over it (`readOrReset`): reset there, not kept.

At the keyboard height 紧凑 the room above and below a key is `Gap.vCompact`/`vLandCompact` (keyboard-scene, `Gap.COMPACT_V_PERCENT` of it), which `LookTheme` writes as `@compact key` and `@compact @landscape key` insets, so it holds for the theme's gap and a chosen level alike, and the keys get the room (the board's height is the level's); the built-in theme files carry the two lines (`BuiltinThemeEquivalenceTest`).

A 4.0 pack gets the key style settings key by key in the scene (`Env.keyStyle`, below), the vertical level shrunk at 紧凑 by `Gap.compact` there too; at 跟随主题 it is drawn as its file says and its author writes `@compact key`.

HarmonyOS has no Monet theme, and `system()` in a theme takes its fallback (gap P90). Looked into 2026-12-25: an app may call
only `wallpaper.getColors` (no permission, deprecated since API 9); its successor `getColorsSync` is the system apps' alone. In
OpenHarmony's source the old call has no such check and gives one colour, the wallpaper's main one. The emulator (6.1.0.126, API
24) cannot tell what a phone does: `canIUse` says the wallpaper is there, but the module is undefined and a call throws, so any
use has to be guarded or the keyboard crashes. To be tried on a phone: whether the module is there, whether `getColors` answers a
third-party keyboard, whether the colour is the wallpaper's or a constant, and whether `on('colorChange')` tells of a new one. No
answer there, and the gap becomes 做不到.

### Drawing a theme

A style property added to format 4 goes into both readers, as Android reads and writes themes with Kotlin's and every platform draws
with Rust's: `PROPERTIES` and the value's check in `theme/values.rs` and `Values.kt`, both writers, `cascade.rs` where it is asked for, and
which parts read it in both `ThemeReader`s (elsewhere it is warned of); then `docs/theme-format.md`, which `ThemeFormatDocTest` holds to the
code, and the theme maker's panel and skill.

All the keyboard draws reads `ThemeManager.shownLook(theme)`: the theme's look under the 按键样式 settings (the theme's own when all follow it; one cached look, the same object while the theme's look and the settings stay, as `ThemeAssets` keys on it). Every reader under `input/` and the theme page's preview use it, even those that read colours only, so a guard test (`KeyStyleThemeTest`) can forbid `.look` there. A theme's thumbnail, export, save and the migration read `Theme.look`, the theme's own.

Every key is drawn by `ScenePainter` (`input/keyboard/canvas/`) from the scene's ops: shadow, fill, border, the pressed
face apart. A fill is a colour, a nine-slice image (`NineSliceLayout`, drawn at the sample it was decoded at) or the
picture showing through (`ThemePictureDrawable`/`PictureHost`: the picture as `PictureWindow.centerCrop` lays it under the
whole keyboard, found at the view's place in the window, so a key, the bar and the base line up). ime-core's
`KeyFaceGeometry` is left to the theme list's thumbnails (`ThemeThumbnailKeys`). The bar is none (blocks: the base shows),
its colour, or the picture's part; panels (expanded candidates, clipboard, status area) use the bar's
colour only over flat keys (`ThemeColors.panel`). Key text is `keyScale` of its size in the theme's
font (`ThemeAssets.typeface`, the weight asked); hints, marks and the bar's icons take
`keyHintColor` and `toolbarIconColor`.

The app's own panels take what the theme in use sets of them (060-render-p3 T7b; §16: their native
views know the colours and a few properties), read through `ScenePanels` (input/keyboard/canvas) from the
engine's `PanelLooks`, whose defaults are the look the app worked out itself before, so a theme 3.0's
looks as it did; the scenes are the window's (`SceneWindow.scenes`: not `@floating` nor a placement's), a fill a
colour alone (a picture's warned of and ignored), and a look that made no theme has that
look of before worked out of its colours. `clipboard` (fill, radius, color): an entry's card and a split
entry's pieces (`ClipboardEntryUi`, `ClipboardChunksUi`), not set the `clipboardEntry` colour, the keys'
text, half the keys' radius (as 按键圆角 sets it, whatever `@flat`: the P2 rule, once
`ThemeColors.entryRadius`). `picker` (fill, under the grid) and its part `categories` (fill, color; the one
shown `picker:selected categories`): the symbols' column (`PickerSideUi`: the bar's colour, the one shown
the keyboard's, the text the keys' at 60% and, shown, opaque) and the emoji's tabs (`PickerTabsUi`: on the bar, at 50%).
`editing` (fill, radius): its buttons (`TextEditingButton`), not set the keys' colours, blocks or the flat
grid of lines as the keys (a radius then nothing), the corners twice the keys' dp as as many px (its old
setting's look), pills where the keys are; a fill set is a block whatever the keys. `voice` (fill, blur 0–25 dp) and its part `mic` (fill, icon-color): the mask's
colour (not set, the keyboard's at `PanelLooks.MASK_ALPHA`), its frosted glass (`VoiceGlass.Blur.of`: three
box blurs of the radius, as the picture's, on the keys taken 2 to 8 times smaller, under 4 px a little more; 0, none, the keys plain
under the colour; not set, the glass of before), the microphone's bubble and bars (the accent colour at
`MIC_ALPHA`, and whole). The glass is one picture of the keys taken once on every API: RenderEffect is API 31's
and blurs a view's own drawing, not what is under it. The bars (`VoiceWaveView`) step on the vsync about 30 times a second and are drawn only when one moves half a pixel (quiet, they are dots that do not change): where the GPU has no partial updates each frame redraws the keyboard's whole window, at 60 a second more RenderThread CPU than the recognizer's. The ink written over the letters is the
style of 0.6.0's handwriting pad (`handwriting/pad`'s `ink-color`, `ink-width` 1–8 dp; `ScenePanels`, the board itself
gone, its other rules and layout warned of as doing nothing): its colour where it stands out from the letter keys
3:1 (`HandwritingMode.inkColor`), else the keys' text; 3.5 dp unset. `grid` / `grid-color` are warned of as doing nothing.

`ThemeAssets` (`data/theme/`) decodes off the main thread and caches for one theme's files at a time:
the picture once an orientation at the width it is drawn (halved while wider, and till it is at most
2048² pixels and 4096 high, so a 4096 cut is not held whole), its blurs from that (`BoxBlur`), each
once a width it is drawn at within a tenth (the last three widths a blur is drawn at kept, never one still being made or waited for; a floating keyboard's blurred as much as the docked one),
decoded ahead when the theme is picked and when the screen turns at every blur it shows (`prefetch`,
`ThemeLook.pictureBlurs`; where nothing draws the picture sharp it is let go once no blur is still being made of it, up to
16 MB, and decoded again, as fine, for another width's blur; decoding and blurring outside the cache's lock, one decode a picture however
many ask; a prefetch run after another theme was picked decodes nothing and keeps nothing). A view
drawing does not wait for a picture another thread decodes (`pictureOrLater`): it draws the same picture as
much blurred for another width where one is kept (`standIn`; a key drawn so is not kept recorded), else the colour, and
is drawn again once it is in; a board's key
images when the board is made (`boardImages`, the names it can reach: `KeyStyleResolver.imagesOn`; a
keyboard of no board name, the number row or a search's keys, its kinds' and roles'), at the sample
`KeyImageBudget` gives, the boards least recently made dropped past 24 MB; fonts once. A file that
does not decode, or runs out of memory, is none (its colour drawn). A theme of other files (another
picture, a crop, a key image) drops it all, a theme of none too (a plain theme picked lets a picture
go); a colour, brightness or blur changed keeps what was decoded. A save, a delete and an import clear
it (`ThemeManager.filesChanged`: a file of the same name may have new bytes) and count a `generation`;
the theme in use written anew is told as changed even if it reads the same (imported again with another
picture), so the keyboard and the settings' preview are made anew with the new files. `PictureHost`
asks it once a blur, base size and generation, then lays the picture by the views' places added up from their parents (the
window asked only under a scaled view).
The theme list's thumbnails (`ThemeAssets.thumbnail`) are its portrait cut decoded 160 dp wide on the
same thread, blurred as on the keyboard, 12 MB of them kept; one that does not read is not kept.

The app does not edit themes (user, 2026-11-03). 新增主题 is a menu (`ThemeAddMenu`, 060-render-p3 M5,
replacing 0.5.x's import picker opened directly): 导入主题文件, the import picker; 在网页上制作 (a second
line 做好后回到这里导入), the web theme maker (`web/theme-maker`, `Const.themeMakerUrl`,
https://sraw.github.io/youmo-ime/theme-maker/ as `pages.yml` publishes it) opened in a browser by
`openUrl`: the app has no network permission, so no WebView. The user docs link the page too. A theme file is `<name>.theme`, a zip inside (user, 2026-11-04, so it is not taken for any zip): exported under that name as `application/octet-stream` (a provider may add `.zip` for `application/zip`), and the import picker shows every file (`*/*`, `.theme` has no MIME type) and takes only a display name ending `.theme` (ime-core's `ThemeFileName`; `.zip`, an earlier 0.5.1's or the page's, or no name, is refused with `exception_theme_filename`, which says to rename it). An export is always a theme 4.0 pack (below). The theme list
applies, imports, and on a long press exports or deletes one of the user's (Monet exports
`Theme.Builtin.toCustom()`: its colours now and the key style it keeps, fixed, named as 0.5 named it,
`MonetLight#<primary>`). A built-in theme of two versions is one card (`ThemeCards`, the theme page's
list and the light and dark slots' dialogs alike): a small 浅/深 on its thumbnail shows the other version
and picks nothing (its touch target 48 dp, the chip in its corner; read out as the version shown and what a
tap does, `theme_version_*_switch`), a tap on the card picks the one shown; the version a slot or the theme
in use is shows, and its mark only while it is shown (dark over light over in use; a slot's dialog opens on
the slot's version and keeps the theme picked, not the card: `SimpleThemeListAdapter.selectedTheme`). A custom theme an older build's edit page
made is listed, used, exported and deleted like any other. Thumbnails (`ThemeThumbnailUi`) draw four rows of the
theme's keys in little (`ThemeThumbnailKeys`, colours only: no key image decoded) over its base
(its colour, or its picture: `ThemeAssets.thumbnail`).
In each built-in theme the first candidate and a popup's or menu's chosen cell stand 3:1 from what is under them, a candidate's number 4.5:1
(`chosen.rs`'s `what_is_chosen_reads_in_every_built_in_theme`, which lets Pixel's and AMOLED 黑's popup off at 2.75: Android's own blue and teal, left by the user, as the Enter key's pair in the colour themes' menus). A bar button that is on has only its icon's colour, as the
user chose; `tests/bar_on.tsv` holds that colour, so one a theme moves for the cells above needs another name for the bar.

**Built-in themes** (060-render-p3 T3) are theme 4.0 files, `lib/keyboard-scene/src/commonMain/themes/`
(material, pixel, monet with `variants="light dark"`; amoled-black dark only; nord, deep-blue, monokai
are kept there for the web's starting points and the tests' packs, not listed by the app since 0.6.0),
which the web reads as well; the build copies them as raw resources `scene_theme_<name>` (`-` → `_`)
beside the layouts. **Built-in packs** (060-builtin-themes) are theme 4.0 packs with pictures, sounds and
effects (简蓝 … 多巴胺), raw resources `builtin_theme_<id>.theme`: `BuiltinPacks` unpacks them once a
version into the device-protected storage's `noBackupFilesDir/builtin-themes/v4/<name>/`
(`createDeviceProtectedStorageContext()`: so the packs are there before the first unlock too) and lists them as `Theme.Pack(builtin = true)`
through the same `ThemePackFiles.list` as the user's (`ThemeManager.BuiltinPackThemes`, listed last); never
deleted, exported as a pack is; one of the user's of the same name (imported before) is listed instead, an
import of such a name refused. The names the settings had for the dropped ones (`BuiltinThemeFiles.RETIRED`,
and `LEGACY`'s 0.5 names of them) move to the closest built-in pack (`ThemePrefs.migrateThemeRefs`) and stay
reserved (`ThemeManager.clashesBuiltin`). Picked in the list while following the system (`ThemeSlots`), a theme
of two versions sets each slot its version, one of one version both slots. `BuiltinThemeFiles` reads them (`ThemeManager.BuiltinThemes`, Monet's first): each
version a `Theme.Builtin` of that version's 24 colours (ThemeReader.REQUIRED_COLORS; the native code reads
those as before) drawn as `LookDefaults` with them, which is what the files' styles say
(keyboard-scene's `BuiltinThemeEquivalenceTest`: every version × board × the six forms a theme's scenes tell apart × popup, scene text alike). Monet's colours are `system(role, fallback)`: `ThemeMonet.systemColors` gives the roles from
Android 14 (the light bar `surface-container-highest`, the dark `surface-container-high`), on 12 and 13
the palette tones 0.5 approximated them with (every role, the two 0.5 had none for, the light high and
the dark highest, the tones nearest Material's between their neighbours), before 12 none (the fallbacks: 0.5's static MD3 colours);
re-read on a configuration change (`onSystemPlatteChange`) and when the key style is settled. Transparent's
two are no built-in theme: test data, `commonTest/data/transparent.xml`.

The settings name a built-in theme by **reference**: its file's name and version, `pixel#dark`, or its
name alone where it has one (`deep-blue`; `deep-blue#dark` finds it too). `ThemeManager.getTheme` finds
the user's theme of that name first, then the built-in, then the built-in of that 0.5 name (a slot not
moved yet). `ThemeManager.listCustomThemes` lists the user's themes and sets the slots right with them,
at the start and at every `refreshThemes` (themes not settled at the start may be since, A4; a refresh
that changed a slot syncs the device-encrypted copy). A json whose file name is not its theme's name (put
there by hand) is renamed to `<name>.json` as it is listed (not listed where that is another's json), as
save, delete and the moves write that file. A theme of the user's named as a reference is now
(`monokai`, `pixel#dark`: 0.5's import refused only 0.5's names) would hide the built-in one, so before
the slots are moved `ThemeFilesManager.moveClashing` saves it again under a UUID of its name (its files
as they are, its json's age kept), `ThemePrefs.renameThemeRefs` points every slot naming it at the copy
(committed), and only then its old json goes: a kill anywhere leaves each slot on a json there is, the
next start finishes onto the same UUID (where that name holds another theme already, the first of
`<name>#1`, `<name>#2`… free or holding this copy). Not while the themes are not settled or before the
first unlock (none listed). Then `ThemePrefs.migrateThemeRefs` moves a slot (`normal_mode_theme`,
`light_mode_theme`, `dark_mode_theme`) naming one by its 0.5 name (`PixelDark`, `MonetLight`,
`BuiltinThemeFiles.LEGACY`) to its reference, unless a theme of the user's has that name or may have it
(`ThemeFilesManager.mayHoldThemes`, the directory read once: its json there unread, or the directory not
read; such a slot is read as the built-in theme meanwhile); a name of no theme stays (the default). No
mark: no old name is written any more and an import of one (or of a reference) is refused
(`exception_theme_name_clash`; a skin of another input method's, whose name the user cannot reach, gets 「（皮肤）」 after its
name: `SkinConversion.toldApart`, `told_apart`), so it runs at every start and a backup of an older version, or the
device-encrypted copy an older version wrote, is moved as it is read; `syncToDeviceEncryptedStorage`
copies the references as they are now. Before the first unlock nothing is moved, so a user's theme name
there that is a reference now (`monokai`, in a copy synced before the theme was moved) reads as the
built-in theme until the unlock.

Import (`ThemeFilesManager.openTheme`, its 3.0 branch `importJson`) takes the json and every file it names, by file name only
(never a path, never a `.json`, never `.saving`); it checks all before copying any, so a refusal leaves nothing.
Only the zip's top-level files are taken (`extract(keep = ThemePackFiles::unpacked)`: also `layouts/`, which a 3.0 theme does not read, and no dot-file): an entry in a folder (a Mac's `__MACOSX/`)
is counted and its bytes metered, never written. Limits (`ThemeAssetLimits`, the numbers in the messages
read from it), counted as the zip is unpacked (a zip bomb stops at the first entry past one; a directory
is an entry): 300 entries, 32 MB a file, 64 MB in all; a picture's cuts 4096 px a side (the source photo
is not limited); a key image 1024 px a side and 2 MB; a font a file's 32 MB and it must load; 400
overrides. The json is the zip's top `.json` that is not a Mac's `._` attributes file. A file another
theme names is a clash (`exception_theme_file_clash`): a listed theme's files, and of a json not listed
(a later build's, one that does not decode) every string in it that is the name of a file in the dir,
read loosely; one no json names (an orphan: an older backup's json put back over a 3.0 theme's) is taken
over. A json of the theme's name that is not listed is replaced, its files with it if it decodes (a file
of it missing), except a later build's: kept, the import refused (`exception_theme_newer_kept`). A
later build's format imported is refused in the user's words (`CustomThemeSerializer.UnknownVersion`).

Where the engine library did not load (`SceneFiles.loaded`) nothing is known of a theme's file, so none is listed, checked,
written, renamed or deleted, nor called broken, and what a start does to them (the packs' 分词 and layouts, a replacement not
finished, the old key style settings, a pack that never drew) waits for one that can, its markers and records as they were; the
settings keep the names of themes not listed (`ManagedThemePreference`). The four built-in ones are there, by the same
references, each in Pixel's colours (`BuiltinThemeFiles.unread`); an import, an export or a save says `engine_unavailable_here`
(`EngineNotLoaded`). `StartWithoutLibraryTest` holds the user's folder, the settings and the marks to this, and the next start to
what one with the library all along leaves.

Every write is whole or not at all: a theme's json and an import's files are written in `.saving/` in
the theme dir (a directory: no import's file can be one there, no listing reads one), synced, then
renamed into place (a migration's json given its old time first), the dir synced after (where the
system lets a directory be: Linux does); what a kill left there, or a plain file of that name, is
cleared at the process's first listing. An import writes its files and its json there, then renames
the files into place and the json last, and only then deletes the files the theme it replaces had and
it does not name (never one another theme names, a json or `.saving`); if any step fails, the files it added are deleted (one of the old theme's renamed
over by then keeps the new bytes: only a rename in one directory can fail there). A migration saved
again while listing that fails (a full disk) is logged and drawn migrated all the same, saved at the
next start; `ThemeManager.saveTheme` tells the user (`theme_not_saved`, no path) and returns false. Export (a 3.0 theme's, now as 4.0: below)
takes only files of the theme dir (a planted json's other paths are refused before anything is written); 3.0's own zip
(`exportJson`, each named file once, then the json) is a test helper now (app test sources), for the web theme maker's fixtures only; delete removes
the json and every named file that is in the theme dir. Listing skips a theme with a file missing, and
one that does not read (told once, `user_data_unreadable`), leaving its file as it is.

### Theme 4.0 packs (060-render-p3 T8a)

What a theme author may write (elements, selectors, properties, limits) is [docs/theme-format.md](../docs/theme-format.md); keep it true with any change to the reader or the import's limits.

A pack is `files/host-theme/v4/<name>/`: its `theme.xml` (theme format 4, `SceneFiles.themeRead`), the
files it names (picture and cuts, `image()` fills, fonts, icons, the `<meta preview>`) and `layouts/*.xml`
(`ThemePackFiles`). Each version of it (`variants`) is a `Theme.Pack` named as a built-in's are, `<name>#light`;
one of no variants is `<name>`. Its keys, bar and popups are the engine's drawing of its own file (`Pack.drawn`:
the file as read, its files' names made paths in its folder; `SceneThemes.of`, kept by the pack and the system
colours, as `system()` colours are re-read on `onSystemPlatteChange`), not a look written again. The key style
settings reach it in the scene, not the theme: `SceneBoard` puts `KeyStyleChoice.overPack` on a pack's `Env.keyStyle`
(null at 跟随主题, and for 有边框 alone), and `SceneBuilder` lays it (`KeyStyleOver.on`) on each real key's values
after the cascade, so every selector shape, order and state (pressed too) is the pack's own; the theme maker passes
none. 纵向 keeps the pack's bottom-minus-top; 无边框 makes every key alike (the space and Return too, an image
face too): no fill, border, shadows, depth or sink; no exceptions, the owner's call (2026-11-11), what is set is
what is drawn (3.0 themes' flat look, `LookTheme`, is unchanged); the views drawn
from a look (the theme page's preview, the thumbnail, the picture under the keys, key text font) read
`Pack.look`: `LookDefaults` with its 24 colours, its picture, and the fonts its plain `key` and `candidate`
styles name. Its icons are drawn in place of the app's of their names (`PackIcons`, above).
The list is packs, then 3.0 themes, then built-ins; a pack's versions are one card (`ThemeCards`);
`getTheme` finds a 3.0 theme of the name first, then a pack's version, then a built-in, then the built-in of
that 0.5 name (a pack is never named as either: refused at import, skipped at listing). A `Theme.Pack` keeps
no text of its file (its `stamp` is the file's time, so one imported again is another theme): `scene` reads
`theme.xml` when first drawn, and one that no longer reads is drawn as the built-in Pixel theme
(`ThemePackFiles.scene`, `user_data_unreadable` told once). The bar and panels are drawn from the pack's own
file too (`SceneBar`, `ScenePanels`: `SceneThemes.of(theme, look)`). `PackDrawGuard` writes
`noBackupFilesDir/theme-pack-drawing` (the pack's name; written, not synced: a crash keeps it) as a
`KeyboardCanvasView` is about to draw a pack's first frame of a process (`onDraw`, keyed by name and file
time: one imported again is guarded again) and deletes it once that frame is drawn: at once on a software
canvas, on a hardware one when a frame is committed (`registerFrameCommitCallback`, its glyphs and pictures
drawn on the RenderThread; `ViewRootImpl.performDraw` takes the callbacks before it draws, so one registered in
`onDraw` goes with the next frame, which `postInvalidateOnAnimation` asks for while the mark is pending, at most
`PackDrawGuard.MAX_ASKED` (3) times a pack a process: a device that calls back no commit draws no more, the mark
kept till a later frame's), only for the pack marked. A pending mark is also cleared as a keyboard canvas of the
input method (one not in an activity, whichever instance: a theme change builds the views anew) draws anything
other than that pack (`PackDrawGuard.shows`): that pack is no longer shown; a canvas in an activity (a settings
preview, a theme card) clears nothing. A window hidden before the frame after the first, the keyboard then not
drawn again, leaves the mark pending till the next show's first commit; a process ended in that gap resets the
pack falsely. A pack built and
not drawn (the keyboard made again while hidden, a settings page's sizes) marks nothing, so a process ended
otherwise resets nothing. Found at the first listing of the packs of a process (`ThemeManager.init`, or the
first `refreshThemes` once the files are settled: kept till then), the slots
naming that pack's versions are reset to their defaults (`ThemePrefs.dropThemeRefs`) and
`theme_pack_draw_failed` toasted; the pack is kept. `onSystemPlatteChange` reads the packs again (and draws
a pack in use anew) only when `ThemeMonet.systemColors` differ from the ones they took.

Import (`ThemeFilesManager.openTheme`): a zip with a top-level `theme.xml` is a pack, else it is 3.0
(`importJson`, as above; the tests of 3.0 imports call it through `openTheme`, as the theme page does). A pack is unpacked under `cacheDir/theme-import/<uuid>` (swept at the process's
first open): its top-level files and `layouts/` only (`ZipStream.extract(keep = ...)`), the rest counted and
metered as above; a folder but `layouts/` or `__MACOSX/`, or one in `layouts/`, is refused, and a zip whose
`theme.xml` is only in a folder says it must be at the top (`exception_theme_xml_top`). It is checked whole before the user is
asked (`ThemePackFiles.check`; `ThemeAssetLimits`): `theme.xml` read at this app's version (refused: does not
read, the first five problems with their lines; `min-app` newer, said as such (`ThemePackFiles.minAppVersion`: a pre-release `0.6.0-beta1` compared as 0.6.0, a development build's `-<n>-g<hash>` or `-untagged` not checked); Shift, Backspace,
Space or Enter left blank, its words and icon hidden and its face no image, as the engine resolves the key
(`SceneFiles.themeBlank`, scene `blank`) on the app's boards and the pack's own, by role, in every union of at most three
key styles' scene sets and state sets (exact: the three deciding styles win there too; sets the app is never in at
once skipped; past 512 scene sets refused, `exception_theme_too_many_scenes`), said as `board/key`;
the theme maker's `blankKeys` too; a pack that passes keeps a `.checked` stamp,
a hash of theme.xml, its layouts, the rule's number (`SceneFiles.blankRule`) and the build, so a listing checks only a pack without one), at most 1 MB, `LookTheme.MAX_STYLES` (4100: a 3.0
theme of 400 single keys written as 4.0) styles, 4 fonts, 200 icons (the reader's); its name plain, not
`.`-led, not ending `#light`/`#dark`, no built-in's file or reference, no 0.5 name
(`ThemePackFiles.builtinClash`). A 3.0 theme of the user's named by one of its references is replaced by it
(`Opened.Pack.customs`; their names recorded in `noBackupFilesDir/theme-pack-replaces` before the pack is placed,
the record put back as it was where the place fails; finished on the main thread once the pack is listed, `ThemeManager.finishReplacements`
at `packPlaced`, or at the next start's listing after a kill, for the recorded names only: a 3.0 theme beside a
pack of its name no import recorded, as a backup restored over the pack leaves, is kept and found by its name;
a recorded name no pack lists has its record dropped at a start's listing, not later, as an import may be
placing it then; the slots written with the change fired once, as the list has the pack, and the copy for before
the first unlock synced only where a slot named the theme: the slots keep the name, which then finds the
pack; a theme named `mine` replaced by a pack `mine` of two versions, the slots naming it name its version of
the same lightness, `mine#dark`, and the copy for before the first unlock is synced; then its json and the files
no other theme names are deleted, not where the slots were not written: tried again at the next listing, the
3.0 theme found by its name till then), while a 3.0 import named as a built-in theme, a 0.5 name the settings move to one, or a pack's reference is saved as `<name>-N` (`importJson`; `Imported.renamedFrom`, told by a toast, 060-pending-decisions). A folder of its name there but not listed is refused only where its
`theme.xml` is a later build's (`SceneFiles.themeLater`: a format past 4.x, or a newer `min-app`;
`exception_theme_newer_kept`; a `theme.xml` past 1 MB is not read for it, so not); any other (one that no longer reads, misses a file, hides required text, past
the packs listed) is replaced, as it could not be deleted otherwise. A new pack past `ThemeAssetLimits.MAX_PACKS` (100) too
(`exception_theme_packs`). Every file it names inside its folder (never `theme.xml`) and present; pictures
(the source photo too) and key images as a 3.0 theme's, a preview `.png`/`.webp` of 512 KB and 2048 px a side, fonts that load, icons of 64 KB in
`SvgSubset` (paths and plain fills only, numbers within ±1e6 and viewBox sides from 1e-3; no script, link, style or entity: `Xml.parse` takes no DTD); at most
16 layouts, `.xml`, 128 KB each. Warnings (not refusals): what the reader skips (a later version's names), and
key text under 3:1 on its keys in a version (`ThemePackCheck`'s contrast). The confirmation
(`ThemePackDialogs`) shows the preview, author, version, license, the format, that it replaces a pack or a
3.0 theme of the name, the layouts of the user's its boards would make (`Report.listed`, `ThemeLayoutsToList.convert`;
with 「一起导入」, ticked) and, for a pack not a skin's, what each lacks (`Report.lacking`, `theme_pack_layouts_lacks`, a
line a board and one a warning; a skin's said once, in its notes), the keyboards it replaces as they would be drawn (`ThemePackLayouts.report`: read by the
engine's reader and judged as above) with the count of their `commit:` actions (as taken, KeyData's: a pack's own
swipes are not; from the parsed layouts and the pack's fragments they include, each once: keys', variants', defaults', popup items' `send`, menu items' `do`; a
character reference counts as what it reads as), the files never used (not an app id, unreadable, refused, a fragment
no keyboard used includes), how many held or swiped settings they write are not taken (`Report.ignored`,
`theme_pack_layouts_ignored`, one line), and the warnings; 导入 places it, 取消 (or back) deletes what was unpacked.

Skins of other input methods (`ThemeFilesManager.openSkin`, picked by `ThemeFileName.isSkinFile`: `ThemeFileName.SKIN_EXTENSIONS`,
`.bds`, `.bdi`, `.bda`, `.ssf`, `.it`, `.flex`, `.yaml`/`.yml`, `.zip`, `.qisx`, and `.cskin`, `.hskin`, `.sxi`, `.apk`, `.pack` only to be
told they are not supported, an APK by its name before it is read) are converted by the crates every platform has:
`youmo-themes`' `skins::write` through `ffi`'s `skin_door` (engine-binding's `RustSkins`, the app's `SkinImport`).
`youmo-skin-zip` unpacks the file in memory (a lone YAML as itself, 1 MB at most; a ZIP holding one skin file and no
skin of its own as that one, of several `.flex` the first with a theme, a broken one passed over; a `.zip` that is no skin
refused with `exception_theme_filename`, as a theme exported under the old name most likely is; central directory, else a
local-header scan; the scene crate's `skin::limits`: 64 MB file, 5000 entries, 32 MB an entry and 128 MB in all as they
inflate, a zipped `.flex`'s counted with the ZIP's own, ratio 200 past 1 MB, no encrypted entries, a name with `..`, a
leading `/` or a drive refused); the scene crate's `skin::converter` makes a theme of it (`SkinFiles` keeps decoded images
for reuse up to 12 M pixels in all, then lets them go, while the pictures a look itself holds may be twice that,
`MAX_HELD_PIXELS`, past which the skin is refused; a keyboard picture shrunk before the bar is put on it, so a board is
never past 4096 a side); `skins::write` writes `theme.xml`, the files, the pictures as PNG and the layouts under the
converter's own names into the import's `theme-import/<uuid>`, where the same `pack()` as a pack's checks and offers them.

The job asks, the app answers. The conversion has a thread of its own (16 MB of stack: a deep file is no overflow) and
calls nothing of Java's: `RustSkins.convert` polls `next` and answers what it wants by `AndroidSkinCodec`: a picture
decoded (one past 12 M pixels is not), a font tried, a Sogou container decrypted, whether a name is a built-in theme's.
What it wants looked at is a file in the import's folder, and pixels go back a strip at a time, so neither heap holds a
skin twice. Memory a file asks for is reserved so that a refusal, not an abort, comes of too much of it
(`UnpackedTooBig`); a panic on the thread is told as a broken file; an `OutOfMemoryError` or `StackOverflowError` in the app's part
is a refusal too (`SkinImport.backstop`). A file that is not written ends it as `theme_not_saved` (`SkinNotSaved`), not as
a picture or container that does not read; a panic's trace goes to the log (`CoreLog`), without what its message quotes. A phone low on memory takes half as much of a sealed skin (64 MB).

It ends at 60 s (`SkinImport.maxMillis`: `next` refuses then, whatever the thread is at) and when the import is let go
(`ThemeFilesManager.opening` runs it interruptible on the IO threads; a pack it made is discarded). The job closed, the
thread stops at its next picture, text or file and clears the folder, if the app has not.

`Opened.Pack.notes` (`RsSkinNote`) are listed in the confirmation as not carried over. `RsSkinRefusal` maps to
`exception_skin_*` (`Unsupported` with the format's `skin_format_*`), its numbers the crate's limits. The theme keeps the
skin's name and author (no suffix: a name clash replaces, as a pack's does), but not a built-in theme's name. A skin's
boards come as layouts the confirmation offers with 「一起导入」 unticked (`ThemeListFragment`: `isChecked =
!pack.fromSkin`; `commit(withLayouts)` leaves `layouts/` out and the theme's own `min-app`). HarmonyOS's and the
iPhone's apps convert by `youmo-themes` too, the theme maker's web page and the skins' page beside it (`src/convert/`;
specs/testing.md, The skins' page) by `ffi-web` (docs/theme-maker.md). Kotlin's reader and converter (ime-core's `SkinZip`,
keyboard-scene's `scene/skin/`) serve no app: `SceneSamenessTest` holds the two to each other.

Sogou's sealed skins are opened with a published key. It is behind the features `sealed-skins`, which the app's Gradle
builds and `ffi-web` alone turn on; the iPhone's and HarmonyOS's libraries must hold neither key nor decryption (export
compliance). `tools/check-sealed.sh` looks for the key, whole or in pieces, in what was built (a file that is no library or package
does not pass): CI finds it in Android's library and the
page's wasm and must not in the other two's, and the two release scripts refuse a package it is in.

A new format is a reader in the converter's `READERS`, Kotlin's too while it is there (the first that accepts the files
reads them, so `accepts` is narrow), and its extension in every list: `ThemeFileName.SKIN_EXTENSIONS`; `SKINS` in
`lib/engine-rs/skin-zip/src/names.rs` and `INNER` in its `lib.rs`; `SKIN_EXTENSIONS` in `web/theme-maker/src/maker.js`. The words that
name the formats: `exception_theme_filename`, `exception_skin_unknown`, `themes/src/said.rs`, the web's pages. No system
is told of a skin's extension, as each is of `.theme` (`AndroidManifest.xml`, `module.json5`, `ios/project.yml`): a skin is
picked in the app.

Some Baidu skins went through tools against unpacking: their files are plain, the ZIP's fields are spoiled, and Baidu's
own reader takes them. So does `youmo-skin-zip`. Its rules: the directory is walked by its signatures, not by the end record's counts and
length; where a count is wrong and the directory leaves a file out, the local headers are scanned, the directory kept if
that fails (where both counts are right, the file was deleted); a streamed local header's 0 is no size; a size or offset of 0xFFFFFFFF comes from the ZIP64 field, a size else from the local header,
and without an offset the local headers are scanned; there the descriptor bit is not trusted, what follows the data
decides; an entry marked encrypted is plain only if it reads to its last byte with the size and CRC-32 a header gives,
else it is refused as encrypted (no encryption is broken, no password asked). The limits hold on every one of these ways,
and entries sharing their data are read up to 64 MB in all. Tests: the ZIPs `odd` makes in its `tests.rs`, one per trick
and combined; the app's (`SkinUatSamples.spoiled`, ST-736) and the page's (`SPOILS` in `make-skin-fixtures.mjs`), one per trick.

Placing (`ThemePackFiles.place`) copies it into `v4/.saving/new-<uuid>/`, each file synced, renames an old
pack of the name aside into `v4/.saving/old-<uuid>/<name>`, renames the new one into place, syncs `v4/`, and
only then deletes the old; a failure deletes what it wrote and puts the old back. A kill between the renames
leaves the old aside: the first listing of a process puts each `old-*/<name>` back where no `v4/<name>` took
its place, then clears `v4/.saving`. A listing reads the newest `MAX_PACKS` folders and skips (logged, told
once) a pack an import would refuse: one that does not read, whose name is not its folder's, a bad or a
built-in's name, hiding the required keys' labels, or missing a file, leaving it as it is. One that passed is not read
again in the process while `theme.xml`, `.checked` and `layouts/` keep their times and sizes and the system's colours stay
(`ThemePackFiles.Passed`; that its other files are there is looked at each time); the parses of the newest 16 are kept. Delete (either
version) removes the folder. Export writes `theme.xml`, its files by name, then `layouts/`; a 3.0 theme
exports as the theme 4.0 of its look (`SceneFiles.lookXml` in `ThemePackFiles.of`, its files by the names it gives them, its candidates' font and weight as T6a's `candidate` style), Monet's as its
colours now. Backups take `v4/` with the themes; a restore replaces each pack the backup has whole (the phone's folder of
its name deleted first, `RestorePlan`), the phone's others kept; an older build restoring
one lists json only. A 3.0 theme whose source photo is past `MAX_PICTURE_SIDE` exports with its portrait cut
as the source (`ThemeFilesManager.exportedLook`), so the pack imports.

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

`PortableBackup.export` (备份全部) writes a `.youmobackup` alone, in `cache/export/` first (what a kill leaves there goes at
the next start), then to the picked file. `PortableBackup.picked` lists every file 0.7.1's zip had but the clipboard, by its
name there; youmo-backup puts those that are items of their own in the part every platform reads and the rest under
`android/`, each once. A theme made in the App goes as its own files and as a pack (`ThemeFilesManager.packInto`) for the
other platforms. Of the clipboard only the favourites not marked sensitive go, to Android too (user 2026-12-07), and a
restore merges them, 最近 left as the phone has it. What a restore will lack (a file past its limit, a name) is told once it is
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

A new keyboard process finds the data directory, and with it the pack, only by an asynchronous call. A key pressed meanwhile would
type itself (`d` in the field, `z` alone to the engine: dz with z's candidates), so `Typing.inTurn` gives it to `PackSession.hold`, which runs
what it holds in order, on the board and Shift each was pressed on, once the engine is open or the look has failed, and after 2 s (`HOLD_MS`)
at the latest. Without a pack, before the first unlock or where it did not open, letters type themselves as ever.

- What types waits, a hardware keyboard's characters too. ⌫ takes back the last key held; with none held it deletes in the field at once.
- A panel, another board, the keyboard hidden (`KeyboardActs.sendKind`'s `view`) never waits. What it does to a word being typed (its first
  candidate put in, by 123 or a hide) is done behind the keys held.
- Anything else, as Shift, a cursor move or another input method, changes what the keys after it do: it waits behind a key held, and is
  done at once where none is.
- Another field, and a field whose attributes change (it may be a password's now), drops the keys held; the same field started again
  keeps them. It is known by its attributes alone (`Typing.sameField`): nothing is typed yet by which `goesOn` could tell, so two boxes of a
  window alike in all of them, placeholder too, are taken as one.

On Android a key is a job that waits for the host (`postFcitxJob`, `runOnReady`), in order; on iPhone the engine opens on the main
thread, in the key's own call where it was closed (`Typing.call`). Tests: `PackSession.test.ets`; `TypingHarness`'s
`keysTypedBeforeTheEngineFirstOpensAreItsInOrder`, `keysHeldForTheEngineAreNotTypedIntoAPassword`,
`keysHeldForTheEngineOutliveTheSameFieldStartedAgainButNotAnother`, `aBoardOpensAtOnceOverTheKeysHeldAndBackspaceTakesTheLastBack`,
`aKeyboardHiddenOverTheKeysHeldPutsInWhatTheyType`, `aShiftHeldOverAKeyHeldIsWhatItWouldBeAfterIt`;
`PanelHarness/hardwareKeysWaitForTheEngineInTurnWithTheScreensKeys`.

A text file the user picks (phrases, common words, spoken forms) is read by `word_lists::picked_text`: UTF-8, GB18030 or UTF-16, refused
where a NUL shows it is no text.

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

## Voice and the voice pack

Voice's code is in the one APK, its models in the voice pack. The keyboard reaches voice through `VoiceFeature` (`credits`,
`hold` for the space, `tap` for the bar's microphone and the `Voice` key shortcut). Each first asks
`PackStore.status(VOICE)`: without a usable pack a notice says 语音输入需要导入语音包 (or which version)
and a tap opens the 资源包 page; then the permission. An input method cannot ask for
a permission itself, so `VoicePermissionActivity` asks and closes; it is asked on first use only.
The dialog's window puts the keyboard away and below Android 12 the system leaves it so: answered, the service shows itself again
as the same field's input starts (`takeAnswered`): the first field to start within `COMES_BACK_MS` (3 s) of the answer, alike the one asked in by app, id, type, name and hint. A web page's or
Compose's has no id, so another just like it passes too; one the user taps meanwhile has its keyboard anyway.
Refused by the system at once, with no dialog, when it had been asked before (refused for good), the page opens the app's
settings page. Any other refusal after which the system would ask no more (the dialog dismissed, a second 拒绝, a refusal with no
dialog slower than 0.5 s, or on the page's first ask after two in 试一试灵敏度: they cannot be told apart) is said on the strip above
the keys for 4 s, with the way to the permission (`voice_permission_needed`), `BACK_MS` after the page went.
Some systems (MIUI, ColorOS, OriginOS) drop an activity an input method starts, with no error: the page neither created nor
started again (its task brought forward) within `COMES_UP_MS` (1.5 s: the system first pauses the app below, up to 0.5 s) is said
the same way, so a page slower than that may come up after the notice; a press meanwhile asks nothing again. Both are said only
while the permission is still missing and a keyboard is shown (`EngineNotices.failedIfShown`): no toast, nothing kept for later.
With the phone locked (before the first unlock, or a field an app shows over the lock screen, where the page would come up behind
the lock and put the field away) no page is asked for: it says voice works once unlocked. Every refused start logs one `voice refused: <why>` in
every build (the permission with its page shown, blocked or on its way; the phone locked; a password field; the pack's status; a talk
going on), the silent ones (a password, the space held with no usable pack) too.
The microphone is on the bar for everyone (no longer per build), and is what asks for the pack. The
space's hold is voice by default, but only with the voice pack ready (`SpaceLongPressBehavior.talks`'s
`voiceReady`, and `spaceLongPressTakesTouch`): without it holding the space does nothing, as 0.5.x's
text build: no notice, no microphone badge, a slow drag's cursor not taken (user's decision,
2026-11-08: a hold is no place to advertise a pack). The keyboard is made anew when the voice pack's
readiness changes, for the badge. A value the user set is left as it is. Voice decisions (number
normalisation, reranking hypotheses with the pinyin model, blocked words, hotwords, the hold's and
the tap's presses, what is typed as it is said, the end mark by field, `end.rs`) are in `youmo-voice` (`lib/engine-rs/voice`) and tested there;
what is learned from the edits after a talk is the engine's (engine.md, *Asked, then remembered*). ime-core's
`input/voice/` keeps the app's own side: the button and the hold (`VoiceTap`, `VoiceHold`), whether there is a pack
(`VoiceAvailability`), and the values that pass (`VoiceEdits.Ask`, `VoiceEnd.Mode`).

### Voice: asked, then remembered

`RustVoiceAsk` (main thread; the rule is the board crate's `voice_ask`, shared with HarmonyOS) gathers a talk's text as `commitVoice` and the CommitAction voice
posts (`voice = true`, `commitOverEngine`) put it in, and hands it over once the talk is over
(`VoiceSession` → `voiceTalkBegan`/`voiceTalkEnded`) and the last of it in: `HostApi.voiceSaid` with the
text before the cursor read then (review R6) and `hinted` (`voiceAskHintShown`: the engine stops looking
for the hint, review S7), where it asks: the switch on (`AppPrefs.internal.voiceAskRemember`, 语音输入's 写出来的字, last)
and the field not sensitive (`fieldPolicy.sensitive`: a password, no personalized learning); elsewhere
`voiceEditsEnd` alone, voice's text never handed over (review S6). A talk beginning leaves the window of
the last as it is, so one that puts nothing in (not heard, no permission, a failure) stops nothing; what
is typed while one lasts is not reported and ends the window (`Put.END` → `voiceEditsEnd`), the
talk's own text handed over once it is over (VO-47). The service's side of it is `input/voice/VoiceAsking`. What else goes in (`commitText`,
`commitTyped`, `putAround`) is reported (`voicePutIn`) while a window is open, the main thread asked only
where the window shut or an ask came (review N15); an ask is confirmed against the field read again (`voiceConfirm`, review M6) and said as a notice
with 记住 (`UndoChip.Undo`'s `action`), 3 s, typing puts it away (Q1). 记住 → `voiceRemember`, then
「语音记住了」 with 撤销 (`voiceForget`). The hint (Q3) is said once (`voiceAskHintShown`). The developer
page counts asked and remembered (`voiceAskShown`, `voiceAskTaken`; 撤销 takes one off). `onFinishInput`
resets it and ends the engine's window.

### Voice: the start

- 正在听 only once the microphone is really on: `VoiceOnset` (`youmo-voice`'s `sound.rs`) reports the first sample not zero (a non-finite one counts as zero),
  the run's `Hint::Ready` → `VoiceSession.Ui.ready`; before it both overlays say 准备中…. Why:
  the press-to-first-sample trace showed 正在听 lit hundreds of ms before
  anything was recorded, and the user chose to show it rather than record before the press (no pre-roll: the
  status bar's microphone dot would flash on every space). Not after the stop or a drop (the session's guard).
- 2 s of nothing but zeroes (`VoiceOnset.silent`, the privacy toggle off or the capture taken) say 麦克风没有声音
  (the user's rule), back to 正在听 at the first sound. Android's words are `voice_hold_silent`, HarmonyOS's in `CardStatus`
  (`ffi-ohos/src/voice.rs`) and again in `LISTENING` (`common/VoiceHeld.ets`), which knows by them a line come after the lift:
  left with other words, that line takes 识别中…'s place. `Voice.test.ets` and `uat/scripts/12-voice.py` have them too.
- The cue's vibration and the voice ticks go through `VoiceStyle.vibrate` → `InputFeedbacks.hapticFeedback`, so
  they follow 按键时振动, its length and strength.
- The microphone is read from the moment it opens, never waiting on the models: `DeviceVoiceModels`' capture
  (on `Dispatchers.IO`) pushes each read as a `Pcm` event onto `VoiceListener`'s queue, and the run keeps the sound
  heard before its `Loaded` event (the models' load, also on `Dispatchers.IO`, through `VoiceEngine.acquire`). The recognizer's load holds `VoiceEngine.lock`; the models stay
  `KEEP_MS` (2 min; `FUN_KEEP_MS`, 1 min, for the enhanced pack's ~700 MB) after the last listener lets go.
- The record's buffer is 2 s, the least the HAL takes as a last try.
- Debug line the UAT parses: `voice ready: fromStartMs=` (the talk's start, as the microphone is asked to open, to
  the run's `Hint::Ready` done on `voice-run`: the first sample not zero, once pushed).

### Voice: streaming, the segments and the polish

- Who decides: a talk's decisions below are `youmo-voice`'s `VoiceRun` (specs/rust-engine.md, `voice_door`), with
  no fallback in Kotlin. `VoiceSession` turns
  presses, ticks (every 50 ms) and the field into the run's events and its UI ops into the card and the field.
- `VoiceListener` is the executor, with no voice state of its own to decide on: every talk's pushes go one at a time
  on the single-thread executor `voice-run` (`VoiceListener.executor`), each push's ops done in order and the events they
  make (the VAD's answers, the stream's segments, the tagger's labels) pushed back before the next queued event. Model
  ops go to `VoiceModels` (on the device `DeviceVoiceModels`: the microphone, silero, sherpa's `XasrDecoding`, Fun-ASR,
  the tagger); UI ops (Show, Compose, Commit, Level, Hint, Stop) are posted to the main thread in order; `Log` ops are
  the run's lines (`voice talk:` at every talk's end, `voice capture:`, `voice segments:`, the enhanced voice's `voice timing:`), logged as
  below. A Fun call is a `DecodeFun` op run on `FunEngine.thread`, its answer pushed back as a `FunText` event; the
  models are let go only after the run's `Stop` and once no Fun call is running (freeing the native context under
  one crashes). A model op that throws (an Error too) is pushed as `Failed(RECOGNITION)`; a push that throws (the run's
  panic, the door's or the bindings' error) answers `StopMic`, `AbortFun`, a `Commit` of what leaving would have typed,
  and `Stop(RecognitionFailed)`.
- The microphone and the talk's end do not wait for that thread, which may be behind or hang in a model's call. The main
  thread closes the microphone itself (`VoiceModels.closeMicrophone`): at once on a cancel, an interruption or the field
  left, else `MIC_MS` (2.3 s) after the lift or tap, the 0.3 s tail read behind by all the record's 2 s buffer holds; a run
  that keeps up has closed it by then. Once the user ended the talk or left the field, `HUNG_LOOKS`
  (15) looks `LOOK_MS` (1 s) apart with the thread busy and nothing done give it up: `Commit` of `leavingText`,
  `Stop(CutShort)`, or `Stop(RecognitionFailed)` with nothing heard; nothing at all where the session ended before. The
  looks are the listener's own, as the session's ticks end with it, and not the clock, which runs on while the process is
  stopped. The next talks run on a new thread (`letGoOf`); one begun before that waits on the hung one and ends the same way.
  They use the same models: a second set would hold 400 to 700 MB more while the call hangs, and a recognizer decodes
  several streams at once. What the hung talk had queued is dropped, and should it come back it only lets go of what it holds.
  The enhanced voice's native context takes one call at a time: every talk's calls go through `FunCalls` on `FunEngine.thread`,
  in turn, and an abort reaches the call under way only if it is the talk's own. A call that hangs there keeps the next talk's
  waiting, which ends with 语音识别出错 if it does not come back in time. The hung talk stays counted as the models' user, so
  they are freed only after it comes back; till then a voice pack newly imported is not loaded.
  HarmonyOS (`VoiceStopped.ets`): the microphone 1 s after the stop, at once on an interruption or the field left; then
  a look each second at `Voice.beats()`, which goes up as the talk's thread gets on, `HUNG_LOOKS` (15) in a row the same
  give it up (`Voice.ets` `giveUp`: the preview typed, 最后几个字可能没识别完, or 语音识别出错; the floating voice
  keyboard's waiting keys are done after it). Its next talk waits for the models' room, 2 minutes at most.
- `leave(field)` (the field being left, its connection about to go; the main thread): waits up to 250 ms for a push under
  way, then pushes the field now (`FieldInfo`) and `Leaving` there; the caller does its UI ops at once, with what was answered before and not yet
  shown, while its model ops (`StopMic` and the like) are queued to `voice-run` behind the tasks already there. When
  the run stays busy longer (a push asking the engine waits up to 1 s per question on the fcitx thread), it hands back
  what was answered so far and a `Commit` of the text the run's `leavingText` gave after the last push that could
  change it (any push but the microphone's `Pcm`/`Vad`, those only when they answered more than a level or a hint:
  `Taken` and `FieldInfo` change it answering nothing), and still queues `FieldInfo` and `Leaving` for the run, whose answers then
  come after the talk ended. Another field by now, or a password, gets none of the talk: what would have been typed is
  `Leave.untyped` (the run busy: `Leave.late`, it comes as the ops applied after the talk ended), which `VoiceSession.leftFor` hands to `leftUnwritten` to be offered above the keyboard (dropped from or to a
  sensitive field); HarmonyOS keeps the same rule (`VoiceLost.untyped`). In the same field it goes in by `commitVoiceLeaving`,
  which offers it in the next field of the app if the framework had closed the connection first.
- `VoiceListener.taken` (left as text, or sent): the Shows and Composes answered and not yet done are dropped and counted, the
  run takes them back (`TakenUnseen`) and starts a new utterance after what had shown. `leave` tells it before anything else. A
  Commit answered before it, or posted behind fcitx, has what was taken cut off (`VoiceTaken`, by youmo-voice's `taken.rs`, HarmonyOS's too: marks and
  spaces told apart from words once, so what is left never starts with the mark that stands in the field); one whose field went before
  fcitx's turn is offered, and goes into the same field restarted. HarmonyOS drops and counts them in `Voice::turn`.
  Where a preview and the text write a number differently (两点半, 2:30), `rest_of` ends the cut at the whole number,
  never inside it; where the preview has only its hour, the number is kept whole: doubled is seen, lost is not.
  A number said digit by digit goes on inside it (一三八, 138…), from two digits on: 二 may be 二十五.
  A text HarmonyOS's `insertTextSync` threw at may be in yet. `aside_now` offers it only where it is sure not to be in,
  as a doubled text is worse than one not offered: with typing alone since (`AsideSince.typed`), the end before it is
  looked at; after a Return, a command, a deletion or the cursor moved, both sides are searched, 1000 characters each,
  and past those it is not known; a field emptied since was sent; a preview or a word half typed is waited out. Marks
  and spaces, case and width are left out of the comparing, as apps change them. Of several thrown at, each is looked for alone
  (`AsideSince.thrown`). Not known (`unsure`: done something in and left before it was ever read, a cursor moved in a
  long text, the field emptied since (`sent`), two characters or more of its start alone there): its words are said (可能没上屏：…) with no button, so none is
  lost unawares or put in twice; a field once read without it (`lacked`) has it offered. In a
  field that stays two reads a second apart must lack it, as a busy app may read as it was. One that cannot be read is
  asked after 1, 2, 4 … 30 s, and soon once it tells its cursor. An offer on show goes once its text turns up, and is
  looked for again at the tap. Left as it is: 好 not taken where 你好 stood already reads as in, and is not offered.
  One-time codes: `Typing.codeField` offers English's words, and `set_corrects(false)` puts in what was typed; IME Kit
  tells them, Android does not, where they are any number's. Tests: `taken.rs`, `unwritten.rs`, `Typing.test.ets`, `Voice.test.ets`.
- Debug builds log how long the microphone's pushes (its reads and silero's answers) take at a talk's close:
  `voice push: n= kept= medianUs= p99Us= maxUs=` (n all of them, the median and p99 of the last `kept`, up to 4096;
  each push timed with the `leavingText` asked after it).
- One `OnlineRecognizer` (sherpa-onnx's streaming zipformer transducer, chunk 1920 ms, modified beam search 16,
  n-best) decodes as the audio comes; no VAD cuts the segments (silero only says whether a segment was speech, **Quiet** below). Its endpoint rules (2.4 s of silence before
  anything, 1.2 s after something (set in `VoiceEngine.config()`; the Kotlin API's default is 1.4 s), 20 s at most) close a segment: the run (`youmo-voice`'s `choice`) picks its text among the
  n-best (`VoiceChoice`, the pinyin engine's model), and the stream is reset. The user's blocked words are in the
  search graph (`createStream(hotwords, blocked)`), not searched again; those it cannot spell (with letters, past 12
  characters, past the 3000th) are looked for in the text as written (`Words.blockedWords`, `VoiceWords::blocked_words`: two
  characters or more, a Chinese one among them; the words blocked on the English keyboard are not voice's), never inside a
  run of letters or digits (`blocking.rs`, `Spaced::inside`). Where every hypothesis has one the first is typed as heard
  (`choice::choose`); Fun-ASR's result, recognized again without it, loses one of 2–12 Chinese characters, a gap left, and
  keeps any other (`blocking::gapped`). What piled up while the models
  loaded is fed 4 windows at a time, an empty `RunVad` between, so that each endpoint is seen before the next sentence
  goes in (`run.rs`, `FED_AT_ONCE`). A hotword begun but not finished where a
  segment ends adds nothing to its n-best's scores (0.6.1; `lib/sherpa-onnx/README.md`, "Unfinished hotwords"). After the microphone closes, 2.42 s of
  zeros pad the tail (`run.rs`'s `TAIL_PADDING`: a chunk and half a second, else the last words wait for a chunk that
  never comes; changing it must raise `voice.minVersion`, as the pack's tuning is measured with it; 2.92 s before 2026-11-11, the same CER and last characters on 1448 clips, a second chunk decoded
  after ~19% of stops instead of ~45%, the owner's choice) and the input is finished. Why endpoints and not the VAD: measured on six sets
  (`voice-eval/seg_app.py`, `ENDPOINTS=1`), endpoint segments are as good after the polish
  (written CER within ±0.5 points either way) and the segments do not wait on the VAD.
  Off the phone, `youmo-eval voice-post` replays such recorded stretches (CLAUDE.md): `--source app` or `top` takes
  the recognizer's text as `seg_app.py` wrote it, `--source tagged` (with `--tagger`, voice-eval's tagger export) runs
  the app's whole post-processing through `VoiceLive` and the polish stream. The user's words go in only with `--words`
  (a list, `lib/ime-eval/data/voice-words/`) and `--data` (the engine's data): each stretch through `VoiceChoice.pick`
  before the polish, as in the app, with its pick time; `--picked <dir>` writes the stretches so changed for voice-eval's
  `tag_segs.py` to tag anew, the polish's marks then measured on what it now sees.
  Its labels are the whole clip's, tagged once by voice-eval, not the app's: on the phone the tagger sees only the
  window it is asked about (`VoicePolishStream.WINDOW`, 64 characters, nothing after it), so a clip longer than a window
  is scored with labels that saw more context than the app's would. The run's `tagged:` line counts those clips (`long=`).
- The talk's post-processing is the voice crate's (`lib/engine-rs/voice`: `live.rs`, `polish.rs`, `numbers.rs`, `text.rs`,
  `writing.rs`; the app runs only the tagger's model for it). `VoiceLive` keeps the closed segments and the one being said: joined with nothing where neither has a
  mark (a mark at a pause is the tagger's, its after and num heads: the owner's decision 2026-11-10; the tagger's
  training data, voice-eval `fusion_exp.py`'s `joined`, still has a 「，」 there, retraining is a later task), a
  space between English words or numbers in digits, and a segment that starts with a mark (the recognizer's context
  outliving the reset) ends the one before with it, not two marks in a row. What `VoiceTalk` gives out has one mark
  where the recognizer's, the tagger's and the last stretch's meet (`marks::one_each`, `after_mark`; `tests/seams.rs`): ？
  and ！ before 「……」, that before 。, 。 before a pause, of two pauses the later; 「？！」 and 「……」 stay. 语音整理 is always on (no switch; `voice_polish` retired): its
  `VoicePolishStream` (K = 16, window 64) runs the polish tagger (`VoicePolisher`: ELECTRA-small int8 through
  `OrtModel.runLongs`, its ids and labels by the crate's `VoicePolishVocab`, `voice/polish-tagger.ort` + `.json`; outputs op, after and num) on the text as it grows,
  freezing each character's three labels once 16 characters follow. Numbers are the tagger's: adjacent
  characters of a num class not none (deleted ones skipped) are one run, written as its majority class by
  `numbers::written` (value, digits, date, time, money, percent, model, ratio; conversion only, no rules on
  whether; hour and minutes 10:15). The exception, the owner's decision of 2026-12-23 (`said.rs`): in Chinese whatever the tagger or the recognizer took them for are the
  phrases of `voice/data/said-phrases.tsv` (one a line, its condition and an example each way, which a test reads), a lone 一 before its counter (`ONE_COUNTS`, the recognizer's own 1 too) or in a word (`ONE_WORDS`; not 图一, nor 一期 beside 二期), two numerals in a
  row before any word (三四公里, 三四米高) but in a code (`CODES`, `CODED`: 尾号五六, 五六路), 第一 to 第十, `FAMILIES` (三室两厅, 买一送一), an hour with no minutes (十点半, but 10月1日3点) and a length of ten or
  less (十分钟; 两点五个月 is a decimal), and about so many after a place (二十几岁, 一百来米). A number labelled in part is not (never 8零后, 3000五). No rule starts or ends inside a number or a name (`cut_before`, `cut_after`: 3.2, 2/3, GPT-4). Where a rule is not sure, the number is as the tagger or the recognizer had it. A range, a list or a sum is one way throughout, digits where any part needs them (3点到5:20, 1到3号楼: `one_way`; one with an approximate number is Chinese, 七八到十个; a day and a date or a count are two, 周五和12号). A price with one figure after 块 has both in digits (47块3: `whole_prices`). Whatever a rule or a label writes is held to the numbers that came in, read by `values.rs`, which shares nothing with the rules: where one is lost, doubled or changed, the text stays as said (`values::same`; 千分之三, 三点三刻). What stands between two numbers is not deleted but a sound or 那个 (343块3毛), an hour and 零 with its minute is a clock's with 分 after it or a time word before it, or 的票 and the like after (现在是十点零五 10:05; 增长三点零五 3.05, 六点零八级 6.08级: `clocks`), and a number is frozen whole. `keep` clears the tagger's labels; `in_chinese` rewrites the
  recognizer's own digits, hours, lengths, phrases and a lone 1 before its counter (2天, 1会儿, 1个; 3个人, 第2名 stay), as a segment comes into `VoiceLive`, one still being said only where what follows cannot change it. A number paused inside stays one across segments (两千‖三百六十); one whole by itself is kept apart (`said::two_numbers`: 第十，三天后). 语音写法 runs after both. `text::clean` (spaces, spelled letters, noise) runs after it. A tagger that fails to load, or
  fails at the end, leaves the raw recognized text typed, numbers in characters.
- What is heard so far is the field's composing text (`FcitxInputMethodService.composeVoice`): voice's text is the
  text itself, as English's word (pitfalls.md). Not in a password field, a raw-key (`TYPE_NULL`) one, nor when the
  field composes a word of fcitx's when the talk starts (only the card or the mask shows it then), nor over a
  preedit of fcitx's come meanwhile. It is `EditingSession.provisional`: the commit, through fcitx (`CommitAction`),
  replaces it, never finished in place first (`commitAndReset`'s `FinishComposing`, the input methods not Chinese:
  finished, it was typed twice), and fcitx's empty preedit (its reset) leaves it; the cursor leaving it (a tap in
  the field, an app's edit) takes it away, the cursor where it went, and the next text heard composes there; gone
  from the field with no span reported (the app sent or cleared the text: the text around the cursor no longer it,
  `EditingSession.provisionalTaken(consumed = true)`), it is not taken away nor typed again (`VoiceTalk.consumed`:
  all heard so far counts as typed; the editor's composing region over the app's text let go) and the talk goes on;
  input restarted in the same field (`provisionalRestarted`; the same field: `VoiceCommit.sameField`, the same
  package, view id, input type, field name and hint, as `FieldWritten.field` names it, so a WebView's inputs are
  told apart; not the same `EditorInfo`) takes it away, the cursor's place predicted (or finds it taken), another
  field's restart leaves it as text; input finishing in the field, or the keyboard
  hidden, takes it away (not finished in place) before its connection goes; a drop, a give-up or nothing to type
  takes it away, in the same field only. A preedit of fcitx's in the field meanwhile (another finger) stops typing as
  it is said till it is gone (`voiceOwnsComposing`): the engine's text is never finished in place by voice.
- **悬浮语音键盘** (`voice_board_on`): two rows over the app in the keyboard's place. What it is and does is board's `voice_board` (`shown` for a field and
  its packs, `Talk` the key's finger to a talk, `Said` 撤销 and the mark that takes a talk's own, the slots, its size and first spot), read by both platforms;
  the talk itself is the voice panel's. A press opens the microphone at once, before it is known to be held or a tap; a tap found by its lift tells the run
  `VoiceEvent::GoesOn`, which types as it goes from there. A key pressed beside a talk ends it and waits for its text (`queued`), or ⌫ would delete what stood
  before; the field left or the keyboard put away drops those waiting (`left`), types what was heard, and drops it where a lift would cancel. A touch the
  system took is a lift, never a tap: no microphone stays on with nobody's finger. Passwords and number, phone and date fields keep the ordinary keyboard. A panel
  is the ordinary keyboard's: `aside` till it closes, and a paste closes the clipboard even with 粘贴后回到键盘 off, unless locked. What is said is
  kept for 撤销 in memory alone. Its keys are scenes of one key or row, so a theme's keys are drawn as on its keyboard, and no pack's layout replaces them. Its
  spot is its own (`voice_board_*_x/y`, -1 never dragged: bottom centre, off the cursor) and it never docks; the style under it is not touched.
  Android: `VoiceBoard` shows it over the hidden `InputView` keyboard, `onComputeInsets` gives the app all but the board; `VoiceBoardTalk` is
  the `VoiceSession.Listener`'s hold. HarmonyOS: `ime/VoiceBoard.ets` is `STYLE.small`, a `FLG_FLOATING` panel of its size, drawn by `VoiceBoardView.ets`.
- One talk is a `VoiceSession` (app `input/voice/`), whatever starts and stops it: the listener, what is composed and
  typed, the 15 s give-up, the end mark, `finish` (stopped: the tail, then the rest typed through fcitx), `typeShown`
  (tapped to end: `VoiceTalk.rest_shown`, what shows with a stop where it has none, typed through fcitx at once and the
  listener closed, so nothing recognized later is typed; no tail, no last recognition, no end polish), `cut`,
  `drop`, `typeNow`. `VoiceHoldSession` adds the held finger (`VoiceHold`'s cancel zone, the lift);
  `VoiceTapOverlay` adds the tap's: what each press does is `VoiceTap` (ime-core's `input/voice/`): the microphone, the mask or a
  press off it (the bar's other buttons, the candidates) end it with what shows (`TYPE_SHOWN`, stopping till the run
  says it is over: at once, but for what the models' load held up, rust-engine.md, and what a hot phone has not shown, `FunTalk::unshown`:
  part by part nothing shows till a part ends, so both are recognized as after a lift; no ×: the user's
  decision 2026-11-07, what is not wanted is deleted after; no last recognition: 2026-12-04, 071-plan M5, what the
  last recognition would have added is lost: 3 to 5 characters of a sentence ended within half a second, measured on a Mac), a press after another
  stop (the quiet minute, an interruption) cuts the tail,
  another field (`inputEnded(LEFT)`, the overlay detached; `STARTED` in another field) types now, the keyboard
  hidden (`HIDDEN`, stopped or not) stops it and waits for the last recognition, the tail taken away now and what is left typed straight
  into the field once recognized (`VoiceSession.hidden`, `commitVoice`, the connection still there); another field
  before that (no view to finish then: `onFinishInput` tells `LEFT` first, its connection and `EditorInfo` still the
  first field's) types what was heard into the first at once; input started again in the
  same field (`STARTED`: a restart, the keyboard shown again) talks on, 60 s with nothing heard
  (`VoiceTap.QUIET_MS`, counted from the last thing heard) stops it. A press off the mask is told by where the bar's
  microphone is now (`InputView.voiceButton`), so a talk started from a key's shortcut is not stopped by the
  microphone's own touch before its tap; the floating keyboard's handle (`InputView.handleShown`) is not off it:
  dragging the keyboard talks on. No Enter on the mask (the user's decision 2026-11-06: it would not follow
  the theme): to send, stop it, then the keyboard's Enter.
- Tapped, what is settled is typed as it is said (060-voice-tap-to-talk.md, the user's decision): `live::Heard`
  carries `settled`, the end of the part that cannot change: of the closed segments only (`VoiceChoice` may still
  choose the open one otherwise), of the tagger's frozen labels only (`VoicePolishStream.frozen_prefix`), and cut
  just after a pause or end mark followed by something said (`live::settled_end`), so neither the tagger's
  marks nor `text::clean`'s joins straddle the cut. A Fun block's head closed with its end held for a seam
  (`FunTalk.Out.closed(text, held = true)`, `VoiceLive::closed(raw, held)`) is followed by what is said next, not by
  the next segment's own mark: its last mark settles once the first character said after it shows and, with the
  polish, is frozen and kept (a deleted 「嗯」 there leaves it open till the segment closes); a held tail closed as a
  noise ends that. `VoiceTalk` (`youmo-voice`'s `talk.rs`) types what newly settled (cleaned on
  its own) and composes the rest; were what was typed rewritten after all, only the part after the common prefix is
  typed at the end. The raw text instead (the polish failed: mid-talk, `Heard.fallback`, or at the end,
  `VoiceRun`'s `said` raw), what was typed is found in it as a subsequence, its marks skipped and a character of
  raw's it lacks (the 「嗯」 the polish took out) passed over (`VoiceTalk.rest(raw = true)`): 「我到了。」 typed, raw
  「嗯我到了马上走」, only 「马上走」 is left. `live::settled` types nothing where what shows does not start with
  the frozen part (out of step: it should not be). Mid-talk parts go straight in (`FcitxInputMethodService.voiceHeard`: `commitVoice`, synchronous,
  then the tail composed, in one batch edit); the last part goes through fcitx as the hold's does.  Another field mid-talk types what was heard so far into the first at once (`typeNow`,
  `commitVoice`: its connection is about to go); what the recognizer had not decoded yet is lost. Given up (15 s)
  or failed, tapped or held (`run.rs`'s `end_typing_what_was_heard`, every session), what was heard last is typed too (what was said stays, the user's rule), and the message is
  `voice_tap_cut_short` if anything went in (as it was said or now), `voice_hold_nothing` only if nothing did. The polish failing (`Heard::fallback`: the raw text, not in step with the
  polished part typed) stops typing as it is said for the rest of the talk. Each part is cleaned on its own, so a
  sound alone between two marks (「嗯，」「哦。」) can go where the whole cleaned at once keeps it: accepted. Held,
  nothing is typed before the lift (`asItGoes = false`).
- The end mark: `youmo-voice`'s `end.rs` by the field (`EditorTraits.sends`, `isMultiLine`, `isShortMessage`, a chat
  app's multi-line field) and 句末句号 (`keyboard.voiceEndMark`, 语音输入): a one-line field takes no end mark, a chat no
  「。」, anything else as said. Applied at the commit only; the composing text shows it as said.
- 标点换成空格 (`keyboard.voiceMarksAsSpaces`, off; `RunConfig.marks_as_spaces`): youmo-voice's `spaces` over all
  `VoiceTalk` gives out, before the writing (so 语音写法's own marks stay): each run of separators and spaces one space,
  ASCII `. , :` between letters or digits and `://` kept, quotes and brackets kept, a mark before a closing one dropped.
  A part typed as it goes holds its last space back for the next (`spaced`'s `before`), so a cancel leaves none; on, the
  run trims the end instead of `end::apply` and a tapped end adds no 「。」. The page greys 句末句号 while it is on.
- 灵敏度 (`keyboard.voiceSensitivity`, Normal; `RunConfig.sensitivity`, youmo-voice's `quiet::Sensitivity`): silero's
  threshold 0.35/0.25/0.15, the enhanced voice's hold 0.2/0.1/0.05; nothing else (minimum speech, the endpoints) moves.
  The base detector is sherpa's `Vad`, its threshold fixed when made: `VoiceEngine` keeps the spare with its threshold
  (`FlagVad`) and makes another at another one, `prepareVad` too; HarmonyOS's `Kept.vad` the same. 试一试 (`VoiceProbeMic`,
  a dialog of the page) reads the microphone (the clip microphone in debug) through `RsVoiceProbe` (`VoiceRead`, then
  `VoiceOddsInput`), silero's `compute` scoring each window; a sensitivity hears speech at its threshold for 0.16 s.
  It shows silero alone: the base voice still types soft text the detector missed under −50 dB (`VoiceQuiet`'s SOFT),
  the enhanced one's cut needs 0.25 s.
- 语音写法 (`writing.rs`; the file and the page's checks through engine-binding's `VoiceWriting`): after `text::clean`, before
  the end mark, over all `VoiceTalk` gives out (each part typed, the composing tail, `rest`, the card's `shown`), never
  over the heard text it keeps, which the raw text is matched against when the polish fails. 单位写成符号
  (`keyboard.voiceUnitSymbols`, off) writes the preset's units (毫克 mg … 摄氏度 ℃; no 度, 秒 or 百分之) right after a
  number in digits (a 万 or 亿 between allowed), not before a digit (「1米8」) nor in 克拉, 克隆, 克服, 升级, 升高, 升至, 升到,
  米饭, 米粒; the user's 「说法 → 写法」 (at most 500, said 1–16 letters or digits, written 1–32, each optionally after a number
  only; one on a preset unit's said and after a number keeps the preset's exceptions) over a preset of the same said. The
  longest said applying at a place goes, left to right once; a said written as itself is not counted a rewrite. Text
  already in the field before a part (typed, or left there by the app: `VoiceTalk.kept`, mid-word maybe) is looked at,
  never written nor matched across (`write(text, before)`): 「吃了50」 left, 「毫克」 is written after it; 「发微」 left,
  「信」 is not 微信; the card cuts where it was left as well. A setting, not
  a habit: on with 不用我的输入习惯 too. The page (`VoiceWritingFragment`, 语音输入's row in 写出来的字, after 句末句号) alone writes `voice/writing.txt` (`VoiceWritingManager`: `# youmo-voice-writing 1`, `said<Tab>written[<Tab>数字后]`
  a line, `數字後` read too, the header found under comments; lines that do not read are skipped and written back after the
  rules as they were, said once a process on the keyboard with their count (`voice_writing_unread`) and on the page; a
  later version's read as none, the page not opened (a toast), never written; a file that cannot be read is none this
  talk, said once). The keyboard rereads it at a talk's start when its time or length changed or the page saved since
  (a count of saves: two in the file time's grain, of one length, look the same). A backup from before 0.7.0 has none,
  so its restore deletes the phone's (said in the restore's confirmation and docs/settings.md).
  `youmo-eval voice-post --writing units[,<file>]|<file>` counts the places written anew: over the basic pack's F2-2500 output
  (1,542 stretches, 2026-11-27) 单位写成符号 wrote 16 places in 14 of them, none wrong; off, the texts are the same as before.
- The recognizer runs on 3 threads (one fewer than the cores on a phone of 3 or fewer): a 1.92 s chunk took 350 ms on 1, 226 on 2, 181 on 3, 189 on 4 on a Snapdragon 845
  (voice-eval `bench/stream_bench`, 2026-11-14), 3 leaving a big core to the UI. On the OnePlus 6T (2026-11-11, clip microphone, lifted at
  the speech's end) the lift to the text took 1.1–1.7 s warm on 3 threads (1.2–1.8 s on 2), and over 40 aishell sentences on 3 threads
  (2026-11-14) 1.38 s on average, 1.74 s at the 90th percentile: the 0.3 s tail, a
  chunk's decoding ~600 ms (the encoder ~180 ms of it, the rest the beam search over the hotwords), a second chunk
  as often as the padding asks; the polish ~30 ms, the user's words 6–18 ms a stretch reading as one on the emulator (none otherwise); the first talk after the models were let go
  ~1 s more (their load, overlapped with the capture). Debug line at the end, numbers only:
  `voice timing:` (first text shown from the first sample not zero; from the stop: the microphone closed, the
  backlog drained, the tail decoded, the polish; `pickMs`, `pickMaxMs`: the user's words of each closed stretch summed and the
  longest, the last one's inside the tail's decode; `livePickMs`, `livePicks`: those of what showed, asked beside
  the decoding, summed and counted, an ask still on its way at the end not counted; what was said).
- Debug line at the recognizer's end: `voice segments: speechStart=` (the first token's frame, from the opening)
  `segments=` (closed with something in them), for the UAT's lift offset (VO-23/24).

### Voice: the enhanced pack (Fun-ASR-Nano)

With the `fun` voice pack, `VoiceEngine.Models.Fun` holds one `FunAsr` (3 threads, on the fastest cores by
`cpuinfo_max_freq` through `youmo-voice`'s `pick_cores`; both weights repacked), let go on `TRIM_MEMORY_RUNNING_LOW` or `_RUNNING_CRITICAL`, or from
`TRIM_MEMORY_BACKGROUND` up (`VoiceEngine.trimLetsGo`; `onLowMemory` too), when no talk holds it. the run takes a talk as `youmo-voice`'s `FunTalk`: the capture thread sends each window with silero's odds
(a second instance of the APK's silero v6.3, `VoiceEngine.takeOddsVad`, on the high-passed copy (`VoiceRead`, **Quiet**), through `youmo-voice`'s `VoiceOdds`: each window with the 64
samples before it, zeros before the first, `VoiceOddsInput`, as silero's own wrapper feeds v5 and v6.3 alike and noise-eval's `Silero5`
measured the thresholds with; `Vad.compute` passes the model only what it is given (sherpa's detector, the base voice's, scores
its own contiguous 576 samples, the 64 extra after the window); given the window alone, v5's odds on speech fell from 0.98
to 0.86 clean and from 0.92 to 0.41 at −40 dB, and 9 of 30 soft talks opened no block; without an instance, or once it
fails, all is speech; `FunCutter` cuts at `FunConfig.threshold` 0.35 (`VoiceQuiet.THRESHOLD`; 灵敏度 lowers both, below), the base VAD's threshold too, and once a window
reached it down to `hold_threshold` 0.2 (0.15 under it), both while a segment waits for its 0.25 s and while it is open (sherpa's
detector holds only an open one and starts its wait over under the threshold): on v5 at 0.3, soft speech in a room wavered under 0.3 and opened
no segment (one clip at one window phase: seven windows at 0.37, the eighth 0.29); noise held in the band after speech
keeps a segment from pausing, its text then ending at the 8 s part cut (the noise sets have 0.8–4 % of windows there, and
their blocks ended at most 0.6 s later than without the hold); soft speech at about 0 dB SNR whose odds reach the threshold at no
window still opens nothing (VO-75, a known limit: no fallback to recognizing such a talk whole, the user's decision); it
ends a segment `pad_ms` (0.3 s) into its 0.6 s pause and begins one `lead_ms` (0.5 s) early: the odds fall before a soft last syllable has, and
without the pad after, 30 talks with a soft tail lost 12 characters, 6 with it; on v6.3 a soft first syllable is under the
threshold too, and at 0.3 s early a block late in VO-75's 「我们走吧」 read 「你们走吧」 (2 of 8 window phases offline, 2 of 3
talks on the emulator; 0.4, 0.5 and 0.7 s none; below); a block's 1.2 s pause and a seam's 3 s
are the speaker's, counted without the pads); the run's `FunTalk` hears each pushed `Pcm` with its odds and is released
when the audio ends. `FunTalk` decides what runs when: each call is a `DecodeFun` op run on `FunEngine.thread` (one
native context for every talk, so a closed talk's call is aborted rather than left running) and answered by a `FunText`
event. What it tells (live and closed text, written by its `FunTyped`: a closing block's text with the end held for it,
and what is not typed yet) the run takes as X-ASR's segments, with the user's 「总是换」 words
(`VoiceHomophones.alwaysOnly`) replaced after it; no n-best, no rerank. The user's words are
told to Fun instead, on whole blocks only (idle and at the release, and the end of a part alone in its block, below; not
ticks nor other part ends): `FunTalk`'s `hotwords`,
`VoiceHomophones.prompt_words` on the block's draft (a second try's: its first try's text; a part's end's: its last tick's), up to 5 read like a stretch
of it tones aside, `PROMPT_FUZZY`'s pairs too (speech's blurs, not the typing fuzzy setting), not written there already;
`fa_decode_whole`'s `hotwords`, the context prompt (`lib/funasr/README.md`). Fun's marks are kept (`FunMarks.KEEP`: `VoicePolisher.stream(add_marks = false)`,
but for a talk's end it left unmarked, which takes the tagger's stop at `finish` (ASCII `.?!` when the talk has no Han
and ends in an ASCII letter: `english_end`), and a seam's 。 FunTalk took out
(`marks::SEAM`, below), which takes the tagger's mark there;
written CER 13.98 against 14.34 stripped; a debug build can strip them, below). `youmo-voice`'s `FunBlocking` runs `unheld` then `fix` on each block, inside the run: held characters come from `rareHeld` over the CJK blocks (`recognizerChars`, no tokens to read). `alike` is
`HostApi.voiceAlike` (the engine's `EngineAssets::voice_alike`: the dictionary's words of the same reading, tones and length, a
held character's only among 通用规范 levels 1–2), asked once a word a talk; a word still there after `FunTalk` decodes its
block again without it is deleted (youmo-voice's `blocking::deleted`).
- Compute (fun-efficiency.md): no tick once the part's speech has paused (`FunCutter.paused`: its end comes within
  `pauseMs`, 600 ms), so the part's end starts from the last tick in speech. Before the release, the end of a part that
  begins its block, with no seam ahead, is decoded as the block's whole would be (`fa_decode_whole` from the block's
  start, its last tick the draft and the hotwords' source: none on a hot phone or for a part too short to tick) and, if
  the block then ends with that part alone (1.2 s of quiet more), is the block's whole: one call instead of a part end
  and a whole 1.2 s later (`FunConfig.whole_at_part_end`; `FunTiming.wholesAtPartEnd`, counted in `partEnds`). Its text
  read as a user's word the call was not given (`prompt_words` of it), or speech back within the block's pause, and the
  block is decoded whole as before; a blocked phrase in it, and the block's second try without it comes at once. Neither
  calibration line learns from its time: drafted by a tick or not at all, it decodes longer than the whole line's.
- The runtime not loading (an x86_64 build has no `libfunasr-jni`): the import refuses the pack (`DeviceEngineSupport`,
  `Reason.RUNTIME`, not CPU), and a pack already there says 增强语音不可用 at the microphone (`Failure.FunUnavailable`,
  `loadFailure`), not the models' message.

- Seams (fun-test1-issues.md §6.5): a block whose next may begin within `FunConfig.seam_pause_ms` (3 s) closes typing up to
  its last clause (`live::settled_end`) and holds the rest; the next block is decoded with it (`fa_decode_seam`: the
  audio from the held block's start, what is typed of it the forced prefix, hotwords and banned phrases as a whole
  block's, the cap a tick's less the prefix) when that fits where the block alone would (before the next tick, on the
  block's first try only, as a tick cuts the longer run short the likelier; at the release, a chosen block upgraded
  newest first with what `release_plan` left, `release_seams`, `fun/timing.rs`), not past `seam_max_ms` (40 s) from that start.
  Otherwise the block is decoded alone and joined to the held end with its 。 replaced by `marks::SEAM` (U+2063),
  but between two ASCII letters or digits, which the 。 alone keeps apart (100。200); a blocked phrase the join makes is
  cleaned. `VoicePolishTags::read` takes SEAM as a Fun mark and `mark_after` writes the tagger's label there (after a
  closing quote Fun wrote before it, too); it is never typed nor read as text (the polish's `rest`, `marks::unseamed`,
  `choice::Talk`'s kept stretches), and with no polish it is Fun's 。 again (`restored`: `VoiceLive::raw`,
  `text::clean`). A held block's typed text is never redone; the next prefix after a seam goes back to the held
  block's start (chains), after a join only the block's own typed text; a join past `seam_max_ms` from the chain's start
  types the held end and starts the chain at its own start. `FunTiming` counts seams and downgrades, the talk's last
  block apart (`seamsMid`, `seamsLast`, `seamDownsMid`, `seamDownsLast`, `seamMs`); a seam is neither learnt from nor
  judged for heat (its prefix is read, not written: cheaper a second than the whole-block line, where reading as fast
  would break a streak of slow samples).
- With Fun, the words of `VoiceHomophones` a stretch has as they are (`written_in`: Fun wrote them from the prompt) go to
  the polish's kept words as those put in do (`VoiceChoice.Talk`'s `told`), so no number rule writes 萧十一郎 萧11郎.
  `prompt_words` reads each word's toneless syllables once and only the words whose first is at a place.
- ADPF (fun-adpf.md): where the phone has PerformanceHintManager (API 31) and gives sessions, `FunHints` (the voice crate's `fun/hints.rs` over the app's sessions; one per
  `Models.Fun`, closed with it) tells it each call's pace as `FunTalk` says it (`FunRecognizer.pace`): a live tick in a
  draft session, its target `tick_target_share` (0.4) less part ends' share of its interval (`FunInterval.tickTargetMs`,
  never under the tick at full speed), so a tick slowed to it keeps ticks and part ends within `duty`; part ends, wholes,
  seams and all after the release in a fast session (target 100 ms, each call late); a call not told (a hot tier's)
  closes both, made again for the next told. Both sessions over `fa_threads` (the recognizer thread and the pool's two), moved by
  `setThreads` (34) or made again when the recognizer thread changes; API 35's `setPreferPowerEfficiency` on the draft
  session before a tick, off before any other call, never again after a tick late with it. No session, or any call
  throwing: nothing told till the model is let go. A tick told and within a target that gave room (over 1.05× the line)
  is neither learnt from nor slow, nor breaks a run of slow calls (`FunCalibration.tick`'s `paced_ms`): its speed is the
  one asked for. At a target no wider than the line (a slow phone's, the interval stretched) it is learnt as any. No setting; below API 31 nothing changes.
- Tier: `VoiceHeat` reads the thermal status (listener), the headroom (API 30, polled every 10 s) and battery saver into
  `youmo-voice`'s `heat_tier`, then `FunTalk.heat`, which only lowers it for the talk. HarmonyOS's `VoiceHeat.ets` reads the thermal
  level (callback, and every 10 s) and the power mode, which tells no change; `voice.rs`'s `phone_tier` gives them to the
  same rule: `HOT` and above is Android's MODERATE, as both are where an app is to lower what is not critical, and the
  three saving modes are battery saver. It has no headroom.
- Speed: `FunTalk.calibrationAfter` is kept per device fingerprint and pack version (`VoiceFunCalibration`,
  device-protected prefs) and passed to the next talk. 语音输入's 语音包 row estimates from it: an 8 s part's tick
  within 1 s is 说话时就出字 (`CalibrationState::streams`, both platforms'). HarmonyOS keeps the calibration in the data
  group, where the app's page can read it, and takes over the keyboard's own file of 0.8.0 once.
- Notices (`VoiceRun`'s `Hint::Notice`, each once a talk): HOT and BEHIND are status lines; STOPPED (60 s behind) also stops the
  microphone as an audio-focus loss does (the run's `stop_now`), what was said still recognized and typed.
- Give-up: once stopped, `VoiceRun`'s `Tick` asks `FunTalk.overdue` (15 s from the last final text) every
  second until it gives up, then waits 15 s more at most; X-ASR's talks have none and end at the first 15 s.
- Timing: `voice timing:` is `FunTiming.line()` (its last fields ADPF's: `adpfTicks`, `adpfFast` the calls told and
  done, `tickTargetMs` the longest target, `ticksLate` those past it, `tickMaxMs` the longest tick) plus the app's numbers (first shown, stop to said, thermal status,
  headroom, battery saver), logged in debug builds and with 详细记录日志 on (`CoreLog.verbose`), numbers only.
- Debug switches (VoiceClipProvider, debug builds): `hot on|off` (each talk part by part), `slow <k>` (`SlowedRecognizer`),
  `marks keep|strip` (Fun's marks stripped and the polisher's added, to compare), `adpf on|off` (FunHints told nothing).
- Licences: `VoiceFeature.credits` names the installed engine's models (both without a pack) and every voice library in the APK.

### Voice: other apps' playback paused

- 说话时暂停播放 (`keyboard.voicePausePlayback`, on, 语音输入): music playing was heard as speech (GitHub #7). `VoiceSession.begin`
  hands `DeviceVoiceModels` the AudioManager, or null with the switch off; `VoiceFocus` takes `AUDIOFOCUS_GAIN_TRANSIENT`
  (`USAGE_ASSISTANT`, speech) in `DeviceVoiceModels.capture`, just before `startRecording`, and gives it back as the capture ends
  (the tail recorded, a read error; `stopMicrophone`, `closeMicrophone`) and in `close()` (cancelled, dropped, the field left, a read blocked in the HAL):
  the focus lasts as long as the microphone, not until the text is in. Not `_MAY_DUCK`: ducked music is still heard.
  A `VoiceFocus` is one talk's: a `take` after its `giveBack` does nothing, so a capture starting after a close never
  holds the focus for good. Refused (during a call; or where the system counts a keyboard as background, the
  focus-request hardening of Android 15+ apps), the talk records as if the switch were off.
- Lost while held (`AUDIOFOCUS_LOSS`, `_LOSS_TRANSIENT`: a call ringing, an alarm, another app playing; told once):
  `VoiceListener.interrupted` (on the main thread) → `Ui.interrupted`, which each talk hands its own state machine: held, `VoiceHold.release`
  as a lift would (in the cancel zone dropped, as `fieldLeft` drops it; else released, so a slide up, a lift or the
  call screen taking the touch while it is recognized drops nothing); tapped, `VoiceTap.Press.INTERRUPTED` (`STOP_NOW`;
  stopping already, `CUT`; then a tap is the tail's press). Typed, it is `VoiceSession.stopNow`: stopped with no tail,
  the ring is not speech.
  `_CAN_DUCK` (a notification, a navigation prompt) is ignored: we play nothing to duck, and stopping on every
  notification would cut talks short.
- Tests: `VoiceFocusTest` (the request, refusal, losses), `DeviceVoiceModelsMicrophoneTest` (held from the record's start,
  given back however it ends; a loss told), `VoiceFocusUatTest` (the switch, a loss stopping a held and a tapped talk with no tail, the finger or a tap while it is
  recognized), `VoiceTapTest` (the interruption in each state).
  Whether players pause and resume is a device's (VO-57).

### Voice: the tail after the lift and the gain

- **Tail**: lifting to type keeps the microphone on for `VoiceCaptureEnd.tail` (0.3 s, counted in
  samples at the record's rate) from the lift. The lift's `MotionEvent.eventTime` goes
  `VoiceHoldSession.lift(at)` → `VoiceRun`'s `UserStop`; the run turns it into a
  frame by the reads' `AudioRecord.getTimestamp(TIMEBASE_MONOTONIC)` (`Pcm`'s `at`) (`VoiceCaptureEnd.frame_at`; a timestamp
  of nanoTime 0 taken as none). The stop point, lift frame + tail, is clamped to
  [read, max(read, min(captured, read + bufferFrames)) + tail + 0.2 s] (captured: the timestamp's framePosition, so a reader running behind still gets all up to the lift + tail; a framePosition past what the buffer can hold unread is the HAL's error and not believed at all, the tail then counted from what was read, as it kept the microphone open some 2.5 s past the lift); without a timestamp it is what was read + tail. Capture stops at the
  first window boundary at or past it, or after 1 s with no samples since the lift; a read error
  after the lift ends it as a stop does (the sentence typed). `VoiceCaptureEnd.window` is the
  per-window step, so its order (the lift seen before the window is counted) is tested in `youmo-voice` (`tests/parity.rs`).
  Why: lifting 300 ms before the speech ends lost the last character 57.7% of the time, at the end
  10.7%; with the tail, lifting 300 ms early lost it 10.7% of the time, as lifting at the end did. Lifting in the cancel
  zone, `drop()` and `inputEnded()` close at once, as before. Tapped, a press (the microphone, the mask, a press
  off the mask) types what shows with no tail (`typeShown`); the keyboard hidden and the quiet minute are
  `finish(now)`: the same tail from then.
  A new press after the lift (`ACTION_DOWN`/`POINTER_DOWN` anywhere on the input view for the space
  card; the microphone, the mask or a press off it once the tap's talk stopped otherwise) calls `VoiceSession.cut()` (`Interrupted` to the run): the tail ends,
  what was heard is still typed. On the card (it covers the keys only) the press counts for nothing; a press on the toolbar or the candidates ends the tail the same way and then acts as usual (design N2). The UI does not change (识别中… at once).
  The space card covers the keys, so there any
  press only ends the tail and counts for nothing (VO-25, unchanged by owner decision 2026-10-26).
- **Gain**: `VoiceGain` (`youmo-voice`'s `sound.rs`), one per microphone opening, on each window after `read()` and
  before the recognizer and the level bar, so both hear the same. Level: the 3rd
  loudest window RMS of the last 31 (~1 s), the first 3 windows left out; env falls at most 3 dB/s;
  gain clamp(−30 − env, 0, +20) dB, held so a window's peak stays under 0.99; rises ramp across the
  window. Normal speech passes unchanged, but for its first two windows (~64 ms) after a quiet
  stretch, lifted up to the peak limit until the 3rd loudest catches up. Why: VOICE_RECOGNITION has no AGC (CDD 5.4.2), soft speech comes in at −50 to −60 dBFS where
  silero (the VAD before 0.6.0) did not fire; at −26 dB CER 30.87% → 7.17%, no-result 15% → 0, noise 3·2·1·1 of 159.
  It is tailquiet's `Gain2` sample for sample (`youmo-voice`'s `goldens.rs`, a golden sample, ≤ 1e-5; its generator, with Gain2 copied in, is
  `lib/ime-core/src/test/resources/voice/gain_golden.py`, and each parameter changed alone changes it). Debug
  builds log one line of numbers at the close (`voice capture:` liftFrame, stopAt, read, envPeak,
  peakGainDb: the gain where env peaked, vadWindows: the windows silero ran on, 0 if it failed to load) for
  the UAT (uat/12 VO-09/23/24/25/73), with `voice segments:` above (segments typed, and `dropped`: those
  with text the quiet took for the room's). Every build, verbose or not, logs one `voice talk:` line at every talk's end, numbers only: how it ended
  (`end=`: done, closed, cancelled or failed, so a talk slid away or cut short is in the log too), the engine,
  base's segments kept and dropped or Fun's windows at the threshold (`oddsSpeech`; the cutter's hold under it counts none), blocks, wholes and part
  ends; envPeak, peakGainDb and vadWindows as above; `VoiceQuiet.summary` (windows, with sound, voiced, the floor, the
  3rd loudest, the segments judged and each one's last `VoiceQuiet.Why`: voiced, soft, blind kept; unvoiced, latin,
  no_level dropped); and whether anything was typed. A tester's log tells a VAD that heard nothing from a gate that
  dropped what it heard. The run writes the line as a `Log` op (`youmo-voice`'s talk line); uat/scripts/12-voice.py's `fun_talk` reads it as name=value pairs, so the two change together.
- **Quiet**: the run's quiet (`youmo-voice`) decides per recognizer segment whether
  it is typed (and shown). The run cuts the talk into those segments from the stream's events (`FeedStream` and
  `FinishStream` ops on `voice-run`, sherpa-onnx in DeviceVoiceModels' `XasrDecoding`) and feeds its quiet the windows of
  each pushed `Pcm` with silero's answers (`RunVad` ops).
  The gain lifts a quiet room 20 dB and the recognizer reads the lifted floor (a fan, traffic, plain
  zeroes) as a short English phrase, 「I'm sorry.」 in 118 of 126 such results measured (a OnePlus 6T at
  −66 dBFS typed 「I'm sory」, 2026-11-06; an emulator's silent microphone 「H」「I'm」), and a louder
  noise as anything (「哈哈」「现在」). A segment is typed if silero VAD heard speech in one of its
  windows at least (v6.3 in the APK, `vad/silero_vad_v6.3.onnx`, threshold 0.35, on the gained samples high-passed, below, its
  flag `isSpeechDetected` read each window: 0.16 s of speech, 6 windows, before it says so (`VoiceQuiet.MIN_SPEECH_S`;
  sherpa's 0.25 left a crisp 「好」「对」 of 0.15 to 0.3 s unvoiced, below); its segments unused);
  a short Latin one (12 letters or fewer, no Chinese) only if its windows are loud as well (3rd
  loudest −50 dBFS or louder, or 8 dB over the talk's 10th-percentile floor; raw windows before the
  gain; all-zero ones, ones under −100 dBFS (digital silence: the UAT clip microphone's sparse ±1
  between clips is −111, and would put the floor 50 dB under the room) and the first 3 with sound
  left out). A segment silero heard no speech in is typed only if soft: not a short Latin phrase, and
  its 3rd loudest window under −50 dBFS (`LOUD`). Neither v5 nor v6.3 hears speech that soft over a room
  (VO-32's clips, 5 dB over a −62 room, after the talk's first silence: v5 had no window at 0.1 to 0.3; v4 at
  0.2 heard 61 of 79), and the noises it read as Chinese were −38 dBFS and louder (noise-eval's
  noiseonly, the quiet golden's `noise-26`). No VAD (its model failing to load, or a window it failed on
  in the segment): everything is typed (`DeviceVoiceModels.speech` answers none). The enhanced pack's blocks and live text are asked the same
  (`FunTalk`), each block on its own span (the live text too, so a noise's block open beside a voiced one
  never shows), on this first instance's flags, not the cuts' odds. Both give silero contiguous 576 samples a window, not
  the same ones: the flag comes from sherpa's own buffering (`acceptWaveform`, the 64 after the 512, one window behind),
  the cuts' odds from `VoiceOdds` (the 64 before); and the flag needs 6 windows at the threshold where the cutter needs 8 to begin (0.256 s): a block with
  no voiced window is one begun at the release with less, or one whose onset the cutter held under it, which the flag
  never calls voiced (a test makes one of noise); the per-block gate drops it.

  The VAD for any text (0.7.0; before, silero v4 at 0.2 and the rule for short Latin only) was measured
  on recordings in noise (the app's X-ASR, its endpoints and
  segment spans, the rule in Python): 28 talks of pure noise typed 7 (5 「I'm sorry.」, 「哈哈」, 「现在」)
  and now 0; on 150 sentences clean, 30/40 dB softer, in tap water, pink and car noise down to 0 dB no
  sentence was lost and CER stayed or fell (clean 6.31 → 6.12%), with the soft exemption or without; VO-32's
  four clips after 0, 1 and 3 s of silence lost 5 of 12 without it, 0 with it. The same rule on v4 lost whole
  sentences (14 at tap water 0 dB with threshold 0.5), so it was measured with v5 (v6.3 measured below). v5 at 0.2, 0.3 and 0.5
  measured the same there. Min speech (the same script, its detector with sherpa's 5 s rule: past 5 s of
  speech the threshold is 0.9 and the silence 0.1 s): 0.25, 0.16 and 0.1 s measured the same on all of
  the above (0.064 s typed noise in the clean set's pauses: 6.12 → 6.31%); the noises' longest run at 0.3
  was 2 windows. A one-character answer (「好」「对」「行」「是」「嗯好」, macOS `say`, 9 voices at 200 and 320
  words a minute; Common Voice's 九 六 零), at −30/−40/−45 dBFS over white −66 or pink −62: of the 558
  the recognizer wrote, 0.25 s typed 309 (at 320 words a minute 81 of 270), 0.16 and 0.1 s 552 (the 6
  others a 六 written 「Yeah.」, a short Latin phrase dropped at any), 0.2 s 390, 0.18 s 480. the quiet golden's
  `hao-crisp` and `shi-crisp` are two of them. The cost is in short noises, not steady ones: voice-eval's
  `sets/noise` (159 FSD50K clips, at their level and at −30 and −40 dBFS, 477 talks, 328 with text) typed
  38 at 0.25 s, 41 at 0.2, 48 at 0.18, 59 at 0.16 (sneeze 15, throat 14, breathing 14, cough 6, door-knock
  3; 21 of them a short Latin phrase) and 68 at 0.1; 0.6.3, typing all Chinese, at least 74. 0.16 s is the
  most of these that keeps the 552 (0.13 s measured as 0.16: both 6 windows). `quiet_eval.py` runs the set;
  On v5, the quiet golden's `cough-fsd` was dropped at any, `sneeze-fsd` typed at 0.1 s and dropped at 0.16 (v6.3: below). The enhanced voice's cutter (0.256 s at 0.3) began a block on 396 of the
  558 (v4 at 0.5, before 0.7.0: 378); the rest only at a release while they still sound.

  Both silero instances get a copy of the gained window through `youmo-voice`'s `VoiceRead` and `VoiceHighPass` (2nd-order
  Butterworth at 150 Hz, scipy's `butter`/`sosfilt` coefficient for coefficient, its state kept across a talk's reads,
  one per opening, no allocation for a whole window; `VoiceRead` makes a non-finite sample 0 before the gain, the filter and `VoiceQuiet` read it; `VoiceOnset`, which reads the window first, takes one as 0 too); the recognizer, `VoiceQuiet`'s
  levels, the onset and the level meter keep the capture as it is. A car's cabin (DEMAND TCAR, most of its energy under
  50 Hz; `VOICE_RECOGNITION` is raw) 20–25 dB over the speech held v5's odds under 0.3 although both recognizers wrote
  the words: the base voice dropped them as unvoiced and loud, the enhanced one cut no block. The levels stay raw on
  purpose: the rumble is what the recognizer hears too, and loud with no voiced window is still the noise rule's case
  (the eval below measured it so). Measured with `noise-eval`'s replicas (`sets_run.py`, 60 sentences a set; the flags
  from sherpa's own detector as the app reads them, 576 contiguous samples a window, the cuts from `VoiceOdds`'s
  context odds; CER % / sentences with nothing typed; noise: talks typed, of 28 noiseonly + 318 FSD50K at their level
  and 30 dB down + 16 rooms = 362), on v5 at 0.3:

  | set | base, no filter | base, 150 Hz | enhanced, no filter | enhanced, 150 Hz | enhanced, whole talk |
  |---|---|---|---|---|---|
  | clean | 4.12 / 0 | 4.12 / 0 | 3.78 / 0 | 3.78 / 0 | 3.89 / 0 |
  | soft, 40 dB down | 3.89 / 0 | 3.89 / 0 | 3.21 / 0 | 3.44 / 0 | 3.89 / 0 |
  | tap water 0 dB | 20.05 / 1 | 18.10 / 0 | 15.69 / 1 | 14.32 / 0 | 13.97 / 0 |
  | pink 0 dB | 14.78 / 0 | 14.78 / 0 | 8.71 / 0 | 9.62 / 0 | 9.62 / 0 |
  | car, speech band −15 dB | 4.93 / 0 | 4.93 / 0 | 3.55 / 0 | 3.32 / 0 | 3.67 / 0 |
  | TCAR −20 dB | 6.64 / 1 | 5.27 / 0 | 13.75 / 1 | 5.38 / 0 | 4.58 / 0 |
  | TCAR −25 dB | 37.34 / 22 | 7.79 / 0 | 52.35 / 23 | 9.74 / 0 | 6.19 / 0 |
  | noise typed (362) | 18 | 18 | 31 | 30 | 285 |

  0.6.3 (v4, its rule for short Latin only) typed TCAR −25 dB at 7.79 / 0 and 64 noises. 100 Hz lost one (base TCAR
  −25 dB 9.16 / 1 against 7.79 / 0, an earlier replica that took the context odds for the flags). It is near silero's
  edge: one sentence at 30 offsets of the cabin, filtered, was voiced at all 30 at −25 dB, at 14 at −30 dB (v6.3 the
  same), at none at −35 dB.

  The model is silero's own v6.3 (`silero_vad.onnx` of the v6.3 tag, MIT; v5's inputs, outputs, state and 64-sample
  context, IR 8 / opset 16), at 0.35, its hold 0.2. With the high-pass, over the same replica's wider sets (12 speech
  sets of 60, the 10 noisy ones' CER averaged; noise as above):

  | set | base, v5 0.3 | base, v6.3 0.35 | enhanced, v5 0.3 | enhanced, v6.3 0.35 |
  |---|---|---|---|---|
  | clean | 4.12 / 0 | 4.12 / 0 | 3.78 / 0 | 3.78 / 0 |
  | soft, 40 dB down | 3.89 / 0 | 3.89 / 0 | 3.44 / 0 | 3.44 / 0 |
  | tap water 5 / 0 dB | 11.68 / 18.10 | 11.68 / 18.10 | 8.13 / 13.86 | 8.25 / 12.94 |
  | pink 5 / 0 dB | 8.02 / 14.78 | 8.02 / 14.78 | 6.53 / 10.31 | 6.64 / 9.16 |
  | café 5 / 0 dB | 9.16 / 18.44 | 9.16 / 18.44 | 6.87 / 16.27 | 8.36 / 12.83 |
  | street 0 dB, far field | 7.10 / 9.16 | 7.10 / 9.16 | 5.96 / 6.64 | 5.84 / 4.93 |
  | car −15 dB, TCAR −25 dB | 4.93 / 7.79 | 4.93 / 7.79 | 3.21 / 9.62 | 3.67 / 9.28 |
  | noisy sets' CER | 10.92 | 10.92 | 8.74 | 8.19 |
  | sentences lost | 0 | 0 | 0 | 0 |
  | noise typed (362) | 18 | 12 | 30 | 26 |

  The base voice lost 6 leaks and gained none; the enhanced one 13 and 9 (noiseonly's 「好家伙。」「好。」「对对对。」
  among them). 0.4 lost a TCAR sentence for either voice, under 0.35 more noise was typed. the quiet golden's goldens on
  v6.3: `sneeze-fsd` is dropped again, `cough-fsd` (「咳咳咳咳咳咳，」, over white −66 dBFS) typed (9 voiced windows at its window phase, 1 of 8; at −60 dBFS 4 of 8; none at
  0.4; VO-09's `noise-throat`, the same throat between digital silence, none at any),
  `zouba-q44-room` unvoiced and kept for being soft. `cut_golden.py` keeps the cuts' odds of `car-speech` and
  `car-only`.

  The enhanced voice's lead (`FunConfig.lead_ms`, how early a segment begins), on v6.3 at 0.35 with the high-pass, the same
  replica (each block's text by fa-replay; the base voice has no lead):

  | set | 0.3 s | 0.4 s | 0.5 s | 0.7 s |
  |---|---|---|---|---|
  | clean / soft | 3.78 / 3.44 | 3.44 / 3.67 | 3.55 / 3.44 | 3.32 / 3.44 |
  | noisy sets' CER | 8.19 | 8.64 | 8.29 | 8.50 |
  | sentences lost | 0 | 0 | 0 | 0 |
  | noise typed (362) | 26 | 24 | 21 | 20 |
  | VO-75's 「我们走吧」 wrong, of 8 phases | 2 | 0 | 0 | 0 |

  0.5 s: of the 10 noisy sets' sentences that changed against 0.3 s, 55 were better and 48 worse (a set moved by
  −0.6 to +0.5); 0.4 and 0.7 s moved sets by up to 1.8 and 1 point. A block is 0.2 s longer, its whole that much more to
  recognize; a seam's pause counts the lead and the pad, not the block's gap.
  The rows below are 0.6's, on v4 at 0.2.
  The VAD is
  taken after `startRecording()` (the record's 2 s buffer holds the first words meanwhile), a spare
  made beside the models' load and kept from opening to opening (`VoiceSpare`), let go with them;
  debug builds log its time per window (`voice capture:` vadMeanUs, vadMostUs).
  The spare is made when a talk starts (`load()`, beside the models): the first press after the
  process starts finds none ready and makes one after `startRecording()` (some tens of ms, the
  record's buffer holding what is said meanwhile); from the second press on the last one is reused.
  Not made when the voice key shows (0.5.x's prepareVadSoon): that would need a hook in the main
  code for a cost the record's buffer already absorbs.

  Measured by `lib/ime-core/src/test/resources/voice/quiet_eval.py` (Gain2 → the 060 streaming models with the app's
  endpoints, silero per window; aishell 0–39, ascend 0–39, Kokoro's English phrases, the q44 clips,
  FSD50K; R the room's white noise, L the speech's 3rd loudest window, dBFS; CER / share of
  "没有听清"; noise rows: talks typed). Rules: d4d0981c6 none; 077374d11 the talk's level; (a) rise
  6 dB, 3 windows in a row; (b) silero 0.2 heard any speech; chosen: short Latin and loud and voiced.

  | case | d4d0981c6 | 077374d11 | (a) | (b) | chosen |
  |---|---|---|---|---|---|
  | aishell R−66 L−58 | 20.6% / 0% | 26.7% / 8% | 20.6% / 0% | 33.8% / 20% | 20.6% / 0% |
  | aishell R−66 L−60 | 29.9% / 0% | 95.3% / 90% | 54.1% / 30% | 62.6% / 52% | 29.9% / 0% |
  | aishell R−66 L−62 | 38.1% / 0% | 100% / 100% | 97.6% / 92% | 93.4% / 90% | 38.1% / 0% |
  | aishell R−60 L−54 | 29.9% / 0% | 96.6% / 92% | 61.6% / 40% | 43.7% / 25% | 29.9% / 0% |
  | aishell R−60 L−58 | 49.9% / 12% | 100% / 100% | 100% / 100% | 97.6% / 98% | 49.9% / 12% |
  | aishell R−60 L−62 | 85.3% / 42% | 100% / 100% | 100% / 100% | 100% / 100% | 85.3% / 45% |
  | q44 clips in R−60 / R−66 | 0% / 0% | 100% / 100% | 100% and 67% | 100% and 67% | 0% / 0% |
  | 2 s of room, then aishell L−58, R−60 | 47.9% / 8% | 100% / 100% | 100% / 100% | 100% / 100% | 47.9% / 8% |
  | ascend R−60 L−54 / L−58 | 56.6 / 71.7% | 99.3 / 100% | 62.1 / 100% | 59.6 / 96.2% | 57.1 / 72.2% (+3% 没有听清 each) |
  | English phrases (48) R−66 L−30 to −56 | 4.7–13.6% / 0% | the same | the same | the same | the same |
  | English phrases R−66 L−58 / L−60 | 22.1 / 19.0% / 0% | 22.9 / 100% | 22.1 / 19.0% | 26.4 / 39.9% | **27.1% / 6%, 98.8% / 90%** |
  | English phrases R−60 L−50 / L−52 | 18.6 / 12.8% / 0% | 18.6 / 16.7% | the same as d4d0981c6 | the same | 18.6% / 0%, 16.7% / 4% |
  | English phrases R−60 L−54 / −56 / −58 / −60 | 11–26% / 0–2% | 100% | 11% to 100% | 11% to 100% | **100% / 98%, 98%, 96%, 94%** |
  | room alone: white/pink, −66/−60 (32) | 31 typed | 1 | 5 | 0 | 0 |
  | FSD50K room, household, keyboard, traffic 30 dB down (60) | 52 | 25 | 22 | 2 | 2 |
  | the same at their level (60) | 40 | 35 | 35 | 10 | 9 |
  | zeroes | 0 (the app: 「H」「I'm」) | 0 | 0 | 0 | 0 |

  The cost is English said softly: a short English phrase (「OK」「Thank you」「Good night」…, 12
  letters or fewer, no Chinese) whose 3rd loudest window is under about −52 dBFS in a −60 room, or
  −60 in a −66 room, is dropped nearly always (没有听清). Said at a normal level (−30 to −50) it is
  typed, a lone 「OK」「No」「Yes」「Hi」 too (silero hears them: the quiet golden's golden cases, VO-33).
  Typing a loud short Latin segment without the VAD (so a lone word shorter than silero's 0.25 s of
  speech could pass) was measured and not taken: no English phrase more was typed, and FSD50K's
  room typed 8 of 15 talks (0), keyboard 9 (2), traffic 10 (5), 30 dB down 16 of 60 (2).

  The room going on after the speech (quiet_eval's `tail`: 你好/我们走吧/今天天气很好, normal and
  q44, and the faded *-q44-room clips; 3 s of pink room after, R−60/−66, the app's hotwords; 8 each,
  112) typed 「欢迎」 0 times. Extra text: nihao-q44 at R−66 typed 「你好好」 2 of 8 (h3 and h4 alike; measured before h2 was taken, not rerun under it);
  zouba-q44-room at R−60 was misheard 4 of 8 (我们走了, 我没走到), as the q44 clips were before.

  VO-32's occasional 「你好。欢迎您」 on the emulator is not explained; suspected, not shown: the
  room clip's hard-cut edges. Offline (quiet_eval's `edge-*`: nihao-q44-room as cut hard, kept outside
  the repo at voice-clips/hard/, k = 0..496 samples in, 32 offsets, 「欢迎」 in the typed text):
  repro, the clip mic's floor (±1 in 128) before and 3 s after: 0/32; (i) −60 pink room before and
  after instead, joined at the clip's hard edges: 15/32; i_fade, (i) with the clip faded 50 ms: 9/32;
  (ii) the floor with the clip faded: 0/32. The emulator's case (the floor around it) was never
  reproduced here, and fading lowers (i) but does not end it, so the edge is at most part of it; in
  the one traced (i) talk the 「欢迎您好」 tokens sat at 1.96–2.32 s, the clip ending at 2.11 s, no window
  voiced. On the emulator (2026-11-07, 8 runs each, nihao-q44-room 3 tries a run) the hard-cut
  clips failed VO-32 in 4 runs, 5 of 24 tries wrong (「你好。欢迎您好」 among them); the faded ones
  passed all 8, 0 of 24: the edge is the likely trigger there, though offline it is not reproduced.
  The clips fade now (voice-clips.py). No rule changed: h4, every segment after a typed one held to the short Latin bar, ends
  「欢迎」 in all four (0/32) but loses a second soft sentence 1.5 s after the first (`two`, CER R−60
  L−54 29.1% → 67.0%, L−58 48.1% → 73.6%, R−66 L−58 24.7% → 35.4%).

  A premise: a pause is a segment of its own only past the recognizer's endpoint (1.2 s of silence
  after text). Room heard as text and Chinese begun within 1.2 s of it would be one segment, the
  room's text typed with it. Not seen: in 160 talks of 1 or 2 s of room before aishell at L−58 the
  room was never heard as text (it takes a longer stretch of room alone), so no Latin was typed with
  the Chinese. The q44 clips: 3rd loudest window −59.5 dBFS as made, the debug log's env −60 to −54
  on the emulator. the quiet golden's golden cases: `lib/ime-core/src/test/resources/voice/quiet_golden.py`.
- **Polish guard**: `VoicePolishStream` applies `VoicePolishTags::guarded` to the tagger's labels:
  an English letter is kept, nothing written after a full stop. Its del took the second r of
  「sorry」 (「I'm sory.。」); on ascend's 142 texts with English it changed letters in 10, guarded
  in 0, the Chinese unchanged; repeated English words (「big big」) are no longer taken out.
  A number's character, Chinese (`NUMBER_CHARS`) or an ASCII digit, is never deleted (replaced it may
  be: 2个 as 两个); the tagger's vocabulary has the digits 1–8 alone, so a hotword's 0 and 9
  (「iPhone10」) read as <unk>.
  A deleted run of Chinese said within the 20 characters before it (`REPEAT_BACK`; the window's lead reaches that far),
  with a character that is not a sound between (`SOUNDS`), is kept, whether or not that copy was deleted too (keeping
  only after a kept one dropped 就是, 然后 said again the references keep: blk12 written CER 13.92 → 13.98). Not when
  beside a copy of itself, nor inside two copies side by side of up to 6 characters that reach past the run (a doubled
  word, 妈妈, is no stutter), nor a sound alone: 「可能有两三种可能吧」「喜欢不喜欢」「我妈妈……看妈妈」 kept,
  「可能可能」「平平台」「我们嗯我们去」 cut. A whole sentence said again is kept too: a deleted run whose sentence, from
  one end to the next, is a copy of the sentence beside it (「发微信给我。发微信给我。」, VO-72: the v4 tagger takes only the
  second 信, the older one all of it); the talk's start and end count as ends, and a deleted run over an end is judged a
  sentence at a time (「好的。好的。好的。」 keeps all three). The ends
  are Fun's 。？！, the .?! it writes after English, and a block's pause (`marks::SEAM`), its marks read apart from
  the text, and with either pack the segments' ends (Fun's blocks; the voice pack's endpoints: 1.2 s of silence, or a
  segment grown too long), which `VoiceLive` passes to `VoicePolishStream.update`/`finish` and keeps over a restart.
  The voice pack's recognizer writes no marks, and Fun often writes none after a block it reads as going on (said
  three times 2.5 s apart, its second and third 「发微信给我」 came with no stop: by the marks alone the two read as one
  stutter and both went). While a copy is still being said its end is not known yet, so while what follows the last end begins
  the sentence before it again, neither is frozen (nor typed): the labels wait for the copy's end, or for the first
  character that parts from it (a longer sentence that starts alike is held that long too). A stop on the live text's
  last character does not count as that end, since Fun writes one on every tick and it may yet go; a segment's or
  block's close does, and labels are judged again then, with no new text needed. Only sentences of up to 31
  characters (`SENTENCE_LONGEST`, under half the window) are told apart so; a longer one is judged by the stutter
  rules as before: two copies of it hardly fit one window (64 characters) and what froze while it was said stays,
  so the end alone could not keep it whole (a copy deleted as it is said can lose its start there, before and now).
  A word again across a cut's stop (「东。东西」, the cut's overlap) or
  said again after a pause with more following (「我们」, a pause, 「我们去吧」) is not whole and still goes; only a
  segment said again whole, alone, stays, a stutter so too: on X-ASR's 2,687 stretches (F2-1000) the one text it
  changed is such, 「还有一些」 said again as segments of its own kept whole each time where the reference has it once
  (written CER 13.67% both); on Fun's blk12 and long sets (2,584) it changed none.
  The guard as a whole (`youmo-eval voice-post --source tagged --guard off|on`,
  F2-1000): Fun's blk12 (KEEP) CER 9.19 → 8.77%, written 14.30 → 13.92%; X-ASR CER 9.46 → 8.91%, written 14.15 → 13.67%.
  `apply` stays voice-eval's tags.py to the letter (`guard = false` for its goldens).

### Voice: measured and not used

- Pinyin instead of characters from the recognizer, for the engine to turn into text: with every syllable right the CER over eight
  sets is 7.61% against 6.50% today; 84% of what is wrong is a homophone picked.
- Chunks of 960 ms in place of 1920: the end comes sooner (1.71 s of padding), the five general sets lose 0.18 points, AISHELL 0.64, by
  the chunk itself, whatever it is tuned on.
- Rules that take fillers, stutters and self-corrections out, and spoken commands: taken off by the owner, they go off by mistake;
  the polish model does the fillers. A pass of a language model over the sentence: not done.
- Fun-ASR on the GPU (OpenCL): on the 6T each stretch is slower than on the CPU, the decoder writes garbage and the first load takes
  33–69 s.
- A denoiser before the recognizer (GTCRN, DPDFNet2): more errors with both packs (the basic one in tap water at 0 dB, 20.94 → 33.08%).
- The text before the cursor in Fun's prompt: even the right one makes more errors (5.08 → 5.30–5.63%).

## Strings and languages

The app speaks 简体中文, 繁體中文 and English (`AppLanguage`, chosen in the settings, independent of
the phone's language; below Android 13 appcompat gives it to the activities alone, so `FcitxApplication.getResources` and the service's
have it from the app's own copy, `Locales.picked`, as the settings' row does, and are told of a pick before appcompat, which takes the application's languages for the phone's when the
phone's are picked again; a backup restores the app's copy, not appcompat's own, so each start hands appcompat the app's, `AppLanguage.handStored`) and nothing else: `androidResources.localeFilters` drops libraries'
other translations. The host's own texts (the status area's toggles, tips, the input method name
overlay, the default group's name) are app string resources too (`AppHostStrings`); there is no gettext.
HarmonyOS and iPhone speak 简体中文 alone, their words written in the ArkTS, the Swift and the Rust that says them
(ffi-ohos, ffi-ios, `themes/src/said.rs`), not in resource files: look for a sentence in all three.
