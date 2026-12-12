/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.graphics.Rect
import android.view.View
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustPetRoom
import org.fcitx.fcitx5.android.engine.rs.RustPetSpots
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Above
import org.fcitx.fcitx5.android.input.pet.PetPlacement.BarEnd
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Dock
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetLimits
import kotlin.math.roundToInt

/**
 * Where the pet's box goes: on a corner of [keys] or at the end of [bar], which leaves it the room ([placeOver]), or, one
 * standing [above], on the keyboard's top edge over the app where the theme or the user's drag puts it ([placeAbove]).
 */
internal class PetPlacer(
    private val view: PetView,
    private val pet: Pet,
    private val keys: View,
    private val bar: View,
    private val above: Boolean,
    /** Landscape and floating, for the spot the user dragged it to there. */
    private val where: PetSpotStore.Where,
    private val kawaiiBar: () -> KawaiiBarComponent,
    /** Lifted to be dragged: not placed anew under the finger. */
    private val lifted: () -> Boolean,
    /** Placed above anew, standing somewhere else or sent to the bar's end. */
    private val changed: (PetPlacement.Place) -> Unit,
) {
    private val density = view.resources.displayMetrics.density
    private val prefs = AppPrefs.getInstance().internal
    private val theme = PetPlacement.Theme(pet.align.start, dp(pet.offsetXDp), dp(pet.offsetYDp))
    private val sinkMax = dp(PetLimits.MAX_SINK_DP)
    val gap = dp(GAP_DP)
    private val barSize = dp(KawaiiBarComponent.heightDp(view.context) - GAP_DP)
    private val snap = dp(SNAP_DP)

    // as last placed above: over the keys' box and under the room's top in the window, the input view's own place there, the bar
    private var placed: PetPlacement.Place? = null
    private var over = RustPetRoom(Box(0, 0, 0, 0), 0, view.sizePx, sinkMax)
    private var originX = 0
    private var originY = 0
    private var ltr = true
    private var dock = Dock(0, 0, 0, 0)
    private var barTop = 0
    private var barHeight = 0
    // what it was placed from, read each frame: placed anew only when one of them changed
    private val seen = IntArray(SEEN)
    private val reading = IntArray(SEEN)
    private val at = IntArray(2)
    private var spotsRead: String? = null
    private var spot: PetPlacement.Spot? = null

    /** The box in the window standing above; empty elsewhere. */
    val boxInWindow = Rect()

    /** [boxInWindow] standing above, else null. */
    var box: Box? = null
        private set

    val standing: Above? get() = placed as? Above

    val whereNow: PetTouchOwner.Where
        get() = when {
            placed is Above -> PetTouchOwner.Where.ABOVE
            above && placed == null -> PetTouchOwner.Where.UNPLACED
            else -> PetTouchOwner.Where.OVER_KEYS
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
        val k = kawaiiBar()
        val b = k.view
        b.getLocationInWindow(at)
        r[BAR_LEFT] = at[0] + b.paddingLeft
        r[BAR_RIGHT] = at[0] + b.width - b.paddingRight
        r[BAR_TOP] = at[1]
        r[BAR_HEIGHT] = b.height
        r[SLOT] = k.endSlotPx
        val spots = prefs.petSpots.getValue()
        if (spots != spotsRead) {
            spotsRead = spots
            spot = RustPetSpots(spots)[where]
        } else if (placed != null && r.contentEquals(seen)) {
            return
        }
        r.copyInto(seen)
        over = RustPetRoom(Box(r[KEYS_LEFT], r[KEYS_TOP], r[KEYS_RIGHT], r[KEYS_BOTTOM]), r[ROOM_TOP], view.sizePx, sinkMax)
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
        if (lifted()) return
        val size = view.sizePx
        val was = placed
        val to = over.place(theme, spot, ltr, dock, barSize)
        val now = to.place
        placed = now
        when (now) {
            is Above -> {
                view.scaled(1f)
                kawaiiBar().petRoom(now.roomLeft?.let { it == ltr }, to.barRoom)
                view.place(now.left - originX, now.top - originY)
                boxInWindow.set(now.left, now.top, now.left + size, now.top + size)
            }
            is BarEnd -> {
                kawaiiBar().petRoom(now.left == ltr, to.barRoom)
                view.scaled(barSize.toFloat() / size)
                view.place(to.barLeft - originX, barTop + barHeight / 2 - barSize / 2 - originY)
                boxInWindow.setEmpty()
            }
        }
        box = if (now is Above) Box(boxInWindow.left, boxInWindow.top, boxInWindow.right, boxInWindow.bottom) else null
        if (now != was) changed(now)
    }

    /** Placed again from what [placeAbove] last read, [now] or at its next read. */
    fun unplace(now: Boolean) {
        placed = null
        if (now) placeNow()
    }

    /** Where a box lifted from [left], [top] in the window may go as it follows the finger: the placer's own, which the next drag moves (read at once). */
    fun dragged(left: Int, top: Int): RustPetRoom = over.apply { drag(left, top) }

    /** Drawn at [left], [top] in the window, as [dragged] gave them: true where that is at a snap line. */
    fun drawAt(left: Int, top: Int): Boolean {
        val size = view.sizePx
        view.place(left - originX, top - originY)
        val keysBox = over.keys
        return left - keysBox.left <= snap || keysBox.right - size - left <= snap || (keysBox.top - (top + size)) in 0..snap
    }

    /** Let go at [left], [top] in the window, as [dragged] gave them: stays there, snapped to the keyboard's top and sides. */
    fun drop(left: Int, top: Int) = save(over.spot(left, top, snap))

    /** Where it stands as the user's spot, the theme's place made one where they never moved it; null not standing above. */
    fun spotNow(): PetPlacement.Spot? = standing?.let { spot ?: over.spot(it.left, it.top, snap = 0) }

    /** [from] moved a tenth of the way by [dx], [dy]; null where it is at that edge already. */
    fun nudged(from: PetPlacement.Spot, dx: Int, dy: Int): PetPlacement.Spot? = over.nudged(from, dx, dy)

    /** The user's spot for this place, null: where the theme puts it. Placed there at once. */
    fun save(spot: PetPlacement.Spot?) {
        val spots = RustPetSpots(prefs.petSpots.getValue()).with(where, spot)
        prefs.petSpots.setValue(spots)
        spotsRead = spots
        this.spot = spot
        placed = null
        placeNow()
    }

    /** On a corner of the keys or at the bar's end, which leaves it the room; again as either is laid out. */
    fun placeOver() {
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
    fun room(left: Boolean?, slot: Int) {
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

        /** The bar's end slot is the pet and this, half each side. */
        const val GAP_DP = 4.0
        private const val SNAP_DP = 12.0
    }
}
