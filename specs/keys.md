# The keys and their keyboards

What a key does and shows, glide and writing on the keys, the drawing, the layouts, which keyboard a field and an input method
get. The app's other pages: [app.md](app.md); the engine under them: [rust-engine.md](rust-engine.md).

## Keys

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

### The commands and how one is added

`board/src/shortcut.rs`'s `KeyCommand` with its table `ALL` (stored key, group, name, the short mark a key draws; a group's name is `Group::name`) is the one list: pickers, checks of what is stored, the
typing guard (`edits`), the pet's list and 设置's search all read it, and any later door (a voice window's 打开, a keys page) is to.
A command is added there, then where each platform says and does it, each of which a test or the compiler asks for:

- its mirror in ime-core's `KeyCommand` (same order), its icon in `scene/src/icons.rs` and `Icons.kt`
  (`slot_defaults::icon` where its name differs), its key in `check/features.rs`'s newest list, so an older app says which version a layout needs;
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

### A key: presses, swipes, slots and marks

A key's `KeyDef` is made from its layout's node by `SceneKeyDef` (the scene draws it): its name, its
shortcut, its long press and behaviours (`Press`, `LongPress`, `Repeat`,
`Swipe`, `DoubleTap`), each a `KeyAction` (`HostKeyAction`, `SymAction`, `CommitAction`,
`LayoutSwitchAction`, `QuickPhraseAction`, `UnicodeAction`, `LangSwitchAction`,
`SpaceLongPressAction` …). `CommonKeyActionListener` performs them. A key's long press is one model for every keyboard (060-keys-unify). Every
editable key has a `KeyId` (`full/q`, `t9/5`, `g18/we`, `zy9/3`, `zyfull//`, `num/0`, `fn/comma`; `KeyId.of`, called once
by `LayoutReader` filling `KeyNode.shortcut`, is the only place a bare `comma` becomes `fn/comma`). The defaults live in
keyboard-scene `keys/` (commonMain, so the theme maker's page draws the same marks: `default_marks` when the env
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
may reorder them. The key under it is drawn as the list being edited makes it (`LongPress::lists`, through the shared marks), after `place`. On HarmonyOS a canvas measures every
text as nothing until its `onReady`, and a `SceneMeasurer` keeps the first sizes it is told: what was laid out before is laid out again there with a new one. A scroll list keeps its own order in a column (`ListEditing::Scroll`). The symbol picker's cells keep a built-in long press, outside the model.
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
滑动图标位置's four settings, one a way, with one list of places (`KeyMarkPosition`, `KeyMarks.At`: 右上 右下 左上 左下 顶部 底部 左侧 右侧 不显示 (左侧 and 右侧, the edges' middles); 顶部 added in 0.6.1: the top edge's middle for a symbol and a shortcut alike, the label not moved; on low keys a corner as 底部 is (底部 the first of 右上 右下 左上 左下 the other's is not, 顶部 of 右上 左上 右下 左下: `key_marks::low_order`), a 顶部 and a 底部 there each its own edge's right corner, a character key's and a function key's alike, `KeyMarks.onKeys`. Stored by name: a build before 0.6.1 reads 「Top」 as unknown, the default): up (`AppPrefs.keyboard.swipeUpPosition`, key `swipe_up_position`, top right; once the setting 上滑图标位置), down (`swipeDownPosition`, top left; once 下滑图标位置), left (`swipe_left_position`, 左侧) and right (`swipe_right_position`, 右侧), each way's slot drawn at its own (`SceneMarks.settings`, keyboard-scene's `content::char_slots`: a first as the corner symbol, a command an icon or its name (显示成文字, below), a text its first two graphemes and 「…」, `KeyMarkText` (a first too: one rule, `SceneMarks.symbol`, the whole typed and said; a 0.5 backup's long presses drew whole over the next keys till R24); a way off draws nothing).

A command set 显示成文字 (`SwipeSlot.Command.asText`) is drawn as its short name, `KeyShortcutLooks.mark` passed in as `KeyState.commandTexts` (`KeyShortcutLooks.markTexts`, one map a language, the last few kept: KeyState is compared on every resolve, and the keyboard and the settings may ask in two languages in turn), drawn as a text is (squeezed to a share of the cell; `drawn::mark_at` squeezes it a hair more where the snapped cell's squeeze comes out wider than the place settled on the loose one, else it met the symbol beside it), `MarkContent.Text.sign` its own icon where the name has no room or would be squeezed under 0.65 of itself (`Content.LEAST_NAME_SQUEEZE`; measured on a 393 dp phone: 「输入法」 0.68 docked, 0.59 floating, 「Paste」 0.80 docked, 0.63 one-handed; 紧凑 「输入法」 0.74 at 0.9 the size (its text scale), landscape 紧凑 0.96, the mark class shrunk on none of them, so the floor is on the width alone; a text the user set is squeezed any amount, as before), then left out; a command with no name in the language keeps its icon (English's strokes: a lone Latin letter in a corner reads as the key's own).
It is stored as a line of its own after the command's, `full/c.down.look<TAB>text`, which 0.6.3 skips (it reads only names ending in .up or .down) and so draws the command's icon.
The editor's box is greyed while no command is chosen, so nothing under it moves, and for a command with no name in the language; 070-swipe-text.

An alias for it, 显示为 under the box (`SwipeSlot.label`, `SwipeSlot.labelOf`: blank is none, clipped to a text slot's 200; its field always there, greyed unless ticked, its hint the short name), and for a text slot too under its field (its own field, so no alias crosses kinds; hint what the key draws now); drawn as a short name is (`MarkContent.Text.named`: whole, squeezed down to 65 %), then `KeyMarkText`'s two graphemes and 「…」 (one and 「…」 for two), then the command's icon or the text's sign (`SceneMarks.of`), not filling in variables; the bubble and the screen reader still say the command's name or the whole text; stored on a line apart again, `full/c.down.label<TAB>`escaped text, so a build knowing `.look` alone draws the short name, 0.6.3 the icon, and older builds a text's first two; 070-cmd-label.


A function key's two each at its own way's place too (`content::function_slots`, `key_marks::place_function`; two in one place, an unsettled import only, read as `KeyMarks.settled`: the up one yields). Till beta2 both were at the place of the way that is not the first's, the down one mirrored: a 下滑 右下 drew ⌫'s 恢复 top right and 清除 bottom right. 底部 is a shortcut's bottom edge middle, a symbol's under the letter; on landscape's and 紧凑's low keys (`KeyMarks.onKeys`) a way's 底部 is the first of 右上 右下 左上 左下 (`low_order`) the other way's place is not, whatever its mark (till beta2 the symbol's and the shortcut's went by different orders).

A mark with no room in its slot is not moved to another corner (S4e): it is drawn smaller, else left out (above).

滑动图标位置's page (`SwipeMarkPlacesFragment`, its `SwipePlacesView` a big key) holds the four places (`swipe_left_position` 左侧 and `swipe_right_position` 右侧 too) and never lets two ways on share one but 不显示 (Rust `key_marks::mark_places` through `RustKeySettings.markPlaces`: a place another way on holds greyed and named; a way off holds none); a left or right mark meeting another way's place (an import) is not drawn; two stored in one place (an import, a backup) are read apart by `KeyMarks.settled`, the up (上滑) way's mark yielding top for bottom on its side, 底部 to top right (`swipeSpots()` is what every key and preview reads), and stored so at the next start (`AppPrefs.dropRetired` → `settleMarkPositions`).

All four are in `KeyboardRebuilds.remakeKeyboardsPrefs`: the keyboards (the bar's number row too) are made anew as any changes (`KeyMarksUatTest.eitherChangedTheKeyboardIsMadeAnew`). (0.5.1's testers saw the symbols pushed bottom right, then the shortcuts there after 滑动 changed ways: placement followed the swipe; `KeyMarksUatTest` holds the first open to what any setting change leaves, `KeyMarksTest` every combination.)

### 双拼 schemes and the letters' case

我的双拼方案 (`ShuangpinSchemesFragment`, HarmonyOS `pages/Schemes.ets`, iOS `SchemesView`) draws what `board`'s `scheme_page`
says, through each platform's scheme door: rows, key maps, what a file says before it is taken, what an import would replace.
The words of errors and notes are Rust's (Android says in its own language only what an import would replace or repeats). One in use
is deleted after 小鹤 is chosen: the rows add a ready-made one again while the setting names it. `.youmosp` opens there from another app on every platform (`opened_file`), asked about before anything is kept.
A layout's `{sp-keys:qw}` and `{sp-hint:q}` read `Texts.other["sp-hint:q"]`, which each keyboard fills from
`scheme_page::key_hints` while 双拼 is typed; the scene engine composes the second line (`expand::sp_keys`).
A layout that does not read is told by its `min-app` first where that is newer (`later_build`): 0.8.0 calls
`{sp-keys}` a mistake. The web preview has no typing engine: its table (`SP_KEYS` of layout-maker.js) is held to it by a test of `board`.
中文键盘字母大小写 (`AppPrefs.keyboard.letterCase`, key `letter_case`, `LetterCaseChoice`: 总是小写 / 跟随 Shift / 总是大写, default 跟随 Shift) cases a Chinese input method's letter faces and press bubbles only; what is typed and Shift are untouched. The decision is keyboard-scene's pure `LetterCaseRule` (`forIme`: English always follows Shift, its case being what it types; `upper`: the setting, Shift's state, `shiftless` for 九键 and 14/18 键, which show capitals following Shift; `keepUppercase`, which the app always passes false). The keyboards pass it as `Texts.letterCase`; `Expand` reads it in `{case:x}`, `{nine-letters:N}` and `{group:qw}` (k14/k18's group faces); a key's screen reader text is the label as 跟随 Shift shows it, so it reads the same whichever is chosen. `TextKeyboard`/`GroupedKeyboard`/`T9Keyboard` case their bubbles by the same rule; `KeyCaps.board` (`SceneKeyCell.Board.letterCase`) and the 九键 letters page show it too. A table's letter with no root (`{root:x}` empty in `Texts.other`) falls back to `{case:x}`. In `remakeKeyboardsPrefs`. Held by `scene/tests/small_scenes.rs` and `expand.rs`, `LetterCaseScreenshotTest`.
五笔's 全部字根 leaves the letters' shortcuts unmarked (`TextKeyboard.charShortcutMarks`: its roots start in the top left corner), shown as 键名 at 紧凑 though (`TableKeyboard.atHeight`, HarmonyOS's and iOS's `Typist::table_board(compact)`, the setting kept); at 键盘高度 紧凑 (`is_compact`, `keyboard_sizes.rs`, read as the keys
are made by `keyboardCompact()`) the symbol never under the letter, the shortcuts drawn as anywhere, smaller, and the keys' text 0.9 (`KeyTextScale`, the smaller of it and floating's, times a resized floating keyboard's `resize`; 大千's symbols 0.9 again, its layout's `compact-text-scale`, cut off on a 360 dp phone otherwise). The service
makes the keys anew only when a height change crosses into or out of 紧凑 (`compactBuilt`; a keyboard style's change
only where it changes the style built, `KeyboardRebuilds.keyboardStyleListener`, `ViewRebuild.STYLE`); the theme page's preview does the same in `recalculateSize`.

### A key's glyph and marks: size and room

A key's glyph (label, icon) and its marks (shortcut icons and texts, a letter's symbol; a text of one grapheme cluster (`cluster_ends`: ❤️ with its VS16, a flag, a ZWJ emoji, a letter and its combining marks) is drawn in the symbol's look and class, left out with the symbols, its text's look the first step down, `Content.marks`, `SceneBuilder.roomless`) keep apart only where their ink meets (an app icon's ink is its paths' bounds, not its square: `Icons.INK`, each drawable's, held to it by the app's `SceneIconsTest.eachIconsInkIsItsDrawablesPaths`; one the theme draws its own of, its whole square, `Content.themed`; so the number pad's ⌫, 18 of its 24 units down, draws 清除 at 顶部 and 恢复 at 底部 over and under it at 矮), worked out by the scene engine as it builds a key's content (`key_mark_yield`, run from `Content`; 060-render-p2 S4e):

- one size for each class of glyph across a keyboard, no mark moved to another corner;
- a glyph that may move (an icon or a name, not a main character) stepping only straight away from the marks kept when all are on that side of it, never past them (`key_mark_yield::clear_of`: the number pad's ⌫ at 矮 was shoved 17 dp aside between 清除 at 顶部 and 恢复 at 底部);
- a text that does not fit as the app gives it (two characters and 「…」) drawn a step down on that key alone, at its class's size (one at an edge's middle stepped down too until it fits between the corner marks on its edge, `Content.MIDDLE_GAP_DP`, 1 dp, from each, the corner marks not moved for it: review 061-small S6), its key then asking nothing of the mark classes (`MarkContent.Text.ladder`: its first character and 「…」, then `Icons.SHORT_TEXT`, a two-line icon drawn as the shortcut icons are, its ink the two lines, not its square: a text is here; `SceneBuilder.roomless`, `Member.shortened`; 0.6.0-beta2: the owner's 「现在怎么样了」 on j);
- a mark that cannot fit at its least size left out (one let go for a set way's mark that the glyph then leaves out comes back where it meets nothing kept, `key_mark_yield::let_back`, else neither was drawn: a's 全选 drawn as text over its @ on the floating keyboard; on the board and again after a theme moves the glyph, `key_mark_yield::again`; also one the glyph left out first where it met both, the user's going last; a built-in mark let go for another built-in one stays out, so a keyboard with none of the user's is drawn as it was: `built_in_marks_are_drawn_as_before` holds every board, form and pair of places to hashes recorded before 070-swipe-text, re-recorded with the snapshots; a mark wider than its key's face counts as not fitting: a long first the user set, a 0.5 backup's 「5%葡萄糖注射液100ml」, drawn over the next keys till R24; `key_mark_yield::corners_in`, `a_long_first_stays_on_its_key`; a built-in one before one the user set, `MarkSettings.user` / `key_mark_yield::mark.user`; then the most expendable first: a function key's down shortcut, a shortcut; a symbol last);
- a mark is kept from the glyph by the gap less half a px (`FIT_SLACK`, L62/L65/L72: as L77's half px, too little to see), everywhere, so none jumps where it stops fitting.

`KeyMarksEverywhereUatTest` measures every key of every keyboard (standard, 紧凑, floating, one-handed, landscape; every pair of places the settings allow) for nothing drawn over anything else and prints what was left out; the sweep leaves out no corner symbol (it prints "left out (0)", asserted; with every command's way drawn as its name, a symbol may give way to a name, a set way's mark: at most 206 upright, as measured, none turned, and no name squeezed under 0.65; 060-pending-decisions S4e recorded 22 corner symbols with 紧凑, one-handed and the symbol at 左下, 右下 or 底部 before `FIT_SLACK` and later changes); at nominal height 大千 with 下滑 at 底部 leaves out some preset shortcut icons (`KeyMarksScreenshotTest` zhuyin_full_TopRight_Bottom).

The icon 8 dp at 紧凑. `KeyCaps`' caps are scenes and yield as every scene key does (below, S6). 注音 keyboards name their keys `zyfull/<QWERTY letter>` and
`zy9/1`…`zy9/11`, the groups by their place (`KeyShortcuts.charKey`; the tones and 注音九键's slot none, as 九键's 1). What each punctuation key types (。 or . by the punctuation mode) is the host's (`HostCore.startPunctuationKeys`), kept from the last run in `filesDir/punctuation-start-keys` (`PunctuationStartKeys`, written by the host as it changes, read on a thread of its own at the service's `onCreate`) so the keys show it before the host is up (060-render-p2 S7a); `PunctuationComponent.known` says whether it is known. 按键字符和快捷键's and 按键字母's keys are drawn with what a Chinese input method's type, whichever method is first (`HostCore.chinesePunctuationKeys`, `KeyCapsPageFragment.chinesePunctuation`; the kept start keys till the host is up, then drawn again), with English's own where English alone shows the board; HarmonyOS and iPhone, whose settings run no host, take them from the same table and `conf/punctuation.conf` (`youmo_typist::host::punctuation_marks`), their previews as built in. None kept (a first install, the host not up yet): `KeyboardWindow` holds a punctuation key's tap back (not typed, its bubble not shown) and buzzes once. A long press's keys (`PopupKeyboardUi`, `PopupMenuUi`) are one small size whatever the
key (the scene crate's `Popups`: `KEY_MIN_WIDTH_DP`, `KEY_HEIGHT_DP`, `LIFT_DP`; as wide as the key pressed, 九键's 7 filled the screen; over a key across rows' top row, `KeyNode.head`, not its whole height: `KeyHandle.previewBounds`),
floating above it, the bubble gone; the finger picks by how far it moved since they opened, not
where it is (`PopupFocus` in ime-core: 0.6 of a key a step, held past a row's ends, an empty slot's
nearest key, a little hysteresis, only down off the key cancelling). Every layout's keys are laid as the full keyboard's (060-edge-popup, 用户 2026-11-10): the key's own (`PopupKeyboardUi`'s `inRow`, the 14/18 键 corner or 九键 digit; the first otherwise) on the column nearest under the finger, the rest as listed (`popup_focus::own_first`) right, left, right … round it (the board crate's `popup_layout.rs`), so by the screen's edge the key's own is at that end and the finger only slides inward; each new key a buzz under 按键振动
(`InputFeedbacks.hapticFeedback`). 微软 双拼 gets a `;` key right of L (the board crate's `semicolon_key`, `letter_keys.rs`, which `TextKeyboard.showSemicolonKey` asks through
`RustKeyRules.semicolonKey`); the split halves have none for them, the row's other keys widen to fill,
and `;` comes from l's long press, there 按键's press of it, so the scheme reads ing (`KeyboardVariant.split_semicolon`, which each
platform sets for a board in halves; not `semicolon`, set for whole boards too, where a key pressing `;` hides the `;` key).
The 18 keys' L is `L;` under such a scheme alone, on a user's layout of groups of its own too: its group holds `;` whatever the scheme
(`letters="l;"`), so the scheme decides the label, not the group. A list of the user's
types the character, a list's items being what they made them.
Over a long press's list a strip half a key high has a pencil that opens the key's editor in the app, as 编辑这一列… does for
a column (what is being typed stays as it is there). It is the engine's: `popup_layout.rs` puts it on (`PopupKeysLayout::pencil`: `[EDIT]`
alone in the top one of `Placed.rows`, the list where it was without it, none where the strip has no room), `popup_focus.rs` picks
it with the finger one and a half rows' way over the top row (`PENCIL`; a step, the way between two rows, is 0.6 of a key's height; by the finger's
way and not the strip as drawn, which was too far to reach), wherever across, and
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

### 快速输入 on iPhone

An iPhone's keyboard may not open its app, so nothing there has an editor (`ios/Keyboard/Panels/PhraseActs.swift`): ＋添加
saves the selection, else the pasteboard's text (read by `ClipTake` as 粘贴 reads it, since the newest clip may be older than
the last copy), and 存为快速输入 the clip, by `Phrases::save_text`; 删除 is `Phrases::remove`. Each is one change under the
files' lock (youmo-kept's `Kept::locked`) to what they hold then, the app's page doing the same, and has its 撤销; the open
list is told anew by `Keyboard::phrases_changed`. One saved so has no keyword and must have a note: `mine.mb` keeps no
entry with neither. Without 完全访问 nothing is written and that is said. Tests: `kept/src/phrases.rs`,
`QuickInputHarnessTests`, `PanelsHarnessTests`, `FullAccessHarnessTests`.

## Glide, strokes and writing on the keys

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

## How the keys are drawn: the scene

What draws is the Rust scene engine (`lib/engine-rs/scene`): the keys, the key cells and the swipe-fates page by `RustScenes.build`,
the popups by `RustPopups`, a layout's thumbnail by `SceneFiles.layoutCells`. Here, in keyboard.md and in themes.md `SceneBuilder`, `Content`,
`Popups`, `Faces`, `LayoutReader`, `LayoutCheck`, `PackLayouts` and `BlankKeys` name the Rust files of those names
(`engine/scene_builder.rs`, `engine/content.rs`, `layout/check/` …).

The 060 redraw (`input/keyboard/canvas/`; the only drawing since 060-render-p2 S8a, which deleted the
key views and the 开发者 → 新绘制键盘 switch, its stored key retired): `TextKeyboard` (qwerty.xml) and, since 060-render-p2 S4a, `GroupedKeyboard` (the 14
and 18 keys: k14.xml, k18.xml, their bottom row grouped-bottom.xml), since S4b `NumberKeyboard` (number.xml,
its three pads by `when="pad=…"`) and, since S4c, `ZhuyinKeyboard`'s 大千
(zhuyin.xml) and, since S4d, its 注音九键 (zhuyin-nine.xml) draw their keys with a `KeyboardCanvasView`,
no view a key — the next paragraph but one says how a keyboard moves. The canvas draws the scene the Rust engine makes (`RustScenes`) of its layout in the look made a theme 4.0 by
its `look/theme.rs` (a 3.0 single key's name the selector of that key, written with what selectors read escaped: `zhuyin/,` its comma
key, `number/.` the decimal point (a 3.0 theme's `number/*` still reads and, the signs being the column's items since 0.6.3, styles no key); a board's key of a role, `qwerty/shift`, has on its own styles what it does not set of the role's `*/shift`, as 3.0's `KeyStyleResolver` drew it, and a key of a face of its own and no pressed one its kind's pressed face by its name; the look's files named as theme 4 takes a file's name (`a (1).png` is `a__1_.png`, at most 128 characters, numbered where two meet), the theme's name cut to 64; `ScenePainter`: one `RenderNode` a key a face, both kept in the tree and a press only their alpha, since a node left out of a frame loses its recording; a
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
on youmo29 (API 29 emulator, its reader then in Kotlin, a dex run with `app_process`) 15 worst-case icons (64 KB of arcs, 20 000
numbers, 11 400 cubics each) read and made Paths in 786 ms the first time, 220 ms warm, against a frame's 16 ms.
Outside the scene (061-toolbar-icons) the same icons are drawn by `BarIcons` (ime-core `input/bar/`), the one table of
the bar's, the candidate bar's, the clipboard strip's, the floating strip's, the status panel's and the editing panel's
icons: each a `BarIcons.Icon(name, fallback)`, a name among `icons.rs`'s lists (`Icons.TOOLBAR`, `Icons.PANEL` for those of their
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

### Touches on the scene's keys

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

### Which layout is drawn, a pack's too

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
`LayoutCheck.kept`, and a `letters` board's a–z by id, `check::letters_lacking`; the custom layouts' whole check
`LayoutCheck.check`, the maker's page through the JS `checkLayout`, only warns of what a board lacks (`lacks`, told once
each by `LayoutLacks`, a number board's digits by what they type; such a file is `min-app` 0.6.3); its `Report.commits`, what the import's confirmation lists, are only the `commit:` texts the base does not
type: a key of a base key's id typing a text that key types is left out, another text or a key of its own listed; `layout::writer` writes a layout back as canonical text, `writeLayout` on the page); a
fragment it includes that the pack has not is the app's, a fragment of the pack's is read only by the pack's own
keyboards. Block by block: a bad `zhuyin-nine.xml` falls back alone (`ThemePackLayoutsTest`).

Every layout and theme the app has is read by Rust (engine-binding's `SceneFiles`, specs/rust-engine.md).
`LayoutSource.drawn(id)` is the one question of a layout to draw, `SceneFiles.layoutDrawn` with where it is from (`From.APP`,
`PACK` with the pack's fragments, `OWN`); its answer has all the app draws and types by (key data, fragments, base, fallback,
form, key nodes, the groups' and tables' keys) and the text given back to `RustScenes`. `SceneLayouts` keeps it, so the
second draw asks nothing; `SceneLayout.rowUnits` keeps the last env's rows, by what a `when=` can ask alone (`Env.placing`).
Where the library did not load (`SceneFiles.loaded`) the user's files are neither read, written nor deleted and not said to be
unreadable: their cards have their id, 信息 says `engine_unavailable_here` and a long press still offers 删除; an import says that too
(`CustomLayouts.Opened.NoEngine`), and what is done once a phone (`ThemeSeparators`, `ThemeLayoutsToList`) returns before it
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
renamed `<id>/<key id>`, a group key of one of the app's names writing letters other than that key's (`AppKeys`, as
LayoutCheck's held finds it) `<id>/<its letters>` (0.6.0's 17 keys' HJK on `g18/h`: a key of its own, its long press
its letters' as 0.6.0 drew it, since a user's layout's key of the app's name is the app's key), and the user's
`key_lists`/`key_swipes` under the old copied under the new (`RustKeySettings.renamedLists`); not made where its own `<meta min-app>` is newer than the app; a number board's pads as above (in `pack_layouts::convert`:
without `pads=` written for the reader's `PADS` but those it lacks a key of, none of them: `full`; with `pads=` as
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
as it was and the marker written all the same (`ThemeSeparatorMigrationTest`, `scene/tests/pack_separator.rs`). One taken is read as the app
takes a theme's (主题只管外观, 061-custom-layout §19; `SceneFiles.From.PACK`, scene `key_data`'s `Mode::Pack`): what its keys do held or swiped (`<popup>`, `<menu>`, `alt=`, `long-press`/`swipe-up`/`swipe-down`/
`double-tap`, on keys, variants and defaults, and the keyboard's `popups=`) is the app's key's of the same name
(`key_data::built_in_boards`, made of the built-in layouts, held in `parity/keys/built-in-boards.tsv`; a key of no name the app's of its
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
the comma key else; its groups write no `letters=` but `<popup from="group"/>`, their symbols the long press, made by the key's name `zy9/N` (`key_defaults::zhuyin_group`, through the resolver);
which command a layout's word is and what `code:` types on HarmonyOS and iOS: youmo-board's `layout_tap::of`; the items of Return's `<menu>` there, `layout_tap::menu`; a `shortcut:` there is the command a swipe runs, and the 布局 page names as not done only what the platform's `DONE` lacks, `shortcut::runs`: a command learned goes in `DONE`); anything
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

### The number keyboard and the scroll columns

The number keyboard (S4b) is one layout, `number.xml`, for its one pad: `NumberKeyboard` gives `Input.pad` `full`.
Every number field has it (`NumberPad.of`), a phone's and a date's too since 0.7.1 (071-plan M4; 0.7.0 had a pad each
with its own column and gaps): what a field declares (decimal, signed, a PIN, a phone) is often not what it takes, the
one column holds the phone's and the date's signs, and a field drops what it refuses. A user's board naming the older
pads (0.6.2's `digits`, `signed`, `decimal`, `signed-decimal`, 0.7.0's `phone`, `datetime`) in `pads=` is read as for
`full` (the reader's `MERGED_PADS`, with a reader warning); a key `when="pad=…"` of them never holds (a reader warning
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
and is drawn nothing all the same, a theme pack's number.xml too (`scene/tests/number_pads.rs`). The space is still `button_mini_space` to TalkBack (`KeyNames.BOARD_RESOURCES`, read by board).
Since 0.6.1 (user 2026-11-14 Q1-A, Q3-1) the pads are on the nine keys' frame,
columns 16 / 22 / 22 / 22 / 18, and the bottom row's first two places are the letter boards': `符` first (the
nine keys' key: `kind="function"`, its look and words), then the way back where the letters have 123 (`返回`,
`label="{back}"`, `Texts.back` = `picker_back`, as the panels'); since 0.6.3 `符 16 | 返回 22 | 0 22 | . 22 | ⏎ 18`,
返回 under 1, 0 under 8, `.` under 9; the lock is 返回 held, `long-press="panel-lock"` (`StickyNumbers`,
below): such a key takes the lock's states (`scene_builder::states_of`), so locked it is `:locked`, draws a small lock in its
top right corner, or its top left where another mark (a swipe's icon) has the top right; with both top corners
taken it goes top left and that mark is not drawn (`content::lock_mark`, part `badge`, the look's `key:locked badge` in the accent) and is said 已锁定 with its
long click worded 锁定 / 解锁 (`SceneA11y`). A user's pad with its own `role="lock"` key works as before. Going 123 from the nine keys moves none of 1–9, ⌫, Return, 符; 返回 sits on 123
(`number_pads.rs`: `every_pad_sits_on_the_nine_keys_frame`). The symbol panel's row is the other way round (Q4-a):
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
(`Typing.sameField`, as the number keyboard's keeping): boxes of a page alike in app, kind, Return and placeholder are one. It may
tell another field's attributes before that field's start (`toldAnother`), which alone would find them its own. On iPhone it is the
same document and kind (`StickyPad::same_field`). A list made anew starts where `ColumnPlaces` has it at rest (HarmonyOS), and
`columnsLeft` keeps the places past the controller, each showing being another (iPhone; not a pad's beside the keys).
Tests: `ColumnGap.test.ets`, `TypingHarness/theFieldStartedAgainIsToldFromAnother`,
`ColumnListsHarnessTests.testTheColumnStaysInTheSameFieldShownAgain`.

Any key in the `:disabled` state is faded the same way by the engine (`SceneBuilder.node`: every op of the face,
words and marks at `Popups.DISABLED_ALPHA`), and `SceneTouch.Pointer` takes no press on it (no tap, no long press,
no repeat; TalkBack's double tap does nothing either): 展开候选's page key that cannot turn is the one so far.

### The small boards and cells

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

### What the scene is given and when it is made

What the scene is given, so it draws what the views would: qwerty.xml is
`lib/keyboard-scene/src/commonMain/layouts/qwerty.xml`, the one file the app copies and the engine's
tests read. A named key's corner is its long press's first as the resolver has it (060-keys-unify §3.4,
`KeyResolver`: the user's `key_lists` over `KeyDefaults`, shown as the punctuation maps it, the letter
itself under a table's labels), drawn as the mark of the way its slot is the first's (`MarkSettings.shortcuts`,
`BaseKeyboard.keyMarks`) and said from `Texts.alts` (`BaseKeyboard.keyReadings`, only where a way draws it);
the layouts write no `alt=` of their own (`built_in_layout_lint.rs`); a table's roots or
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

## Which keyboard a field gets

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
candidate), then in rows of their own above, no line between, its symbols (`key_defaults::nine_symbols`; the user's whole list in `key_lists` under `t9/N`, edited on 按键字符和快捷键's
九键 tab, shared by pinyin, 双拼 and English): by default 2–9's are the full keyboard's corner characters of their
letters, 1's the rest of 搜狗's column. `KeyDef.Popup.Keyboard.Explicit.symbolsFrom` sets them apart: shown
as Chinese punctuation maps them and typed as keys to the engine (`Commit.AsKey`), as the full keyboard's long
press is (the first candidate, then the mark: quotes in turn, brackets paired; `'` while typing is the syllable
separator, as there); 1's too (owner decision: the nine keys' 1 and left column follow the punctuation mode, what
shows is what is typed). 1's popup keeps its columns on every screen, so that it reads left to right the same everywhere: named by its key
(`nine_one::is`, `KeyPopup::Items::centred`, a flag through the three doors), its keys share the room that leaves the column over the key the
middle one (`PopupKeysLayout::centred`, `room`) and are sized by what they show; where a second row has no room (the iPhone's keyboard) it goes on
at the right end of the first. Any other key's keys share the screen. The editor asks the same (`MenuEditor::room`, `shown`).
With nothing typed 1 shows and types the first of that popup, left to right, the lower row first (`MarkSettings.nineOne`, `keys/nine_one.rs`'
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

## Which keyboard an input method gets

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

### Layouts of the user's as keyboards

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
`drawn = false`. `usable` is §5.1's table (a table only where a tap types every key of that table's codes: `table_keys`, below); `effective(…, custom)` draws a layout not usable, not read or refused as its base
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
board's `split="halves"` row with other than 9 or 10 keys to halve in a scene, scaled when split, `scaled_rows`) and the held ones (`gestures`, `held-letters`, `held-popups`, below); the layout page shows the same findings, LayoutCheck run in JS (its 分组字母 box naming a key whose letters leave the app key's `<layout id>/<letters>`, `layout-edit.js`'s `setLetters`, as `merge` and `PackLayouts` do); as it is read only `LayoutCheck.loaded`. 外观 →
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

## What a layout says of a key, and what it may hold

A layout file says where keys are, how they look and what a tap types (`send=`); what a key does held, swiped or tapped
twice is the app's settings alone, on every platform, so that one page says what a key does and a layout shared with others
brings none of its maker's habits. `key_data::of` reads a file's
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

A table may be typed on a `letters` layout with a tap for every key its codes use: `table_keys::TABLES`:
五笔 and 五笔拼音 a–y, 自然码 and 仓颉 a–z, 二笔 `;`, `,` and `.` as well. Not asked for: `*`, a wildcard no code has, and 二笔's `/` and `'`, which no board of the app's has a key of. The first's
are in all the others', so one line, `table-none`, says a layout is no table's, else `table-some` names each table it is not
for. `im_keyboards::table_lacks` is what 用在… greys and says; a table chosen on a layout lacking its key draws what the layout
stands on (`effective`).

**A keyboard for each table** (N44, 0.8.1; Android, HarmonyOS, iPhone). Every table has the full, 18, 14 and nine keys (`im_keyboards::choices`) and the user's
layouts of `letters`, `grouped` and `nine` with all its keys: a group's letters count (the app's 18 keys' `;` beside l not, `NineKeyLetters::for_table`), a nine-key digit is
its phone letters. One rule for every keyboard, in no way marked as worse on one; the full one stays the default. `Report.tables` has each table and the keys it lacks, and `ims` says
`table` where one at least is typed on it. `layout-check/tables.tsv` holds the Rust check and the web page (`LM.tablesWords`) to the same answers: a change of `table_keys` is one of `table_keys.rs` and of that file.
*Stored*: `wubi_keyboard`, `cangjie_…`, `ziranma_…`, `erbi_…`, `wubipinyin_…` (`Full`, `Keys18`, `Keys14`, `NineKeys`, `Custom`) and each with `_layout` after it, free text, so a later
version's value is carried (Android: `TableKeyboard` in `AppPrefs`; HarmonyOS: `common/Layouts.ets`; Rust: `layout_page::TABLE_KEYS`). "" or none stored: the table never chose, and is on `table_keyboard_layout`, the one all of them shared to 0.8.0, which is never rewritten, so that
0.8.0 finds what it had; nothing is moved over at an upgrade. A value not known, or `Custom` of no valid id, is the full keyboard (`layout_page::chosen`). `keyboard_layouts_offered` keeps its
`table` line and has a line for a table whose list differs (`cangjie id…`, of no id for none), which 0.8.0 keeps as it is. A backup that says anything of the tables' keyboards
says it of each (`settle_tables`): one of 0.8.0 puts them all on its `table_keyboard_layout` again. 五笔 86 and 98 are one choice.
*Drawn*: `shown` answers `Layout::Table18`, `Table14` or `TableNine` (a layout's own groups: `Table14` and the layout) with the app's `k18`, `k14` and `nine`. In a table (`when="table"`) these draw 拼 in 分词's place (the bottom row on the
nine keys), and `;`, `*` right of L or `;`, `,`, `.` in the nine keys' bottom row where the table reads them (`table-extra=`); for anyone else the scenes are as they were. While a code is typed the nine keys' 1 reads 万能 (`one_guesses`), or 1 under 自然码, which has no wildcard; while 拼 looks up by pinyin 分词, as pinyin's: the scene's `table` is the table's name (`wubi`, `ziranma`…). Roots or names on: under each `{group:}` and
`{nine-letters:}` label the engine draws the name of each letter (`expand.rs`), on a user's layout too, never the roots, too many for a key.
*Typed*: `LetterBoard` (Android's `GroupedKeyboard` and `T9Keyboard` through `RustLetterBoard`) sends the core's codes for the board (engine.md, "On keys of several letters"): a tap with its place, a
held key's lower-case letter and a mark the table reads as itself, 拼, and on the nine keys 1 while a code is typed. A mark is sent so only where the table reads it (`TableKeyboard.keys`, asked of that board's session: `EngineState.tableBoard`):
as itself it would else be committed as ASCII.
Tests: board's `tests/table_keyboards.rs`, `letter_board.rs` (its golden rows `table`, which Android's `LetterBoardParityTest` holds its keyboards to), `layout_check.rs`, backup's `a_backup_says_of_every_table_what_it_is_typed_on`;
the harnesses' `aCodeTableTypesOnKeysOfSeveralLetters` and `testTableOnKeysOfSeveralLetters` (TBL-462, TBL-463).

Limits (`layout/check/`, `LayoutCheck.kt`, the reader's in `reader.rs`; the web page takes them from the wasm):
300 keys, 300 texts typed, 128 KB (`PackLayouts.MAX_BYTES`), 10 scroll columns of at most 20 items shown. A row wider than its board
is narrowed to it, indents and keys alike (`place.rs` `squeeze`), and told (`row-wide`). A file using what 0.8.0 refuses gets
`min-app` 0.8.1 (`FEATURES`: `limits-081`, `row-wide`), so 0.8.0 answers with 需要幽默输入法 0.8.1 或更新 (past 64 KB too, by the text's size in `check`; 0.8.0 looks at the size first and says it is too big, unless a theme around it says the version); changing a limit
means both `check` files, the reader, the feature, docs/layout-format.md and `web/theme-maker/skill/SKILL.md`.
On an arm64 emulator (benchmark build, medians, layouts of `uat/fixtures/layouts/many.py`, whose texts all shrink to fit; the
Mac busy) at 100, 200 and 300 keys: the import's check 332, 737, 740 ms; first drawn 75, 88, 96 ms, or 501, 718, 867 ms where no
text was measured yet; a scene made again 8, 9, 17 ms (4 at 40 keys); a key's press drawn after 50, 74, 49 ms.
`wire.rs`'s `Sizes` keeps a measurer's text sizes up to twice what one scene needed, not only `KEPT_SIZES`: 300 keys of
different texts that shrink to fit ask for some 12,000, and with a fixed cap every build measured them again (815 ms, not 17).
Tests: `layout_check.rs`, `key_data_of.rs`, `file_gestures.rs` and the first two's Kotlin twins, `AppPrefsTest`, `PrefsMigrationTest`, iPhone `SettingsMigrationTests`, uat KB-495, ST-600 to ST-602.

## The keys of several letters: 14, 18, nine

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
