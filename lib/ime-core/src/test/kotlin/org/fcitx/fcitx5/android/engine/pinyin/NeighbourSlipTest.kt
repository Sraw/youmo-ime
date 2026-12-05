/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme.Companion.MICROSOFT
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme.Companion.XIAOHE
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme.Companion.ZIRANMA
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes.G14
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes.G18
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes.NINE
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes.QWERTY
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes.tap
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes.touchesAt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** A key read as the key next to it by where it was tapped. */
class NeighbourSlipTest {

    private val cost = SlipCost()

    // the slips of [g] from [at] to [to]: each syllable spelt with its cost, as `hao:-1.2`
    private fun SyllableGraph.slipsOf(at: Int, to: Int): Map<String, Float> {
        val out = HashMap<String, Float>()
        for (e in edges(at)) {
            if (to(e) != to || !isSlip(e)) continue
            val m = matches(e)
            for (i in 0 until m.size) out[Syllables.spelling(m.syllable(i))] = slipCost(e, i)
        }
        return out
    }

    // how far each reading of [g] from [at] to [to], slip or not, goes against where the taps fell, as `sa:0.9`
    private fun SyllableGraph.againstOf(at: Int, to: Int): Map<String, Float> {
        val out = HashMap<String, Float>()
        for (e in edges(at)) {
            if (to(e) != to) continue
            val m = matches(e)
            for (i in 0 until m.size) out[Syllables.spelling(m.syllable(i))] = against(e, i)
        }
        return out
    }

    private fun SyllableGraph.anySlip() = (0 until edgeCount).any(::isSlip)

    @Test
    @Uat("SP-38", "SP-39", "SP-40")
    fun aSlipCostsByHowFarTheTapIsFromTheKeyMeant() {
        val g = tap(QWERTY, 'g')
        val h = g.near('h')!!
        // in the middle the key next to it costs more than the floor lets through; at its edge, little
        assertTrue(cost.of(g, h, legal = false).let { it < -3f && it > -4f })
        assertTrue(cost.of(g.copy(dx = 0.45f), h, legal = false) > -0.5f)
        assertTrue(cost.of(g, h, legal = true).isNaN())
        assertEquals(cost.of(g.copy(dx = 0.45f), h, legal = false) - 2f, cost.of(g.copy(dx = 0.45f), h, legal = true), 1e-4f)
        // a key above or below, a key height away, is read only near that edge
        assertTrue(cost.of(g, g.near('t')!!, legal = false).isNaN())
        assertFalse(cost.of(g.copy(dy = -0.45f, dx = -0.2f), g.near('t')!!, legal = false).isNaN())
    }

    @Test
    fun aSlipIsNeverLikelierThanTheKeyHit() {
        val g = tap(QWERTY, 'g', dx = 0.9f)
        assertEquals(0f, cost.of(g, g.near('h')!!, legal = false), 0f)
        val wide = Touch(0.4f, 0f, 36f, 50f, listOf(Near('x', 1.5f, 0f, nw = 2f)))
        assertTrue(cost.of(wide, wide.near[0], legal = false) <= 0f)
    }

    @Test
    fun theKeysAroundAKeyAreThoseBesideItAndThoseAboveAndBelowOverlappingIt() {
        assertEquals("fhtyv".toSet(), QWERTY.around('g').map { it.char }.toSet())
        assertEquals("bmj".toSet(), QWERTY.around('n').map { it.char }.toSet())
        assertEquals("aw".toSet(), QWERTY.around('q').map { it.char }.toSet())
        // the nine keys: no 1 nor 0 among them; 9 has 6 above and 8 beside
        assertEquals("68".toSet(), NINE.around('9').map { it.char }.toSet())
        val apart = KeyBoxes(mapOf('a' to KeyBoxes.Box(0f, 0f, 30f, 50f), 'b' to KeyBoxes.Box(36f, 0f, 66f, 50f)))
        assertEquals(listOf('b'), apart.around('a').map { it.char })
        val n = QWERTY.around('g').first { it.char == 'h' }
        assertEquals(1f, n.nx, 1e-4f)
        assertEquals(0f, n.ny, 1e-4f)
        // x two rows high is in both rows; the rows stay above and below each other
        val box = { col: Int, row: Int, rows: Int -> KeyBoxes.Box(col * 40f, row * 50f, (col + 1) * 40f, (row + rows) * 50f) }
        val tall = KeyBoxes(
            mapOf(
                'a' to box(0, 0, 1), 'b' to box(1, 0, 1), 'c' to box(2, 0, 1),
                'd' to box(0, 1, 1), 'e' to box(1, 1, 1), 'x' to box(2, 1, 2),
                'f' to box(0, 2, 1), 'g' to box(1, 2, 1),
            ),
        )
        assertEquals("ceg".toSet(), tall.around('x').map { it.char }.toSet())
        assertEquals("bdgx".toSet(), tall.around('e').map { it.char }.toSet())
        assertEquals("efx".toSet(), tall.around('g').map { it.char }.toSet())
        assertEquals("ace".toSet(), tall.around('b').map { it.char }.toSet())
    }

    @Test
    @Uat("PY-137")
    fun fullPinyinReadsAKeyAsTheOneItWasTappedTowards() {
        val segmenter = PinyinSegmenter(neighbours = true)
        val towardA = segmenter.segment("nihso", null, touchesAt(5, 3, tap(QWERTY, 's', dx = -0.45f)))
        assertTrue(towardA.slipsOf(2, 5).containsKey("hao"))
        // tapped toward d it is no hao, though as typed hso spells nothing
        val towardD = segmenter.segment("nihso", null, touchesAt(5, 3, tap(QWERTY, 's', dx = 0.45f)))
        assertFalse(towardD.slipsOf(2, 5).containsKey("hao"))
        // 全拼 reads no slip past -1.75, the loosest floor that turns no on-target sentence wrong
        assertFalse(segmenter.segment("nihso", null, touchesAt(5, 3, tap(QWERTY, 's'))).slipsOf(2, 5).containsKey("hao"))
        val middle = PinyinSegmenter(neighbours = true, slipCost = SlipCost()).segment("nihso", null, touchesAt(5, 3, tap(QWERTY, 's'))).slipsOf(2, 5)
        assertTrue(middle.getValue("hao").let { it < -3f && it >= -4f })
    }

    @Test
    @Uat("PY-137")
    fun aLegalSlipIsReadOnlyNearTheKeyMeant() {
        // 全拼 reads none: a legal slip costs 2 more, past its floor -1.75 wherever the tap fell
        val full = PinyinSegmenter(neighbours = true)
        assertFalse(full.segment("tade", null, touchesAt(4, 0, tap(QWERTY, 't', dx = 0.49f))).anySlip())
        // a slip that also spells costs 2 more than one that spells nothing
        val segmenter = PinyinSegmenter(neighbours = true, slipCost = SlipCost())
        assertFalse(segmenter.segment("tade", null, touchesAt(4, 0, tap(QWERTY, 't'))).anySlip())
        val near = segmenter.segment("tade", null, touchesAt(4, 0, tap(QWERTY, 't', dx = 0.35f))).slipsOf(0, 2)
        assertTrue(near.getValue("ya") < -2f)
        assertEquals(setOf("ya"), near.keys)
    }

    @Test
    @Uat("PY-138", "SP-41")
    fun consonantsAloneReadAsTypedWhereTappedInTheMiddle() {
        val segmenter = PinyinSegmenter(neighbours = true)
        // 你看完了: kw is 简拼, no ke where k and w were tapped in the middle
        val touches = "nikwl".map { tap(QWERTY, it) }.toTypedArray<Touch?>()
        assertTrue(segmenter.segment("nikwl", null, touches).slipsOf(2, 4).isEmpty())
        // with no place, every slip but for consonants alone: nihso is nihao, kw is no ke
        assertTrue(segmenter.segment("nihso").slipsOf(2, 5).containsKey("hao"))
        assertTrue(segmenter.segment("nikwl").slipsOf(2, 4).isEmpty())
    }

    @Test
    @Uat("PY-139")
    fun withNoPlaceALegalSlipIsNotRead() {
        val segmenter = PinyinSegmenter(neighbours = true)
        assertFalse(segmenter.segment("ta").anySlip())
        // not at the end, where a syllable still growing reads no slip anyway: ta spells, so no ya nor ra
        val tade = segmenter.segment("tade")
        assertFalse(tade.edges(0).any { tade.isSlip(it) && tade.to(it) == 2 })
        assertEquals(-2f, segmenter.segment("nihap").slipsOf(2, 5).getValue("hao"), 0f)
    }

    @Test
    fun aSlipSaysWhichKeyItReadAsWhich() {
        val g = PinyinSegmenter(neighbours = true).segment("nihso", null, touchesAt(5, 3, tap(QWERTY, 's', dx = -0.45f)))
        val e = g.edges(2).first { g.isSlip(it) && g.to(it) == 5 }
        val i = (0 until g.matches(e).size).first { Syllables.spelling(g.matches(e).syllable(it)) == "hao" }
        assertEquals(1, g.slips(e)!!.at(i))
        assertEquals('a', g.slips(e)!!.meant(i))
    }

    @Test
    fun aSlipIsNoSyllableTypedWhole() {
        val g = PinyinSegmenter(neighbours = true).segment("nihap")
        assertTrue(g.hasOtherReadings)
        assertFalse(g.readsWhole(0, 5))
        assertFalse(g.withoutOtherReadings().anySlip())
        // nor tells of other readings, so asked again is itself, not copied once more
        assertFalse(g.withoutOtherReadings().hasOtherReadings)
        assertSame(g.withoutOtherReadings(), g.withoutOtherReadings().withoutOtherReadings())
        val typed = PinyinSegmenter(neighbours = true).segment("nihao")
        assertTrue(typed.readsWhole(0, 5))
    }

    // one shape, but a test each: each is its own UAT case's JVM check
    @Test
    @Uat("SP-38")
    fun shuangpinReadsTwoKeysWithOneSlippedWhereTapped() {
        val xiaohe = ShuangpinSegmenter(XIAOHE, neighbours = true)
        assertTrue(xiaohe.segment("ta", null, touchesAt(2, 0, tap(QWERTY, 't', dx = 0.35f))).slipsOf(0, 2).containsKey("ya"))
        assertFalse(xiaohe.segment("ta", null, touchesAt(2, 0, tap(QWERTY, 't'))).anySlip())
        assertFalse(xiaohe.segment("ta").anySlip())
        assertFalse(ShuangpinSegmenter(XIAOHE).segment("ta", null, touchesAt(2, 0, tap(QWERTY, 't', dx = 0.35f))).anySlip())
    }

    // q is iu, s is ong in each scheme
    @Test
    @Uat("SP-38", "SP-39", "SP-40")
    fun eachShuangpinSchemeReadsTheKeyTappedTowards() {
        for ((name, scheme) in listOf("小鹤" to XIAOHE, "自然码" to ZIRANMA, "微软" to MICROSOFT)) {
            val sp = ShuangpinSegmenter(scheme, neighbours = true)
            val q = tap(QWERTY, 'q', dx = 0.1f, dy = 0.42f)
            assertTrue(name, sp.segment("tq", null, touchesAt(2, 1, q)).slipsOf(0, 2).containsKey("ta"))
            assertFalse(name, sp.segment("tq", null, touchesAt(2, 1, tap(QWERTY, 'q'))).anySlip())
            val s = tap(QWERTY, 's', dx = -0.4f)
            assertTrue(name, sp.segment("ts", null, touchesAt(2, 1, s)).slipsOf(0, 2).containsKey("ta"))
            assertFalse(name, sp.segment("ts", null, touchesAt(2, 1, tap(QWERTY, 's'))).anySlip())
        }
    }

    @Test
    @Uat("T9-66", "ST-136")
    fun theNineKeysReadADigitAsTheOneItWasTappedTowards() {
        val nine = T9Segmenter(abbreviations = false, neighbours = true)
        // 99 spells nothing; the second 9 tapped near 6 above it is 96: wo, yo
        val near = nine.segment("99", null, touchesAt(2, 1, tap(NINE, '9', dy = -0.4f))).slipsOf(0, 2)
        assertTrue(near.keys.toString(), "wo" in near.keys)
        assertTrue(nine.segment("99", null, touchesAt(2, 1, tap(NINE, '9'))).slipsOf(0, 2).isEmpty())
        assertFalse(nine.segment("99").anySlip())
    }

    @Test
    fun theNineKeysReadNoSlipCostingUnderMinusThree() {
        fun at(dy: Float) = tap(NINE, '9', dy = dy)
        // the second 9 tapped up towards 6 so that 96 (wo) costs between -4 and -3
        val dy = (0..50).map { -it / 100f }.first { SlipCost().of(at(it), at(it).near('6')!!, legal = false) in -4f..-3.2f }
        val floorFour = T9Segmenter(abbreviations = false, neighbours = true, slipCost = SlipCost())
        assertTrue("wo" in floorFour.segment("99", null, touchesAt(2, 1, at(dy))).slipsOf(0, 2))
        assertFalse("wo" in T9Segmenter(abbreviations = false, neighbours = true).segment("99", null, touchesAt(2, 1, at(dy))).slipsOf(0, 2))
        // the 14 keys keep -4: BN tapped towards M so that men (legal: ben spells) costs between -4 and -3 still reads it
        fun bn(dx: Float) = tap(G14, g14Code('b'), dx = dx)
        val m = g14Code('m')
        val dx = (0..50).map { it / 100f }.first { SlipCost().of(bn(it), bn(it).near(m)!!, legal = true) in -4f..-3.2f }
        val keys = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G14, neighbours = true)
        val slips = keys.segment(g14("b e b"), floatArrayOf(0.95f, Float.NaN, Float.NaN), touchesAt(3, 0, bn(dx))).slipsOf(0, 3)
        assertTrue(slips.toString(), slips.getValue("men") < -3f)
    }

    @Test
    @Uat("PY-141")
    fun theFourteenKeysReadAKeyAsTheOneNextToItAndWeighItsLetters() {
        val keys = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G14, neighbours = true)
        val typed = g14("b e b")
        // BN tapped at its right edge, toward M: men, though ben spells as typed
        val bn = tap(G14, g14Code('b'), dx = 0.45f)
        val taps = floatArrayOf(0.95f, Float.NaN, Float.NaN)
        val g = keys.segment(typed, taps, touchesAt(3, 0, bn))
        assertTrue(g.slipsOf(0, 3).containsKey("men"))
        assertFalse(keys.segment(typed, taps, touchesAt(3, 0, tap(G14, g14Code('b')))).anySlip())
    }

    // FG is wider than RT above it
    @Test
    @Uat("PY-142")
    fun theEighteenKeysReadAKeyAsTheOneNextToIt() {
        val keys = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G18, neighbours = true)
        val b = NineKeyLetters.G18.key('b')
        val typed = g18("b e b")
        assertTrue(keys.segment(typed, null, touchesAt(3, 0, tap(G18, b, dx = 0.45f))).slipsOf(0, 3).containsKey("men"))
        assertFalse(keys.segment(typed, null, touchesAt(3, 0, tap(G18, b))).anySlip())
        val fg = tap(G18, NineKeyLetters.G18.key('f'), dx = -0.45f)
        assertEquals(6f / 7, fg.near(NineKeyLetters.G18.key('r'))!!.nw, 0.01f)
        assertTrue(keys.segment(g18("f a"), null, touchesAt(2, 0, fg)).slipsOf(0, 2).containsKey("sa"))
    }

    // FG tapped toward SD is put onto SD's right edge: sa goes nearly a whole against s, da none
    @Test
    @Uat("PY-152")
    fun theEighteenKeysWeighTheLettersOfTheKeySlippedToByWhereTheTapFell() {
        val keys = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G18, neighbours = true)
        val fg = tap(G18, NineKeyLetters.G18.key('f'), dx = -0.45f)
        val typed = g18("f a")
        fun against(taps: FloatArray?) = keys.segment(typed, taps, touchesAt(2, 0, fg)).againstOf(0, 2)
        val placed = against(floatArrayOf(0.05f, Float.NaN))
        assertTrue(placed.toString(), placed.getValue("sa") > 0.8f)
        assertEquals(0f, placed.getValue("da"), 1e-4f)
        assertEquals(0f, placed.getValue("fa"), 1e-4f)
        assertEquals(0.9f, placed.getValue("ga"), 1e-4f)
        val none = against(null)
        assertTrue(none.toString(), listOf("sa", "da", "fa", "ga").all { none.getValue(it) == 0f })
    }

    // a one-letter key's place puts a slip onto the near half of the key beside; its own place weighs nothing
    @Test
    @Uat("PY-152")
    fun aKeyOfOneLetterHasItsPlaceForASlipFromItAlone() {
        val keys = T9Segmenter(abbreviations = false, letters = NineKeyLetters.G18, neighbours = true)
        fun against(typed: String, taps: FloatArray, touches: Array<Touch?>?) = keys.segment(typed, taps, touches).againstOf(0, 2)
        val a = tap(G18, NineKeyLetters.G18.key('a'), dx = 0.45f)
        val slipped = against(g18("a a"), floatArrayOf(0.95f, 0.5f), touchesAt(2, 0, a))
        assertTrue(slipped.toString(), slipped.getValue("da") > 0.8f)
        assertEquals(0f, slipped.getValue("sa"), 1e-4f)
        val l = against(g18("l a"), floatArrayOf(1f, 0.5f), null)
        assertEquals(0f, l.getValue("la"), 1e-4f)
    }

    // 小鹤 xo, rm make no syllable: with 简拼 off and the switch on, a tap mid-key reads the key beside it (xp 谢, tm 天)
    @Test
    @Uat("SP-92")
    fun unpairedKeysReadAMidKeySlipOnlyWithTheSwitchOnAndInitialsAloneOff() {
        fun sp(unpaired: Boolean, alone: Boolean) = ShuangpinSegmenter(XIAOHE, neighbours = true, initialsAlone = alone, unpairedSlips = unpaired)
        val o = touchesAt(2, 1, tap(QWERTY, 'o'))
        val r = touchesAt(2, 0, tap(QWERTY, 'r'))
        val on = sp(unpaired = true, alone = false)
        assertTrue(on.segment("xo", null, o).slipsOf(0, 2).containsKey("xie"))
        assertTrue(on.segment("rm", null, r).slipsOf(0, 2).containsKey("tian"))
        // mid-key costs the tap alone, the same as a slip that never read as typed
        assertEquals(cost.of(tap(QWERTY, 'o'), tap(QWERTY, 'o').near('p')!!, legal = false), on.segment("xo", null, o).slipsOf(0, 2).getValue("xie"), 1e-4f)
        assertFalse(sp(unpaired = false, alone = false).segment("xo", null, o).anySlip())
        // 简拼 on: the switch does nothing
        assertFalse(sp(unpaired = true, alone = true).segment("xo", null, o).anySlip())
        assertFalse(sp(unpaired = true, alone = true).segment("rm", null, r).anySlip())
        // a pair as typed (dq diu, dw dei beside it), or a, e, o alone then the next (ag: a, then g), keeps the cost: mid-key reads nothing
        assertFalse(on.segment("dq", null, touchesAt(2, 1, tap(QWERTY, 'q'))).anySlip())
        assertFalse(on.segment("ag", null, touchesAt(2, 1, tap(QWERTY, 'g'))).anySlip())
        // no tap place: nothing
        assertFalse(on.segment("xo").anySlip())
    }

    // 小鹤 18 keys: FG Q is no pair (fiu, giu); Q tapped a fifth off its middle reads as WE (fw fei), past the floor (-5) with the cost
    @Test
    @Uat("SP-92")
    fun unpairedGroupsReadAMidKeySlipToo() {
        val l = NineKeyLetters.G18
        val typed = "fq".map(l::key).joinToString("")
        val q = touchesAt(2, 1, tap(G18, l.key('q'), dx = 0.2f))
        fun keys(unpaired: Boolean, alone: Boolean) = GroupedShuangpinSegmenter(XIAOHE, l, neighbours = true, initialsAlone = alone, unpairedSlips = unpaired)
        assertTrue(keys(unpaired = true, alone = false).segment(typed, null, q).slipsOf(0, 2).containsKey("fei"))
        assertFalse(keys(unpaired = false, alone = false).segment(typed, null, q).slipsOf(0, 2).containsKey("fei"))
        assertFalse(keys(unpaired = true, alone = true).segment(typed, null, q).slipsOf(0, 2).containsKey("fei"))
    }

    // 微软 has no 14 keys
    @Test
    @Uat("SP-48", "SP-49")
    fun shuangpinsEighteenAndFourteenKeysReadAGroupAsTheOneNextToIt() {
        for ((letters, board) in listOf(NineKeyLetters.G18 to G18, NineKeyLetters.G14 to G14)) {
            val schemes = listOf("小鹤" to XIAOHE, "自然码" to ZIRANMA) + if (letters == NineKeyLetters.G18) listOf("微软" to MICROSOFT) else emptyList()
            for ((name, scheme) in schemes) {
                val what = "$name ${letters.tag()}"
                val keys = GroupedShuangpinSegmenter(scheme, letters, neighbours = true)
                val typed = "bf".map(letters::key).joinToString("")
                val edge = touchesAt(2, 0, tap(board, letters.key('b'), dx = 0.45f))
                assertTrue(what, keys.segment(typed, null, edge).slipsOf(0, 2).containsKey("men"))
                assertFalse(what, keys.segment(typed, null, touchesAt(2, 0, tap(board, letters.key('b')))).anySlip())
                assertFalse(what, keys.segment(typed).anySlip())
                assertFalse(what, GroupedShuangpinSegmenter(scheme, letters).segment(typed, null, edge).anySlip())
            }
        }
    }

    // no slip costing under -3, as on pinyin's nine keys
    @Test
    @Uat("SP-50")
    fun shuangpinsNineKeysReadADigitAsTheOneItWasTappedTowards() {
        val keys = GroupedShuangpinSegmenter(XIAOHE, NineKeyLetters.NINE_SP, neighbours = true)
        val typed = "99".map(TouchBoxes::nineSp).joinToString("")
        fun at(dy: Float) = touchesAt(2, 1, tap(TouchBoxes.NINE_SP, TouchBoxes.nineSp('9'), dy = dy))
        assertTrue("wo" in keys.segment(typed, null, at(-0.45f)).slipsOf(0, 2))
        assertFalse(keys.segment(typed, null, at(0f)).anySlip())
        assertFalse(keys.segment(typed).anySlip())
        assertFalse("wo" in keys.segment(typed, null, at(-0.4f)).slipsOf(0, 2))
        val floorFour = GroupedShuangpinSegmenter(XIAOHE, NineKeyLetters.NINE_SP, neighbours = true, slipCost = SlipCost())
        assertTrue("wo" in floorFour.segment(typed, null, at(-0.4f)).slipsOf(0, 2))
    }

    // tone keys are no neighbours; ㄇㄚ spells ma, so na (2 more) is past 大千's floor
    @Test
    @Uat("PY-150")
    fun dachenReadsASymbolAsTheOneNextToIt() {
        val keys = T9Segmenter(abbreviations = false, letters = ZhuyinKeys.DACHEN, neighbours = true)
        val f = ZhuyinKeys.symbolCode('ㄈ')
        val typed = "$f${ZhuyinKeys.symbolCode('ㄧ')}"
        assertTrue(keys.segment(typed, null, touchesAt(2, 0, tap(TouchBoxes.DACHEN, f, dx = 0.45f))).slipsOf(0, 2).containsKey("li"))
        assertFalse(keys.segment(typed, null, touchesAt(2, 0, tap(TouchBoxes.DACHEN, f))).anySlip())
        assertFalse(keys.segment(typed).anySlip())
        assertFalse(T9Segmenter(abbreviations = false, letters = ZhuyinKeys.DACHEN).segment(typed, null, touchesAt(2, 0, tap(TouchBoxes.DACHEN, f, dx = 0.45f))).anySlip())
        val m = ZhuyinKeys.symbolCode('ㄇ')
        assertFalse(keys.segment("$m${ZhuyinKeys.symbolCode('ㄚ')}", null, touchesAt(2, 0, tap(TouchBoxes.DACHEN, m, dx = 0.49f))).anySlip())
        // ㄉ, between ㄅ and ˇ on the number row: ˇ to its right no neighbour, ㄅ to its left one
        val d = tap(TouchBoxes.DACHEN, ZhuyinKeys.symbolCode('ㄉ'))
        assertNull(d.near(ZhuyinKeys.toneCode(3)))
        assertTrue(d.near(ZhuyinKeys.symbolCode('ㄅ')) != null)
    }

    // a little in (-0.45) is past the floor
    @Test
    @Uat("PY-151")
    fun zhuyinsNineKeysReadAGroupAsTheOneNextToIt() {
        val keys = T9Segmenter(abbreviations = false, letters = ZhuyinKeys.NINE, neighbours = true)
        val r = ZhuyinKeys.groupCode(10)
        val typed = "$r${ZhuyinKeys.groupCode(0)}"
        val slips = keys.segment(typed, null, touchesAt(2, 0, tap(TouchBoxes.ZHUYIN_NINE, r, dx = -0.49f))).slipsOf(0, 2)
        assertTrue(slips.toString(), slips.keys.containsAll(listOf("fa", "la")))
        assertFalse(keys.segment(typed, null, touchesAt(2, 0, tap(TouchBoxes.ZHUYIN_NINE, r, dx = -0.45f))).anySlip())
        assertFalse(keys.segment(typed, null, touchesAt(2, 0, tap(TouchBoxes.ZHUYIN_NINE, r))).anySlip())
        assertFalse(keys.segment(typed).anySlip())
    }

    @Test
    fun aTapIsPutOntoTheKeyMeantAtItsEdgeNearestTheKeyHit() {
        val near = Near('m', 1f, 0f)
        // a tap at the right edge of the key hit is at the left of the one to its right
        assertEquals(0f, T9Segmenter.placeOn(Touch(0.45f, 0f, 72f, 50f), near, 0.9f), 0.06f)
        assertNull(Touch(0f, 0f, 1f, 1f).near('x'))
    }

    // along WE's stacked letters the tap is near the top, so W
    @Test
    fun aSlipOntoAKeyWhoseLettersAreStackedIsPlacedDownIt() {
        val we = NineKeyLetters.G18.key('w')
        val touch = Touch(-0.45f, -0.4f, 36f, 50f)
        val stacked = T9Segmenter.placeOn(touch, Near(we, -1f, 0f, stacked = true), 0.1f)
        assertEquals(0.1f, stacked, 0.01f)
        assertEquals(0f, NineKeyLetters.G18.against(we, 0, stacked), 0f)
        assertTrue(NineKeyLetters.G18.against(we, 1, stacked) > 0f)
        val across = T9Segmenter.placeOn(touch, Near(we, -1f, 0f), 0.1f)
        assertEquals(1f, across, 0.06f)
        assertTrue(NineKeyLetters.G18.against(we, 0, across) > 0f)
        // a place of two dimensions (a layout's own groups, whose rows the engine has) stays both
        val both = T9Segmenter.placeOn(touch, Near(we, -1f, 0f, stacked = true), NineKeyLetters.place(0.1f, 0.1f))
        assertEquals(NineKeyLetters.place(1f, 0.1f), both, 0.06f)
    }

    // the gap between halves is too far to be read
    @Test
    fun aKeyOnBothHalvesHasTheNeighboursOfTheCopyTapped() {
        val box = { x: Float -> KeyBoxes.Box(x, 0f, x + 40f, 56f) }
        val keys = listOf('f' to box(0f), 'g' to box(40f), 'g' to box(200f), 'h' to box(240f))
        val left = KeyBoxes.touch(keys, 1, 79f, 28f)!!
        assertEquals(-1f, left.near('f')!!.nx, 1e-6f)
        assertTrue(cost.of(left, left.near('h')!!, legal = false).isNaN())
        val right = KeyBoxes.touch(keys, 2, 230f, 28f)!!
        assertEquals(1f, right.near('h')!!.nx, 1e-6f)
        assertTrue(cost.of(right, right.near('f')!!, legal = false).isNaN())
        assertEquals(0.25f, right.dx, 1e-6f)
        assertNull(KeyBoxes.touch(keys, 4, 0f, 0f))
    }

    // an evaluation set's column: written and read back the same, a key around it a 微软 `;` too
    @Test
    fun aTouchAsTextReadsBackTheSame() {
        val t = TouchBoxes.tap(TouchBoxes.QWERTY_SEMICOLON, 'l', dx = 0.3f, dy = -0.1f)
        assertTrue(t.near.any { it.char == ';' })
        assertEquals(t, Touch.parse(t.text()))
        assertNull(Touch.parse("0.1,0.2"))
        assertNull(Touch.parse("0,0,40,56|x"))
    }

    // what reads the input as typed drops slips by their edge
    @Test
    fun slipReadingsAreEdgesOfTheirOwn() {
        val graphs = listOf(
            PinyinSegmenter(neighbours = true).segment("nihso", null, touchesAt(5, 3, tap(QWERTY, 's', dx = -0.45f))),
            PinyinSegmenter(neighbours = true, slipCost = SlipCost()).segment("tama", null, touchesAt(4, 0, tap(QWERTY, 't', dx = 0.4f))),
            ShuangpinSegmenter(XIAOHE, neighbours = true, slipCost = SlipCost()).segment("ta", null, touchesAt(2, 0, tap(QWERTY, 't', dx = 0.35f))),
            T9Segmenter(abbreviations = false, neighbours = true).segment("99", null, touchesAt(2, 1, tap(NINE, '9', dy = -0.4f))),
            NineKeyLetters.G18.let { l ->
                GroupedShuangpinSegmenter(XIAOHE, l, neighbours = true).segment("bf".map(l::key).joinToString(""), null, touchesAt(2, 0, tap(G18, l.key('b'), dx = 0.45f)))
            },
            ZhuyinKeys.symbolCode('ㄇ').let { m ->
                T9Segmenter(abbreviations = false, letters = ZhuyinKeys.DACHEN, neighbours = true, slipCost = SlipCost())
                    .segment("$m${ZhuyinKeys.symbolCode('ㄚ')}", null, touchesAt(2, 0, tap(TouchBoxes.DACHEN, m, dx = 0.45f)))
            },
        )
        for (g in graphs) {
            assertTrue(g.input, g.hasOtherReadings)
            for (e in 0 until g.edgeCount) {
                val m = g.matches(e)
                val neighbour = (0 until m.size).map { m.flags(it) and SyllableMatches.NEIGHBOUR != 0 }
                assertTrue("${g.input} ${g.text(e)}", if (g.isSlip(e)) neighbour.all { it } && m.size > 0 else neighbour.none { it })
            }
            assertFalse(g.input, (0 until g.withoutOtherReadings().edgeCount).any { g.withoutOtherReadings().isSlip(it) })
        }
    }
}
