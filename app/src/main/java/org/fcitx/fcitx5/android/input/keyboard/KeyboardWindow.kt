/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.text.InputType
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.FrameLayout
import androidx.core.content.ContextCompat
import androidx.transition.Slide
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.punctuation.PunctuationStartKeys
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustFieldPad
import org.fcitx.fcitx5.android.engine.rs.RustFieldTrack
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.rs.RustKeyRules
import org.fcitx.fcitx5.android.engine.rs.RustLettersLayout
import org.fcitx.fcitx5.android.engine.rs.RustQuickList
import org.fcitx.fcitx5.android.engine.rs.RustSceneTyping
import org.fcitx.fcitx5.android.engine.rs.RustTypingClock
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.broadcast.PunctuationComponent
import org.fcitx.fcitx5.android.input.broadcast.ReturnKeyAppearance
import org.fcitx.fcitx5.android.input.broadcast.ReturnKeyDrawableComponent
import org.fcitx.fcitx5.android.input.candidates.QuickPhraseListWindow
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.inputView
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.editing.toEditorTraits
import org.fcitx.fcitx5.android.input.fieldIdentity
import org.fcitx.fcitx5.android.input.handwriting.InkKeys
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneEnvs
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneTrace
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.popup.PopupActionListener
import org.fcitx.fcitx5.android.input.popup.PopupComponent
import org.fcitx.fcitx5.android.input.preedit.PreeditComponent
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.input.wm.EssentialWindow
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.scene.engine.section
import org.fcitx.fcitx5.android.scene.keys.ScrollLists
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import org.mechdancer.dependency.manager.must
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import timber.log.Timber

class KeyboardWindow : InputWindow.SimpleInputWindow<KeyboardWindow>(), EssentialWindow,
    InputBroadcastReceiver {

    private val theme by manager.theme()
    private val fcitx by manager.fcitx()
    private val commonKeyActionListener: CommonKeyActionListener by manager.must()
    private val windowManager: InputWindowManager by manager.must()
    private val popup: PopupComponent by manager.must()
    private val bar: KawaiiBarComponent by manager.must()
    private val returnKeyDrawable: ReturnKeyDrawableComponent by manager.must()
    private val punctuation: PunctuationComponent by manager.must()
    private val preedit: PreeditComponent by manager.must()

    companion object : EssentialWindow.Key {
        /**
         * Quick input types letters, which the zhuyin and stroke keyboards send none of (a symbol's own code) and
         * 乱序17's but 17 of; null where [keyboard] types them itself.
         */
        fun quickInputStandIn(keyboard: String): String? = when (KeyboardNames.base(keyboard)) {
            ZhuyinKeyboard.NameNine, ZhuyinKeyboard.NameFull, StrokeKeyboard.Name, TextKeyboard.NameLuan17 -> TextKeyboard.Name
            else -> null
        }

        fun givesWay(was: String, lettersThen: String, letters: String): Boolean =
            was == lettersThen && letters != lettersThen

        /** [was] again, unless it was the letters and they changed meanwhile; [givesWay] already shows those, so this is a backstop. */
        fun afterQuickInput(was: String, lettersThen: String, lettersNow: String): String =
            if (was == lettersThen) lettersNow else was

        private const val CAP_FLAGS = InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS or InputType.TYPE_TEXT_FLAG_CAP_WORDS or
            InputType.TYPE_TEXT_FLAG_CAP_SENTENCES

        fun rowUnits(keyboard: BaseKeyboard, look: ThemeLook): Double {
            val (layout, env) = keyboard.shownAs(look, keyboard.width.coerceAtLeast(1), keyboard.height.coerceAtLeast(1))
                ?: return KeyboardHeightCap.DEFAULT_ROWS
            return KeyboardHeightCap.rowUnits(layout.layout, layout.fragments, env)
        }
    }

    override val key: EssentialWindow.Key
        get() = KeyboardWindow

    override fun enterAnimation(lastWindow: InputWindow) = Slide().apply {
        slideEdge = Gravity.BOTTOM
    }.takeIf {
        // disable animation switching between picker
        lastWindow !is PickerWindow
    }

    override fun exitAnimation(nextWindow: InputWindow) =
        super.exitAnimation(nextWindow).takeIf {
            // disable animation switching between picker
            nextWindow !is PickerWindow
        }

    private lateinit var keyboardView: Frame

    private val makers: Map<String, (String?) -> BaseKeyboard> = keyboardMakers({ context }, { theme })

    private fun ink(tell: suspend HostApi.() -> Unit) {
        // hidden while it was read: the input it was for is over
        if (!service.isInputViewShown) return
        service.postFcitxJob { tell() }
    }

    private val keyboards = hashMapOf<String, BaseKeyboard>()
    private var currentKeyboardName = ""

    fun filtersStrokes(): Boolean = keyboards[currentKeyboardName]?.strokesDrawn == true

    fun backspaceOnTop(): Boolean = keyboards[currentKeyboardName]?.backspaceOnTop == true

    fun writes(): Boolean = keyboards[currentKeyboardName]?.writes == true

    /** Told as [writes] may have changed: the keyboard shown took handwriting or stopped, or another is shown. */
    var writesChanged: (() -> Unit)? = null

    private var lastSymbolType: String by AppPrefs.getInstance().internal.lastSymbolLayout

    private val service by manager.inputMethodService()
    private val inputView by manager.inputView()

    private val autoCapsPref = AppPrefs.getInstance().keyboard.englishAutoCaps

    private var english = false

    private var composing = false

    // what is typed in it is not the input method's
    private var tempMode = false

    // one for every keyboard: a switch of keyboards keeps what is typed
    private val typingClock = RustTypingClock()

    override fun onPreeditEmptyStateUpdate(empty: Boolean) {
        composing = !empty
        keyboards[currentKeyboardName]?.imTyping = composing && !tempMode
        typingClock.typed(composing && !tempMode)
    }

    /** What the host holds once it took a key, said whether it changed or not. */
    fun hostTook(typing: Boolean) = typingClock.typed(typing)

    private var standingInFor: String? = null
    private var lettersWhenStoodIn = ""

    private var quickPhrase = false

    override fun onInputPanelUpdate(data: HostEvent.InputPanel) {
        val entered = data.quickPhrase && !quickPhrase
        quickPhrase = data.quickPhrase
        if (entered) lettersForQuickInput()
        // only on the way in: the setting read and Rust asked once, not on every key
        if (entered && windowManager.isAttached(this) && RustQuickList.opens(AppPrefs.getInstance().internal.quickPhraseList.getValue(), true, !composing)) {
            windowManager.attachWindow(QuickPhraseListWindow())
        }
        tempMode = HandwritingMode.tempMode(data.auxUp.toString(), data.preedit.isEmpty(), data.quickPhrase)
        keyboards[currentKeyboardName]?.imTyping = composing && !tempMode
        typingClock.typed(composing && !tempMode)
        keyboards[currentKeyboardName]?.tempMode = tempMode
        tellKeys()
        val standIn = quickInputStandIn(currentKeyboardName)
        if (data.quickPhrase && standIn != null) {
            standingInFor = currentKeyboardName
            lettersWhenStoodIn = lettersLayout.letters
            showLayout(standIn)
        } else if (!data.quickPhrase) {
            val was = standingInFor ?: return
            standingInFor = null
            val back = afterQuickInput(was, lettersWhenStoodIn, lettersLayout.letters)
            if (currentKeyboardName == TextKeyboard.Name && back != TextKeyboard.Name) showLayout(back)
        }
    }

    // its keywords are letters: over the number keyboard or a panel the input method's letters show, as their back key
    // would, and stay once it ends. Only on the way in, so 123 within it still types digits into the keyword
    private fun lettersForQuickInput() {
        if (windowManager.currentWindow is PickerWindow) windowManager.attachWindow(KeyboardWindow)
        if (NumberPad.shownBy(currentKeyboardName) == null) return
        showLayout(lettersLayout.letters)
        sticky.shown(false, byUser = true)
        syncLock()
    }

    // a user's layout is remade where its file has a new stamp, the older stamp's dropped
    private val currentKeyboard: BaseKeyboard?
        get() {
            val name = currentKeyboardName
            val maker = makers[KeyboardNames.base(name)] ?: return null
            keyboards[name]?.let { return it }
            val custom = KeyboardNames.custom(name)
            custom?.let { c -> keyboards.keys.removeAll { KeyboardNames.stale(it, c) } }
            return SceneTrace.section("make keyboard") { maker(custom) }.also { keyboards[name] = it }
        }

    /**
     * 注音's five, a custom layout's own; four where none read. The keys' least height where room is short.
     * Expanded at the last laid-out size, 1 × 1 before: the built-in layouts' rows do not depend on it.
     */
    fun rowUnits(): Double {
        val keyboard = currentKeyboard ?: return KeyboardHeightCap.DEFAULT_ROWS
        return rowUnits(keyboard, ThemeManager.shownLook(theme))
    }

    private val spaceKeys = SpaceKeyInputMethod()

    private fun known(): Boolean {
        if (!punctuation.known) punctuation.update(PunctuationStartKeys.known)
        return punctuation.known
    }

    private var heldBackFelt = false

    // unknown before the host is up (a first install): held back, a tap felt once, as no face could show it
    private fun heldBack(action: KeyAction): Boolean {
        if (known()) return false
        val mark = when (action) {
            is KeyAction.HostKeyAction -> action.act.singleOrNull()?.code?.let(ScrollLists::isAsciiMark) == true
            is KeyAction.SymAction -> ScrollLists.isAsciiMark(action.sym.sym)
            is KeyAction.CommitAction -> action.punctuation
            else -> false
        }
        if (!mark) return false
        if (!heldBackFelt) {
            heldBackFelt = true
            InputFeedbacks.hapticFeedback(keyboardView)
        }
        return true
    }

    private val keyActionListener = KeyActionListener { it, source ->
        when {
            heldBack(it) -> {}
            it is KeyAction.LayoutSwitchAction -> switchLayout(it.act)
            // the listener is every keyboard's: a letter layout's panel-lock locks nothing
            it is KeyAction.PanelLockAction && currentKeyboard is NumberKeyboard -> {
                sticky.toggleLock()
                syncLock()
            }
            else -> commonKeyActionListener.listener.onKeyAction(it, source)
        }
    }

    private val popupActionListener: PopupActionListener by lazy {
        val shown = popup.listener
        PopupActionListener { a ->
            if (a !is PopupAction.PreviewAction || known() || a.content.singleOrNull()?.code?.let(ScrollLists::isAsciiMark) != true) shown.onPopupAction(a)
        }
    }

    // This will be called EXACTLY ONCE
    override fun onCreateView(): View {
        keyboardView = Frame(context)
        attachLayout(TextKeyboard.Name)
        return keyboardView
    }

    private fun detachCurrentLayout() {
        currentKeyboard?.also {
            it.onDetach()
            keyboardView.removeView(it)
            it.keyActionListener = null
            it.popupActionListener = null
            it.writesChanged = null
        }
    }

    private fun attachLayout(target: String) {
        currentKeyboardName = target
        currentKeyboard?.let {
            it.writesChanged = { writesChanged?.invoke() }
            it.keyActionListener = keyActionListener
            it.popupActionListener = popupActionListener
            it.marks.live = inputView.live
            it.say = { message, undo -> service.say(message, undo) }
            it.typingTouches.clock = typingClock
            it.inPasswordField = service.inPasswordField
            (it as? T9Keyboard)?.fieldCapabilities = fieldCapabilities
            it.address = address
            (it as? NumberKeyboard)?.locked = sticky.locked
            it.inMultiLineField = multiLine
            it.imTyping = composing && !tempMode
            it.tempMode = tempMode
            // the toolbar's 手写: the current input method's own handwriting's
            it.inkSink = { reading, piece -> ink { offerInk(reading, piece) } }
            it.inkBegins = service::inkBegins
            stripOwned = it.ownsSyllables
            preedit.ui.syllables.owned = stripHidden()
            spaceKeys.attach(it) {
                keyboardView.apply { add(it, lParams(matchParent, matchParent)) }
                it.onAttach()
                it.onReturnDrawableUpdate(returnKeyDrawable.appearance)
                // a keyboard kept while another was shown missed changes, and would show , where it types ，
                it.onPunctuationUpdate(punctuation.mapping)
            }
        }
        tellKeys()
        writesChanged?.invoke()
    }

    private fun tellKeys() {
        bar.handwriting.letters = currentKeyboard?.writtenOn == true
        bar.handwriting.tempMode = tempMode
    }

    private var stripOwned = false

    private fun stripHidden() = syllablesOwned(stripOwned, KawaiiBarComponent.showsStrip(spaceKeys.current?.uniqueName))

    /** One a split leaves where it is, in halves or whole: the 26 keys, and the user's not at a side by its on-split. */
    val lettersShown get() = splitInPlace.getOrPut(currentKeyboardName) {
        currentKeyboardName.isNotEmpty() && NumberPad.shownBy(currentKeyboardName) == null && KeyboardStyles.inPlace(boardOf(currentKeyboardName))
    }

    private val splitInPlace = mutableMapOf<String, Boolean>()

    /** The letter keyboard shown or under a panel or the number pad, whose own style all of them go by ([boardOf]). */
    val styleBoard get() = boardOf(currentKeyboardName.takeIf { it.isNotEmpty() && NumberPad.shownBy(it) == null } ?: lettersLayout.letters)

    /** 数字键盘 opened over the letters. */
    val numberShown get() = currentKeyboard is NumberKeyboard

    /** A keyboard that docks to a side when split (九键, 14/18 键, 笔画, 注音), not a panel: the side area goes beside it. */
    val narrowShown get() = !lettersShown && currentKeyboard.let { it != null && it !is NumberKeyboard }

    private var side: BaseKeyboard? = null

    /** The side area: its keys type as this window's keyboards do. */
    fun attachSide(keyboard: BaseKeyboard) {
        side = keyboard
        keyboard.keyActionListener = keyActionListener
        keyboard.popupActionListener = popupActionListener
        keyboard.marks.live = inputView.live
        keyboard.say = { message, undo -> service.say(message, undo) }
        keyboard.typingTouches.clock = typingClock
        keyboard.onPunctuationUpdate(punctuation.mapping)
    }

    var onLayoutShown: (() -> Unit)? = null

    private fun tellZhuyinOnce(target: String) {
        if (target != ZhuyinKeyboard.NameNine && target != ZhuyinKeyboard.NameFull) return
        val told = AppPrefs.getInstance().internal.zhuyinTraditionalTold
        if (told.getValue()) return
        val traditional = EngineState.traditionalIms ?: return
        if (InputMethodCatalog.PINYIN in traditional) return
        // posted: the ⋯ panel closing as the layout shows would take a notice said now with it. Marked told
        // only once said: a post that never runs tells it next time
        keyboardView.post {
            if (told.getValue()) return@post
            told.setValue(true)
            service.say(service.getString(R.string.zhuyin_traditional_hint), ms = EngineNotices.ONCE_MS)
        }
    }

    private fun showLayout(target: String) {
        detachCurrentLayout()
        attachLayout(target)
        onLayoutShown?.invoke()
        tellZhuyinOnce(target)
        updateAutoCaps()
        if (windowManager.isAttached(this)) {
            notifyBarLayoutChanged()
        }
    }

    private var lettersLayout = newLettersLayout()

    private fun newLettersLayout() = RustLettersLayout(makers.keys, TextKeyboard.Name, PickerWindow.Key.Symbol.name)

    fun remakeKeyboards() {
        if (!::keyboardView.isInitialized) return
        detachCurrentLayout()
        keyboards.clear()
        lettersLayout = newLettersLayout()
        standingInFor = null
        lettersWhenStoodIn = ""
        popup.dismissAll()
        attachLayout(TextKeyboard.Name)
        onLayoutShown?.invoke()
        if (windowManager.isAttached(this)) notifyBarLayoutChanged()
    }

    private val padSwitch = RustFieldPad()

    private val sticky get() = service.sticky

    /** The lock's look: the number keyboard shown's alone, where the state may have changed with no switch. */
    fun syncLock() {
        (keyboards[currentKeyboardName] as? NumberKeyboard)?.locked = sticky.locked
    }

    /** Hidden, or a hardware keyboard took over: the number keyboard kept so far is let go, a locked one not. */
    fun keyboardHidden() {
        restartedSame = null
        sticky.hidden()
        syncLock()
    }

    /** The keys put away, for now or for another field: a scroll column's menu with them, a held stroke. True where a menu was up. */
    fun inputFinished(): Boolean {
        keyboards.values.forEach { it.forgetStroke() }
        typingClock.reset()
        // both: a menu may be up on either
        return listOfNotNull(keyboards[currentKeyboardName], side).count { it.columns.dismissMenu() } > 0
    }

    /** A scroll column's menu. */
    override fun menuTakes(downTime: Long): Boolean =
        listOfNotNull(keyboards[currentKeyboardName], side).any { it.columns.takes(downTime) }

    fun switchLayout(to: String, remember: Boolean = true) {
        val lastSymbol = lastSymbolType
        ContextCompat.getMainExecutor(context).execute {
            val outcome = lettersLayout.switchTo(to, lastSymbol, padSwitch.known(currentKeyboardName), remember)
            outcome.remember?.let { lastSymbolType = it }
            when (val target = padSwitch.shown(outcome.target, currentKeyboardName)) {
                LayoutSwitchPolicy.Target.Unchanged -> {}
                is LayoutSwitchPolicy.Target.Keyboard -> showLayout(target.name)
                // the keys under the panel stay: a number keyboard kept stays kept
                LayoutSwitchPolicy.Target.SymbolPicker -> {
                    windowManager.attachWindow(PickerWindow.Key.Symbol)
                    return@execute
                }
            }
            sticky.shown(NumberPad.shownBy(currentKeyboardName) != null, byUser = remember)
            syncLock()
        }
    }

    /**
     * 切键盘, 切输入法 or 选输入法 (a key's, 🌐 on the toolbar) run over a number keyboard opened by hand: the letters they are
     * for show, which could not be seen under the numbers. A number field keeps its own, a locked one its lock.
     */
    fun lettersForSwitch() {
        if (padSwitch.field == null && !sticky.locked && NumberPad.shownBy(currentKeyboardName) != null) switchLayout(TextKeyboard.Name)
    }

    private var address = AddressKeys.NONE

    private var multiLine = false

    private val fieldTrack = RustFieldTrack()

    /** The start just told is the same field's restart with a finger or ink on the keys: attached again, they would drop it. */
    var keepsTouch = false
        private set

    private var fieldCapabilities = 0L

    // the field of a restart with ink on the keys, as decided before the engine was told: the start here agrees with it.
    // A start the window never sees (a hardware keyboard's) leaves it to the next inputStarting, which resets it first.
    private var restartedSame: Boolean? = null

    val inkDrawn: Boolean get() = ::keyboardView.isInitialized && currentKeyboard?.ink?.drawn == true

    /**
     * The service starting input, before it tells the engine ([restarting]: it focuses out and in). The same field's
     * restart keeps the ink: the piece written goes on under a new number, the engine to take back what it read of it.
     * Not [sameField], the engine's focus out ends the piece, offered above the keyboard: on the pad too it would be typed.
     */
    fun inputStarting(info: EditorInfo, restarting: Boolean, sameField: Boolean): InkKeys.GoesOn? {
        restartedSame = null
        if (!restarting || !::keyboardView.isInitialized) return null
        val ink = currentKeyboard?.ink?.takeIf { it.drawn } ?: return null
        // told every time: it goes by the start before
        val same = fieldTrack.started(info.fieldIdentity(), info === service.stickyInfo, true) && sameField
        restartedSame = same
        return if (same) ink.goOn() else null
    }

    override fun onStartInput(info: EditorInfo, capFlags: CapabilityFlags) {
        standingInFor = null
        keepStart()
        val identical = info === service.stickyInfo
        val early = restartedSame
        restartedSame = null
        val sameField = early ?: fieldTrack.started(info.fieldIdentity(), identical, service.restartingInput)
        val sameRestarted = sameField && (early != null || service.restartingInput)
        keepsTouch = sameRestarted && ::keyboardView.isInitialized && (keyboardView.fingerDown || currentKeyboard?.ink?.drawn == true)
        keyboards.values.forEach {
            it.restartInk(sameRestarted)
            // an app may restart input after every edit: what the thumbs have going is still this field's
            if (!sameField) it.forgetStroke()
        }
        typingClock.reset()
        fieldCapabilities = capFlags.toLong()
        currentKeyboard?.inPasswordField = service.inPasswordField
        (currentKeyboard as? T9Keyboard)?.fieldCapabilities = fieldCapabilities
        currentKeyboard?.catchUpMoment()
        val traits = info.toEditorTraits()
        service.stickyInfo = info
        // those kept for later too: a number keyboard shown next must not open where another field's was left
        if (!sameField) (keyboards.values + listOfNotNull(side)).forEach { it.columns.toStart() }
        val was = sticky.mode
        val kept = sticky.fieldStarted(traits.isPlainText, traits.number, info.fieldIdentity(), identical, service.restartingInput)
        if (kept) Timber.d("number keyboard kept: %s", was) else if (sticky.mode != was) Timber.d("number keyboard let go: %s", was)
        syncLock()
        address = RustKeyRules.addressKeys(traits)
        multiLine = traits.showsLines
        typingField = RustSceneTyping.field(traits, service.inPasswordField)
        typingChanged()
        currentKeyboard?.address = address
        currentKeyboard?.inMultiLineField = multiLine
        padSwitch.field = NumberPad.of(traits.number)
        padSwitch.numbers = keyboardPrefs.drawnPanelLayout(PanelLayouts.Panel.NUMBER)
        // English in a password is the full keyboard, its own again in the next field: the same input method
        // fires no update, so its letters are picked here (switchLayout would find the letters already there)
        spaceKeys.current?.let {
            lettersLayout.inputMethodChanged(lettersOf(it.uniqueName, keyboardPrefs.imKeyboards(), scheme, service.inPasswordField), currentKeyboardName)
                ?.takeIf { padSwitch.field == null && !kept }?.let(::showLayout)
        }
        switchLayout(if (padSwitch.field != null || kept) NumberKeyboard.Name else TextKeyboard.Name, remember = false)
        // after the layout, which switchLayout posts
        ContextCompat.getMainExecutor(context).execute(::updateAutoCaps)
    }

    override fun onSelectionUpdate(start: Int, end: Int) = updateAutoCaps()

    fun cursorMoved() {
        (currentKeyboard as? T9Keyboard)?.cursorMoved()
    }

    private fun updateAutoCaps() {
        val keyboard = currentKeyboard as? AutoCapsKeys ?: return
        if (composing || keyboard.capsLocked) return
        val inputType = service.currentInputEditorInfo?.inputType ?: return keyboard.applyAutoCaps(false)
        // a number's class has other bits there
        val asked = if (inputType and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT) inputType and CAP_FLAGS else 0
        val modes = if (english && autoCapsPref.getValue()) RustKeyRules.capsModes(fieldCapabilities, asked) else 0
        val wants = modes != 0 && (service.currentInputConnection?.getCursorCapsMode(modes) ?: 0) != 0
        keyboard.applyAutoCaps(wants)
    }

    private val keyboardPrefs = AppPrefs.getInstance().keyboard

    private var typingIm: String? = null
    private var typingField: String? = null

    private fun typingChanged() {
        val scenes = RustSceneTyping.scenes(typingIm, typingField)
        SceneEnvs.typing = scenes
    }

    private var standIn: StartInputMethod.Kept? = null

    /**
     * What to show for the input method [reported]: the host not up yet (a cold start; its placeholder has no name), the
     * one it starts in as last kept, till it reports its own.
     */
    fun standIn(reported: InputMethodEntry): InputMethodEntry {
        standIn = if (reported.uniqueName.isEmpty()) standIn ?: StartInputMethod.read() else null
        return standIn?.entry ?: reported
    }

    // its own scheme is not read before the host is up either
    private val scheme get() = standIn?.scheme ?: EngineState.shuangpinScheme

    // again at each field too: a 双拼 scheme changed since
    private fun keepStart() {
        if (standIn == null) fcitx.cached { StartInputMethod.keep(inputMethodEntryCached, enabledImeCached) }
    }

    override fun onImeUpdate(ime: InputMethodEntry) {
        spaceKeys.current = ime
        keepStart()
        typingIm = ime.uniqueName
        typingChanged()
        preedit.ui.syllables.owned = stripHidden()
        val letters = lettersOf(ime.uniqueName, keyboardPrefs.imKeyboards(), scheme, service.inPasswordField)
        // another input method while quick input stood in for the pad or a zhuyin keyboard: as that keyboard
        // would. The pad over another's letters stays, to come back at the end ([givesWay])
        val stoodIn = standingInFor
        val lent = stoodIn != null && givesWay(stoodIn, lettersWhenStoodIn, letters)
        if (lent) standingInFor = null
        val current = when {
            currentKeyboardName != TextKeyboard.Name || stoodIn == null -> currentKeyboardName
            lent -> lettersLayout.letters
            else -> stoodIn
        }
        val shown = lettersLayout.inputMethodChanged(letters, current)
        if (shown != null) showLayout(shown) else currentKeyboard?.let(spaceKeys::show)
        english = ime.uniqueName == InputMethodNames.KEYBOARD
        updateAutoCaps()
    }

    override fun onPunctuationUpdate(mapping: Map<String, String>) {
        currentKeyboard?.onPunctuationUpdate(mapping)
        side?.onPunctuationUpdate(mapping)
    }

    override fun onReturnKeyDrawableUpdate(appearance: ReturnKeyAppearance) {
        currentKeyboard?.onReturnDrawableUpdate(appearance)
    }

    override fun onAttached() {
        currentKeyboard?.let {
            it.keyActionListener = keyActionListener
            it.popupActionListener = popupActionListener
            it.onAttach()
        }
        // back from a panel: the letters came back with no case
        updateAutoCaps()
        notifyBarLayoutChanged()
    }

    override fun onDetached() {
        currentKeyboard?.let {
            it.onDetach()
            it.keyActionListener = null
            it.popupActionListener = null
        }
        popup.dismissAll()
    }

    // Call this when
    // 1) the keyboard window was newly attached
    // 2) currently keyboard window is attached and switchLayout was used
    private fun notifyBarLayoutChanged() {
        bar.onKeyboardLayoutSwitched(NumberPad.shownBy(currentKeyboardName) != null)
    }
}

private class Frame(context: Context) : FrameLayout(context) {
    init {
        id = R.id.keyboard_view
    }

    var fingerDown = false
        private set

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) fingerDown = true
        val taken = super.dispatchTouchEvent(ev)
        when (ev.actionMasked) {
            // one no key takes is not told its lift
            MotionEvent.ACTION_DOWN -> if (!taken) fingerDown = false
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> fingerDown = false
        }
        return taken
    }
}

internal fun syllablesOwned(owns: Boolean, showsStrip: Boolean): Boolean = owns || !showsStrip

internal fun keyboardMakers(contextOf: () -> Context, themeOf: () -> Theme): Map<String, (String?) -> BaseKeyboard> {
    fun nineKeys(english: Boolean, custom: String?, forTable: Boolean = false): T9Keyboard {
        val keyboard = AppPrefs.getInstance().keyboard
        return T9Keyboard(contextOf(), themeOf(), NineKeyLetters.parse(keyboard.t9Letters.getValue()), english = english, semicolon = false, forTable = forTable, custom = custom)
    }
    fun onTable(board: TableBoard, letters: NineKeyLetters, custom: String?) =
        GroupedKeyboard(contextOf(), themeOf(), letters, { Keyboard.tableTap(board, it) }, semicolon = false, typist = SceneGroups.Typist.TABLE, custom = custom)
    return mapOf(
        TextKeyboard.Name to { c: String? -> TextKeyboard(contextOf(), themeOf(), c) },
        TextKeyboard.NameLuan17 to { c: String? -> TextKeyboard(contextOf(), themeOf(), c, board = TextKeyboard.LUAN17) },
        T9Keyboard.Name to { c: String? -> nineKeys(english = false, c) },
        T9Keyboard.EnglishName to { c: String? -> nineKeys(english = true, c) },
        GroupedKeyboard.Name14 to { c: String? -> GroupedKeyboard(contextOf(), themeOf(), custom = c) },
        GroupedKeyboard.Name18 to { c: String? -> GroupedKeyboard(contextOf(), themeOf(), NineKeyLetters.G18, typist = SceneGroups.Typist.SHUANGPIN_SEMICOLON, custom = c) },
        GroupedKeyboard.Name18Plain to { c: String? -> GroupedKeyboard(contextOf(), themeOf(), NineKeyLetters.G18, semicolon = false, typist = SceneGroups.Typist.SHUANGPIN, custom = c) },
        GroupedKeyboard.NamePinyin18 to { c: String? ->
            GroupedKeyboard(contextOf(), themeOf(), NineKeyLetters.G18, Keyboard::pinyin18Key, semicolon = false, custom = c)
        },
        GroupedKeyboard.NameShuangpin14 to { c: String? -> GroupedKeyboard(contextOf(), themeOf(), NineKeyLetters.G14, Keyboard::shuangpin14Key, typist = SceneGroups.Typist.SHUANGPIN, custom = c) },
        T9Keyboard.ShuangpinName to { c: String? -> T9Keyboard(contextOf(), themeOf(), shuangpin = true, semicolon = true, custom = c) },
        T9Keyboard.ShuangpinPlainName to { c: String? -> T9Keyboard(contextOf(), themeOf(), shuangpin = true, semicolon = false, custom = c) },
        T9Keyboard.TableName to { c: String? -> nineKeys(english = false, c, forTable = true) },
        GroupedKeyboard.NameTable14 to { c: String? -> onTable(TableBoard.KEYS14, NineKeyLetters.G14, c) },
        GroupedKeyboard.NameTable18 to { c: String? -> onTable(TableBoard.KEYS18, NineKeyLetters.G18, c) },
        ZhuyinKeyboard.NameNine to { c: String? -> ZhuyinKeyboard(contextOf(), themeOf(), nine = true, custom = c) },
        ZhuyinKeyboard.NameFull to { c: String? -> ZhuyinKeyboard(contextOf(), themeOf(), nine = false, custom = c) },
        StrokeKeyboard.Name to { _: String? -> StrokeKeyboard(contextOf(), themeOf()) },
        NumberKeyboard.Name to { c: String? -> NumberKeyboard(contextOf(), themeOf(), c) },
    )
}

internal fun lettersOf(
    ime: String,
    chosen: ImKeyboards.Chosen = ImKeyboards.Chosen(),
    scheme: ShuangpinScheme = ShuangpinScheme.XIAOHE,
    password: Boolean = false,
): String = RustImKeyboards.shown(ime, chosen, scheme, password).let { KeyboardNames.of(nameOf(it.layout, scheme), it.custom) }

private fun customOf(name: String): String? = KeyboardNames.custom(name)?.substringBeforeLast('@')

/** The layout id of a letter keyboard by its name, the user's its own. */
internal fun boardOf(name: String): String = customOf(name) ?: when (KeyboardNames.base(name)) {
    T9Keyboard.Name, T9Keyboard.EnglishName, T9Keyboard.ShuangpinName, T9Keyboard.ShuangpinPlainName, T9Keyboard.TableName -> T9Keyboard.LAYOUT
    GroupedKeyboard.Name14, GroupedKeyboard.NameShuangpin14, GroupedKeyboard.NameTable14 -> "k14"
    GroupedKeyboard.Name18, GroupedKeyboard.Name18Plain, GroupedKeyboard.NamePinyin18, GroupedKeyboard.NameTable18 -> "k18"
    TextKeyboard.NameLuan17 -> TextKeyboard.LUAN17
    ZhuyinKeyboard.NameNine -> "zhuyin-nine"
    ZhuyinKeyboard.NameFull -> "zhuyin"
    StrokeKeyboard.Name -> "stroke"
    else -> KeyNames.QWERTY
}

internal fun nameOf(layout: ImKeyboards.Layout, scheme: ShuangpinScheme = ShuangpinScheme.XIAOHE): String = when (layout) {
    ImKeyboards.Layout.TEXT -> TextKeyboard.Name
    ImKeyboards.Layout.PINYIN14 -> GroupedKeyboard.Name14
    ImKeyboards.Layout.PINYIN18 -> GroupedKeyboard.NamePinyin18
    ImKeyboards.Layout.PINYIN_NINE -> T9Keyboard.Name
    ImKeyboards.Layout.SHUANGPIN18 -> if (scheme.types(';')) GroupedKeyboard.Name18 else GroupedKeyboard.Name18Plain
    ImKeyboards.Layout.SHUANGPIN14 -> GroupedKeyboard.NameShuangpin14
    ImKeyboards.Layout.SHUANGPIN_NINE -> if (scheme.types(';')) T9Keyboard.ShuangpinName else T9Keyboard.ShuangpinPlainName
    ImKeyboards.Layout.SHUANGPIN17 -> TextKeyboard.NameLuan17
    ImKeyboards.Layout.ZHUYIN_NINE -> ZhuyinKeyboard.NameNine
    ImKeyboards.Layout.ZHUYIN_FULL -> ZhuyinKeyboard.NameFull
    ImKeyboards.Layout.ENGLISH_NINE -> T9Keyboard.EnglishName
    ImKeyboards.Layout.STROKE -> StrokeKeyboard.Name
    ImKeyboards.Layout.TABLE18 -> GroupedKeyboard.NameTable18
    ImKeyboards.Layout.TABLE14 -> GroupedKeyboard.NameTable14
    ImKeyboards.Layout.TABLE_NINE -> T9Keyboard.TableName
}

/**
 * A layout announces a change only from the name it showed itself, and the user may have seen another
 * layout's: one being shown is told that one first, before it has a parent, as announceForAccessibility
 * says nothing then. Announced once, on the layout shown; never the one being left, nor a window's first.
 */
internal class SpaceKeyInputMethod {

    var current: InputMethodEntry? = null

    private var seen: InputMethodEntry? = null

    fun attach(keyboard: BaseKeyboard, adding: () -> Unit) {
        seen?.let(keyboard::onInputMethodUpdate)
        adding()
        show(keyboard)
    }

    fun show(keyboard: BaseKeyboard) {
        val ime = current ?: return
        keyboard.onInputMethodUpdate(ime)
        keyboard.inputMethodShown()
        if (keyboard !is NumberKeyboard) seen = ime
    }
}
