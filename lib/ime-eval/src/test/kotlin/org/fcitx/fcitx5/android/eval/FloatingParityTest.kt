/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.feedback.KeySoundChoice
import org.fcitx.fcitx5.android.input.floating.BoardMove
import org.fcitx.fcitx5.android.input.floating.FloatingButtonPlacement
import org.fcitx.fcitx5.android.input.floating.FloatingDrag
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard
import org.fcitx.fcitx5.android.input.floating.FloatingSwitch
import org.fcitx.fcitx5.android.input.floating.GripPress
import org.fcitx.fcitx5.android.input.floating.HandoffTouch
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.junit.Test

/**
 * The Rust board crate's golden files for the floating keyboard and its button, how long an animation takes and which
 * sound a key plays. A Float answered is written as its bits.
 * contract: read by lib/engine-rs/board/tests/floating_parity.rs, which has the same state and answers.
 */
class FloatingParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinFloatingAsTheGoldenFilesSay() {
        check("floating-size", ::sizeCase, ::size, cases = 4000)
        check("floating-spot", ::spotCase, ::spot, cases = 3000)
        check("floating-resize", ::resizeCase, ::resize, cases = 4000)
        check("floating-corner", { ints(0..2, 0..9, 0..9, 0..1) }, { f -> f.map(String::toInt).let { n -> listOf(FloatingKeyboard.cornerDp(n[0], n[1], n[2], n[3] == 1)) } }, cases = 200)
        check("floating-button", script(::buttonLine), ::button, cases = 5000)
        check("floating-button-edge", { ints(0..9, 0..9, 0..9, -20..20, -20..20, 0..20, 0..20, 0..1) }, ::buttonEdge, cases = 2000)
        check("floating-drag", script(::dragLine), ::drag, cases = 6000)
        check("grip-press", script(::gripLine), ::grip, cases = 3000)
        check("handoff-touch", { listOf(pick(HandoffTouch.Action.entries).name) + ints(0..1, 0..1) }, ::handoff, cases = 200)
        check("floating-switch", script(::switchLine), ::switch, cases = 5000)
        check("board-move", { ints(0..7, 0..7) + pick(DOCKS) + pick(DOCKS) + List(4) { fraction(-40..200) } }, ::boardMove, cases = 600)
        check("motion", { listOf(pick(Motion.entries).name, pick(listOf("0.0", "0.5", "1.0", "10.0", "NaN", "-1.0"))) + ints(0..1) }, ::motion, cases = 100)
        check("key-sound", { listOf(sound(), sounds(), sounds()) + ints(0..1) + pick(listOf("0", "1", "33", "100")) + sound() }, ::keySound, cases = 1500)
    }

    // x86 makes a NaN with the sign bit set where arm64 does not; toBits gives the canonical one the golden files hold
    private fun bits(v: Float) = v.toBits().toUInt().toString(16)

    private fun fraction(of: IntRange) = "${of.random(random) / 8f}"

    private fun share() = pick(listOf("-1.0", "-0.0", "0.0", "0.5", "1.0", "1.5", "NaN", "Infinity", "${random.nextFloat()}"))

    private fun sizeCase() = ints(0..1400, 0..1400) + "${random.nextInt(-75, 900).coerceAtLeast(0)}" + ints(0..200, 0..1500) +
        if (random.nextBoolean()) pick(listOf("-1.0", "NaN", "Infinity", "0.0", "300.5")) else fraction(1600..5000)

    private fun size(f: List<String>): List<Any?> {
        val n = f.take(5).map(String::toInt)
        val b = FloatingKeyboard.bounds(n[0], n[1], n[2], n[3], n[4])
        val s = FloatingKeyboard.size(f[5].toFloat(), n[0], n[2], b)
        val w = FloatingKeyboard.widthDp(n[0])
        return listOf(w, FloatingKeyboard.height(n[2], n[1], n[0]), bits(FloatingKeyboard.textScale(n[1], n[0])), b.minDp, b.maxDp, s.widthDp, s.keysHeightPx, bits(s.textScale), bits(s.resize))
    }

    // sizes about the same too, where a pivot is far off
    private fun spotCase(): List<String> {
        val from = random.nextInt(1, 900)
        val to = if (random.nextInt(4) == 0) "${from + random.nextInt(-3, 4) / 4f}" else fraction(-9..7200)
        return List(2) { share() } + List(7) { fraction(0..900) } + "$from" + to + ints(0..1)
    }

    private fun spot(f: List<String>): List<Any?> {
        val n = f.map(String::toFloat)
        val kept = FloatingKeyboard.keptSpot(n[0], n[1], FloatingKeyboard.DEFAULT)
        val (x, y) = FloatingKeyboard.place(kept, n[2], n[3], n[4], n[5])
        val spots = listOf(kept, FloatingKeyboard.spot(n[6], n[7], n[2], n[3], n[4], n[5]), FloatingKeyboard.underFinger(n[6], n[7], n[8], n[2], n[3], n[2], n[4], n[5]))
        return spots.flatMap { listOf(bits(it.x), bits(it.y)) } + listOf(bits(x), bits(y), bits(FloatingKeyboard.startScale(n[9], n[10])), bits(FloatingKeyboard.pivot(n[6], n[9], n[7], n[10]))) +
            FloatingKeyboard.growsDown(f[11] == "1", n[6], n[7], (n[6] + n[8] / 50 - 2).toInt().toFloat(), (n[7] + n[8] / 50).toInt().toFloat())
    }

    private fun resizeCase(): List<String> {
        val w = random.nextInt(0, 500)
        val least = random.nextInt(200, 300)
        val keys = if (random.nextInt(20) == 0) 0 else random.nextInt(100, 900)
        val px = if (random.nextInt(30) == 0) listOf("0", "0", "0") else listOf("${w * 2}", "${keys + random.nextInt(200)}", "$keys")
        return listOf("$w", pick(listOf("1.0", "2.0", "2.75"))) + px + ints(0..1) + "$least" + "${least + random.nextInt(0, 400)}" + ints(300..1600, 300..2000, -500..500, -500..500, 200..500)
    }

    private fun resize(f: List<String>): List<Any?> {
        val n = f.map(String::toFloat)
        val bounds = FloatingKeyboard.Bounds(f[6].toInt(), f[7].toInt())
        val r = FloatingKeyboard.Resize(f[0].toInt(), n[1], n[2], n[3], n[4], f[5] == "1", bounds, n[8], n[9])
        val widths = listOf(r.widthDp(n[10], n[11]), r.step(f[12].toInt(), true), r.step(f[12].toInt(), false))
        return widths + r.step(9999, true) + (widths + f[12].toInt()).map(r::limit)
    }

    private var button = FloatingButtonPlacement()

    private fun spotted(s: FloatingButtonPlacement.Spot?) = s?.let { "${bits(it.x)} ${bits(it.y)}" }

    // the button's size, then the area's; a button larger than it now and then
    private fun buttonLine(): String {
        val sizes = List(2) { fraction(80..800) } + List(2) { if (random.nextInt(12) == 0) "0.0" else fraction(400..3200) } + fraction(0..400) + fraction(200..3200)
        return when (random.nextInt(8)) {
            0 -> "field"
            1 -> "saved ${listOf(share(), share()).joinToString(" ") { if (it == "NaN") "0.25" else it }} "
            2 -> "corner ${fraction(0..80)} 0 "
            in 3..4 -> "beside ${fraction(-200..3000)} ${fraction(-200..3000)} "
            else -> "drop ${fraction(0..3000)} ${fraction(0..3000)} "
        } + sizes.joinToString(" ")
    }

    private fun button(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        if (op[0].startsWith("new") || op[0].startsWith("field")) {
            if (op[0] == "new") button = FloatingButtonPlacement() else button.newField()
            return listOf("")
        }
        val n = op.drop(1).map(String::toFloat)
        val area = FloatingButtonPlacement.Area(n[4], n[5], n[6], n[7])
        return listOf(
            spotted(
                when (op[0]) {
                    "saved" -> button.noCursor(FloatingButtonPlacement.Spot(n[0], n[1]), n[2], n[3], area, 3f)
                    "corner" -> button.noCursor(null, n[2], n[3], area, n[0])
                    "beside" -> button.besideCursor(n[0], n[1], n[2], n[3], area)
                    else -> button.drop(FloatingButtonPlacement.Spot(n[0], n[1]), area)
                },
            ),
        )
    }

    private fun buttonEdge(f: List<String>): List<Any?> {
        val n = f.map(String::toInt)
        val (x, y, slop) = n.map(Int::toFloat)
        val rtl = n[7] == 1
        val left = FloatingButtonPlacement.toLeft(x / 8, y, 90f + n[3], rtl)
        return listOf(
            FloatingButtonPlacement.isDrag(x, y, slop), bits(left), bits(FloatingButtonPlacement.toTranslation(x / 8, y, 90f + n[3], rtl)),
            FloatingButtonPlacement.isScroll(n[3], n[4], n[5], n[6], n[0] > 0),
        )
    }

    private var drag = FloatingDrag(DRAG_SLOP)
    private var top = 0f

    // how far down it goes, now and then less than the slop
    private var most = 200

    private fun dragLine() = if (random.nextInt(14) == 0) {
        most = if (random.nextInt(4) == 0) 5 else 200
        "start ${fraction(-40..160)} ${if (most == 5) "0.0" else pick(listOf("200.0", "196.0", "191.0", "0.0"))}"
    } else {
        "move ${if (random.nextInt(4) == 0) fraction(-2000..2000) else fraction(-96..96)} $most"
    }

    private fun drag(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        when (op[0]) {
            "new" -> drag = FloatingDrag(DRAG_SLOP).also { top = 200f }
            "start" -> {
                drag.start(op[1].toFloat())
                top = op[2].toFloat()
            }
            else -> top = drag.move(top, op[1].toFloat(), op[2].toFloat())
        }
        return listOf(bits(top), drag.inZone)
    }

    private var grip = GripPress(DRAG_SLOP, 40f)

    private fun gripLine() = when (random.nextInt(9)) {
        in 0..3 -> "down ${pick(listOf("60.0", "79.5", "80.0", "100.0", "120.0", "120.5"))} ${fraction(0..80)}"
        in 4..6 -> "move ${fraction(400..1000)} ${fraction(0..80)}"
        7 -> "end"
        else -> "fire"
    }

    private fun grip(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val did: Any = when (op[0]) {
            "new" -> "".also { grip = GripPress(DRAG_SLOP, 40f) }
            "down" -> grip.down(op[1].toFloat(), op[2].toFloat(), 200f)
            "move" -> "".also { grip.move(op[1].toFloat(), op[2].toFloat()) }
            "end" -> "".also { grip.end() }
            else -> grip.fire()
        }
        return listOf(did, grip.armed)
    }

    private fun handoff(f: List<String>): List<Any?> = listOf(HandoffTouch(1).step(HandoffTouch.Action.valueOf(f[0]), f[1].toInt(), f[2] == "1"))

    private var switch = FloatingSwitch()

    private fun switchLine() = when (random.nextInt(13)) {
        in 0..1 -> "shrink ${random.nextInt(9)}"
        in 2..3 -> "grab ${random.nextInt(9)} ${random.nextInt(3) / 2}"
        in 4..6 -> "drag ${fraction(-80..80)} ${fraction(-80..80)}"
        7 -> "drop"
        in 8..9 -> "laid"
        10 -> "dock ${random.nextInt(2)}"
        11 -> "over"
        else -> "ended"
    }

    private fun bounds(n: String) = n.toFloat().let { FloatingSwitch.Bounds(it, it + 1, it + 2, it + 3) }

    private fun switch(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val did: Any = when (op[0]) {
            "new" -> "".also { switch = FloatingSwitch() }
            "shrink" -> "".also { switch.shrinkFrom(bounds(op[1])) }
            "grab" -> "".also { switch.grab(5f, 6f, bounds(op[1]), ended = op[2] == "1") }
            "drag" -> switch.drag(op[1].toFloat(), op[2].toFloat())
            "drop" -> switch.drop()
            "laid" -> when (val l = switch.laidOut()) {
                is FloatingSwitch.Layout.Placed -> l.grab.run { "${listOf(x, y, from.left, from.top, from.width, from.height).map(::bits)} $underFinger $ended" }
                else -> "$l"
            }
            "dock" -> switch.dock(op[1] == "1")
            "over" -> switch.slideOver()
            else -> "".also { switch.inputEnded() }
        }
        return listOf(did, switch.docking)
    }

    private fun boardMove(f: List<String>): List<Any?> {
        val (was, now) = f.subList(2, 4).map { d -> SplitKeyboard.Dock.entries.find { it.name == d } }
        val n = f.drop(4).map(String::toFloat)
        return listOf(BoardMove.kind(f[0] != "0", f[1] != "0", was, now), bits(BoardMove.drawnLeft(n[0], n[1], n[2], n[3])), bits(BoardMove.drawnWidth(n[0], n[3])))
    }

    private fun motion(f: List<String>): List<Any?> {
        val settings = Motion.Settings(f[1].toFloat(), f[2] == "1")
        return listOf(Motion.valueOf(f[0]).enter(settings), Motion.valueOf(f[0]).exit(settings), settings.animates, Motion.Settings.DEFAULT.animates)
    }

    private fun sound() = pick(SoundKey.entries).name

    private fun sounds() = SoundKey.entries.filter { random.nextBoolean() }.joinToString(" ") { it.name }

    private fun keySound(f: List<String>): List<Any?> {
        val (given, loaded) = f.subList(1, 3).map { l -> l.split(' ').filter(String::isNotEmpty).map(SoundKey::valueOf).toSet() }
        return when (val c = KeySoundChoice.choose(SoundKey.valueOf(f[0]), given, loaded, f[3] == "1", f[4].toInt(), SoundKey.valueOf(f[5]))) {
            is KeySoundChoice.Choice.Theme -> listOf("theme", c.key, bits(c.volume))
            is KeySoundChoice.Choice.System -> listOf("system", c.key, bits(c.volume))
        }
    }

    private companion object {
        const val SEED = 20261213
        const val DRAG_SLOP = 8f
        val DOCKS = SplitKeyboard.Dock.entries.map { it.name } + "-"
    }
}
