/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.input.board.BoardDump
import org.fcitx.fcitx5.android.input.handwriting.InkPad
import org.fcitx.fcitx5.android.input.keyboard.GlideGesture
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch.Action
import org.fcitx.fcitx5.android.input.keyboard.HandwritingMode
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keyboard.PageStrokeTouch
import org.fcitx.fcitx5.android.input.keyboard.StrokeTapTrace
import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.TextShadow
import org.fcitx.fcitx5.android.scene.TextStroke
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.junit.Rule
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * The Rust golden files for a whole keyboard's touches and for writing on it (lib/engine-rs/parity/touch/): made-up
 * touches of several fingers, and the ones recorded on a device (app/src/test/resources/board), through
 * [GlideInputTouch], with what its keyboard was told; [InkPad], [PageStrokeTouch.Draws] and [HandwritingMode]. Floats
 * are their bits. `-Pparity.record=true` writes them anew.
 * contract: read by lib/engine-rs/replay/src/board_touch.rs and scene/tests/written_keys.rs.
 */
class BoardTouchParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinBoardTouchesAsTheGoldenFilesSay() {
        check("board-touch", touchCases(Random(SEED)) + recorded() + heldCases() + columnCases()) { TouchRun()::line }
        check("ink-pad", padCases(Random(SEED + 1))) { PadRun()::line }
        check("draws", drawsCases(Random(SEED + 2))) { ::draws }
        check("written-keys", lookCases(Random(SEED + 3))) { ::look }
    }

    private fun check(name: String, made: List<String>, runner: () -> (String) -> String) {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "touch")
        val input = File(dir, "$name-in.txt")
        val output = File(dir, "$name.tsv")
        if (System.getProperty("parity.record") == "true") {
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(made.map(runner()).joinToString("") { "$it\n" })
        }
        golden.check(input.name, input.readLines(), made)
        golden.check(output.name, output.readLines(), input.readLines().map(runner()))
    }

    /** One to three fingers over the letters and the row below, the settings changed between events now and then. */
    private fun touchCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        fun bit(oneIn: Int) = if (random.nextInt(oneIn) == 0) 1 else 0
        repeat(SCRIPTS) {
            // glide typing, strokes or ink; the other two under it now and then
            val mode = random.nextInt(3)
            fun set() = "set ${1 - bit(8)} ${if (mode == 1) 1 - bit(8) else bit(8)} ${if (mode == 2) 1 - bit(8) else bit(8)} " +
                "${1 - bit(12)} ${1 - bit(12)} ${bit(5)} ${bit(5)} ${random.nextInt(3) * 40f}"
            lines += "new ${listOf(GlideGesture.DOWN, GlideGesture.NINE_KEYS_DOWN)[random.nextInt(2)]} 33.0 ${bit(2)}"
            lines += "keys ${"qqqqsssnnne0"[random.nextInt(12)]} 0"
            lines += set()
            val fingers = Fingers(random)
            repeat(OPS) {
                if (random.nextInt(20) == 0) lines += set()
                if (random.nextInt(70) == 0) lines += "keys ${"qe0"[random.nextInt(3)]} 0"
                if (random.nextInt(60) == 0) lines += "gap ${random.nextInt(1080)}.0 ${random.nextInt(600)}.0"
                lines += fingers.next()
            }
        }
        return lines
    }

    private class Fingers(private val random: Random) {
        // each its number, x, y and the way it goes: mostly one, as a glide or a stroke does
        private val down = ArrayList<FloatArray>()
        private val others = random.nextInt(2) * 6 + 2

        fun next(): String {
            val ms = if (random.nextInt(25) == 0) 320 else random.nextInt(20)
            val roll = random.nextInt(60)
            return when {
                down.isEmpty() || roll == 0 && down.size == 1 -> {
                    down.clear()
                    // 0 on Android, any number elsewhere
                    land(random.nextInt(2))
                    "DOWN 0 $ms ${places()}"
                }
                roll < others && down.size < 3 -> "POINTER_DOWN ${landAnother()} $ms ${places()}"
                roll < 14 -> {
                    val i = random.nextInt(down.size)
                    "${if (down.size > 1) "POINTER_UP" else "UP"} $i $ms ${places()}".also { down.removeAt(i) }
                }
                roll == 14 -> "CANCEL 0 $ms ${places()}".also { down.clear() }
                roll == 15 -> "OTHER 0 $ms ${places()}"
                else -> move(ms)
            }
        }

        private fun places() = down.joinToString(";") { (id, x, y) -> "${id.toInt()}:$x,$y" }

        private fun land(id: Int) {
            val way = if (random.nextInt(3) == 0) 1 else 30
            val x = if (random.nextInt(6) == 0) random.nextInt(11) * 108f else random.nextInt(2160) * 0.5f
            down += floatArrayOf(id.toFloat(), x, random.nextInt(1150) * 0.5f, random.nextInt(-way, way + 1).toFloat(), random.nextInt(-way, way + 1).toFloat())
        }

        // a number let go of is the next finger's, as Android gives them
        private fun landAnother(): Int {
            val id = (0..3).first { n -> down.none { it[0].toInt() == n } }
            land(id)
            down.sortBy { it[0] }
            return down.indexOfFirst { it[0].toInt() == id }
        }

        private fun move(ms: Int): String {
            fun go() = down.forEach {
                it[1] += it[3] + random.nextInt(-9, 10) * 0.5f
                it[2] += it[4] + random.nextInt(-9, 10) * 0.5f
            }
            val history = List(random.nextInt(3)) {
                go()
                " " + down.joinToString(";") { (_, x, y) -> "$x,$y" }
            }
            go()
            return "MOVE 0 $ms ${places()}${history.joinToString("")}"
        }
    }

    /**
     * A key's swipe holding the touch (a 10th setting) from the second move: g swiped down, then across as far as a
     * glide starts; with strokes on as far as one starts too. Held once a glide is under way, it goes on.
     */
    private fun heldCases(): List<String> = listOf("0.0", "40.0").flatMap { lift ->
        val strokes = if (lift == "0.0") 0 else 1
        fun set(held: Int) = "set 1 $strokes 0 0 0 0 0 $lift $held"
        listOf(0, 1).flatMap { held ->
            listOf("new ${GlideGesture.DOWN} 33.0 0", "keys q 0", set(0), "DOWN 0 0 0:540.0,262.0", "MOVE 0 20 0:540.0,270.0", set(held)) +
                listOf("540.0,300.0", "540.0,330.0", "450.0,330.0", "350.0,330.0").map { "MOVE 0 20 0:$it" } +
                listOf(set(1), "MOVE 0 20 0:300.0,330.0", "UP 0 20 0:300.0,330.0")
        }
    }

    /**
     * 九键's abc down to jkl at the pace of fast typing and of strokes drawn: one quick and short waits for the next
     * down; a letter's in time tells by its own touch, a tap or another stroke; slower or longer ones read at their lift;
     * `wake` the platform's timer, `forget` a field's end.
     */
    private fun columnCases(): List<String> {
        fun stroke(dy: Int, ms: Int, after: Int, x: Float = 540f, y: Float = 108f): List<String> {
            val steps = ms / 20
            return listOf("DOWN 0 $after 0:$x,$y") + (1..steps).map { "MOVE 0 20 0:$x,${y + dy * it / steps}" } + "UP 0 0 0:$x,${y + dy}"
        }
        fun drift(dy: Int, ms: Int): List<String> =
            listOf("new ${GlideGesture.NINE_KEYS_DOWN} 33.0 1", "keys n 0", "set 0 1 0 0 0 0 0 40.0") + stroke(dy, ms, 0)
        val jkl = listOf("DOWN 0 30 0:540.0,324.0", "UP 0 60 0:540.0,324.0")
        return drift(120, 80) + jkl +
            drift(120, 80) + listOf("DOWN 0 200 0:540.0,324.0", "UP 0 60 0:540.0,324.0") +
            drift(120, 80) + listOf("OTHER 0 10 0:540.0,228.0", "wake 139", "wake 1") +
            drift(120, 80) + listOf("DOWN 0 30 0:50.0,500.0", "UP 0 60 0:50.0,500.0") +
            drift(120, 300) + jkl + drift(180, 80) + jkl + drift(80, 80) + jkl +
            drift(120, 80).dropLast(1) +
            listOf("POINTER_DOWN 1 0 0:540.0,228.0;1:540.0,324.0", "POINTER_UP 0 0 0:540.0,228.0;1:540.0,324.0", "UP 0 40 1:540.0,324.0") +
            // strokes one after another, the next 120 ms on; the next still down past the wait, then a tap; a stroke
            // drawn slowly after; a cancel or a field's end drops it
            drift(120, 80) + stroke(120, 80, 120) + stroke(120, 80, 120) + listOf("wake 150") +
            drift(120, 80) + listOf("DOWN 0 30 0:540.0,324.0", "wake 200", "UP 0 0 0:540.0,324.0") +
            drift(120, 80) + stroke(120, 300, 50) +
            drift(120, 80) + listOf("DOWN 0 30 0:540.0,324.0", "CANCEL 0 60 0:540.0,324.0", "wake 200") +
            drift(120, 80) + listOf("forget", "wake 200") +
            // the other finger off the letters: the stroke goes on; one from the split gap is no tap
            drift(120, 80).dropLast(1) +
            listOf("POINTER_DOWN 1 0 0:540.0,228.0;1:50.0,500.0", "POINTER_UP 0 0 0:540.0,228.0;1:50.0,500.0", "UP 0 40 1:50.0,500.0") +
            listOf("new ${GlideGesture.DOWN} 33.0 1", "keys s 0", "set 0 1 0 0 0 0 0 40.0") + stroke(100, 80, 0, y = 50f) +
            listOf("DOWN 0 30 0:690.0,80.0", "UP 0 60 0:690.0,80.0")
    }

    /** Every recording's events over the letters where they were, each way a touch is read. */
    private fun recorded(): List<String> {
        val dir = File(System.getProperty("board.dir") ?: "../../app/src/test/resources/board")
        val dumps = dir.listFiles { f -> f.extension == "board" }!!.sortedBy { it.name }.map { BoardDump.parse(it.readText()) }
        return listOf("1 0 0", "0 1 0", "0 0 1").flatMap { mode ->
            dumps.flatMap { dump ->
                var last = 0L
                listOf("new ${GlideGesture.DOWN} 33.0 1", "keys q 1370", "set $mode 1 1 0 0 44.0") +
                    dump.lines.filterIsInstance<BoardDump.Touch>().map { e ->
                        val ms = if (last == 0L) 0 else e.t - last
                        last = e.t
                        "${e.action.name} ${e.index} $ms ${e.pointers.joinToString(";") { "${it.id}:${it.x},${it.y}" }}" +
                            e.history.joinToString("") { h -> " " + h.xy.chunked(2).joinToString(";") { (x, y) -> "$x,$y" } }
                    }
            }
        }
    }

    private class Event(f: List<String>, override val time: Long) : GlideInputTouch.Event {
        override val action = Action.valueOf(f[0])
        override val index = f[1].toInt()
        private val ids = f[3].split(';').map { it.substringBefore(':').toInt() }
        private val places = f[3].split(';').map { xy(it.substringAfter(':')) }
        private val history = f.drop(4).map { it.split(';').map(::xy) }
        override val historySize = history.size
        override fun id(i: Int) = ids[i]
        override fun x(i: Int) = places[i][0]
        override fun y(i: Int) = places[i][1]
        override fun historicalX(i: Int, h: Int) = history[h][i][0]
        override fun historicalY(i: Int, h: Int) = history[h][i][1]
        override fun indexOf(id: Int) = ids.indexOf(id)
        private fun xy(s: String) = s.split(',').map(String::toFloat)
    }

    private class TouchRun : GlideInputTouch.Port<IntArray>, GlideInputTouch.Ink {
        private val said = ArrayList<String>()
        private var keys = ""
        private var top = 0
        private var set = emptyList<String>()
        private var now = 1000L
        private var touch = GlideInputTouch(0f, 0f, null, "", this)

        fun line(line: String): String {
            val f = line.split(' ')
            val out: Any = when (f[0]) {
                "new" -> "-".also {
                    touch = GlideInputTouch(f[1].toFloat(), f[2].toFloat(), StrokeTapTrace(1f, 20f).takeIf { f[3] == "1" }, "kb", this)
                }
                "keys" -> "-".also {
                    keys = f[1]
                    top = f[2].toInt()
                }
                "set" -> "-".also { set = f }
                "gap" -> touch.inGap(f[1].toFloat(), f[2].toFloat())
                "wake" -> touch.wakeAt.also {
                    now += f[1].toLong()
                    touch.wake(now)
                }
                "forget" -> "-".also { touch.forget() }
                else -> {
                    now += f[2].toLong()
                    touch.dispatch(Event(f, now))
                }
            }
            return "$out\t${said.joinToString("; ")}\t${touch.shown} ${touch.trailDrawn} ${touch.count}".also { said.clear() }
        }

        private fun on(i: Int) = set[i] == "1"
        override val enabled get() = on(1)
        override val strokes get() = on(2)
        override val writes get() = on(3)
        override val ink get() = takeIf { on(4) }
        override val loadable get() = on(5)
        override val strokeLift get() = set[8].toFloat()

        // the scripts written before it have none
        override val keyHolds get() = set.getOrNull(9) == "1"
        override val longPressMillis = 300L

        // rows of 175; the split's halves 220 apart, G on both; the nine keys' letters several on one
        override fun letters(): List<Pair<Char, IntArray>> = when (keys) {
            "q" -> row("qwertyuiop", 0, 0, 108) + row("asdfghjkl", 1, 54, 108) + row("zxcvbnm", 2, 162, 108)
            "s" -> row("qwert", 0, 0, 86) + row("yuiop", 0, 650, 86) + row("asdfg", 1, 0, 86) + row("ghjkl", 1, 650, 86)
            "n" -> listOf("abc" to 1, "def" to 2, "ghi" to 3, "jkl" to 4, "mno" to 5).flatMap { (s, k) -> s.map { it to nine(k) } }
            "0" -> listOf('q' to intArrayOf(0, 0, 0, 0))
            else -> emptyList()
        }

        private fun row(letters: String, row: Int, left: Int, width: Int) =
            letters.mapIndexed { i, c -> c to intArrayOf(left + i * width, top + row * 175, left + (i + 1) * width, top + (row + 1) * 175) }

        private fun nine(k: Int) = intArrayOf(180 + k % 3 * 240, top + k / 3 * 216, 420 + k % 3 * 240, top + (k / 3 + 1) * 216)

        override fun strokeKeys() = if (keys == "n") listOf(nine(0)) else emptyList()
        override fun place(key: IntArray, out: GlideInputTouch.Box) = out.set(key[0], key[1], key[2], key[3])
        override fun writingArea(x: Float, y: Float) = keys in setOf("q", "s", "n") && y >= top && y < top + 432

        private fun say(what: String, vararg v: Float) {
            said += (listOf(what) + v.map(::bits)).joinToString(" ")
        }

        override fun ownWays(x: Float, y: Float) = KeySwipe.Ways(on(6), on(7)).also { say("ways", x, y) }
        override fun stroked(path: FloatArray) = say("stroked", *path)
        override fun tapKey(x: Float, y: Float) = say("tap", x, y)
        override fun glided(path: FloatArray, layout: GlideLayout) {
            say("glided", *path)
            layout.keys.forEach { (c, at) -> say("$c", at.first, at.second) }
        }
        override fun log(line: String) = say(line)
        override fun down(x: Float, y: Float) = say("ink down", x, y)
        override fun move(x: Float, y: Float) = say("ink move", x, y)
        override fun up(time: Long) = say("ink up $time")
        override fun cancel() = say("ink cancel")
    }

    private fun padCases(random: Random): List<String> = List(PAD_OPS) { i ->
        val ms = if (random.nextInt(4) == 0) 400 else random.nextInt(60)
        when (if (i == 0) 0 else random.nextInt(40)) {
            0 -> "new"
            1 -> "pause ${random.nextInt(1, 5) * 200}"
            in 2..8 -> "down $i.0 ${i * 2}.5"
            in 9..16 -> "move $i.0 ${i * 2}.5"
            in 17..23 -> "up $ms"
            24 -> "cancel"
            25, 26 -> "finish $ms"
            in 27..30 -> "later $ms"
            31 -> "off"
            in 32..35 -> "tick $ms"
            36 -> "next"
            37 -> "ended ${random.nextInt(-1, 2)}"
            else -> "undo $ms"
        }
    }

    private class PadRun {
        private var pad = InkPad()
        private val base = pad.piece
        private var now = 1000L

        fun line(line: String): String {
            val f = line.split(' ')
            if (f[0] in setOf("up", "finish", "later", "tick", "undo")) now += f[1].toLong()
            val result: Any? = when (f[0]) {
                "up" -> read(pad.up(now))
                "finish" -> pad.finish(now)
                "tick" -> pad.tick(now)?.let(::strokes)
                "ended" -> pad.ended(pad.piece + f[1].toInt())
                "undo" -> read(pad.undo(now))
                else -> "-".also { tell(f) }
            }
            var pen = "-"
            pad.underPen { xy, n -> pen = strokes(listOf(xy.copyOf(n))) }
            return "$result\t${pad.piece - base} ${pad.edits} ${pad.wakeAt} $pen ${strokes(pad.finished)}"
        }

        private fun tell(f: List<String>) = when (f[0]) {
            "new" -> pad = InkPad()
            "pause" -> pad.finishMillis = f[1].toLong()
            "down" -> pad.down(f[1].toFloat(), f[2].toFloat())
            "move" -> pad.move(f[1].toFloat(), f[2].toFloat())
            "cancel" -> pad.cancel()
            "later" -> pad.finishLater(now)
            "off" -> pad.finishOff()
            "next" -> pad.next()
            else -> error(f)
        }

        private fun read(r: InkPad.Read?) = r?.let { "${it.piece - base} ${it.id} ${strokes(it.strokes)}" }
        private fun strokes(all: List<FloatArray>) = all.joinToString("|", "[", "]") { it.joinToString(",", transform = ::bits) }
    }

    /** From all that strokes or ink need, some of it turned round. */
    private fun drawsCases(random: Random): List<String> {
        val ims = InputMethodCatalog.run { listOf(PINYIN, SHUANGPIN, ENGLISH, T9, WUBI, STROKE, "") } + "engine-pinyin#keys" + "another"
        return ims.flatMap { im ->
            List(DRAWS) {
                val bits = listOf("1001011000", "1001011110")[random.nextInt(2)].map { if (random.nextInt(8) == 0) '1' - (it - '0') else it }
                "${bits.joinToString(" ")} ${random.nextInt(5)} $im"
            }
        }
    }

    private fun draws(line: String): String {
        val f = line.split(' ')
        val b = f.map { it == "1" }
        val draws = PageStrokeTouch.Draws().apply {
            chosen = b[0]
            password = b[1]
            address = b[2]
            composing = b[3]
            tempMode = b[4]
            filters = b[5]
            textPack = b[6]
            recognizerLoadable = b[7]
            handwritingOpen = b[8]
            exploring = b[9]
            im = f[11]
        }
        val writes = HandwritingMode.writes(b[8], f[11], b[1], b[4], b[7], b[9])
        return "${draws.keys} ${draws.on} ${HandwritingMode.offered(f[11], b[1])} $writes ${PageStrokeTouch.Hint.shows(draws.on, f[10].toInt())}"
    }

    private fun lookCases(random: Random): List<String> = List(256) { "fade ${Integer.toHexString((it shl 24) or random.nextInt(1 shl 24))}" } +
        List(LOOKS) { "ink ${if (random.nextInt(10) == 0) "-" else color(random)} ${color(random)} ${color(random)}" }

    private fun color(random: Random) = Integer.toHexString(random.nextInt() or (if (random.nextBoolean()) 0xff shl 24 else 0))

    private fun look(line: String): String {
        val f = line.split(' ')
        fun color(i: Int) = f[i].toLong(16).toInt()
        if (f[0] == "ink") return Integer.toHexString(HandwritingMode.inkColor(if (f[1] == "-") null else color(1), color(2), color(3)))
        val c = Argb(color(1))
        val box = Box(0.0, 0.0, 10.0, 10.0)
        val text = Op.Text("q", 5.0, 8.0, "system", 400, 20.0, c, stroke = TextStroke(1.0, c), shadow = TextShadow(0.0, 1.0, 0.0, c))
        val ops = HandwritingMode.faded(listOf(text, Op.Icon("x", box, c), Op.Sticker("q.png", box, alpha = c.alpha / 255.0, standIn = listOf(text))))
        fun said(t: Op.Text) = listOf(t.color, t.stroke!!.color, t.shadow!!.color).joinToString(" ") { Integer.toHexString(it.value) }
        val sticker = ops[2] as Op.Sticker
        return "${said(ops[0] as Op.Text)} ${Integer.toHexString((ops[1] as Op.Icon).tint.value)} " +
            "${sticker.alpha.toRawBits().toString(16)} ${said(sticker.standIn.single() as Op.Text)}"
    }

    private companion object {
        const val SEED = 20261211
        const val SCRIPTS = 300
        const val OPS = 40
        const val PAD_OPS = 4000
        const val DRAWS = 200
        const val LOOKS = 400

        fun bits(v: Float) = v.toRawBits().toUInt().toString(16)
    }
}
