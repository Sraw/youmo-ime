# Voice

The voice pack's side of the app, both packs' talks and what was measured. The app's other pages: [app.md](app.md).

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
  HarmonyOS (`VoiceStopped.ets`): a tapped talk's minute with nothing new heard is counted by the keyboard (`VoiceQuiet`), as on Android, not by
  the talk's thread, which may hang while it listens. After any stop: the microphone 1 s after it, at once on an interruption or the field left; then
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
  before; the field left or the keyboard put away drops those waiting (`left`; on Android those too that wait for the text's way through the engine's thread once the talk is over), types what was heard, and drops it where a lift would cancel. A touch the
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
