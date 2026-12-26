/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.glide.GlideLayouts
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.RustMultiTap
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.KeyStates as HostKeyStates
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.input.keyboard.PendingInputPolicy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/03-t9.md, each case from B0-九键; English fed the nine keys' characters as T9Keyboard sends them. */
class NineKeysUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun EngineReplay.nine(digits: String) {
        digits.forEach { key(EngineReplay.symOf(Keyboard.nineKey(it, upper = false))) }
        pause()
    }

    private fun EngineReplay.pinned(letters: String) {
        letters.forEach { key(EngineReplay.symOf(Keyboard.nineLetter(it))) }
        pause()
    }

    // the first three pages, as many as the bar shows by default each
    private val EngineReplay.threePages get() = candidates.take(3 * EngineSettings.DEFAULT_PAGE_SIZE)

    @Test
    @Uat("T9-04")
    fun backspaceAfterASyllableGivesTheDigitsBack() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("64"))
        val before = candidates
        syllable("mi")
        backspace()
        assertTrue("column ${panel.syllables}", "ni" in panel.syllables && "mi" in panel.syllables)
        assertEquals(before.take(3), candidates.take(3))
    }

    @Test
    @Uat("T9-110")
    fun oneShowsItsSeparatorAtOnce() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("74"))
        val shown = preedit
        type(EngineReplay.nineKeys("1"))
        expectPreedit("$shown'")
        type(EngineReplay.nineKeys("1"))
        expectPreedit("$shown'")
        backspace()
        expectPreedit(shown)
        backspace(2)
        type(EngineReplay.nineKeys("64"))
        syllable("ni")
        assertTrue("「$preedit」", "'" !in preedit)
        type(EngineReplay.nineKeys("1"))
        expectPreedit("ni'")
    }

    @Test
    @Uat("T9-05")
    fun oneSeparatesSyllables() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("94126"))
        assertTrue("「$preedit」", "'" in preedit)
        expectAmong("西安")
    }

    @Test
    @Uat("T9-12")
    fun keysThatMakeASyllableAreRead() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("94"))
        assertTrue("94 「$preedit」: $threePages", "中国" !in threePages)
        backspace(2)
        // 1 between the keys reads each as an initial (简拼)
        type(EngineReplay.nineKeys("914"))
        expectFirst("中国")
        backspace(3)
        type(EngineReplay.nineKeys("94664486"))
        expectFirst("中国")
        backspace(8)
        type(EngineReplay.nineKeys("25"))
        assertTrue("25 「$preedit」: $threePages", "北京" in threePages)
    }

    @Test
    @Uat("T9-20")
    fun emojiOnTheNineKeys() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("4242"))
        expectFirst("哈哈")
        assertTrue("😃 at ${candidates.indexOf("😃")}: ${candidates.take(6)}", candidates.indexOf("😃") >= 2)
        pick("😃")
        expectText("😃")
    }

    @Test
    @Uat("T9-24")
    fun twoQuickPressesAreTwoKeys() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("44"))
        assertTrue("「$preedit」", preedit.replace("'", "").replace(" ", "") != "h")
        assertTrue("44: ${candidates.take(8)}", listOf("哈哈", "广告", "个个", "好好").any { it in candidates })
    }

    @Test
    @Uat("T9-25")
    fun aCharacterErasedIsNoWordBefore() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("64"))
        pick("你")
        backspace()
        expectText("")
        type(EngineReplay.nineKeys("7474"))
        expectFirst("日期")
    }

    @Test
    @Uat("T9-32")
    fun oneInAnEnglishWordIsAnApostrophe() = with(EngineReplay(im = InputMethodCatalog.ENGLISH)) {
        nine("366")
        type("'")
        nine("8")
        space()
        expectText("don't ")
    }

    @Test
    @Uat("T9-40")
    fun lettersPinnedSpellAWordNotInTheDictionaryAndItIsKept() = with(EngineReplay(im = InputMethodCatalog.ENGLISH)) {
        pinned("zorbx")
        assertEquals("zorbx", text + preedit)
        space()
        expectText("zorbx ")
        focus("")
        nine("96729")
        assertTrue("96729: ${candidates.take(8)}", "zorbx" in candidates.take(8))
        focus("")
        pinned("hel")
        space()
        expectText("hel ")
    }

    @Test
    @Uat("T9-46")
    fun switchingWhileTypingCommitsWhatIsTyped() {
        with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
            type(EngineReplay.nineKeys("64"))
            ime(InputMethodCatalog.ENGLISH)
            expectText("ni")
            expectPreedit("")
        }
        with(EngineReplay(im = InputMethodCatalog.ENGLISH)) {
            nine("4663")
            val first = candidates.first()
            ime(InputMethodCatalog.PINYIN)
            expectText(first)
            expectPreedit("")
        }
    }

    // U-20 (D32 B) on the nine keys: their full digits lift a word under the digits of a part (they read no 简拼)
    @Test
    @Uat("T9-56b")
    fun aWordTypedTwiceInFullDigitsGoesThirdUnderAPart() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        fun shown(keys: String, pick: String?): List<String> {
            focus("他")
            type(EngineReplay.nineKeys(keys))
            return candidates.also { if (pick != null) pick(pick) else backspace(keys.length) }
        }
        assertTrue("fresh", "奉化" !in shown("33644", null).take(5))
        repeat(2) { shown("3364482", "奉化") }
        val part = shown("33644", null)
        assertTrue("33644 $part", "奉化" in part.take(3))
        assertTrue("34 reads no 奉化", "奉化" !in shown("34", null))
    }

    // [digit] pressed [times] fast with 连按 on, as the keyboard sends it: the digit, then each press again its next letter
    private fun EngineReplay.press(digit: Char, times: Int) {
        val letters = "abc,def,ghi,jkl,mno,pqrs,tuv,wxyz".split(',')[digit - '2']
        type(EngineReplay.nineKeys(digit.toString()))
        for (n in 1 until times) key(EngineReplay.symOf(Keyboard.letterKey(letters[n % letters.length], again = true)))
        pause()
    }

    private fun EngineReplay.fengh() {
        press('3', 3); press('3', 2); press('6', 2); press('4', 1); press('4', 2)
    }

    private fun EngineReplay.fenghua() {
        fengh(); press('8', 2); press('2', 1)
    }

    private fun EngineReplay.shownAfterTa(input: EngineReplay.() -> Unit, pick: String?): List<String> {
        focus("他")
        input()
        return candidates.also { if (pick != null) pick(pick) else backspace(preedit.length + 8) }
    }

    // 连按 is the nine keys' (Kinds.keyboard): typed in full by it, a part of the digits lifts the word
    @Test
    @Uat("T9-56c")
    fun multiTapInFullLiftsAWordUnderPartDigits() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        assertTrue("fresh", "奉化" !in shownAfterTa({ type(EngineReplay.nineKeys("33644")) }, null).take(5))
        repeat(2) { shownAfterTa({ fenghua() }, "奉化") }
        val part = shownAfterTa({ type(EngineReplay.nineKeys("33644")) }, null)
        assertTrue("33644 $part", "奉化" in part.take(3))
    }

    // and the other way: the digits typed in full, 连按's part lifts it
    @Test
    @Uat("T9-56d")
    fun digitsInFullLiftAWordUnderPartMultiTap() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        assertTrue("fresh", "奉化" !in shownAfterTa({ fengh() }, null).take(5))
        repeat(2) { shownAfterTa({ type(EngineReplay.nineKeys("3364482")) }, "奉化") }
        val part = shownAfterTa({ fengh() }, null)
        assertTrue("fengh $part", "奉化" in part.take(3))
    }

    /** The digit keys under 连按 at [timeout] ms, read as T9Keyboard.resolve does on the replay's [HostReplay.uptimeMillis]. */
    private class Presses(val replay: HostReplay, timeout: Long = 600) {
        private val tap = RustMultiTap(timeout)

        private fun press(digit: Char) {
            val letter = tap.press(digit, NineKeyLetters.STANDARD.letters(digit), replay.uptimeMillis())
            if (letter == null) {
                replay.key(EngineReplay.symOf(Keyboard.pinyinNineKey(digit)))
            } else {
                replay.key(EngineReplay.symOf(Keyboard.letterKey(letter, again = true)), HostKeyStates.VIRTUAL)
            }
        }

        /** [digits] pressed [gapMillis] apart, then the user pauses. */
        fun presses(digits: String, gapMillis: Long) {
            digits.forEachIndexed { i, d ->
                if (i > 0) replay.away(gapMillis)
                press(d)
            }
            replay.pause()
        }

        // ⌫ is no digit: the next press a key of its own
        fun backspace() {
            tap.reset()
            replay.backspace()
        }
    }

    @Test
    @Uat("T9-19")
    fun withMultiTapAQuickSecondPressIsTheLetterLearnedWordOrNot() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        val keys = Presses(this)
        // slowly: two keys, 广告 among them, picked and so learned
        keys.presses("44", SLOW)
        assertTrue("4 4 slowly: ${candidates.take(8)}", "广告" in candidates)
        pick("广告")
        expectText("广告")
        focus("")
        // quickly: h, the h characters, not two keys' 广告 (learned) or 哈哈 (the user's gg)
        keys.presses("44", QUICK)
        assertEquals("4 4 quickly 「$preedit」", "h", preedit.replace("'", "").replace(" ", ""))
        val hWords = candidates.take(8)
        assertTrue("4 4 quickly: $hWords", "广告" !in hWords && "哈哈" !in hWords && listOf("和", "会", "还", "好", "很").any { it in hWords })
        keys.presses("26", QUICK)
        val han = candidates.take(12)
        assertTrue("h 2 6: $han", listOf("还", "汉", "含", "寒", "喊", "韩", "憨", "函", "汗").any { it in han })
        focus("")
        // Backspace takes the 连按 letter whole: back to 7 alone
        keys.presses("7", 0)
        val seven = preedit to candidates.take(6)
        keys.presses("44", QUICK)
        assertTrue("7 4 4 「$preedit」", preedit != seven.first)
        keys.backspace()
        assertEquals(seven, preedit to candidates.take(6))
    }

    // typed a letter at a time, each letter is the keyboard's own commit: the engine only told of the field's text
    @Test
    @Uat("T9-33")
    fun lettersTypedAtATimeLeaveEnglishNothingToOffer() {
        with(EngineReplay(im = InputMethodCatalog.ENGLISH)) {
            paste("hello")
            assertTrue("offered $page", page.isEmpty())
        }
    }

    private fun HostReplay.nine(digits: String) {
        digits.forEach { key(EngineReplay.symOf(Keyboard.nineKey(it, upper = false)), HostKeyStates.VIRTUAL) }
        pause()
    }

    // a T9-36 row: how the word is ended, what the field has after it, and which candidate goes in
    private data class Ending(val name: String, val act: HostReplay.() -> Unit, val suffix: String, val picked: Int = 0)

    @Test
    @Uat("T9-36")
    fun anEnglishWordGoesInBeforeEnterAMarkOrZeroAndAHeldDigitPicks() {
        // each ending, and what it leaves behind the word (English's space after a word put behind the mark)
        val ends = listOf(
            Ending("enter", { enter() }, "\n"),
            Ending("the column's ,", { type(",") }, ", "),
            Ending("0", { type("0") }, "0"),
            Ending("符 pressed", { assertEquals(PendingInputPolicy.Resolution.FinishComposing, commitAndReset()) }, ""),
            // a long press's digit is the number pad's: it picks the candidate of its number
            Ending("4 held, 4 picked", { key(KeySyms.KP_0 + 4) }, " ", picked = 3),
        )
        assertRows(ends, { it.name }) { end ->
            with(HostReplay(im = InputMethodCatalog.ENGLISH)) {
                nine("4663")
                val word = candidates[end.picked]
                end.act(this)
                pause()
                assertEquals(end.name, word + end.suffix, text)
                assertEquals(end.name, "", preedit)
            }
        }
    }

    // each key in Shift's case as T9Keyboard sends it: U a capital, . not
    private fun HostReplay.nineCased(digits: String, cases: String) {
        digits.indices.forEach { key(EngineReplay.symOf(Keyboard.nineKey(digits[it], upper = cases[it] == 'U')), HostKeyStates.VIRTUAL) }
        pause()
    }

    // the keyboard half (Shift lit at a sentence's start, used up by a letter, locked by two taps): T9UatTest
    @Test
    @Uat("T9-31")
    fun nineKeysEnglishTakesEachKeysCase() = with(HostReplay(im = InputMethodCatalog.ENGLISH)) {
        nineCased("43556", "U....")
        space()
        expectText("Hello ")
        // 4 6's first word whatever it is (Go, In, I'm): its first letter alone a capital, then all of them
        nineCased("46", "U.")
        space()
        val second = text.removePrefix("Hello ").trim()
        assertTrue(text, second.first().isUpperCase() && second.drop(1).none { it.isUpperCase() })
        nineCased("46", "UU")
        space()
        val third = text.removePrefix("Hello $second ").trim()
        assertTrue(text, third.length >= 2 && third.none { it.isLowerCase() })
    }

    // 0 while typing: the first candidate in, then 0, as 0.4 had it (not the tenth candidate); 0 alone a 0
    @Test
    @Uat("T9-59")
    fun zeroWhileTypingCommitsTheFirstThenZero() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("64"))
        val first = candidates.first()
        type(EngineReplay.nineKeys("0"))
        assertEquals(first + "0", text)
        assertEquals("", preedit)
        type(EngineReplay.nineKeys("0"))
        assertEquals(first + "00", text)
    }

    private val inIng = EngineSettings(fuzzy = setOf(Fuzzy.IN_ING))

    // a fuzzy reading's word ranks past a page or more of singles, so 丿 narrows to 金鱼's first stroke
    private fun EngineReplay.expectJinyu(s: EngineSettings, how: String, among: Int = FIRST) {
        stroke("p")
        assertEquals("$how ${s.fuzzy}: ${candidates.take(among)}", s.fuzzy.isNotEmpty(), "金鱼" in candidates.take(among))
    }

    // jing taken off the bar still reads jin with the fuzzy pair on: 5464, jing, 98 gives 金鱼
    @Test
    @Uat("T9-73")
    fun aSyllableTakenStillReadsTheFuzzyPairsOn() {
        for (s in listOf(inIng, EngineSettings())) with(EngineReplay(settings(s), im = InputMethodCatalog.PINYIN)) {
            type(EngineReplay.nineKeys("5464"))
            syllable("jing")
            type(EngineReplay.nineKeys("98"))
            expectJinyu(s, "jing taken")
        }
    }

    // letters glided are typed as themselves and still read the fuzzy pairs: the glide reads ling yu first, its fuzzy lin yu 淋浴 among the first
    @Test
    @Uat("T9-74")
    fun lettersGlidedStillReadTheFuzzyPairsOn() {
        for (s in listOf(inIng, EngineSettings())) with(EngineReplay(settings(s), im = InputMethodCatalog.PINYIN)) {
            glide("jingyu", GlideLayouts.NINE_KEYS)
            assertEquals("glided ${s.fuzzy}: ${candidates.take(FIRST)}", s.fuzzy.isNotEmpty(), "淋浴" in candidates.take(FIRST))
        }
    }

    // letters picked by 连按 (a long press commits its letter) the same: J I N G, 98 gives 金鱼
    @Test
    @Uat("T9-75")
    fun lettersMultiTappedStillReadTheFuzzyPairsOn() {
        for (s in listOf(inIng, EngineSettings())) with(EngineReplay(settings(s), im = InputMethodCatalog.PINYIN)) {
            press('5', 4)
            press('4', 3)
            press('6', 2)
            press('4', 4)
            type(EngineReplay.nineKeys("98"))
            // JI and JIN's singles come first here
            expectJinyu(s, "multi-tapped", among = candidates.size)
        }
    }

    // u and v share 8, yet lv taken off the bar reads lu with u ↔ v on: 58, lv, then shang gives 路上
    @Test
    @Uat("T9-76")
    fun lvTakenReadsLuUnderUV() {
        for (s in listOf(EngineSettings(fuzzy = setOf(Fuzzy.V_U)), EngineSettings())) with(EngineReplay(settings(s), im = InputMethodCatalog.PINYIN)) {
            type(EngineReplay.nineKeys("58"))
            syllable("lv")
            type(EngineReplay.nineKeys("74264"))
            assertEquals("lv taken ${s.fuzzy}: ${candidates.take(FIRST)}", s.fuzzy.isNotEmpty(), "路上" in candidates.take(FIRST))
        }
    }

    @Test
    @Uat("T9-120")
    fun aZTakenReadsZhToo() {
        fun k14(s: String) = NineKeyLetters.G14.typings(s).first()
        fun k18(s: String) = NineKeyLetters.G18.typings(s).first().map { String(Character.toChars(Keyboard.pinyin18Key(it))) }.joinToString("")
        val rows = listOf(
            Triple(EngineReplay.nineKeys("9"), "z", EngineReplay.nineKeys("4")) to "中国",
            Triple(k14("z"), "z", k14("g")) to "中国",
            Triple(k18("z"), "z", k18("g")) to "中国",
            Triple(k14("s"), "s", k14("j")) to "时间",
        )
        for ((keys, word) in rows) with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
            val (first, taken, next) = keys
            type(first)
            syllable(taken)
            type(next)
            expectFirst(word)
        }
        with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
            type(EngineReplay.nineKeys("94"))
            assertTrue("94 is a syllable: ${candidates.take(FIRST)}", "中国" !in candidates.take(FIRST))
        }
    }

    private companion object {
        // the case's 0.3 s and 1 s and more between presses
        const val QUICK = 300L
        const val SLOW = 1_200L

        // the candidates looked at: a fuzzy reading's word may be past the first page
        const val FIRST = 30
    }
}
