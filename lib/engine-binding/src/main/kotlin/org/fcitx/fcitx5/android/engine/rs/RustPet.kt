/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.pet.PetHitShape
import org.fcitx.fcitx5.android.input.pet.PetPlacement
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Dock
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Spot
import org.fcitx.fcitx5.android.input.pet.PetSpotStore
import org.fcitx.fcitx5.android.input.pet.PetTouchGate
import org.fcitx.fcitx5.android.input.pet.PetTouchGate.Act
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner.Edge
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand

// The theme's pet by the board crate's `pet_place`, `pet_touch` and `pet_stores` through floating_door.rs, as ime-core's of
// each name.

/** Where the pet stands above the keyboard, as [PetPlacement]: over [keys], under [roomTop], a box of [size], sinking at most [sinkMax]; main thread only. */
class RustPetRoom(val keys: Box, private val roomTop: Int, val size: Int, private val sinkMax: Int) {
    private val figures = DoubleArray(FIGURES)

    // what [room] fills: the first ones of every op
    private fun room(): DoubleArray = figures.also {
        it[0] = keys.left.toDouble()
        it[1] = keys.top.toDouble()
        it[2] = keys.right.toDouble()
        it[3] = keys.bottom.toDouble()
        it[4] = roomTop.toDouble()
        it[5] = size.toDouble()
    }

    /** [PetPlacement.place] and what it asks of the bar: [barRoom], the room it leaves the pet; [barLeft], a [BarEnd][PetPlacement.BarEnd]'s left. */
    class Placed(val place: PetPlacement.Place, val barRoom: Int, val barLeft: Int)

    /** [barSize]: the pet's at the bar's end. Where the library did not load it stands at the bar's end, taking no room. */
    fun place(theme: PetPlacement.Theme, spot: Spot?, ltr: Boolean, dock: Dock, barSize: Int): Placed {
        if (!TouchLibrary.loaded) return Placed(PetPlacement.BarEnd(theme.start == ltr), 0, dock.left)
        val f = room()
        f[6] = figure(theme.start)
        f[7] = theme.offsetX.toDouble()
        f[8] = theme.sink.toDouble()
        f[9] = figure(spot != null)
        f[10] = spot?.x ?: 0.0
        f[11] = spot?.y ?: 0.0
        f[12] = sinkMax.toDouble()
        f[13] = figure(ltr)
        f[14] = dock.left.toDouble()
        f[15] = dock.right.toDouble()
        f[16] = dock.slot.toDouble()
        f[17] = dock.gap.toDouble()
        f[18] = barSize.toDouble()
        KeyPolicyDoor.figure(20, f)
        val (kind, left, top) = f
        val side = f[4]
        val room = f[5].toInt()
        if (kind != 0.0) return Placed(PetPlacement.BarEnd(side != 0.0), room, left.toInt())
        return Placed(PetPlacement.Above(left.toInt(), top.toInt(), f[3].toInt(), if (side < 0) null else side != 0.0), room, 0)
    }

    /** [PetPlacement.spot]; [snap] 0: [PetPlacement.spotOf]. */
    fun spot(left: Int, top: Int, snap: Int): Spot {
        if (!TouchLibrary.loaded) return Spot(0.0, 0.0)
        val f = room()
        f[6] = left.toDouble()
        f[7] = top.toDouble()
        f[8] = sinkMax.toDouble()
        f[9] = snap.toDouble()
        KeyPolicyDoor.figure(21, f)
        return Spot(f[0], f[1])
    }

    /** [PetPlacement.dragged], at every move of the finger: [x] and [y] are then where. */
    fun drag(left: Int, top: Int) {
        val f = room()
        f[6] = left.toDouble()
        f[7] = top.toDouble()
        f[8] = sinkMax.toDouble()
        x = left
        y = top
        if (!TouchLibrary.loaded) return
        KeyPolicyDoor.figure(22, f)
        x = f[0].toInt()
        y = f[1].toInt()
    }

    var x = 0
        private set
    var y = 0
        private set

    /** [PetPlacement.nudged]. */
    fun nudged(spot: Spot, dx: Int, dy: Int): Spot? {
        if (!TouchLibrary.loaded) return null
        val f = room()
        f[6] = spot.x
        f[7] = spot.y
        f[8] = dx.toDouble()
        f[9] = dy.toDouble()
        KeyPolicyDoor.figure(23, f)
        return if (f[0] != 0.0) Spot(f[1], f[2]) else null
    }

    companion object {
        private const val FIGURES = 19

        /** [PetPlacement.covers]. */
        fun covers(box: Box, x: Float, top: Float, bottom: Float): Boolean = KeyPolicyDoor.figures(
            24, box.left.toDouble(), box.top.toDouble(), box.right.toDouble(), box.bottom.toDouble(), x.toDouble(), top.toDouble(), bottom.toDouble(),
        )?.get(0) == 1.0
    }
}

/**
 * [PetTouchOwner] and its [PetTouchGate]; main thread only, taking nothing where the library did not load. A touch of the
 * input view crosses at most once: what [arriving] says goes with the next call, and a move changes nothing.
 */
class RustPetTouch(slop: Float, longPressMs: Long, doubleMs: Long) {
    private val kept = KeyPolicyDoor.Kept(50) { number(slop).number(longPressMs).number(doubleMs) }

    private var fingers = 0
    private var arriving = 0L

    // what the last call left: lifted, a tap waits, its finger
    private var left = 0L

    private fun told(op: Int, a: Long = 0, now: Long = 0, at: Long = 0): Int {
        left = kept.told(op, a or (arriving shl ARRIVING), now, 0, at)
        arriving = 0
        return (left and ANSWER).toInt()
    }

    /** [PetTouchGate.lifted]. */
    val lifted: Boolean get() = left and LIFTED != 0L

    /** [PetTouchOwner.finger]. */
    val finger: Int get() = (left shr FINGER).toInt() - 1

    /** [PetTouchOwner.arriving]. */
    fun arriving(edge: Edge, pointers: Int) {
        if (edge == Edge.MOVE && pointers == fingers) return
        fingers = pointers
        arriving = (edge.ordinal + 1L) or (pointers.toLong() shl EDGE)
    }

    /** [PetTouchOwner.handedOn]. */
    fun handedOn(edge: Edge, id: Int, nowMs: Long): Boolean =
        edge != Edge.MOVE && told(0, edge.ordinal.toLong() or (id + 1L shl EDGE), nowMs) == 1

    /** [PetTouchOwner.key], at every key typed. */
    fun key(nowMs: Long): Boolean = told(1, now = nowMs) == 1

    /** [PetTouchOwner.running]. */
    fun <T> running(block: () -> T): T {
        told(RUNNING, 1)
        try {
            return block()
        } finally {
            told(RUNNING, 0)
        }
    }

    /** [PetTouchOwner.down]; [onIt]: on the cells it draws, where it takes touches. */
    @Suppress("LongParameterList")
    fun down(nowMs: Long, x: Float, y: Float, id: Int, onIt: Boolean, where: PetTouchOwner.Where): PetTouchOwner.Down =
        PetTouchOwner.Down.entries[told(2, id + 1L or (if (onIt) ON_IT else 0) or (where.ordinal.toLong() shl WHERE), nowMs, floats(x, y))]

    /** [PetTouchGate.move]. */
    fun move(x: Float, y: Float) {
        told(3, at = floats(x, y))
    }

    /** [PetTouchGate.held]. */
    fun held(nowMs: Long, lifts: Boolean): Boolean = told(4, if (lifts) 1 else 0, nowMs) == 1

    /** [PetTouchGate.up]. */
    fun up(nowMs: Long, x: Float, y: Float, double: Boolean): Act = Act.entries[told(5, if (double) 1 else 0, nowMs, floats(x, y))]

    /** [PetTouchGate.timeout]; asked at every key typed, which crosses only where a tap waits. */
    fun timeout(nowMs: Long): Act = if (left and WAITS == 0L) Act.NONE else Act.entries[told(6, now = nowMs)]

    /** [PetTouchGate.cancel]. */
    fun cancel() {
        told(7)
    }

    companion object {
        private const val RUNNING = 8
        private const val EDGE = 4
        private const val ANSWER = 15L
        private const val LIFTED = 16L
        private const val WAITS = 32L
        private const val FINGER = 8
        private const val ARRIVING = 16
        private const val ON_IT = 256L
        private const val WHERE = 9

        /** [PetTouchOwner.takes]. */
        fun takes(where: PetTouchOwner.Where, faded: Boolean, writes: Boolean, gesturesSet: Boolean): Boolean =
            KeyPolicyDoor.figures(25, where.ordinal.toDouble(), figure(faded), figure(writes), figure(gesturesSet))?.get(0) == 1.0
    }
}

/** The [cells] of a grid the pet draws on, as [PetHitShape.of] merges them; on any thread. */
class RustPetHit private constructor(val cells: List<PetHitShape.Cells>) {
    private val flat = IntArray(cells.size * SIDES).also { f ->
        cells.forEachIndexed { i, c -> intArrayOf(c.left, c.top, c.right, c.bottom).copyInto(f, i * SIDES) }
    }

    /** [PetTouchOwner.drawn]. */
    fun drawn(cellPx: Int, x: Float, y: Float): Boolean = cells.isNotEmpty() && drawn(flat, cellPx, x, y)

    companion object {
        private const val SIDES = 4

        val None = RustPetHit(emptyList())

        /** [PetHitShape.of]; [drawn] a row after another. None where the library did not load. */
        fun of(columns: Int, rows: Int, drawn: BooleanArray): RustPetHit = RustPetHit(
            KeyPolicyDoor.ask(106) { number(columns).number(rows).text(String(CharArray(drawn.size) { if (drawn[it]) '1' else '0' })) }
                ?.all { PetHitShape.Cells(number(), number(), number(), number()) }.orEmpty(),
        )

        @JvmStatic private external fun drawn(cells: IntArray, cellPx: Int, x: Float, y: Float): Boolean
    }
}

/** [PetActionStore]; on any thread. Where the library did not load none are read and, as a later version's, none written over. */
class RustPetActions private constructor(private val text: String, val newer: Boolean, private val commands: List<KeyCommand?>) {
    /** [PetActionStore.get]. */
    operator fun get(g: Gesture): KeyCommand? = commands[g.ordinal]

    /** [PetActionStore.isEmpty]. */
    val isEmpty: Boolean get() = commands.all { it == null }

    /** [PetActionStore.with]. */
    fun with(g: Gesture, command: KeyCommand?): RustPetActions = of(KeyPolicyDoor.ask(101) { text(text).number(g.ordinal).text(command?.key) }) ?: this

    /** [PetActionStore.serialize]. */
    fun serialize(): String = text

    override fun equals(other: Any?): Boolean = other is RustPetActions && other.text == text

    override fun hashCode(): Int = text.hashCode()

    companion object {
        val Empty: RustPetActions get() = parse(null)

        /** [PetActionStore.OFFERED]. */
        val OFFERED: List<KeyCommand> by lazy { KeyPolicyDoor.ask(102) {}?.all { text()!! }.orEmpty().mapNotNull(KeyCommand::ofKey) }

        private fun of(read: Packed.Reader?) = read?.run {
            val newer = flag()
            RustPetActions(text()!!, newer, all { text()?.let(KeyCommand::ofKey) })
        }

        // asked at each touch on the pet, the setting mostly the same
        @Volatile
        private var last: Pair<String?, RustPetActions>? = null

        /** [PetActionStore.parse]. */
        fun parse(text: String?): RustPetActions {
            last?.takeIf { it.first == text }?.let { return it.second }
            val read = of(KeyPolicyDoor.ask(100) { text(text) }) ?: return RustPetActions(text ?: PetActionStore.HEADER, true, List(Gesture.entries.size) { null })
            return read.also { last = text to it }
        }
    }
}

/** [PetSpotStore] of the setting's [text]; on any thread. Where the library did not load none are read and, as a later version's, none written over. */
class RustPetSpots(private val text: String?) {
    private val anywhere = PetSpotStore.Where(landscape = false, floating = false)

    private fun Packed.at(w: PetSpotStore.Where) = text(text).flag(w.landscape).flag(w.floating)

    private fun read(w: PetSpotStore.Where) = KeyPolicyDoor.ask(103) { at(w) }

    /** [PetSpotStore.newer]. */
    val newer: Boolean get() = read(anywhere)?.flag() != false

    /** [PetSpotStore.isEmpty]. */
    val isEmpty: Boolean get() = read(anywhere)?.run { flag().let { flag() } } != false

    /** [PetSpotStore.get]. */
    operator fun get(w: PetSpotStore.Where): Spot? = read(w)?.run {
        flag()
        flag()
        if (flag()) Spot(text()!!.toDouble(), text()!!.toDouble()) else null
    }

    /** [PetSpotStore.with], as the setting's text. */
    fun with(w: PetSpotStore.Where, spot: Spot?): String = KeyPolicyDoor.ask(104) {
        at(w).flag(spot != null)
        if (spot != null) number(spot.x).number(spot.y)
    }?.text() ?: text.orEmpty()

    /** [PetSpotStore.cleared], as the setting's text. */
    fun cleared(): String = KeyPolicyDoor.ask(105) { text(text) }?.text() ?: text.orEmpty()
}
