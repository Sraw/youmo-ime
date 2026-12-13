/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.editing.AutoPairs
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.keyboard.AddressKeys
import org.fcitx.fcitx5.android.input.keyboard.AutoCaps
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.FieldPad
import org.fcitx.fcitx5.android.input.keyboard.FieldTrack
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.LettersLayout
import org.fcitx.fcitx5.android.input.keyboard.MultiTap
import org.fcitx.fcitx5.android.input.keyboard.NineKeyShift
import org.fcitx.fcitx5.android.input.keyboard.NumberPad
import org.fcitx.fcitx5.android.input.keyboard.PendingInputPolicy
import org.fcitx.fcitx5.android.input.keyboard.ShiftSeparator
import org.fcitx.fcitx5.android.input.keyboard.StickyNumbers
import org.fcitx.fcitx5.android.input.keyboard.semicolonKey
import org.fcitx.fcitx5.android.input.voice.VoiceCommit
import org.junit.Assert.assertEquals
import org.junit.Test
import kotlin.random.Random

/** policy_door.rs's doors beside Kotlin's classes, the oracle; the rules themselves are held by ime-eval's golden files. */
class RustKeyPoliciesTest {
    private val random = Random(7)

    private fun one() = random.nextBoolean()

    private fun custom(id: String) = CustomChoice(
        id, "名 $id", FAMILIES.random(random), BASES.random(random), GROUPS.random(random), random.nextInt(5) > 0, one(),
        "${random.nextInt(3)}", listOf(emptyList(), listOf("full")).random(random),
    )

    @Test
    fun theKeyboardsOfferedAndShownAreKotlins() = repeat(RUNS) {
        val scheme = SCHEMES.random(random)
        val im = IMS.random(random)
        val all = IDS.map(::custom)
        val look = all.random(random)
        val kinds = List(4) { if (one()) ImKeyboard.CUSTOM else ImKeyboard.entries.random(random) }
        val layouts = ImKeyboards.SLOTS.filter { random.nextInt(4) > 0 }.associateWith { IDS.random(random) }
        val chosen = ImKeyboards.Chosen(kinds[0], kinds[1], kinds[2], kinds[3], layouts, all.filter { random.nextInt(5) > 0 }.associateBy { it.id })
        val password = one()
        assertEquals(
            listOf(
                ImKeyboards.choices(im, scheme), ImKeyboards.ownKeyboard(scheme), ImKeyboards.usable(im, look, scheme), ImKeyboards.customs(im, scheme, all),
                ImKeyboards.offers(im, scheme, all), ImKeyboards.effective(im, kinds[0], scheme, look), ImKeyboards.effective(im, kinds[1], scheme),
                ImKeyboards.fallback(im, kinds[0], scheme, look), ImKeyboards.fallback(im, kinds[1], scheme), ImKeyboards.afterDelete(chosen, look.id, null, scheme).toList(),
                ImKeyboards.afterDelete(chosen, look.id, look, scheme).toList(), ImKeyboards.afterReplace(chosen, look.id, look, scheme).toList(),
                ImKeyboards.usedBy(chosen, look.id), ImKeyboards.inUse(chosen, scheme), ImKeyboards.usableBy(look, scheme), ImKeyboards.typedWith(im, chosen, scheme),
                ImKeyboards.shown(im, chosen, scheme, password), ImKeyboards.layoutOf(im, chosen, scheme, password), semicolonKey(im, scheme),
            ),
            listOf(
                RustImKeyboards.choices(im, scheme), RustImKeyboards.ownKeyboard(scheme), RustImKeyboards.usable(im, look, scheme), RustImKeyboards.customs(im, scheme, all),
                RustImKeyboards.offers(im, scheme, all), RustImKeyboards.effective(im, kinds[0], scheme, look), RustImKeyboards.effective(im, kinds[1], scheme),
                RustImKeyboards.fallback(im, kinds[0], scheme, look), RustImKeyboards.fallback(im, kinds[1], scheme), RustImKeyboards.afterDelete(chosen, look.id, null, scheme).toList(),
                RustImKeyboards.afterDelete(chosen, look.id, look, scheme).toList(), RustImKeyboards.afterReplace(chosen, look.id, look, scheme).toList(),
                RustImKeyboards.usedBy(chosen, look.id), RustImKeyboards.inUse(chosen, scheme), RustImKeyboards.usableBy(look, scheme), RustImKeyboards.typedWith(im, chosen, scheme),
                RustImKeyboards.shown(im, chosen, scheme, password), RustImKeyboards.layoutOf(im, chosen, scheme, password), RustKeyRules.semicolonKey(im, scheme),
            ),
        )
    }

    @Test
    fun whatAFieldMakesOfItsKeysIsKotlins() {
        for (n in 0 until 32) {
            fun on(i: Int) = n shr i and 1 == 1
            assertEquals(ImKeyboards.spellsWords(on(0), on(1), on(2), on(3)), RustImKeyboards.spellsWords(on(0), on(1), on(2), on(3)))
            val traits = EditorTraits(isUri = on(0), isEmail = on(1))
            assertEquals(AddressKeys.of(traits), RustKeyRules.addressKeys(traits))
            for (language in listOf("zh_CN", "zh", "en", "")) assertEquals(PendingInputPolicy.resolve(language, on(0), on(1)), RustKeyRules.resolve(language, on(0), on(1)))
            for (key in KEYS) {
                val asked = mutableListOf<Int>()
                val kotlin = PendingInputPolicy.typesAsIs(key, on(0)) { asked += it; on(1) }
                assertEquals(key, kotlin to asked.toList(), RustKeyRules.typesAsIs(key, on(0)) { asked += it; on(1) } to asked.drop(asked.size / 2))
            }
            for (a in IMS) for (b in IMS) assertEquals(ShiftSeparator.on(a, b, on(0)), RustKeyRules.shiftSeparates(a, b, on(0)))
        }
        for (text in listOf("“”", "()", "\"\"", "＂＂", "（）", "(", "”“", "“你”", "ab", "\uD83D\uDE00", "", "a")) {
            assertEquals(text, AutoPairs.typesAsKey(text) to AutoPairs.isPair(text), RustKeyRules.typesAsKey(text) to RustKeyRules.isPair(text))
        }
    }

    @Test
    fun theKeyboardSwitchedToIsKotlins() {
        val (kotlin, rust) = LettersLayout(KEYBOARDS, "Text", "Symbol") to RustLettersLayout(KEYBOARDS, "Text", "Symbol")
        val (pad, rustPad) = FieldPad() to RustFieldPad()
        repeat(RUNS) {
            val current = NAMES.random(random)
            if (random.nextInt(4) == 0) {
                val layout = NAMES.random(random)
                assertEquals(kotlin.inputMethodChanged(layout, current), rust.inputMethodChanged(layout, current))
            }
            pad.field = NumberPad.FULL.takeIf { one() }
            pad.numbers = if (one()) custom("a") else null
            rustPad.field = pad.field
            rustPad.numbers = pad.numbers
            val (to, last, remember) = Triple(REQUESTED.random(random), REQUESTED.random(random), one())
            val outcome = kotlin.switchTo(to, last, current, remember)
            assertEquals(outcome, rust.switchTo(to, last, current, remember))
            assertEquals(pad.known(current) to pad.shown(outcome.target, current), rustPad.known(current) to rustPad.shown(outcome.target, current))
            assertEquals(kotlin.letters, rust.letters)
        }
    }

    @Test
    fun theNumbersKeptAndTheFieldTrackedAreKotlins() {
        val (kotlin, rust) = StickyNumbers() to RustStickyNumbers()
        val (track, rustTrack) = FieldTrack() to RustFieldTrack()
        repeat(RUNS) {
            val (a, b) = one() to one()
            when (random.nextInt(5)) {
                0 -> kotlin.shown(a, b).also { rust.shown(a, b) }
                1 -> kotlin.hidden().also { rust.hidden() }
                2 -> kotlin.toggleLock().also { rust.toggleLock() }
                else -> {
                    val field = VoiceCommit.Field(listOf(null, "a", "a", "b").random(random), random.nextInt(-1, 3), random.nextInt(2), null, listOf(null, "", "提示\u0000").random(random))
                    val (kind, identical) = (if (one()) NumberKind.entries.random(random) else null) to (random.nextInt(4) == 0)
                    assertEquals(kotlin.fieldStarted(a, kind, field, identical, b), rust.fieldStarted(a, kind, field, identical, b))
                    assertEquals(track.started(field, identical, b), rustTrack.started(field, identical, b))
                }
            }
            assertEquals(kotlin.mode to kotlin.locked, rust.mode to rust.locked)
        }
    }

    @Test
    fun tapsAgainAndShiftAreKotlins() {
        for (timeout in listOf(0L, 400L)) {
            val (kotlin, rust) = MultiTap(timeout) to RustMultiTap(timeout)
            val (shift, rustShift) = NineKeyShift() to RustNineKeyShift()
            val (caps, rustCaps) = AutoCaps() to RustAutoCaps()
            var time = 1L shl 33
            repeat(RUNS) {
                time += listOf(1L, 100L, 400L, 401L).random(random)
                val (key, letters, on) = Triple("23".random(random), listOf("abc", "", "def").random(random), one())
                assertEquals(kotlin.peek(key, letters, time), rust.peek(key, letters, time))
                if (random.nextInt(9) == 0) kotlin.reset().also { rust.reset() } else assertEquals(kotlin.press(key, letters, time), rust.press(key, letters, time))
                assertEquals(kotlin.typed to kotlin.marks, rust.typed to rust.marks)
                kotlin.typed = "$it".also { typed -> rust.typed = typed }
                kotlin.marks = mapOf("a" to "$it").also { marks -> rust.marks = marks }
                when (random.nextInt(6)) {
                    0 -> shift.reset().also { rustShift.reset() }
                    1 -> assertEquals(shift.typed(), rustShift.typed())
                    2, 3 -> assertEquals(shift.auto(on), rustShift.auto(on))
                    else -> shift.pressed(on && key == '2').also { rustShift.pressed(on && key == '2') }
                }
                assertEquals(shift.caps to shift.upper, rustShift.caps to rustShift.upper)
                if (key == '2') caps.changed().also { rustCaps.changed() }
                val current = AutoCaps.Caps.entries.random(random)
                assertEquals(caps.next(current, on), rustCaps.next(current, on))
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
