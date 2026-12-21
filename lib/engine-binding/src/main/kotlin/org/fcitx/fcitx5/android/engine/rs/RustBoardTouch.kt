/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch.Out
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.StrokeTapTrace

/**
 * A keyboard's touches (glide typing, strokes and ink on the keys) decided by the board crate's `BoardTouch` through
 * plain JNI (the ffi crate's `board_touch_door.rs`). Main thread only. [port] is only
 * read inside a call; what the touch does (a key tapped, a glide or a stroke sent, ink) is done after it, in order, so a
 * touch sent from there (a keyboard taken away under a finger is told a cancel) is one of its own. Where the library did
 * not load every touch is the keys'.
 */
class RustBoardTouch<P>(
    private val downKeys: Float,
    private val strokeStart: Float,
    private val trace: StrokeTapTrace?,
    /** The keyboard's name in the trace. */
    private val traced: String,
    private val port: GlideInputTouch.Port<P>,
) {
    private var handle = 0L

    // an event's numbers, and what it does: none made for a move
    private var floats = FloatArray(INITIAL_FLOATS)
    private var todo: FloatArray? = null

    private val box = GlideInputTouch.Box()

    // the pad the down asked about, whatever the keyboard has by now
    private var pad: GlideInputTouch.Ink? = null

    /** The trail's places, x and y in turn, [count] numbers of it, as [readPoints] left them. */
    var points = FloatArray(0)
        private set
    var count = 0
        private set

    var shown = false
        private set

    /** Ink is drawn by its pad, not as a trail. */
    var trailDrawn = false
        private set

    private fun ready(): Boolean {
        if (!TouchLibrary.loaded) return false
        TouchLibrary.checkThread()
        if (handle == 0L) {
            val made = make(downKeys, strokeStart, trace != null)
            handle = made
            Cleaner.getCleaner().register(this) { release(made) }
        }
        return true
    }

    fun dispatch(event: GlideInputTouch.Event, pointers: Int): Out {
        if (!ready()) return Out.KEYS
        val history = event.historySize
        val n = pointers * (PER_POINTER + history * 2)
        if (floats.size < n) floats = FloatArray(n * 2)
        var at = 0
        for (i in 0 until pointers) {
            floats[at++] = event.id(i).toFloat()
            floats[at++] = event.x(i)
            floats[at++] = event.y(i)
        }
        for (h in 0 until history) {
            for (i in 0 until pointers) {
                floats[at++] = event.historicalX(i, h)
                floats[at++] = event.historicalY(i, h)
            }
        }
        val answer = dispatch(handle, event.action.ordinal, event.index, event.time, pointers, history, floats)
        if (answer < 0) {
            CoreLog.e("a touch sent from inside a read of the keyboard is lost: ${event.action}")
            return Out.TAKEN
        }
        shown = answer and SHOWN != 0
        trailDrawn = answer and TRAIL_DRAWN != 0
        val acts = answer shr ACTS_SHIFT
        if (acts > 0) act(acts, event.time)
        return OUTS[answer and OUT_MASK]
    }

    // one of them may send a touch, which has another array
    private fun act(n: Int, time: Long) {
        val todo = this.todo?.takeIf { it.size >= n } ?: FloatArray(maxOf(INITIAL_FLOATS, n * 2))
        this.todo = null
        acts(handle, todo)
        val ink = pad
        var i = 0
        while (i < n) {
            val x = todo.getOrElse(i + 1) { 0f }
            val y = todo.getOrElse(i + 2) { 0f }
            i += when (todo[i].toInt()) {
                TAP_KEY -> AT.also { port.tapKey(x, y) }
                STROKED -> x.toInt().let { size ->
                    port.stroked(todo.copyOfRange(i + 2, i + 2 + size))
                    2 + size
                }
                GLIDED -> glided(todo, i)
                INK_DOWN -> AT.also { ink?.down(x, y) }
                INK_MOVE -> AT.also { ink?.move(x, y) }
                INK_UP -> 1.also { ink?.up(time) }
                INK_CANCEL -> 1.also { ink?.cancel() }
                TWO_FINGER -> 2.also { port.twoFinger(x.toInt()) }
                else -> traced(todo, i, time)
            }
        }
        this.todo = todo
    }

    private fun glided(todo: FloatArray, from: Int): Int {
        val path = from + 2
        val keys = path + todo[from + 1].toInt()
        val centres = List(todo[keys].toInt()) {
            val k = keys + 1 + it * PER_POINTER
            todo[k].toInt().toChar() to (todo[k + 1] to todo[k + 2])
        }
        port.glided(todo.copyOfRange(path, keys), GlideLayout(centres))
        return keys + 1 + centres.size * PER_POINTER - from
    }

    private fun traced(todo: FloatArray, i: Int, time: Long): Int {
        val t = checkNotNull(trace)
        when (todo[i].toInt()) {
            TRACE_DOWN -> {
                val strokes = todo[i + 7] != 0f
                t.down(todo[i + 1], todo[i + 2], time, todo[i + 3], todo[i + 4], todo[i + 5], todo[i + 6], traced, strokes, todo[i + 8].toLong())
                return TRACE_DOWN_SIZE
            }
            TRACE_MOVE -> {
                t.move(todo[i + 1], todo[i + 2])
                return AT
            }
            TRACE_READ -> {
                t.read(letter(todo[i + 1].toInt()))
                return 2
            }
            TRACE_UP -> {
                t.up(time, cancelled = todo[i + 1] != 0f)?.let(port::log)
                return 2
            }
            TRACE_STARTED -> t.started(time)
            TRACE_OTHER_FINGER -> t.otherFinger()
            TRACE_TAPPED -> t.tapped()
        }
        return 1
    }

    /** Uptime ms to call [wake] at, as the last dispatch left it; [KeyGesture.NEVER] for none. */
    val wakeAt: Long get() = if (handle == 0L || !ready()) KeyGesture.NEVER else wakeAt(handle)

    /** A stroke held past its wait is sent. */
    fun wake(now: Long) {
        if (handle == 0L || !ready()) return
        val n = wake(handle, now)
        when {
            n > 0 -> act(n, now)
            // refused (lent, a panic): a held stroke then waits for the next touch
            n < 0 -> CoreLog.e("a held stroke's wake was refused")
        }
    }

    /** A held stroke or a tap waiting dropped: its field ended. */
    fun forget() {
        if (handle == 0L || !ready()) return
        forget(handle)
    }

    /** Logged after the touches traced: a stroke taken back is a misread. */
    fun backspaced(time: Long) {
        trace?.let { port.log(it.backspace(time)) }
    }

    /** Between a split keyboard's halves. */
    fun inGap(x: Float, y: Float): Boolean = ready() && inGap(handle, x, y)

    fun readPoints() {
        if (handle == 0L) return
        count = points(handle, points)
        if (count <= points.size) return
        points = FloatArray(count * 2)
        count = points(handle, points)
    }

    // what board_touch_door.rs calls, by these names and signatures

    private fun ask(what: Int): Double = when (what) {
        ASK_ENABLED -> port.enabled.number()
        ASK_STROKES -> port.strokes.number()
        ASK_WRITES -> port.writes.number()
        ASK_INK_LOADABLE -> {
            pad = port.ink
            (pad?.loadable == true).number()
        }
        ASK_LONG_PRESS_MS -> port.longPressMillis.toDouble()
        ASK_KEY_HOLDS -> port.keyHolds.number()
        ASK_DENSITY -> port.density.toDouble()
        ASK_TWO_FINGERS -> port.twoFingers.number()
        else -> port.strokeLiftLevel.toDouble()
    }

    private fun Boolean.number() = if (this) 1.0 else 0.0

    private fun cells(letters: Boolean): IntArray =
        if (letters) port.letters().let { l -> cells(l.size) { l[it].first.code to l[it].second } } else port.strokeKeys().let { k -> cells(k.size) { 0 to k[it] } }

    private inline fun cells(n: Int, key: (Int) -> Pair<Int, P>): IntArray {
        val out = IntArray(n * PER_CELL)
        for (i in 0 until n) {
            val (letter, place) = key(i)
            port.place(place, box)
            var at = i * PER_CELL
            out[at++] = letter
            out[at++] = box.left
            out[at++] = box.top
            out[at++] = box.right
            out[at] = box.bottom
        }
        return out
    }

    private fun at(what: Int, x: Float, y: Float): Int = when (what) {
        AT_OWN_WAYS -> port.ownWays(x, y).let { (if (it.up) 1 else 0) or (if (it.down) 2 else 0) or (if (it.left) 4 else 0) or (if (it.right) 8 else 0) }
        AT_KEY_ONLY -> if (port.keyOnly(x, y)) 1 else 0
        else -> if (port.writingArea(x, y)) 1 else 0
    }

    // on the object, which each keeps reachable while it runs
    @Suppress("LongParameterList")
    private external fun dispatch(handle: Long, action: Int, index: Int, time: Long, pointers: Int, history: Int, floats: FloatArray): Int
    private external fun acts(handle: Long, into: FloatArray): Int
    private external fun wakeAt(handle: Long): Long
    private external fun wake(handle: Long, now: Long): Int
    private external fun forget(handle: Long)
    private external fun points(handle: Long, into: FloatArray): Int
    private external fun inGap(handle: Long, x: Float, y: Float): Boolean

    companion object {
        private const val INITIAL_FLOATS = 64
        private const val PER_POINTER = 3
        private const val PER_CELL = 5
        private val OUTS = Out.entries.toTypedArray()

        // board_touch_door.rs's codes
        private const val OUT_MASK = 7
        private const val SHOWN = 1 shl 3
        private const val TRAIL_DRAWN = 1 shl 4
        private const val ACTS_SHIFT = 5
        private const val ASK_ENABLED = 0
        private const val ASK_STROKES = 1
        private const val ASK_WRITES = 2
        private const val ASK_INK_LOADABLE = 3
        private const val ASK_LONG_PRESS_MS = 4
        private const val ASK_KEY_HOLDS = 6
        private const val ASK_DENSITY = 7
        private const val ASK_TWO_FINGERS = 8
        private const val AT_OWN_WAYS = 0
        private const val AT_KEY_ONLY = 2
        private const val TAP_KEY = 0
        private const val STROKED = 1
        private const val GLIDED = 2
        private const val INK_DOWN = 3
        private const val INK_MOVE = 4
        private const val INK_UP = 5
        private const val INK_CANCEL = 6
        private const val TRACE_DOWN = 7
        private const val TRACE_MOVE = 8
        private const val TRACE_STARTED = 9
        private const val TRACE_OTHER_FINGER = 10
        private const val TRACE_READ = 11
        private const val TRACE_TAPPED = 12
        private const val TRACE_UP = 13
        private const val TWO_FINGER = 14

        // an act with a place, the traced down's with its cell
        private const val AT = 3
        private const val TRACE_DOWN_SIZE = 9

        private fun letter(code: Int): Char? = if (code == 0) null else code.toChar()

        /** `h s p n z` of a path drawn, x and y in turn; null for none. */
        fun strokeOf(path: FloatArray): Char? = if (TouchLibrary.loaded) letter(shape(path)) else null

        /** 1–4, the tone a path drawn is (声调筛选); null for none. */
        fun toneOf(path: FloatArray): Int? = if (TouchLibrary.loaded) tone(path).takeIf { it > 0 } else null

        @JvmStatic private external fun shape(path: FloatArray): Int
        @JvmStatic private external fun tone(path: FloatArray): Int
        @JvmStatic private external fun make(downKeys: Float, strokeStart: Float, traced: Boolean): Long
        @JvmStatic private external fun release(handle: Long)
    }
}
