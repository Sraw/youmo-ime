/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import android.content.Context
import android.os.Build
import android.os.SystemClock
import android.util.Size
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.PopupMenu
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InlineSuggestion
import android.view.inputmethod.InlineSuggestionsResponse
import android.widget.FrameLayout
import android.widget.ViewAnimator
import android.widget.inline.InlineContentView
import androidx.annotation.Keep
import androidx.annotation.RequiresApi
import androidx.annotation.VisibleForTesting
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CapabilityFlag
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.pinyin.MergedDictionary
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.rs.RustBarState
import org.fcitx.fcitx5.android.engine.rs.RustCodeRowHeight
import org.fcitx.fcitx5.android.engine.rs.RustExpandButton
import org.fcitx.fcitx5.android.engine.rs.RustIdleBar
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.address.AddressStrip
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.State.ClickToAttachWindow
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.State.ClickToDetachWindow
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.State.Hidden
import org.fcitx.fcitx5.android.input.bar.ui.CandidateUi
import org.fcitx.fcitx5.android.input.bar.ui.IdleUi
import org.fcitx.fcitx5.android.input.bar.ui.TitleUi
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.candidates.expanded.window.GridExpandedCandidateWindow
import org.fcitx.fcitx5.android.input.candidates.horizontal.HorizontalCandidateComponent
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunksWindow
import org.fcitx.fcitx5.android.input.clipboard.ClipboardWindow
import org.fcitx.fcitx5.android.input.dependency.UniqueViewComponent
import org.fcitx.fcitx5.android.input.dependency.context
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.imeScope
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.editing.TextEditingWindow
import org.fcitx.fcitx5.android.input.keyboard.CodeRowHeight
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.CustomGestureView
import org.fcitx.fcitx5.android.input.keyboard.HandwritingMode
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.learning.UndoChip
import org.fcitx.fcitx5.android.utils.AppUtil
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneTrace
import org.fcitx.fcitx5.android.input.popup.PopupComponent
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.fcitx.fcitx5.android.input.preedit.PreeditComponent
import org.fcitx.fcitx5.android.input.status.PanelActions
import org.fcitx.fcitx5.android.input.status.StatusAreaWindow
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.scene.engine.section
import org.fcitx.fcitx5.android.utils.appContext
import org.mechdancer.dependency.DynamicScope
import org.mechdancer.dependency.manager.must
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import java.util.concurrent.Executor
import kotlin.coroutines.resume
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards

class KawaiiBarComponent : UniqueViewComponent<KawaiiBarComponent, FrameLayout>(),
    InputBroadcastReceiver {

    private val context by manager.context()
    private val theme by manager.theme()
    private val service by manager.inputMethodService()
    private val imeScope by manager.imeScope()
    private val windowManager: InputWindowManager by manager.must()
    private val horizontalCandidate: HorizontalCandidateComponent by manager.must()
    private val commonKeyActionListener: CommonKeyActionListener by manager.must()
    private val popup: PopupComponent by manager.must()

    private val fcitx: HostConnection by manager.fcitx()

    private val prefs = AppPrefs.getInstance()

    private val toolbarButtons = prefs.internal.toolbarButtons

    private val toolbarExpandButton = prefs.internal.toolbarExpandButton

    private val panelActions by lazy { PanelActions(context, service, fcitx, imeScope, windowManager) }

    // 简繁 is one of them, where the input method has it
    private var statusEntries: List<StatusEntry> = emptyList()

    @Keep
    private val onToolbarButtonsUpdateListener = ManagedPreference.OnChangeListener<String> { _, _ -> arrangeButtons() }

    @Keep
    private val onToolbarExpandUpdateListener = ManagedPreference.OnChangeListener<Boolean> { _, _ -> arrangeButtons() }

    // set elsewhere too (the ⋯ panel, the one-handed full-width button): the buttons lit as it is
    @Keep
    private val onToggleUpdateListener = ManagedPreference.OnChangeListener<Any> { _, _ -> showToggles() }

    // flipped here, read by the keyboard (BaseKeyboard)
    private val handwritingOpen = prefs.internal.handwritingOpen

    @Keep
    private val onHandwritingUpdateListener = ManagedPreference.OnChangeListener<Boolean> { _, _ ->
        showToggles()
        showCandidateHandwriting()
    }

    @Keep private val onFilterKindUpdateListener = ManagedPreference.OnChangeListener<Any> { _, _ -> showToneMark() }

    private val clipboardSuggestion = prefs.clipboard.clipboardSuggestion
    private val clipboardMaskSensitive by prefs.clipboard.clipboardMaskSensitive
    private val clipboardMoveUsedFirst by prefs.clipboard.clipboardMoveUsedFirst

    private var clipboardTimeoutJob: Job? = null

    private var inlineSuggestionsJob: Job? = null

    private val idle = RustIdleBar()

    private var capabilities = 0L

    // the global lastEntry may be set after the listeners are told, or be another's by then
    private var shownEntry: ClipboardEntry? = null

    @Keep
    private val onClipboardUpdateListener =
        ClipboardManager.OnClipboardUpdateListener {
            if (!clipboardSuggestion.getValue()) return@OnClipboardUpdateListener
            imeScope.launch {
                shownEntry = it
                if (it.text.isNotEmpty()) {
                    val masked = it.sensitive && clipboardMaskSensitive
                    idleUi.clipboardUi.text.text = RustBarRules.clipPreview(it.text, masked)
                    // its pieces would show what the dots hide
                    idleUi.clipboardUi.offerSplit(!masked)
                }
                idle.copied(it.text.isEmpty(), SystemClock.uptimeMillis())
                timeClipboard()
                evalIdleUiState()
            }
        }

    @Keep
    private val onClipboardSuggestionUpdateListener =
        ManagedPreference.OnChangeListener<Boolean> { _, it ->
            if (!it) {
                dropClip()
            }
        }

    // the first start after an older build compiles its dictionaries (a minute for 1.9 million words):
    // typing goes on without them, the idle bar says how far, a notice when they are in
    private fun showDictionaryUpgrade(ui: IdleUi) {
        imeScope.launch {
            MergedDictionary.work.collect { work ->
                val upgrade = work?.takeIf { it.kind == MergedDictionary.Kind.UPGRADE }
                ui.showWork(upgrade?.let { context.getString(R.string.dict_upgrading, it.percent) }, upgrade?.percent ?: 0)
            }
        }
        imeScope.launch {
            MergedDictionary.done.collect { (kind, ok) ->
                // a failure stays, as failures do; a success is a plain line
                if (kind == MergedDictionary.Kind.UPGRADE) {
                    if (ok) service.say(R.string.dict_upgraded)
                    else service.say(service.getString(R.string.dict_upgrade_failed), steady = true)
                }
            }
        }
    }

    private fun timeClipboard() {
        clipboardTimeoutJob?.cancel()
        if (idle.wakeAt == KeyGesture.NEVER) return
        clipboardTimeoutJob = imeScope.launch {
            delay(idle.wakeAt - SystemClock.uptimeMillis())
            idle.dropClip()
            evalIdleUiState()
        }
    }

    private fun dropClip() {
        idle.dropClip()
        timeClipboard()
        evalIdleUiState()
    }

    private fun evalIdleUiState(fromUser: Boolean = false) {
        idle.decide(idleUi.moreOnly)?.let { idleUi.updateState(it, fromUser) }
    }

    private val hideKeyboardCallback = View.OnClickListener {
        service.requestHideSelf(0)
    }

    private val swipeDownExpandCallback = CustomGestureView.OnGestureListener { _, e ->
        RustBarRules.hides(e).also { if (it) service.requestHideSelf(0) }
    }

    private val swipeHideKeyboardCallback = CustomGestureView.OnGestureListener { v, e ->
        require(v is ToolButton)
        val rtl = context.resources.configuration.layoutDirection != View.LAYOUT_DIRECTION_LTR
        val button = HideSwipe.Button(v.width, v.height, v.swipeThresholdX, v.swipeThresholdY)
        val answer = RustBarRules.hideSwipe(e, button, idle.offersNumberRow, rtl)
        // a theme's icon is no arrow to turn
        if (!v.themed) answer.turn?.let { v.iconRotation = it }
        when (answer.does) {
            HideSwipe.Does.Hide -> service.requestHideSelf(0)
            HideSwipe.Does.NumberRow -> askNumberRow(true)
            null -> {}
        }
        answer.does != null
    }

    private val addressStrip by lazy { AddressStrip(context, theme, service) }

    private val idleUi: IdleUi by lazy {
        IdleUi(context, theme, popup, commonKeyActionListener).apply {
            emptyBar.addView(addressStrip.view, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
            menuButton.setOnClickListener {
                // 清掉最近's spans, anchored to a button going away
                panelActions.dismiss()
                // ⋯ itself, over a clipboard suggestion too
                if (idleUi.moreOnly) return@setOnClickListener windowManager.attachWindow(StatusAreaWindow())
                idle.menuTapped(SystemClock.uptimeMillis())?.let { idleUi.updateState(it, fromUser = true) }
                timeClipboard()
            }
            onSwipedAcross = {
                panelActions.dismiss()
                idle.swiped(SystemClock.uptimeMillis())?.let { idleUi.updateState(it, fromUser = true) }
                timeClipboard()
            }
            onButtonMade = { button, made ->
                val action: ((View) -> Unit)? = when (button) {
                    // set where it is made, in IdleUi
                    ToolbarButton.Emoji -> null
                    ToolbarButton.Hide -> {
                        made.apply {
                            setOnClickListener(hideKeyboardCallback)
                            swipeEnabled = true
                            swipeThresholdY = dp(heightDp(context).toFloat())
                            swipeThresholdX = swipeThresholdY
                            onGestureListener = swipeHideKeyboardCallback
                        }
                        null
                    }
                    ToolbarButton.CursorLeft, ToolbarButton.CursorRight -> tap(button).also { step ->
                        made.repeatEnabled = true
                        made.onRepeatListener = step
                    }
                    else -> tap(button)
                }
                action?.let { made.setOnClickListener(it) }
                setLongPress(button, made)
                showToggle(button, made)
            }
            clipboardUi.suggestionView.apply {
                setOnClickListener {
                    shownEntry?.let {
                        if (!service.pasteText(it.text)) return@setOnClickListener
                        if (clipboardMoveUsedFirst) service.lifecycleScope.launch { ClipboardManager.used(listOf(it.id)) }
                    }
                    dropClip()
                }
                setOnLongClickListener {
                    shownEntry?.let { windowManager.attachWindow(ClipboardChunksWindow(it.text, it.id, page = null)) }
                    dropClip()
                    true
                }
            }
            calculationUi.resultView.setOnClickListener { takeCalculation(replaces = true) }
            calculationUi.writtenView.setOnClickListener { takeCalculation(replaces = false) }
            // back to a password's toolbar
            numberRowCollapsed = { askNumberRow(false) }
        }
    }

    private val candidateUi by lazy {
        CandidateUi(context, theme, horizontalCandidate.view).apply {
            expandButton.apply {
                swipeEnabled = true
                swipeThresholdY = dp(heightDp(context).toFloat())
                onGestureListener = swipeDownExpandCallback
                // with candidates shown the bar has no ⌄ of its own: this one hides the keyboard when held
                setOnLongClickListener {
                    service.requestHideSelf(0)
                    true
                }
            }
            dropPredictionsButton.setOnClickListener { service.dropPredictions() }
            // to the engine as the host's own key: the code is its session's
            auxCodeButton.setOnClickListener {
                commonKeyActionListener.listener.onKeyAction(KeyAction.SymAction(KeySym(UNICODE + Keyboard.FILTER_AUX)), KeyActionListener.Source.Keyboard)
            }
            // there only while handwriting is on: a tap turns it off
            handwritingButton.setOnClickListener { flipHandwriting() }
            handwritingButton.setOn(true)
        }
    }

    private val titleUi by lazy {
        TitleUi(context, theme)
    }

    private val face = RustBarState(::switchUiByState)

    val expandButton = RustExpandButton {
        when (it) {
            ClickToAttachWindow -> {
                setExpandButtonToAttach()
                setExpandButtonEnabled(true)
            }
            ClickToDetachWindow -> {
                setExpandButtonToDetach()
                setExpandButtonEnabled(true)
            }
            Hidden -> {
                setExpandButtonEnabled(false)
            }
        }
    }

    // set expand candidate button to create expand candidate
    private fun setExpandButtonToAttach() {
        candidateUi.expandButton.setOnClickListener {
            windowManager.attachWindow(GridExpandedCandidateWindow())
        }
        candidateUi.expandButton.setIcon(BarIcons.CANDIDATES_EXPAND)
        candidateUi.expandButton.contentDescription = context.getString(R.string.expand_candidates_list)
    }

    // set expand candidate button to close expand candidate
    private fun setExpandButtonToDetach() {
        candidateUi.expandButton.setOnClickListener {
            windowManager.attachWindow(KeyboardWindow)
        }
        candidateUi.expandButton.setIcon(BarIcons.CANDIDATES_COLLAPSE)
        candidateUi.expandButton.contentDescription = context.getString(R.string.hide_candidates_list)
    }

    // should be used with setExpandButtonToAttach or setExpandButtonToDetach
    private fun setExpandButtonEnabled(enabled: Boolean) {
        candidateUi.expandButton.visibility = if (enabled) View.VISIBLE else View.INVISIBLE
    }

    private fun switchUiByState(state: KawaiiBarStateMachine.State) {
        val index = state.ordinal
        if (view.displayedChild == index) return
        val new = view.getChildAt(index)
        if (new != titleUi.root) {
            titleUi.setReturnButtonOnClickListener { }
            titleUi.setTitle("")
            titleUi.removeExtension()
        }
        view.displayedChild = index
    }

    fun shownButton(button: ToolbarButton): View? = idleUi.madeButton(button)?.takeIf {
        view.currentView === idleUi.root && idleUi.onScreen(button) && it.isShown
    }

    /** The move itself only works with TalkBack on. */
    @VisibleForTesting
    internal var talkBackFocused: View? = null

    /** Once the bar is laid out (the view remade for a style). */
    fun focusForTalkBack(button: ToolbarButton) {
        view.post {
            val b = shownButton(button) ?: return@post
            talkBackFocused = b
            b.performAccessibilityAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null)
        }
    }

    /** The bar's end buttons' slot, ⌄'s and the menu key's: the wider of the toolbar's and the words'. */
    val endSlotPx: Int get() = maxOf(idleUi.cellPx, context.dp(buttonWidthDp(context)))

    /**
     * A pet in the bar at its [start] end or its end (null: none), [px] wide with its gap, just inside the end buttons'
     * [endSlotPx]: they stay where they are, the words and the toolbar give it the width.
     */
    fun petRoom(start: Boolean?, px: Int) {
        val reach = endSlotPx + px
        val s = if (start == true) reach else 0
        val e = if (start == false) reach else 0
        idleUi.petRoom(s, e)
        // the words have no button at their start; at their end, ⌄ is a button wide
        candidateUi.petRoom(s, if (e > 0) e - context.dp(buttonWidthDp(context)) else 0)
    }

    override val view by lazy {
        // its colour is InputView's barBackground's
        ViewAnimator(context).apply {
            add(idleUi.root, lParams(matchParent, matchParent))
            add(candidateUi.root, lParams(matchParent, matchParent))
            add(titleUi.root, lParams(matchParent, matchParent))
            // the input view replaced: 清掉最近's spans go with it
            addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
                override fun onViewAttachedToWindow(v: View) = Unit
                override fun onViewDetachedFromWindow(v: View) = panelActions.dismiss()
            })
        }
    }

    override fun onScopeSetupFinished(scope: DynamicScope) = SceneTrace.section("bar setup") {
        showDictionaryUpgrade(idleUi)
        // 单词提示 is set from the settings page too, with the keyboard up
        imeScope.launch { EngineState.englishSuggests.drop(1).collect { showToggles() } }
        imeScope.launch {
            EngineState.filter.collect {
                candidateUi.auxCodeButton.visibility = if (it.auxOffered) View.VISIBLE else View.GONE
                candidateUi.auxCodeButton.setOn(it.auxOn)
                showToneMark()
            }
        }
        ClipboardManager.lastEntry?.let {
            val now = System.currentTimeMillis()
            if (RustBarRules.clipRecent(it.timestamp, now)) {
                onClipboardUpdateListener.onUpdate(it)
            }
        }
        ClipboardManager.addOnUpdateListener(onClipboardUpdateListener)
        clipboardSuggestion.registerOnChangeListener(onClipboardSuggestionUpdateListener)
        toolbarButtons.registerOnChangeListener(onToolbarButtonsUpdateListener)
        toolbarExpandButton.registerOnChangeListener(onToolbarExpandUpdateListener)
        // 普通 and 单手 slid, not remade
        ThemeManager.prefs.keyboardStylePortrait.registerOnChangeListener(onToggleUpdateListener)
        ThemeManager.prefs.keyboardStyleLandscape.registerOnChangeListener(onToggleUpdateListener)
        prefs.internal.useHabits.registerOnChangeListener(onToggleUpdateListener)
        handwritingOpen.registerOnChangeListener(onHandwritingUpdateListener)
        prefs.internal.expandedFilterKind.registerOnChangeListener(onFilterKindUpdateListener)
        prefs.keyboard.keyDrawing.registerOnChangeListener(onFilterKindUpdateListener)
        statusEntries = fcitx.runImmediately { statusAreaCached }
        arrangeButtons()
    }

    /** Its toolbar as a new bar's, folded or not as set. */
    fun keyboardsRemade() {
        idleUi.remakeNumberRow()
        panelActions.dismiss()
        idle.keyboardsRemade()
        evalIdleUiState()
    }

    override fun onStartInput(info: EditorInfo, capFlags: CapabilityFlags) {
        panelActions.dismiss()
        idle.fieldStarted(capFlags.has(CapabilityFlag.Password))
        capabilities = capFlags.toLong()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            inlineSuggestionsJob?.cancel()
            idleUi.inlineSuggestionsBar.clear()
        }
        arrangeButtons()
        addressStrip.start(info, capFlags)
        evalIdleUiState()
    }

    override fun onFinishInput() = addressStrip.finish()

    // exhaustive, so a new button cannot go without one; the emoji's and the hide's are set as made (onButtonMade)
    @Suppress("CyclomaticComplexMethod")
    private fun tap(button: ToolbarButton): (View) -> Unit = when (button) {
        ToolbarButton.Emoji -> { _ ->
            commonKeyActionListener.listener.onKeyAction(KeyAction.PickerSwitchAction(), KeyActionListener.Source.Keyboard)
        }
        ToolbarButton.Hide -> { v -> hideKeyboardCallback.onClick(v) }
        ToolbarButton.Voice -> { _ -> commonKeyActionListener.voiceTap() }
        // greyed where it does not write (English, a password field), its tap saying so
        ToolbarButton.Handwriting -> { _ -> if (handwritingOffered()) flipHandwriting() else service.say(R.string.handwriting_not_here) }
        ToolbarButton.Undo, ToolbarButton.Redo -> { _ -> service.undo(redo = button == ToolbarButton.Redo) }
        ToolbarButton.CursorMove -> { _ -> windowManager.attachWindow(TextEditingWindow()) }
        ToolbarButton.Clipboard -> { _ -> windowManager.attachWindow(ClipboardWindow()) }
        ToolbarButton.More -> { _ -> windowManager.attachWindow(StatusAreaWindow()) }
        ToolbarButton.TradSimp, ToolbarButton.FullWidth, ToolbarButton.Punctuation -> { _ -> statusEntry(button)?.let(panelActions::activate) }
        ToolbarButton.Floating -> { _ -> panelActions.toggleFloating() }
        // resized where it is, not taken back to its letters
        ToolbarButton.OneHanded -> { _ -> panelActions.toggleOneHanded(fromBar = true) }
        ToolbarButton.Habits -> { _ -> panelActions.toggleHabits() }
        ToolbarButton.ClearRecent -> { v -> panelActions.clearRecent(v) }
        ToolbarButton.Theme -> { _ -> panelActions.themes() }
        ToolbarButton.InputMethodSettings -> { _ -> panelActions.inputMethodSettings() }
        ToolbarButton.KeySettings -> { _ -> panelActions.keys() }
        ToolbarButton.Keyboard -> { v -> panelActions.chooseKeyboard(v) }
        // as a long press on 符: what is typed goes in first
        ToolbarButton.QuickPhrase -> { _ ->
            commonKeyActionListener.listener.onKeyAction(KeyAction.QuickPhraseAction, KeyActionListener.Source.Keyboard)
        }
        ToolbarButton.WordHint -> { _ -> panelActions.toggleWordHint() }
        ToolbarButton.NumberRow -> { _ -> askNumberRow(true) }
        ToolbarButton.CursorLeft -> { _ -> service.sendCombinationKeyEvents(KeyEvent.KEYCODE_DPAD_LEFT) }
        ToolbarButton.CursorRight -> { _ -> service.sendCombinationKeyEvents(KeyEvent.KEYCODE_DPAD_RIGHT) }
        ToolbarButton.KeySound, ToolbarButton.Vibration -> { _ ->
            panelActions.toggleFeedback(sound = button == ToolbarButton.KeySound)
            showToggles()
        }
        // as 🌐 on the keys: what is typed left to the switch
        ToolbarButton.Globe -> { _ -> commonKeyActionListener.listener.onKeyAction(KeyAction.LangSwitchAction, KeyActionListener.Source.Keyboard) }
    }

    /** The 工具栏 command: the menu key's tap, there or taken off. */
    fun toggleToolbar() {
        panelActions.dismiss()
        if (idleUi.moreOnly) return windowManager.attachWindow(StatusAreaWindow())
        idle.menuTapped(SystemClock.uptimeMillis())?.let { idleUi.updateState(it, fromUser = true) }
        timeClipboard()
    }

    // where it is now: on the toolbar the menu of where it goes; pinned, 🌐's list and an arrow's repeat as before
    private fun setLongPress(button: ToolbarButton, made: ToolButton) {
        val menu = RustBarRules.longPressIsMenu(toolbarButtons.getValue(), button)
        if (button == ToolbarButton.CursorLeft || button == ToolbarButton.CursorRight) made.repeatEnabled = !menu
        made.setOnLongClickListener(
            when {
                menu -> View.OnLongClickListener { v -> showButtonMenu(button, v, panelActions) {}.let { true } }
                button == ToolbarButton.Globe -> View.OnLongClickListener {
                    commonKeyActionListener.listener.onKeyAction(KeyAction.ShowInputMethodPickerAction, KeyActionListener.Source.Keyboard)
                    true
                }
                else -> null
            }
        )
    }

    private fun room() = ToolbarConfig.Room(idleUi.root.width, context.dp(buttonWidthDp(context)), menuShown(context), idleUi.reserved)

    /**
     * Where [button] may go; null, one no bar can have (an engine's own in ⋯'s panel): the settings page's way alone.
     * [changed]: the bar arranged anew, by the undo too.
     */
    fun showButtonMenu(button: ToolbarButton?, anchor: View, actions: PanelActions, changed: () -> Unit) {
        val popup = PopupMenu(context, anchor)
        button?.let { RustBarRules.toolbarMenu(toolbarButtons.getValue(), it, room()) }?.let { menu ->
            // worked out with every button on offer: one with a slot now for lack of another is on the toolbar all the same
            val here = menu.here ?: ToolbarConfig.Place.Toolbar.takeIf { button !in overflow }
            for ((place, fits) in menu.places) if (place != here) {
                popup.menu.add(ToolbarPlaces.choice(context, place, fits)).setEnabled(fits).setOnMenuItemClickListener {
                    choose(button, place, changed)
                    true
                }
            }
        }
        popup.menu.add(R.string.toolbar_settings).setOnMenuItemClickListener {
            AppUtil.launchMainToToolbar(context)
            true
        }
        actions.show(popup)
    }

    // saved and laid out at once, said with its undo, which leaves a bar changed since alone
    private fun choose(button: ToolbarButton, place: ToolbarConfig.Place, changed: () -> Unit) {
        val before = toolbarButtons.getValue()
        val moved = RustBarRules.toolbarMoved(before, button, place, room()) ?: return service.say(R.string.toolbar_drop_full)
        toolbarButtons.setValue(moved.stored)
        changed()
        val undo = UndoChip.Undo({
            if (toolbarButtons.getValue() == moved.stored) {
                toolbarButtons.setValue(before)
                changed()
            }
        })
        service.say(ToolbarPlaces.said(context, button, place, moved.displaced), undo)
    }

    private fun askNumberRow(asked: Boolean) {
        idle.askNumberRow(asked)
        evalIdleUiState(fromUser = true)
    }

    private val overflow: List<ToolbarButton> get() = idleUi.overflow

    /** ⋯'s panel, in order: the toolbar's with no slot first. [entries]: the engine's toggles there are now. */
    fun panel(entries: List<StatusEntry>): List<ToolbarButton> {
        val own = RustBarRules.toolbar(toolbarButtons.getValue(), situation(entries)).panel
        return overflow - own.toSet() + own
    }

    /** 手写 not where it does not write; greyed in ⋯'s panel as on the bar. */
    fun available(button: ToolbarButton) = button != ToolbarButton.Handwriting || handwritingOffered()

    fun lit(button: ToolbarButton) = when (button) {
        ToolbarButton.Handwriting -> handwritingOffered() && handwritingOpen.getValue()
        ToolbarButton.WordHint -> EngineState.englishSuggests.value
        ToolbarButton.KeySound, ToolbarButton.Vibration -> panelActions.feedbackOn(sound = button == ToolbarButton.KeySound)
        ToolbarButton.TradSimp, ToolbarButton.FullWidth, ToolbarButton.Punctuation -> statusEntry(button)?.active == true
        else -> false
    }

    /** [anchor]: the panel's cell. */
    fun press(button: ToolbarButton, anchor: View) = tap(button)(anchor)

    // the engine's toggle the button flips, where its status area has it
    private fun statusEntry(button: ToolbarButton, entries: List<StatusEntry> = statusEntries) =
        entries.firstOrNull { it.name == PanelActions.action(button) }

    /** A key's shortcut (KeyShortcutRunner). */
    fun press(button: ToolbarButton) = tap(button)(view)

    /** A key's shortcut (KeyShortcutRunner). */
    fun toggleCandidateReading() = panelActions.toggleCandidateReading()

    /** A key's shortcut (KeyShortcutRunner). */
    fun chooseKeyboard() = panelActions.chooseKeyboard(view)

    private fun situation(entries: List<StatusEntry>) = ToolbarConfig.Situation(
        // nothing said out loud goes into a password
        voice = !service.inPasswordField,
        tradSimp = statusEntry(ToolbarButton.TradSimp, entries) != null,
        oneHanded = panelActions.oneHandedOffered,
        keyboards = panelActions.keyboardsOffered,
        handwriting = handwritingOffered(),
        wordHint = RustBarRules.wordHintOffered(im(), capabilities),
        fullWidth = statusEntry(ToolbarButton.FullWidth, entries) != null,
        punctuation = statusEntry(ToolbarButton.Punctuation, entries) != null,
        numberRow = idle.offersNumberRow,
        menuHidden = !menuShown(context),
    )

    /** Not again as the 双拼 scheme changes: that changes which keyboards are offered, never whether any are. */
    private fun arrangeButtons() {
        val moreOnly = idleUi.moreOnly
        idleUi.arrange(RustBarRules.toolbar(toolbarButtons.getValue(), situation(statusEntries)))
        if (idleUi.moreOnly != moreOnly) evalIdleUiState()
        idleUi.madeButtons.forEach { (button, made) -> setLongPress(button, made) }
        showToggles()
        showCandidateHandwriting()
    }

    private var imName: String? = null

    // English types its keys and a password's are never written (HandwritingMode.offered)
    private fun handwritingOffered() = HandwritingMode.offered(im(), service.inPasswordField)

    private fun im() = imName ?: fcitx.runImmediately { inputMethodEntryCached }.uniqueName

    private fun showToneMark() = candidateUi.toneMark.setVisibility(if (toneMarkShown(prefs, im())) View.VISIBLE else View.GONE)

    // turned off, the character being written ends and what it read stays typed
    private fun flipHandwriting() = handwritingOpen.setValue(!handwritingOpen.getValue())

    // left of ⌄ (联想's × left of it), while handwriting is on where the toolbar offers it
    private fun showCandidateHandwriting() {
        candidateUi.handwritingButton.visibility =
            if (handwritingOpen.getValue() && handwritingOffered()) View.VISIBLE else View.GONE
    }

    // a button not made yet is lit as it is made
    private fun showToggles() = idleUi.madeButtons.forEach { (button, view) -> showToggle(button, view) }

    private fun showToggle(button: ToolbarButton, view: ToolButton) {
        when (button) {
            ToolbarButton.OneHanded -> view.setOn(panelActions.oneHanded)
            ToolbarButton.Handwriting -> {
                val offered = handwritingOffered()
                view.setOn(offered && handwritingOpen.getValue())
                view.contentDescription =
                    context.getString(R.string.handwriting).let { if (offered) it else context.getString(R.string.handwriting_unavailable, it) }
            }
            ToolbarButton.Floating -> view.setOn(panelActions.floating)
            ToolbarButton.Habits -> {
                view.setOn(!panelActions.habitsOn, checkable = false)
                view.contentDescription =
                    context.getString(if (panelActions.habitsOn) R.string.learning_habits_off else R.string.learning_habits_on)
            }
            ToolbarButton.TradSimp, ToolbarButton.FullWidth, ToolbarButton.Punctuation, ToolbarButton.WordHint,
            ToolbarButton.KeySound, ToolbarButton.Vibration -> {
                val on = lit(button)
                view.setOn(on, BarIcons.of(button, on), checkable = false)
                view.contentDescription = context.getString(ToolbarButtonLooks.said(button, on))
            }
            else -> {}
        }
    }

    override fun onImeUpdate(ime: InputMethodEntry) {
        imName = ime.uniqueName
        arrangeButtons()
        showToneMark()
    }

    override fun onStatusAreaUpdate(entries: List<StatusEntry>) {
        statusEntries = entries
        arrangeButtons()
    }

    /** null: the field has no sum any more. */
    fun offerCalculation(worked: Calculation.Worked?, at: Int, reported: Boolean) {
        if (worked == null) return dropCalculation()
        idle.offer(worked, at, reported)
        idleUi.calculationUi.show(worked)
        evalIdleUiState()
    }

    private fun takeCalculation(replaces: Boolean) {
        // the sum's end deleted before its report, or a move no report told apart from a late one: it would land wrongly
        idle.calculation?.takeIf {
            service.currentInputConnection?.getTextBeforeCursor(it.sum.length, 0)?.toString() == it.sum
        }?.let {
            // replacing what is still there before the cursor: the editor may have moved on
            if (replaces) service.commitOverEngine(it.result, replacing = it.sum) else service.commitOverEngine(it.appended)
        }
        dropCalculation()
    }

    private fun dropCalculation() {
        if (idle.dropCalculation()) evalIdleUiState()
    }

    override fun onSelectionUpdate(start: Int, end: Int) {
        if (idle.cursorMoved(start, end)) evalIdleUiState()
        addressStrip.refresh(start, end)
    }

    override fun onPreeditEmptyStateUpdate(empty: Boolean) {
        face.preedit(empty)
    }

    override fun onCandidateUpdate(data: HostEvent.Candidates) {
        candidateUi.dropPredictionsButton.visibility = if (data.predicting && data.candidates.isNotEmpty()) View.VISIBLE else View.GONE
        face.candidates(data.candidates.isEmpty())
    }

    override fun onWindowAttached(window: InputWindow) {
        panelActions.dismiss()
        when (window) {
            is InputWindow.ExtendedInputWindow<*> -> {
                titleUi.setTitle(window.title)
                window.onCreateBarExtension()?.let { titleUi.addExtension(it, window.showTitle, window.extensionInTitle) }
                titleUi.setReturnButtonDescription(context.getString(window.returnLabel))
                titleUi.setReturnButtonOnClickListener {
                    val back = window.returnTo
                    if (back != null) windowManager.attachWindow(back()) else windowManager.attachWindow(KeyboardWindow)
                }
                face.panelOpened()
            }
            else -> {}
        }
    }

    override fun onWindowDetached(window: InputWindow) {
        face.windowClosed()
    }

    private val suggestionSize by lazy {
        Size(ViewGroup.LayoutParams.WRAP_CONTENT, context.dp(heightDp(context)))
    }

    private val directExecutor by lazy {
        Executor { it.run() }
    }

    @RequiresApi(Build.VERSION_CODES.R)
    fun handleInlineSuggestions(response: InlineSuggestionsResponse): Boolean {
        // an older response's views, inflated after this one's, would replace them
        inlineSuggestionsJob?.cancel()
        val suggestions = response.inlineSuggestions
        if (suggestions.isEmpty()) {
            idle.inlineSuggestions(present = false)
            evalIdleUiState()
            idleUi.inlineSuggestionsBar.clear()
            return true
        }
        var pinned: InlineSuggestion? = null
        val scrollable = mutableListOf<InlineSuggestion>()
        var extraPinnedCount = 0
        suggestions.forEach {
            if (it.info.isPinned) {
                if (pinned == null) {
                    pinned = it
                } else {
                    scrollable.add(extraPinnedCount++, it)
                }
            } else {
                scrollable.add(it)
            }
        }
        inlineSuggestionsJob = imeScope.launch {
            launch {
                idleUi.inlineSuggestionsBar.setPinnedView(
                    pinned?.let { inflateInlineContentView(it) }
                )
            }
            val views = scrollable.map { s ->
                async {
                    inflateInlineContentView(s)
                }
            }.awaitAll()
            idleUi.inlineSuggestionsBar.setScrollableViews(views)
        }
        idle.inlineSuggestions(present = true)
        evalIdleUiState()
        return true
    }

    @RequiresApi(Build.VERSION_CODES.R)
    private suspend fun inflateInlineContentView(suggestion: InlineSuggestion): InlineContentView? {
        return suspendCancellableCoroutine { c ->
            // callback view might be null
            suggestion.inflate(context, suggestionSize, directExecutor) { v ->
                c.resume(v)
            }
        }
    }

    companion object {
        /** 候选字号 is a preference read, so read once a view; the input view is remade when either changes. */
        fun heightDp(context: Context = appContext, percent: Double = SceneBar.heightPercent(context)): Int =
            RustBar.heightDp(ThemeManager.prefs.candidateTextSize.getValue(), EngineState.candidateReading.value, percent)

        fun candidatePaddingDp(): Int = RustBar.paddingDp(ThemeManager.prefs.candidateTextSize.getValue())

        fun buttonWidthDp(context: Context = appContext): Int = maxOf(heightDp(context), MIN_TOUCH_DP)

        /** A screen reader has no swipe to open the toolbar by: the menu key stays for it. */
        fun menuShown(context: Context): Boolean = AppPrefs.getInstance().internal.toolbarExpandButton.getValue() ||
            context.getSystemService(AccessibilityManager::class.java)?.isTouchExplorationEnabled == true

        /**
         * The keyboard's own row, as 搜狗's, so it covers nothing of the app; there whether or not a code is
         * typed, so the keyboard keeps its height. Tall where [im] shows the syllable strip, thin elsewhere.
         * None when the row floats ([codeRowFloats]).
         */
        fun preeditHeight(im: String?): Int = RustCodeRowHeight.keyboardDp(codeLayout(im), codeRowFloats())

        fun stripHeight(im: String?): Int = RustCodeRowHeight.stripDp(codeLayout(im))

        fun showsStrip(im: String?): Boolean = RustCodeRowHeight.showsStrip(codeLayout(im))

        /** Also 输入框里, whose strip holds what stays out of the field. A preference read: the view is remade as it changes. */
        fun codeRowFloats(): Boolean = ThemeManager.prefs.codeRow.getValue() != CodeRowStyle.Embedded

        private fun codeLayout(im: String?) =
            RustImKeyboards.layoutOf(im.orEmpty(), AppPrefs.getInstance().keyboard.imKeyboards(), EngineState.shuangpinScheme)

        fun preeditHeight(im: String?, chosen: ImKeyboards.Chosen, scheme: ShuangpinScheme): Int =
            RustCodeRowHeight.keyboardDp(RustImKeyboards.layoutOf(im.orEmpty(), chosen, scheme), floats = false)

        /** However short 候选字号 makes the bar. */
        const val MIN_TOUCH_DP = 40

        /** Fixed: in the button's 10 dp padding an icon shrank with the bar, to about 8 dp at 候选字号 14. */
        const val ICON_DP = 20
    }

    fun onKeyboardLayoutSwitched(isNumber: Boolean) {
        idle.layoutSwitched(isNumber)
        // 数字行 only where the keyboard has no digits
        arrangeButtons()
        evalIdleUiState()
    }

}

// strokes, as ever, show nothing: only tones, which a drawn line would otherwise be taken for a stroke
private fun toneMarkShown(prefs: AppPrefs, im: String) =
    EngineState.filter.value.typing && prefs.keyboard.keyDrawing.getValue() == KeyDrawing.StrokeFilter &&
        prefs.internal.expandedFilterKind.getValue() == AppPrefs.FILTER_TONE && InputMethodCatalog.filtersByStrokes(im)
