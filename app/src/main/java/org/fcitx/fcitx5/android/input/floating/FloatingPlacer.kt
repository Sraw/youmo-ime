/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

import android.graphics.Rect
import android.view.View
import org.fcitx.fcitx5.android.engine.rs.RustFloating
import org.fcitx.fcitx5.android.engine.rs.RustFloatingDrag
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard.Spot
import splitties.dimensions.dp

/** Laid out at the bottom and moved by translation, so a drag lays nothing out again. */
class FloatingPlacer(
    private val parent: View,
    private val view: View,
    private val places: Places,
    /** Dragged on down past the bottom, let go docks it. */
    private val docks: Boolean = true,
) {

    interface Places {
        fun spot(): Spot
        fun keep(spot: Spot)
    }

    // a share of its room each way: no object a move of the finger
    private var spotX = 0f
    private var spotY = 0f
    private var spot: Spot
        get() = Spot(spotX, spotY)
        set(value) {
            spotX = value.x
            spotY = value.y
        }

    init {
        spot = places.spot()
    }

    var bottomInset = 0
        set(value) {
            field = value
            if (view.isLaidOut) place()
        }

    var topInset = 0
        set(value) {
            field = value
            if (view.isLaidOut) place()
        }

    /** Gesture navigation: the docking zone's mark goes over the bar, not above it. */
    var markOverBar = false
        set(value) {
            field = value
            if (view.isLaidOut) place()
        }

    private var moved = false

    val dragging get() = moved

    private val dock = RustFloatingDrag(view.context.dp(DOCK_SLOP_DP).toFloat())

    // the docking zone's mark shows there
    private val markHeight = if (docks) view.context.dp(DOCK_MARK_DP) else 0

    var onZone: (Boolean) -> Unit = {}

    /** Told whether a resize would now grow it down, where that is known. */
    var onPlaced: (growsDown: Boolean?) -> Unit = {}

    private val location = IntArray(2)

    /** Px, from [topInset] down; the docking zone's mark under it. */
    val room get() = RustFloating.room(parent.height.toFloat(), topInset.toFloat(), bottomInset.toFloat(), markHeight.toFloat(), markOverBar)

    fun place() {
        val (left, top) = RustFloating.place(spot, view.width.toFloat(), view.height.toFloat(), parent.width.toFloat(), room)
        placeAt(left, top, null)
    }

    /** Not kept: where it goes till dragged. */
    fun placeAt(spot: Spot) {
        this.spot = spot
        // the first layout's listeners are told before it counts as laid out
        if (view.width > 0) place()
    }

    private fun placeAt(left: Float, top: Float, growsDown: Boolean?) {
        view.translationX = left - view.left
        view.translationY = top + topInset - view.top
        onPlaced(growsDown)
    }

    fun drag(dx: Float, dy: Float, handleBottom: Boolean) {
        val was = dock.inZone
        dock.move(
            view.left + view.translationX + dx, view.top + view.translationY - topInset, dy,
            view.width.toFloat(), view.height.toFloat(), parent.width.toFloat(), room, topInset.toFloat(), view.top.toFloat(), handleBottom,
        )
        spotX = dock.spotX
        spotY = dock.spotY
        moved = true
        // the service's touchable region is asked anew with it
        placeAt(dock.left, dock.top, dock.growsDown)
        if (dock.inZone != was) onZone(dock.inZone)
    }

    /** Laid out first: its size is not known before. [keep]: the finger lifted before it was laid out. */
    fun grabbed(fingerX: Float, fingerY: Float, gripX: Float, gripY: Float, keep: Boolean) {
        spot = RustFloating.underFinger(fingerX, fingerY - topInset, gripX, gripY, view.width.toFloat(), view.height.toFloat(), parent.width.toFloat(), room)
        place()
        // the finger below where it can go (the docked grip is lower): taken up first, the grip then under it.
        // Kept, no finger is down: the next drag starts afresh, else it stuck for the slack
        dock.start(slack = if (keep) 0f else fingerY - (view.top + view.translationY + gripY))
        moved = !keep
        if (keep) places.keep(spot)
    }

    /**
     * True if [lifted] in the docking zone. A cancelled drag or a second finger never docks: the zone is just
     * above the gesture bar, whose swipe the system takes. Docked, the place kept is the last it floated at.
     */
    fun drop(lifted: Boolean): Boolean {
        val inZone = dock.inZone
        val docked = docks && lifted && inZone
        dock.start()
        if (inZone) onZone(false)
        if (moved && !docked) places.keep(spot)
        moved = false
        // the floating code strip, hidden while dragged, shows again on one (InputView)
        view.invalidate()
        return docked
    }

    /** In the room: from [topInset]. */
    fun resized(left: Float, top: Float, w: Float, h: Float) {
        spot = RustFloating.spot(left, top, w, h, parent.width.toFloat(), room)
    }

    fun keep() = places.keep(spot)

    companion object {
        /** At the bottom when a drag began, how far on down it goes into the docking zone. */
        const val DOCK_SLOP_DP = 8

        /** Its height and its line's width. */
        const val DOCK_MARK_DP = 32
        const val DOCK_MARK_STROKE_DP = 1.5f
    }

    /** Its translation too: all of it that takes touches. */
    fun region(out: Rect) {
        view.getLocationInWindow(location)
        out.set(location[0], location[1], location[0] + view.width, location[1] + view.height)
    }

    /** Where it may stand, less the insets. */
    fun screen(out: Rect) {
        parent.getLocationInWindow(location)
        out.set(location[0], location[1] + topInset, location[0] + parent.width, location[1] + parent.height - bottomInset)
    }
}
