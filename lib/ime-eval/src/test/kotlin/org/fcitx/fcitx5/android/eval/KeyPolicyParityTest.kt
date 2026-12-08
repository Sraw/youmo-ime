/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.hardware.HardwareKeys
import org.fcitx.fcitx5.android.input.hardware.HardwareShortcuts
import org.fcitx.fcitx5.android.input.hardware.TakenKey
import org.fcitx.fcitx5.android.input.keyboard.AddressKeys
import org.fcitx.fcitx5.android.input.keyboard.AutoCaps
import org.fcitx.fcitx5.android.input.keyboard.FieldPad
import org.fcitx.fcitx5.android.input.keyboard.FieldTrack
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyboardNames
import org.fcitx.fcitx5.android.input.keyboard.LayoutSwitchPolicy.Target
import org.fcitx.fcitx5.android.input.keyboard.LettersLayout
import org.fcitx.fcitx5.android.input.keyboard.MultiTap
import org.fcitx.fcitx5.android.input.keyboard.NineKeyShift
import org.fcitx.fcitx5.android.input.keyboard.NumberPad
import org.fcitx.fcitx5.android.input.keyboard.PanelLayouts
import org.fcitx.fcitx5.android.input.keyboard.PanelLayouts.Panel
import org.fcitx.fcitx5.android.input.keyboard.PendingInputPolicy
import org.fcitx.fcitx5.android.input.keyboard.ShiftSeparator
import org.fcitx.fcitx5.android.input.keyboard.StickyNumbers
import org.fcitx.fcitx5.android.input.keyboard.semicolonKey
import org.fcitx.fcitx5.android.input.voice.VoiceCommit
import org.junit.Test
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.startCoroutine

/**
 * The Rust board crate's golden files for which keyboard shows and what its keys mean in a field: half-typed input,
 * switches, the number keyboard that stays, 连按 and Shift, each input method's keyboards, and a hardware keyboard's
 * shortcuts, whose jobs run late.
 * contract: read by lib/engine-rs/board/tests/key_policy_parity.rs, which has the same state and answers.
 */
class KeyPolicyParityTest : ChoiceParity(SEED) {
    @Test
    fun kotlinKeyPoliciesAsTheGoldenFilesSay() {
        val small = smallCases()
        check("key-policies", small.iterator()::next, ::policy, cases = small.size)
        check("layout-switch", afresh(::switchCase), ::switched, cases = 5000)
        check("sticky-numbers", afresh { listOf(fieldLine()) }, ::stayed, cases = 6000)
        check("nine-typing", afresh { listOf(nineLine()) }, ::nine, cases = 4000)
        check("panel-layouts", ::panelCase, ::panels, cases = 1500)
        check("im-keyboards", ::keyboardsCase, ::keyboards, cases = 4000)
        check("hardware-keys", afresh { listOf(hardwareLine()) }, ::hardware, cases = 12_000)
    }

    private fun afresh(case: () -> List<String>): () -> List<String> {
        var begun = false
        return { if (begun) case() else listOf("afresh").also { begun = true } }
    }

    /** A script's first line: each is run more than once. */
    private fun startAfresh(): List<Any?> {
        pad = FieldPad()
        letters = LettersLayout(KEYBOARDS, "Text", "Symbol")
        sticky = StickyNumbers()
        track = FieldTrack()
        taps = MultiTap(0)
        shift = NineKeyShift()
        autoCaps = AutoCaps()
        clock = 0
        keys = hardwareKeys()
        taken = TakenKey()
        posted.clear()
        applies = true to true
        enabled = emptyList()
        host.current = InputMethodCatalog.PINYIN
        return listOf("")
    }

    // every case there is, or every sort of one
    private fun smallCases(): List<List<String>> {
        val bits = listOf("0", "1")
        fun of(op: String, vararg of: List<String>) = of.fold(listOf(listOf(op))) { made, each -> made.flatMap { m -> each.map { m + it } } }
        return of("resolve", listOf("zh_CN", "zh", "en", "", "z", "ZH", "ja_zh"), bits, bits) +
            of("as-is", KEYS, bits, bits) +
            of("separator", IMS, IMS, bits) +
            of("semicolon", IMS, SCHEMES.keys.toList()) +
            of("address", bits, bits) +
            of("spells", bits, bits, bits, bits, bits) +
            of("name", NAMES + "Text|", listOf("a@1", "a@2", "b@1", "a", "a@b@1", "", "@")) +
            of("pad", listOf("null") + NumberKind.entries.map { it.name })
    }

    private fun policy(f: List<String>): List<Any?> {
        fun b(i: Int) = f[i] == "1"
        return when (f[0]) {
            "resolve" -> listOf(PendingInputPolicy.resolve(f[1], b(2), b(3)))
            "as-is" -> listOf(PendingInputPolicy.typesAsIs(f[1], b(2)) { b(3) })
            "separator" -> listOf(ShiftSeparator.on(f[1], f[2], b(3)), ShiftSeparator.TYPED)
            "semicolon" -> listOf(semicolonKey(f[1], SCHEMES.getValue(f[2])))
            "address" -> listOf(AddressKeys.of(EditorTraits(isUri = b(1), isEmail = b(2))))
            "spells" -> listOf(ImKeyboards.spellsWords(b(1), b(2), b(3), b(4), b(5)))
            "name" -> listOf(KeyboardNames.base(f[1]), KeyboardNames.custom(f[1]), KeyboardNames.sameLayout(f[1], f[2]), KeyboardNames.stale(f[1], f[2]), NumberPad.shownBy(f[1]))
            else -> listOf(NumberPad.of(NumberKind.entries.find { it.name == f[1] })?.let { "${it.id} ${it.list} ${it.layout}" }, NumberPad.layouts)
        }
    }

    private var pad = FieldPad()
    private var letters = LettersLayout(KEYBOARDS, "Text", "Symbol")

    private fun switchCase() = when (random.nextInt(8)) {
        0 -> listOf("field", "${one()}")
        1 -> listOf("numbers", if (one() == 0) "" else choice())
        2, 3 -> listOf("im", pick(listOf("Text", "T9", "T9", "Pinyin14", "T9|a@1")), pick(NAMES))
        4 -> listOf("shown", pick(NAMES), pick(NAMES))
        else -> listOf("switch", pick(REQUESTED), pick(REQUESTED), pick(NAMES), "${one()}")
    }

    private fun said(t: Target) = when (t) {
        is Target.Keyboard -> t.name
        else -> "-$t"
    }

    private fun switched(f: List<String>): List<Any?> {
        when (f[0]) {
            "afresh" -> return startAfresh()
            "field" -> pad.field = if (f[1] == "1") NumberPad.FULL else null
            "numbers" -> pad.numbers = f[1].ifEmpty { null }?.let(::custom)
            "im" -> return listOf(letters.inputMethodChanged(f[1], f[2]), letters.letters)
            "shown" -> return listOf(said(pad.shown(Target.Keyboard(f[1]), f[2])), said(pad.shown(Target.Unchanged, f[2])), pad.known(f[2]))
            else -> {
                val outcome = letters.switchTo(f[1], f[2], pad.known(f[3]), f[4] == "1")
                return listOf(said(outcome.target), outcome.remember, said(pad.shown(outcome.target, f[3])))
            }
        }
        return listOf("")
    }

    private var sticky = StickyNumbers()
    private var track = FieldTrack()

    private fun fieldLine() = when (random.nextInt(12)) {
        in 0..5 -> {
            val pkg = pick(listOf("a", "a", "a", "a", "a", "b", "null"))
            // mostly an app's same few fields
            val field = "$pkg ${pick(listOf(-1, 0, 7, 7, 8))} ${pick(listOf(1, 1, 1, 2))} ${pick(listOf("null", "null", "n"))} ${pick(listOf("null", "null", "h"))}"
            "start ${pick(listOf(0, 1, 1))} ${pick(listOf(0, 0, 0, 1))} $field ${pick(listOf(0, 0, 0, 1))} ${one()}"
        }
        in 6..8 -> "shown ${one()} ${one()}"
        9 -> "hidden"
        else -> "lock"
    }

    private fun stayed(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        fun b(i: Int) = op[i] == "1"
        if (op[0] == "afresh") return startAfresh()
        fun s(i: Int) = op[i].takeIf { it != "null" }
        var kept: Any? = null
        when (op[0]) {
            "start" -> {
                val field = VoiceCommit.Field(s(3), op[4].toInt(), op[5].toInt(), s(6), s(7))
                kept = "${sticky.fieldStarted(b(1), NumberKind.PHONE.takeIf { b(2) }, field, b(8), b(9))} ${track.started(field, b(8), b(9))}"
            }
            "shown" -> sticky.shown(b(1), b(2))
            "hidden" -> sticky.hidden()
            else -> sticky.toggleLock()
        }
        return listOf(kept, sticky.mode, sticky.locked)
    }

    private var taps = MultiTap(0)
    private var shift = NineKeyShift()
    private var autoCaps = AutoCaps()

    private fun nineLine() = when (random.nextInt(46)) {
        0 -> "new ${pick(listOf(0, 300, 300, 300))}"
        in 1..3 -> "reset"
        in 4..19 -> "${pick(listOf("press", "press", "peek"))} ${pick(listOf("1 ,。?!", "4 ghi", "4 ghi", "4 ghi", "5 j", "6 "))} ${pick(listOf(-1, 0, 50, 100, 299, 300, 301))}"
        in 20..24 -> "shift ${pick(listOf(0, 0, 1))}"
        in 25..31 -> "auto ${one()}"
        in 32..38 -> "typed"
        39 -> "attached"
        else -> pick(listOf("caps NONE 1", "caps NONE 1", "caps NONE 0", "caps ONCE 0", "caps ONCE 0", "caps ONCE 1", "caps LOCK 0", "changed"))
    }

    // the touches' clock, each press as long after the last one as its line says
    private var clock = 0L

    private fun nine(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        if (op[0] == "afresh") return startAfresh()
        val answer: Any? = when (op[0]) {
            "new" -> MultiTap(op[1].toLong()).also { taps = it }.typed
            "reset" -> taps.reset()
            "press" -> {
                clock += op[3].toLong()
                taps.press(op[1][0], op[2], clock).also {
                    if (taps.marks.isEmpty()) taps.marks = mapOf(op[1] to op[2])
                    taps.typed += it ?: op[1]
                }
            }
            "peek" -> taps.peek(op[1][0], op[2], clock + op[3].toLong())
            "shift" -> shift.pressed(op[1] == "1")
            "auto" -> shift.auto(op[1] == "1")
            "typed" -> shift.typed()
            "caps" -> autoCaps.next(AutoCaps.Caps.valueOf(op[1]), op[2] == "1")
            "changed" -> autoCaps.changed()
            else -> shift.reset()
        }
        return listOf(if (answer == Unit) "" else answer, taps.typed, taps.marks.values.joinToString(), shift.caps, shift.upper)
    }

    private fun panelCase() = listOf(pick(listOf("null") + FAMILIES), pick(IDS), pick(IDS + ""), pick(IDS + ""), "${one()}", if (one() == 0) "" else choice()) +
        List(random.nextInt(4)) { "${pick(IDS)} ${pick(listOf("null", "NUMBER", "SYMBOLS"))}" }.joinToString(",")

    private fun panels(f: List<String>): List<Any?> {
        val both = listOf(Panel.NUMBER to f[2], Panel.SYMBOLS to f[3])
        val chosen = (if (f[4] == "1") both.reversed() else both.drop(f[3].length % 2)).toMap()
        val custom = f[5].ifEmpty { null }?.let(::custom)
        val listed = f[6].split(',').filter(String::isNotEmpty).associate { it.split(' ').let { (id, panel) -> id to Panel.entries.find { p -> p.name == panel } } }
        return listOf(Panel.of(f[0]), PanelLayouts.usedBy(chosen, f[1]).joinToString(), PanelLayouts.listedUnder(f[0].takeIf { it != "null" }, f[1], chosen), PanelLayouts.draws(custom, NumberPad.FULL)) +
            Panel.entries.flatMap { listOf(PanelLayouts.drawn(it, custom)?.id, PanelLayouts.unread(it, f[2], custom), PanelLayouts.missing(it, chosen, listed)) }
    }

    /** An input method, a scheme, a password?, what the four chose, their layouts, one being looked at, then the layouts there are. */
    private fun keyboardsCase() =
        listOf(pick(IMS), pick(SCHEMES.keys.toList()), "${one()}") + chose() + choice() + IDS.filter { random.nextInt(5) > 0 }.map(::choice)

    private fun keyboards(f: List<String>): List<Any?> {
        val (im, name) = f
        val scheme = SCHEMES.getValue(name)
        val password = f[2] == "1"
        val kinds = f[3].split(' ').map(ImKeyboard::valueOf)
        val look = custom(f[5])
        val all = f.drop(6).map(::custom)
        val chosen = chosen(f[3], f[4], all)
        val shown = ImKeyboards.shown(im, chosen, scheme, password)
        val typed = ImKeyboards.typedWith(im, chosen, scheme)
        fun slots(m: Map<String, ImKeyboard>) = m.entries.joinToString { "${it.key}=${it.value}" }
        return listOf(
            ImKeyboards.slot(im),
            chosen.of(im),
            chosen.layoutOf(im),
            ImKeyboards.choices(im, scheme).joinToString(),
            ImKeyboards.customs(im, scheme, all).joinToString { it.id },
            ImKeyboards.offers(im, scheme, all),
            ImKeyboards.groupedAs(look),
            ImKeyboards.baseOf(look),
            ImKeyboards.effective(im, kinds[0], scheme, look),
            ImKeyboards.effective(im, kinds[1], scheme),
            ImKeyboards.fallback(im, kinds[0], scheme, look),
            ImKeyboards.fallback(im, kinds[1], scheme),
            slots(ImKeyboards.afterDelete(chosen, look.id, look, scheme)),
            slots(ImKeyboards.afterReplace(chosen, look.id, look, scheme)),
            ImKeyboards.usedBy(chosen, look.id).joinToString(),
            ImKeyboards.inUse(chosen, scheme).joinToString { it.id },
            ImKeyboards.usableBy(look, scheme).joinToString(),
            ImKeyboards.SLOTS.joinToString { "${ImKeyboards.ticked(chosen, it, look, password, scheme)}" },
            "${shown.layout} ${shown.custom?.id}",
            ImKeyboards.layoutOf(im, chosen, scheme, password),
            "${typed.layout} ${typed.scheme != null} ${typed.groups?.joinToString("/")}",
        )
    }

    private val posted = ArrayDeque<suspend HardwareKeys.Host.() -> Unit>()
    private var applies = true to true
    private var enabled = listOf<String>()
    private var activated: String? = null
    private val host = object : HardwareKeys.Host {
        override var current = InputMethodCatalog.PINYIN
        override suspend fun enabled() = this@KeyPolicyParityTest.enabled
        override suspend fun activate(to: String, from: String, shortcut: HardwareShortcuts.Action) {
            activated = "$shortcut $from $to"
            current = to
        }
    }

    private fun hardwareKeys() = HardwareKeys(object : HardwareKeys.Port {
        override val shortcutsOn get() = applies.first
        override val inTextField get() = applies.second
        override fun post(job: suspend HardwareKeys.Host.() -> Unit) {
            posted += job
        }
    })

    private var keys = hardwareKeys()
    private var taken = TakenKey()

    private val script = ArrayDeque<String>()

    private fun hardwareLine(): String {
        if (script.isEmpty()) hardwareScript()
        return script.removeFirst()
    }

    // a tap as fingers make it, jobs run now and then, or anything at all
    private fun hardwareScript() {
        val key = pick(listOf("SHIFT", "SHIFT", "CTRL"))
        val held = if (key == "SHIFT") "1 0" else "0 1"
        val gap = pick(listOf(40, 125, 249, 250, 251))
        when (random.nextInt(18)) {
            in 0..2 -> script += listOf("down $key 0 0 0 0 10", "up $key $gap")
            in 3..5 -> {
                val other = if (key == "SHIFT") "CTRL" else "SHIFT"
                script += "down $other 0 0 0 0 10"
                repeat(random.nextInt(1, 4)) { script += listOf("down $key $held 0 0 10", "up $key ${pick(listOf(40, gap))}") }
                script += "up $other 10"
            }
            in 6..7 -> script += listOf("down SPACE 1 0 0 0 10", "down SPACE 1 0 0 1 50", "up SPACE 10")
            8 -> script += "applies ${pick(listOf("1 1", "1 1", "1 1", "1 0", "0 1"))}"
            9 -> script += "enabled ${IMS.filter { one() == 0 }.shuffled(random).joinToString(" ")}".trim()
            10 -> script += listOf("im ${pick(IMS)}", pick(listOf("run", "field")))
            11 -> script += "take ${random.nextInt(3)} ${pick(listOf(0, 0, 1))} ${one()}"
            12 -> script += "release ${random.nextInt(3)}"
            in 13..14 -> repeat(6) {
                script += if (one() == 0) "down ${pick(HARDWARE)} ${one()} ${one()} ${pick(listOf(0, 0, 0, 1))} ${pick(listOf(0, 0, 1))} 10" else "up ${pick(HARDWARE)} ${pick(listOf(10, 10, 300))}"
            }
            15 -> script += pick(HELD)
            16 -> script += pick(listOf("afresh", "im ${InputMethodCatalog.ENGLISH}", "enabled ${InputMethodCatalog.PINYIN} ${InputMethodCatalog.ENGLISH}"))
            else -> script += pick(listOf("run", "run", "run", "field", "current ${pick(IMS)}"))
        }
        // anything may come in between
        if (random.nextInt(6) == 0) script.add(random.nextInt(script.size + 1), "down ${pick(HARDWARE)} 0 0 0 ${one()} 5")
        if (random.nextInt(6) == 0) {
            script.add(random.nextInt(script.size + 1), "applies 0 1")
            script += "applies 1 1"
        }
        if (one() == 0) script += "run"
    }

    private fun hardware(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        fun b(i: Int) = op[i] == "1"
        if (op[0] == "afresh") return startAfresh()
        activated = null
        val answer: Any? = when (op[0]) {
            "down" -> {
                clock += op[6].toLong()
                keys.down(HardwareShortcuts.Key.valueOf(op[1]), b(2), b(3), b(4), b(5), clock)
            }
            "up" -> {
                clock += op[2].toLong()
                keys.up(HardwareShortcuts.Key.valueOf(op[1]), clock)
            }
            "take" -> taken.down(op[1].toInt(), b(2)) { b(3) }
            "release" -> taken.up(op[1].toInt())
            else -> {
                when (op[0]) {
                    "applies" -> applies = b(1) to b(2)
                    "enabled" -> enabled = op.drop(1)
                    "current" -> host.current = op[1]
                    "im" -> {
                        host.current = op[1]
                        keys.inputMethodChanged(op[1])
                    }
                    "field" -> keys.fieldStarted()
                    // the fake host never suspends
                    else -> posted.removeFirstOrNull()?.startCoroutine(host, Continuation(EmptyCoroutineContext) { it.getOrThrow() })
                }
                ""
            }
        }
        return listOf(answer, posted.size, activated)
    }

    private companion object {
        const val SEED = 20261208
        val KEYS = listOf("", "a", "Z", "é", "中", "𠀀", "ª", "ʰ", "1", "１", "_", "@", "。", "——", ".com", " ", "\u3000", "\u00A0", "\u2007", "\u202F", "\u2003", "\u2028", "\u2029", "\t", "\n", "\u007F", "\u0085", "\u200B", "\uF8DA", "\uE000", "\u0301", "Ⅷ", "😀", "👍🏽", "\uDB80\uDC00")
        val KEYBOARDS = setOf("Text", "Number", "Editing")
        val REQUESTED = listOf("", "", "Text", "Number", "Symbol", "Editing")
        val NAMES = listOf("Text", "Number", "T9", "Pinyin14", "Editing", "Symbol", "Number|a@1", "Number|b@0", "T9|a@1", "Text|a@b@1", "Text|a")

        /** Keys down across a field they are not for, or while another key or a slow press comes between. */
        val HELD = listOf(
            listOf("applies 1 1", "down SHIFT 0 0 0 0 9", "applies 1 0", "down OTHER 0 1 0 0 9", "applies 1 1", "up SHIFT 9"),
            listOf("afresh", "down SPACE 1 0 0 0 9", "applies 0 1", "down SPACE 0 0 0 0 9", "applies 1 1", "up SPACE 9"),
        ) + listOf("up OTHER 300", "up SPACE 300", "up SHIFT 300").map { slow ->
            listOf("applies 1 1", "down CTRL 0 0 0 0 9", "down SHIFT 1 0 0 0 9", slow, "up SHIFT 300", "down SHIFT 1 0 0 0 9", "up SHIFT 9")
        }
        val HARDWARE = HardwareShortcuts.Key.entries.map { it.name }
    }
}
