/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.keyboard.BackspaceSwipeBehavior.MoveEffect
import org.fcitx.fcitx5.android.input.keyboard.BackspaceSwipeBehavior.ReleaseEffect
import org.fcitx.fcitx5.android.input.keyboard.SwipeSelection
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan

/** A field read as edit_door.rs takes it: the lengths before and selected and [at], two units each, then the texts. */
internal fun packed(field: EditPlan.Field, at: Int): String = buildString(HEAD + field.before.length + field.selected.length + field.after.length) {
    for (n in intArrayOf(field.before.length, field.selected.length, at)) append((n ushr Char.SIZE_BITS).toChar()).append(n.toChar())
    append(field.before).append(field.selected).append(field.after)
}

private const val HEAD = 6

private const val NONE = Long.MIN_VALUE

internal fun packed(range: CursorRange?): Long =
    if (range == null) NONE else (range.start.toLong() shl Int.SIZE_BITS) or (range.end.toLong() and UInt.MAX_VALUE.toLong())

private fun range(packed: Long) = if (packed == NONE) null else CursorRange((packed shr Int.SIZE_BITS).toInt(), packed.toInt())

/**
 * 滑选's steps, decided by the board crate's `SwipeSelection` through plain JNI (the ffi crate's `edit_door.rs`), as
 * ime-core's [SwipeSelection]. Main thread only; nothing calls back. Where the library did not load nothing is selected.
 */
@Suppress("TooManyFunctions")
class RustSwipeSelection {
    // at the first call, not with the view: a view made before the library's load off the main thread would load it here
    private val handle: Long by lazy(LazyThreadSafetyMode.NONE) {
        if (TouchLibrary.loaded) make().also { made -> Cleaner.getCleaner().register(this) { release(made) } } else NOT_LOADED
    }

    private fun call(op: Int, a: Long = 0, b: Long = 0, read: String? = null): Long {
        if (handle == NOT_LOADED) return NONE
        TouchLibrary.checkThread()
        return call(handle, op, a, b, read)
    }

    private fun told(op: Int) = call(op) == 1L

    private fun bit(on: Boolean) = if (on) 1L else 0L

    /** [SwipeSelection.reached]. */
    fun reached(): Int = call(REACHED).toInt()

    /** [SwipeSelection.end]. */
    fun end(reported: CursorRange?, settled: Boolean): CursorRange? = range(call(END, packed(reported), bit(settled)))

    /** [SwipeSelection.cancel]. */
    fun cancel(reported: CursorRange?, settled: Boolean): CursorRange? = range(call(CANCEL, packed(reported), bit(settled)))

    /** [SwipeSelection.begin]. */
    fun begin(touch: Int, selection: CursorRange, read: ClearedText.Read?): CursorRange? =
        range(call(BEGIN, packed(selection), touch.toLong(), read?.let { packed(it.field, it.at) }))

    /** [SwipeSelection.move]. */
    fun move(steps: Int, reported: CursorRange?, settled: Boolean): CursorRange? =
        range(call(MOVE, packed(reported), (steps.toLong() shl 1) or bit(settled)))

    /** [SwipeSelection.untaken]. */
    val untaken: CursorRange? get() = range(call(UNTAKEN))

    val anchorAt: Int get() = (call(PLACES) shr Int.SIZE_BITS).toInt()
    val headAt: Int get() = call(PLACES).toInt()
    val lineable: Boolean get() = told(LINEABLE)

    /** [SwipeSelection.lining]. */
    val lining: Boolean get() = told(LINING)
    val awaitingLines: Boolean get() = told(AWAITING_LINES)

    fun lineSent() {
        call(LINE_SENT)
    }

    /** [SwipeSelection.lineLanded]; [read] only where it is needed. */
    fun lineLanded(reported: CursorRange, read: () -> ClearedText.Read?): CursorRange? {
        val at = packed(reported)
        val now = if (call(LINE_READS, at) == 1L) read() else null
        return range(call(LINE_LANDED, at, read = now?.let { packed(it.field, it.at) }))
    }

    /** [SwipeSelection.linesUnreported]. */
    fun linesUnreported(): CursorRange? = range(call(LINES_UNREPORTED))

    fun linesForgotten() {
        call(LINES_FORGOTTEN)
    }

    /** [SwipeSelection.linesWakeAt]. */
    val linesWakeAt: Long get() = call(LINES_WAKE_AT).let { if (it == NONE) SwipeSelection.NEVER else it }

    /** [SwipeSelection.linesWait]. */
    fun linesWait(nowMs: Long, touchEnded: Boolean) {
        call(LINES_WAIT, nowMs, bit(touchEnded))
    }

    fun linesWaitDone() {
        call(LINES_WAIT_DONE)
    }

    /** [SwipeSelection.linesTimedOut]. */
    fun linesTimedOut(nowMs: Long): Boolean? = call(LINES_TIMED_OUT, nowMs).let { if (it == NONE) null else it == 1L }

    private external fun call(handle: Long, op: Int, a: Long, b: Long, read: String?): Long

    private companion object {
        const val NOT_LOADED = 0L

        // edit_door.rs's
        const val REACHED = 0
        const val END = 1
        const val CANCEL = 2
        const val BEGIN = 3
        const val MOVE = 4
        const val UNTAKEN = 5
        const val PLACES = 6
        const val LINEABLE = 7
        const val LINING = 8
        const val AWAITING_LINES = 9
        const val LINE_SENT = 10
        const val LINE_READS = 11
        const val LINE_LANDED = 12
        const val LINES_UNREPORTED = 13
        const val LINES_FORGOTTEN = 14
        const val LINES_WAKE_AT = 15
        const val LINES_WAIT = 16
        const val LINES_WAIT_DONE = 17
        const val LINES_TIMED_OUT = 18

        @JvmStatic external fun make(): Long
        @JvmStatic external fun release(handle: Long)
    }
}

/**
 * A swipe across backspace, decided by the board crate's `BackspaceSwipe`, as ime-core's `BackspaceSwipeBehavior`; nothing
 * done where the library did not load.
 */
class RustBackspaceSwipe {
    // edit_door.rs's, 0 at a touch's start
    private var state = 0

    /** Whatever an earlier, cancelled one left behind no longer applies. */
    fun onTouchDown() {
        state = 0
    }

    /** `BackspaceSwipeBehavior.onMove`. */
    fun onMove(composing: Boolean): MoveEffect {
        if (!TouchLibrary.loaded) return MoveEffect.None
        val answer = call(state, MOVE, if (composing) 1 else 0)
        state = answer and STATE
        return if (answer and EXTENDS != 0) MoveEffect.ExtendSelection else MoveEffect.None
    }

    /** `BackspaceSwipeBehavior.onRelease`. */
    fun onRelease(totalCount: Int): ReleaseEffect {
        if (!TouchLibrary.loaded) return ReleaseEffect.None
        return ReleaseEffect.entries[call(state, RELEASE, totalCount)].also { state = 0 }
    }

    private companion object {
        const val MOVE = 0
        const val RELEASE = 1
        const val STATE = 3
        const val EXTENDS = 1 shl 2

        @JvmStatic external fun call(state: Int, op: Int, arg: Int): Int
    }
}
