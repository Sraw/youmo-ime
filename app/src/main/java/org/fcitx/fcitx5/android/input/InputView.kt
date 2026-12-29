/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

import android.annotation.SuppressLint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.Rect
import android.os.Build
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewTreeObserver
import android.view.WindowInsets
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InlineSuggestionsResponse
import android.widget.FrameLayout
import android.widget.ImageView
import androidx.annotation.Keep
import androidx.annotation.RequiresApi
import androidx.annotation.VisibleForTesting
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.doOnNextLayout
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceProvider
import org.fcitx.fcitx5.android.data.punctuation.PunctuationStartKeys
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustCodeRow
import org.fcitx.fcitx5.android.engine.rs.RustFloating
import org.fcitx.fcitx5.android.engine.rs.RustNoticePlace
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.bar.BarIconDrawables
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarOverRow
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcaster
import org.fcitx.fcitx5.android.input.broadcast.PreeditEmptyStateComponent
import org.fcitx.fcitx5.android.input.broadcast.PunctuationComponent
import org.fcitx.fcitx5.android.input.broadcast.ReturnKeyDrawableComponent
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.candidates.expanded.window.GridExpandedCandidateWindow
import org.fcitx.fcitx5.android.input.candidates.horizontal.HorizontalCandidateComponent
import org.fcitx.fcitx5.android.input.clipboard.ClipboardWindow
import org.fcitx.fcitx5.android.input.dependency.TypedComponent
import org.fcitx.fcitx5.android.input.floating.BoardFollowers
import org.fcitx.fcitx5.android.input.floating.BoardMover
import org.fcitx.fcitx5.android.input.floating.FloatingController
import org.fcitx.fcitx5.android.input.floating.FloatingHandle
import org.fcitx.fcitx5.android.input.floating.FloatingHandoff
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard
import org.fcitx.fcitx5.android.input.floating.FloatingPlacer
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.pet.PetHost
import org.fcitx.fcitx5.android.input.pet.PetSpotStore
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.SplitDock
import org.fcitx.fcitx5.android.input.preedit.CodeMagnifier
import org.fcitx.fcitx5.android.input.preedit.CodeStripPlacement
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.keyboard.canvas.PackIcons
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneTrace
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneWindow
import org.fcitx.fcitx5.android.input.picker.PickerData
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.picker.emojiPicker
import org.fcitx.fcitx5.android.input.picker.emoticonPicker
import org.fcitx.fcitx5.android.input.picker.symbolPicker
import org.fcitx.fcitx5.android.input.popup.EmojiModifier
import org.fcitx.fcitx5.android.input.popup.PopupComponent
import org.fcitx.fcitx5.android.input.preedit.FloatingCodeStrip
import org.fcitx.fcitx5.android.input.preedit.PreeditComponent
import org.fcitx.fcitx5.android.input.theme.ThemeColors
import org.fcitx.fcitx5.android.input.voice.VoiceBoard
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.scene.engine.section
import org.fcitx.fcitx5.android.scene.look.BoardBase
import org.fcitx.fcitx5.android.utils.unset
import org.mechdancer.dependency.DynamicScope
import org.mechdancer.dependency.manager.wrapToUniqueComponent
import org.mechdancer.dependency.plusAssign
import splitties.dimensions.dp
import splitties.views.dsl.constraintlayout.above
import splitties.views.dsl.constraintlayout.below
import splitties.views.dsl.constraintlayout.bottomOfParent
import splitties.views.dsl.constraintlayout.bottomToBottomOf
import splitties.views.dsl.constraintlayout.centerHorizontally
import splitties.views.dsl.constraintlayout.centerVertically
import splitties.views.dsl.constraintlayout.constraintLayout
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.topOfParent
import splitties.views.dsl.core.add
import splitties.views.dsl.core.frameLayout
import splitties.views.dsl.core.imageView
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.view
import splitties.views.dsl.core.wrapContent
import splitties.views.existingOrNewId
import splitties.views.imageResource
import timber.log.Timber
import kotlin.math.roundToInt

private const val SIDE_BUTTON_DP = SplitKeyboard.ONE_HANDED_MIN_FREE_DP

private const val SIDE_ICON_DP = 24

private fun showFullWidthIcon(b: ImageView, theme: Theme, tint: Int, again: () -> Unit) =
    BarIconDrawables.show(b, PackIcons.of(theme), BarIcons.ONE_HANDED_EXIT, tint, b.dp(SIDE_ICON_DP), again)

@SuppressLint("ViewConstructor")
class InputView(
    service: FcitxInputMethodService,
    fcitx: HostConnection,
    theme: Theme
) : BaseInputView(service, fcitx, theme) {

    private val codeFloats = KawaiiBarComponent.codeRowFloats()

    private val customBackground = view(::PictureBaseView)

    private val navbarStrip = view(::View) { visibility = GONE }

    private val barBackground = view(::View) {
        background = SceneBar.background(SceneBar.of(context, theme))
    }

    private val placeholderOnClickListener = OnClickListener { }

    private fun sideButton(icon: Int, description: Int, onClick: () -> Unit) = imageView {
        imageResource = icon
        scaleType = ImageView.ScaleType.CENTER
        contentDescription = context.getString(description)
        visibility = GONE
        setOnClickListener { onClick() }
    }

    private var oneHandedPlaced = false

    private var placedScenes: Set<String>? = null

    private var placedWindowScenes: Set<String>? = null

    private fun moveButton(to: SplitKeyboard.Dock, icon: Int, description: Int) = sideButton(icon, description) {
        if (oneHandedPlaced) ThemeManager.prefs.oneHandedSide.setValue(OneHanded.entries.first { it.dock == to })
        else ThemeManager.prefs.splitDock.setValue(SplitDock.entries.first { it.dock == to })
    }

    private val moveLeft = moveButton(SplitKeyboard.Dock.LEFT, R.drawable.ic_baseline_arrow_back_24, R.string.split_dock_move_left)
    private val moveRight = moveButton(SplitKeyboard.Dock.RIGHT, R.drawable.ic_baseline_arrow_forward_24, R.string.split_dock_move_right)

    private fun fullWidthButton() = sideButton(ToolbarButtonLooks.drawable(BarIcons.ONE_HANDED_EXIT.fallback), R.string.one_handed_exit) {
        KeyboardStyles.oneHandedOff(floatingController.screenBuilt)
    }

    private val fullWidthLeft = fullWidthButton()
    private val fullWidthRight = fullWidthButton()

    // use clickable view as padding, so MotionEvent can be split to padding view and keyboard view
    private val leftPaddingSpace = frameLayout {
        setOnClickListener(placeholderOnClickListener)
        add(moveLeft, FrameLayout.LayoutParams(dp(SIDE_BUTTON_DP), dp(SIDE_BUTTON_DP), Gravity.CENTER))
        add(fullWidthLeft, FrameLayout.LayoutParams(dp(SIDE_BUTTON_DP), dp(SIDE_BUTTON_DP), Gravity.CENTER))
    }
    private val rightPaddingSpace = frameLayout {
        setOnClickListener(placeholderOnClickListener)
        add(moveRight, FrameLayout.LayoutParams(dp(SIDE_BUTTON_DP), dp(SIDE_BUTTON_DP), Gravity.CENTER))
        add(fullWidthRight, FrameLayout.LayoutParams(dp(SIDE_BUTTON_DP), dp(SIDE_BUTTON_DP), Gravity.CENTER))
    }
    private val bottomPaddingSpace = view(::View) {
        // height as keyboardBottomPadding
        // bottomMargin as WindowInsets (Navigation Bar) offset
        setOnClickListener(placeholderOnClickListener)
    }

    private val dockedRoom = DockedRoom(this, bottomPaddingSpace, { !floating }) { updateKeyboardSize() }

    private val scope = DynamicScope()
    private val broadcaster = InputBroadcaster()
    @VisibleForTesting
    internal val popup = PopupComponent()
    @VisibleForTesting
    internal val punctuation = PunctuationComponent()
    private val returnKeyDrawable = ReturnKeyDrawableComponent()
    private val preeditEmptyState = PreeditEmptyStateComponent()
    private val preedit = PreeditComponent(codeFloats)

    private var codeRowDp = KawaiiBarComponent.preeditHeight(fcitx.cached { inputMethodEntryCached }.uniqueName)
    private val commonKeyActionListener = CommonKeyActionListener()
    @VisibleForTesting internal val windowManager = InputWindowManager()
    @VisibleForTesting
    internal val kawaiiBar = KawaiiBarComponent()
    private val toolbarOverRow = if (codeFloats || !ThemeManager.prefs.toolbarFillsCodeRow.getValue()) null else ToolbarOverRow(kawaiiBar, preedit) { undoStripMoved() }

    /**
     * A child of [keyboardView] so that it goes and scales with it. [underBar]: below the bar (tap to talk
     * keeps the bar's microphone); else over the whole keyboard (the space held).
     */
    fun overKeys(card: View, underBar: Boolean) {
        val board = keyboardView as ConstraintLayout
        board.addView(card, board.lParams(0, 0) {
            leftToLeft = ConstraintLayout.LayoutParams.PARENT_ID
            rightToRight = ConstraintLayout.LayoutParams.PARENT_ID
            if (underBar) {
                below(kawaiiBar.view)
                bottomToBottomOf(windowManager.view)
            } else {
                topOfParent()
                bottomOfParent()
            }
        })
    }

    /**
     * The rest of the view is kept. The field is then started anew where [info] is one, and the input
     * method and status told again, which pick the letters and the code row's height.
     */
    fun remakeKeyboards(info: EditorInfo?, capFlags: CapabilityFlags) {
        hold?.inputEnded(Hold.InputEnd.REMADE)
        dismissPopups()
        keyboardWindow.remakeKeyboards()
        windowManager.attachWindow(KeyboardWindow)
        kawaiiBar.keyboardsRemade()
        if (info != null) startInput(info, capFlags) else keyboardWindow.keyboardHidden()
        if (handleEvents) onStartHandleFcitxEvent()
    }

    fun voiceButton(): View? = kawaiiBar.shownButton(ToolbarButton.Voice)

    fun handleShown(): View? = floatingHandle?.takeIf { it.isShown }

    override val undoAnchor: View get() = kawaiiBar.view

    // the bar is hidden with the keys while 悬浮语音键盘 is up
    override val noticeHost: View get() = this

    override val undoAbove: View get() = keyboardView

    // a label makes way for the notice, not the notice for it: its buttons would move from under a finger
    override fun undoStrip(out: Rect): Boolean = !preedit.label && codeStripRegion(out)

    override fun noticePlaced() = placeCodeStrip()

    override val undoAnchorShowsCandidates: Boolean
        get() = kawaiiBar.view.displayedChild == KawaiiBarStateMachine.State.Candidate.ordinal

    // docked, below the keyboard is the screen's edge; floating at the top, there is room below
    override val undoBelowOk: Boolean get() = floating || voiceBoard.shown

    override val floatingKeyboard: Boolean get() = floating

    // this view's bottom less its dispatched inset, as FloatingPlacer keeps. The decor may already fit the
    // bar (API < 35, floating), so raw root insets could count it twice or not at all
    override val undoBottomLimit: Int
        get() = (voiceBoard.placer ?: floatingPlacer)?.let { Rect().also(it::screen).bottom } ?: super.undoBottomLimit

    override fun undoFloating(keyboard: Rect, screen: Rect): Boolean {
        val placer = voiceBoard.placer ?: floatingPlacer ?: return false
        placer.region(keyboard)
        placer.screen(screen)
        return true
    }

    private val horizontalCandidate = HorizontalCandidateComponent()
    private val keyboardWindow = KeyboardWindow()
    private val symbolPicker = symbolPicker()
    private val emojiPicker = emojiPicker()
    private val emoticonPicker = emoticonPicker()

    /**
     * Cancelled when this view is detached (replaced after a theme or layout change), not left holding
     * its components till the service dies. Typed exactly [CoroutineScope]: `imeScope()` finds it by that.
     */
    private val viewScope: CoroutineScope = CoroutineScope(
        service.lifecycleScope.coroutineContext.let { it + SupervisorJob(it[Job]) }
    )

    private fun setupScope() {
        scope += this@InputView.wrapToUniqueComponent()
        scope += service.wrapToUniqueComponent()
        scope += viewScope.wrapToUniqueComponent()
        scope += fcitx.wrapToUniqueComponent()
        scope += theme.wrapToUniqueComponent()
        scope += themedContext.wrapToUniqueComponent()
        scope += broadcaster
        scope += popup
        scope += punctuation
        scope += returnKeyDrawable
        scope += preeditEmptyState
        scope += preedit
        scope += commonKeyActionListener
        scope += windowManager
        scope += kawaiiBar
        scope += horizontalCandidate
        broadcaster.onScopeSetupFinished(scope)
    }

    private val keyboardPrefs = AppPrefs.getInstance().keyboard

    private val keyboardSidePaddingPx: Int get() = KeyboardArea.sidePadding(context)

    @Keep
    private val onKeyboardSizeChangeListener = ManagedPreferenceProvider.OnChangeListener { key ->
        if (KeyboardArea.sizedBy(key)) {
            SceneTrace.section("keyboard resized") { updateKeyboardSize() }
        }
    }

    @Keep
    private val onSplitDockChangeListener = ManagedPreference.OnChangeListener<SplitDock> { _, _ ->
        updateKeyboardSize(slide = true)
    }

    private val widePlacing by lazy { WideSidePlacing(keyboardView as ConstraintLayout, kawaiiBar.view, windowManager.view, leftPaddingSpace, rightPaddingSpace, keyboardWindow) { updateKeyboardSize() } }

    @Keep
    private val onStyleChangeListener = ManagedPreference.OnChangeListener<Any> { _, _ ->
        if (KeyboardStyles.of(floatingController.screenBuilt).let { it.floating == floating } && KeyboardStyles.madeWith(floatingController.screenBuilt) == floatingController.madeWith) updateKeyboardSize(slide = true)
    }

    val keyboardView: View

    val voiceBoard: VoiceBoard = VoiceBoard(this, windowManager, keyboardWindow) { commonKeyActionListener.listener }

    private val floatingController: FloatingController = FloatingController(this, theme) { (it as? InputView)?.floatingController }
    private val floating = floatingController.floating

    private val floatingPlacer: FloatingPlacer? get() = floatingController.placer
    private val floatingHandle = floatingController.handle
    private val handleAtBottom = floatingController.handleAtBottom

    private val boardFollowers by lazy {
        listOfNotNull(barBackground, preedit.ui.root.takeIf { !codeFloats }, kawaiiBar.view, floatingHandle?.takeIf { !floating })
    }

    private val codeStrip: FloatingCodeStrip?
    private val pet: PetHost?
    // the status bar and a cutout over the top of the window, where a pet standing above stops
    private var roomInset = 0

    // turned, a cutout's strip left and right, which the keys keep clear of; before init, which places the board
    private var cutouts = 0 to 0
    private var cutoutsUnder = 0 to 0
    private val boardMover by lazy { BoardMover(keyboardView, listOf(windowManager.view) + boardFollowers) }

    init {
        // MUST call before any operation
        setupScope()

        // make sure KeyboardWindow's view has been created before it receives any broadcast
        SceneTrace.section("keyboard window") { windowManager.addEssentialWindow(keyboardWindow, createView = true) }
        punctuation.update(PunctuationStartKeys.known)
        viewScope.launch { PunctuationStartKeys.keys.collect { if (!punctuation.known) punctuation.update(it) } }
        windowManager.addEssentialWindow(symbolPicker)
        windowManager.addEssentialWindow(emojiPicker)
        windowManager.addEssentialWindow(emoticonPicker)
        // emoji.data parsed and the font asked off the main thread; the panel opened first waits for the one and asks what is left of the other
        viewScope.launch(Dispatchers.IO) { EmojiModifier.askAhead(PickerData.Emoji.flatMap { it.second.asList() }) }
        windowManager.attachWindow(KeyboardWindow)

        broadcaster.onImeUpdate(keyboardWindow.standIn(fcitx.cached { inputMethodEntryCached }))

        val look = ThemeManager.shownLook(theme)
        customBackground.background = ThemePictureDrawable.board(look)
        val pictureHost = look.picture?.let {
            PictureHost(look, customBackground, KeyboardArea.landscape(context)) { post { service.navbarPicture(theme, it) } }
        }
        // decoded off the main thread, the still picture till then; stopped as the keyboard hides
        val animated = look.picture?.takeIf { look.base == BoardBase.Picture }
        if (animated != null && pictureHost != null) {
            AnimatedBoardDrawable.later(animated, ThemeColors.board(look.palette, look.keys), customBackground, viewScope) {
                pictureHost.play(it)
            }
        }

        keyboardView = constraintLayout {
            // allow MotionEvent to be delivered to keyboard while pressing on padding views.
            // although it should be default for apps targeting Honeycomb (3.0, API 11) and higher,
            // but it's not the case on some devices ... just set it here
            isMotionEventSplittingEnabled = true
            PictureHost.install(this, pictureHost)
            add(customBackground, lParams {
                centerVertically()
                centerHorizontally()
            })
            add(barBackground, lParams(0, 0) {
                topOfParent()
                bottomToBottomOf(kawaiiBar.view)
            })
            floatingHandle?.let {
                add(it, lParams(0, dp(FloatingHandle.HEIGHT_DP)) {
                    if (handleAtBottom) above(bottomPaddingSpace) else topOfParent()
                    leftToLeft = LayoutParams.PARENT_ID
                    rightToRight = LayoutParams.PARENT_ID
                })
            }
            val top = if (codeFloats) null else preedit.ui.root.also {
                add(it, lParams(0, dp(codeRowDp)) {
                    if (floatingHandle != null && !handleAtBottom) below(floatingHandle) else topOfParent()
                })
            }
            add(kawaiiBar.view, lParams(0, dp(KawaiiBarComponent.heightDp(context))) {
                when {
                    top != null -> below(top)
                    floatingHandle != null && !handleAtBottom -> below(floatingHandle)
                    else -> topOfParent()
                }
            })
            // left and right, not start and end: a board docked right is on the right in any locale. Not over a
            // bottom handle: they would take its touches
            val bottomHandle = floatingHandle?.takeIf { handleAtBottom }
            add(leftPaddingSpace, lParams {
                below(kawaiiBar.view)
                leftToLeft = LayoutParams.PARENT_ID
                if (bottomHandle != null) above(bottomHandle) else bottomOfParent()
            })
            add(rightPaddingSpace, lParams {
                below(kawaiiBar.view)
                rightToRight = LayoutParams.PARENT_ID
                if (bottomHandle != null) above(bottomHandle) else bottomOfParent()
            })
            add(windowManager.view, lParams {
                below(kawaiiBar.view)
                above(bottomHandle ?: bottomPaddingSpace)
            })
            add(bottomPaddingSpace, lParams {
                leftToRight = leftPaddingSpace.existingOrNewId
                rightToLeft = rightPaddingSpace.existingOrNewId
                bottomOfParent()
            })
            // over the side paddings' corners, which reach the bottom: the theme's own bar colour goes the whole width
            add(navbarStrip, lParams(0, 0) {
                leftToLeft = LayoutParams.PARENT_ID
                rightToRight = LayoutParams.PARENT_ID
                topToBottom = bottomPaddingSpace.existingOrNewId
                bottomOfParent()
            })
        }

        pet = PetHost.of(context, theme, windowManager.view, kawaiiBar.view, PetSpotStore.Where(floatingController.screenBuilt.landscape, floating))?.also { pet ->
            if (!pet.above) overKeys(pet.view, underBar = false)
            scope += pet
            commonKeyActionListener.pet = pet::onKey
        }
        SceneTrace.section("updateKeyboardSize") { updateKeyboardSize() }
        scope += DockFollower()
        keyboardWindow.onLayoutShown = ::keysChanged

        add(keyboardView, lParams(if (floating) dp(TextKeyboard.widthDp(context)) else matchParent, wrapContent) {
            centerHorizontally()
            bottomOfParent()
        })
        floatingController.setUp(keyboardView, ::updateKeyboardSize)
        // over the app, under the code strip and the popups; unconstrained, at the top left, moved by its translation
        abovePet?.let { add(it.view, lParams(wrapContent, wrapContent)) }
        if (codeFloats) preedit.onShown = ::showCodeStrip else toolbarOverRow?.attach()
        codeStrip = if (!codeFloats) null else FloatingCodeStrip(context, theme, preedit.ui.root).also {
            add(it, lParams(wrapContent, dp(KawaiiBarComponent.stripHeight(fcitx.cached { inputMethodEntryCached }.uniqueName))) {
                topOfParent()
                leftToLeft = LayoutParams.PARENT_ID
            })
        }
        // over the app above the code row, or over the bar with no room there; at the top left, moved by its translation
        add(CodeMagnifier(context, theme).also { it.follow(preedit.ui, { roomInset }) { updateCodeRow(fcitx.cached { inputMethodEntryCached }.uniqueName) } }, lParams(wrapContent, wrapContent))
        add(popup.root, lParams(matchParent, matchParent) {
            centerVertically()
            centerHorizontally()
        })
        floatingController.keepAbove(popup.root)
        voiceBoard.keepAbove(popup.root)
        popup.menuRoom = { width, height -> PopupComponent.menuRoom(kawaiiBar.view, noticePlace(width, height)) }
        popup.onMenuShown = ::noticeCovered
        popup.keyboardWidth = { keyboardView.width }
        popup.onMenuGone = ::noticeUncovered

        keyboardPrefs.registerOnChangeListener(onKeyboardSizeChangeListener)
        ThemeManager.prefs.splitDock.registerOnChangeListener(onSplitDockChangeListener)
        KeyboardStyles.styleKey(floatingController.screenBuilt.landscape).registerOnChangeListener(onStyleChangeListener)
        ThemeManager.prefs.oneHandedSide.registerOnChangeListener(onStyleChangeListener)
    }

    private fun keysChanged() {
        updateKeyboardSize()
        voiceBoard.panelChanged()
    }

    private inner class DockFollower : TypedComponent<DockFollower>(), InputBroadcastReceiver {
        override fun onWindowAttached(window: InputWindow) = keysChanged()
    }

    private var placed: List<Any?>? = null
    private var placedSide: SplitKeyboard.Dock? = null

    // the view's own width, 0 till measured: the screen's counts a navigation bar at its side, which the window leaves out
    private var measuredWide = 0

    /** Dp between the side padding and the cutouts, which the side area is placed in. */
    private fun keysWide(sidePadding: Int): Int {
        val screen = TextKeyboard.widthDp(context)
        if (measuredWide == 0) return screen
        val inside = measuredWide - 2 * sidePadding - cutouts.first - cutouts.second
        return minOf(screen, (inside / resources.displayMetrics.density).roundToInt())
    }

    private fun updateKeyboardSize(slide: Boolean = false) {
        val sidePadding = if (floating) 0 else keyboardSidePaddingPx
        val placement = if (floating) null else placement()
        // first: the room taken below is what this leaves
        val bottomPadding = dockedRoom.placeKept()
        val boardHeight = if (floating) {
            KeyboardArea.floatingSize(KeyboardArea.screen(context)).keysHeightPx
        } else {
            // the app keeps 120 dp over the docked keyboard, the rows 36 dp each, the rows winning (KeyboardHeightCap).
            // A docked handle is counted in the keyboard
            val handle = if (floatingHandle != null) dp(FloatingHandle.HEIGHT_DP) else 0
            KeyboardArea.keysHeight(context, codeRowDp, handle, dockedRoom.take(), dockedRoom.bar, keyboardWindow.rowUnits())
        }
        val splits = splits()
        oneHandedPlaced = placement != null && !splits
        placeScenes(if (floating) emptySet() else SceneWindow.placement(oneHandedPlaced, splits))
        val keysWide = keysWide(sidePadding)
        val placing = listOf(boardHeight, bottomPadding, sidePadding, placement?.side?.ordinal, placement?.widthDp, if (oneHandedPlaced) 1 else 0, cutouts.first, cutouts.second, keysWide, widePlacing.decide(placement, oneHandedPlaced, windowManager.currentWindow === keyboardWindow, keysWide, cutoutsUnder))
        if (placing == placed) return
        boardMover.move(RustFloating.boardMove(slide, placed != null, placedSide, placement?.side))
        placed = placing
        placedSide = placement?.side
        windowManager.view.updateLayoutParams { height = boardHeight }
        val (cutLeft, cutRight) = if (floating) 0 to 0 else cutouts
        placeBoard(placement, sidePadding + cutLeft, sidePadding + cutRight)
        widePlacing.place(placement, keysWide, sidePadding + cutLeft to sidePadding + cutRight, boardHeight, theme) { showSideButtons(null) }
        BoardFollowers.place(boardFollowers, windowManager.view, placement?.side, sidePadding, cutLeft, cutRight)
    }

    private fun placeBoard(placement: SplitKeyboard.Placement?, left: Int, right: Int) {
        val side = placement?.side
        showSideButtons(side)
        val near = if (side == SplitKeyboard.Dock.LEFT) leftPaddingSpace else rightPaddingSpace
        val far = if (side == SplitKeyboard.Dock.LEFT) rightPaddingSpace else leftPaddingSpace
        val nearWidth = if (side == SplitKeyboard.Dock.LEFT) left else right
        listOf(leftPaddingSpace to left, rightPaddingSpace to right).forEach { (it, width) ->
            it.visibility = if (width == 0 && (side == null || it === near)) GONE else VISIBLE
            it.updateLayoutParams<LayoutParams> {
                this.width = width
                leftToRight = unset
                rightToLeft = unset
            }
        }
        windowManager.view.updateLayoutParams<LayoutParams> {
            leftToRight = unset
            rightToLeft = unset
            leftToLeft = unset
            rightToRight = unset
            width = if (placement == null) 0 else dp(placement.widthDp)
            when {
                side == null -> {
                    if (left == 0) leftToLeft = LayoutParams.PARENT_ID else leftToRight = leftPaddingSpace.existingOrNewId
                    if (right == 0) rightToRight = LayoutParams.PARENT_ID else rightToLeft = rightPaddingSpace.existingOrNewId
                }
                side == SplitKeyboard.Dock.RIGHT ->
                    if (nearWidth == 0) rightToRight = LayoutParams.PARENT_ID else rightToLeft = near.existingOrNewId
                else -> if (nearWidth == 0) leftToLeft = LayoutParams.PARENT_ID else leftToRight = near.existingOrNewId
            }
        }
        if (side != null) far.updateLayoutParams<LayoutParams> {
            width = 0
            if (side == SplitKeyboard.Dock.RIGHT) rightToLeft = windowManager.view.id else leftToRight = windowManager.view.id
        }
    }

    private fun placeScenes(scenes: Set<String>) {
        val window = SceneWindow.scenes(context, theme, floating, scenes)
        if (scenes == placedScenes && window == placedWindowScenes) return
        placedScenes = scenes
        placedWindowScenes = window
        paintNavbar()
        service.boardPlaced(scenes)
        if (!floating) floatingHandle?.dress(floatingController.handleLook(window))
    }

    private fun windowScenes() = SceneWindow.scenes(context, theme, floating, placedScenes.orEmpty())

    private fun showSideButtons(side: SplitKeyboard.Dock?) {
        if (side != null) dressSideButtons()
        moveLeft.isVisible = side == SplitKeyboard.Dock.RIGHT
        moveRight.isVisible = side == SplitKeyboard.Dock.LEFT
        fullWidthLeft.isVisible = oneHandedPlaced && side == SplitKeyboard.Dock.RIGHT
        fullWidthRight.isVisible = oneHandedPlaced && side == SplitKeyboard.Dock.LEFT
        val apart = if (oneHandedPlaced) dp(SIDE_BUTTON_DP / 2 + 4).toFloat() else 0f
        moveLeft.translationY = -apart
        moveRight.translationY = -apart
        fullWidthLeft.translationY = apart
        fullWidthRight.translationY = apart
    }

    private var sideButtonsDressed: Set<String>? = null

    private fun dressSideButtons() {
        val scenes = windowScenes()
        if (scenes == sideButtonsDressed) return
        sideButtonsDressed = scenes
        val look = SceneWindow.sideButton(theme, scenes)
        for (b in listOf(moveLeft, moveRight)) b.colorFilter = PorterDuffColorFilter(look.iconColor.value, PorterDuff.Mode.SRC_IN)
        for (b in listOf(fullWidthLeft, fullWidthRight)) showFullWidthIcon(b, theme, look.iconColor.value) { sideButtonsDressed = null; dressSideButtons() }
        for (b in listOf(moveLeft, moveRight, fullWidthLeft, fullWidthRight)) {
            b.background = SceneWindow.sideButtonBackground(context, look, dp(SIDE_BUTTON_DP))
        }
    }

    // the letter keyboard in use, its panels as it: another shown is placed anew, the view the same
    private fun splits(): Boolean = KeyboardStyles.splits(floatingController.screenBuilt, keyboardWindow.styleBoard)

    private fun placement(): SplitKeyboard.Placement? {
        val letters = keyboardWindow.lettersShown
        val kind = when (windowManager.currentWindow) {
            keyboardWindow -> if (letters) SplitKeyboard.Window.LETTERS else SplitKeyboard.Window.OTHER_LAYOUT
            is PickerWindow -> SplitKeyboard.Window.PICKER
            is ClipboardWindow -> SplitKeyboard.Window.CLIPBOARD
            is GridExpandedCandidateWindow -> SplitKeyboard.Window.EXPANDED_CANDIDATES
            else -> SplitKeyboard.Window.OTHER
        }
        val docks = SplitKeyboard.docks(kind, lettersLast = letters)
        val dock = ThemeManager.prefs.splitDock.getValue().dock
        return SplitKeyboard.placement(KeyboardStyles.oneHandedDock(floatingController.screenBuilt), dock, splits(), lettersShown = !docks, TextKeyboard.widthDp(context))
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        // the keys in the window's own room from the first frame: changed here, the measure below already has them (their
        // params' requestLayout costs one more traversal, which changes nothing); not in a layout pass (a measure there comes
        // from layout's cache): the posted check covers that
        if (!isInLayout) {
            val wide = MeasureSpec.getSize(widthMeasureSpec)
            val moved = wide != measuredWide
            measuredWide = wide
            if (dockedRoom.roomChangedBy(heightMeasureSpec) || moved) updateKeyboardSize()
        }
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }

    override fun onApplyWindowInsets(insets: WindowInsets): WindowInsets {
        val compat = WindowInsetsCompat.toWindowInsetsCompat(insets)
        roomInset = compat.getInsets(WindowInsetsCompat.Type.statusBars() or WindowInsetsCompat.Type.displayCutout()).top
        val cutoutsWere = cutouts to cutoutsUnder
        cutouts = KeyboardArea.cutoutsBeside(context, compat)
        cutoutsUnder = KeyboardArea.cutoutsUnder(context, compat)
        val cutoutsMoved = cutoutsWere != cutouts to cutoutsUnder
        if (floating) floatingController.insets(floatingBottomInset(insets), roomInset, KeyboardArea.gestureNavigation(context, compat))
        voiceBoard.insets(floatingBottomInset(insets), roomInset)
        dockedRoom.barTold(getNavBarBottomInset(insets))
        dockedRoom.check()
        if (cutoutsMoved) updateKeyboardSize()
        paintNavbar()
        // a bar shown or hidden, gestures or buttons: whether the system paints it, and so its colour, may change
        placedScenes?.let(service::boardPlaced)
        return insets
    }

    private fun paintNavbar() =
        SceneWindow.paintUnderKeys(theme, windowScenes().takeUnless { floating }, listOf(bottomPaddingSpace, leftPaddingSpace, rightPaddingSpace), navbarStrip)

    fun floatingRegion(out: Rect): Boolean = voiceBoard.placer?.region(out)?.let { true } ?: floatingController.region(out)

    fun codeStripRegion(out: Rect): Boolean = !voiceBoard.shown && codeStrip?.regionInWindow(out) == true

    private val barAt = IntArray(2)
    private val keyboardAt = IntArray(2)
    private val viewAt = IntArray(2)

    // each frame, outside the board's top-left as drawn; hidden while a floating keyboard is dragged or
    // scaled, where following it would shake. The pet first: the strip goes beside it
    private val codeStripPlacer = ViewTreeObserver.OnPreDrawListener {
        abovePet?.placeAbove(windowManager.view, keyboardView, this, if (floating) floatingPlacer?.topInset ?: 0 else roomInset, floatingController.moving)
        placeCodeStrip()
        true
    }

    /** A pet standing above: its touches in the window's region, and the text's cursor followed to fade it. */
    val abovePet: PetHost? get() = pet?.takeIf { it.above && !voiceBoard.shown }

    private fun placeCodeStrip() {
        val strip = codeStrip ?: return
        if (strip.visibility == GONE) return
        if (floatingController.moving) {
            strip.visibility = INVISIBLE
            return
        }
        val bar = kawaiiBar.view
        bar.getLocationInWindow(barAt)
        val left = barAt[0] + bar.paddingLeft
        val right = barAt[0] + bar.width - bar.paddingRight
        keyboardView.getLocationInWindow(keyboardAt)
        getLocationInWindow(viewAt)
        // beside a pet standing on the board's top, which the strip there would cover
        val (l, r) = pet?.boxAbove()?.takeIf { it.bottom > keyboardAt[1] - strip.height }?.let { RustNoticePlace.stripBeside(left, right, it.left, it.right) } ?: (left to right)
        val board = UndoChipPlacement.Box(l, keyboardAt[1], r, keyboardAt[1] + keyboardView.height)
        val room = UndoChipPlacement.Box(viewAt[0], viewAt[1] + (floatingPlacer?.topInset ?: 0), viewAt[0] + width, viewAt[1] + height)
        // down from over the code before the label goes by it
        if (preedit.label) noticeOffCode(false)
        strip.place(board, room, noticeAt?.takeIf { preedit.label }, noticeGap)
        if (!preedit.label) noticeOffCode(true)
    }

    private var noticeOffCode = false

    // a label, come or gone, moves it nowhere
    private fun noticeOffCode(code: Boolean) {
        if (!code && !noticeOffCode) return
        noticeOffCode = code
        undoStripMoved()
    }

    val inkDrawn: Boolean get() = keyboardWindow.inkDrawn

    /** [KeyboardWindow.inputStarting]. */
    fun inputStarting(info: EditorInfo, restarting: Boolean, sameField: Boolean) = keyboardWindow.inputStarting(info, restarting, sameField)

    fun startInput(info: EditorInfo, capFlags: CapabilityFlags) {
        hold?.inputEnded(Hold.InputEnd.STARTED)
        broadcaster.onStartInput(info, capFlags)
        returnKeyDrawable.updateDrawableOnEditorInfo(info)
        if (!keyboardWindow.keepsTouch) windowManager.attachWindow(KeyboardWindow)
        voiceBoard.inputStarted(info)
    }

    fun finishInput(finishingInput: Boolean) {
        hold?.inputEnded(if (finishingInput) Hold.InputEnd.LEFT else Hold.InputEnd.HIDDEN)
        voiceBoard.inputFinished()
        if (!finishingInput) keyboardWindow.keyboardHidden()
        // not left to the engine's emptied list: a slow one's menu would take the app's next Back
        dismissCandidateMenu()
        keyboardWindow.inputFinished()
        ClipboardWindow.inputFinished()
        floatingController.inputEnded()
        broadcaster.onFinishInput()
    }

    /** The keys gone from the user's view: hidden, or a hardware keyboard took over. */
    fun keyboardHidden() {
        keyboardWindow.keyboardHidden()
        // hidden to the user, so the clipboard's lock opens as with the keys put away
        ClipboardWindow.inputFinished()
    }

    /** Back with a menu over the keyboard up, a candidate's first: true where it closed one. */
    fun dismissMenu(): Boolean = dismissCandidateMenu() || keyboardWindow.inputFinished() || kawaiiBar.panelActions.dismiss() ||
        windowManager.currentWindow?.dismissMenu() == true

    override fun keyboardMenuTakes(downTime: Long): Boolean =
        kawaiiBar.panelActions.menuTakes(downTime) || windowManager.currentWindow?.menuTakes(downTime) == true

    // the candidates too: a remade view mid-typing showed the code row over an empty bar till the next key
    override fun onStartHandleFcitxEvent() {
        fcitx.cached {
            val entry = inputMethodEntryCached
            listOf(
                inputPanelCached,
                HostEvent.InputMethodChanged(entry),
                // null (none said yet): kept as they are, not taken for punctuation off (that drew , where 、 was typed)
                HostEvent.StatusArea(statusAreaCached, entry, punctuationCached, fullWidthCached),
                candidatesCached,
            )
        }.forEach { handleFcitxEvent(it) }
    }

    public override fun handleFcitxEvent(it: HostEvent) {
        when (it) {
            is HostEvent.Candidates -> {
                broadcaster.onCandidateUpdate(service.markOffers.over(it))
            }
            is HostEvent.ClientPreedit -> {
                preeditEmptyState.updatePreeditEmptyState(clientPreedit = it.text)
                broadcaster.onClientPreeditUpdate(it.text)
            }
            is HostEvent.InputPanel -> {
                preeditEmptyState.updatePreeditEmptyState(preedit = it.preedit)
                broadcaster.onInputPanelUpdate(it)
            }
            is HostEvent.InputMethodChanged -> {
                val entry = keyboardWindow.standIn(it.entry)
                updateCodeRow(entry.uniqueName)
                broadcaster.onImeUpdate(entry)
            }
            is HostEvent.PunctuationAsTyped -> punctuation.updateAsTyped(it.marks)
            is HostEvent.Ready -> {
                punctuation.updateAsTyped(emptySet())
                fcitx.cached { punctuationCached to fullWidthCached }.let { (keys, full) -> punctuation.update(keys, full) }
            }
            is HostEvent.StatusArea -> {
                punctuation.update(it.punctuation, it.fullWidth)
                broadcaster.onStatusAreaUpdate(it.entries)
            }
            else -> {}
        }
    }

    private fun showCodeStrip() {
        val strip = codeStrip?.takeIf { (it.visibility == GONE) == (preedit.ui.visible || preedit.ui.syllables.isVisible) } ?: return
        strip.isVisible = strip.visibility == GONE
        // at once, not on the next frame: the touchable region of this one is worked out first
        placeCodeStrip()
        if (strip.visibility == GONE) noticeOffCode(false)
    }

    fun codePlaceChanged() = preedit.codePlaceChanged()

    private fun updateCodeRow(im: String) {
        codeStrip?.let { strip ->
            val h = dp(grownDp(preedit.ui.enlarged, KawaiiBarComponent.stripHeight(im)))
            if (strip.layoutParams.height != h) strip.updateLayoutParams { height = h }
        }
        val rowDp = KawaiiBarComponent.preeditHeight(im)
        // in the strip the row is the strip's to size
        if (rowDp == codeRowDp && (codeStrip != null || preedit.ui.root.layoutParams.height == dp(grownDp(preedit.ui.enlarged, rowDp)))) return
        codeRowDp = rowDp
        preedit.ui.root.updateLayoutParams { height = dp(grownDp(preedit.ui.enlarged, rowDp)) }
        toolbarOverRow?.place()
        updateKeyboardSize()
        // a notice up stands on the keyboard's top, which the row moves once laid out
        doOnNextLayout { post { undoStripMoved() } }
    }

    fun updateSelection(start: Int, end: Int) {
        broadcaster.onSelectionUpdate(start, end)
    }

    fun cursorMoved() = keyboardWindow.cursorMoved()

    fun offerCalculation(worked: Calculation.Worked?, at: Int, reported: Boolean) = kawaiiBar.offerCalculation(worked, at, reported)

    @RequiresApi(Build.VERSION_CODES.R)
    fun handleInlineSuggestions(response: InlineSuggestionsResponse): Boolean {
        return kawaiiBar.handleInlineSuggestions(response)
    }

    override fun dispatchTouchEvent(e: MotionEvent): Boolean = BoardLog.touched(this, e).let { ev -> pet?.around(ev) { super.dispatchTouchEvent(it) } ?: super.dispatchTouchEvent(ev) }

    override fun onInterceptTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) FloatingHandoff.newTouch(parent)
        return super.onInterceptTouchEvent(ev)
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        floatingController.attached()
        if (codeStrip != null || pet?.above == true) viewTreeObserver.addOnPreDrawListener(codeStripPlacer)
        // the scopes are torn down on detach; a re-attached view would silently do nothing
        if (!viewScope.isActive) Timber.e(IllegalStateException("InputView re-attached after detach"))
    }

    override fun onDetachedFromWindow() = SceneTrace.section("InputView detached") {
        viewTreeObserver.removeOnPreDrawListener(codeStripPlacer)
        floatingController.detached()
        keyboardPrefs.unregisterOnChangeListener(onKeyboardSizeChangeListener)
        ThemeManager.prefs.splitDock.unregisterOnChangeListener(onSplitDockChangeListener)
        KeyboardStyles.styleKey(floatingController.screenBuilt.landscape).unregisterOnChangeListener(onStyleChangeListener)
        ThemeManager.prefs.oneHandedSide.unregisterOnChangeListener(onStyleChangeListener)
        // a replaced view's windows are never detached: what they had going, the microphone above all, stops here
        broadcaster.onFinishInput()
        // rotation and a theme change swap the view without finishInput; the menu would stay at the old spot
        keyboardWindow.inputFinished()
        // clear DynamicScope, implies that InputView should not be attached again after detached.
        scope.clear()
        viewScope.cancel()
        super.onDetachedFromWindow()
    }

}

// a row not shown (0) stays so when the other one grows
private fun grownDp(enlarged: Boolean, rowDp: Int) = if (enlarged && rowDp > 0) maxOf(RustCodeRow.ENLARGED_DP, rowDp) else rowDp
