# The keyboard's view

The service, `InputView` and what lies round the keys: notices, motion, height and shape, the bar, floating, the hardware
keyboard, the code row. The app's other pages: [app.md](app.md).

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


## The size and the shape: height, 横屏, 键盘样式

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

### One-handed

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

### The navigation bar, the cutout, HarmonyOS's panel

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

## The candidate bar and the toolbar's look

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

The floating window of a hardware keyboard is as wide as its row, the keyboard button's `BUTTON_DP` beside it: the row
(`PagedCandidatesUi`) answers a measure within what the button leaves, or a row nearly as wide as the screen runs out at
both ends. Its characters under a reading take the view's text colour (a `ReplacementSpan` is not given a colour span's), so
`LabeledCandidateItemUi` sets that too.

One BarLook is worked out for a bar and handed to its holders (`HorizontalCandidateViewAdapter.bar`,
`PagingCandidateViewAdapter.bar`, `PagedCandidatesUi`). `CandidateViewHolder` draws a holder bound at another index again where its
look or label differs (the first's own look, its number). The candidate's size is still 候选字号's
(the bar's height and the grid's rows follow it): a theme's `size` there is warned of, not read.
`BarThemeTest` holds the views to the theme, and to the expected boxes and colours of `engine/bar_sample.rs` (the engine's sample bar, its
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

## Floating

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
every radius and margin by `scene/tests/look_theme.rs`; the nested-corner rule: the curve runs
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

## Hardware keyboard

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

## The code row

The composing row over the keys, its height by the keyboard ([keys.md](keys.md#the-keys-of-several-letters-14-18-nine)), is the embedded row (`ThemePrefs.codeRow` = `CodeRowStyle.Embedded`, 0.5.0's). With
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
