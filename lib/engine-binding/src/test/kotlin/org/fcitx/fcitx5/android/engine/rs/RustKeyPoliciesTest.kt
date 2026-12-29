/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.host.Capability
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.keyboard.AutoCaps
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.NumberPad
import org.fcitx.fcitx5.android.input.voice.VoiceCommit
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import kotlin.random.Random

/** policy_door.rs's doors; the rules themselves are held by the golden files of their crates' own tests. */
class RustKeyPoliciesTest {
    @get:Rule
    val t = Told()

    private val random = Random(7)

    private fun one() = random.nextBoolean()

    private fun custom(id: String) = CustomChoice(
        id, "名 $id", FAMILIES.random(random), BASES.random(random), GROUPS.random(random), random.nextInt(5) > 0, TYPED.random(random),
        "${random.nextInt(3)}", listOf(emptyList(), listOf("full")).random(random),
    )

    @Test
    fun theKeyboardsOfferedAndShown() = repeat(RUNS) {
        val scheme = SCHEMES.random(random)
        val im = IMS.random(random)
        val all = IDS.map(::custom)
        val look = all.random(random)
        val kinds = List(4) { if (one()) ImKeyboard.CUSTOM else ImKeyboard.entries.random(random) }
        val layouts = ImKeyboards.SLOTS.filter { random.nextInt(4) > 0 }.associateWith { IDS.random(random) }
        val tables = ImKeyboards.SLOTS.drop(3).filter { one() }.associateWith { ImKeyboard.entries.random(random) }
        val chosen = ImKeyboards.Chosen(kinds[0], kinds[1], kinds[2], kinds[3], tables, layouts = layouts, customs = all.filter { random.nextInt(5) > 0 }.associateBy { it.id })
        val password = one()
        t += listOf(
            RustImKeyboards.choices(im, scheme), RustImKeyboards.ownKeyboard(scheme), RustImKeyboards.usable(im, look, scheme), RustImKeyboards.customs(im, scheme, all),
            RustImKeyboards.offers(im, scheme, all), RustImKeyboards.effective(im, kinds[0], scheme, look), RustImKeyboards.effective(im, kinds[1], scheme),
            RustImKeyboards.fallback(im, kinds[0], scheme, look), RustImKeyboards.fallback(im, kinds[1], scheme), RustImKeyboards.afterDelete(chosen, look.id, null, scheme).toList(),
            RustImKeyboards.afterDelete(chosen, look.id, look, scheme).toList(), RustImKeyboards.afterReplace(chosen, look.id, look, scheme).toList(),
            RustImKeyboards.usedBy(chosen, look.id), RustImKeyboards.inUse(chosen, scheme), RustImKeyboards.usableBy(look, scheme), RustImKeyboards.typedWith(im, chosen, scheme),
            RustImKeyboards.shown(im, chosen, scheme, password), RustImKeyboards.layoutOf(im, chosen, scheme, password), RustKeyRules.semicolonKey(im, scheme),
        )
    }

    @Test
    fun whatAFieldMakesOfItsKeys() {
        for (n in 0 until 32) {
            fun on(i: Int) = n shr i and 1 == 1
            t += RustImKeyboards.spellsWords(on(0), on(1), (if (on(2)) Capability.PASSWORD else 0L) or if (on(3)) Capability.URL else 0L)
            val traits = EditorTraits(isUri = on(0), isEmail = on(1))
            t += RustKeyRules.addressKeys(traits)
            for (language in listOf("zh_CN", "zh", "en", "")) t += RustKeyRules.resolve(language, on(0), on(1))
            for (key in KEYS) {
                val asked = mutableListOf<Int>()
                t += RustKeyRules.typesAsIs(key, on(0)) { asked += it; on(1) } to asked
            }
            for (a in IMS) for (b in IMS) t += RustKeyRules.shiftSeparates(a, b, on(0))
        }
        for (text in listOf("“”", "()", "\"\"", "＂＂", "（）", "(", "”“", "“你”", "ab", "\uD83D\uDE00", "", "a")) {
            t += RustKeyRules.typesAsKey(text) to RustKeyRules.isPair(text)
        }
    }

    @Test
    fun theKeyboardSwitchedTo() {
        val rust = RustLettersLayout(KEYBOARDS, "Text", "Symbol")
        val pad = RustFieldPad()
        repeat(RUNS) {
            val current = NAMES.random(random)
            if (random.nextInt(4) == 0) {
                val layout = NAMES.random(random)
                t += rust.inputMethodChanged(layout, current)
            }
            pad.field = NumberPad.FULL.takeIf { one() }
            pad.numbers = if (one()) custom("a") else null
            val (to, last, remember) = Triple(REQUESTED.random(random), REQUESTED.random(random), one())
            val outcome = rust.switchTo(to, last, current, remember)
            t += outcome
            t += pad.known(current) to pad.shown(outcome.target, current)
            t += rust.letters
        }
    }

    @Test
    fun theNumbersKeptAndTheFieldTracked() {
        val rust = RustStickyNumbers()
        val track = RustFieldTrack()
        repeat(RUNS) {
            val (a, b) = one() to one()
            when (random.nextInt(5)) {
                0 -> rust.shown(a, b)
                1 -> rust.hidden()
                2 -> rust.toggleLock()
                else -> {
                    val field = VoiceCommit.Field(listOf(null, "a", "a", "b").random(random), random.nextInt(-1, 3), random.nextInt(2), null, listOf(null, "", "提示\u0000").random(random))
                    val (kind, identical) = (if (one()) NumberKind.entries.random(random) else null) to (random.nextInt(4) == 0)
                    t += rust.fieldStarted(a, kind, field, identical, b)
                    t += track.started(field, identical, b)
                }
            }
            t += rust.mode to rust.locked
        }
    }

    @Test
    fun tapsAgainAndShift() {
        for (timeout in listOf(0L, 400L)) {
            val rust = RustMultiTap(timeout)
            val shift = RustNineKeyShift()
            val caps = RustAutoCaps()
            var time = 1L shl 33
            repeat(RUNS) {
                time += listOf(1L, 100L, 400L, 401L).random(random)
                val (key, letters, on) = Triple("23".random(random), listOf("abc", "", "def").random(random), one())
                t += rust.peek(key, letters, time)
                if (random.nextInt(9) == 0) rust.reset() else t += rust.press(key, letters, time)
                t += rust.typed to rust.marks.associateBy { "a" }
                rust.typed = "$it"
                rust.marks = listOf("$it")
                when (random.nextInt(6)) {
                    0 -> shift.reset()
                    1 -> t += shift.typed()
                    2, 3 -> t += shift.auto(on)
                    else -> shift.pressed(on && key == '2')
                }
                t += shift.caps to shift.upper
                if (key == '2') caps.changed()
                val current = AutoCaps.Caps.entries.random(random)
                t += caps.next(current, on)
            }
        }
    }

    @Test
    fun aFieldsCapitalsComeThroughTheirOwnOp() {
        // an op number shared with another rule reaches it with these two numbers and answers nonsense
        assertEquals(0x4000, RustKeyRules.capsModes(0, 0))
        assertEquals(0x2000, RustKeyRules.capsModes(0, 0x2000))
        assertEquals(0, RustKeyRules.capsModes(1L shl 12, 0x4000))
    }

    private companion object {
        const val RUNS = 4000
        val SCHEMES = listOf(ShuangpinScheme.ZIRANMA, ShuangpinScheme.MICROSOFT, ShuangpinScheme.XIAOHE, ShuangpinScheme.SHOUDAO, ShuangpinScheme.LUAN17)
        val IMS = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH, InputMethodCatalog.STROKE, "") + InputMethodCatalog.TABLES.keys.take(2)
        val IDS = listOf("a", "b", "c")
        val FAMILIES = listOf("letters", "nine", "grouped", "grouped", "number")
        val TYPED = listOf("", "abdefghijklmnopqrstuvwxyz;*", "abcdefghijklmnopqrstuvwxy", "abcdefghijklmnopqrstuvwxyz", "abcdefghijklmnopqrstuvwxyz;*")
        val BASES = listOf(null, "k18", "k14", "nine", "qwerty")
        val GROUPS = listOf(
            emptyList(), listOf("qw", "er"),
            listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"),
        )
        val KEYBOARDS = setOf("Text", "Number", "Editing")
        val NAMES = listOf("Text", "Number", "T9", "Editing", "Number|a@1", "Number|a@2", "Text|b@1")
        val REQUESTED = listOf("", "Text", "Number", "Symbol", "Editing")
        val KEYS = listOf("", "a", "中", "1", "_", "@", ".com", " ", "\u00A0", "\n", "\uE000", "\uD83D\uDE00", "\uD840\uDC00")
    }
}
