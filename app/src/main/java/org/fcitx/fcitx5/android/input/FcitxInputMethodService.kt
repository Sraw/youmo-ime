/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

import android.annotation.SuppressLint
import android.app.Dialog
import android.content.ClipData
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Color
import android.graphics.Rect
import android.hardware.input.InputManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.view.WindowManager
import android.view.inputmethod.CursorAnchorInfo
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.ExtractedTextRequest
import android.view.inputmethod.InlineSuggestionsRequest
import android.view.inputmethod.InlineSuggestionsResponse
import android.view.inputmethod.InputConnection
import android.widget.FrameLayout
import android.widget.Toast
import androidx.annotation.Keep
import androidx.annotation.RequiresApi
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import androidx.core.content.ContextCompat
import androidx.core.view.updateLayoutParams
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.consumeEach
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CapabilityFlag
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.RustEngineSetup
import org.fcitx.fcitx5.android.core.ScancodeMapping
import org.fcitx.fcitx5.android.core.SubtypeManager
import org.fcitx.fcitx5.android.core.TextFormatFlag
import org.fcitx.fcitx5.android.core.fromKeyEvent
import org.fcitx.fcitx5.android.core.keyCode
import org.fcitx.fcitx5.android.core.metaStateOf
import org.fcitx.fcitx5.android.core.plus
import org.fcitx.fcitx5.android.core.toSpannedString
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceProvider
import org.fcitx.fcitx5.android.data.punctuation.PunctuationStartKeys
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.rs.RustAddressLearning
import org.fcitx.fcitx5.android.engine.rs.RustBackspaceHold
import org.fcitx.fcitx5.android.engine.rs.RustLastCommit
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.rs.RustEditing
import org.fcitx.fcitx5.android.engine.rs.RustClearedText
import org.fcitx.fcitx5.android.engine.rs.RustKeyRules
import org.fcitx.fcitx5.android.engine.rs.RustLineRush
import org.fcitx.fcitx5.android.engine.rs.RustResizeKept
import org.fcitx.fcitx5.android.engine.rs.RustStickyNumbers
import org.fcitx.fcitx5.android.engine.rs.RustTakenKey
import org.fcitx.fcitx5.android.engine.rs.RustVoiceAsk
import org.fcitx.fcitx5.android.engine.rs.RustWordBefore
import org.fcitx.fcitx5.android.engine.rs.TouchLibrary
import org.fcitx.fcitx5.android.host.InputMethodEntries
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ui.idle.InlineSuggestionsUi
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.KeyCodes
import org.fcitx.fcitx5.android.host.SwitchReason
import org.fcitx.fcitx5.android.input.address.AddressStore
import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.editing.CodePoints
import org.fcitx.fcitx5.android.input.editing.FieldWritten
import org.fcitx.fcitx5.android.input.editing.EditorKeyPolicy
import org.fcitx.fcitx5.android.input.editing.ForwardedKeys
import org.fcitx.fcitx5.android.input.editing.InputConnectionEditor
import org.fcitx.fcitx5.android.input.editing.KeyEventRelay
import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.editing.WatchedEditor
import org.fcitx.fcitx5.android.input.editing.toEditorTraits
import org.fcitx.fcitx5.android.input.handwriting.InkKeys
import org.fcitx.fcitx5.android.input.keyboard.AddressKeys
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor
import org.fcitx.fcitx5.android.input.keyboard.PendingInputPolicy
import org.fcitx.fcitx5.android.input.keyboard.StartInputMethod
import org.fcitx.fcitx5.android.input.keyboard.SwipeSelection
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneTrace
import org.fcitx.fcitx5.android.input.keyboard.keyboardCompact
import org.fcitx.fcitx5.android.input.learning.UndoChip
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.voice.VoiceAsking
import org.fcitx.fcitx5.android.input.voice.VoiceCommit
import org.fcitx.fcitx5.android.input.voice.VoicePermissionActivity
import org.fcitx.fcitx5.android.input.voice.VoiceTaken
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.scene.engine.section
import org.fcitx.fcitx5.android.utils.KeyboardPages
import org.fcitx.fcitx5.android.utils.alpha
import org.fcitx.fcitx5.android.utils.forceShowSelf
import org.fcitx.fcitx5.android.utils.inputMethodManager
import org.fcitx.fcitx5.android.utils.isClassNull
import org.fcitx.fcitx5.android.utils.isTypeNull
import org.fcitx.fcitx5.android.utils.monitorCursorAnchor
import org.fcitx.fcitx5.android.utils.styledColorOrDefault
import org.fcitx.fcitx5.android.utils.styledFloat
import org.fcitx.fcitx5.android.utils.toast
import org.fcitx.fcitx5.android.utils.windowManager
import timber.log.Timber

class FcitxInputMethodService : LifecycleInputMethodService() {

    private lateinit var fcitx: HostConnection

    private var jobs = Channel<Job>(capacity = Channel.UNLIMITED)

    private val keyEventRelay = KeyEventRelay { currentInputConnection }

    private lateinit var pkgNameCache: PackageNameCache

    private lateinit var decorView: View
    private lateinit var contentView: FrameLayout
    private var inputView: InputView? = null

    /** A panel is open in 悬浮语音键盘's stead: it comes back as the panel closes. */
    val overVoiceBoard get() = inputView?.voiceBoard?.aside == true
    private var candidatesView: CandidatesView? = null

    private val navbarMgr = NavigationBarManager { inputView?.voiceBoard?.shown == true }

    // a keyboard unplugged: on a device reporting a built-in keyboard the configuration stays the same
    @VisibleForTesting
    internal val inputDeviceListener = object : InputManager.InputDeviceListener {
        override fun onInputDeviceAdded(deviceId: Int) = Unit
        override fun onInputDeviceChanged(deviceId: Int) = Unit
        override fun onInputDeviceRemoved(deviceId: Int) {
            Timber.d("onInputDeviceRemoved: deviceId=$deviceId")
            inputDeviceMgr.onDeviceRemoved(deviceId)
        }
    }
    private val inputDeviceMgr: InputDeviceManager = InputDeviceManager { isVirtualKeyboard ->
        tellWhichCandidates(isVirtualKeyboard)
        // the same field keeps its floating cursor and drag
        if (!isVirtualKeyboard && cursorField !== startedWith) forgetCursor()
        val pet = isVirtualKeyboard && inputView?.abovePet?.followsCursor == true
        val monitoring = currentInputConnection?.monitorCursorAnchor(!isVirtualKeyboard || pet, insertionOnly = pet) == true
        // a field that reports no cursor gets the corner, not the last field's anchor
        if (!isVirtualKeyboard && !monitoring) anchorToCorner()
        if (isVirtualKeyboard) {
            hideStatusIcon()
        } else {
            showStatusIcon(StatusIconMapping.fromEntry(fcitx.cached { inputMethodEntryCached }))
        }
        window.window?.let {
            navbarMgr.evaluate(it, isVirtualKeyboard)
        }
        if (isVirtualKeyboard) {
            if (inputViewStarted) currentInputEditorInfo?.let { inputView?.startInput(it, capabilityFlags) }
        } else {
            // to the user the keys went as if hidden, without onFinishInputView
            inputView?.keyboardHidden()
        }
    }

    /** The bar's list or the floating window's page: the host sends one, and a service or host made anew does not know the other's. */
    private fun tellWhichCandidates(isVirtualKeyboard: Boolean) {
        postFcitxJob { setCandidatePagingMode(if (isVirtualKeyboard) 0 else 1) }
    }

    /** Where 🌐 and the other ways to the next input method go; a password field has its own. */
    val quickSwitch get() = passwordSwitch ?: InputMethodQuickSwitch.shared

    @Volatile
    private var passwordSwitch: InputMethodQuickSwitch? = null

    // a password its app shows now, on what was chosen in it hidden: told to the host as the password it is
    @Volatile
    private var passwordShown = false

    // a password field's, its English or one chosen there, is that field's alone: the ways back stay other fields'
    private fun tellSwitches(im: String) {
        if (!capabilityFlags.has(CapabilityFlag.Password) && !passwordShown) {
            hardwareKeyboard.inputMethodChanged(im)
            quickSwitch.changed(im)
            return
        }
        hardwareKeyboard.fieldStarted()
        InputMethodQuickSwitch.shared.fieldPut(im)
        passwordSwitch?.changed(im)
    }

    /** [flags] with whether the password field goes on in them, and the field's own [passwordSwitch] made or let go. */
    private fun passwordStarts(flags: CapabilityFlags, goesOn: Boolean): CapabilityFlags {
        // on its English, with nothing chosen, one shown is on what other fields are, as one never hidden
        passwordShown = goesOn && !flags.choosesInPassword &&
            (passwordShown || fcitx.cached { inputMethodEntryCached }.uniqueName != InputMethodCatalog.ENGLISH)
        if (goesOn && (flags.choosesInPassword || passwordShown)) {
            return CapabilityFlags(flags.flags + CapabilityFlag.Password + CapabilityFlag.SameField)
        }
        passwordSwitch = if (flags.choosesInPassword) InputMethodQuickSwitch.shared.forPassword() else null
        return flags
    }

    /** What the field can switch to: the enabled ones, and in a password the English it opens in though not enabled. */
    fun switchable(enabled: Array<InputMethodEntry>): Array<InputMethodEntry> =
        if (passwordSwitch == null || enabled.any { it.uniqueName == InputMethodCatalog.ENGLISH }) enabled
        else enabled + InputMethodEntries.of(InputMethodCatalog.ENGLISH)

    private val hardwareKeyboard = HardwareKeyboard(
        post = { postFcitxJob(it) },
        inTextField = { currentInputEditorInfo?.isTypeNull() == false },
        shortcutsOn = { switchShortcuts },
        quickSwitch = { quickSwitch },
        switchable = ::switchable,
    )

    /** 中英切换, with the hardware Shift's own memory of the Chinese one left. */
    fun switchLanguage() = hardwareKeyboard.switchLanguage { from ->
        val said = if (from == InputMethodCatalog.ENGLISH) R.string.no_chinese_added else R.string.no_english_added
        ContextCompat.getMainExecutor(this).execute { say(said) }
    }

    // true from onStartInputView to onFinishInputView: a touch keyboard brought back meanwhile is started here
    private var inputViewStarted = false

    private var capabilityFlags = CapabilityFlags.DefaultFlags

    fun boardPlaced(placement: Set<String>) {
        window.window?.let { navbarMgr.place(it, placement) }
    }

    /** 悬浮语音键盘 came or went: what is under the bar is the app, or the keys. */
    fun voiceBoardChanged() {
        window.window?.let { navbarMgr.evaluate(it, inputDeviceMgr.isVirtualKeyboard) }
    }

    /** The system may paint the bar under the keys itself (NavbarTint.systemPaints): told what they end on. */
    fun navbarPicture(theme: Theme, bottom: Int?) {
        window.window?.let { navbarMgr.picture(it, theme, bottom) }
    }

    /**
     * Said above the keyboard, not as a toast: Android 13 drops an IME's toasts while its app may not
     * post notifications.
     */
    fun say(@StringRes id: Int) {
        say(getString(id))
    }

    /**
     * With no keyboard shown, a toast if [toast] and [undo] lapses. Returns whether it was said on the keyboard.
     */
    fun say(message: String, undo: UndoChip.Undo? = null, steady: Boolean = false, toast: Boolean = true, ms: Long? = null): Boolean {
        // the view shown, not the device mode's: a key typed with ⋯ open flips that mode
        val view = inputView?.takeIf { it.isShown } ?: candidatesView?.takeIf { it.isShown }
        val length = if (steady) Toast.LENGTH_LONG else Toast.LENGTH_SHORT
        return when {
            view == null -> {
                if (toast) toast(message, length)
                undo?.lapsed?.invoke()
                false
            }
            !view.say(message, undo, steady = steady, ms = ms) -> {
                if (toast) toast(message, length)
                false
            }
            else -> true
        }
    }

    // its views still count as shown (View.isShown)
    private var windowHidden = false

    private val engineSayer = object : EngineNotices.Sayer {
        override fun say(message: String, steady: Boolean) = say(message, steady, null)
        override fun say(message: String, steady: Boolean, ms: Long?) =
            !windowHidden && this@FcitxInputMethodService.say(message, steady = steady, toast = false, ms = ms)
    }

    val inPasswordField get() = fieldPolicy.password

    val inSensitiveField get() = capabilityFlags.hasAny(CapabilityFlag.PasswordOrSensitive)

    /** Read on the main thread at key press: by the time fcitx handles it another field may have started. */
    val inAddressField: Boolean
        get() = currentInputEditorInfo?.let { RustKeyRules.addressKeys(it.toEditorTraits()) != AddressKeys.NONE } == true

    private val fieldEditor = WatchedEditor(InputConnectionEditor { currentInputConnection }) { clearedText.edited() }

    private val mainThreadChecked: () -> Unit = if (BuildConfig.DEBUG) ({
        if (Looper.myLooper() != Looper.getMainLooper()) {
            // logged rather than thrown: a debug build is also someone's daily keyboard
            Timber.e(IllegalStateException("the field's or a touch's code used off the main thread"))
        }
    }) else ({})

    private val editingSession = RustEditing(fieldEditor, mainThreadChecked)

    @get:VisibleForTesting
    internal val keptShown: String? get() = editingSession.kept.shown

    private val selection get() = editingSession.selection

    private var codePlaceTold = false

    /**
     * The views hear of a change through their codePlaceChanged: they take panel events apart from the
     * service and may have drawn before the service wrote it.
     */
    val codeInFieldNow: Boolean get() = editingSession.codeInField

    fun forStrip(panel: HostEvent.InputPanel): HostEvent.InputPanel {
        // Compose and Flutter draw no background in their fields: a syllable listed alone is seen on the strip too
        val hidden = panel.code && codeInFieldNow && panel.syllableListed < 0
        val drawn = if (hidden) panel.copy(preedit = FormattedText.Empty) else panel
        val line = keptLine ?: return drawn
        // first, for the row to tell a tap on it (CodeRowUi.notice)
        val aux = drawn.auxDown
        if (aux.isEmpty()) return drawn.copy(auxDown = FormattedText(arrayOf(line), intArrayOf(0), -1))
        val head = "$line  "
        val cursor = if (aux.cursor < 0) -1 else head.length + aux.cursor
        return drawn.copy(auxDown = FormattedText(arrayOf(head) + aux.strings, intArrayOf(0) + aux.flags, cursor))
    }

    val keptLine: String? get() = editingSession.kept.shown?.let { getString(R.string.commit_kept, it) }

    fun writeKept() {
        editingSession.kept.write(started = startedWith != null)
    }

    // on the commit clock, set to uptime in onCreate
    private val keptWake = MainWake({ editingSession.kept.wakeAt }) { editingSession.kept.tick(it, started = startedWith != null) }

    /**
     * The row is no focus a screen reader follows. The deprecated announce is kept: a live region
     * would speak every code as it is typed.
     */
    @Suppress("DEPRECATION")
    internal fun announce(line: String) {
        listOfNotNull(inputView, candidatesView).firstOrNull { it.isAttachedToWindow && it.isShown }?.announceForAccessibility(line)
    }

    private fun syncCodePlace() {
        val now = codeInFieldNow
        if (now == codePlaceTold) return
        codePlaceTold = now
        inputView?.codePlaceChanged()
        candidatesView?.codePlaceChanged()
    }

    private var placedPanel = HostEvent.InputPanel.EMPTY

    /** The code as the field shows it: underlined, and the syllable listed alone marked as the row marks it. */
    private fun inFieldCode(panel: HostEvent.InputPanel): FormattedText {
        val code = panel.codeSyllables.getOrNull(panel.syllableListed)?.let(panel.preedit::highlighted) ?: panel.preedit
        return code.copy(flags = IntArray(code.flags.size) { code.flags[it] or TextFormatFlag.Underline.flag })
    }

    /** A write the field would not take floats the code from then on. */
    private fun placeCode(panel: HostEvent.InputPanel) {
        placedPanel = panel
        editingSession.placeCode(
            inFieldCode(panel).takeIf { panel.code },
            inField = ThemeManager.prefs.codeRow.getValue() == CodeRowStyle.InField,
        ) { it.toSpannedString(highlightColor) }
        syncCodePlace()
    }

    // set on the main thread, read on fcitx's (commitOverEngine); on a screen turn input restarts with
    // this same object
    @Volatile
    private var startedWith: EditorInfo? = null

    // a Backspace's deletion is in the field by its cursor report, not by a read right after its key event
    private var sumAfterBackspace = false

    // a held ⌫ repeats every 50 ms: the field, read over binder, is read once after the last
    private var sumHeld = false
    private var backspacedAt = NEVER
    private var sumLater: Job? = null

    /** The bar's marks after the nine keys' 1; anything written ends them, so each is offered after its commit. */
    val markOffers = MarkOffers(
        show = { inputView?.handleFcitxEvent(fcitx.cached { candidatesCached }) },
        put = { text, replacing, marks ->
            inputView?.cursorMoved()
            commitOverEngine(text, replacing, typed = true, marks = marks)
        },
    )

    private fun forgetSum() {
        markOffers.end()
        sumAfterBackspace = false
        backspacedAt = NEVER
        sumLater?.cancel()
    }

    // kept through onFinishInput: CommitCheck keeps this field's drops
    private var commitsField: EditorInfo? = null

    // a field that says it is another (app, id, type, name or hint) is not offered the drops; WebView
    // fields tell nothing apart, so there they stay
    private fun commitsStartIn(attribute: EditorInfo, sensitive: Boolean) {
        // the same field restarted (restartInput): a waiting commit is not judged by what a read finds there
        if (commitsField?.fieldIdentity() != attribute.fieldIdentity()) editingSession.commits.forget() else editingSession.commits.moved()
        commitsField = attribute
        // a terminal sends what it takes on and clears its buffer in the same call: it reads back as if dropped
        editingSession.commits.on = !sensitive && !CapabilityFlags.isPassword(attribute) && !attribute.isClassNull()
    }

    val startedField: EditorInfo? get() = startedWith

    // here, not in the keyboard window: replacing the input view (a turn, floating, a theme) keeps the lock
    val sticky = RustStickyNumbers()

    /** The field the keys last started in; [startedWith] already holds the next one when they start. */
    var stickyInfo: EditorInfo? = null

    /** onStartInputView's, for the keys starting in it. */
    var restartingInput = false
        private set

    // as [staysInField]
    private var stayedInField = false

    /** The field restarted in place, not a web page's or a Compose screen's next one, which is a restart too. */
    val restartedInPlace get() = restartingInput && stayedInField

    val clearedText = RustClearedText()

    fun quiet(on: Boolean) = fieldEditor.quiet(on)

    private var cursorField: EditorInfo? = null


    val currentInputSelection: CursorRange
        get() = selection.latest


    private var highlightColor: Int = DefaultHighlightColor

    private val prefs = AppPrefs.getInstance()
    private val autoPairs by prefs.keyboard.autoPairs
    private val enterSends by prefs.keyboard.enterSends
    private val switchShortcuts by prefs.candidates.switchShortcuts

    private val fieldWritten get() = editingSession.written

    private val fieldPolicy get() = editingSession.policy

    // onFinishInputView's focus out dropped the engine's context; no onStartInput since
    private var contextDropped = false

    // read by the keyboards alone: they are remade, the rest of the view kept (InputView.remakeKeyboards)
    private val remakeKeyboardsPrefs: Array<ManagedPreference<*>> = arrayOf(
        prefs.keyboard.t9Letters,
        prefs.keyboard.pinyinKeyboard,
        prefs.keyboard.shuangpinKeyboard,
        prefs.keyboard.englishKeyboard,
        prefs.keyboard.pinyinKeyboardLayout,
        prefs.keyboard.shuangpinKeyboardLayout,
        prefs.keyboard.englishKeyboardLayout,
        prefs.keyboard.tableKeyboardLayout,
        *prefs.keyboard.eachTableKeyboard.values.toTypedArray(),
        *prefs.keyboard.eachTableKeyboardLayout.values.toTypedArray(),
        // the symbol panel's layout is read as it opens, not here
        prefs.keyboard.numberKeyboardLayout,
        prefs.keyboard.swipeUpPosition,
        prefs.keyboard.swipeDownPosition,
        prefs.keyboard.swipeLeftPosition,
        prefs.keyboard.swipeRightPosition,
        prefs.keyboard.letterCase,
    )

    private val recreateInputViewPrefs: Array<ManagedPreference<*>> = arrayOf(
        prefs.advanced.disableAnimation,
        ThemeManager.prefs.petAbove,
    )

    private val keyboardHeightPrefs = with(prefs.keyboard) {
        listOf(keyboardHeightPercent, keyboardHeightPercentLandscape, keyboardHeightFollowTheme)
    }

    // made under PackGateView without it: remade when that changes
    private var textBuilt = false

    private var voiceBuilt = false

    private fun replaceInputView(theme: Theme, start: Boolean = false): InputView = SceneTrace.section("replaceInputView") {
        compactBuilt = keyboardCompact()
        screenBuilt = KeyboardArea.screen(this).also { styleBuilt = KeyboardStyles.of(it).floating to KeyboardStyles.madeWith(it) }
        readingBuilt = EngineState.candidateReading.value
        val newInputView = SceneTrace.section("new InputView") { InputView(this, fcitx, theme) }
        val text = PackStore.status(PackKind.TEXT)
        textBuilt = text is PackStatus.Ready
        voiceBuilt = PackStore.ready(PackKind.VOICE)
        // the library not loading is no pack to import: the bar says the engine failed and the keys go to the app
        if (!textBuilt && !PackStore.unloaded) newInputView.overKeys(PackGateView(this, theme, text), underBar = false)
        // end the hold first: detaching sends it a cancel that would drop what was heard
        endVoiceHold()
        SceneTrace.section("setInputView") {
            setInputView(newInputView)
            inputDeviceMgr.setInputView(newInputView)
        }
        inputView = newInputView
        // rebuilt in a started field (floating toggled): start it as onStartInputView would. Not when
        // onStartInputView follows: twice would start input twice
        if (start && inputViewStarted && inputDeviceMgr.isVirtualKeyboard) {
            currentInputEditorInfo?.let { SceneTrace.section("startInput") { newInputView.startInput(it, capabilityFlags) } }
        }
        newInputView
    }

    private fun endVoiceHold() {
        inputView?.hold?.inputEnded(BaseInputView.Hold.InputEnd.REMADE)
    }

    private fun replaceCandidateView(theme: Theme): CandidatesView = SceneTrace.section("replaceCandidateView") {
        val newCandidatesView = CandidatesView(this, fcitx, theme)
        contentView.removeView(candidatesView)
        contentView.addView(newCandidatesView)
        inputDeviceMgr.setCandidatesView(newCandidatesView)
        candidatesView = newCandidatesView
        placeCandidates()
        newCandidatesView
    }

    private fun replaceInputViews(theme: Theme, start: Boolean = false) {
        navbarMgr.evaluate(window.window!!, inputDeviceMgr.isVirtualKeyboard)
        replaceInputView(theme, start)
        replaceCandidateView(theme)
    }

    private fun rebuilding(why: ViewRebuild) {
        if (why.endsComposition) SceneTrace.section("endComposition") { endComposition() }
    }

    /**
     * The engine reset (focusOutIn) dropped its context and no input restarts, so it is told again
     * here, after the reset in fcitx's queue. Two rebuilds in a row (dark mode) still end with a tell.
     */
    private fun endComposition() {
        if (!currentInputStarted) {
            postFcitxJob { reset() }
            return
        }
        // with ClientUnfocusCommit fcitx drops its client preedit on focus out, so the session commits it.
        // Voice's tail is taken away instead: the old view's end types it once
        editingSession.leaveComposition()
        syncCodePlace()
        val field = fieldRun
        postFcitxJob { focusOut(field) { focusOutIn() } }
        if (currentInputEditorInfo?.isTypeNull() == false) tellContext()
    }

    fun dropPredictions() {
        if (markOffers.end()) return
        postFcitxJob { dropPredictions() }
    }

    /**
     * After fcitx restarts under the app (a pack imported, [HostDaemon.restarts]), redo what onBindInput and onStartInput did:
     * without the focus the space reads （不可用） till another app. Queued until the new fcitx is ready.
     */
    private fun refocus() {
        tellWhichCandidates(inputDeviceMgr.isVirtualKeyboard)
        val binding = currentInputBinding ?: return
        val uid = binding.uid
        val pkgName = pkgNameCache.forUid(uid)
        val info = currentInputEditorInfo
        val started = currentInputStarted && info != null
        val field = info != null && started && !info.isTypeNull()
        val flags = capabilityFlags
        // the new one knows of no choice
        if (passwordShown) passwordStarts(flags, goesOn = false)
        postFcitxJob {
            activate(uid, pkgName)
            if (started) setCapFlags(flags)
            if (field) focus(true)
        }
        if (field) tellContext()
    }

    internal var screenBuilt: KeyboardArea.Screen? = null
        private set
    // floating or not, and what splits
    private var styleBuilt: Pair<Boolean, String?>? = null

    internal var focusAfterStyleRebuild: ToolbarButton? = null

    @Keep
    private val keyboardStyleListener = ManagedPreference.OnChangeListener<String> { key, _ ->
        val landscape = screenBuilt?.landscape ?: return@OnChangeListener
        val built = styleBuilt ?: return@OnChangeListener
        if (key != KeyboardStyles.styleKey(landscape).key && key != ThemeManager.prefs.boardStyles.key) return@OnChangeListener
        val screen = KeyboardArea.screen(this)
        if (screen.landscape != landscape) return@OnChangeListener
        if (KeyboardStyles.of(screen).floating to KeyboardStyles.madeWith(screen) == built) return@OnChangeListener
        rebuilding(ViewRebuild.STYLE)
        replaceInputViews(ThemeManager.activeTheme, start = true)
        focusAfterStyleRebuild?.let { inputView?.kawaiiBar?.focusForTalkBack(it) }
    }

    @Keep
    private val recreateInputViewListener = ManagedPreference.OnChangeListener<Any> { _, _ ->
        rebuilding(ViewRebuild.SETTING)
        replaceInputView(ThemeManager.activeTheme, start = true)
    }

    @Keep
    private val remakeKeyboardsListener = ManagedPreference.OnChangeListener<Any> { _, _ ->
        val view = inputView ?: return@OnChangeListener
        rebuilding(ViewRebuild.SETTING)
        SceneTrace.section("remakeKeyboards") {
            val started = inputViewStarted && inputDeviceMgr.isVirtualKeyboard
            view.remakeKeyboards(if (started) currentInputEditorInfo else null, capabilityFlags)
        }
    }

    private var compactBuilt = keyboardCompact()

    private var readingBuilt = EngineState.candidateReading.value

    // 紧凑 in or out remakes the keys; another level only resizes. A level sets both numbers in one edit
    @Keep
    private val keyboardHeightListener = ManagedPreference.OnChangeListener<Any> { _, _ ->
        val compact = keyboardCompact()
        if (compact == compactBuilt) return@OnChangeListener
        rebuilding(ViewRebuild.SETTING)
        replaceInputView(ThemeManager.activeTheme, start = true)
    }

    private val watchedPrefs: List<Pair<ManagedPreference<*>, ManagedPreference.OnChangeListener<Any>>> =
        recreateInputViewPrefs.map { it to recreateInputViewListener } + remakeKeyboardsPrefs.map { it to remakeKeyboardsListener } +
            keyboardHeightPrefs.map { it to keyboardHeightListener }
    private val keyboardStylePrefs = with(ThemeManager.prefs) { listOf(keyboardStylePortrait, keyboardStyleLandscape, boardStyles) }

    @Keep
    private val recreateCandidatesViewListener = ManagedPreferenceProvider.OnChangeListener {
        rebuilding(ViewRebuild.SETTING)
        replaceCandidateView(ThemeManager.activeTheme)
    }

    @Keep
    private val onThemeChangeListener = ThemeManager.OnThemeChangeListener {
        rebuilding(ViewRebuild.SETTING)
        replaceInputViews(it, start = true)
    }

    /**
     * Unlike `fcitx.runOnReady`/`launchOnReady`, where the next operation may start while one is
     * suspended, jobs posted here run strictly in order.
     */
    fun postFcitxJob(block: suspend HostApi.() -> Unit): Job {
        val job = fcitx.lifecycleScope.launch(start = CoroutineStart.LAZY) {
            // the host's scope has no handler: a door that throws (no engine) would end the process
            try {
                fcitx.runOnReady(block)
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.e(e, "a job posted to the host threw: dropped")
            }
        }
        jobs.trySend(job)
        return job
    }

    override fun onCreate() {
        BoardLog.opened = boardOpened
        editingSession.codeFellBack = ::syncCodePlace
        editingSession.keptWake = keptWake::rewake
        editingSession.keptChanged = {
            inputView?.codePlaceChanged()
            candidatesView?.codePlaceChanged()
            keptLine?.let(::announce)
        }
        editingSession.commits.clock = SystemClock::uptimeMillis
        editingSession.panicked = RustEngineSetup::countPanic
        TouchLibrary.onPanic = RustEngineSetup::countPanic
        TouchLibrary.checkThread = mainThreadChecked
        EngineNotices.sayer = engineSayer
        localeResources?.pickedChanged()
        PunctuationStartKeys.preload(this)
        StartInputMethod.open(this)
        // listed off the main thread: an input start (KeyboardPicker.offers) reads no file
        CustomKeyboards.relist()
        fcitx = HostDaemon.connect(javaClass.name)
        lifecycleScope.launch {
            jobs.consumeEach { it.join() }
        }
        tellWhichCandidates(inputDeviceMgr.isVirtualKeyboard)
        lifecycleScope.launch {
            fcitx.cached { eventFlow }.collect {
                handleFcitxEvent(it)
            }
        }
        // 候选词注音 is set on the fcitx thread; the bar's height follows it. Compared with the style the view was
        // made with, not the flow's first value: the engine's first configure sets the kept style
        lifecycleScope.launch {
            EngineState.candidateReading.collect {
                if (inputView == null || it == readingBuilt) return@collect
                rebuilding(ViewRebuild.READING)
                replaceInputView(ThemeManager.activeTheme, start = true)
            }
        }
        lifecycleScope.launch { followTableBoard() }
        lifecycleScope.launch {
            HostDaemon.restarts.drop(1).collect { refocus() }
        }
        lifecycleScope.launch {
            var generation = PackStore.state.value.generation
            PackStore.state.collect {
                if (it.generation != generation) {
                    generation = it.generation
                    refocus()
                }
                if (inputView == null || (it.ready(PackKind.TEXT) == textBuilt && it.ready(PackKind.VOICE) == voiceBuilt)) return@collect
                rebuilding(ViewRebuild.SETTING)
                replaceInputView(ThemeManager.activeTheme, start = true)
            }
        }
        pkgNameCache = PackageNameCache(this)
        getSystemService(InputManager::class.java).registerInputDeviceListener(inputDeviceListener, null)
        watchedPrefs.forEach { (pref, listener) -> pref.registerOnChangeListener(listener) }
        keyboardStylePrefs.forEach { it.registerOnChangeListener(keyboardStyleListener) }
        prefs.candidates.registerOnChangeListener(recreateCandidatesViewListener)
        ThemeManager.addOnChangedListener(onThemeChangeListener)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            lifecycleScope.launch(Dispatchers.Default) {
                // best-effort: a system-server error here would otherwise crash the keyboard at every start
                runCatching { SubtypeManager.clearAdded(inputMethodManager) }
                    .onSuccess { if (it) Timber.i("an older version's subtypes cleared") }
                    .onFailure { Timber.w(it, "an older version's subtypes not cleared") }
            }
        }
        super.onCreate()
        window.window!!.let {
            // below API 35 the system paints this colour over the window's part under a cutout or a status bar: by default
            // the input method theme's light one, a strip over a dark app
            @Suppress("DEPRECATION")
            it.statusBarColor = Color.TRANSPARENT
            it.isStatusBarContrastEnforced = false
        }
        decorView = window.window!!.decorView
        contentView = decorView.findViewById(android.R.id.content)
        contentView.addOnLayoutChangeListener { v, left, top, right, bottom, wasLeft, wasTop, wasRight, wasBottom ->
            // turned, folded or split mid-typing: after the pass, which may show a window of its own
            if (right - left != wasRight - wasLeft || bottom - top != wasBottom - wasTop) v.post(::placeCandidates)
        }
        // the system's configuration, as onConfigurationChanged gets it, not the app-language one
        lastKnownConfig = Configuration(super.getResources().configuration)
        placeByCutout(lastKnownConfig)
    }

    // the table's 拼, names and marks are its session's for the keyboard shown, not asked of the engine till a key
    private suspend fun followTableBoard(): Nothing = EngineState.tableBoardState.collect { postFcitxJob { tableShown() } }

    /**
     * The window's default cutout mode keeps it out of a cutout beside the keys, leaving a strip of the app there. Upright
     * the default stays: over an app that hides the status bar the window would start under the cutout.
     */
    private fun placeByCutout(config: Configuration) {
        val window = window.window ?: return
        @Suppress("DEPRECATION")
        val cutout = windowManager.defaultDisplay.cutout
        // a display landscape at rest has its cutout beside the keys when held upright
        val beside = cutout != null && (cutout.safeInsetLeft > 0 || cutout.safeInsetRight > 0)
        val mode = when {
            config.orientation != Configuration.ORIENTATION_LANDSCAPE && !beside -> WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_DEFAULT
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            else -> WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        if (window.attributes.layoutInDisplayCutoutMode == mode) return
        window.attributes = window.attributes.apply { layoutInDisplayCutoutMode = mode }
    }

    private fun handleFcitxEvent(event: HostEvent) {
        BoardLog.sink?.reply(event)
        when (event) {
            is HostEvent.Commit -> handleCommit(event)
            is HostEvent.Key -> event.let event@{
                if (it.keyStates.virtual) {
                    if (it.sym != FcitxKeyMapping.FcitxKey_BackSpace) forgetSum() else markOffers.end()
                    when (it.sym) {
                        FcitxKeyMapping.FcitxKey_BackSpace -> handleBackspaceKey()
                        FcitxKeyMapping.FcitxKey_Return -> handleReturnKey()
                        FcitxKeyMapping.FcitxKey_Left -> handleArrowKey(EditorKeyPolicy.Direction.Left)
                        FcitxKeyMapping.FcitxKey_Right -> handleArrowKey(EditorKeyPolicy.Direction.Right)
                        FcitxKeyMapping.FcitxKey_Up -> sendLine(SpaceCursor.Line.Up, null)
                        FcitxKeyMapping.FcitxKey_Down -> sendLine(SpaceCursor.Line.Down, null)
                        // a layout's Esc the input method left: the app's key (Termux, vim), not U+001B typed
                        FcitxKeyMapping.FcitxKey_Escape -> sendDownUpKeyEvents(KeyEvent.KEYCODE_ESCAPE)
                        // a keyboard's own code handed back unhandled (no focused context): never text
                        else -> if (it.unicode > 0 && !KeyCodes.isInternal(it.unicode) && !KeyCodes.isControl(it.unicode)) {
                            commitTyped(Character.toString(it.unicode))
                        } else {
                            Timber.w("Unhandled Virtual KeyEvent: $it")
                        }
                    }
                } else {
                    // KeyEvent from physical keyboard (or input method engine forwardKey)
                    clearedText.edited()
                    if (keyEventRelay.replay(it.timestamp)) {
                        // fcitx hands back the up of every key it took: treating it as a move would forget every waiting
                        // commit on a hardware keyboard. An up that changes the field shows in its cursor report
                        if (!it.up) editingSession.commits.moved()
                        return@event
                    }
                    when (val action = ForwardedKeys.decide(it.keySym.keyCode, it.up, it.unicode)) {
                        is ForwardedKeys.Action.SendKey -> {
                            val eventTime = SystemClock.uptimeMillis()
                            if (action.up) {
                                sendUpKeyEvent(eventTime, action.keyCode, it.keyStates.metaStateOf(action.keyCode, up = true))
                            } else {
                                sendDownKeyEvent(eventTime, action.keyCode, it.keyStates.metaStateOf(action.keyCode, up = false))
                            }
                        }
                        is ForwardedKeys.Action.CommitChar -> commitText(action.text)
                        // not the event: its sym and unicode are the character, a password's too
                        ForwardedKeys.Action.Ignore -> Timber.d("Unhandled Fcitx KeyEvent: no key code, up=${it.up}")
                    }
                }
            }
            is HostEvent.ClientPreedit -> {
                updateComposingText(event.text)
            }
            is HostEvent.DeleteSurrounding -> {
                handleDeleteSurrounding(event.before, event.after)
            }
            is HostEvent.InputPanel -> {
                if (event.preedit.isNotEmpty()) clearedText.edited()
                placeCode(event)
            }
            is HostEvent.InputMethodChanged -> {
                val im = event.im
                tellSwitches(im)
                // the new session knows nothing of the field: told after fcitx's reset of it (Policy.inputMethodChanged). Not when
                // the same one is refocused (screen turn)
                if (fieldPolicy.inputMethodChanged(im)) {
                    clearedText.edited()
                    tellContext(started = true)
                }
                if (inputDeviceMgr.evaluateOnInputMethodActivate()) {
                    showStatusIcon(StatusIconMapping.fromEntry(event.entry))
                } else if (isInputViewShown) {
                    tellOrderChanged()
                }
            }
            is HostEvent.SwitchInputMethod -> {
                val reason = event.reason
                if (reason != SwitchReason.CapabilityChanged &&
                    reason != SwitchReason.Other
                ) {
                    if (inputDeviceMgr.evaluateOnInputMethodSwitch()) {
                        // show inputView for [CandidatesView] when input method switched by user
                        forceShowSelf()
                    }
                }
            }
            else -> {}
        }
    }

    private fun handleCommit(event: HostEvent.Commit) {
        val left = leaving
        // its field finished, no other started yet: nothing would take it
        if (left == null || left.from === fieldRun && startedWith != null) commitTyped(event.text, event.cursor)
        else if (!left.from.sensitive) left.text.append(event.text)
    }

    /**
     * One field, from its start to another's: its restarts are the same one. [nowhere]: a window with no text box, or a
     * terminal that says no more than one does, so nothing is offered there.
     */
    private class FieldRun(val sensitive: Boolean, val nowhere: Boolean = false) {
        var next: FieldRun? = null

        /** What another field did not take is gone by it. */
        val drops get() = sensitive && !nowhere
    }

    /** A focus out under way, asked for in [from]; [text]: what it put in after its field was left. */
    private class Leaving(val from: FieldRun) {
        val text = StringBuilder()
    }

    /** [saidAt]: the field that had started as a talk left it; null: written by hand. */
    private class Piece(val text: String, val saidAt: FieldRun?)

    /** What its field did not take before it was left. */
    private class Unwritten(var pieces: List<Piece>) {
        val text get() = pieces.joinToString("") { it.text }

        /** Its notice is up. */
        var offered = false

        /** No field since: the next one offers it. */
        var fieldless = false

        val over get() = !offered && SystemClock.elapsedRealtime() > until
        private val until = SystemClock.elapsedRealtime() + UNWRITTEN_KEPT_MS
    }

    private var fieldRun = FieldRun(sensitive = true)

    // set while a focus out runs: its commits are of the field it was asked for, which another may have replaced by now
    private var leaving: Leaving? = null

    // offered, or till the keyboard is shown or [UNWRITTEN_KEPT_MS] went by
    private var unwritten: Unwritten? = null

    /** [from]: the field as this was posted. */
    private suspend fun HostApi.focusOut(from: FieldRun, out: suspend HostApi.() -> Unit) {
        val left = Leaving(from)
        withContext(Dispatchers.Main) { leaving = left }
        try {
            out()
        } finally {
            // its events are handled on the main thread by then
            withContext(NonCancellable + Dispatchers.Main) {
                leaving = null
                if (left.text.isNotEmpty() && !fieldRun.drops) keepUnwritten(left.text.toString(), from) else offerUnwritten()
            }
        }
    }

    /** [from]: the field it was written in by hand; null: said. */
    private fun keepUnwritten(text: String, from: FieldRun? = null) {
        // after what waits or is offered already, but what was written goes ahead of what a talk left at the next start
        val waits = unwritten?.takeIf { !it.over }?.pieces.orEmpty()
        val ahead = if (from == null) -1 else waits.indexOfFirst { it.saidAt != null && it.saidAt === from.next }
        val at = if (ahead < 0) waits.size else ahead
        val left = Unwritten(waits.take(at) + Piece(text, fieldRun.takeIf { from == null }) + waits.drop(at))
        left.fieldless = startedWith == null || fieldRun.nowhere
        unwritten = left
        lifecycleScope.launch(Dispatchers.Main) {
            // once the new field's keyboard is up
            offerUnwritten()
            delay(UNWRITTEN_KEPT_MS)
            if (unwritten === left && !left.offered) unwritten = null
        }
    }

    /** A talk's text its field, not a [sensitive] one, could not take before another replaced it. */
    fun leftUnwritten(text: String, sensitive: Boolean) {
        if (sensitive || fieldRun.drops || text.isBlank()) return
        keepUnwritten(text)
    }

    // written only by the user's tap: the field now is another
    private fun offerUnwritten() {
        val left = unwritten ?: return
        // the timer stands still while the phone sleeps
        if (left.over) {
            unwritten = null
            return
        }
        // again, its own notice would lapse as the second takes its place, and a password no longer take it down
        if (windowHidden || left.fieldless || left.offered) return
        val insert = UndoChip.Undo(
            undo = {
                // more may be kept since, its own notice not up yet
                if (unwritten === left) unwritten = null else unwritten?.let { it.pieces -= left.pieces }
                commitOverEngine(left.text)
            },
            lapsed = {
                // put away by the old field's own commit, it is offered again as the focus out ends
                if (leaving != null) left.offered = false
                else if (unwritten === left && left.offered) unwritten = null
            },
            action = R.string.left_unwritten_insert,
        )
        val shown = if (left.text.length > UNWRITTEN_SHOWN) "…" + left.text.takeLast(UNWRITTEN_SHOWN).dropWhile { it.isLowSurrogate() } else left.text
        left.offered = say(getString(R.string.left_unwritten, shown), insert, toast = false, ms = UNWRITTEN_MS)
    }

    /** The keyboard goes, its notice with it: offered again as it comes back. */
    fun offerHides() {
        unwritten?.offered = false
    }

    private fun fieldRuns(sensitive: Boolean, nowhere: Boolean, sameField: Boolean) {
        if (!sameField) markOffers.end()
        if (!sameField || fieldRun.sensitive != sensitive || fieldRun.nowhere != nowhere) {
            fieldRun = FieldRun(sensitive, nowhere).also { fieldRun.next = it }
        }
        val left = unwritten ?: return
        if (!sensitive && !nowhere) {
            if (left.fieldless) {
                left.fieldless = false
                lifecycleScope.launch(Dispatchers.Main) { offerUnwritten() }
            }
            return
        }
        if (nowhere) {
            left.fieldless = true
            if (!left.offered) return
            left.offered = false
        } else {
            // never into a password, nor kept past one
            unwritten = null
        }
        inputView?.unsay()
        candidatesView?.unsay()
    }

    private fun handleDeleteSurrounding(before: Int, after: Int) {
        editingSession.deleteSurrounding(before, after, inCodePoints = true)
        fieldWritten.deleted(before)
    }

    private fun handleBackspaceKey() {
        val deleting = selection.latest
        val now = SystemClock.uptimeMillis()
        sumHeld = now - backspacedAt < SUM_HELD_MS
        sumLater?.cancel()
        backspacedAt = now
        sumAfterBackspace = deleting.isNotEmpty() || deleting.start > 0
        keepDeleted(deleting.isNotEmpty())
        fieldWritten.backspace(deleting.start, deleting.end)
        // the cursor report is predicted and tells the session nothing, so read now, as with no selection:
        // what it reads is the field once the selection is gone
        if (deleting.isNotEmpty()) tellContext(selected = false)
        fieldEditor.quietly {
            if (pairing) backspacePair()
            if (!editingSession.backspace(currentInputEditorInfo.toEditorTraits(packageName))) {
                sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
            }
        }
    }

    /**
     * Not in a field kept from learning, nor one taking key events alone (a terminal), whose text is
     * not what it shows.
     */
    private fun keepDeleted(selection: Boolean) {
        val field = startedWith ?: return
        if (inSensitiveField || currentInputEditorInfo.isTypeNull()) return
        clearedText.deleting(field, selection) { before, after -> readAround(before, after, selected = selection) }
    }

    private fun readAround(before: Int, after: Int, selected: Boolean): ClearedText.Read? {
        val ic = currentInputConnection ?: return null
        return readAround(ic, selection.latest.let { minOf(it.start, it.end) }, before, after, selected)
    }

    private fun backspacePair() {
        val quoteOpen = editingSession.pairs.quoteOpen
        editingSession.pairs.backspace()
        // fcitx does not take back its “ on Backspace and would make the next quote a lone ”. Read now,
        // less the “: the key event sent next may not have landed by a later read
        if (quoteOpen && !editingSession.pairs.quoteOpen) {
            postFcitxJob { reset(drop = true) }
            tellContext(before = {
                currentInputConnection?.getTextBeforeCursor(ContextChars + 1, 0)
                    ?.let { it.dropLast(CodePoints.lengthOfLast(it, 1) ?: 1) }
            }, selected = false)
        }
    }

    fun sendBackspaceKey() {
        val deleting = selection.latest
        keepDeleted(deleting.isNotEmpty())
        fieldWritten.backspace(deleting.start, deleting.end)
        sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
    }

    fun changedPastSession() = editingSession.commits.moved()

    /** Text went from the field past the session. */
    fun textCutPastSession() = fieldWritten.cut()

    /** A terminal's connection has no menu (Termux's is a plain BaseInputConnection): there the clip is typed in. */
    fun paste() {
        if (currentInputEditorInfo?.isClassNull() != true) return performContextMenuAction(android.R.id.paste)
        val clip = clipNow()
        clip?.getItemAt(0)?.coerceToText(this)?.toString()?.takeIf { it.isNotEmpty() }?.let { pasteText(it, clip.isDotted()) }
    }

    /** A terminal runs each line it is sent, and its own paste's bracketing is out of the keyboard's reach: lines stay out. */
    fun pasteText(text: String, hidden: Boolean = false): Boolean {
        if (runsLines(text)) return false
        commitOverEngine(text, hidden = hidden)
        return true
    }

    private fun runsLines(text: String): Boolean =
        (currentInputEditorInfo?.isClassNull() == true && text.any { it == '\n' || it == '\r' }).also { if (it) say(R.string.paste_lines_in_terminal) }

    /** A terminal takes Ctrl+Z as stopping the program that runs: there 撤销 and 重做 only say so. */
    fun undo(redo: Boolean) {
        if (currentInputEditorInfo?.isClassNull() == true) return say(R.string.cannot_undo_here)
        sendCombinationKeyEvents(KeyEvent.KEYCODE_Z, ctrl = true, shift = redo)
    }

    fun performContextMenuAction(id: Int) {
        fieldEditor.changing()
        editingSession.commits.moved()
        // a cut's selection may be 全选's, not reported yet
        if (id == android.R.id.cut || id == android.R.id.paste && selection.latest.isNotEmpty()) fieldWritten.cut()
        currentInputConnection?.performContextMenuAction(id)
        // the editor's own paste: told by the clipboard alone, read only where it would be kept
        if (id == android.R.id.paste && !keepsNothing) clipNow()?.let { clip -> clip.getItemAt(0).text?.let { wentIn(it.toString(), clip.isDotted()) } }
    }

    private fun clipNow(): ClipData? =
        getSystemService(android.content.ClipboardManager::class.java)?.primaryClip?.takeIf { it.itemCount > 0 }

    private fun ClipData.isDotted() = description.extras?.getBoolean(ClipboardEntry.IS_SENSITIVE) == true

    // a terminal draws what it is sent: a cursor put between a pair's halves stays after them
    private val pairing get() = fieldPolicy.pairs(autoPairs, rawKeys = currentInputEditorInfo.isClassNull(), phone = phoneField)

    // read per commit and per Backspace repeat: cheaper than remaking the traits each time
    private var phoneField = false

    private fun commitTyped(text: String, cursor: Int = -1) {
        editingSession.kept.writeBeforeCommit(started = startedWith != null)
        if (cursor != -1 || !pairing || !editingSession.pairs.type(text)) {
            val start = editingSession.commitStart
            commitText(text, cursor)
            if (pairing && start != null) editingSession.pairs.committed(text, cursor, start)
            return
        }
        fieldWritten.committed(text, if (RustKeyRules.isPair(text)) 1 else -1)
        voiceAsking.put(text)
        wentIn(text)
    }

    fun newlineCommits(): Boolean = RustEditing.newlineCommits(currentInputEditorInfo.toEditorTraits(packageName))

    private fun handleReturnKey() {
        clearedText.edited()
        // a waiting commit is not read back after the editor's action (a chat's send clears the field)
        editingSession.commits.moved()
        val info = currentInputEditorInfo
        val traits = info.toEditorTraits(packageName)
        when (val send = if (enterSends) RustEditing.returnSends(traits, info.packageName.orEmpty()) else null) {
            is EditorKeyPolicy.ReturnSend.Action -> currentInputConnection?.performEditorAction(send.actionId)
            EditorKeyPolicy.ReturnSend.Key -> sendKeyboardEnter()
            null -> when (val action = RustEditing.onReturn(traits)) {
                EditorKeyPolicy.ReturnAction.SendEnter -> sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER)
                is EditorKeyPolicy.ReturnAction.PerformEditorAction ->
                    currentInputConnection?.performEditorAction(action.actionId)
            }
        }
    }

    /** Return as a hardware keyboard's, not marked soft: apps that send only on a keyboard's Return tell the two apart by that flag. */
    private fun sendKeyboardEnter() {
        val ic = currentInputConnection ?: return
        val t = SystemClock.uptimeMillis()
        for (action in intArrayOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
            sendKeyEvent(ic, action, KeyEvent.KEYCODE_ENTER, 0, t, flags = KeyEvent.FLAG_KEEP_TOUCH_MODE, source = InputDevice.SOURCE_KEYBOARD)
        }
    }

    // a slide may send two lines at once: the editor applies keys later, so the second reads where the first was
    private val lineRush = RustLineRush()

    /** The selection is first set from [anchor] to [head] where [head] is the left end, unless [anchored]. */
    fun extendLine(line: SpaceCursor.Line, anchor: Int, head: Int, anchored: Boolean = false): Boolean {
        currentInputConnection ?: return false
        if (head < anchor && !anchored) editingSession.selectFrom(anchor, head)
        return sendLine(line, CursorRange(anchor, head))
    }

    /** One character by an arrow key; none at the field's very start or end, where the key would move the focus away. */
    fun moveCharacter(right: Boolean) {
        val ic = currentInputConnection ?: return
        fun bare(after: Boolean) = (if (after) ic.getTextAfterCursor(1, 0) else ic.getTextBeforeCursor(1, 0))?.isEmpty() == true
        // an arrow drops a selection whatever is past it; a terminal has no text to tell, nor has an editor that answers
        // "" on both sides and gives no text whole
        val stays = !currentInputEditorInfo.isClassNull() && selection.latest.isEmpty() && bare(right) &&
            (!bare(!right) || ic.getExtractedText(ExtractedTextRequest(), 0) != null)
        if (!stays) sendCombinationKeyEvents(if (right) KeyEvent.KEYCODE_DPAD_RIGHT else KeyEvent.KEYCODE_DPAD_LEFT)
    }

    var unpredictedSelection: ((CursorRange) -> Unit)? = null

    /** One line, a terminal's its arrow key; none past the field's first or last. */
    fun moveLine(up: Boolean) {
        sendLine(if (up) SpaceCursor.Line.Up else SpaceCursor.Line.Down, null)
    }

    // none at the field's very start or end, where the key would move the focus away (RustLineRush.sendable)
    private fun sendLine(line: SpaceCursor.Line, ends: CursorRange?): Boolean {
        val ic = currentInputConnection ?: return false
        val up = line == SpaceCursor.Line.Up
        val facing = ends == null || (if (up) ends.end <= ends.start else ends.end >= ends.start)
        if (facing) {
            val now = SystemClock.uptimeMillis()
            val before = if (up) ic.getTextBeforeCursor(LINE_REACH, 0) else null
            val after = if (!up) ic.getTextAfterCursor(LINE_REACH, 0) else null
            val side = before ?: after
            // only rushed lines not landed yet: a read is not stale by those the editor already applied
            val rushed = lineRush.unlanded(line, now, side)
            if (!lineRush.sendable(line, before, after, rushed)) {
                // the edge only while none of the rushed lines landed: read after them, it would skip lines
                return side != null && lineRush.unmoved(line, now, side.length) &&
                    lineRush.toEdge(line, before, after, rushed, whole = side.length < LINE_REACH) &&
                    moveToFieldEdge(ic, line, ends?.start)
            }
            lineRush.sent(line, now, read = side?.length ?: -1, lines = side?.count { it == '\n' } ?: 0)
        }
        clearedText.edited()
        val code = if (up) KeyEvent.KEYCODE_DPAD_UP else KeyEvent.KEYCODE_DPAD_DOWN
        if (ends == null) sendDownUpKeyEvents(code) else sendShifted(ic, code)
        return true
    }

    /** A new line, never the field's action: Shift+Enter, which an editor's action and a web chat's send both leave alone. */
    private fun typeNewLine() {
        val ic = currentInputConnection ?: return
        clearedText.edited()
        sendShifted(ic, KeyEvent.KEYCODE_ENTER)
    }

    /** [typeNewLine] after what is typed is committed, the field read now as [overEngine] reads it. */
    fun newLineOverEngine() {
        val address = inAddressField
        val asked = startedWith
        postFcitxJob {
            if (!stillIn(asked, "\n")) return@postFcitxJob
            commitAndReset(address)
            // Main, never in place: after the engine's own commit event
            lifecycleScope.launch(Dispatchers.Main) { if (stillIn(asked, "\n")) typeNewLine() }
        }
    }

    private fun sendShifted(ic: InputConnection, code: Int) {
        editingSession.commits.moved()
        val t = SystemClock.uptimeMillis()
        val meta = KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON
        fun key(action: Int, key: Int, state: Int) = sendKeyEvent(ic, action, key, state, t, scancode = 0)
        key(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_SHIFT_LEFT, meta)
        key(KeyEvent.ACTION_DOWN, code, meta)
        key(KeyEvent.ACTION_UP, code, meta)
        key(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_SHIFT_LEFT, 0)
    }

    private fun moveToFieldEdge(ic: InputConnection, line: SpaceCursor.Line, anchor: Int? = null): Boolean {
        val end = if (line == SpaceCursor.Line.Up) 0
        else ic.getExtractedText(ExtractedTextRequest(), 0)?.let { x -> x.text?.let { x.startOffset + it.length } } ?: return false
        clearedText.edited()
        editingSession.commits.moved()
        ic.setSelection(anchor ?: end, end)
        return true
    }

    private fun handleArrowKey(direction: EditorKeyPolicy.Direction) {
        clearedText.edited()
        editingSession.commits.moved()
        val keyCode = when (direction) {
            EditorKeyPolicy.Direction.Left -> KeyEvent.KEYCODE_DPAD_LEFT
            EditorKeyPolicy.Direction.Right -> KeyEvent.KEYCODE_DPAD_RIGHT
        }
        when (val action = editingSession.arrows.onArrow(currentInputEditorInfo.toEditorTraits(packageName), direction)) {
            EditorKeyPolicy.ArrowAction.SendKey -> sendDownUpKeyEvents(keyCode)
            is EditorKeyPolicy.ArrowAction.MoveCursor ->
                currentInputConnection?.setSelection(action.position, action.position)
        }
    }

    // its field and what a talk typed into it as it finished: another field of the same app started in the same message
    // had the framework close the connection first, and the text went nowhere
    private var typedLeaving: Pair<EditorInfo, String>? = null

    // once [startedWith] is the new field: what waits is offered there
    private fun offerTypedLeaving(attribute: EditorInfo) {
        val (field, text) = typedLeaving ?: return
        typedLeaving = null
        if (field.packageName == attribute.packageName && !sameField(field, attribute)) leftUnwritten(text, sensitive = false)
    }

    /** [commitVoice] as the field finishes, none of [text] composing in it. */
    fun commitVoiceLeaving(text: String) {
        commitVoice(text)
        val field = currentInputEditorInfo ?: return
        if (inSensitiveField) return
        typedLeaving = field to text
        Handler(Looper.getMainLooper()).post { typedLeaving = null }
    }

    /** Kept here because the bar is remade with the view. */
    val addressLearning = RustAddressLearning()

    fun putAround(before: Int, after: Int, text: String, cursor: Int) {
        if (editingSession.composing.isNotEmpty()) return
        // no keptFirst: the units to replace were counted without the kept text, written once its wait ends
        val at = if (cursor == text.length) -1 else cursor
        editingSession.replaceAround(before, after, text, at)
        fieldWritten.committed(text, at)
        voiceAsking.put(text)
        wentIn(text)
    }

    fun commitText(text: String, cursor: Int = -1) {
        editingSession.kept.writeBeforeCommit(started = startedWith != null)
        forgetSum()
        val landed = editingSession.commitText(text, cursor)
        fieldWritten.committed(landed, if (landed.length == text.length) cursor else -1)
        voiceAsking.put(landed)
        wentIn(text)
        if (cursor == -1 && Calculation.mayEnd(landed)) offerCalculation(reported = false)
    }

    private val lastCommit = RustLastCommit()

    // a clip shown as dots goes in now
    private var dotted = false

    // what goes in here is not repeated
    private val keepsNothing get() = fieldPolicy.sensitive || currentInputEditorInfo?.isClassNull() == true

    private fun wentIn(text: String, hidden: Boolean = dotted) {
        lastCommit.told(text, voiceAsk.putting, hidden || keepsNothing)
        inputView?.voiceBoard?.wentIn(text, voice = voiceAsk.putting != null)
    }

    /** 重复上屏: as a key's text goes in, so a pair has the cursor inside. */
    fun repeatCommit(typing: Boolean) {
        val text = lastCommit.repeat(inPasswordField, typing) ?: return
        if (text.isEmpty()) return say(R.string.nothing_to_repeat)
        if (!runsLines(text)) commitOverEngine(text, typed = true)
    }

    /**
     * Read off the field, however its digits got there; the editor has the commit by then, its commands in order.
     * [reported]: read once the field told its cursor, so where it has no sum any more the one offered goes.
     */
    private fun offerCalculation(reported: Boolean) {
        val worked = RustBarRules.calculation(
            fieldPolicy.sensitive,
            currentInputEditorInfo.isTypeNull(),
            CALCULATION_CHARS,
            { currentInputConnection?.getTextBeforeCursor(it, 0) },
        ) { currentInputConnection?.getTextAfterCursor(1, 0) }
        if (worked != null || reported) inputView?.offerCalculation(worked, selection.latest.start, reported)
    }

    /**
     * The engine's typed text goes in first, and the engine forgets its commit (else English would put its space
     * behind punctuation in [text]). In a password [replacing] is known only from the editor's reports, so pressed
     * again before the first report both stay. Posted behind fcitx: by then another field may have the focus.
     */
    fun commitOverEngine(
        text: String, replacing: String = "", voice: Boolean = false, typed: Boolean = false, hidden: Boolean = false,
        marks: Map<String, String>? = null,
    ): Job {
        val commit = overEngine(text, voice, typed, hidden, marks)
        return postFcitxJob { commit { replacing } }
    }

    /**
     * [commitOverEngine] for a job of its caller's on fcitx's thread, so no later key's job comes between; the field and
     * the address read now, on the main thread. [replacing] is asked on the main thread once what the engine committed
     * before it has landed in the field. [hidden]: a clip shown as dots, never repeated by 重复上屏. [marks]: [MarkOffers.typed]'s,
     * null for a text nothing is offered for.
     */
    fun overEngine(
        text: String, voice: Boolean = false, typed: Boolean = false, hidden: Boolean = false, marks: Map<String, String>? = null,
    ): suspend HostApi.(replacing: () -> String) -> Unit {
        val address = inAddressField
        val asked = startedWith
        val talk = if (voice) voiceAsk.posting() else 0
        val posted = if (voice) VoiceTaken(if (editingSession.provisional) voiceComposed else "", inSensitiveField) else null
        if (posted != null) postedVoice = posted
        return commit@{ replacing ->
            if (!stillIn(asked, text, voice)) {
                if (posted != null) lifecycleScope.launch(Dispatchers.Main) { voiceNotIn(posted, talk, text) }
                return@commit
            }
            commitAndReset(address)
            // Main, never in place: must land after the engine's own commit event (in place it typed `.你` for 你)
            lifecycleScope.launch(Dispatchers.Main) {
                if (!stillIn(asked, text, voice)) {
                    if (posted != null) voiceNotIn(posted, talk, text)
                    return@launch
                }
                val replaced = replacing()
                if (postedField.terminal && SystemClock.uptimeMillis() < terminalSlowTill) editingSession.forgetPosted()
                if (posted == null) {
                    val field = if (typed && replaced.isEmpty() && RustKeyRules.typesAsKey(text)) typedField else postedField
                    dotted = hidden
                    try {
                        editingSession.putIn(replaced, text, field)
                    } finally {
                        dotted = false
                    }
                    // the reset above dropped what was before the cursor, and the app's report is the one expected
                    if (!postedField.terminal) tellContextLater()
                    if (marks != null) offerMarks(text, marks)
                    return@launch
                }
                if (postedVoice === posted) postedVoice = null
                val rest = posted.rest(text, inField = true) ?: return@launch voiceNotIn(posted, talk, text)
                voiceAsk.voice(talk) { editingSession.putIn(replaced, rest, postedField) }
                voiceAsk.landed(talk, inField = true)?.let(voiceAsking::tell)
            }
        }
    }

    private fun offerMarks(typed: String, marks: Map<String, String>) {
        if (inPasswordField || inputView?.kawaiiBar?.suggests(selection.latest.start) == true) return
        markOffers.typed(typed, marks)
    }

    // the last talk's text posted behind fcitx, till it is in
    private var postedVoice: VoiceTaken? = null

    // its field finished, or another started, before fcitx's turn
    private fun voiceNotIn(posted: VoiceTaken, talk: Int, text: String) {
        if (postedVoice === posted) postedVoice = null
        voiceAsk.landed(talk, inField = false)
        leftUnwritten(posted.rest(text, inField = false) ?: return, posted.sensitive)
    }

    private val voiceAsk = RustVoiceAsk()

    private val voiceAsking = VoiceAsking(this, voiceAsk, editingSession, sensitive = { fieldPolicy.sensitive }, started = { startedWith != null })

    val voiceAsks: Boolean get() = voiceAsking.asks

    /** Whether a talk's stretches go to the engine: only where it follows voice's text and learns, else no spoken text is held. */
    val voiceKeepsStretches: Boolean get() = voiceAsks && AppPrefs.getInstance().internal.useHabits.getValue()

    fun voiceTalkBegan() = voiceAsk.began()

    fun voiceTalkEnded() {
        voiceAsk.ended()?.let(voiceAsking::tell)
    }

    // the field it was asked for in, restarted or not (the screen turned); not another, nor none. [voice]'s over a restart
    // with a new EditorInfo too: what composed was taken away for it
    private fun stillIn(asked: EditorInfo?, text: String, voice: Boolean = false): Boolean {
        val same = asked === startedWith || voice && sameField(asked, startedWith)
        if (asked != null && same) return true
        // its length alone: the debug log can be exported
        Timber.d("commitOverEngine: the field changed or finished, ${text.length} chars dropped")
        return false
    }

    /** Where the field may not be read, what the app put in is known from the cursor report and deleted unread. */
    private val postedField = object : RustEditing.PostedField {
        override val sensitive: Boolean get() = fieldPolicy.sensitive

        override val terminal: Boolean get() = currentInputEditorInfo?.isClassNull() == true

        override fun delete(count: Int, inCodePoints: Boolean) {
            // what a terminal was sent is taken back by its key alone
            if (terminal) {
                // one that hangs would get the ⌫ after later letters, and lose one of those
                if (!answers()) return
                repeat(count) { sendBackspaceKey() }
                // the app queues a key it is sent once more (ViewRootImpl.dispatchKeyFromIme), so text sent next would pass the
                // ⌫ and be what it deletes. By the time a read is answered the keys are in that queue, what is sent then behind them
                answers()
                return
            }
            if (inCodePoints) handleDeleteSurrounding(count, 0) else editingSession.deleteSurrounding(count, 0, inCodePoints = false)
        }

        override fun commit(text: String) = commitText(text)
    }

    /** Whether the app takes what it is sent at once; the read holds the keyboard till it does, two seconds at most. */
    private fun answers(): Boolean {
        val asked = SystemClock.uptimeMillis()
        currentInputConnection?.getTextBeforeCursor(1, 0)
        val now = SystemClock.uptimeMillis()
        if (now - asked < SLOW_ANSWER_MS) return true
        terminalSlowTill = now + SLOW_KEPT_MS
        return false
    }

    // not asked again at each tap: till then letters are added in this field's terminal, none taken back
    private var terminalSlowTill = 0L

    private val typedField = object : RustEditing.PostedField by postedField {
        override fun commit(text: String) = commitTyped(text)
    }

    // there should be a new fcitx API for this
    suspend fun HostApi.commitAndReset(address: Boolean) {
        val resolution = RustKeyRules.resolve(
            inputMethodEntryCached.languageCode,
            hasPreedit = composingCached,
            address = address
        )
        when (resolution) {
            PendingInputPolicy.Resolution.SelectFirstCandidate -> commitFirst()
            PendingInputPolicy.Resolution.CommitAsTyped -> sendKey(FcitxKeyMapping.FcitxKey_Return)
            // on fcitx's thread pool; the composing state is the main thread's. Voice's is not finished (the
            // commit replaces it); the code in the field is taken away
            PendingInputPolicy.Resolution.FinishComposing ->
                withContext(Dispatchers.Main) {
                    if (!editingSession.provisional) editingSession.leaveComposition()
                    syncCodePlace()
                }
            PendingInputPolicy.Resolution.None -> {}
        }
        reset()
    }

    override fun sendDownUpKeyEvents(keyEventCode: Int) {
        editingSession.commits.moved()
        super.sendDownUpKeyEvents(keyEventCode)
    }

    private fun sendKeyEvent(
        ic: InputConnection?, action: Int, code: Int, metaState: Int, downTime: Long, eventTime: Long = downTime,
        scancode: Int = ScancodeMapping.keyCodeToScancode(code),
        flags: Int = KeyEvent.FLAG_SOFT_KEYBOARD or KeyEvent.FLAG_KEEP_TOUCH_MODE,
        source: Int = InputDevice.SOURCE_UNKNOWN,
    ) {
        ic?.sendKeyEvent(KeyEvent(downTime, eventTime, action, code, 0, metaState, KeyCharacterMap.VIRTUAL_KEYBOARD, scancode, flags, source))
    }

    private fun sendDownKeyEvent(eventTime: Long, keyEventCode: Int, metaState: Int = 0) {
        clearedText.edited()
        editingSession.commits.moved()
        sendKeyEvent(currentInputConnection, KeyEvent.ACTION_DOWN, keyEventCode, metaState, eventTime)
    }

    private fun sendUpKeyEvent(eventTime: Long, keyEventCode: Int, metaState: Int = 0) =
        sendKeyEvent(currentInputConnection, KeyEvent.ACTION_UP, keyEventCode, metaState, eventTime, SystemClock.uptimeMillis())

    fun deleteSelection() {
        if (selection.latest.isNotEmpty()) {
            keepDeleted(selection = true)
            fieldWritten.cut()
        }
        fieldEditor.quietly { editingSession.deleteSelection() }
        tellContext(selected = false)
    }

    /** What 删除前一个词 reads; null where ⌫ is pressed instead: a selection, a password, a terminal, an editor that tells no text (null, or none before a cursor past the start). */
    fun textForWord(): String? {
        if (selection.latest.isNotEmpty() || inPasswordField || currentInputEditorInfo?.isClassNull() != false) return null
        val before = currentInputConnection?.getTextBeforeCursor(RustWordBefore.READ, 0)?.toString()
        return before?.takeUnless { it.isEmpty() && selection.latest.start > 0 }
    }

    /** As ⌫'s swipe: selected, then deleted, for 恢复 to put back. */
    fun deleteBefore(units: Int) {
        if (units <= 0) return
        applySelectionOffset(-units)
        deleteSelection()
    }

    fun sendCombinationKeyEvents(
        keyEventCode: Int,
        alt: Boolean = false,
        ctrl: Boolean = false,
        shift: Boolean = false
    ) {
        var metaState = 0
        if (alt) metaState = KeyEvent.META_ALT_ON or KeyEvent.META_ALT_LEFT_ON
        if (ctrl) metaState = metaState or KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON
        if (shift) metaState = metaState or KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON
        val eventTime = SystemClock.uptimeMillis()
        if (alt) sendDownKeyEvent(eventTime, KeyEvent.KEYCODE_ALT_LEFT)
        if (ctrl) sendDownKeyEvent(eventTime, KeyEvent.KEYCODE_CTRL_LEFT)
        if (shift) sendDownKeyEvent(eventTime, KeyEvent.KEYCODE_SHIFT_LEFT)
        sendDownKeyEvent(eventTime, keyEventCode, metaState)
        sendUpKeyEvent(eventTime, keyEventCode, metaState)
        if (shift) sendUpKeyEvent(eventTime, KeyEvent.KEYCODE_SHIFT_LEFT)
        if (ctrl) sendUpKeyEvent(eventTime, KeyEvent.KEYCODE_CTRL_LEFT)
        if (alt) sendUpKeyEvent(eventTime, KeyEvent.KEYCODE_ALT_LEFT)
    }

    fun applySelectionOffset(offsetStart: Int, offsetEnd: Int = 0) =
        fieldEditor.quietly { editingSession.applySelectionOffset(offsetStart, offsetEnd) }

    fun cancelSelection() = editingSession.cancelSelection()

    fun select(start: Int, end: Int) = editingSession.select(start, end)

    // none where the read is placed by the tracked cursor (below Android 12) and a predicted selection is not yet reported
    fun readForSwipeSelect(): ClearedText.Read? {
        if (inPasswordField) return null
        val ic = currentInputConnection ?: return null
        val tracked = if (selection.settled) selection.latest.let { minOf(it.start, it.end) } else -1
        return readAround(ic, tracked, SwipeSelection.READ, SwipeSelection.READ, selected = selection.latest.isNotEmpty())?.takeIf { it.at >= 0 }
    }

    val reportedSelection: CursorRange
        get() = selection.current

    val selectionSettled: Boolean
        get() = selection.settled

    private val settleWake = MainWake({ editingSession.settle.wakeAt }, editingSession.settle::tick)

    /**
     * Or after [timeoutMs] where it never does. Below Android 12 滑选's read is placed by the tracked
     * cursor, true only once reported.
     */
    fun whenSelectionSettled(timeoutMs: Long, block: () -> Unit) {
        settle { add(SystemClock.uptimeMillis(), timeoutMs, block) }
    }

    private inline fun settle(change: RustEditing.Settle.() -> Unit) {
        editingSession.settle.change()
        settleWake.rewake()
    }

    /**
     * The editor ignores a selection past the end without a report: else [currentInputSelection]
     * would stay on it for Backspace and the next 滑选.
     */
    fun forgetSelection(range: CursorRange) {
        val reported = selection.current
        if (selection.latest.rangeEquals(range) && !reported.rangeEquals(range)) selection.resetTo(reported.start, reported.end)
    }

    private lateinit var lastKnownConfig: Configuration

    // the system's finish then start of a remade screen comes within some 300 ms of the resize (emulator, API 36)
    private val resizeKept = RustResizeKept(withinMs = 2000)

    // the same for the input method chosen in a password, code or none
    private val passwordKept = RustResizeKept(withinMs = 2000)

    // a browser's fields share its view's id and often the type: the name and hint tell them apart
    private fun resizedField(info: EditorInfo) =
        FieldWritten.field(info.packageName, info.fieldId, info.inputType, info.fieldName, info.hintText)

    // null while the service is constructed, should the framework read its resources that early
    private val localeResources: ServiceLocaleResources? = ServiceLocaleResources(this)

    override fun getResources(): Resources = super.getResources().let { localeResources?.resources(it) ?: it }

    override fun onConfigurationChanged(newConfig: Configuration) {
        placeByCutout(newConfig)
        val diff = lastKnownConfig.diff(newConfig)
        // a copy: up to API 31 it is the process's own, changed in place before the next call, which then differed in nothing
        lastKnownConfig = Configuration(newConfig)
        // turned by 180°: nothing laid out anew, so the code and a held voice stay
        if (diff == CONFIG_WINDOW_CONFIGURATION) return
        passwordKept.resized(startedWith?.let(::resizedField), composing = passwordSwitch != null, SystemClock.uptimeMillis())
        // folded, unfolded or turned: the views made anew for the new size and nothing restarted, so the code stays.
        // super's resetStateForNewConfiguration would restart input, and the restart drops it. Not what the field itself
        // holds as composing text: an app's remade screen keeps that as plain text, so it is ended as before
        if (inputView != null && !editingSession.hasComposingText && Resized.only(diff, RESIZE_CHANGES, IGNORED_CHANGES or CONFIG_WINDOW_CONFIGURATION)) {
            val composing = fcitx.cached { composingCached }
            Timber.d("onConfigurationChanged diff=$diff: resized, composing=$composing")
            resizeKept.resized(startedWith?.let(::resizedField), composing, SystemClock.uptimeMillis())
            rebuilding(ViewRebuild.RESIZED)
            replaceInputViews(ThemeManager.activeTheme, start = true)
            return
        }
        // the field's composing text committed, not wiped. If super restarts input the context is told twice
        endComposition()
        /**
         * skip keyboard|keyboardHidden (we have [inputDeviceMgr]) and uiMode (we have
         * [onThemeChangeListener]): super would call resetStateForNewConfiguration() -> initViews() and
         * replace the views again
         * https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r36/core/java/android/inputmethodservice/InputMethodService.java#1984
         */
        Timber.d("onConfigurationChanged diff=$diff")
        /**
         * the mask is computed here: how `handledConfigChanges` works is unclear
         * https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r36/core/java/android/inputmethodservice/InputMethodService.java#1876
         */
        if (diff and IGNORED_CHANGES != diff) {
            // super throws the views away (setContentView) before it makes them anew
            endVoiceHold()
            super.onConfigurationChanged(newConfig)
        }
    }

    private val inputViewShown = InputViewShown()

    override fun onWindowHidden() {
        super.onWindowHidden()
        windowHidden = true
        lastCommit.forget()
        inputViewShown.hidden()
        KeyboardPages.over()
    }

    override fun onWindowShown() {
        super.onWindowShown()
        windowHidden = false
        // hideWindow tells the view GONE by hand and showWindow nothing back: the pet stopped for good
        inputView?.let { if (inputViewShown.shown(it.windowVisibility == View.VISIBLE)) it.dispatchWindowVisibilityChanged(View.VISIBLE) }
        highlightColor =
            styledColorOrDefault(android.R.attr.colorAccent, DefaultHighlightColor).alpha(0.4f)
        InputFeedbacks.syncSystemPrefs()
        InputFeedbacks.syncSounds()
        EngineNotices.keyboardShown()
        offerUnwritten()
    }

    override fun onCreateInputView(): View? {
        rebuilding(ViewRebuild.SYSTEM)
        replaceInputViews(ThemeManager.activeTheme)
        // We will call `setInputView` by ourselves. This is fine.
        return null
    }

    override fun setInputView(view: View) {
        super.setInputView(view)
        // expand inputArea to fullscreen; the layout has not changed in 11 years:
        // https://android.googlesource.com/platform/frameworks/base/+/ae3349e1c34f7aceddc526cd11d9ac44951e97b6/core/res/res/layout/input_method.xml
        contentView.findViewById<FrameLayout>(android.R.id.inputArea)
            .updateLayoutParams<ViewGroup.LayoutParams> {
                height = ViewGroup.LayoutParams.MATCH_PARENT
            }
        // setInputView sets the height to WRAP_CONTENT
        view.updateLayoutParams<ViewGroup.LayoutParams> {
            height = ViewGroup.LayoutParams.MATCH_PARENT
        }
    }

    override fun onConfigureWindow(win: Window, isFullscreen: Boolean, isCandidatesOnly: Boolean) {
        win.setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
    }

    private var inputViewLocation = intArrayOf(0, 0)

    private val floatingRegion = Rect()
    private val codeStripRegion = Rect()

    override fun onComputeInsets(outInsets: Insets) {
        if (inputDeviceMgr.isVirtualKeyboard && inputView?.floatingRegion(floatingRegion) == true) {
            // the app laid out as if there were no keyboard; only the keyboard's own place takes touches
            val h = decorView.height
            outInsets.apply {
                contentTopInsets = h
                visibleTopInsets = h
                touchableInsets = Insets.TOUCHABLE_INSETS_REGION
                touchableRegion.set(floatingRegion)
                if (inputView?.codeStripRegion(codeStripRegion) == true) touchableRegion.union(codeStripRegion)
                inputView?.abovePet?.region(touchableRegion)
            }
        } else if (inputDeviceMgr.isVirtualKeyboard) {
            val keyboard = inputView?.keyboardView
            keyboard?.getLocationInWindow(inputViewLocation)
            outInsets.apply {
                contentTopInsets = inputViewLocation[1]
                visibleTopInsets = inputViewLocation[1]
                val strip = keyboard != null && inputView?.codeStripRegion(codeStripRegion) == true
                if (keyboard != null && (strip || inputView?.abovePet != null)) {
                    touchableInsets = Insets.TOUCHABLE_INSETS_REGION
                    touchableRegion.set(0, inputViewLocation[1], decorView.width, decorView.height)
                    if (strip) touchableRegion.union(codeStripRegion)
                    inputView?.abovePet?.region(touchableRegion)
                } else {
                    touchableInsets = Insets.TOUCHABLE_INSETS_VISIBLE
                }
            }
        } else {
            val n = decorView.findViewById<View>(android.R.id.navigationBarBackground)?.height ?: 0
            val h = decorView.height - n
            outInsets.apply {
                contentTopInsets = h
                visibleTopInsets = h
                touchableInsets = Insets.TOUCHABLE_INSETS_VISIBLE
            }
        }
    }

    // always show InputView since we delegate CandidatesView's visibility to it
    @SuppressLint("MissingSuperCall")
    override fun onEvaluateInputViewShown() = true

    fun superEvaluateInputViewShown() = super.onEvaluateInputViewShown()

    fun showTouchKeyboard() = inputDeviceMgr.showTouchKeyboard()

    override fun onEvaluateFullscreenMode() = false

    private var backspaceHold: RustBackspaceHold? = null

    private fun forwardKeyEvent(event: KeyEvent): Boolean {
        val sym = KeySym.fromKeyEvent(event)
        if (sym != null) {
            val up = event.action == KeyEvent.ACTION_UP
            if (event.keyCode == KeyEvent.KEYCODE_DEL && up) backspaceHold = null
            val hold = if (event.keyCode != KeyEvent.KEYCODE_DEL || up) {
                null
            } else {
                if (event.repeatCount == 0 || backspaceHold == null) backspaceHold = RustBackspaceHold()
                backspaceHold
            }
            val timestamp = keyEventRelay.remember(event)
            val states = KeyStates.fromKeyEvent(event)
            postFcitxJob {
                if (hold == null || hold.repeat(composingCached)) {
                    sendKey(sym, states, event.scanCode, up, timestamp)
                }
            }
            return true
        }
        // the app has it from the system
        editingSession.forgetPosted()
        Timber.d("Skipped KeyEvent: $event")
        return false
    }

    // its repeats and release must not reach fcitx alone
    private val keyTaken = RustTakenKey()

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        // Shift+Delete forgets the highlighted candidate: taken while one is highlighted, since the engine's
        // answer comes too late for the key. Back closes a menu over the keyboard, a candidate's over a hardware keyboard's too: they take no focus to hear it
        val forgets = keyTaken.down(keyCode, repeat = event.repeatCount > 0) {
            keyCode == KeyEvent.KEYCODE_FORWARD_DEL && event.isShiftPressed && candidatesView?.forgetHighlighted() == true ||
                keyCode == KeyEvent.KEYCODE_BACK && (inputView?.dismissMenu() == true || candidatesView?.dismissCandidateMenu() == true)
        }
        // told even when taken: else letting go of Shift soon after would switch 中/英
        val taken = hardwareKeyboard.down(
            keyCode, event.isCtrlPressed, event.isShiftPressed, others = event.isAltPressed || event.isMetaPressed,
            repeat = event.repeatCount > 0, timeMs = event.eventTime
        )
        if (forgets || taken) return true
        // request to show floating CandidatesView when pressing physical keyboard
        if (inputDeviceMgr.evaluateOnKeyDown(event, this)) {
            postFcitxJob {
                focus(true)
            }
            forceShowSelf()
        }
        return forwardKeyEvent(event) || super.onKeyDown(keyCode, event)
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        if (keyTaken.up(keyCode)) return true
        if (hardwareKeyboard.up(keyCode, event.eventTime)) return true
        return forwardKeyEvent(event) || super.onKeyUp(keyCode, event)
    }

    // deprecated in 29, but editors still use it on API 36
    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onViewClicked(focusChanged: Boolean) {
        super.onViewClicked(focusChanged)
        // Backspace starts another run. WebView and Compose editors do not report it
        if (!focusChanged) {
            clearedText.moved()
            codeClicked()
        }
        inputDeviceMgr.evaluateOnViewClicked(this)
    }

    @RequiresApi(34)
    override fun onUpdateEditorToolType(toolType: Int) {
        super.onUpdateEditorToolType(toolType)
        inputDeviceMgr.evaluateOnUpdateEditorToolType(toolType, this)
    }

    override fun onBindInput() {
        val uid = currentInputBinding.uid
        val pkgName = pkgNameCache.forUid(uid)
        Timber.d("onBindInput: uid=$uid pkg=$pkgName")
        postFcitxJob {
            // ensure InputContext has been created before focusing it
            activate(uid, pkgName)
        }
    }

    /**
     * A resize's finish kept the engine's code for this field's return, or the app restarts it in place: kept on.
     * Another field takes it away as a finish would.
     */
    private fun keptThroughResize(attribute: EditorInfo): Boolean {
        val kept = resizeKept.started(resizedField(attribute), SystemClock.uptimeMillis())
        Timber.d("onStartInput: after a resize $kept")
        val field = fieldRun
        if (kept == RustResizeKept.Start.DROP) postFcitxJob { focusOut(field) { focus(false) } }
        return kept == RustResizeKept.Start.KEEP
    }

    /** Whether [now] is the password field before, restarted or on a screen made anew: what was switched to in it stays. */
    private fun passwordGoesOn(now: EditorInfo, restarting: Boolean, cursor: Int, codeKept: Boolean): Boolean {
        // both always told; the code kept is never without its input method, though the two read the clock apart
        val kept = passwordKept.started(resizedField(now), SystemClock.uptimeMillis()) == RustResizeKept.Start.KEEP || codeKept
        return passwordSwitch != null &&
            (kept || restarting && PasswordField.goesOn(startedWith?.let(::start), start(now), cursor, identical = now === startedWith))
    }

    private fun start(of: EditorInfo) = PasswordField.Start(of.fieldIdentity(), of.imeOptions, of.initialSelStart)

    /** Asked while [startedWith] and the cursor are still the start's before. */
    private fun staysInField(attribute: EditorInfo, restarting: Boolean, codeKept: Boolean, startText: () -> CharSequence?) = codeKept || restarting &&
        FieldRestart.same(startedWith?.let(::start), start(attribute), selection.latest.start, identical = attribute === startedWith) {
            inputView?.inkDrawn == true && inkField.other(selection.latest.start, startText)
        }

    // an editor without initial text may still answer; after a turn ([again]) the initial text is the first start's, so ask
    private fun startText(of: EditorInfo, again: Boolean): CharSequence? =
        (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && !again) of.getInitialTextBeforeCursor(ContextChars, 0) else null)
            ?: currentInputConnection?.getTextBeforeCursor(ContextChars, 0)

    private val inkField = InkField()

    @get:VisibleForTesting
    val inkFieldKnown get() = inkField.known

    /** A character's first stroke: its box's text read once, off the main thread, where a restart may be another box. */
    fun inkBegins() {
        val character = inkField.begins()
        val field = startedWith ?: return
        if (fieldPolicy.sensitive || !FieldRestart.shares(field.fieldIdentity())) return
        val editor = currentInputConnection ?: return
        lifecycleScope.launch {
            val cursor = selection.latest.start
            val before = withContext(Dispatchers.IO) { editor.getTextBeforeCursor(ContextChars, 0) }
            if (selection.latest.start == cursor) inkField.read(character, before, cursor)
        }
    }

    /** A “ left open is the field's before, or of text gone from this one. */
    private fun quotesStartAnew(attribute: EditorInfo, restarting: Boolean, codeKept: Boolean) =
        !codeKept && (!restarting || attribute.initialSelStart == 0)

    private suspend fun HostApi.focusIn(quotesAnew: Boolean) {
        focus(true)
        if (quotesAnew) reset()
    }

    override fun onStartInput(attribute: EditorInfo, restarting: Boolean) {
        val codeKept = keptThroughResize(attribute)
        val restartedAnew = !codeKept && restarting
        // the screen turned (resetStateForNewConfiguration): input restarts with the first start's EditorInfo
        val again = restarting && attribute === startedWith
        val passwordGoesOn = passwordGoesOn(attribute, restarting, selection.latest.start, codeKept)
        val before = fieldRun
        // asked at most once, as a slow app may take its time; what composes is taken away or finished below
        val composed = editingSession.hasComposingText
        val startText = lazy(LazyThreadSafetyMode.NONE) { startText(attribute, again) }
        val sameField = staysInField(attribute, restarting, codeKept, startText::value)
        stayedInField = sameField
        if (!sameField) inkField.ends()
        // sometimes when restarting input, onUpdateSelection happens before onStartInput, and
        // initialSel{Start,End} is outdated: the client app's job, a workaround would add bugs
        selection.startInput(again, attribute.initialSelStart, attribute.initialSelEnd)
        val flags = CapabilityFlags.forField(attribute, packageName)
        val sensitive = flags.hasAny(CapabilityFlag.PasswordOrSensitive)
        fieldRuns(sensitive, nowhere = attribute.isTypeNull(), sameField)
        // a restart has no onFinishInputView and the focus out below drops the engine's input: the editor's
        // preedit becomes text. Voice's tail is taken away (its talk composes it anew); the code in the field
        // is taken away when proven ours, else it floats from now on
        if (restartedAnew) {
            when (editingSession.kind) {
                RustEditing.Kind.PROVISIONAL ->
                    editingSession.provisionalRestarted(sameField(startedWith, attribute), attribute.initialSelStart, attribute.initialSelEnd)
                RustEditing.Kind.CODE -> editingSession.codeRestarted(again)
                RustEditing.Kind.TEXT -> currentInputConnection?.finishComposingText()
            }
        }
        if (restarting && cursorField === startedWith) cursorField = attribute
        startedWith = attribute
        offerTypedLeaving(attribute)
        commitsStartIn(attribute, sensitive)
        // clears are never put back in another field; a screen turn is the same input
        if (!again) clearedText.forget()
        editingSession.forgetPosted()
        editingSession.resetComposingState()
        val traits = attribute.toEditorTraits()
        phoneField = traits.number == NumberKind.PHONE
        editingSession.codeStartsInput(traits, restarting)
        editingSession.inlineCompletion = traits.isUri || traits.isEmail
        syncCodePlace()
        capabilityFlags = flags
        val told = passwordStarts(flags, passwordGoesOn)
        editingSession.pairs.forget()
        editingSession.arrows.forget()
        contextReads.forget()
        val started = fieldPolicy.focusAnother(
            FieldWritten.field(
                attribute.packageName, attribute.fieldId, attribute.inputType, attribute.fieldName, attribute.hintText
            ),
            password = CapabilityFlags.isPassword(attribute),
            sensitive = sensitive,
        )
        // EditorInfo may change between onStartInput and onStartInputView
        inputDeviceMgr.notifyOnStartInput(attribute)
        Timber.d("onStartInput: initialSel=${selection.current}, restarting=$restarting")
        settle { wake() }
        val isNullType = attribute.isTypeNull()
        if (!isNullType) {
            hardwareKeyboard.fieldStarted()
            backFromMicrophone(attribute)
        }
        // the same field's ink stays on the keys: the focus out below would put in what was read of it, and the strokes,
        // read again, would type it a second time
        val inkGoesOn = inputView?.inputStarting(attribute, restartedAnew, sameField)
        val quotesAnew = quotesStartAnew(attribute, restarting, codeKept)
        // wait until InputContext created/activated
        postFcitxJob {
            if (restartedAnew) {
                inkTakenBack(inkGoesOn)
                // when input restarts in the same editor, focus out to clear previous state
                focusOut(before) { focus(false) }
                // try focus out before changing CapabilityFlags,
                // to avoid confusing state of different text fields
            }
            // EditorInfo can be different in onStartInput and onStartInputView,
            // especially in browsers
            setCapFlags(told)
            // for hardware keyboard, focus to allow switching input methods before onStartInputView
            if (!isNullType) focusIn(quotesAnew)
            inkGivenAgain(inkGoesOn)
        }
        contextDropped = false
        if (!isNullType) {
            val initial = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && !again
            tellContext(
                before = { if (composed) startText(attribute, again) else startText.value },
                after = {
                    (if (initial) attribute.getInitialTextAfterCursor(Action.Context.HOST_CHARS, 0) else null)
                        ?: currentInputConnection?.getTextAfterCursor(Action.Context.HOST_CHARS, 0)
                },
                started = started,
            )
        }
    }

    private suspend fun HostApi.inkTakenBack(goes: InkKeys.GoesOn?) {
        if (goes != null) offerInk(InkReading.NONE, goes.was)
    }

    private suspend fun HostApi.inkGivenAgain(goes: InkKeys.GoesOn?) {
        val reading = goes?.reading ?: return
        offerInk(reading, goes.now)
    }

    private fun forgetCursor() {
        cursorField = startedWith
        candidatesView?.forgetCursor()
    }

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        Timber.d("onStartInputView: restarting=$restarting")
        if (localeResources?.pickedChanged() == true) {
            rebuilding(ViewRebuild.LANGUAGE)
            replaceInputViews(ThemeManager.activeTheme)
        }
        postFcitxJob { focus(true) }
        inputViewStarted = false
        BoardLog.sink?.let { boardStarted(it, info, restarting) }
        val virtual = inputDeviceMgr.evaluateOnStartInputView(info, this)
        // a browser's field may say what it is anew here: the later wins
        info.toEditorTraits().let {
            editingSession.codeStartsInputView(it)
            editingSession.inlineCompletion = it.isUri || it.isEmail
        }
        inputViewStarted = true
        restartingInput = restarting
        if (virtual) {
            // onStartInputView always follows onStartInput: editorInfo and capFlags are up to date
            inputView?.startInput(info, capabilityFlags)
        } else {
            // a WebView restarted after an edit keeps its cursor and drag
            if (!restarting) forgetCursor()
            if (currentInputConnection?.monitorCursorAnchor() != true) anchorToCorner()
            showStatusIcon(StatusIconMapping.fromEntry(fcitx.cached { inputMethodEntryCached }))
        }
        // shown again in the field it was hidden in, no onStartInput between to tell it anew
        if (contextDropped) {
            contextDropped = false
            if (!info.isTypeNull()) tellContext()
        }
        if (virtual) tellOrderChanged()
    }

    // after the focus or the input method it asks about, told the host before. Said on the keyboard alone, not over a
    // hardware keyboard's window, where the engine keeps it
    private fun tellOrderChanged() {
        if (orderTold) return
        postFcitxJob {
            if (!orderNoticeDue()) return@postFcitxJob
            // the engine may have been loading: by now the field may be a password's, or the keyboard gone
            EngineNotices.toldIfShown(R.string.order_changed, ORDER_CHANGED_MS, fits = { !orderTold && !inSensitiveField }) {
                orderTold = true
                postFcitxJob { orderNoticeTold() }
            }
        }
    }

    private var orderTold = false

    private fun backFromMicrophone(field: EditorInfo) {
        if (VoicePermissionActivity.takeAnswered(field.fieldIdentity())) showSelf()
    }

    @VisibleForTesting
    internal var showSelf: () -> Unit = { requestShowSelf(0) }

    private val boardOpened: (BoardLog.Sink) -> Unit = { sink ->
        currentInputEditorInfo?.takeIf { isInputViewShown }?.let { boardStarted(sink, it, false, currentInputConnection) }
    }

    // only while recording (debug); the host's cached values, as the status icon reads them
    private fun boardStarted(sink: BoardLog.Sink, info: EditorInfo, restarting: Boolean, open: InputConnection? = null) =
        sink.started(info, restarting, fcitx.cached { inputMethodEntryCached }.uniqueName, fcitx.cached { enabledImeCached }.map { it.uniqueName }, open)

    override fun getCurrentInputConnection(): InputConnection? = super.getCurrentInputConnection()?.let { BoardLog.sink?.connection(it) ?: it }

    override fun onUpdateSelection(
        oldSelStart: Int,
        oldSelEnd: Int,
        newSelStart: Int,
        newSelEnd: Int,
        candidatesStart: Int,
        candidatesEnd: Int
    ) = editingSession.reported { cursorReported(oldSelStart, oldSelEnd, newSelStart, newSelEnd, candidatesStart, candidatesEnd) }

    @Suppress("LongParameterList")
    private fun cursorReported(oldSelStart: Int, oldSelEnd: Int, newSelStart: Int, newSelEnd: Int, candidatesStart: Int, candidatesEnd: Int) {
        Timber.d("onUpdateSelection: old=[$oldSelStart,$oldSelEnd] new=[$newSelStart,$newSelEnd] cand=[$candidatesStart,$candidatesEnd]")
        BoardLog.sink?.selection(oldSelStart, oldSelEnd, newSelStart, newSelEnd, candidatesStart, candidatesEnd)
        codeClick?.cancel()
        val update = editingSession.onCursorUpdate(newSelStart, newSelEnd, candidatesStart, candidatesEnd)
        editingSession.arrows.cursorReported(newSelStart, newSelEnd)
        // fcitx still counts a “ left open (or stepped over) and would make the next quote a lone ”. The
        // context comes after: the update's, or told here where it tells none
        val quoteReset = editingSession.quoteLeftOpen
        if (quoteReset) postFcitxJob { reset() }
        handleCursorUpdate(update)
        syncCodePlace()
        if (update != RustEditing.CursorUpdate.None) {
            markOffers.end()
            inputView?.cursorMoved()
        }
        if (update != RustEditing.CursorUpdate.None) unpredictedSelection?.invoke(CursorRange(newSelStart, newSelEnd))
        if (quoteReset && update == RustEditing.CursorUpdate.None) tellContextLater()
        inputView?.updateSelection(newSelStart, newSelEnd)
        if (sumAfterBackspace && selection.latest.rangeEquals(selection.current)) {
            // the place may be one passed on the way, told again: read again then. An app telling once of all that came
            // meanwhile never settles
            if (selection.settled) sumAfterBackspace = false
            if (sumHeld) {
                sumLater?.cancel()
                sumLater = lifecycleScope.launch {
                    delay(SUM_HELD_MS)
                    if (selection.latest.rangeEquals(selection.current) && selection.latest.isEmpty()) offerCalculation(reported = true)
                }
            } else if (newSelStart == newSelEnd) {
                offerCalculation(reported = true)
            }
        }
        settle { wake() }
    }

    private val contentSize = floatArrayOf(0f, 0f)
    private val decorLocation = floatArrayOf(0f, 0f)
    private val decorLocationInt = intArrayOf(0, 0)
    private var decorLocationUpdated = false

    private fun updateDecorLocation() {
        contentSize[0] = contentView.width.toFloat()
        contentSize[1] = contentView.height.toFloat()
        decorView.getLocationOnScreen(decorLocationInt)
        decorLocation[0] = decorLocationInt[0].toFloat()
        decorLocation[1] = decorLocationInt[1].toFloat()
        // contentSize and decorLocation can be completely wrong,
        // when measuring right after the very first onStartInputView() of an IMS' lifecycle
        if (contentSize[0] > 0 && contentSize[1] > 0) {
            decorLocationUpdated = true
        }
    }

    // anchor CandidatesView to bottom-left corner in case InputConnection does not
    // support monitoring CursorAnchorInfo
    private fun anchorToCorner() {
        if (!decorLocationUpdated) {
            updateDecorLocation()
        }
        candidatesView?.updateCursorAnchor(contentSize)
    }

    // beside a hardware keyboard, where a new window knows no place or the screen changed size
    private fun placeCandidates() {
        decorLocationUpdated = false
        if (!inputViewStarted || inputDeviceMgr.isVirtualKeyboard) return
        // till the field tells its cursor, or for good where it never does
        anchorToCorner()
        currentInputConnection?.monitorCursorAnchor()
    }

    override fun onUpdateCursorAnchorInfo(info: CursorAnchorInfo) {
        // avoid calling `decorView.getLocationOnScreen` repeatedly
        if (!decorLocationUpdated) {
            updateDecorLocation()
        }
        if (inputDeviceMgr.isVirtualKeyboard) return petCursor(info)
        candidatesView?.updateCursorAnchor(info, decorLocation, contentSize)
    }

    /** A pet standing above, shown, fades over the text's cursor: with the keys on screen nothing else reads it. */
    fun petFollowsCursor(on: Boolean) {
        if (inputDeviceMgr.isVirtualKeyboard) currentInputConnection?.monitorCursorAnchor(on, insertionOnly = true)
    }

    private val petCursorPoints = FloatArray(4)

    private fun petCursor(info: CursorAnchorInfo) {
        val pet = inputView?.abovePet
        val board = inputView?.voiceBoard?.takeIf { it.asksCursor }
        if (pet == null && board == null) return
        petCursorPoints[0] = info.insertionMarkerHorizontal
        petCursorPoints[1] = info.insertionMarkerTop
        petCursorPoints[2] = info.insertionMarkerHorizontal
        petCursorPoints[3] = info.insertionMarkerBottom
        if (petCursorPoints.any(Float::isNaN)) return pet?.cursorAt(Float.NaN, Float.NaN, Float.NaN) ?: Unit
        info.matrix.mapPoints(petCursorPoints)
        board?.cursorAt(petCursorPoints[1] - decorLocation[1], petCursorPoints[3] - decorLocation[1])
        pet?.cursorAt(petCursorPoints[0] - decorLocation[0], petCursorPoints[1] - decorLocation[1], petCursorPoints[3] - decorLocation[1])
    }

    private var codeClick: Job? = null

    /**
     * As on the row: a key still queued that changed the code leaves the place [at] nowhere meant, and so does a later
     * report of the field's cursor.
     */
    private fun tapCodeInField(at: Int) {
        val index = editingSession.cursorUpdateIndex
        val tapped = placedPanel.preedit.toString()
        postFcitxJob {
            if (index == editingSession.cursorUpdateIndex && inputPanelCached.preedit.toString() == tapped) tapCode(at)
        }
    }

    /**
     * A tap where the cursor already is moves none, and only onViewClicked tells of it: the syllable listed there is let
     * go. One that moves it is reported just after the click, with the editor's next frame.
     */
    private fun codeClicked() {
        codeClick?.cancel()
        if (!editingSession.codeInField || placedPanel.syllableListed < 0) return
        val panel = placedPanel
        codeClick = lifecycleScope.launch {
            delay(CODE_CLICK_MS)
            if (placedPanel !== panel || !editingSession.codeInField) return@launch
            val code = panel.preedit.toString()
            // where the panel put the field's cursor: the syllable may have been tapped on the strip
            tapCodeInField(code.codePointCount(0, panel.preedit.cursor.coerceIn(0, code.length)))
        }
    }

    private fun handleCursorUpdate(update: RustEditing.CursorUpdate) {
        when (update) {
            RustEditing.CursorUpdate.None -> {}
            RustEditing.CursorUpdate.ResetIfNotEmpty -> {
                postFcitxJob {
                    if (!isEmpty()) {
                        Timber.d("handleCursorUpdate: reset")
                        reset()
                    }
                }
                tellContextLater()
            }
            is RustEditing.CursorUpdate.MovePreeditCursor -> {
                // only then is a hop back here worth the keys queued behind it on fcitx's thread
                val codeInField = editingSession.codeInField
                if (update.lists) tapCodeInField(update.codePointPosition)
                postFcitxJob {
                    // onUpdateSelection lags behind fast typing (long-press backspace): only the latest report moves the cursor
                    if (update.updateIndex != editingSession.cursorUpdateIndex) return@postFcitxJob
                    Timber.d("handleCursorUpdate: move fcitx cursor to ${update.codePointPosition}")
                    if (!update.lists) moveCursor(update.codePointPosition)
                    if (!codeInField) return@postFcitxJob
                    withContext(Dispatchers.Main) {
                        // the panel placed last, on this thread: one taken on fcitx's may be a key behind
                        val panel = placedPanel
                        if (panel.code && editingSession.codeInField) editingSession.writeCode(inFieldCode(panel)) { it.toSpannedString(highlightColor) }
                    }
                }
            }
            RustEditing.CursorUpdate.FocusOutIn -> {
                postFcitxJob { focusOutIn() }
                tellContextLater()
            }
        }
    }

    private val textBeforeCursor = { editingSession.beforeCode(currentInputConnection?.getTextBeforeCursor(ContextChars, 0)) }
    private val textAfterCursor = { editingSession.afterCode(currentInputConnection?.getTextAfterCursor(Action.Context.HOST_CHARS, 0)) }

    // a read queued behind a newer one, or from a field since left, is not made
    private val contextReads = ContextReads()

    /** Not read at all in a password or other sensitive field. See [RustEditing.Policy.told]. */
    private fun tellContext(
        before: () -> CharSequence? = textBeforeCursor,
        after: () -> CharSequence? = textAfterCursor,
        started: Boolean = false,
        selected: Boolean = selection.latest.isNotEmpty(),
    ) {
        contextReads.ask()
        val context = fieldPolicy.told(before, after, started, selected) ?: return
        val learning = !fieldPolicy.sensitive
        postFcitxJob { tell(context, learning) }
    }

    /**
     * Read once fcitx gets to it, so of a burst (held arrow or Backspace) only the last waits on the
     * editor; still ahead of any key queued after the report.
     */
    private fun tellContextLater() {
        val read = contextReads.ask()
        postFcitxJob {
            val told = withContext(Dispatchers.Main) {
                if (!contextReads.isLatest(read)) null
                else {
                    val selected = selection.latest.isNotEmpty()
                    fieldPolicy.told(textBeforeCursor, textAfterCursor, selected = selected)
                        ?.let { it to !fieldPolicy.sensitive }
                }
            }
            if (told != null) tell(told.first, told.second)
        }
    }

    private fun updateComposingText(text: FormattedText) {
        // an empty preedit (a reset before voice's commit) leaves voice's text for the commit to replace
        if (text.isEmpty() && editingSession.kind != RustEditing.Kind.TEXT) return
        if (editingSession.codeInField) {
            editingSession.leaveComposition()
            syncCodePlace()
        }
        editingSession.updateComposingText(text) { it.toSpannedString(highlightColor) }
    }

    // a terminal shows no composing text (Termux's buffer is sent only on a commit); over a selection it would replace
    // the selected text, gone though the talk is cancelled
    val voiceComposes get() = !editingSession.hasComposingText && selection.latest.isEmpty() && !inPasswordField &&
        currentInputEditorInfo?.isClassNull() == false

    val voiceOwnsComposing get() = editingSession.provisional || !editingSession.hasComposingText && selection.latest.isEmpty()

    fun sameField(said: EditorInfo?, now: EditorInfo? = currentInputEditorInfo): Boolean = said != null && now != null &&
        VoiceCommit.sameField(said.fieldIdentity(), now.fieldIdentity(), said === now)


    fun watchVoice(taken: ((how: RustEditing.Taken) -> Unit)?) {
        editingSession.provisionalTaken = { how ->
            // the next talk may have begun before the posted text is in: what composes is still that one's till the next composes
            postedVoice?.takeIf { it.shown == voiceComposed }?.how = how
            taken?.invoke(how)
        }
    }

    /** One batch, so the app sees one change, not the tail gone for a moment. Whether [composing] shows in the field. */
    fun voiceHeard(type: String, composing: String): Boolean {
        var composes = false
        fieldEditor.batchEdit {
            if (type.isNotEmpty()) commitVoice(type)
            composes = composeVoice(composing)
        }
        return composes
    }

    /** The text itself, as English's word is (specs/pitfalls.md); its commit through fcitx replaces it. Whether it shows. */
    fun composeVoice(text: String): Boolean {
        if (!voiceOwnsComposing) return false
        voiceComposed = text
        editingSession.updateComposingText(
            if (text.isEmpty()) FormattedText.Empty else FormattedText(arrayOf(text), intArrayOf(0), -1),
            provisional = true,
        )
        return text.isNotEmpty()
    }

    /** What voice last composed in the field. */
    var voiceComposed = ""
        private set

    /**
     * Not through fcitx: posted, it would land after the tail composed next or after the connection
     * went. An engine's preedit is finished in place first.
     */
    fun commitVoice(text: String) {
        if (editingSession.codeInField) {
            editingSession.leaveComposition(fallBack = true)
        } else if (editingSession.composing.isNotEmpty() && !editingSession.provisional) {
            finishComposing()
        }
        voiceAsk.voice(voiceAsk.talkNow) { commitText(text) }
    }

    fun finishComposing() = editingSession.finishComposition()

    @RequiresApi(Build.VERSION_CODES.R)
    override fun onCreateInlineSuggestionsRequest(uiExtras: Bundle): InlineSuggestionsRequest? {
        // nowhere on 悬浮语音键盘 for them; asked before its field's keyboard starts, the board up may be the last one's
        if (!inputDeviceMgr.isVirtualKeyboard || inputView?.voiceBoard?.showsIn(currentInputEditorInfo) == true) return null
        return InlineSuggestionsUi.request(this, ThemeManager.activeTheme)
    }

    @RequiresApi(Build.VERSION_CODES.R)
    override fun onInlineSuggestionsResponse(response: InlineSuggestionsResponse): Boolean {
        if (!inputDeviceMgr.isVirtualKeyboard) return false
        return inputView?.handleInlineSuggestions(response) == true
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        Timber.d("onFinishInputView: finishingInput=$finishingInput")
        editingSession.commits.forget()
        decorLocationUpdated = false
        inputViewStarted = false
        inputDeviceMgr.onFinishInputView()
        markOffers.end()
        inputView?.finishInput(finishingInput)
        candidatesView?.dismissCandidateMenu()
        currentInputConnection?.apply {
            // voice's tail is taken away, not left as text: its talk types or drops it. The field's own
            // composing region is let go too, whatever the session holds
            if (editingSession.kind == RustEditing.Kind.TEXT) finishComposingText() else editingSession.leaveComposition()
            monitorCursorAnchor(false)
        }
        editingSession.resetComposingState()
        syncCodePlace()
        passwordKept.finishing(SystemClock.uptimeMillis())
        val field = fieldRun
        if (!resizeKept.finishing(SystemClock.uptimeMillis())) postFcitxJob { focusOut(field) { focusOutIn() } }
        contextDropped = true
        hideStatusIcon()
        showingDialog?.dismiss()
    }

    override fun onFinishInput() {
        terminalSlowTill = 0L
        Timber.d("onFinishInput")
        inkField.ends()
        // a talk with the keyboard already hidden: what was heard typed now, while the connection is that field's
        inputView?.hold?.inputEnded(BaseInputView.Hold.InputEnd.LEFT)
        // before the connection goes (the framework would keep it as text)
        if (editingSession.provisional) editingSession.updateComposingText(FormattedText.Empty)
        if (editingSession.codeInField) editingSession.leaveComposition()
        editingSession.codeFinishesInput()
        syncCodePlace()
        passwordKept.finishing(SystemClock.uptimeMillis())
        val field = fieldRun
        if (!resizeKept.finishing(SystemClock.uptimeMillis())) {
            postFcitxJob {
                focusOut(field) { focus(false) }
            }
        }
        capabilityFlags = CapabilityFlags.DefaultFlags
        startedWith = null
        clearedText.forget()
        // the same field's touch keyboard put away finishes no input
        cursorField = null
        editingSession.forgetPosted()
        contextReads.forget()
        forgetSum()
        fieldPolicy.finish()
        settle { drop() }
        voiceAsk.reset()
        postFcitxJob { voiceEditsEnd() }
    }

    override fun onUnbindInput() {
        keyEventRelay.clear()
        // currentInputBinding can be null on some devices under some special Multi-screen mode
        val uid = currentInputBinding?.uid ?: return
        Timber.d("onUnbindInput: uid=$uid")
        // the focus out after a turn waits; this one ends what was written then
        val field = fieldRun
        postFcitxJob { focusOut(field) { deactivate(uid) } }
    }

    override fun onDestroy() {
        if (BoardLog.opened === boardOpened) BoardLog.opened = null
        if (EngineNotices.sayer === engineSayer) EngineNotices.sayer = null
        KeyboardPages.over()
        editingSession.kept.cancel()
        // its wake posted takes the service with it till it runs
        keptWake.rewake()
        getSystemService(InputManager::class.java).unregisterInputDeviceListener(inputDeviceListener)
        watchedPrefs.forEach { (pref, listener) -> pref.unregisterOnChangeListener(listener) }
        keyboardStylePrefs.forEach { it.unregisterOnChangeListener(keyboardStyleListener) }
        prefs.candidates.unregisterOnChangeListener(recreateCandidatesViewListener)
        ThemeManager.removeOnChangedListener(onThemeChangeListener)
        InputFeedbacks.releaseSounds()
        // learned as the service goes, not at a hide: the same field may come back. A killed process loses it
        addressLearning.end(AddressStore.forgotten)?.let(AddressStore::learn)
        settle { drop() }
        super.onDestroy()
        // Fcitx might be used in super.onDestroy()
        HostDaemon.disconnect(javaClass.name)
    }

    private var showingDialog: Dialog? = null

    fun showDialog(dialog: Dialog) {
        showingDialog?.dismiss()
        dialog.window?.also {
            it.attributes.apply {
                token = decorView.windowToken
                type = WindowManager.LayoutParams.TYPE_APPLICATION_ATTACHED_DIALOG
            }
            it.addFlags(
                WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM or WindowManager.LayoutParams.FLAG_DIM_BEHIND
            )
            it.setDimAmount(styledFloat(android.R.attr.backgroundDimAmount))
        }
        dialog.setOnDismissListener {
            // told after the next one is shown, where that took its place
            if (showingDialog === dialog) showingDialog = null
        }
        dialog.show()
        showingDialog = dialog
    }

    @Suppress("ConstPropertyName")
    companion object {
        private const val LINE_REACH = 256

        private const val ORDER_CHANGED_MS = 8000L

        private const val SUM_HELD_MS = 200L

        // past the frame a tap's cursor is told with
        private const val CODE_CLICK_MS = 100L

        private const val SLOW_ANSWER_MS = 500L
        private const val SLOW_KEPT_MS = 10_000L
        private const val NEVER = -SUM_HELD_MS

        private const val IGNORED_CHANGES = ActivityInfo.CONFIG_KEYBOARD or ActivityInfo.CONFIG_KEYBOARD_HIDDEN or ActivityInfo.CONFIG_UI_MODE

        // ActivityInfo.CONFIG_WINDOW_CONFIGURATION, hidden: every resize of the window carries it, and alone (a turn by
        // 180°) it resizes nothing, as super's diffPublicOnly has it
        private const val CONFIG_WINDOW_CONFIGURATION = 0x20000000
        // the density too: a foldable's two screens may differ in dpi, and the views made anew read the new one
        private const val RESIZE_CHANGES = ActivityInfo.CONFIG_SCREEN_SIZE or ActivityInfo.CONFIG_SMALLEST_SCREEN_SIZE or
            ActivityInfo.CONFIG_SCREEN_LAYOUT or ActivityInfo.CONFIG_ORIENTATION or ActivityInfo.CONFIG_DENSITY

        private const val UNWRITTEN_MS = 8000L

        // waiting for a keyboard to be offered on
        private const val UNWRITTEN_KEPT_MS = 5 * 60_000L

        // on the notice's one line
        private const val UNWRITTEN_SHOWN = 24

        const val DefaultHighlightColor = 0x008577  // material_deep_teal_500
        const val ContextChars = Action.Context.HOST_CHARS
        const val CALCULATION_CHARS = 128
    }
}

// every flag passed: each defaults to false at engineContext, so one left out is silently off
internal suspend fun HostApi.tell(c: Action.Context, learning: Boolean) =
    engineContext(
        c.before, learning, cleared = c.cleared, started = c.started,
        after = c.after, selected = c.selected, said = c.said,
    )

internal fun EditorInfo.fieldIdentity() =
    VoiceCommit.Field(packageName, fieldId, inputType, fieldName, hintText?.toString())
