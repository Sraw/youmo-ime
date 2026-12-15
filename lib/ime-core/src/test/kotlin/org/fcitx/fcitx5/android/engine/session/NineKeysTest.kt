/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.pinyin.GroupedShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.KeyedSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.T9Segmenter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** [NineKeys]' bar in its order: the best reading's first; then longer first; of a length those taken most for their keys, then the commoner. */
class NineKeysTest {

    // 646 reads min and nin, 您 the commoner
    private val data = pinyinDataOf(
        Triple("您", "nin", -2f),
        Triple("民", "min", -3f),
    )

    // the whole bar for [digits] of [data], [best] noted as the best reading's first syllable
    private fun bar(digits: String, taken: Map<String, Map<String, Int>>, best: String? = null, data: PinyinData = this.data): List<String> {
        val input = StringBuilder()
        val pressed = PressedKeys()
        pressed.insert(0, digits, input = input, letters = NineKeyLetters.STANDARD)
        input.append(digits)
        // the habit asked for by the keys pressed, as a take files them
        val keys = NineKeys(data, NineKeyLetters.STANDARD, pressed) { d -> taken[d].orEmpty() }
        if (best != null) keys.note(0, listOf(best.length), intArrayOf(Syllables.id(best)))
        keys.offer(input, 0, T9Segmenter(abbreviations = false).segment(input.toString()))
        return keys.offered
    }

    private fun offered(taken: Map<String, Map<String, Int>>, best: String? = null) = bar("646", taken, best).filter { it.length == 3 }

    @Test
    fun theBestReadingsGoesFirstThenOfALengthTheSyllablesTakenMost() {
        assertEquals(listOf("nin", "min"), offered(emptyMap()))
        val minTwice = mapOf("646" to mapOf("min" to 2))
        assertEquals(listOf("min", "nin"), offered(minTwice))
        // the best reading's over a habit and over the commoner
        assertEquals(listOf("nin", "min"), offered(minTwice, best = "nin"))
        assertEquals(listOf("min", "nin"), offered(emptyMap(), best = "min"))
        // a take of other digits counts nothing here
        assertEquals(listOf("nin", "min"), offered(mapOf("64" to mapOf("min" to 2))))
    }

    // 94664 reads zhong and xiong whole, xin and yin on three keys, xi, yi, zi on two; 一 the commonest
    private val zhong = pinyinDataOf(
        Triple("中", "zhong", -3f),
        Triple("兄", "xiong", -4f),
        Triple("新", "xin", -2.2f),
        Triple("音", "yin", -2.8f),
        Triple("一", "yi", -1f),
        Triple("西", "xi", -2f),
        Triple("字", "zi", -2.5f),
    )

    private fun syllablesOf(bar: List<String>) = bar.filter { it.length > 1 || it in setOf("a", "o", "e") }

    @Test
    fun theCodeLinesReadingLeadsThenTheLongerWhateverWasTakenOrIsCommoner() {
        val rows = listOf(
            Triple("nothing taken: by length, then the commoner", emptyMap(), listOf("zhong", "xiong", "xin", "yin", "yi", "xi", "zi")),
            Triple("zi taken 5 times for 94: first of its length, still under the whole ones", mapOf("94" to mapOf("zi" to 5)), listOf("zhong", "xiong", "xin", "yin", "zi", "yi", "xi")),
            Triple("xiong taken once for all five keys: over zhong", mapOf("94664" to mapOf("xiong" to 1)), listOf("xiong", "zhong", "xin", "yin", "yi", "xi", "zi")),
        )
        assertRows(rows, { it.first }) { (_, taken, want) ->
            assertEquals(want, syllablesOf(bar("94664", taken, data = zhong)))
        }
        // the best reading's shorter syllable over the longer, the rest as they were
        assertEquals(listOf("xi", "zhong", "xiong", "xin", "yin", "yi", "zi"), syllablesOf(bar("94664", emptyMap(), best = "xi", data = zhong)))
    }

    @Test
    fun theFirstKeysInitialsThenItsLettersComeLast() {
        val bar = bar("94664", emptyMap(), data = zhong)
        val initials = bar.dropWhile { it.length > 1 }.filter { it[0].isLowerCase() }
        assertTrue(bar.toString(), initials.isNotEmpty() && initials.all { it.length == 1 && it[0] in "wxyz" })
        // the key's own letters after them, in capitals
        assertEquals(listOf("W", "X", "Y", "Z"), bar.takeLast(4))
    }

    // the 14 keys: their codes found as the keys, through the segmenter's isKey
    @Test
    fun onTheFourteenKeysTheFirstKeysAreOfferedTakenAndGivenBack() {
        val g14 = NineKeyLetters.G14
        val segmenter = T9Segmenter(abbreviations = false, letters = g14)
        val typed = g14.typings("nin").single() // BN UI BN
        val input = StringBuilder(typed)
        val pressed = PressedKeys()
        pressed.insert(0, typed, input = "", letters = g14)
        val keys = NineKeys(data, g14, pressed, segmenter::isKey)
        keys.offer(input, 0, segmenter.segment(input.toString()))
        // BN UI BN is nin or bin, not min (M is a key of its own); 您 the commoner
        assertEquals("nin", keys.offered.first())
        assertTrue(keys.offered.toString(), "bin" in keys.offered && "min" !in keys.offered)
        assertEquals(listOf("b", "n", "B", "N"), keys.offered.takeLast(4))
        val at = keys.take(input, keys.offered.indexOf("nin"), keys.id, cursor = input.length)
        assertEquals("nin'", input.toString())
        assertEquals(input.length, at)
        assertEquals(0, keys.giveBack(input))
        assertEquals(typed, input.toString())
    }

    // the best reading is not noted, so the rule is what orders
    private fun offeredTapped(first: Float): List<String> {
        val g14 = NineKeyLetters.G14
        val segmenter = T9Segmenter(abbreviations = false, letters = g14)
        val typed = g14.typings("nin").single() // BN UI BN
        val pressed = PressedKeys()
        for ((k, c) in typed.withIndex()) pressed.insert(k, c.toString(), tapAt = if (k == 0) first else Float.NaN, input = typed.take(k), letters = g14)
        val keys = NineKeys(data, g14, pressed, segmenter::isKey)
        keys.offer(StringBuilder(typed), 0, segmenter.segment(typed))
        return keys.offered.filter { it == "nin" || it == "bin" }
    }

    @Test
    fun aSyllableATapClearlyGoesAgainstComesAfterTheRest() {
        assertEquals(listOf("nin", "bin"), offeredTapped(Float.NaN))
        assertEquals(listOf("bin", "nin"), offeredTapped(0.25f))
        assertEquals(listOf("bin", "nin"), offeredTapped(0f))
        for (at in listOf(7 / 16f, 0.5f, 9 / 16f, 0.75f)) assertEquals("$at", listOf("nin", "bin"), offeredTapped(at))
    }

    // [input] of [segmenter]'s keys, its key at [index] tapped at [tap]: the bar
    private fun offeredOn(data: PinyinData, segmenter: KeyedSegmenter, input: String, index: Int, tap: Float): List<String> {
        val pressed = PressedKeys()
        for ((k, c) in input.withIndex()) pressed.insert(k, c.toString(), tapAt = if (k == index) tap else Float.NaN, input = input.take(k), letters = segmenter.letters)
        val keys = NineKeys(data, segmenter.letters, pressed, segmenter::isKey)
        keys.offer(StringBuilder(input), 0, segmenter.segment(input))
        return keys.offered
    }

    // a layout's own key of two rows (pq rs): a tap low on its left is r's, the bar and the graph weigh p against it
    @Test
    fun aTapAcrossAndDownWeighsTheLetterTappedOn() {
        val groups = listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m", "pq rs")
        val letters = NineKeyLetters.custom(groups)
        val segmenter = T9Segmenter(abbreviations = false, letters = letters)
        val data = pinyinDataOf(Triple("皮", "pi", -2f), Triple("日", "ri", -3f))
        val input = "${letters.codes[14]}${letters.codes[3]}"
        // 皮 the commoner: pi first with no place, and with a tap on p's cell
        assertEquals(listOf("pi", "ri"), offeredOn(data, segmenter, input, 0, Float.NaN).filter { it == "pi" || it == "ri" })
        assertEquals(listOf("pi", "ri"), offeredOn(data, segmenter, input, 0, NineKeyLetters.place(0.125f, 0.125f)).filter { it == "pi" || it == "ri" })
        val low = NineKeyLetters.place(0.125f, 0.875f)
        assertEquals(listOf("ri", "pi"), offeredOn(data, segmenter, input, 0, low).filter { it == "pi" || it == "ri" })
        val graph = segmenter.segment(input, floatArrayOf(low, Float.NaN))
        val against = (0 until graph.edgeCount).flatMap { e -> (0 until graph.matches(e).size).map { Syllables.spelling(graph.matches(e).syllable(it)) to graph.against(e, it) } }.toMap()
        assertEquals(0f, against.getValue("ri"), 0f)
        assertTrue(against.toString(), against.getValue("pi") > 0.5f)
    }

    private class OwnPresses(val why: String, val segmenter: KeyedSegmenter, val input: String, val index: Int, val tap: Float)

    @Test
    fun aTapIsWeighedOnlyAgainstTheSyllablesOwnPresses() {
        val zhong = pinyinDataOf(Triple("中", "zhong", -2f), Triple("吃", "chi", -3f))
        val g18 = GroupedShuangpinSegmenter(ShuangpinScheme.ZIRANMA, NineKeyLetters.G18)
        val g14 = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G14)
        val rows = listOf(
            OwnPresses(
                "18 keys: 双拼's zhong is 2 keys and 5 letters, chi's IO next tapped on i's side; catches letters " +
                    "counted as presses (双拼's 18 keys send no place, so the tap is given here)",
                g18, "vsii".map { NineKeyLetters.G18.key(it) }.joinToString(""), 2, 0f,
            ),
            OwnPresses(
                "14 keys, which do send a place: zhong spans ZX GH OP BN GH, chi's CV next tapped on v's side; letters " +
                    "are presses here, so this catches only a span past the syllable",
                g14, NineKeyLetters.G14.typings("zhongchi").first(), 5, 1f,
            ),
        )
        assertRows(rows, { it.why }) {
            val untapped = offeredOn(zhong, it.segmenter, it.input, it.index, Float.NaN)
            assertTrue(untapped.toString(), "zhong" in untapped)
            assertEquals(untapped, offeredOn(zhong, it.segmenter, it.input, it.index, it.tap))
        }
    }

    @Test
    fun aTapOnUeIsWeighedAsOnU() {
        // üe typed ue (L UI ER): UI tapped on i's side goes against lve as against u, 略 the commoner
        val lve = pinyinDataOf(Triple("略", "lve", -2f), Triple("列", "lie", -3f))
        val g14 = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G14)
        val lue = NineKeyLetters.G14.typings("lue").first()
        assertEquals(listOf("lve", "lie"), offeredOn(lve, g14, lue, 1, Float.NaN).filter { it == "lve" || it == "lie" })
        assertEquals(listOf("lie", "lve"), offeredOn(lve, g14, lue, 1, 1f).filter { it == "lve" || it == "lie" })
    }
}
