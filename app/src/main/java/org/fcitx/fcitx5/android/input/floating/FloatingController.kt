/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.os.Looper
import android.view.View
import android.view.ViewGroup
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.graphics.ColorUtils
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import kotlin.math.roundToInt
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustFloating
import org.fcitx.fcitx5.android.engine.rs.RustFloatingResize
import org.fcitx.fcitx5.android.engine.rs.RustFloatingSwitch
import org.fcitx.fcitx5.android.engine.rs.RustHandoffTouch
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.input.floating.FloatingSwitch.Bounds
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneWindow
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.scene.engine.WindowLooks
import org.fcitx.fcitx5.android.utils.interpolator
import org.fcitx.fcitx5.android.utils.motionSettings
import splitties.dimensions.dp

/**
 * The floating keyboard and the docked keyboard's handle (始终显示悬浮条). Docked, the grip held lets
 * the keyboard go floating under the finger, which drags it on ([FloatingHandoff]); floating, docking
 * slides it down first; switched to floating while shown, it shrinks from the docked keyboard.
 */
class FloatingController(
    private val root: ViewGroup,
    private val theme: Theme,
    private val find: (View?) -> FloatingController?,
) {
    private val context = root.context
    private val prefs = ThemeManager.prefs

    /** What this writes is its shape's 键盘样式: the view taken out after a turn docks the shape it floated on. */
    val screenBuilt = KeyboardArea.screen(context)

    /** Read once: the view is made anew as it changes. */
    val floating = KeyboardStyles.of(screenBuilt).floating

    val splitsBuilt = KeyboardStyles.of(screenBuilt).splits

    private val side = prefs.floatingHandle.getValue()
    val handleAtBottom = side == FloatingHandleSide.Bottom

    // its width set: the input view lays its keys out
    private var onResize: () -> Unit = {}

    // declared before the handle, which is made with it
    private val resizing = object : FloatingHandle.Resizing {
        override fun start() = beginResize()
        override fun move(dx: Float, dy: Float) {
            resize?.let { resizeTo(it.widthDp(dx, dy)) }
        }
        override fun end() = endResize()
        override fun step(bigger: Boolean): Boolean = stepResize(bigger)
    }

    /** Docked: the same strip if 始终显示悬浮条 (read once too). */
    val handle: FloatingHandle? = when {
        floating -> FloatingHandle(context, theme, side, FloatingHandle.Mode.Floating(::drag, ::drop, ::dock, resizing), handleLook())
        prefs.alwaysShowHandle.getValue() -> FloatingHandle(context, theme, side, FloatingHandle.Mode.Docked(::detach), handleLook())
        else -> null
    }

    fun handleLook(scenes: Set<String> = SceneWindow.scenes(context, theme, floating)): WindowLooks.Handle =
        SceneWindow.handle(theme, scenes, side == FloatingHandleSide.Top)

    private val switch = RustFloatingSwitch()
    private lateinit var keyboard: View

    var placer: FloatingPlacer? = null
        private set

    // across the bottom of the screen while a drag is in the docking zone
    private val dockMark = if (!floating) null else View(context).apply {
        background = GradientDrawable().apply {
            cornerRadius = dp(4f)
            setColor(ColorUtils.setAlphaComponent(theme.accentKeyBackgroundColor, DOCK_MARK_ALPHA))
            setStroke(dp(FloatingPlacer.DOCK_MARK_STROKE_DP).toInt(), ColorUtils.setAlphaComponent(theme.accentKeyBackgroundColor, DOCK_MARK_STROKE_ALPHA))
        }
        alpha = 0f
        isVisible = false
        // it opens up from the bottom and folds back down
        addOnLayoutChangeListener { v, _, top, _, bottom, _, _, _, _ -> v.pivotY = (bottom - top).toFloat() }
    }

    val carried: FloatingHandoff.Receiver? = if (!floating) null else object : FloatingHandoff.Receiver {
        override fun drag(dx: Float, dy: Float) = this@FloatingController.drag(dx, dy)
        override fun drop(lifted: Boolean) = this@FloatingController.drop(lifted)
    }

    fun setUp(keyboard: View, onResize: () -> Unit = {}) {
        this.keyboard = keyboard
        this.onResize = onResize
        if (!floating) return
        dockMark?.let {
            root.addView(it, root.indexOfChild(keyboard), ConstraintLayout.LayoutParams(0, context.dp(FloatingPlacer.DOCK_MARK_DP)).apply {
                startToStart = ConstraintLayout.LayoutParams.PARENT_ID
                endToEnd = ConstraintLayout.LayoutParams.PARENT_ID
                bottomToBottom = ConstraintLayout.LayoutParams.PARENT_ID
            })
        }
        FloatingCorners.frame(keyboard, ::cornerPx, SceneWindow.px(context, frame.elevationDp), frame.shadowColor?.value)
        frame.border?.let { FloatingCorners.border(keyboard, SceneWindow.px(context, it.widthDp), it.color.value, ::cornerPx) }
        placer = FloatingPlacer(root, keyboard, FloatingStore.places(screenBuilt.landscape)).also {
            it.onZone = ::showDockMark
            it.onPlaced = ::showGrowth
        }
        keyboard.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> laidOut() }
    }

    fun keepAbove(layer: View) {
        if (floating) FloatingCorners.keepAbove(layer, keyboard)
    }

    fun insets(bottom: Int, top: Int, gestures: Boolean) {
        val placer = placer ?: return
        placer.bottomInset = bottom
        placer.topInset = top
        placer.markOverBar = gestures
        dockMark?.updateLayoutParams<ViewGroup.MarginLayoutParams> {
            bottomMargin = RustFloating.markMargin(bottom, context.dp(FloatingPlacer.DOCK_MARK_DP), gestures)
        }
    }

    /** All of it that takes touches; false docked. */
    fun region(out: Rect): Boolean {
        placer?.region(out) ?: return false
        return true
    }

    /** [ended]: no finger down to drop it (TalkBack), kept there at once. */
    fun grab(x: Float, y: Float, from: Bounds, ended: Boolean = false) {
        if (floating) switch.grab(x, y, from, ended)
    }

    fun attached() {
        val docked = DockedBounds.take(root.parent)
        if (floating && docked != null) switch.shrinkFrom(docked)
    }

    fun detached() {
        // taken out mid-resize (a turn): what it was resized to so far is not kept
        if (resize != null) FloatingStore.resizing(screenBuilt.landscape, null)
        resize = null
        if (!floating && keyboard.isShown && keyboard.isLaidOut) root.parent?.let { DockedBounds.leave(it, keyboard.bounds()) }
        // made anew under its slide down (a turn, a theme): docked all the same, once this is done with
        if (switch.slideOver()) Handler(Looper.getMainLooper()).post { KeyboardStyles.floatingOff(screenBuilt) }
    }

    fun inputEnded() = switch.inputEnded()

    val moving: Boolean
        get() = placer?.dragging == true || resize != null || switch.docking || (floating && (keyboard.scaleX != 1f || keyboard.scaleY != 1f))

    private fun drag(dx: Float, dy: Float) {
        if (switch.drag(dx, dy)) placer?.drag(dx, dy, handleAtBottom)
    }

    // let go in the zone at the bottom: docked, as Gboard's
    private fun drop(lifted: Boolean) {
        if (switch.drop() && placer?.drop(lifted) == true) dock()
    }

    // the view is made anew for floating, so the rest of the touch is passed to the new one from the frame
    // both are in. TalkBack's long press is no touch: nothing carried on (a later touch would be taken for
    // it), and its place kept as laid out, else lost on the next turn or theme
    private fun detach(rawX: Float, rawY: Float, touch: RustHandoffTouch?) {
        val frame = root.parent as? ViewGroup ?: return
        InputFeedbacks.hapticFeedback(keyboard, longPress = true)
        val at = IntArray(2).also { root.getLocationOnScreen(it) }
        val from = keyboard.bounds()
        KeyboardStyles.floatingOn(screenBuilt)
        val next = { find(frame.getChildAt(0)) }
        next()?.grab(rawX - at[0], rawY - at[1], from, ended = touch == null)
        if (touch != null) FloatingHandoff(frame, touch, rawX, rawY) { next()?.carried }.start()
    }

    private fun laidOut() {
        val placer = placer ?: return
        when (val layout = switch.laidOut()) {
            FloatingSwitch.Layout.Spot -> placer.place()
            FloatingSwitch.Layout.Sliding -> Unit
            is FloatingSwitch.Layout.Placed -> placeGrabbed(placer, layout.grab)
        }
    }

    private fun placeGrabbed(placer: FloatingPlacer, grab: FloatingSwitch.Grab) {
        val board = keyboard
        val handle = handle ?: return
        if (grab.underFinger) placer.grabbed(grab.x, grab.y, handle.left + handle.width / 2f, handle.top + handle.height / 2f, keep = grab.ended)
        else placer.place()
        val ms = RustMotion.enter(Motion.Long, motionSettings())
        if (ms == 0L || board.width == 0 || board.height == 0) return
        board.scaleX = RustFloating.startScale(grab.from.width, board.width.toFloat())
        board.scaleY = RustFloating.startScale(grab.from.height, board.height.toFloat())
        board.pivotX = RustFloating.pivot(grab.from.left, grab.from.width, board.left + board.translationX, board.width.toFloat())
        board.pivotY = RustFloating.pivot(grab.from.top, grab.from.height, board.top + board.translationY, board.height.toFloat())
        board.animate().scaleX(1f).scaleY(1f).setDuration(ms).setInterpolator(Motion.Curve.Move.interpolator).setListener(null).start()
    }

    // ended or cancelled, it docks
    private fun dock() {
        val ms = RustMotion.enter(Motion.Long, motionSettings())
        when (switch.dock(animates = ms > 0L && keyboard.isLaidOut)) {
            FloatingSwitch.Dock.Now -> KeyboardStyles.floatingOff(screenBuilt)
            FloatingSwitch.Dock.Sliding -> Unit
            // laid out at the bottom in the middle, moved from there by translation
            FloatingSwitch.Dock.Slide -> keyboard.animate().translationX(0f).translationY(0f).scaleX(1f).scaleY(1f)
                .setDuration(ms).setInterpolator(Motion.Curve.Move.interpolator)
                .setListener(object : AnimatorListenerAdapter() {
                    override fun onAnimationEnd(animation: Animator) = slid()
                    override fun onAnimationCancel(animation: Animator) = slid()
                })
                .start()
        }
    }

    // a right corner staying at [stayX], [stayY]: its top as it [growsDown], else its bottom. The limit buzzed once
    private var resize: RustFloatingResize? = null
    private var stayX = 0f
    private var stayY = 0f
    private var growsDown = true
    private var barsPx = 0f
    private var startDp = 0
    private var resizedDp = 0
    private var limit = FloatingKeyboard.Limit.None

    private fun beginResize() {
        val placer = placer ?: return
        if (!keyboard.isLaidOut || switch.docking) return
        // nor while it still grows from the docked keyboard (scaled: its bounds not yet its own)
        if (placer.dragging || keyboard.scaleX != 1f || keyboard.scaleY != 1f) return
        val size = KeyboardArea.floatingSize(screenBuilt)
        val left = keyboard.left + keyboard.translationX
        val top = keyboard.top + keyboard.translationY
        val w = keyboard.width.toFloat()
        val h = keyboard.height.toFloat()
        val roomTop = placer.topInset.toFloat()
        val roomBottom = roomTop + placer.room
        growsDown = growsDown(placer)
        stayX = left + w
        stayY = if (growsDown) top else top + h
        barsPx = h - size.keysHeightPx
        val along = if (growsDown) roomBottom - top else top + h - roomTop
        val r = RustFloatingResize(
            size.widthDp, context.resources.displayMetrics.density, w, h, size.keysHeightPx.toFloat(), growsDown,
            KeyboardArea.floatingBounds(screenBuilt), stayX, along,
        )
        resize = r
        startDp = size.widthDp
        resizedDp = size.widthDp
        limit = r.limit(size.widthDp)
    }

    private fun growsDown(placer: FloatingPlacer): Boolean {
        val top = keyboard.top + keyboard.translationY
        val roomTop = placer.topInset.toFloat()
        return RustFloating.growsDown(handleAtBottom, top, top + keyboard.height, roomTop, roomTop + placer.room)
    }

    // not while one is under way: the way it grows is set as it begins
    private fun showGrowth(known: Boolean? = null) {
        val placer = placer ?: return
        if (resize == null) handle?.showGrowth(known ?: growsDown(placer))
    }

    // the keys' scene made again at the size, the bars only wider; its staying corner where it was
    private fun resizeTo(dp: Int) {
        val r = resize ?: return
        val placer = placer ?: return
        val now = r.limit(dp)
        if (now != limit && now != FloatingKeyboard.Limit.None) InputFeedbacks.hapticFeedback(keyboard)
        limit = now
        if (dp == resizedDp) return
        resizedDp = dp
        FloatingStore.resizing(screenBuilt.landscape, dp)
        val size = KeyboardArea.floatingSize(screenBuilt)
        val w = context.dp(size.widthDp).toFloat()
        val h = barsPx + size.keysHeightPx
        placer.resized(stayX - w, (if (growsDown) stayY else stayY - h) - placer.topInset, w, h)
        keyboard.updateLayoutParams { width = w.roundToInt() }
        onResize()
    }

    private fun endResize() {
        resize ?: return
        resize = null
        if (resizedDp != startDp) {
            FloatingStore.keepWidth(screenBuilt.landscape, resizedDp)
            placer?.keep()
        } else {
            FloatingStore.resizing(screenBuilt.landscape, null)
        }
        showGrowth()
        // the floating code strip, hidden while resized, shows again on one (InputView)
        keyboard.invalidate()
    }

    // TalkBack's 放大 or 缩小 (no finger): a tenth at once
    private fun stepResize(bigger: Boolean): Boolean {
        beginResize()
        val r = resize ?: return false
        val dp = r.step(resizedDp, bigger)
        val changed = dp != resizedDp
        resizeTo(dp)
        endResize()
        if (r.limit(dp) != FloatingKeyboard.Limit.None) {
            if (!changed) InputFeedbacks.hapticFeedback(keyboard)
            announce(context.getString(if (bigger) R.string.floating_keyboard_biggest else R.string.floating_keyboard_smallest))
        }
        return changed
    }

    // announceForAccessibility is deprecated from API 36 for describing the UI, but nothing on screen says 已是最大
    @Suppress("DEPRECATION")
    private fun announce(text: String) = handle?.announceForAccessibility(text)

    private fun slid() {
        if (switch.slideOver()) KeyboardStyles.floatingOff(screenBuilt)
    }

    private fun showDockMark(shown: Boolean) {
        val mark = dockMark ?: return
        mark.animate().cancel()
        val motion = motionSettings()
        // as Gboard's
        if (shown) {
            InputFeedbacks.hapticFeedback(keyboard)
            if (!mark.isVisible) {
                mark.scaleY = 0f
                mark.isVisible = true
            }
            mark.animate().alpha(1f).scaleY(1f).setInterpolator(Motion.Curve.Enter.interpolator)
                .setDuration(RustMotion.enter(Motion.Long, motion)).withEndAction(null).start()
        } else {
            mark.animate().alpha(0f).scaleY(0f).setInterpolator(Motion.Curve.Exit.interpolator)
                .setDuration(RustMotion.exit(Motion.Medium, motion)).withEndAction { mark.isVisible = false }.start()
        }
    }

    // worked out once: a turn, another size or 紧凑 makes the input view and this controller anew, which its
    // border, shadow and elevation (set once in setUp) rely on too
    private val frame: WindowLooks.Frame by lazy { SceneWindow.frame(theme, SceneWindow.scenes(context, theme, floating = true)) }
    private var corneredWidth = -1
    private var corneredHeight = -1
    private var corneredPx = 0f

    private fun cornerPx(): Float {
        if (keyboard.width == corneredWidth && keyboard.height == corneredHeight) return corneredPx
        val f = frame
        corneredPx = if (f.round) minOf(keyboard.width, keyboard.height) / 2f else SceneWindow.px(context, f.radiusDp) * KeyboardArea.floatingSize(screenBuilt).resize
        corneredWidth = keyboard.width
        corneredHeight = keyboard.height
        return corneredPx
    }

    private fun View.bounds() = Bounds(left.toFloat(), top.toFloat(), width.toFloat(), height.toFloat())

    private companion object {
        const val DOCK_MARK_ALPHA = 0x33
        const val DOCK_MARK_STROKE_ALPHA = 0x80
    }
}
