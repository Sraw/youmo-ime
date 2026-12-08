/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.board.BoardDump
import org.fcitx.fcitx5.android.input.keyboard.BackspaceHold
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.junit.Rule
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * The Rust board crate's golden files for the keys' touches (lib/engine-rs/parity/touch/): made-up scripts, and the
 * touches recorded on a device (app/src/test/resources/board), through [KeyGesture] on a virtual clock; one line for
 * each script line, everything the key was told in order. Floats are their bits. `-Pparity.record=true` writes them anew.
 * contract: read by lib/engine-rs/board/tests/touch_parity.rs.
 */
class TouchParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinTouchesAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "touch")
        check(dir, "key-gesture", gestureCases(Random(SEED)))
        check(dir, "key-gesture-recorded", recordedCases())
    }

    private fun check(dir: File, name: String, made: List<String>) {
        val input = File(dir, "$name-in.txt")
        val output = File(dir, "$name.tsv")
        fun run(lines: List<String>) = GestureRun().let { r -> lines.map(r::line) }
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(run(made).joinToString("") { "$it\n" })
        }
        golden.check(input.name, input.readLines(), made)
        golden.check(output.name, output.readLines(), run(input.readLines()))
    }

    /** Each script: a key (`new`, `set`), then touches of up to three fingers about it, the answers and settings changing under them. */
    private fun gestureCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        repeat(SCRIPTS) {
            val (w, h) = if (random.nextInt(20) == 0) 0 to 0 else 108 to 176
            lines += "new ${random.nextInt(2) * 22} $w $h ${listOf(100, 300)[random.nextInt(2)]}"
            lines += settings(random)
            if (random.nextInt(3) == 0) lines += answers(random)
            var x = 50f
            var y = 80f
            fun near() {
                val far = if (random.nextInt(4) == 0) 120 else 15
                x += random.nextInt(-far, far + 1) * 0.75f
                y += random.nextInt(-far, far + 1) * 0.75f
            }
            repeat(OPS) {
                val id = if (random.nextInt(4) > 0) 0 else listOf(1, 31, 32, -1)[random.nextInt(4)]
                val ms = if (random.nextInt(5) == 0) random.nextInt(400) else random.nextInt(30)
                lines += when (random.nextInt(24)) {
                    in 0..4 -> {
                        x = random.nextInt(-20, 130).toFloat()
                        y = random.nextInt(-20, 200).toFloat()
                        "down $x $y $id $ms"
                    }
                    in 5..13 -> {
                        near()
                        "move $x $y $id $ms"
                    }
                    in 14..18 -> {
                        if (random.nextInt(3) == 0) near()
                        "up $x $y $id $ms"
                    }
                    19 -> if (random.nextInt(2) == 0) "cancel $x $y $id $ms" else "stop $ms"
                    20 -> "tap $x $y $ms"
                    21 -> if (random.nextInt(2) == 0) settings(random) else answers(random)
                    22 -> "wake $ms"
                    else -> "hold ${listOf("press", "repeat", "taken")[random.nextInt(3)]} ${random.nextInt(2)}"
                }
            }
        }
        return lines + LONG_PRESS_STOPS_REPEAT
    }

    private fun settings(random: Random): String {
        fun often() = random.nextInt(2)
        fun rare() = if (random.nextInt(4) == 0) 1 else 0
        val x = listOf(24f, 27.5f, 2200f)[random.nextInt(3)]
        val y = listOf(24f, 99f, 2200f)[random.nextInt(3)]
        return "set ${often()} ${rare()} ${often()} ${rare()} ${rare()} ${rare()} $x $y ${rare() * 30f} ${often() * 0.75f} ${1 - rare()}"
    }

    private fun answers(random: Random): String {
        fun rare() = if (random.nextInt(5) == 0) 1 else 0
        return "answer ${1 - rare()} ${random.nextInt(2) * random.nextInt(8)} ${1 - rare()} ${random.nextInt(2)} ${rare()} ${rare()} ${rare()}"
    }

    /** Every key's touches of every recording, told as [KEYS]' keys each would take them. */
    private fun recordedCases(): List<String> {
        val boards = File(System.getProperty("board.dir") ?: "../../app/src/test/resources/board")
            .listFiles { f -> f.extension == "board" }!!.sortedBy { it.name }
        return boards.flatMap { file ->
            val width = if (file.name.startsWith("nine-keys")) 216 else 108
            val touches = keyTouches(BoardDump.parse(file.readText()), width)
            KEYS.flatMap { key -> touches.values.flatMap { listOf("new 22 $width $KEY_HEIGHT 300", key) + it } }
        }
    }

    // a finger's touches are its first key's, as Android splits them; the dump tells where in the key it came down
    private fun keyTouches(dump: BoardDump, width: Int): Map<String, List<String>> {
        class Finger(val key: String, val left: Float, val top: Float)

        val fingers = HashMap<Int, Finger>()
        val last = HashMap<String, Long>()
        val out = LinkedHashMap<String, MutableList<String>>()
        fun tell(word: String, p: BoardDump.Pointer, t: Long) {
            val f = fingers[p.id] ?: return
            val ms = t - (last.put(f.key, t) ?: t)
            out.getOrPut(f.key, ::ArrayList) += "$word ${p.x - f.left} ${p.y - f.top} ${p.id} $ms"
        }
        dump.lines.filterIsInstance<BoardDump.Touch>().forEach { e ->
            val p = e.pointers[e.index]
            when (e.action) {
                BoardDump.Action.DOWN, BoardDump.Action.POINTER_DOWN -> {
                    val spot = p.key
                    if (spot == null) fingers.remove(p.id)
                    else fingers[p.id] = Finger("${spot.id}#${spot.copy}", p.x - spot.fx * width, p.y - spot.fy * KEY_HEIGHT)
                    tell("down", p, e.t)
                }
                BoardDump.Action.MOVE -> e.pointers.forEach { tell("move", it, e.t) }
                BoardDump.Action.UP, BoardDump.Action.POINTER_UP -> {
                    tell("up", p, e.t)
                    fingers.remove(p.id)
                }
                BoardDump.Action.CANCEL -> {
                    e.pointers.forEach { tell("cancel", it, e.t) }
                    fingers.clear()
                }
            }
        }
        // the holds' timers run out
        out.values.forEach { it += "wake 1000" }
        return out
    }

    /** A key, its platform and its clock: a timer set goes off at its time as the script's clock passes it. */
    private class GestureRun : KeyGesture.Key, KeyGesture.Platform {
        private val told = ArrayList<String>()
        private var now = 1000L
        private var timer = KeyGesture.NEVER
        private var takes = 0
        private var longNow = true
        private var longTakes = true
        private var longCancels = false
        private var swipesOff = false
        private var repeatStops = false
        private lateinit var g: KeyGesture

        override var keyWidth = 0
        override var keyHeight = 0
        override var keyEnabled = true
        override val uptimeMs get() = now
        override var longPressDelayMs = 0L

        override fun wakeAt(atMs: Long) {
            timer = atMs
            told += "wakeAt ${time(atMs)}"
        }

        override fun buzz(longPress: Boolean) {
            told += "buzz ${bit(longPress)}"
        }

        override fun sound(key: SoundKey, system: SoundKey) {
            told += "sound"
        }

        override fun showPressed(pressed: Boolean) {
            told += "pressed ${bit(pressed)}"
        }

        override fun hotspot(x: Float, y: Float) {
            told += "hotspot"
        }

        override fun click(): Boolean {
            told += "click ${places()}"
            return true
        }

        override fun longClick(): Boolean {
            told += "long ${places()}"
            if (longCancels) g.cancelGestures()
            return longTakes
        }

        override fun doubleTap() {
            told += "double ${places()}"
        }

        override fun repeat() {
            told += "repeat"
            if (repeatStops) g.cancelGestures()
        }

        override fun onGesture(event: KeyGesture.Event): Boolean {
            val e = event
            told += "${e.type} ${bit(e.consumed)} ${bits(e.x)},${bits(e.y)} ${e.countX},${e.countY},${e.countCrossY} " +
                "${e.totalX},${e.totalY} ${bit(e.cancelled)}${bit(e.swipedY)}${bit(e.tapGone)}${bit(e.lastFinger)} ${places()}"
            return takes shr e.type.ordinal and 1 == 1
        }

        private fun places() = "${bits(g.clickAt)},${bits(g.clickDown)},${bits(g.fellAt)},${bits(g.fellDown)},${g.touchPointer}"

        fun line(line: String): String {
            told.clear()
            val f = line.split(' ')
            when (f[0]) {
                "new" -> {
                    timer = KeyGesture.NEVER
                    g = KeyGesture(this, this, f[1].toFloat())
                    keyWidth = f[2].toInt()
                    keyHeight = f[3].toInt()
                    longPressDelayMs = f[4].toLong()
                    answer(DEFAULT_ANSWERS)
                    g.longPressNow = { longNow }
                    g.swipesOff = { swipesOff }
                    g.holdBegan = { told += "began ${bit(it.stopped)}" }
                }
                "set" -> set(f)
                "answer" -> answer(f)
                "hold" -> hold(g.hold, f[1], f[2] == "1")
                else -> {
                    pass(f.last().toLong())
                    touch(f)
                }
            }
            return told.joinToString("; ").ifEmpty { "-" }
        }

        private fun touch(f: List<String>) {
            fun on(action: Int) {
                told += "= ${bit(g.onTouch(action, f[1].toFloat(), f[2].toFloat(), f[3].toInt(), now))}"
            }
            when (f[0]) {
                "down" -> on(KeyGesture.ACTION_DOWN)
                "move" -> on(KeyGesture.ACTION_MOVE)
                "up" -> on(KeyGesture.ACTION_UP)
                "cancel" -> on(KeyGesture.ACTION_CANCEL)
                "stop" -> g.cancelGestures()
                "tap" -> g.tap(f[1].toFloat(), f[2].toFloat())
                "wake" -> wake()
                else -> error(f)
            }
        }

        private fun set(f: List<String>) {
            fun on(i: Int) = f[i] == "1"
            g.longPressEnabled = on(1)
            g.repeatEnabled = on(2)
            g.swipeEnabled = on(3)
            g.swipeRepeatEnabled = on(4)
            g.doubleTapEnabled = on(5)
            g.axisLock = on(6)
            g.swipeThresholdX = f[7].toFloat()
            g.swipeThresholdY = f[8].toFloat()
            g.crossStepY = f[9].toFloat()
            g.cancelDistanceKeys = f[10].toFloat()
            g.longPressFeedbackEnabled = on(11)
        }

        private fun answer(f: List<String>) {
            keyEnabled = f[1] == "1"
            takes = f[2].toInt()
            longNow = f[3] == "1"
            longTakes = f[4] == "1"
            longCancels = f[5] == "1"
            swipesOff = f[6] == "1"
            repeatStops = f[7] == "1"
        }

        private fun hold(hold: BackspaceHold, what: String, composing: Boolean) {
            when (what) {
                "press" -> hold.press(composing)
                "repeat" -> told += "goes ${bit(hold.repeat(composing))}"
                else -> hold.taken()
            }
            told += "stopped ${bit(hold.stopped)}"
        }

        private fun pass(ms: Long) {
            val end = now + ms
            while (timer <= end) {
                now = timer
                wake()
            }
            now = end
        }

        private fun wake() {
            timer = g.wake(now)
            told += "woken ${time(timer)}"
        }

        private fun time(at: Long) = if (at == KeyGesture.NEVER) "never" else "+${at - now}"

        private fun bit(on: Boolean) = if (on) "1" else "0"

        private fun bits(v: Float) = if (v.isNaN()) "nan" else v.toRawBits().toUInt().toString(16)
    }

    private companion object {
        const val SEED = 20261209
        const val SCRIPTS = 250
        const val OPS = 24
        const val KEY_HEIGHT = 176

        val DEFAULT_ANSWERS = "answer 1 0 1 1 0 0 0".split(' ')

        // both due at once, the long press cancelling the touch: no repeat after it
        val LONG_PRESS_STOPS_REPEAT = listOf(
            "new 22 108 176 100", "set 1 1 0 0 0 0 24.0 24.0 0.0 0.0 1", "answer 1 0 1 1 1 0 0", "down 50.0 50.0 0 0", "wake 400",
        )

        // as BaseKeyboard and KeySwipeTouch.attach set them at 440 dpi: a letter, a key with lists both ways, the
        // space, the backspace, shift
        val KEYS = listOf(
            "set 1 0 1 0 0 0 2200.0 99.0 0.0 1.0 1",
            "set 1 0 1 0 0 1 99.0 99.0 0.0 1.0 1",
            "set 1 0 1 1 0 0 27.5 2200.0 77.0 0.0 1",
            "set 0 1 1 1 0 0 27.5 2200.0 0.0 0.0 1",
            "set 1 0 0 0 1 0 24.0 24.0 0.0 0.0 1",
        )
    }
}
