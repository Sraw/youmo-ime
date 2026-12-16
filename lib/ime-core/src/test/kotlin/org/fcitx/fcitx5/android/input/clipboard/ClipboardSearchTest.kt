/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ClipboardSearchTest {

    private val readings = mapOf(
        '公' to listOf("gong"),
        '园' to listOf("yuan"),
        '行' to listOf("xing", "hang"),
        '银' to listOf("yin"),
        '北' to listOf("bei"),
        '京' to listOf("jing"),
        '绿' to listOf("lv", "lu"),
        // made up: one character taking one letter or two, so a state is reached by many paths
        '阿' to listOf("aa"),
    )

    private var asked = 0

    private val search = ClipboardSearch { c -> asked++; readings[c.toChar()].orEmpty().toTypedArray() }

    private fun found(text: String, query: String) = search.find(text, query)?.let { text.substring(it.first, it.last + 1) }

    @Test
    fun hanCharactersMatchByTheirReadingsInFullOrByTheirStarts() = assertRows(
        "full pinyin" to { assertEquals("公园", found("去公园散步", "gongyuan")) },
        "initials" to { assertEquals("公园", found("去公园散步", "gy")) },
        "a start then in full" to { assertEquals("公园", found("去公园散步", "gyuan")) },
        "the last syllable in part" to { assertEquals("公园", found("去公园散步", "gongyu")) },
        "one letter: the first character it starts" to { assertEquals("公", found("去公园散步", "g")) },
        "any reading of a polyphone" to { assertEquals("银行", found("去银行", "yinhang")) },
        "the other reading" to { assertEquals("行", found("步行", "xing")) },
        "ü typed as v" to { assertEquals("绿", found("绿色", "lv")) },
        "letters beyond a reading do not run into the next character" to { assertNull(found("公园", "gongxyuan")) },
        "no reading: no match" to { assertNull(found("去散步", "qu")) },
    )

    @Test
    fun latinLettersMatchThemselvesInAnyCaseAndMixWithPinyin() = assertRows(
        "a word" to { assertEquals("Gmail", found("my Gmail address", "gmail")) },
        "letters then pinyin" to { assertEquals("A北京", found("A北京", "abj")) },
        "a space breaks a match" to { assertNull(found("hello world", "helloworld")) },
        "a digit breaks a match" to { assertNull(found("a1b", "ab")) },
        "the first match" to { assertEquals(3..4, search.find("xx ab ab", "ab")) },
    )

    @Test
    fun aQueryWithNoLettersFindsNothing() = assertRows(
        "empty" to { assertNull(search.find("公园", "")) },
        "digits only" to { assertNull(search.find("138 0000", "138")) },
        "upper case is lower" to { assertEquals("公园", found("公园", "GY")) },
    )

    @Test
    fun aLongTextOfNearMissesIsWalkedOnce() {
        // every start almost matches: the work stays linear in the text (the failure memory is pinned by the 阿 test below)
        val text = "公".repeat(20_000) + "园"
        asked = 0
        assertEquals(19_999..20_000, search.find(text, "gy"))
        assertTrue("$asked asked", asked <= text.length * ("gy".length + 1))
        asked = 0
        val query = "g".repeat(30) + "y"
        assertNull(search.find("公".repeat(20_000), query))
        assertTrue("$asked asked", asked <= 20_000 * (query.length + 1))
    }

    @Test
    fun aStateReachedByManyPathsIsTriedOnce() {
        // each 阿 takes one a or two: without the failures kept, the paths to a state are counted in the thousands
        val text = "阿".repeat(30)
        val query = "a".repeat(20) + "z"
        asked = 0
        assertNull(search.find(text, query))
        assertTrue("$asked asked", asked <= text.length * (query.length + 1))
    }

    @Test
    fun aLongHistoryThatNeverMatchesIsWalkedOncePerCharacter() {
        // 10 000 entries of 200 characters, each start almost a match: the work stays linear in the history's length
        val entry = "公园".repeat(100)
        val entries = List(10_000) { entry }
        asked = 0
        assertEquals(emptyList<Pair<String, IntRange>>(), search.search(entries, "gongz") { it })
        assertTrue("$asked asked", asked <= 10_000 * 200 * "gongz".length)
    }

    @Test
    fun aSearchStopsWhenItsCallerSaysSo() {
        var left = 3
        val stopped = runCatching {
            search.search(List(10) { "公园" }, "zz", beforeEach = { check(left-- > 0) }) { it }
        }
        assertEquals(true, stopped.isFailure)
        assertEquals(-1, left)
    }

    @Test
    fun searchKeepsTheEntriesOrderUpToTheLimit() {
        val entries = listOf("公园", "散步", "公司", "工作")
        assertEquals(listOf("公园", "公司"), search.search(entries, "g", limit = 2) { it }.map { it.first })
        assertEquals(listOf("公园" to 0..1), search.search(entries, "gy") { it })
        assertEquals(emptyList<Pair<String, IntRange>>(), search.search(entries, "zz") { it })
    }

    @Test
    fun theEngineReadingsGoThroughSyllableIds() {
        val of = ClipboardSearch.of(mapOf('公'.code to intArrayOf(Syllables.id("gong")), '园'.code to intArrayOf(Syllables.id("yuan"), Syllables.id("Y"))))
        assertEquals(1..2, of.find("去公园", "gy"))
        val capitalOnly = ClipboardSearch.of(mapOf('园'.code to intArrayOf(Syllables.id("Y"))))
        assertNull("a capital syllable is a Latin letter, not a reading", capitalOnly.find("园", "y"))
        val u = ClipboardSearch.of(mapOf('略'.code to intArrayOf(Syllables.id("lve")), '虐'.code to intArrayOf(Syllables.id("nve"))))
        assertRows(
            "lve as spelled" to { assertEquals(0..0, u.find("略", "lve")) },
            "lue as often typed" to { assertEquals(0..0, u.find("略", "lue")) },
            "nue" to { assertEquals(0..0, u.find("虐", "nue")) },
        )
    }

    @Test
    fun aReadingOffTheSyllableTableIsLeftOut() {
        val of = ClipboardSearch.of(mapOf('公'.code to intArrayOf(Int.MAX_VALUE, -1, Syllables.id("gong"))))
        assertEquals(0..0, of.find("公园", "gong"))
    }

    @Test
    fun anExcerptStartsShortlyBeforeTheMatchOnOneLine() = assertRows(
        "at the start: whole" to { assertEquals("公园\n散步".replace('\n', ' ') to (0 until 2), ClipboardSearch.excerpt("公园\n散步", 0..1)) },
        "far in: cut, marked" to {
            val text = "0123456789abcdef公园"
            val (shown, at) = ClipboardSearch.excerpt(text, 16..17, before = 4)
            assertEquals("…cdef公园", shown)
            assertEquals("公园", shown.substring(at.first, at.last + 1))
        },
        "long: up to the length asked" to { assertEquals(10, ClipboardSearch.excerpt("a".repeat(100), 0..0, chars = 10).first.length) },
        "line breaks of any kind are spaces, one for one" to {
            val (shown, at) = ClipboardSearch.excerpt("a\r\nb\u2028公园", 5..6)
            assertEquals("a  b 公园", shown)
            assertEquals("公园", shown.substring(at.first, at.last + 1))
        },
        "the end not into a surrogate pair" to { assertEquals("ab", ClipboardSearch.excerpt("ab😀", 0..0, chars = 3).first) },
        "not into a surrogate pair" to {
            val text = "x😀abc"
            val (shown, at) = ClipboardSearch.excerpt(text, 3..3, before = 1)
            assertEquals("…😀ab", shown.take(5))
            assertEquals("a", shown.substring(at.first, at.last + 1))
        },
    )
}
