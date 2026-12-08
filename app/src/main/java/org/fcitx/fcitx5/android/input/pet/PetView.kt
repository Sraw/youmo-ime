/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.annotation.VisibleForTesting
import androidx.constraintlayout.widget.ConstraintLayout
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.engine.rs.RustPetHit
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyMotionSwitch
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetMachine
import org.fcitx.fcitx5.android.scene.pet.PetTrigger

/**
 * The pet over the keys or above them, in a box of [sizePx] that [place] puts; touches pass through to what is under it
 * but where [touch] takes them. One bitmap drawn a frame, redrawn only when the frame changes, and no timer where nothing
 * moves (motion off, a still idle, asleep). [cellPx] above 0: the cells it draws on read too ([hit]).
 */
@SuppressLint("ViewConstructor")
class PetView(context: Context, private val pet: Pet, val sizePx: Int, private val budget: Long, private val cellPx: Int = 0) : View(context) {

    private var frames: PetFrames? = null
    private var machine: PetMachine? = null
    private var loading = false
    // a sheet that would not decode stays so: not read again at each show
    private var failed = false
    private var screenOn = true
    private var motion = false
    private var showing = true
    // out of the way while a floating keyboard is dragged or scaled, where following it would shake
    private var away = false
    private var lifted = false
    // being set down: it gets back to its size by itself
    private var settling = false
    private var fadeTo = 1f
    // as dispatched: windowVisibility reads the window, which a view hidden with its parent does not change
    private var windowShown = false
    /** The frame drawn, as [PetMachine.frame] says it. */
    @VisibleForTesting
    internal var frame = 0
        private set

    private val box = Rect()
    private val src = Rect()
    private val dst = Rect()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val shadow = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = SHADOW }
    private val liftPx = LIFT_DP * resources.displayMetrics.density
    // standing above, its feet on the box's bottom: on the keyboard's top edge, the drag's shadow under them
    private val stands = PetFrames.stands(pet)

    /** Each touch on it, true for one it takes; none, all go to what is under it. */
    var touch: ((MotionEvent) -> Boolean)? = null

    /** Told when the frames are in, and with them [hit]. */
    var loaded: (() -> Unit)? = null

    /** Told as it is taken off the window, still on it: what it posted can be taken back then only. */
    var detached: (() -> Unit)? = null

    /** Told as it is put on a window, again after each [detached]. */
    var attached: (() -> Unit)? = null

    /** Over the keys' window, as [show] last said. */
    val shown: Boolean get() = showing

    /** The cells of [hitCellPx] in its box where some frame draws; none till the frames are in. */
    val hit: RustPetHit get() = frames?.hit ?: RustPetHit.None
    val hitCellPx: Int get() = frames?.cellPx ?: 0

    @VisibleForTesting
    internal val tick = Runnable { advance() }
    @VisibleForTesting
    internal val changed = { motionChanged() }
    @VisibleForTesting
    internal val prefChanged = ManagedPreference.OnChangeListener<Boolean> { _, _ -> motionChanged() }

    init {
        isClickable = false
        isFocusable = false
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    private val active: Boolean get() = showing && windowShown && screenOn && isAttachedToWindow

    /** Where its box's top-left corner is in the parent, which lays this view out at its own top-left. */
    fun place(left: Int, top: Int) {
        if (box.left == left && box.top == top && !box.isEmpty) return
        box.set(left, top, left + sizePx, top + sizePx)
        // moved, not laid out: a frame then redraws this box only, not the keys under it
        translationX = left.toFloat()
        translationY = top - if (lifted) liftPx else 0f
    }

    /** Drawn at [scale] of its box from the top-left, its frames kept as decoded: smaller at the bar's end than above. */
    fun scaled(scale: Float) {
        // at 1 the pivot does not matter
        if (lifted || scale == 1f && settling) return
        if (settling) {
            // set down where it shrinks: the settle to full size would undo it
            animate().cancel()
            settling = false
            // a fade under way stopped too: where it was going
            alpha = fadeTo
        } else if (scaleX == scale && pivotX == 0f) {
            return
        }
        pivotX = 0f
        pivotY = 0f
        scaleX = scale
        scaleY = scale
    }

    /** Lifted to be dragged: larger, a little up, a shadow under it, the drag state playing or its frame held. */
    fun lift(on: Boolean) {
        if (lifted == on) return
        lifted = on
        pivotX = sizePx / 2f
        pivotY = sizePx.toFloat()
        val s = if (on) LIFT_SCALE else 1f
        // moved at once: where it is set down is placed right after
        translationY = box.top - if (on) liftPx else 0f
        // set down over a moment, as a key lets go; picked up at once, under the finger
        if (!on && KeyMotionSwitch.on(context)) {
            settling = true
            animate().scaleX(s).scaleY(s).setDuration(DROP_MS).withEndAction { settling = false }.start()
        } else {
            settling = false
            animate().cancel()
            // only one not faded is picked up
            alpha = 1f
            scaleX = s
            scaleY = s
        }
        val m = machine
        if (m != null) {
            if (on) m.lift(SystemClock.uptimeMillis()) else m.drop(SystemClock.uptimeMillis())
            advance()
        }
        invalidate()
    }

    /** Faded with the text's cursor under it, so what is typed shows through. */
    fun fade(on: Boolean) {
        val a = if (on) FADED else 1f
        fadeTo = a
        // alpha alone: one being set down keeps settling
        if (KeyMotionSwitch.on(context)) animate().alpha(a).setDuration(FADE_MS).start() else alpha = a
    }

    fun away(on: Boolean) {
        if (away == on) return
        away = on
        visibility = if (showing && !away) VISIBLE else INVISIBLE
    }

    @VisibleForTesting
    internal val placed: Rect get() = box

    /** Hidden over another window than the keys': stopped; back, idle from its first frame. */
    fun show(on: Boolean) {
        if (showing == on) return
        showing = on
        // not GONE: that would lay the keyboard out again
        visibility = if (on && !away) VISIBLE else INVISIBLE
        if (on) start() else stop()
    }

    fun on(trigger: PetTrigger) {
        val m = machine ?: return
        if (!active) return
        // asked each key, so a switch turned off takes at once
        if (!KeyMotionSwitch.on(context)) {
            if (motion) motionChanged()
            return
        }
        if (!motion) {
            // back on with no callback (the system's animator scale): started here, and this key plays too
            start()
            if (!motion) return
        }
        m.on(trigger, SystemClock.uptimeMillis())
        advance()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        attached?.invoke()
        val prefs = AppPrefs.getInstance().advanced
        KeyMotionSwitch.listen(context, changed)
        prefs.keyboardMotion.registerOnChangeListener(prefChanged)
        prefs.disableAnimation.registerOnChangeListener(prefChanged)
    }

    override fun onDetachedFromWindow() {
        detached?.invoke()
        val prefs = AppPrefs.getInstance().advanced
        KeyMotionSwitch.unlisten(changed)
        prefs.keyboardMotion.unregisterOnChangeListener(prefChanged)
        prefs.disableAnimation.unregisterOnChangeListener(prefChanged)
        windowShown = false
        removeCallbacks(tick)
        frames?.release()
        frames = null
        machine = null
        super.onDetachedFromWindow()
    }

    // its own box only, pinned top-left and moved there: as big as the keys, each frame would redraw them all; set as it is
    // added, since one changed inside a layout pass is not read again by ConstraintLayout
    override fun setLayoutParams(params: ViewGroup.LayoutParams) {
        params.width = sizePx
        params.height = sizePx
        if (params is ConstraintLayout.LayoutParams) {
            params.rightToRight = ConstraintLayout.LayoutParams.UNSET
            params.bottomToBottom = ConstraintLayout.LayoutParams.UNSET
        }
        super.setLayoutParams(params)
    }

    override fun onScreenStateChanged(screenState: Int) {
        super.onScreenStateChanged(screenState)
        screenOn = screenState == SCREEN_STATE_ON
        if (active) start() else stop()
    }

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        windowShown = visibility == VISIBLE
        if (active) start() else stop()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean = touch?.invoke(event) ?: false

    // one picture but lifted, when it is never faded: an alpha is put on its paint, no layer drawn first
    override fun hasOverlappingRendering(): Boolean = lifted

    override fun onDraw(canvas: Canvas) {
        val sheet = frames?.sheet(PetMachine.stateOf(frame)) ?: return
        val i = PetMachine.frameOf(frame)
        val x = i % sheet.columns * sheet.frameWidth
        val y = i / sheet.columns * sheet.frameHeight
        src.set(x, y, x + sheet.frameWidth, y + sheet.frameHeight)
        paint.isFilterBitmap = PetFrames.fit(sheet, sizePx, dst, stands)
        if (lifted) canvas.drawOval(sizePx * SHADOW_INSET, sizePx * (1 - SHADOW_HEIGHT), sizePx * (1 - SHADOW_INSET), sizePx.toFloat(), shadow)
        canvas.drawBitmap(sheet.bitmap, src, dst, paint)
    }

    private fun start() {
        if (!active || failed) return
        val m = machine ?: return load()
        motion = KeyMotionSwitch.on(context)
        if (motion) m.shown(SystemClock.uptimeMillis()) else m.hidden()
        frame = 0
        invalidate()
        schedule(SystemClock.uptimeMillis())
    }

    private fun stop() {
        removeCallbacks(tick)
        machine?.hidden()
    }

    private fun load() {
        if (loading) return
        loading = true
        PetFrames.load(pet, sizePx, budget, cellPx) { loaded ->
            loading = false
            failed = loaded == null
            if (!isAttachedToWindow || loaded == null) return@load run { loaded?.release() }
            frames = loaded
            machine = PetMachine(loaded.pet).also { if (lifted) it.lift(SystemClock.uptimeMillis()) }
            start()
            this.loaded?.invoke()
        }
    }

    private fun motionChanged() {
        if (active) start()
    }

    private fun advance() {
        val m = machine ?: return
        if (!active) return
        if (!KeyMotionSwitch.on(context)) return motionChanged()
        val now = SystemClock.uptimeMillis()
        val f = m.frame(now)
        if (f != frame) {
            frame = f
            invalidate()
        }
        schedule(now)
    }

    private fun schedule(now: Long) {
        removeCallbacks(tick)
        val next = machine?.takeIf { motion }?.nextFrameAtMs(now) ?: return
        if (next != PetMachine.NONE) postDelayed(tick, next - now)
    }

    private companion object {
        const val FADED = 0.35f
        const val FADE_MS = 150L
        const val DROP_MS = 100L
        const val LIFT_SCALE = 1.12f
        const val LIFT_DP = 4f
        const val SHADOW = 0x33000000
        const val SHADOW_INSET = 0.2f
        const val SHADOW_HEIGHT = 0.1f
    }
}
