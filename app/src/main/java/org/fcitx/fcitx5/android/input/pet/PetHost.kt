/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.content.Context
import android.graphics.Rect
import android.graphics.Region
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.inputmethod.EditorInfo
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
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
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Dock
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetLimits
import org.fcitx.fcitx5.android.scene.pet.PetState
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
 * over the keys' window only, told each key. Tapped, double-tapped or swiped it runs what the user set (`pet_actions`);
 * standing above, long pressed it is dragged to where the user wants it (`pet_spots`).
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
        followCursor()
    }

    private val service by manager.inputMethodService()
    private val keyActions: CommonKeyActionListener by manager.must()
    private val kawaiiBar: KawaiiBarComponent by manager.must()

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
    // the finger on it: another landing on it, or one going down or up anywhere else, is not the pet's
    private var downId = MotionEvent.INVALID_POINTER_ID
    private var keyboard: KeyboardWindow? = null
    // a ManagedPreference holds its listeners weakly
    private val onActions = ManagedPreference.OnChangeListener<String> { _, _ -> accessibility() }
    // posted: the keys' own listener works out whether they write, in no set order with this one
    private val onWriting = ManagedPreference.OnChangeListener<Boolean> { _, _ -> view.post { accessibility() } }

    // as last placed above: the keys' box and the room's top in the window, the input view's own place there, the bar
    private var placed: PetPlacement.Place? = null
    private var keysBox = Box(0, 0, 0, 0)
    private var roomTop = 0
    private var originX = 0
    private var originY = 0
    private var ltr = true
    private var dock = Dock(0, 0, 0, 0)
    private var barTop = 0
    private var barHeight = 0
    // what it was placed from, read each frame: placed anew only when one of them changed
    private val seen = IntArray(SEEN)
    private val reading = IntArray(SEEN)
    private var spotsRead: String? = null
    private var spot: PetPlacement.Spot? = null
    private val boxInWindow = Rect()
    private var box: Box? = null
    private val cellRect = Rect()
    // the cells as last merged, kept till the box or the cells change: the region is asked for on every traversal
    private val cells = Region()
    private val cellsBox = Rect()
    private var cellsHit: List<PetHitShape.Cells>? = null
    private var faded = false
    private var cursor: FloatArray? = null
    // whether the service was asked for the text's cursor; null: not yet in this field
    private var cursorAsked: Boolean? = null

    // a drag: where the box and the finger were as it was lifted, and whether it is at a snap line
    private var downLeft = 0
    private var downTop = 0
    private var downX = 0f
    private var downY = 0f
    private var snapped = false
    private val held = Runnable { if (gate.held(SystemClock.uptimeMillis(), lifts = placed is Above)) lifted() }
    private val single = Runnable { gesture(gate.timeout(SystemClock.uptimeMillis())) }

    init {
        view.touch = ::touched
        // a pending tap or hold would otherwise run on the keyboard that replaced this one
        view.detached = {
            cancelTouch(replace = false)
            prefs.petActions.unregisterOnChangeListener(onActions)
            prefs.handwritingOpen.unregisterOnChangeListener(onWriting)
        }
        view.attached = {
            prefs.petActions.registerOnChangeListener(onActions)
            prefs.handwritingOpen.registerOnChangeListener(onWriting)
            accessibility()
        }
        if (!above) {
            keys.addOnLayoutChangeListener(relayout)
            bar.addOnLayoutChangeListener(relayout)
        } else {
            view.loaded = ::regionChanged
        }
        // made with the keys' window attached already, which a start attaches again
        view.show(false)
    }

    fun onKey(action: KeyAction) {
        if (!running) {
            tapNow()
            lastKeyMs = SystemClock.uptimeMillis()
        }
        PetTriggers.of(action)?.let(view::on)
    }

    override fun onWindowAttached(window: InputWindow) {
        // a tap waiting for a second one is for the window it was made on
        cancelTouch()
        keyboard = window as? KeyboardWindow
        view.show(started && keyboard != null)
        regionChanged()
        followCursor()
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
        cursorAsked = null
        followCursor()
        accessibility()
    }

    /**
     * Placed over [root] on [keyboard]'s top within [keys]' column, below [topInset] of [root] (the status bar's or a
     * floating keyboard's room); each frame, so placed anew only when something it is placed from changed. [moving]: a
     * floating keyboard dragged or scaled.
     */
    fun placeAbove(keys: View, keyboard: View, root: View, topInset: Int, moving: Boolean) {
        view.away(moving)
        if (moving) return
        val r = reading
        keys.getLocationInWindow(at)
        r[KEYS_LEFT] = at[0]
        r[KEYS_RIGHT] = at[0] + keys.width
        keyboard.getLocationInWindow(at)
        r[KEYS_TOP] = at[1]
        r[KEYS_BOTTOM] = at[1] + keyboard.height
        root.getLocationInWindow(at)
        r[ROOM_TOP] = at[1] + topInset
        r[ORIGIN_X] = at[0]
        r[ORIGIN_Y] = at[1]
        r[LTR] = if (root.layoutDirection == View.LAYOUT_DIRECTION_LTR) 1 else 0
        val b = kawaiiBar.view
        b.getLocationInWindow(at)
        r[BAR_LEFT] = at[0] + b.paddingLeft
        r[BAR_RIGHT] = at[0] + b.width - b.paddingRight
        r[BAR_TOP] = at[1]
        r[BAR_HEIGHT] = b.height
        r[SLOT] = kawaiiBar.endSlotPx
        val spots = prefs.petSpots.getValue()
        if (spots != spotsRead) {
            spotsRead = spots
            spot = PetSpotStore.parse(spots)[where]
        } else if (placed != null && r.contentEquals(seen)) {
            return
        }
        r.copyInto(seen)
        keysBox = Box(r[KEYS_LEFT], r[KEYS_TOP], r[KEYS_RIGHT], r[KEYS_BOTTOM])
        roomTop = r[ROOM_TOP]
        originX = r[ORIGIN_X]
        originY = r[ORIGIN_Y]
        ltr = r[LTR] == 1
        dock = Dock(r[BAR_LEFT], r[BAR_RIGHT], r[SLOT], gap)
        barTop = r[BAR_TOP]
        barHeight = r[BAR_HEIGHT]
        placeNow()
    }

    /** Above, from what [placeAbove] last read: over the keys' column, under the room's top, sunk only into the bar's ends. */
    private fun placeNow() {
        if (gate.lifted) return
        val size = view.sizePx
        val was = placed
        val now = PetPlacement.place(keysBox, roomTop, size, theme, spot, sinkMax, ltr, dock)
        placed = now
        when (now) {
            is Above -> {
                view.scaled(1f)
                kawaiiBar.petRoom(now.roomLeft?.let { it == ltr }, dock.room(size))
                view.place(now.left - originX, now.top - originY)
                boxInWindow.set(now.left, now.top, now.left + size, now.top + size)
            }
            is BarEnd -> {
                kawaiiBar.petRoom(now.left == ltr, dock.room(barSize))
                view.scaled(barSize.toFloat() / size)
                view.place(dock.leftOf(barSize, now.left) - originX, barTop + barHeight / 2 - barSize / 2 - originY)
                boxInWindow.setEmpty()
            }
        }
        box = if (now is Above) Box(boxInWindow.left, boxInWindow.top, boxInWindow.right, boxInWindow.bottom) else null
        if (now != was) {
            if (now !is Above) fade(false) else cursor?.let { cursorAt(it[0], it[1], it[2]) }
            accessibility()
            regionChanged()
            followCursor()
        }
    }

    private val at = IntArray(2)

    /**
     * The input view's [dispatch] of [ev]: fingers counted before the pet gets its part of the touch, told after, so a
     * finger it did not take keeps it off the next one.
     */
    fun around(ev: MotionEvent, dispatch: (MotionEvent) -> Boolean): Boolean {
        fingersAfter(ev)
        val handled = dispatch(ev)
        handedOn(ev)
        return handled
    }

    private fun fingersAfter(ev: MotionEvent) {
        // a touch it took that never ended (the window hidden under it) is not this one
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) downId = MotionEvent.INVALID_POINTER_ID
        fingers = when (ev.actionMasked) {
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> 0
            MotionEvent.ACTION_POINTER_UP -> ev.pointerCount - 1
            else -> ev.pointerCount
        }
    }

    /** After the input view handed [ev] on: a finger going down or up that the pet did not take keeps it off the next touch soon after, as a key does. */
    private fun handedOn(ev: MotionEvent) {
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN, MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val id = ev.getPointerId(ev.actionIndex)
                if (id != downId) {
                    if (ev.actionMasked == MotionEvent.ACTION_DOWN || ev.actionMasked == MotionEvent.ACTION_POINTER_DOWN) tapNow()
                    lastKeyMs = SystemClock.uptimeMillis()
                } else if (ev.actionMasked == MotionEvent.ACTION_UP || ev.actionMasked == MotionEvent.ACTION_POINTER_UP) {
                    downId = MotionEvent.INVALID_POINTER_ID
                }
            }
            MotionEvent.ACTION_CANCEL -> downId = MotionEvent.INVALID_POINTER_ID
        }
    }

    /** Where the pet takes touches above the keyboard, in the window: the cells it draws on, standing there and not faded. */
    fun region(out: Region) {
        if (placed !is Above || faded || view.visibility != View.VISIBLE) return
        val cell = view.hitCellPx
        if (cell == 0) return
        val hit = view.hit
        if (hit !== cellsHit || cellsBox != boxInWindow) {
            cellsHit = hit
            cellsBox.set(boxInWindow)
            cells.setEmpty()
            val r = cellRect
            for (c in hit) {
                r.set(boxInWindow.left + c.left * cell, boxInWindow.top + c.top * cell, boxInWindow.left + c.right * cell, boxInWindow.top + c.bottom * cell)
                if (r.intersect(boxInWindow)) cells.op(r, Region.Op.UNION)
            }
        }
        out.op(cells, Region.Op.UNION)
    }

    /** The pet's box in the window standing above; null where it stands nowhere over the app. */
    fun boxAbove(): Box? = box?.takeIf { view.visibility == View.VISIBLE }

    /** The text's cursor, in the window, at [x] from [top] to [bottom]; NaN: not known. */
    fun cursorAt(x: Float, top: Float, bottom: Float) {
        if (!above) return
        cursor = if (x.isNaN() || top.isNaN() || bottom.isNaN()) null else floatArrayOf(x, top, bottom)
        val box = boxAbove()
        fade(box != null && cursor != null && PetPlacement.covers(box, x, top, bottom))
    }

    // not while dragged: the box it is lifted from is no longer where it is
    private fun fade(on: Boolean) {
        if (faded == on || on && gate.lifted) return
        faded = on
        view.fade(on)
        if (on) cancelTouch()
        regionChanged()
        if (above) accessibility()
    }

    // the touchable region is worked out again on the next traversal (onComputeInsets), which a redraw makes; the input
    // view's, as the pet's own is dropped while it is hidden
    private fun regionChanged() {
        if (above) (view.parent as? View)?.invalidate()
    }

    /** Whether the text's cursor is wanted: standing above, shown, in a field. */
    val followsCursor: Boolean get() = above && started && placed is Above && view.shown

    private fun followCursor() {
        val want = followsCursor
        if (!above || want == cursorAsked) return
        cursorAsked = want
        service.petFollowsCursor(want)
    }

    private fun touched(e: MotionEvent): Boolean {
        val now = SystemClock.uptimeMillis()
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (!hits(e.x, e.y) || !takes()) return false
                downLeft = boxInWindow.left
                downTop = boxInWindow.top
                downX = e.rawX
                downY = e.rawY
                val counts = gate.down(now, e.rawX, e.rawY, lastKeyMs, fingers > 1)
                // over the keys or the bar, typing that brushed it is theirs; above, the app is another window, not there to take it
                if (!counts && placed !is Above) return false
                downId = e.getPointerId(0)
                if (counts) view.postDelayed(held, ViewConfiguration.getLongPressTimeout().toLong())
            }
            // two fingers on it are no gesture of one: nothing runs, and a lifted pet goes back
            MotionEvent.ACTION_POINTER_DOWN -> cancelTouch()
            MotionEvent.ACTION_MOVE -> {
                val i = e.findPointerIndex(downId)
                if (i < 0) return true
                val x = e.getRawX(i)
                val y = e.getRawY(i)
                if (gate.lifted) dragTo(x, y) else gate.move(x, y)
            }
            MotionEvent.ACTION_UP -> {
                view.removeCallbacks(held)
                val i = e.findPointerIndex(downId)
                if (i < 0) return true
                val x = e.getRawX(i)
                val y = e.getRawY(i)
                val actions = actions()
                val act = gate.up(now, x, y, double = actions[Gesture.DOUBLE] != null)
                // a second touch that was no tap leaves the first to run as its wait ends
                if (act == PetTouchGate.Act.DOUBLE) view.removeCallbacks(single)
                if (act == PetTouchGate.Act.DROP) dropped(x, y) else gesture(act)
            }
            MotionEvent.ACTION_CANCEL -> cancelTouch()
        }
        return true
    }

    // standing above it is the user's to drag, gestures set or not; at a corner or the bar's end it covers keys or the bar,
    // so it takes nothing till a gesture is set, nor while the keys take handwriting: strokes start anywhere on them, and the
    // bar's end keeps the one rule users are told for both places
    private fun takes(): Boolean = when {
        faded -> false
        placed is Above -> true
        above && placed == null -> false
        keyboard?.writes() == true -> false
        else -> !actions().isEmpty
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
        when (act) {
            PetTouchGate.Act.TAP -> perform(Gesture.TAP)
            PetTouchGate.Act.DOUBLE -> perform(Gesture.DOUBLE)
            PetTouchGate.Act.SWIPE -> perform(Gesture.SWIPE)
            PetTouchGate.Act.WAIT -> view.postDelayed(single, ViewConfiguration.getDoubleTapTimeout().toLong())
            PetTouchGate.Act.NONE, PetTouchGate.Act.DROP -> Unit
        }
    }

    // a key or a finger the pet did not take means no second tap is coming: the waiting one runs before what they do
    private fun tapNow() {
        view.removeCallbacks(single)
        gesture(gate.timeout(SystemClock.uptimeMillis() + ViewConfiguration.getDoubleTapTimeout()))
    }

    // a finger's and a screen reader's alike
    private fun perform(g: Gesture) {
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
        view.removeCallbacks(single)
        InputFeedbacks.hapticFeedback(view, longPress = true)
        snapped = false
        view.lift(true)
    }

    private fun draggedTo(rawX: Float, rawY: Float): Pair<Int, Int> =
        PetPlacement.dragged(keysBox, roomTop, view.sizePx, downLeft + (rawX - downX).roundToInt(), downTop + (rawY - downY).roundToInt(), sinkMax)

    private fun dragTo(rawX: Float, rawY: Float) {
        val size = view.sizePx
        val (left, top) = draggedTo(rawX, rawY)
        view.place(left - originX, top - originY)
        val snap = dp(SNAP_DP)
        val edge = left - keysBox.left <= snap || keysBox.right - size - left <= snap || (keysBox.top - (top + size)) in 0..snap
        if (edge && !snapped) InputFeedbacks.hapticFeedback(view)
        snapped = edge
    }

    private fun dropped(rawX: Float, rawY: Float) {
        val (left, top) = draggedTo(rawX, rawY)
        val spot = PetPlacement.spot(keysBox, roomTop, view.sizePx, left, top, sinkMax, dp(SNAP_DP))
        view.lift(false)
        saveSpot(spot)
    }

    private fun saveSpot(spot: PetPlacement.Spot?) {
        val spots = PetSpotStore.parse(prefs.petSpots.getValue()).with(where, spot).serialize()
        prefs.petSpots.setValue(spots)
        spotsRead = spots
        this.spot = spot
        placed = null
        placeNow()
    }

    /** [replace]: put back where it stands, which a view being taken away has no need of. */
    private fun cancelTouch(replace: Boolean = true) {
        view.removeCallbacks(held)
        view.removeCallbacks(single)
        val wasLifted = gate.lifted
        gate.cancel()
        if (wasLifted) {
            view.lift(false)
            placed = null
            if (replace) placeNow()
        }
    }

    private fun actions() = PetActionStore.parse(prefs.petActions.getValue())

    // what a screen reader offers where it takes touches: the gestures set, and standing above moving the pet a tenth of the
    // way at a time; faded, nothing
    private fun accessibility() {
        val standing = placed as? Above
        // a screen reader's double tap on it, wherever its centre is drawn: what a tap does, not a touch on the app or key under it
        PetAccessibility.set(view, shown = takes(), moves = standing != null, actions = actions(), run = ::runCommand, move = ::moved) { perform(Gesture.TAP) }
        if (standing != null) PetAccessibility.say(view, spot ?: PetPlacement.spotOf(keysBox, roomTop, view.sizePx, standing, sinkMax), edge = false)
    }

    private fun moved(move: PetAccessibility.Move): Boolean {
        val now = placed as? Above ?: return false
        if (move == PetAccessibility.Move.BACK) {
            saveSpot(null)
            return true
        }
        val size = view.sizePx
        val from = spot ?: PetPlacement.spotOf(keysBox, roomTop, size, now, sinkMax)
        val to = PetPlacement.nudged(keysBox, size, from, move.dx, move.dy)
        // told it is at the edge, not that the action failed
        if (to == null) PetAccessibility.say(view, from, edge = true) else saveSpot(to)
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
        // indices into what it is placed from
        private const val KEYS_LEFT = 0
        private const val KEYS_RIGHT = 1
        private const val KEYS_TOP = 2
        private const val KEYS_BOTTOM = 3
        private const val ROOM_TOP = 4
        private const val ORIGIN_X = 5
        private const val ORIGIN_Y = 6
        private const val LTR = 7
        private const val BAR_LEFT = 8
        private const val BAR_RIGHT = 9
        private const val BAR_TOP = 10
        private const val BAR_HEIGHT = 11
        private const val SLOT = 12
        private const val SEEN = 13

        // the bar's end slot is the pet and this, half each side
        private const val GAP_DP = 4.0
        private const val SNAP_DP = 12.0
        private const val CELL_DP = 4.0

        /** Whether [theme] has a pet, wherever it is: each takes the gestures. */
        fun has(theme: Theme?): Boolean = (theme as? Theme.Pack)?.drawn?.pet != null

        private fun stands(pet: Pet) = pet.place == Pet.Place.ABOVE && ThemeManager.prefs.petAbove.getValue()

        /**
         * The theme's pet, or null where it has none: then nothing is made, nothing told. One standing above, where the
         * user would not have it there ([ThemeManager.prefs]), is at the bar's end; [where] says which of the user's spots is this one's.
         */
        fun of(context: Context, theme: Theme, keys: View, bar: View, where: PetSpotStore.Where = PetSpotStore.Where(landscape = false, floating = false)): PetHost? {
            val drawn = (theme as? Theme.Pack)?.drawn?.pet ?: return null
            val above = stands(drawn)
            val placed = if (drawn.place == Pet.Place.ABOVE && !above) drawn.copy(place = Pet.Place.BAR_END) else drawn
            // dragged only above: elsewhere it would be decoded never to play
            val pet = if (above) placed else placed.copy(states = placed.states - PetState.Name.DRAG)
            val sizeDp = if (pet.place == Pet.Place.BAR_END) minOf(pet.sizeDp, KawaiiBarComponent.heightDp(context) - GAP_DP) else pet.sizeDp
            val density = context.resources.displayMetrics.density
            val budget = if (LowMemory.on(context)) PetFrames.LOW_MEMORY_BUDGET_BYTES else PetFrames.BUDGET_BYTES
            val view = PetView(context, pet, (sizeDp * density).roundToInt(), budget, (CELL_DP * density).roundToInt().coerceAtLeast(1))
            return PetHost(view, pet, keys, bar, above, where).also {
                if (pet.place == Pet.Place.BAR_END) {
                    val ltr = context.resources.configuration.layoutDirection == View.LAYOUT_DIRECTION_LTR
                    it.room(!ltr, view.sizePx + it.gap)
                }
            }
        }
    }
}
