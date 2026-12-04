/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

/**
 * Which touches on the input view are the pet's: a finger on its drawn cells where it takes touches, the rest left to
 * what is under it. It counts the fingers down and keeps the one it took, so a key typed or another finger going down or
 * up keeps it quiet a while ([PetTouchGate.QUIET_MS]) and a tap waiting for a second runs at once.
 */
class PetTouchOwner(val gate: PetTouchGate) {

    /** A touch's change, as the input view gets it. */
    enum class Edge { DOWN, POINTER_DOWN, MOVE, UP, POINTER_UP, CANCEL }

    /** Where the pet is, for what it takes. */
    enum class Where {
        /** Standing on the keyboard's top over the app. */
        ABOVE,

        /** One to stand above, not placed yet. */
        UNPLACED,

        /** At a corner of the keys or the bar's end. */
        OVER_KEYS,
    }

    /** What a finger going down on the pet's view is. */
    enum class Down {
        /** Not the pet's: to what is under it. */
        PASS,

        /** The pet's, running nothing: standing above, typing that brushed it is not the app's either. */
        KEEP,

        /** The pet's, a gesture: held still [PetTouchGate.held] says what it does. */
        COUNT,
    }

    /** Fingers down on the input view now, the pet's own among them. */
    var fingers = 0
        private set

    /** The finger on it, or [NONE]: another landing on it, or one going down or up anywhere else, is not the pet's. */
    var finger = NONE
        private set

    // a key typed, or a finger the pet did not take going down or up
    private var lastOtherMs = Long.MIN_VALUE / 2
    private var running = false

    /** The input view got [edge] with [pointers] down, before the board or the pet has it. */
    fun arriving(edge: Edge, pointers: Int) {
        // a touch it took that never ended (the window hidden under it) is not this one
        if (edge == Edge.DOWN) finger = NONE
        fingers = when (edge) {
            Edge.UP, Edge.CANCEL -> 0
            Edge.POINTER_UP -> pointers - 1
            else -> pointers
        }
    }

    /**
     * After the input view handed [edge] of finger [id] on, at [nowMs]: true where a tap waiting for a second runs now, a
     * finger it did not take having gone down.
     */
    fun handedOn(edge: Edge, id: Int, nowMs: Long): Boolean {
        when (edge) {
            Edge.DOWN, Edge.POINTER_DOWN, Edge.UP, Edge.POINTER_UP -> {
                val down = edge == Edge.DOWN || edge == Edge.POINTER_DOWN
                if (id != finger) {
                    lastOtherMs = nowMs
                    return down
                }
                if (!down) finger = NONE
            }
            Edge.CANCEL -> finger = NONE
            Edge.MOVE -> Unit
        }
        return false
    }

    /** A key typed at [nowMs]: true where a tap waiting for a second runs now. Its own command is no key typed. */
    fun key(nowMs: Long): Boolean {
        if (running) return false
        lastOtherMs = nowMs
        return true
    }

    /** [block] runs the pet's own command: the keys it types are not typing that brushed it. */
    fun <T> running(block: () -> T): T {
        running = true
        try {
            return block()
        } finally {
            running = false
        }
    }

    /**
     * Finger [id] down on its view at [x], [y] (the gate's, the screen's), [drawn] on its cells, where it [takes] touches
     * and is [where].
     */
    fun down(nowMs: Long, x: Float, y: Float, id: Int, drawn: Boolean, takes: Boolean, where: Where): Down {
        if (!drawn || !takes) return Down.PASS
        val counts = gate.down(nowMs, x, y, lastOtherMs, fingers > 1)
        // over the keys or the bar, typing that brushed it is theirs; above, the app is another window, not there to take it
        if (!counts && where != Where.ABOVE) return Down.PASS
        finger = id
        return if (counts) Down.COUNT else Down.KEEP
    }

    companion object {
        /** No finger: Android's invalid pointer id. */
        const val NONE = -1

        /**
         * Whether it takes touches: standing above it is the user's to drag, gestures set or not; at a corner or the bar's
         * end it covers keys or the bar, so it takes nothing till a gesture is set, nor while the keys take handwriting
         * ([writes]): strokes start anywhere on them, and the bar's end keeps the one rule users are told for both places.
         * Faded over the text's cursor, nothing.
         */
        fun takes(where: Where, faded: Boolean, writes: Boolean, gesturesSet: Boolean): Boolean = when {
            faded -> false
            where == Where.ABOVE -> true
            where == Where.UNPLACED -> false
            writes -> false
            else -> gesturesSet
        }

        /** Whether [x], [y] in its box is on [cells] of [cellPx] it draws on, not the box's empty corners. */
        fun drawn(cells: List<PetHitShape.Cells>, cellPx: Int, x: Float, y: Float): Boolean {
            if (cellPx == 0) return false
            val c = (x / cellPx).toInt()
            val r = (y / cellPx).toInt()
            return cells.any { c >= it.left && c < it.right && r >= it.top && r < it.bottom }
        }
    }
}
