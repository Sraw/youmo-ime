/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.bar.CalculationOffer
import org.fcitx.fcitx5.android.input.bar.ClipboardHint
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.BooleanKey.ExpandedCandidatesEmpty
import org.fcitx.fcitx5.android.input.bar.HideSwipe
import org.fcitx.fcitx5.android.input.bar.IdleBar
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.BooleanKey.CandidateEmpty
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.BooleanKey.PreeditEmpty
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.WordHint
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeyHoldClock
import org.junit.Test
import java.math.BigDecimal
import java.math.MathContext

/**
 * The Rust board crate's golden files for what the bar shows: its states, the idle bar, the toolbar, ⌄'s swipes and the
 * calculator.
 * contract: read by lib/engine-rs/board/tests/bar_rules_parity.rs, which has the same state and answers.
 */
class BarParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinBarAsTheGoldenFilesSay() {
        check("bar-state", { listOf(if (started) pick(STATE_OPS) else "new".also { started = true }) }, ::state, cases = 2000)
        val all = (0..255).iterator()
        check("idle-policy", { listOf(all.next().toString(2).padStart(8, '0')) }, ::policy, cases = 256)
        check("idle-bar", { listOf(idleLine()) }, ::idled, cases = 8000)
        check("hide-swipe", ::swipeCase, ::swiped, cases = 4000)
        check("clipboard-hint", { listOf(pick(CLIPS).repeat(1 + random.nextInt(30)), "${pick(listOf(0, 29_999, 30_000, -5))}") }, ::hint, cases = 300)
        check("toolbar", ::toolbarCase, ::toolbar, cases = 1000)
        val icons = (ToolbarButton.entries.map { it.key } + BarIcons.ENGINE_ICONS + listOf("fcitx-none", "BAR", "PANELS", "MENU")).iterator()
        check("bar-icons", { listOf(icons.next()) }, ::icon, cases = ToolbarButton.entries.size + BarIcons.ENGINE_ICONS.size + 4)
        check("word-hint", { listOf(pick(IMS), pick(CAPABILITIES), pick(listOf("null", "True", "False", "x"))) }, ::wordHint, cases = 300)
        check("calculation", { listOf(sumText(), "${random.nextInt(8) / 7}") }, ::worked, cases = 20_000)
        check("calculation-offer", ::offerCase, ::offered, cases = 1000)
        check("decimal", { listOf(decimalLine()) }, ::decimal, cases = 8000)
    }

    private fun one() = random.nextInt(2)

    private var told: String? = null
    private var bar = KawaiiBarStateMachine.new { told = "$it" }
    private var expand = ExpandButtonStateMachine.new { told = "$it" }

    // a script's first line is `new`: it runs twice while recorded
    private var started = false

    private fun state(f: List<String>): List<Any?> {
        told = null
        val empty = f[0].endsWith("1")
        when (f[0].substringBefore(' ')) {
            "new" -> {
                bar = KawaiiBarStateMachine.new { told = "$it" }
                expand = ExpandButtonStateMachine.new { told = "$it" }
            }
            "preedit" -> bar.push(KawaiiBarStateMachine.TransitionEvent.PreeditUpdated, PreeditEmpty to empty)
            "candidates" -> bar.push(KawaiiBarStateMachine.TransitionEvent.CandidatesUpdated, CandidateEmpty to empty)
            "opened" -> bar.push(KawaiiBarStateMachine.TransitionEvent.ExtendedWindowAttached)
            "closed" -> bar.push(KawaiiBarStateMachine.TransitionEvent.WindowDetached)
            "updated" -> expand.push(ExpandButtonStateMachine.TransitionEvent.ExpandedCandidatesUpdated, ExpandedCandidatesEmpty to empty)
            "attached" -> expand.push(ExpandButtonStateMachine.TransitionEvent.ExpandedCandidatesAttached)
            else -> expand.push(ExpandButtonStateMachine.TransitionEvent.ExpandedCandidatesDetached, ExpandedCandidatesEmpty to empty)
        }
        return listOf(told, bar.currentState, expand.currentState)
    }

    private fun policy(f: List<String>): List<Any?> {
        val b = f[0].map { it == '1' }
        return listOf(IdleUiPolicy.decide(IdleUiPolicy.Inputs(b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7])))
    }

    private var clock = 0L

    private fun idleLine(): String {
        if (clock == 0L) return "new".also { clock = 1 }
        clock += pick(listOf(0, 1, 500, 29_999))
        return when (random.nextInt(26)) {
            0 -> "new"
            in 1..8 -> "menu $clock"
            in 9..11 -> "copied $clock ${if (random.nextInt(4) == 0) 1 else 0}"
            12 -> "clip"
            in 13..15 -> "field ${one()}"
            16 -> "layout ${one()}"
            17 -> "remade"
            in 18..19 -> "row ${one()}"
            in 20..21 -> "inline ${one()}"
            22 -> "offer 5"
            23 -> "dropped"
            else -> "cursor ${pick(listOf("5 5", "4 4", "6 6", "4 5"))}"
        } + if (random.nextInt(12) == 0) " !" else ""
    }

    private var idle = IdleBar()

    // `!`: no decision follows, as where the platform has another change first
    private fun idled(f: List<String>): List<Any?> {
        val op = f[0].removeSuffix(" !").split(' ')
        fun on() = op[1] == "1"
        var answer: Any? = ""
        when (op[0]) {
            "new" -> idle = IdleBar()
            "menu" -> answer = idle.menuTapped(op[1].toLong())
            "copied" -> idle.copied(op[2] == "1", op[1].toLong())
            "clip" -> idle.dropClip()
            "field" -> idle.fieldStarted(on())
            "layout" -> idle.layoutSwitched(on())
            "remade" -> idle.keyboardsRemade()
            "row" -> idle.askNumberRow(on())
            "inline" -> idle.inlineSuggestions(on())
            "offer" -> idle.offer(Calculation.Worked("3", "1+2="), op[1].toInt())
            "dropped" -> answer = idle.dropCalculation()
            else -> answer = idle.cursorMoved(op[1].toInt(), op[2].toInt())
        }
        val decided = if (op[0] == "menu" || f[0].endsWith("!")) "" else idle.decide(moreOnly = f[0].length % 7 == 0)
        return listOf(answer, decided, idle.shown, idle.wakeAt.takeIf { it != KeyHoldClock.NEVER }, idle.calculation != null, idle.offersNumberRow)
    }

    private fun swipeCase() = listOf(
        pick(listOf("Down", "Move", "Move", "Up", "Up", "Up")),
        "${if (random.nextInt(8) == 0) 1 else 0}${if (random.nextInt(4) == 0) 0 else 1}${one()}",
        "${pick(SWIPED)} ${pick(SWIPED)}",
        "${random.nextInt(-3, 4)} ${random.nextInt(-3, 4)}",
        "${pick(listOf(81, 80, 120))} ${pick(listOf(80, 97))} ${pick(THRESHOLDS)} ${pick(THRESHOLDS)}",
    )

    private fun swiped(f: List<String>): List<Any?> {
        val (x, y) = f[2].split(' ').map(String::toFloat)
        val (totalX, totalY) = f[3].split(' ').map(String::toInt)
        val (width, height) = f[4].split(' ').map(String::toFloat)
        val (thresholdX, thresholdY) = f[4].split(' ').drop(2).map(String::toFloat)
        val e = KeyGesture.Event(KeyGesture.GestureType.valueOf(f[0]), false, x, y, 0, 0, totalX, totalY, cancelled = f[1][0] == '1')
        val a = HideSwipe.of(e, HideSwipe.Button(width.toInt(), height.toInt(), thresholdX, thresholdY), f[1][1] == '1', f[1][2] == '1')
        // an angle as its bits: the two print floats apart
        return listOf(a.does, a.turn?.let { (it + 0f).toRawBits() }, HideSwipe.hides(e))
    }

    private fun hint(f: List<String>): List<Any?> =
        listOf(ClipboardHint.preview(f[0], masked = false), ClipboardHint.preview(f[0], masked = true), ClipboardHint.recent(1000, 1000 + f[1].toLong()))

    private fun toolbarCase(): List<String> {
        val keys = ToolbarButton.entries.map { it.key }
        val tokens = keys.shuffled(random).take(random.nextInt(keys.size + 1)).map { if (one() == 1) "-$it" else it } +
            List(random.nextInt(3)) { "|" } + List(random.nextInt(3)) { pick(keys + listOf("", "-", "--undo", "-|", "gone", "handwriting", "-handwriting", " undo")) }
        val raw = if (random.nextInt(20) == 0) ToolbarConfig.DEFAULT.serialize() else tokens.shuffled(random).joinToString(",")
        return listOf(raw, List(9) { if (random.nextInt(3) == 0) 0 else 1 }.joinToString(""), "${pick(ROWS)} ${pick(listOf(100, 101, 132, 0))} ${random.nextInt(4)}")
    }

    private fun toolbar(f: List<String>): List<Any?> {
        val config = ToolbarConfig.parse(f[0])
        val b = f[1].map { it == '1' }
        val layout = config.layout(ToolbarConfig.Situation(b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8]))
        val (row, preferred, reserved) = f[2].split(' ').map(String::toInt)
        val slots = layout.slots(row, preferred, reserved)
        fun told(all: Collection<ToolbarButton>) = all.joinToString(" ") { it.key }
        return listOf(
            config.serialize(), told(layout.toolbar), told(layout.pinned), told(layout.unavailable), layout.moreOnly,
            slots.count, slots.cellPx, told(slots.toolbar), told(slots.overflow),
            config.withHandwritingPinned().serialize(), config.withHandwritingOffered().serialize(),
            ToolbarConfig.handwritingNeverOffered(f[0], firstLook = false), ToolbarConfig.handwritingNeverOffered(f[0], firstLook = true),
        )
    }

    private fun icon(f: List<String>): List<Any?> {
        val button = ToolbarButton.ofKey(f[0])
        val icons = when {
            button != null -> listOf(BarIcons.of(button), BarIcons.of(button, true), BarIcons.of(button, false))
            f[0] == "BAR" -> BarIcons.BAR
            f[0] == "PANELS" -> BarIcons.PANELS
            f[0] == "MENU" -> listOf(BarIcons.menu(false), BarIcons.menu(true))
            else -> listOfNotNull(BarIcons.engine(f[0]))
        }
        return listOf(icons.joinToString(" ") { "${it.name}:${it.fallback}" })
    }

    private fun wordHint(f: List<String>): List<Any?> {
        val options = f[2].takeIf { it != "null" }?.let { mapOf(EngineSettings.ENGLISH_SUGGEST to it) }
        return listOf(WordHint.offered(f[0], f[1].toLong()), WordHint.on(options), WordHint.flipped(options).values.single())
    }

    private fun digits(n: Int) = List(n) { random.nextInt(10) }.joinToString("")

    private fun number(): String = when (random.nextInt(24)) {
        in 0..9 -> "${random.nextInt(1, 100)}"
        in 10..12 -> "${random.nextInt(100)}.${digits(1 + random.nextInt(4))}"
        13 -> pick(listOf("0", "0.0", "0.000", "00", "0.${"0".repeat(random.nextInt(40))}"))
        14 -> "0.${"0".repeat(random.nextInt(12))}${digits(3)}"
        15 -> "${random.nextInt(1, 10)}${"0".repeat(random.nextInt(40))}"
        // past the 16 shown and the 34 and 38 worked with, ties among them
        16 -> digits(14 + random.nextInt(30))
        17 -> "${digits(random.nextInt(20))}.${digits(20 + random.nextInt(24))}"
        18 -> digits(pick(listOf(15, 33, 34))) + pick(listOf("5", "50", "500", "51", "49"))
        19 -> "9".repeat(pick(listOf(16, 17, 33, 34, 35, 38, 39)))
        20 -> pick(listOf("1,000", "12,345.6", "1,2", "1,0000", ",100", "1,000,000", "1.5,000", "1.2.3"))
        21 -> pick(listOf("5.", ".5", ".", ".25", "1.."))
        22 -> "1${"0".repeat(random.nextInt(33))}1"
        else -> if (random.nextInt(12) == 0) digits(200 + random.nextInt(300)) else digits(5)
    }

    private fun exponent() = pick(listOf("2", "3", "0", "-1", "-2", "7", "10", "16", "33", "63", "99", "100", "511", "512", "998", "999", "-999", "1000", "0.5", "2.0", "-3.00", "(1-1)", "(9^99-9^99)", "(0.5*4)", "1${"0".repeat(20)}", "300%", "-"))

    private fun term(depth: Int): String = when (random.nextInt(if (depth == 0) 9 else 14)) {
        in 0..6 -> number()
        7 -> number() + "%".repeat(1 + random.nextInt(3))
        8 -> "-" + number()
        in 9..10 -> "${if (one() == 0) number() else "(${sum(depth - 1)})"}^${exponent()}"
        11 -> sum(depth - 1).let { "($it)-($it)" }.let { if (one() == 0) "($it)" else it }
        else -> "(${sum(depth - 1)})" + pick(listOf("", "", "%"))
    }

    private fun sum(depth: Int): String =
        (1..random.nextInt(4)).fold(term(depth)) { s, _ -> s + pick(OPERATORS) + term(depth) }

    private fun sumText(): String {
        var s = sum(3)
        if (random.nextInt(4) == 0) s = s.map { WIDE[it]?.let { w -> if (one() == 0) it.toString() else pick(w) } ?: "$it" }.joinToString("")
        if (random.nextInt(12) == 0) random.nextInt(s.length + 1).let { s = s.take(it) + pick(STRAY) + s.drop(it) }
        if (random.nextInt(16) == 0) random.nextInt(s.length).let { s = s.removeRange(it, it + 1) }
        return pick(LEADS) + s + pick(ENDS)
    }

    private fun worked(f: List<String>): List<Any?> = Calculation.of(f[0], cut = f[1] == "1").let { listOf(it?.result, it?.sum) }

    private fun offerCase() = listOf(
        "${random.nextInt(9) / 8}${random.nextInt(9) / 8}", "${pick(listOf(4, 5, 6, 9))}", pick(listOf("1+2=", "11+2=", "a1+2=", "x")),
        List(1 + random.nextInt(5)) { pick(listOf("5 5", "4 4", "3 3", "6 6", "4 5", "5 6")) }.joinToString(","), pick(listOf("1+2=", "1+2", "null")),
    )

    private fun offered(f: List<String>): List<Any?> {
        val read = CalculationOffer.read(f[0][0] == '1', f[0][1] == '1', f[1].toInt()) { f[2].takeLast(it) }
        val offer = CalculationOffer(read ?: Calculation.Worked("3", "1+2="), 5)
        val keeps = f[3].split(',').map { it.split(' ').map(String::toInt) }.map { (start, end) -> offer.keeps(start, end) }
        return listOf(read?.result, keeps.joinToString(" "), offer.stillThere(f[4].takeIf { it != "null" }))
    }

    private var steps = 0

    private fun plain(): String = number().let { if (it.toBigDecimalOrNull() == null) "7" else it }

    // the calculator's steps one by one, to the last digit: it shows 16 of 34. Ties: an odd number of 34 digits halved
    private fun decimalLine(): String {
        if (steps == 0) {
            steps = 1 + random.nextInt(5)
            return "new ${if (random.nextInt(3) == 0) "${random.nextInt(1, 10)}${digits(33)}${pick(listOf("1", "3", "5", "50"))}" else plain()}"
        }
        steps--
        return when (random.nextInt(12)) {
            in 0..1 -> "add ${plain()}"
            in 2..3 -> "subtract ${plain()}"
            in 4..5 -> "multiply ${plain()}"
            in 6..8 -> "divide ${if (one() == 0) pick(listOf("2", "4", "8", "20", "0.5", "3", "7.0")) else plain()}"
            9 -> "power ${pick(listOf(0, 1, 2, 3, 9, 10, 77, 100, 999))}"
            10 -> "percent"
            else -> pick(listOf("negate", "none"))
        }
    }

    private var value = BigDecimal.ONE

    private fun decimal(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        fun by() = BigDecimal(op[1])
        val to = MathContext.DECIMAL128
        value = when (op[0]) {
            "new" -> by()
            "add" -> value.add(by(), to)
            "subtract" -> value.subtract(by(), to)
            "multiply" -> value.multiply(by(), to)
            "divide" -> if (by().signum() == 0) value else value.divide(by(), to)
            "power" -> value.pow(op[1].toInt(), to)
            "percent" -> value.movePointLeft(2)
            "negate" -> value.negate()
            // a zero with the number's scale
            else -> value.subtract(value, to)
        }
        // a power's power is out of the calculator's range
        if (value.precision() - value.scale() !in -6000..6000) value = BigDecimal.ONE
        return listOf("${value.unscaledValue()}/${value.scale()}")
    }

    private companion object {
        const val SEED = 20261208

        val STATE_OPS = listOf("preedit", "candidates", "candidates", "updated", "updated", "detached").flatMap { listOf("$it 0", "$it 1") } + listOf("opened", "closed", "attached", "attached")
        val SWIPED = listOf("-60.5", "-20", "0", "12.25", "39", "40", "40.5", "41", "48.5", "55", "81", "100.75", "140", "199.5", "200")
        val THRESHOLDS = listOf("100", "40", "159.5")
        val CLIPS = listOf("a", "复制", "😀", "a😀", "👨‍👩‍👧b", "字 ")
        val ROWS = listOf(0, 320, 700, 1080, 1079, 2400)
        val IMS = listOf(InputMethodCatalog.ENGLISH, InputMethodCatalog.ENGLISH, InputMethodCatalog.PINYIN)
        val CAPABILITIES = listOf(0L, 0L, 1L shl 3, 1L shl 7, 1L shl 12, 1L shl 17, 1L shl 1, 1L shl 36, (1L shl 17) or 2).map { "$it" }
        val OPERATORS = listOf("+", "-", "*", "/", "/", " + ", "--", "*-", "+-")
        val WIDE = mapOf(
            '*' to listOf("×", "x", "X", "＊", "·"), '/' to listOf("÷", "／"), '+' to listOf("＋"), '-' to listOf("－", "−"), '(' to listOf("（"),
            ')' to listOf("）"), '.' to listOf("．"), ',' to listOf("，"), '%' to listOf("％"), '1' to listOf("１"), '0' to listOf("０"), '9' to listOf("９"),
        )
        val STRAY = listOf(" ", "  ", "a", "字", ".", "(", ")", "+", "=", ",", "^", "%", "😀", "8", "/0")
        val LEADS = List(8) { "" } + listOf("价格", "x", "+", "a ", "1 ", "2", "3)", "😀", " ", "*", "1/0+")
        val ENDS = List(14) { "=" } + listOf("＝", " =", "", "= ")
    }
}
