/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner

/** 悬浮语音键盘's rules (the board crate's `voice_board`): the finger and the keys beside a talk, 撤销 of what was said. Main thread only. */
class RustVoiceBoard {
    enum class State { IDLE, PRESSED, HELD, CANCEL, TAPPED, ENDING }

    sealed interface Act {
        enum class Talk : Act { START, GOES_ON, ZONE_IN, ZONE_OUT, FINISH, TYPE_SHOWN, STOP_NOW, CUT, DROP }

        /** As numbered in [key]. */
        data class Key(val key: Int) : Act
    }

    /** [put] in place of the [delete] units before the cursor. */
    data class Undone(val delete: Int, val put: String)

    private val handle = if (TouchLibrary.loaded) make() else NOT_LOADED

    init {
        val held = handle
        if (held != NOT_LOADED) Cleaner.getCleaner().register(this) { release(held) }
    }

    val state: State get() = if (handle == NOT_LOADED) State.IDLE else State.entries[state(handle)]

    fun down(now: Long) = told(DOWN, now)

    /** The clock past [TAP_MS]: held, not tapped. */
    fun tick(now: Long) = told(TICK, now)

    /** [dy] dp from where it was pressed. */
    fun moved(dy: Float, now: Long) = told(MOVED, now, dy = dy)

    fun up(now: Long) = told(UP, now)

    /** The touch taken away by the system. */
    fun letGo() = told(LET_GO)

    /** A screen reader's double tap. */
    fun tapped(now: Long) = told(TAPPED, now)

    fun quiet() = told(QUIET)

    fun interrupted() = told(INTERRUPTED)

    /** Another key of the board, 0 to 99. */
    fun key(key: Int) = told(KEY, key = key)

    /** The talk is over and in the field: the keys that waited for it. */
    fun ended() = told(ENDED)

    /** The field left: [Act.Talk.DROP] where a lift would have cancelled. */
    fun left() = told(LEFT)

    private fun told(event: Int, now: Long = 0, dy: Float = 0f, key: Int = 0): List<Act> {
        if (handle == NOT_LOADED) return emptyList()
        return told(handle, event, now, dy, key).orEmpty().map { c ->
            if (c.code >= KEYS_FROM) Act.Key(c.code - KEYS_FROM) else Act.Talk.entries[c.code - 1]
        }
    }

    /** A talk begins over what is [selected]. */
    fun began(selected: String) {
        if (handle != NOT_LOADED) began(handle, selected)
    }

    /** A stretch of the talk went in. */
    fun wrote(text: String) {
        if (handle != NOT_LOADED) wrote(handle, text)
    }

    /** Anything else done to the field, or another one. */
    fun forget() {
        if (handle != NOT_LOADED) forget(handle)
    }

    /** The characters said to have been typed; null with nothing to take back. */
    val count: Int? get() = counted?.toInt()

    /** The UTF-16 units [undo] and [mark] need before the cursor. */
    val units: Int get() = counted?.let { (it ushr HALF).toInt() } ?: 0

    private val counted: Long? get() = if (handle == NOT_LOADED) null else count(handle).takeIf { it >= 0 }

    /** Null where the text [before] the cursor is no longer what was said. */
    fun undo(before: String): Undone? {
        val told = (if (handle == NOT_LOADED) null else undo(handle, before)) ?: return null
        return Undone(told.substringBefore('\n').toInt(), told.substringAfter('\n'))
    }

    /** Whether [slot] goes in place of the mark the talk ended with. */
    fun mark(slot: String, before: String): Boolean = handle != NOT_LOADED && mark(handle, slot, before)

    private external fun told(handle: Long, event: Int, now: Long, dy: Float, key: Int): String?
    private external fun state(handle: Long): Int
    private external fun began(handle: Long, selected: String)
    private external fun wrote(handle: Long, text: String)
    private external fun forget(handle: Long)
    private external fun count(handle: Long): Long
    private external fun undo(handle: Long, before: String): String?
    private external fun mark(handle: Long, slot: String, before: String): Boolean

    /** A slot: a text typed as it is, one of variables, or a command by its key, maybe one this version does not know. */
    data class Slot(val kind: Kind, val text: String) {
        enum class Kind(val mark: Char) { TEXT('t'), VARIABLES('v'), COMMAND('c') }
    }

    companion object {
        /** The rest is `voice_board`'s, held to it by RustVoiceBoardTest. */
        const val TAP_MS = 300L
        const val HEIGHT_DP = 104

        private const val NOT_LOADED = 0L
        private const val KEYS_FROM = 100
        private const val HALF = 32

        private const val DOWN = 0
        private const val TICK = 1
        private const val MOVED = 2
        private const val UP = 3
        private const val LET_GO = 4
        private const val TAPPED = 5
        private const val QUIET = 6
        private const val INTERRUPTED = 7
        private const val KEY = 8
        private const val ENDED = 9
        private const val LEFT = 10

        @Suppress("LongParameterList")
        fun shown(on: Boolean, aside: Boolean, voicePack: Boolean, textPack: Boolean, onScreen: Boolean, password: Boolean, number: Boolean): Boolean =
            TouchLibrary.loaded && shown(listOf(on, aside, voicePack, textPack, onScreen, password, number).foldIndexed(0) { i, bits, b -> if (b) bits or (1 shl i) else bits })

        /** The four, the defaults without the library. */
        fun slots(raw: String): List<Slot> =
            (if (TouchLibrary.loaded) slots0(raw) else "t，\u0000t。\u0000t？\u0000cclipboard").split('\u0000')
                .map { s -> Slot(Slot.Kind.entries.first { it.mark == s[0] }, s.drop(1)) }

        /** [raw] with slot [at] set; empty where the four are the defaults. */
        fun withSlot(raw: String, at: Int, slot: Slot): String = if (TouchLibrary.loaded) withSlot(raw, at, slot.kind.mark + slot.text) else raw

        /** Whether a slot is offered the command [key]. */
        fun offered(key: String): Boolean = TouchLibrary.loaded && command(key) and 1 != 0

        /** The command [key] opens in the keys' place: the ordinary keyboard comes for it. */
        fun standsAside(key: String): Boolean = TouchLibrary.loaded && command(key) and 2 != 0

        fun widthDp(screenWidthDp: Int): Int = if (TouchLibrary.loaded) width(screenWidthDp) else screenWidthDp

        /** Never dragged yet: x and y, shares of its room. [caret] the cursor's top and bottom in the room, null not told. */
        fun firstSpot(width: Float, height: Float, roomWidth: Float, roomHeight: Float, density: Float, caret: Pair<Float, Float>?): Pair<Float, Float> =
            if (!TouchLibrary.loaded) 0.5f to 1f
            else pair(firstSpot(width, height, roomWidth, roomHeight, density, caret?.first ?: Float.NaN, caret?.second ?: Float.NaN))

        /** A screen reader's move, -1, 0 or 1 each way. */
        fun stepped(x: Float, y: Float, dx: Int, dy: Int): Pair<Float, Float> = if (TouchLibrary.loaded) pair(stepped0(x, y, dx, dy)) else x to y

        private fun pair(both: Long) = Float.fromBits((both ushr HALF).toInt()) to Float.fromBits(both.toInt())

        @JvmStatic private external fun make(): Long
        @JvmStatic private external fun release(handle: Long)
        @JvmStatic private external fun shown(bits: Int): Boolean
        @JvmStatic private external fun slots0(raw: String): String
        @JvmStatic private external fun withSlot(raw: String, at: Int, slot: String): String
        @JvmStatic private external fun command(key: String): Int
        @JvmStatic private external fun width(screenWidthDp: Int): Int
        @JvmStatic @Suppress("LongParameterList")
        private external fun firstSpot(w: Float, h: Float, roomW: Float, roomH: Float, density: Float, from: Float, to: Float): Long
        @JvmStatic private external fun stepped0(x: Float, y: Float, dx: Int, dy: Int): Long
    }
}
