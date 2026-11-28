/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.content.Context
import android.graphics.Rect
import android.graphics.Region
import android.os.SystemClock
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.inputmethod.EditorInfo
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.dependency.TypedComponent
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Above
import org.fcitx.fcitx5.android.input.pet.PetPlacement.BarEnd
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetLimits
import org.fcitx.fcitx5.android.scene.pet.PetTrigger
import org.fcitx.fcitx5.android.utils.LowMemory
import org.mechdancer.dependency.Dependent
import org.mechdancer.dependency.manager.ManagedHandler
import org.mechdancer.dependency.manager.managedHandler
import org.mechdancer.dependency.manager.must
import kotlin.math.roundToInt

/**
 * A theme's pet on the keyboard: placed on a corner of [keys] (the board, as one-handed narrows it), at the end of [bar],
 * which leaves it the room, or standing on the keyboard's top edge over the app ([above], placed by [placeAbove]); shown
 * over the keys' window only, told each key. Standing above, tapped, double-tapped or swiped it runs what the user set
 * (`pet_actions`), long pressed it is dragged to where the user wants it (`pet_spots`).
 */
class PetHost private constructor(
    val view: PetView,
    private val pet: Pet,
    private val keys: View,
    private val bar: View,
    /** A child of the input view over the app, not of the keys' board. */
    val above: Boolean,
    /** Landscape and floating, for the spot the user dragged it to there. */
    private val where: PetSpotStore.Where,
) : TypedComponent<PetHost>(), Dependent, ManagedHandler by managedHandler(), InputBroadcastReceiver {

    private val density = view.resources.displayMetrics.density
    private val relayout = View.OnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> place() }
    // a settings change remakes the keys' window with the keyboard down too: shown only from a start to the next hide
    private var started = false
    private val hide = Runnable {
        started = false
        view.show(false)
        regionChanged()
    }

    private val service by manager.inputMethodService()
    private val keyActions: CommonKeyActionListener by manager.must()

    // fingers down on the input view now, the pet's own among them: one on the keys makes a touch on it typing that brushed it
    private var fingers = 0

    private val prefs = AppPrefs.getInstance().internal
    private val theme = PetPlacement.Theme(pet.align.start, dp(pet.offsetXDp), dp(pet.offsetYDp))
    private val sinkMax = dp(PetLimits.MAX_SINK_DP)
    private val gap = dp(GAP_DP)
    private val barSize = dp(KawaiiBarComponent.heightDp(view.context) - GAP_DP)
    private val config = ViewConfiguration.get(view.context)
    private val gate = PetTouchGate(config.scaledTouchSlop.toFloat(), ViewConfiguration.getLongPressTimeout().toLong(), ViewConfiguration.getDoubleTapTimeout().toLong())
    private var lastKeyMs = Long.MIN_VALUE / 2
    private var running = false

    // as last placed above: the keys' box and the room's top in the window, the input view's own place there
    private var placed: PetPlacement.Place? = null
    private var keysBox = Box(0, 0, 0, 0)
    private var roomTop = 0
    private var originX = 0
    private var originY = 0
    private var ltr = true
    private val boxInWindow = Rect()
    private var faded = false
    private var cursor: FloatArray? = null

    // a drag: where the box and the finger were as it was lifted, and whether it is at a snap line
    private var downLeft = 0
    private var downTop = 0
    private var downX = 0f
    private var downY = 0f
    private var snapped = false
    private val held = Runnable { if (gate.held(SystemClock.uptimeMillis())) lifted() }
    private val single = Runnable { gesture(gate.timeout(SystemClock.uptimeMillis())) }

    init {
        if (!above) {
            keys.addOnLayoutChangeListener(relayout)
            bar.addOnLayoutChangeListener(relayout)
        } else {
            view.touch = ::touched
            view.loaded = ::regionChanged
        }
        // made with the keys' window attached already, which a start attaches again
        view.show(false)
    }

    fun onKey(action: KeyAction) {
        if (!running) lastKeyMs = SystemClock.uptimeMillis()
        PetTriggers.of(action)?.let(view::on)
    }

    override fun onWindowAttached(window: InputWindow) {
        view.show(started && window is KeyboardWindow)
        regionChanged()
    }

    // hiding the keyboard leaves the IME window visible on newer Android (the insets animate it away), so a finish hides it;
    // another field's start comes in the same message and keeps it as it was
    override fun onFinishInput() {
        view.post(hide)
        cancelTouch()
    }

    override fun onStartInput(info: EditorInfo, capFlags: CapabilityFlags) {
        view.removeCallbacks(hide)
        started = true
        cursor = null
        fade(false)
    }

    /**
     * Placed over [root] on [keyboard]'s top within [keys]' column, below [topInset] of [root] (the status bar's or a
     * floating keyboard's room).
     */
    fun placeAbove(keys: View, keyboard: View, root: View, topInset: Int, moving: Boolean) {
        keys.getLocationInWindow(at)
        val (left, right) = at[0] to at[0] + keys.width
        keyboard.getLocationInWindow(at)
        val box = Box(left, at[1], right, at[1] + keyboard.height)
        root.getLocationInWindow(at)
        placeAbove(box, at[1] + topInset, at[0], at[1], root.layoutDirection == View.LAYOUT_DIRECTION_LTR, moving)
    }

    /**
     * Above: each frame, over [keys] (the keys' column, the keyboard's top edge as drawn, in the window), under [roomTop];
     * [originX], [originY] the input view's place in the window. [moving]: a floating keyboard dragged or scaled.
     */
    private fun placeAbove(keys: Box, roomTop: Int, originX: Int, originY: Int, ltr: Boolean, moving: Boolean) {
        view.away(moving)
        if (moving) return
        keysBox = keys
        this.roomTop = roomTop
        this.originX = originX
        this.originY = originY
        this.ltr = ltr
        if (gate.lifted) return
        val size = view.sizePx
        val was = placed
        val now = PetPlacement.place(keys, roomTop, size, theme, PetSpotStore.parse(prefs.petSpots.getValue())[where], sinkMax, ltr)
        placed = now
        when (now) {
            is Above -> {
                view.scaled(1f)
                room(now.roomLeft, size + gap)
                view.place(now.left - originX, now.top - originY)
                boxInWindow.set(now.left, now.top, now.left + size, now.top + size)
            }
            is BarEnd -> {
                room(now.left, barSize + gap)
                view.scaled(barSize.toFloat() / size)
                bar.getLocationInWindow(at)
                val left = if (now.left) at[0] + bar.paddingLeft - gap / 2 - barSize else at[0] + bar.width - bar.paddingRight + gap / 2
                view.place(left - originX, at[1] + bar.height / 2 - barSize / 2 - originY)
                boxInWindow.setEmpty()
            }
        }
        if (now != was) {
            if (now !is Above) fade(false) else cursor?.let { cursorAt(it[0], it[1], it[2]) }
            accessibility()
            regionChanged()
        }
    }

    private val at = IntArray(2)

    /** Where the pet takes touches above the keyboard, in the window: the cells it draws on, standing there and not faded. */
    /** Counted before the input view hands [ev] on. */
    fun fingersAfter(ev: MotionEvent) {
        fingers = when (ev.actionMasked) {
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> 0
            MotionEvent.ACTION_POINTER_UP -> ev.pointerCount - 1
            else -> ev.pointerCount
        }
    }

    fun region(out: Region) {
        if (placed !is Above || faded || view.visibility != View.VISIBLE) return
        val cell = view.hitCellPx
        if (cell == 0) return
        val r = Rect()
        for (c in view.hit) {
            r.set(boxInWindow.left + c.left * cell, boxInWindow.top + c.top * cell, boxInWindow.left + c.right * cell, boxInWindow.top + c.bottom * cell)
            if (r.intersect(boxInWindow)) out.op(r, Region.Op.UNION)
        }
    }

    /** The pet's box in the window standing above; null where it stands nowhere over the app. */
    fun boxAbove(): Box? = if (placed is Above && view.visibility == View.VISIBLE) Box(boxInWindow.left, boxInWindow.top, boxInWindow.right, boxInWindow.bottom) else null

    /** The text's cursor, in the window, at [x] from [top] to [bottom]; NaN: not known. */
    fun cursorAt(x: Float, top: Float, bottom: Float) {
        if (!above) return
        cursor = if (x.isNaN() || top.isNaN() || bottom.isNaN()) null else floatArrayOf(x, top, bottom)
        val box = boxAbove()
        fade(box != null && cursor != null && PetPlacement.covers(box, x, top, bottom))
    }

    private fun fade(on: Boolean) {
        if (faded == on) return
        faded = on
        view.fade(on)
        if (on) cancelTouch()
        regionChanged()
    }

    // the touchable region is worked out again on the next traversal (onComputeInsets)
    private fun regionChanged() {
        if (above) view.requestLayout()
    }

    private fun touched(e: MotionEvent): Boolean {
        if (placed !is Above || faded) return false
        val now = SystemClock.uptimeMillis()
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (!hits(e.x, e.y)) return false
                downLeft = boxInWindow.left
                downTop = boxInWindow.top
                downX = e.rawX
                downY = e.rawY
                view.removeCallbacks(single)
                if (gate.down(now, e.rawX, e.rawY, lastKeyMs, fingers > 1)) view.postDelayed(held, ViewConfiguration.getLongPressTimeout().toLong())
            }
            MotionEvent.ACTION_MOVE -> if (gate.lifted) dragTo(e.rawX, e.rawY) else gate.move(e.rawX, e.rawY)
            MotionEvent.ACTION_UP -> {
                view.removeCallbacks(held)
                val actions = actions()
                val act = gate.up(now, e.rawX, e.rawY, double = actions[Gesture.DOUBLE] != null)
                if (act == PetTouchGate.Act.DROP) dropped(e.rawX, e.rawY) else gesture(act)
            }
            MotionEvent.ACTION_CANCEL -> cancelTouch()
        }
        return true
    }

    // in the pet's drawn cells, not the box's empty corners
    private fun hits(x: Float, y: Float): Boolean {
        val cell = view.hitCellPx
        if (cell == 0) return false
        val c = (x / cell).toInt()
        val r = (y / cell).toInt()
        return view.hit.any { c >= it.left && c < it.right && r >= it.top && r < it.bottom }
    }

    private fun gesture(act: PetTouchGate.Act) {
        val g = when (act) {
            PetTouchGate.Act.TAP -> Gesture.TAP
            PetTouchGate.Act.DOUBLE -> Gesture.DOUBLE
            PetTouchGate.Act.SWIPE -> Gesture.SWIPE
            PetTouchGate.Act.WAIT -> return run { view.postDelayed(single, ViewConfiguration.getDoubleTapTimeout().toLong()) }
            PetTouchGate.Act.NONE, PetTouchGate.Act.DROP -> return
        }
        view.on(PetTrigger.TAP)
        actions()[g]?.let(::runCommand)
    }

    // its own command is no key typed: the next touch on it is not taken for typing that brushed it
    private fun runCommand(command: KeyCommand) {
        // as a key's swipe runs it; what reads the field, not in a password one
        if (command.readsField && service.inPasswordField) return
        running = true
        try {
            keyActions.listener.onKeyAction(KeyAction.ShortcutAction(KeyShortcut.Command(command)), KeyActionListener.Source.Keyboard)
        } finally {
            running = false
        }
    }

    private fun lifted() {
        view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        snapped = false
        view.lift(true)
    }

    private fun dragTo(rawX: Float, rawY: Float) {
        val size = view.sizePx
        val (left, top) = PetPlacement.dragged(keysBox, roomTop, size, downLeft + (rawX - downX).roundToInt(), downTop + (rawY - downY).roundToInt(), sinkMax)
        view.place(left - originX, top - originY)
        val snap = dp(SNAP_DP)
        val edge = left - keysBox.left <= snap || keysBox.right - size - left <= snap || (keysBox.top - (top + size)) in 0..snap
        if (edge && !snapped) view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        snapped = edge
    }

    private fun dropped(rawX: Float, rawY: Float) {
        val size = view.sizePx
        val (left, top) = PetPlacement.dragged(keysBox, roomTop, size, downLeft + (rawX - downX).roundToInt(), downTop + (rawY - downY).roundToInt(), sinkMax)
        val spot = PetPlacement.spot(keysBox, roomTop, size, left, top, sinkMax, dp(SNAP_DP))
        view.lift(false)
        saveSpot(spot)
    }

    private fun saveSpot(spot: PetPlacement.Spot?) {
        val spots = PetSpotStore.parse(prefs.petSpots.getValue())
        prefs.petSpots.setValue(spots.with(where, spot).serialize())
        placed = null
        placeAbove(keysBox, roomTop, originX, originY, ltr, moving = false)
    }

    private fun cancelTouch() {
        view.removeCallbacks(held)
        view.removeCallbacks(single)
        val wasLifted = gate.lifted
        gate.cancel()
        if (wasLifted) {
            view.lift(false)
            placed = null
            placeAbove(keysBox, roomTop, originX, originY, ltr, moving = false)
        }
    }

    private fun actions() = PetActionStore.parse(prefs.petActions.getValue())

    // what a screen reader offers: the gestures set, and moving the pet a tenth of the way at a time
    private fun accessibility() {
        PetAccessibility.set(view, placed is Above, actions(), ::runCommand, ::nudge)
    }

    private fun nudge(dx: Int, dy: Int): Boolean {
        val now = placed as? Above ?: return false
        if (dx == 0 && dy == 0) {
            saveSpot(null)
            return true
        }
        val size = view.sizePx
        val from = PetSpotStore.parse(prefs.petSpots.getValue())[where] ?: PetPlacement.spotOf(keysBox, roomTop, size, now, sinkMax)
        val to = PetPlacement.nudged(keysBox, size, from, dx, dy) ?: return false
        saveSpot(to)
        return true
    }

    private fun place() {
        val size = view.sizePx
        val ltr = view.layoutDirection == View.LAYOUT_DIRECTION_LTR
        if (pet.place == Pet.Place.BAR_END) {
            room(!ltr, size + gap)
            // the bar's side padding is screen edge, not slot: the pet sits next to the candidates
            val tx = bar.translationX.roundToInt()
            val half = gap / 2
            val left = if (ltr) bar.right + tx - bar.paddingRight + half else bar.left + tx + bar.paddingLeft - half - size
            view.place(left, (bar.top + bar.bottom) / 2 + bar.translationY.roundToInt() - size / 2)
            return
        }
        val x = dp(pet.offsetXDp)
        val y = dp(pet.offsetYDp)
        val tx = keys.translationX.roundToInt()
        val left = if (pet.align.start == ltr) keys.left + tx + x else keys.right + tx - size - x
        val top = if (pet.align.top) keys.top + y else keys.bottom - size - y
        view.place(left, top)
    }

    // left or right, not end: ConstraintLayout keeps a left/right-constrained view's own left and right margins over marginEnd.
    // [left] null: no room, the pet nowhere over the bar
    private fun room(left: Boolean?, slot: Int) {
        val (l, r) = when (left) {
            true -> slot to 0
            false -> 0 to slot
            null -> 0 to 0
        }
        val lp = bar.layoutParams as ConstraintLayout.LayoutParams
        if (lp.leftMargin != l || lp.rightMargin != r) {
            bar.updateLayoutParams<ConstraintLayout.LayoutParams> {
                leftMargin = l
                rightMargin = r
            }
        }
    }

    private fun dp(v: Double) = (v * density).roundToInt()

    companion object {
        // the bar's end slot is the pet and this, half each side
        private const val GAP_DP = 4.0
        private const val SNAP_DP = 12.0
        private const val CELL_DP = 4.0

        /**
         * The theme's pet, or null where it has none: then nothing is made, nothing told. One standing above, where the
         * user would not have it there ([ThemeManager.prefs]), is at the bar's end; [where] says which of the user's spots is this one's.
         */
        fun of(context: Context, theme: Theme, keys: View, bar: View, where: PetSpotStore.Where = PetSpotStore.Where(landscape = false, floating = false)): PetHost? {
            val drawn = (theme as? Theme.Pack)?.drawn?.pet ?: return null
            val pet = if (drawn.place == Pet.Place.ABOVE && !ThemeManager.prefs.petAbove.getValue()) drawn.copy(place = Pet.Place.BAR_END) else drawn
            val above = pet.place == Pet.Place.ABOVE
            val sizeDp = if (pet.place == Pet.Place.BAR_END) minOf(pet.sizeDp, KawaiiBarComponent.heightDp(context) - GAP_DP) else pet.sizeDp
            val density = context.resources.displayMetrics.density
            val budget = if (LowMemory.on(context)) PetFrames.LOW_MEMORY_BUDGET_BYTES else PetFrames.BUDGET_BYTES
            val cell = if (above) (CELL_DP * density).roundToInt().coerceAtLeast(1) else 0
            val view = PetView(context, pet, (sizeDp * density).roundToInt(), budget, cell)
            return PetHost(view, pet, keys, bar, above, where).also {
                if (pet.place == Pet.Place.BAR_END) {
                    val ltr = context.resources.configuration.layoutDirection == View.LAYOUT_DIRECTION_LTR
                    it.room(!ltr, view.sizePx + it.gap)
                }
            }
        }
    }
}
