/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph.Kind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class T9SegmenterTest {

    // as the keyboard builds it; ime-eval's t9 scheme reads 简拼 with abbreviations too
    private val segmenter = T9Segmenter(abbreviations = false)

    /** The syllables of the edges from [at] to [to] of [kind], spelt. */
    private fun SyllableGraph.read(at: Int, to: Int, kind: Kind = Kind.SYLLABLE): Set<String> =
        edges(at).filter { to(it) == to && kind(it) == kind }
            .flatMap { e -> (0 until matches(e).size).map { Syllables.spelling(matches(e).syllable(it)) } }.toSet()

    /** As [read], each marked with its flags as [SyllableMatches] prints them: `zhong~`. */
    private fun SyllableGraph.marked(at: Int, to: Int, kind: Kind = Kind.SYLLABLE): Set<String> =
        edges(at).filter { to(it) == to && kind(it) == kind }.flatMap { matches(it).toString().split(' ') }.toSet()

    @Test
    fun digitsAreEverySyllableTheyType() {
        val g = segmenter.segment("64426")
        assertTrue(setOf("ni", "mi").all { it in g.read(0, 2) })
        assertTrue("hao" in g.read(2, 5))
        assertTrue("o" in g.read(0, 1))
        assertTrue(setOf("nian", "ming").all { it in segmenter.segment("64").read(0, 2, Kind.EXTENDED) })
    }

    @Test
    fun anInitialAloneOnlyWhereNothingElseIsReadUnlessAbbreviationsAre() {
        // 44: no syllable is g or h then g, h or i, so the 4 is an initial
        val strict = T9Segmenter(abbreviations = false).segment("4426")
        assertTrue(setOf("ga", "ha").all { it in strict.read(0, 1, Kind.INITIAL) })
        // 呣 and 嗯 (6) and 儿 (7) keep no initial off: 79 is q, s … then w, x …
        assertTrue("qu" in T9Segmenter(abbreviations = false).segment("7948").read(0, 1, Kind.INITIAL))
        assertTrue(T9Segmenter(abbreviations = false).segment("6426").read(0, 1, Kind.INITIAL).isEmpty())
        // with them, beside a syllable no longer than the initial too: 74 is si, and sh in 745 时间
        val abbreviating = T9Segmenter()
        assertTrue("si" in abbreviating.segment("745").read(0, 2))
        assertTrue("shi" in abbreviating.segment("745").read(0, 2, Kind.INITIAL))
        assertTrue(segmenter.segment("745").read(0, 2, Kind.INITIAL).isEmpty())
        // but not beside a longer one (744 is shi, 6426 nian), nor at the end, where its start is read
        assertTrue(abbreviating.segment("7448").read(0, 2, Kind.INITIAL).isEmpty())
        assertTrue(abbreviating.segment("6426").read(0, 1, Kind.INITIAL).isEmpty())
        assertTrue(abbreviating.segment("74").read(0, 2, Kind.INITIAL).isEmpty())
    }

    @Test
    fun aFuzzyPairReadsTheKeysOfTheOtherSpelling() {
        val fuzzy = T9Segmenter(setOf(Fuzzy.Z_ZH, Fuzzy.L_N, Fuzzy.IN_ING), abbreviations = false)
        // z is 9 and zh 94: each reads the other's syllables, as an initial too
        assertTrue("zhong~" in fuzzy.segment("9664").marked(0, 4))
        assertTrue("zong~" in fuzzy.segment("94664").marked(0, 5))
        assertTrue("zhong~…" in fuzzy.segment("95").marked(0, 1, Kind.INITIAL))
        assertTrue("nan~" in fuzzy.segment("526").marked(0, 3))
        assertTrue("lan~…" in fuzzy.segment("65").marked(0, 1, Kind.INITIAL))
        assertTrue("jing~" in fuzzy.segment("546").marked(0, 3))
        assertFalse("zhong" in segmenter.segment("9664").read(0, 4))
        assertFalse("lan" in segmenter.segment("65").read(0, 1, Kind.INITIAL))
    }

    private val ing = T9Segmenter(setOf(Fuzzy.IN_ING), abbreviations = false)
    private val ln = T9Segmenter(setOf(Fuzzy.L_N), abbreviations = false)

    // the slips over [to] keys from the start, marked
    private fun SyllableGraph.slipsTo(to: Int): Set<String> =
        edges(0).filter { to(it) == to && isSlip(it) }.flatMap { matches(it).toString().split(' ') }.toSet()

    // taken off the bar or letters typed as themselves (连按, a glide) read the fuzzy pairs on, priced fuzzy
    @Test
    fun aTakenOrFixedReadingReadsTheFuzzyPairsOn() = assertRows(
        "a taken syllable reads its partner" to { assertEquals(setOf("jing", "jin~"), ing.segment("jing'").marked(0, 5)) },
        "on the 14 keys a taken syllable reads its partner" to {
            assertEquals(setOf("ni", "li~"), T9Segmenter(setOf(Fuzzy.L_N), abbreviations = false, letters = NineKeyLetters.G14).segment("ni'").marked(0, 3))
        },
        // u and v share a key: only a taken reading tells them apart
        "a taken lv reads lu under u ↔ v" to { T9Segmenter(setOf(Fuzzy.V_U), abbreviations = false).segment("lv'").marked(0, 3).let { assertTrue(it.toString(), "lv" in it && "lu~" in it) } },
        "a taken initial reads its partner's syllables" to { ln.segment("n'").marked(0, 2, Kind.INITIAL).let { assertTrue(it.toString(), "ni…" in it && "li~…" in it) } },
        "fixed letters read a partner of another final" to { ing.segment("JING").marked(0, 4).let { assertTrue(it.toString(), "jing" in it && "jin~" in it) } },
        "fixed letters read a partner of another initial" to { ln.segment("NI").marked(0, 2).let { assertTrue(it.toString(), "ni" in it && "li~" in it) } },
        "fixed letters fitting only a fuzzy spelling stay fuzzy" to { ing.segment("JIN").marked(0, 3).let { assertTrue(it.toString(), "jing~" in it && "jing" !in it && "jin" in it) } },
        "a fixed initial's partner stays fuzzy" to {
            T9Segmenter(setOf(Fuzzy.Z_ZH), abbreviations = false).segment("Z6").marked(0, 1, Kind.INITIAL).let { assertTrue(it.toString(), "zhi~…" in it && "zhi…" !in it && "zi…" in it) }
        },
        // NI goes on as nian and, by its n spelling, lian
        "fixed letters ending mid-syllable read the start table's partners" to { ln.segment("NI").marked(0, 2, Kind.EXTENDED).let { assertTrue(it.toString(), "nian…" in it && "lian~…" in it) } },
        // N45 with the 5 tapped towards 6 is N46: nin, and by its n spelling lin, each a slip (?)
        "a slip beside a fixed letter reads the slipped keys' partners" to {
            val slips = T9Segmenter(setOf(Fuzzy.L_N), abbreviations = false, neighbours = true).segment("N45", null, TouchBoxes.touchesAt(3, 2, TouchBoxes.tap(TouchBoxes.NINE, '5', dx = 0.45f))).slipsTo(3)
            assertTrue(slips.toString(), "nin?" in slips && "lin~?" in slips)
        },
        "with all off a taken syllable reads itself" to { assertEquals(setOf("jing"), segmenter.segment("jing'").marked(0, 5)) },
        "with all off a taken initial reads its own" to { assertTrue(segmenter.segment("n'").marked(0, 2, Kind.INITIAL).none { it.startsWith("l") }) },
        "with all off fixed letters read themselves" to {
            assertEquals(setOf("jing"), segmenter.segment("JING").marked(0, 4))
            assertEquals(setOf("ni"), segmenter.segment("NI").marked(0, 2))
        },
    )

    @Test
    fun aSyllableOfOneLetterKeepsNoInitialOffItsDigitAndReadsWhatItStartsAsExtended() {
        val strict = T9Segmenter(abbreviations = false)
        // 2 is 啊 and 6 哦 too: b and n stand for their syllables all the same, 北京 and 南京
        assertTrue("bei" in strict.segment("25").read(0, 1, Kind.INITIAL))
        assertTrue("nan" in strict.segment("65").read(0, 1, Kind.INITIAL))
        assertTrue("a" in strict.segment("25").read(0, 1))
        val six = segmenter.segment("6")
        assertTrue(setOf("men", "ni", "ou").all { it in six.read(0, 1, Kind.EXTENDED) })
        assertTrue(six.read(0, 1, Kind.PARTIAL).isEmpty())
        val two = segmenter.segment("2")
        assertTrue("a" in two.read(0, 1))
        assertTrue("ba" in two.read(0, 1, Kind.EXTENDED))
        assertTrue("ta" in segmenter.segment("8").read(0, 1, Kind.PARTIAL))
    }

    @Test
    fun uAloneIsNoSpellingOfOuUnderTheFuzzyPair() {
        val ou = T9Segmenter(setOf(Fuzzy.U_OU), abbreviations = false)
        // 8 types no syllable, so its t still stands for its syllables: 86 他们
        val g = ou.segment("86")
        assertTrue(g.read(0, 1).isEmpty())
        assertTrue("ta" in g.read(0, 1, Kind.INITIAL))
        assertTrue(setOf("mu", "mou").all { it in ou.segment("68").read(0, 2) })
    }

    @Test
    fun aLetterTypedAsItselfKeepsTheSyllablesWithItThere() {
        val sh = segmenter.segment("7H")
        assertTrue(sh.read(0, 2).isEmpty())
        val starts = sh.read(0, 2, Kind.EXTENDED) + sh.read(0, 2, Kind.PARTIAL)
        assertTrue(setOf("shi", "sha", "shang").all { it in starts })
        assertTrue(starts.none { it[1] != 'h' })
        // the digit before it still any of its letters, the one after too
        assertEquals(setOf("ni", "ng"), segmenter.segment("N4").read(0, 2))
        assertEquals(setOf("ni", "mi"), segmenter.segment("6I").read(0, 2))
        assertTrue("hao" in segmenter.segment("6IH26").read(2, 5))
        assertTrue(segmenter.segment("6IG26").read(2, 5).none { it == "hao" })
        // at the end with no syllable whole left, the starts are only on their way (PARTIAL)
        assertTrue(sh.read(0, 2, Kind.EXTENDED).isEmpty())
        assertTrue("lve" in segmenter.segment("5U3").read(0, 3))
        assertTrue("lve" in segmenter.segment("5V3").read(0, 3))
        assertTrue(segmenter.segment("6K").read(0, 2).isEmpty())
        assertTrue(T9Segmenter.isKey('H') && T9Segmenter.isKey('2') && !T9Segmenter.isKey('h') && !T9Segmenter.isKey('1'))
    }

    @Test
    fun aSyllableTakenIsReadAsItselfAlone() {
        val g = segmenter.segment("ni'426")
        assertEquals(setOf("ni"), g.read(0, 3))
        assertTrue("hao" in g.read(3, 6))
        assertTrue("hao" in segmenter.segment("h'26").read(0, 2, Kind.INITIAL))
        assertTrue("ma" in segmenter.segment("m'2").read(0, 2, Kind.INITIAL))
        assertTrue(segmenter.segment("m'2").read(0, 2).isEmpty())
        assertFalse(segmenter.reads('a'))
        assertFalse(segmenter.typesLetters)
    }

    @Test
    fun lettersTheUserPutOnTheKeysAreReadFromEach() {
        val keys = NineKeyLetters.of(listOf("abc", "def", "ghi", "jka", "mno", "pqrs", "tuv", "wxyzl"))
        val custom = T9Segmenter(abbreviations = false, letters = keys)
        assertTrue("ba" in custom.segment("22").read(0, 2))
        assertTrue("ba" in custom.segment("25").read(0, 2))
        assertTrue("lai" in custom.segment("924").read(0, 3))
        assertFalse("lai" in custom.segment("524").read(0, 3))
        assertTrue("jia" in custom.segment("542").read(0, 3))
        // a letter typed as itself is that letter whichever key typed it
        val typed = custom.segment("2A").read(0, 2)
        assertTrue("ba" in typed)
        assertFalse("bo" in typed)
    }

    @Test
    fun ueIsUeOnTheUsersKeysTooAndAKeyOfNoLettersIsNotRead() {
        // v moved off u's key to 9: 略 typed lue is 5 8 3 still, and lve 5 9 3
        val keys = NineKeyLetters.of(listOf("abc", "def", "ghi", "jkl", "mno", "pqrs", "tu", "vwxyz"))
        val custom = T9Segmenter(abbreviations = false, letters = keys)
        assertTrue("lve" in custom.segment("583").read(0, 3))
        assertTrue("lve" in custom.segment("593").read(0, 3))
        val empty = T9Segmenter(letters = NineKeyLetters.of(listOf("abc", "")))
        assertFalse(empty.reads('3'))
        assertTrue(empty.reads('2'))
    }

    /** 连按 is strict: 7 then 4 4 fast is 7 and H, read only as letters typed as themselves are. */
    @Test
    fun aKeyPressedAgainIsInTheInputAsTheLetterItCameTo() {
        val sh = segmenter.segment("7H")
        assertTrue(setOf("sha", "shi", "shang").all { it in sh.read(0, 2, Kind.PARTIAL) + sh.read(0, 2, Kind.EXTENDED) })
        assertFalse(sh.read(0, 2).any { it.startsWith("si") || it.startsWith("pi") })
        assertFalse((sh.read(0, 2, Kind.PARTIAL) + sh.read(0, 2, Kind.EXTENDED)).any { !it.startsWith("sh") })
    }

    @Test
    fun aLetterTypedAsItselfShowsLowerCaseAndIsAKey() {
        assertEquals("744h", T9Segmenter.asTyped("744H"))
        assertTrue(T9Segmenter.isKey('H') && T9Segmenter.isKey('4'))
        assertFalse(T9Segmenter.isKey('h') || T9Segmenter.isKey('1'))
    }

    // the 14 keys: QW ER TY UI OP / AS DF GH JK L / ZX CV BN M, each key its code
    private val g14 = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G14)

    @Test
    fun onTheFourteenKeysEachKeyIsItsLettersAndNoInitialIsRead() {
        val g = g14.segment(g14("bn ui gh as op"))
        assertTrue(g.read(0, 2).toString(), setOf("ni", "bu", "bi").all { it in g.read(0, 2) })
        assertTrue(setOf("hao", "gao").all { it in g.read(2, 5) })
        assertTrue(g.read(0, 1, Kind.INITIAL).isEmpty())
        assertTrue(setOf("hao", "gao").all { it in g14.segment(g14("bn ui gh")).read(2, 3, Kind.PARTIAL) })
        assertTrue("lve" in g14.segment(g14("l ui er")).read(0, 3))
        val ui = g14.segment(g14("ui"))
        assertTrue(listOf(Kind.SYLLABLE, Kind.INITIAL, Kind.PARTIAL, Kind.EXTENDED).all { ui.read(0, 1, it).isEmpty() })
    }

    @Test
    fun onTheFourteenKeysTheCodesAreTheKeysNotTheDigits() {
        assertTrue(g14.isKey(g14Code('b')) && g14.isKey('H') && !g14.isKey('2'))
        assertTrue(g14.reads(g14Code('m')) && !g14.reads('6') && !g14.reads('1'))
        assertTrue(segmenter.isKey('2') && !segmenter.isKey(g14Code('b')))
        assertEquals("ub", g14.asTyped(g14("ui bn")))
        assertEquals("744h", segmenter.asTyped("744H"))
    }

    // 拆字's marker starts the input as one U, the keys after it read as ever; a U typed as itself is the letter
    @Test
    fun theChaiziMarkerIsAUAtTheStartAlone() {
        val g = segmenter.segment(NineKeyLetters.CHAIZI + "648")
        assertEquals(setOf("U"), g.edges(0).flatMap { e -> (0 until g.matches(e).size).map { Syllables.spelling(g.matches(e).syllable(it)) } }.toSet())
        assertTrue("niu" in g.read(1, 4))
        assertFalse("U" in segmenter.segment("U48").read(0, 1))
        assertFalse("U" in segmenter.segment("6" + NineKeyLetters.CHAIZI).read(1, 2))
    }
}
