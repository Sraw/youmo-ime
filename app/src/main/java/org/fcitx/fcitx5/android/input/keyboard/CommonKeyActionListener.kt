/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2024 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.keyboard

import android.os.SystemClock
import android.view.inputmethod.EditorInfo
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.KeyState
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.core.plus
import org.fcitx.fcitx5.android.daemon.launchOnReady
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustBackspaceSwipe
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.rs.RustDoubleSpace
import org.fcitx.fcitx5.android.engine.rs.RustKeyRules
import org.fcitx.fcitx5.android.engine.rs.RustSwipeSelection
import org.fcitx.fcitx5.android.engine.rs.RustWordBefore
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.input.BoardLog
import org.fcitx.fcitx5.android.input.MainWake
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.broadcast.PreeditEmptyStateComponent
import org.fcitx.fcitx5.android.input.broadcast.PunctuationComponent
import org.fcitx.fcitx5.android.input.dependency.TypedComponent
import org.fcitx.fcitx5.android.input.dependency.context
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.inputView
import org.fcitx.fcitx5.android.input.editing.toEditorTraits
import org.fcitx.fcitx5.android.input.popup.PopupComponent
import org.fcitx.fcitx5.android.input.dialog.AddMoreInputMethodsPrompt
import org.fcitx.fcitx5.android.input.dialog.InputMethodPickerDialog
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.BackspaceDownAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.BeginSelectionSwipeAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.BeginSwipeSelectAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.CommitAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.DeleteSelectionAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.HostKeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.GlideAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.LangSwitchAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.MoveSelectionAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.NewlineAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.PickerSwitchAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.QuickPhraseAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.ShortcutAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.ShowInputMethodPickerAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.SpaceLongPressAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.EndSwipeSelectAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.SwipeSelectAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.SymAction
import org.fcitx.fcitx5.android.input.keyboard.KeyAction.UnicodeAction
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.status.StatusAreaWindow
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.pack.PackKind
import org.mechdancer.dependency.Dependent
import org.mechdancer.dependency.manager.ManagedHandler
import org.mechdancer.dependency.manager.managedHandler
import org.mechdancer.dependency.manager.must

// past it a key has no answer: nothing it changed
private const val SINGLES_ANSWER_MS = 1000L

class CommonKeyActionListener :
    TypedComponent<CommonKeyActionListener>(), Dependent, ManagedHandler by managedHandler(), InputBroadcastReceiver {

    private val context by manager.context()
    private val fcitx by manager.fcitx()
    private val service by manager.inputMethodService()
    private val preeditState: PreeditEmptyStateComponent by manager.must()
    private val punctuation: PunctuationComponent by manager.must()
    private val windowManager: InputWindowManager by manager.must()
    private val inputView by manager.inputView()
    private val popup: PopupComponent by manager.must()
    private val bar: KawaiiBarComponent by manager.must()

    private val shortcutRunner by lazy {
        KeyShortcutRunner(
            service, windowManager, bar::press,
            chooseKeyboard = { keyboardWindow.lettersForSwitch(); bar.chooseKeyboard() },
            switchInputMethod = { listener.onKeyAction(LangSwitchAction, KeyActionListener.Source.Keyboard) },
            chooseInputMethod = { listener.onKeyAction(ShowInputMethodPickerAction, KeyActionListener.Source.Keyboard) },
            voice = { voiceTap() },
            symbols = { keyboardWindow.switchLayout(PickerWindow.Key.Symbol.name) },
            numberPad = { showKeyboard(NumberKeyboard.Name) },
            candidateReading = bar::toggleCandidateReading,
            toolbar = bar::toggleToolbar,
            panel = ::togglePanel,
        ) { !preeditState.isEmpty }
    }

    private val keyboardWindow get() = windowManager.getEssentialWindow(KeyboardWindow) as KeyboardWindow

    // ⋯'s tap, whether ⋯ is there or not; run over the panel, back to the keys
    private fun togglePanel() {
        if (windowManager.currentWindow is StatusAreaWindow) windowManager.attachWindow(KeyboardWindow)
        else windowManager.attachWindow(StatusAreaWindow())
    }

    // as a panel's 123 and its letters key do
    private fun showKeyboard(name: String) {
        val window = keyboardWindow
        window.switchLayout(name)
        // its switch waits a turn of the main thread
        ContextCompat.getMainExecutor(context).execute {
            if (!windowManager.isAttached(window)) windowManager.attachWindow(KeyboardWindow)
        }
    }

    // what is typed goes in and its key begins the look-up in one job: a key pressed straight after comes after it
    private fun chaizi() {
        val password = service.inPasswordField
        val address = service.inAddressField
        service.postFcitxJob {
            // read here: a switch pressed just before may still be under way
            val im = inputMethodEntryCached.uniqueName
            val board = KeyShortcutRunner.keyboardOf(im)
            val on = imOptions(InputMethodCatalog.PINYIN)?.get(EngineSettings.CHAIZI) != EngineOptions.FALSE
            val key = if (password) null else RustBarRules.chaiziKey(im, board, on)
            if (key != null) {
                with(service) { commitAndReset(address) }
                // full pinyin's u and 双拼's U are the letters, a grouped keyboard's a code
                if (key < Char.MAX_VALUE.code) sendKey(key.toChar().toString(), KeyStates.Virtual.states) else sendKey(KeySym(UNICODE + key), KeyStates.Virtual)
            }
            ContextCompat.getMainExecutor(context).execute {
                if (key == null) service.say(R.string.chaizi_not_here) else showKeyboard(TextKeyboard.Name)
            }
        }
        tellTyped()
    }

    private var lastPickerType by AppPrefs.getInstance().internal.lastPickerType

    private val kbdPrefs = AppPrefs.getInstance().keyboard

    private val spaceKeyLongPressBehavior by kbdPrefs.spaceKeyLongPressBehavior

    private val backspaceSwipe = RustBackspaceSwipe()

    private val swipeSelection = RustSwipeSelection()

    // each on its own keyboard, the nine keys' English one of English's
    private suspend fun HostApi.nextInputMethod() {
        val to = service.quickSwitch.press(inputMethodEntryCached.uniqueName, service.switchable(enabledIme()).map { it.uniqueName }) ?: return
        switchIme(to)
    }

    // with one input method there is no next: the prompt to add one rather than nothing
    private suspend fun HostApi.nextInputMethodOrPrompt() {
        if (service.switchable(enabledIme()).size < 2) {
            service.lifecycleScope.launch { service.showDialog(AddMoreInputMethodsPrompt.build(context)) }
        } else {
            nextInputMethod()
        }
    }

    // as 🌐: what is typed left to the host's switch
    private fun switchTo(im: String) {
        service.postFcitxJob {
            if (service.switchable(enabledIme()).none { it.uniqueName == im }) {
                ContextCompat.getMainExecutor(context).execute {
                    service.say(context.getString(R.string.input_method_not_added, InputMethodNames.of(context, im, im)))
                }
            } else if (inputMethodEntryCached.uniqueName != im) {
                switchIme(im)
            }
        }
        keyboardWindow.lettersForSwitch()
    }

    // English's letters are the field's word, but what 快速输入 looks up
    private val HostApi.wordInField
        get() = inputMethodEntryCached.uniqueName == InputMethodCatalog.ENGLISH && inputPanelCached.run { auxUp.isEmpty() && auxDown.isEmpty() }

    // what is typed goes as at ⌫'s swipe, the field untouched; English's word is the field's, for 恢复 to put back. The keys
    // after it wait for the word to be gone
    private fun deleteWord(source: KeyActionListener.Source) {
        val field = service.startedField
        val address = service.inAddressField
        service.postFcitxJob {
            if (composingCached) {
                if (!wordInField) {
                    reset(drop = true)
                    return@postFcitxJob
                }
                with(service) { commitAndReset(address) }
            }
            val before = withContext(Dispatchers.Main) { service.textForWord() }
            val words = before?.let(RustWordBefore::asks)?.let { wordBoundaries(listOf(it)) }.orEmpty()
            withContext(Dispatchers.Main) {
                when {
                    service.startedField !== field -> {}
                    before != null -> service.deleteBefore(RustWordBefore.units(before, words))
                    else -> listener.onKeyAction(SymAction(KeySym(FcitxKeyMapping.FcitxKey_BackSpace), KeyStates.Virtual), source)
                }
            }
        }
    }

    /** Whether the field is an address's is read now, at key press, not on fcitx's thread. */
    private fun afterPendingInput(then: suspend HostApi.() -> Unit) {
        val address = service.inAddressField
        service.postFcitxJob {
            with(service) { commitAndReset(address) }
            then()
        }
    }

    // [asIs] is asked on fcitx's side too: whether the field is an address's is read before, as the key is pressed
    private fun typeOrSend(asIs: (im: () -> String, composing: () -> Boolean, tableKeys: () -> Set<Char>) -> String?, sent: suspend HostApi.() -> Unit) =
        typeAsIsOrSend(asIs, { service.postFcitxJob(it) }, { service.commitOverEngine(it, typed = true) }, sent)

    /** What is said goes in as the emoji's does (a pinyin being typed committed first, not overwritten). */
    fun openVoiceBoard() = inputView.voiceBoard.open()

    fun voiceTap() = VoiceFeature.tap(inputView) { listener.onKeyAction(CommitAction(it, voice = true), KeyActionListener.Source.Keyboard) }

    private fun select(range: CursorRange) {
        lineReversed = false
        service.select(range.start, range.end)
    }

    // a line left the free end on the left: the selection runs from the anchor to it, not in order
    private var lineReversed = false

    // the same field restarted (restartInput after a commit) is the same: only its EditorInfo is new
    private var swipeSelectField: EditorInfo? = null

    private fun inSwipeSelectField() = service.sameField(swipeSelectField, service.startedField)

    // backspace's swipe selects as 滑选 does: one under way, its field (restarted, another), its touch, whether that
    // began, whether lifted to delete
    private var backHeld = false
    private var backField: EditorInfo? = null
    private var backTouch = 0
    private var backBegun = false
    private var backDeletes = false

    // a selection past the field's known end that the editor never took is no longer predicted
    private fun endSwipeSelect(lifted: Boolean = false) {
        val reported = service.reportedSelection
        val settled = service.selectionSettled
        val untaken = if (lifted) swipeSelection.end(reported, settled) else swipeSelection.cancel(reported, settled)
        if (swipeSelection.awaitingLines) linesAfterTouch()
        if (!lifted) backHeld = false
        if (inSwipeSelectField()) {
            untaken?.let(service::forgetSelection)
            // put in order, as any other is (a line past the anchor left it in order already)
            val reversed = lineReversed && swipeSelection.headAt < swipeSelection.anchorAt
            if (untaken == null && reversed && !swipeSelection.lining) select(CursorRange(swipeSelection.headAt, swipeSelection.anchorAt))
        }
        // another action first: what it selected goes now, before that acts; nothing where it never began
        if (backDeletes) if (lifted) deleteWhenSelected() else if (backBegun) deleteBack() else backDeletes = false
    }

    // lines still landing or its steps not begun yet: deleted once they are
    private fun deleteWhenSelected() {
        if (backBegun && !swipeSelection.awaitingLines) deleteBack()
    }

    // what the swipe selected, whatever the editor reports now (a line it moved past the cursor)
    private fun deleteBack() {
        backDeletes = false
        if (service.startedField !== backField) return
        val (head, anchor) = swipeSelection.headAt to swipeSelection.anchorAt
        if (head >= anchor) return
        select(CursorRange(head, anchor))
        deleteSelected()
    }

    // the engine first forgets what it committed, maybe deleted with the selection: the cursor reports of both are
    // predicted and bring no Context
    private fun deleteSelected() {
        service.postFcitxJob { reset(drop = true) }
        service.deleteSelection()
    }

    private fun swipeSelectMove(steps: Int, lines: List<SpaceCursor.Line>) {
        val range = if (steps != 0) swipeSelection.move(steps, service.reportedSelection, service.selectionSettled) else null
        // a step past the end the editor ignored: no longer predicted
        swipeSelection.untaken?.let(service::forgetSelection)
        range?.let(::select)
        // the editor moves the free end, the anchor kept
        lines.forEach { line ->
            if (!swipeSelection.lineable(down = line == SpaceCursor.Line.Down)) return@forEach
            // lines already on their way left it so: set again from the unmoved free end, it would undo them
            val anchored = swipeSelection.lining
            if (swipeSelection.headAt < swipeSelection.anchorAt) lineReversed = true
            if (service.extendLine(line, swipeSelection.anchorAt, swipeSelection.headAt, anchored)) {
                swipeSelection.lineSent()
                awaitLines()
            }
        }
    }

    private val linesWake = MainWake({ swipeSelection.linesWakeAt }, ::linesTick)

    // each unpredicted report is a line landing; none a while on (an editor ignoring shift+arrow), the
    // waiting steps go on, a later report still where the free end is
    private fun awaitLines() {
        service.unpredictedSelection = { reported ->
            if (inSwipeSelectField()) {
                val range = swipeSelection.lineLanded(reported, service::readForSwipeSelect)
                if (range != null) select(range) else lineReversed = swipeSelection.headAt < swipeSelection.anchorAt
            }
            if (!swipeSelection.awaitingLines) linesDone()
        }
        swipeSelection.linesWait(SystemClock.uptimeMillis(), touchEnded = false)
        linesWake.rewake()
    }

    // waited a while more, then a report is the editor's own, not a line to set in order
    private fun linesAfterTouch() {
        swipeSelection.linesWait(SystemClock.uptimeMillis(), touchEnded = true)
        linesWake.rewake()
    }

    private fun linesTick(now: Long) {
        val touchEnded = swipeSelection.linesTimedOut(now) ?: return
        if (inSwipeSelectField()) swipeSelection.linesUnreported()?.let(::select)
        if (touchEnded) swipeSelection.linesForgotten()
        if (touchEnded || !swipeSelection.awaitingLines) linesDone()
    }

    private fun linesDone() {
        service.unpredictedSelection = null
        swipeSelection.linesWaitDone()
        linesWake.rewake()
        if (backDeletes) deleteWhenSelected()
    }

    // below Android 12 the field's read has only the tracked place, true once all predicted is reported.
    // Not reported a while on, begun by UTF-16 units
    private fun beginSwipeSelect(touch: Int) = service.whenSelectionSettled(SETTLE_MS) {
        if (inSwipeSelectField()) {
            swipeSelection.begin(touch, service.currentInputSelection, service.readForSwipeSelect())?.let(::select)
        }
        if (touch == backTouch) {
            backBegun = true
            if (backDeletes) deleteWhenSelected()
        }
    }

    private fun showInputMethodPicker() {
        fcitx.launchOnReady {
            service.lifecycleScope.launch {
                service.showDialog(InputMethodPickerDialog.build(it, service, context))
            }
        }
    }

    private fun sym(action: SymAction) {
        val address = service.inAddressField
        val hold = action.hold
        typeOrSend(symAsIs(action.sym.sym, address, EngineState::shuangpinScheme)) {
            // not sent once what was typed as the hold began is gone (BackspaceHold)
            if (hold == null || hold.repeat(composingCached)) {
                sendKey(action.sym, action.states, touch = action.touch)
            }
        }
    }

    private var imName = ""

    override fun onImeUpdate(ime: InputMethodEntry) {
        imName = ime.uniqueName
    }

    // the last on-screen space's uptime; -1 once another key came after it
    private var lastSpace = -1L

    /**
     * 连按两下空格打出: a pair's second space types the chosen text, the first's space taken back where it typed one.
     * Decided and done in one fcitx job, after the first's: a key tapped straight after queues behind it, never between.
     */
    private fun secondSpace(action: KeyAction): Boolean {
        val space = action is SymAction && action.sym.sym == FcitxKeyMapping.FcitxKey_space && action.hold == null
        val first = lastSpace
        lastSpace = if (space) SystemClock.uptimeMillis() else -1L
        val text = (if (space) RustDoubleSpace.text(kbdPrefs.doubleSpace.getValue().name, chineseMarks = punctuation.enabled || !punctuation.known) else null) ?: return false
        val since = if (first < 0) -1L else lastSpace - first
        val english = imName == InputMethodCatalog.ENGLISH
        if (!RustDoubleSpace.twice(since, on = true, english = english, rawKeys = typedAsIs(), address = service.inAddressField)) return false
        lastSpace = -1L
        val sym = action as SymAction
        val commit = service.overEngine(text, typed = true)
        service.postFcitxJob {
            if (RustDoubleSpace.second(composingCached, null) == RustDoubleSpace.Second.Space) {
                return@postFcitxJob sendKey(sym.sym, sym.states, touch = sym.touch)
            }
            // read once the first's commit is in the field, which the engine's commit event put there
            commit {
                val before = service.currentInputConnection?.getTextBeforeCursor(1, 0)?.lastOrNull()
                if (RustDoubleSpace.second(false, before) == RustDoubleSpace.Second.Replace) " " else ""
            }
        }
        return true
    }

    private fun typedAsIs() = service.currentInputEditorInfo?.toEditorTraits()?.typedAsIs == true

    // after the key's own job on the host's thread: a key typed as is (English) or committed straight reports nothing
    private fun tellTyped() = service.postFcitxJob {
        val typing = composingCached && inputPanelCached.auxUp.isEmpty()
        ContextCompat.getMainExecutor(context).execute { (windowManager.getEssentialWindow(KeyboardWindow) as KeyboardWindow).hostTook(typing) }
    }

    var pet: ((KeyAction) -> Unit)? = null
    // 全/单 folded or not; the list itself shows it, so only a screen reader is told
    private fun flipSingles(source: KeyActionListener.Source) {
        val filter = EngineState.filter.value
        if (!filter.typing || RustBar.filterBar(imName) == RustBar.FILTER_NONE) return
        listener.onKeyAction(SymAction(KeySym(UNICODE + SymAction.singlesKey())), source)
        // the engine may take none of it (快速输入 open, 手写 shown), and answers later
        service.lifecycleScope.launch {
            val now = withTimeoutOrNull(SINGLES_ANSWER_MS) { EngineState.filter.first { it.singles != filter.singles } } ?: return@launch
            service.announce(service.getString(if (now.singles) R.string.filter_singles_on else R.string.filter_singles_off))
        }
    }

    val listener: KeyActionListener by lazy {
        KeyActionListener { action, source ->
            BoardLog.sink?.action(action, source)
            pet?.invoke(action)
            // another key acting (a second finger) ends a 滑选 under way
            when (action) {
                is BeginSwipeSelectAction, is SwipeSelectAction, is MoveSelectionAction, is DeleteSelectionAction -> {}
                // a 滑选 lifted after backspace's swipe took over goes on with that
                is EndSwipeSelectAction -> if (!backHeld) endSwipeSelect(lifted = true)
                else -> endSwipeSelect()
            }
            if ((action as? CommitAction)?.marks == null) service.markOffers.end()
            if (secondSpace(action)) return@KeyActionListener
            when (action) {
                // through the engine a digit would pick a candidate, _ be ——
                is HostKeyAction -> {
                    val address = service.inAddressField
                    val picked = source == KeyActionListener.Source.Popup
                    if (picked && address && RustKeyRules.pickedAsIs(action.act)) {
                        service.commitOverEngine(action.act, typed = true)
                    } else {
                        val states = if (picked) action.states.states + KeyState.Picked else action.states.states
                        typeOrSend(keyAsIs(action.act, address, EngineState::shuangpinScheme)) {
                            if (!action.whileTyping || composingCached) sendKey(action.act, states, action.code, touch = action.touch)
                        }
                    }
                }
                // a keypad's too: through the engine KP_1 is 1, which picks a candidate
                is SymAction -> sym(if (source == KeyActionListener.Source.Popup) action.copy(states = KeyStates(action.states.states + KeyState.Picked)) else action)
                // a hold stops once what is typed now is deleted (BackspaceHold)
                is BackspaceDownAction -> service.postFcitxJob { action.hold.press(composingCached) }
                is CommitAction -> service.commitOverEngine(action.text, action.replacing, voice = action.voice, typed = true, marks = action.marks)
                // Chrome takes a committed "\n" for Return, which sends a web chat; a field of one line gets Return's own
                is NewlineAction -> if (service.newlineCommits()) {
                    service.newLineOverEngine()
                } else {
                    listener.onKeyAction(SymAction(KeySym(FcitxKeyMapping.FcitxKey_Return), KeyStates.Virtual), source)
                }
                // the engine sends the key that commits its word, carrying the glide, itself (HostApi.offerGlide)
                is GlideAction -> service.postFcitxJob { offerGlide(action.glide) }
                // on the main thread where the field's editor is
                is ShortcutAction -> when (val command = (action.shortcut as? KeyShortcut.Command)?.command) {
                    // 清除 drops what is typed, committing nothing; 恢复 leaves it be. The field is read now: input may
                    // move on before the host answers
                    KeyCommand.Clear -> {
                        val field = service.startedField
                        service.postFcitxJob {
                            val typing = clearTyped(KeyShortcutRunner::keyboardOf)
                            ContextCompat.getMainExecutor(context).execute { shortcutRunner.clear(typing, field) }
                        }
                    }
                    KeyCommand.Restore -> shortcutRunner.restore()
                    // asked on fcitx's thread, after the keys before it. English's word is the field's: it ends there
                    KeyCommand.RepeatCommit -> service.postFcitxJob {
                        val typing = composingCached && inputMethodEntryCached.uniqueName != InputMethodCatalog.ENGLISH
                        ContextCompat.getMainExecutor(context).execute { service.repeatCommit(typing) }
                    }
                    // as 符's long press: on the host's thread straight after, no key let in between
                    KeyCommand.QuickInput -> afterPendingInput { triggerQuickPhrase() }
                    KeyCommand.Chaizi -> chaizi()
                    // only a swipe's selects (BeginSwipeSelectAction): a tap's is nothing
                    KeyCommand.SwipeSelect -> {}
                    // as 🌐: what is typed left to the host's switch, not committed first
                    KeyCommand.SwitchInputMethod, KeyCommand.ChooseInputMethod -> shortcutRunner.run(action.shortcut)
                    // what is typed stays: 筛选方式 then filters it, the toolbar shows once it is done
                    KeyCommand.FilterKind, KeyCommand.Toolbar -> shortcutRunner.run(action.shortcut)
                    // as ⋯: what is typed stays. A turn later: two fingers are still on the keys it takes away
                    KeyCommand.Panel -> ContextCompat.getMainExecutor(context).execute { shortcutRunner.run(action.shortcut) }
                    KeyCommand.Singles -> flipSingles(source)
                    // on the host's thread, after the keys before it
                    KeyCommand.Candidate2, KeyCommand.Candidate3 -> service.postFcitxJob {
                        RustKeyRules.picks(command, composingCached, wordInField)?.let { select(it) }
                    }
                    KeyCommand.DeleteWord -> deleteWord(source)
                    KeyCommand.SwitchLanguage -> {
                        service.switchLanguage()
                        keyboardWindow.lettersForSwitch()
                    }
                    // what is typed stays: a new line puts it in itself
                    KeyCommand.NewLine, KeyCommand.KeySound, KeyCommand.KeyVibration -> shortcutRunner.run(action.shortcut)
                    // the engine's stroke or tone key whatever 在键上划 is; it does nothing with nothing typed
                    else -> if (command?.method != null) switchTo(command.method!!) else when (val key = command?.stroke?.let { SymAction.stroke(it) } ?: command?.tone?.let { SymAction.tone(it) }) {
                        null -> afterPendingInput {
                            ContextCompat.getMainExecutor(context).execute { shortcutRunner.run(action.shortcut) }
                        }
                        else -> listener.onKeyAction(key, source)
                    }
                }
                is QuickPhraseAction -> afterPendingInput { triggerQuickPhrase() }
                is UnicodeAction -> afterPendingInput { triggerUnicode() }
                is LangSwitchAction -> {
                    service.postFcitxJob { nextInputMethodOrPrompt() }
                    keyboardWindow.lettersForSwitch()
                }
                is ShowInputMethodPickerAction -> {
                    keyboardWindow.lettersForSwitch()
                    showInputMethodPicker()
                }
                is KeyAction.SwitchInputMethodAction -> {
                    service.postFcitxJob { switchIme(action.uniqueName) }
                    keyboardWindow.lettersForSwitch()
                }
                is BeginSelectionSwipeAction -> backspaceSwipe.onTouchDown()
                is MoveSelectionAction -> {
                    // candidates with nothing typed are predictions, which the swipe deletes before as ever
                    val composing = !preeditState.isEmpty
                    // a theme's tap of move-selection moves nothing
                    if (action.start == 0 && action.lines.isEmpty()) return@KeyActionListener
                    when (backspaceSwipe.onMove(composing)) {
                        BackspaceSwipeBehavior.MoveEffect.ExtendSelection -> {
                            // nothing typed to commit first, unlike 滑选's
                            if (!backHeld) {
                                endSwipeSelect()
                                backHeld = true
                                swipeSelectField = service.startedField
                                backField = service.startedField
                                backTouch = swipeSelection.reached(back = true)
                                backBegun = false
                                beginSwipeSelect(backTouch)
                            }
                            if (inSwipeSelectField()) swipeSelectMove(action.start, action.lines)
                        }
                        BackspaceSwipeBehavior.MoveEffect.None -> {}
                    }
                }
                // what is typed in first; the steps moved meanwhile are kept till it begins
                is BeginSwipeSelectAction -> {
                    endSwipeSelect()
                    swipeSelectField = service.startedField
                    val touch = swipeSelection.reached()
                    afterPendingInput {
                        ContextCompat.getMainExecutor(context).execute { beginSwipeSelect(touch) }
                    }
                }
                // ended above, as by any other key action
                is EndSwipeSelectAction -> {}
                is SwipeSelectAction -> if (!inSwipeSelectField()) {
                    endSwipeSelect()
                } else {
                    swipeSelectMove(action.steps, action.lines)
                }
                is DeleteSelectionAction -> {
                    when (backspaceSwipe.onRelease(action.totalCnt)) {
                        // another key ended its selecting (a second finger): what is selected goes now, as ever
                        BackspaceSwipeBehavior.ReleaseEffect.DeleteSelection -> if (backHeld) {
                            backHeld = false
                            backDeletes = true
                            endSwipeSelect(lifted = true)
                        } else {
                            deleteSelected()
                        }
                        BackspaceSwipeBehavior.ReleaseEffect.ResetComposition ->
                            service.postFcitxJob { reset(drop = true) }
                        BackspaceSwipeBehavior.ReleaseEffect.None -> {}
                    }
                }
                is PickerSwitchAction -> {
                    // update lastSymbolType only when specified explicitly
                    val key = action.key?.also { k -> lastPickerType = k.name }
                        ?: runCatching { PickerWindow.Key.valueOf(lastPickerType) }.getOrNull()
                        ?: PickerWindow.Key.Emoji
                    ContextCompat.getMainExecutor(context).execute {
                        windowManager.attachWindow(key)
                    }
                }
                is SpaceLongPressAction -> {
                    when (val behavior = spaceKeyLongPressBehavior) {
                        SpaceLongPressBehavior.None -> {}
                        SpaceLongPressBehavior.Enumerate -> service.postFcitxJob { nextInputMethodOrPrompt() }
                        SpaceLongPressBehavior.ToggleActivate -> service.postFcitxJob {
                            toggleIme()
                        }
                        SpaceLongPressBehavior.ShowPicker -> showInputMethodPicker()
                        // hold to talk: the keyboard stays, the key's finger followed till it lifts
                        SpaceLongPressBehavior.Voice -> if (behavior.talks(PackStore.ready(PackKind.VOICE), service.inPasswordField)) {
                            VoiceFeature.hold(inputView, action.pointer) { text ->
                                listener.onKeyAction(KeyAction.CommitAction(text, voice = true), KeyActionListener.Source.Keyboard)
                            }
                        }
                    }
                }
                else -> {}
            }
            if (action is HostKeyAction || action is SymAction || action is CommitAction) tellTyped()
        }
    }
}

// X11's KP_Space to KP_Equal; KP_Multiply to KP_9, and KP_Equal, type a character
private const val KP_SPACE = 0xff80
private const val KP_MULTIPLY = 0xffaa
private const val KP_9 = 0xffb9
private const val KP_EQUAL = 0xffbd
private const val ASCII = 0x7f
private const val LATIN1_END = 0xff

/** The 123 page's, or a digit swiped on a letter. */
internal fun isKeypadSym(sym: Int): Boolean = sym in KP_SPACE..KP_EQUAL

/**
 * As fcitx reads it (Key::keySymToUnicode): a keypad's own (KP_1 is 1) or a Latin-1 one; null for a key
 * that types none and past Latin-1, where the nine keys send their syllables and letters.
 */
internal fun symText(sym: Int): String? = when (sym) {
    in KP_MULTIPLY..KP_9, KP_EQUAL -> Char(sym and ASCII).toString()
    in ' '.code until ASCII, in 0xa0..LATIN1_END -> Char(sym).toString()
    else -> null
}

/**
 * Null for a key sent to the engine. A key the input method types with (InputMethodCatalog.readsAsKey:
 * grouped codes, [scheme]'s ;, pinyin's ' and a table's keys while [composing]) is still a key there.
 * The lambdas are asked only when they may matter.
 */
@Suppress("LongParameterList")
internal fun typedAsIs(key: String, address: Boolean, im: () -> String, scheme: ShuangpinScheme, composing: () -> Boolean = { false }, tableKeys: () -> Set<Char> = { emptySet() }): String? =
    takenAsIs(key, address) { c -> InputMethodCatalog.readsAsKey(im(), scheme, c, composing(), tableKeys) }

/** A keypad's (the 123 page's, a letter's swipe) is no key of the input method's, which is not asked. */
@Suppress("LongParameterList")
internal fun symTypedAsIs(sym: Int, address: Boolean, im: () -> String, scheme: ShuangpinScheme, composing: () -> Boolean = { false }, tableKeys: () -> Set<Char> = { emptySet() }): String? =
    symText(sym)?.let { if (isKeypadSym(sym)) takenAsIs(it, address) { false } else typedAsIs(it, address, im, scheme, composing, tableKeys) }

/** Its tests use it too, so a dropped pass-through, or the engine asked here, fails them. */
internal fun keyAsIs(key: String, address: Boolean, scheme: () -> ShuangpinScheme): (im: () -> String, composing: () -> Boolean, tableKeys: () -> Set<Char>) -> String? =
    { im, composing, tableKeys -> typedAsIs(key, address, im, scheme(), composing, tableKeys) }

internal fun symAsIs(sym: Int, address: Boolean, scheme: () -> ShuangpinScheme): (im: () -> String, composing: () -> Boolean, tableKeys: () -> Set<Char>) -> String? =
    { im, composing, tableKeys -> symTypedAsIs(sym, address, im, scheme(), composing, tableKeys) }

// InputMethodCatalog.readsAsKey reads no character as a key for it
private const val NO_INPUT_METHOD = ""

/**
 * [asIs] is told inside the fcitx job, after every earlier key: told at key press, a `'` swiped while a
 * space's commit was queued went to the engine with nothing typed, becoming ‘ in a URL. Table keys are
 * asked of fcitx there ([HostApi.tableKeys]) for a table input method only: the engine's sessions are
 * fcitx's thread's alone. A character read as a key is sent, and its posted commit cancelled.
 */
internal fun typeAsIsOrSend(
    asIs: (im: () -> String, composing: () -> Boolean, tableKeys: () -> Set<Char>) -> String?,
    post: (suspend HostApi.() -> Unit) -> Unit,
    commit: (String) -> Job,
    sent: suspend HostApi.() -> Unit,
) {
    // as no input method would read it with nothing typed: null is a key whatever fcitx has
    val text = asIs({ NO_INPUT_METHOD }, { false }, { emptySet() })
    if (text == null) {
        post(sent)
        return
    }
    val committing = CompletableDeferred<Job>()
    post {
        val im = inputMethodEntryCached.uniqueName
        // as commitAndReset reads it
        val composing = composingCached
        // only a table's, while something is typed: another input method has none, not asked across threads
        val keys = if (composing && InputMethodCatalog.hasTableKeys(im)) tableKeys(im) else emptySet<Char>()
        if (asIs({ im }, { composing }, { keys }) == null) {
            committing.await().cancel()
            sent()
        }
    }
    committing.complete(commit(text))
}

private fun takenAsIs(key: String, address: Boolean, reads: (Int) -> Boolean): String? =
    key.takeIf { RustKeyRules.typesAsIs(it, address, reads) }

// at most, for the editor's report of what was committed first
private const val SETTLE_MS = 200L
