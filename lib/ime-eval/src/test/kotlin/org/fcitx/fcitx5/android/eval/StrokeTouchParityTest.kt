/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.board.BoardDump
import org.fcitx.fcitx5.android.input.keyboard.GlideGesture
import org.fcitx.fcitx5.android.input.keyboard.GlideTouch
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keyboard.PageStrokeTouch
import org.fcitx.fcitx5.android.input.keyboard.SplitGap
import org.fcitx.fcitx5.android.input.keyboard.StrokeShape
import org.junit.Rule
import org.junit.Test
import java.io.File
import kotlin.math.cos
import kotlin.math.round
import kotlin.math.sin
import kotlin.random.Random

/**
 * The Rust board crate's golden files for glides and strokes (lib/engine-rs/parity/touch/): made-up touches, and the ones
 * recorded on a device (app/src/test/resources/board), through [GlideTouch], [PageStrokeTouch], [StrokeShape] and
 * [SplitGap], a line for each script line. Floats are their bits. `-Pparity.record=true` writes them anew.
 * contract: read by lib/engine-rs/board/tests/stroke_touch_parity.rs.
 */
class StrokeTouchParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinStrokesAsTheGoldenFilesSay() {
        check("glide-touch", glideCases(Random(SEED)) + recorded().flatMap(::recordedGlide)) { GlideRun()::line }
        check("page-stroke", pageCases(Random(SEED + 1))) { PageRun()::line }
        check("stroke-shape", shapeCases(Random(SEED + 2)) + recorded().flatMap(::recordedShapes)) { ::shape }
        check("split-gap", gapCases(Random(SEED + 3))) { ::gap }
    }

    private fun check(name: String, made: List<String>, runner: () -> (String) -> String) {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "touch")
        val input = File(dir, "$name-in.txt")
        val output = File(dir, "$name.tsv")
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(made.map(runner()).joinToString("") { "$it\n" })
        }
        golden.check(input.name, input.readLines(), made)
        golden.check(output.name, output.readLines(), input.readLines().map(runner()))
    }

    private fun recorded(): List<BoardDump> = File(System.getProperty("board.dir") ?: "../../app/src/test/resources/board")
        .listFiles { f -> f.extension == "board" }!!.sortedBy { it.name }.map { BoardDump.parse(it.readText()) }

    /** Touches of two fingers as GlideInputTouch tells them, and now and then out of turn. */
    private fun glideCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        fun bit(oneIn: Int) = if (random.nextInt(oneIn) == 0) 1 else 0
        repeat(SCRIPTS) {
            lines += "new ${listOf(GlideGesture.DOWN, GlideGesture.NINE_KEYS_DOWN)[random.nextInt(2)]}"
            var x = 300f
            var y = 300f
            repeat(OPS) {
                val ms = if (random.nextInt(12) == 0) 320 else random.nextInt(25)
                val step = if (random.nextInt(3) == 0) 60 else 14
                x += random.nextInt(-step, step + 1) * 0.75f
                y += random.nextInt(-step, step + 1) * 0.75f
                lines += when (random.nextInt(24)) {
                    0, 1, 2 -> {
                        val stroke = random.nextInt(2)
                        val size = if (random.nextInt(15) == 0) "0.0 0.0" else "108.0 176.0"
                        "down 0 $x $y ${1 - bit(5)} $size $stroke ${bit(3)} ${bit(4)} ${bit(2) * 33f} ${listOf(0f, 44f, 120f)[random.nextInt(3)]} $ms"
                    }
                    3 -> "again 1 $x $y ${1 - bit(4)} $ms"
                    4 -> "swallows ${bit(3)} ${bit(3)}"
                    5, 6 -> if (random.nextInt(4) > 0) "other" else "missing"
                    7 -> "pup ${bit(3)} $x $y"
                    8, 9 -> "up $x $y ${bit(5)}"
                    10 -> "take"
                    11 -> "add $x $y"
                    else -> "move $x $y ${bit(4)} ${bit(4)} $ms"
                }
            }
        }
        return lines
    }

    /** Glide typing, strokes and handwriting each over the whole recording, as if every touch came down on a letter. */
    private fun recordedGlide(dump: BoardDump): List<String> = listOf("0 0 0 0.0 0.0", "1 0 0 33.0 44.0", "0 0 1 0.0 0.0").flatMap { mode ->
        var last = 0L
        listOf("new ${GlideGesture.DOWN}") + dump.lines.filterIsInstance<BoardDump.Touch>().flatMap { e ->
            val p = e.pointers[e.index]
            val ms = if (last == 0L) 0 else e.t - last
            last = e.t
            when (e.action) {
                BoardDump.Action.DOWN -> listOf("swallows 1 0", "down ${p.id} ${p.x} ${p.y} 1 108.0 176.0 $mode $ms")
                BoardDump.Action.POINTER_DOWN -> listOf("again ${p.id} ${p.x} ${p.y} 1 $ms", "other")
                BoardDump.Action.MOVE -> e.history.map { "add ${it.xy[0]} ${it.xy[1]}" } + "move ${p.x} ${p.y} 0 0 $ms"
                BoardDump.Action.POINTER_UP -> listOf("pup ${p.id} ${p.x} ${p.y}", "take")
                BoardDump.Action.UP -> listOf("up ${p.x} ${p.y} 0", "take", "swallows 0 1")
                BoardDump.Action.CANCEL -> listOf("up ${p.x} ${p.y} 1", "take", "swallows 0 1")
            }
        }
    }

    private class GlideRun {
        private var touch = GlideTouch()
        private var now = 1000L
        private var asked = 0
        private var ways = KeySwipe.Ways.None

        fun line(line: String): String {
            val f = line.split(' ')
            fun n(i: Int) = f[i].toFloat()
            fun on(i: Int) = f[i] == "1"
            if (f[0] in setOf("down", "again", "move")) now += f.last().toLong()
            val result: Any? = when (f[0]) {
                "new" -> "-".also { touch = GlideTouch(n(1)) }
                "down" -> "-".also {
                    touch.down(
                        f[1].toInt(), n(2), n(3), now, on(4), n(5), n(6), 300, stroke = on(7), inGap = on(8), writes = on(9),
                        strokeDistance = n(10), liftDistance = n(11),
                    ) { ways.also { asked++ } }
                }
                "again" -> touch.downAgain(f[1].toInt(), n(2), n(3), now, on(4))
                "swallows" -> touch.swallows(on(1), on(2))
                "other" -> touch.otherDown()
                "missing" -> touch.missing()
                "pup" -> touch.pointerUp(f[1].toInt(), n(2), n(3))
                "up" -> touch.up(n(1), n(2), on(3))
                "add" -> "-".also { touch.add(n(1), n(2)) }
                "take" -> touch.takeGlided()?.joinToString(",", transform = ::bits)
                "move" -> {
                    ways = KeySwipe.Ways(on(3), on(4))
                    touch.move(n(1), n(2), now)
                }
                else -> error(line)
            }
            return "$result\t${touch.gliding} ${touch.shown} ${touch.writesAgain} ${touch.pointer} ${touch.count} $asked"
        }
    }

    private fun pageCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        repeat(SCRIPTS) {
            var x = 300f
            var y = 300f
            // mostly one way, as a stroke goes
            val dx = random.nextInt(-12, 13)
            val dy = random.nextInt(-12, 13)
            lines += "new"
            repeat(OPS) {
                val ms = if (random.nextInt(20) == 0) 320 else random.nextInt(15)
                x += dx + random.nextInt(-3, 4) * 0.75f
                y += dy + random.nextInt(-3, 4) * 0.75f
                lines += when (random.nextInt(20)) {
                    0, 1 -> "down 0 $x $y 33.0 ${random.nextInt(2) * 44f} 22.0 $ms"
                    2 -> "up $x $y $ms"
                    3 -> "pup ${random.nextInt(2)} $x $y $ms"
                    4 -> if (random.nextInt(3) == 0) "cancel" else "other"
                    in 5..8 -> "add $x $y"
                    else -> "move $x $y $ms"
                }
            }
        }
        return lines
    }

    private class PageRun {
        private var touch = PageStrokeTouch()
        private var now = 1000L

        fun line(line: String): String {
            val f = line.split(' ')
            fun n(i: Int) = f[i].toFloat()
            if (f[0] in setOf("down", "up", "pup", "move")) now += f.last().toLong()
            val route: PageStrokeTouch.Route? = when (f[0]) {
                "new" -> null.also { touch = PageStrokeTouch() }
                "down" -> touch.down(f[1].toInt(), n(2), n(3), now, n(4), n(5), n(6), 300)
                "up" -> touch.up(n(1), n(2), now)
                "pup" -> touch.pointerUp(f[1].toInt(), n(2), n(3), now)
                "cancel" -> null.also { touch.cancel() }
                "other" -> touch.otherDown()
                "add" -> null.also { touch.add(n(1), n(2)) }
                "move" -> touch.move(n(1), n(2), now)
                else -> error(line)
            }
            val said = if (route == PageStrokeTouch.Route.STROKE) "$route ${touch.stroke}" else "${route ?: "-"}"
            return "$said\t${touch.active} ${touch.shown} ${touch.pointer} ${touch.count} ${bits(touch.downX)},${bits(touch.downY)}"
        }
    }

    /** One to four straight arms or a bow, the hand's wobble on them. */
    private fun shapeCases(random: Random): List<String> = List(SHAPES) {
        val path = ArrayList<Float>()
        var x = 3.0
        var y = 3.0
        var angle = random.nextInt(72) * 5.0
        val bow = if (random.nextInt(3) == 0) random.nextInt(-12, 13).toDouble() else 0.0
        val wobble = random.nextInt(3) * 0.02
        repeat(random.nextInt(1, 5)) {
            val step = random.nextInt(1, 10) * 0.03
            repeat(random.nextInt(1, 12)) {
                path += (round((x + wobble * random.nextDouble()) * 1000) / 1000).toFloat()
                path += (round((y + wobble * random.nextDouble()) * 1000) / 1000).toFloat()
                x += step * cos(Math.toRadians(angle))
                y -= step * sin(Math.toRadians(angle))
                angle += bow
            }
            angle += random.nextInt(-30, 31) * 5
        }
        path.joinToString(" ")
    }

    private fun recordedShapes(dump: BoardDump): List<String> {
        val paths = ArrayList<String>()
        val path = ArrayList<Float>()
        dump.lines.filterIsInstance<BoardDump.Touch>().forEach { e ->
            if (e.action == BoardDump.Action.DOWN) path.clear()
            e.history.forEach { path += it.xy.take(2) }
            path += listOf(e.pointers[0].x, e.pointers[0].y)
            if (e.action == BoardDump.Action.UP) paths += path.joinToString(" ") { "${it / 108f}" }
        }
        return paths
    }

    private fun shape(line: String): String = "${StrokeShape.classify(line.split(' ').map(String::toFloat).toFloatArray())}"

    private fun gapCases(random: Random): List<String> = List(GAPS) {
        val gap = random.nextInt(0, 12) * 10
        val boxes = (0 until 2).flatMap { row ->
            (0 until 6).filter { random.nextInt(8) > 0 }.map { i ->
                val left = i * 100 + (if (i >= 3) gap else 0) + row * 50
                "$left.0 ${row * 150}.0 ${left + 96}.0 ${row * 150 + 150}.0"
            }
        }
        (listOf("${random.nextInt(-20, 780)}.0 ${random.nextInt(-20, 320)}.0") + boxes).joinToString(" ")
    }

    private fun gap(line: String): String {
        val f = line.split(' ').map(String::toFloat)
        return "${SplitGap.contains(f.drop(2).toFloatArray(), f[0], f[1], 100f)}"
    }

    private companion object {
        const val SEED = 20261210
        const val SCRIPTS = 250
        const val OPS = 25
        const val SHAPES = 1200
        const val GAPS = 300

        fun bits(v: Float) = v.toRawBits().toUInt().toString(16)
    }
}
