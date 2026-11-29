/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.input.voice.VoiceWriting.Problem
import org.fcitx.fcitx5.android.input.voice.VoiceWriting.Rule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceWritingTest {

    private val units = VoiceWriting(units = true, own = emptyList())

    private fun <I, O> rows(vararg rows: Pair<I, O>, f: (I) -> O) = assertRows(rows.toList(), { it.first.toString() }) { assertEquals(it.second, f(it.first)) }

    @Test
    fun unitsAfterANumberInDigitsAreWrittenAsSymbols() {
        rows(
            "这个药一次吃50毫克。" to "这个药一次吃50mg。",
            "3.5公斤" to "3.5kg",
            "5万平方米的厂房" to "5万m²的厂房",
            "今天20摄氏度" to "今天20℃",
            "1500米自由泳" to "1500m自由泳",
            "跑了10公里，喝了2升水" to "跑了10km，喝了2L水",
            "35毫米的镜头，1平方公里，3立方米，5毫升，4厘米，8千克，7克" to "35mm的镜头，1km²，3m³，5ml，4cm，8kg，7g",
        ) { units.write(it) }
    }

    @Test
    fun unitsNotAfterADigitOrInAWordOfTheirOwnStay() {
        rows(
            "一克拉的钻石" to "一克拉的钻石",
            "1克拉的钻石" to "1克拉的钻石",
            "近视400度" to "近视400度",
            "身高1米8" to "身高1米8",
            "3升级到4" to "3升级到4",
            "价格1升至" to "价格1升至",
            "几厘米" to "几厘米",
            "精确到厘米" to "精确到厘米",
            "一百米" to "一百米",
            "2米饭" to "2米饭",
            "15秒" to "15秒",
            "50%的人" to "50%的人",
        ) { units.write(it) }
    }

    @Test
    fun offWritesNothing() {
        assertEquals("50毫克", VoiceWriting(units = false, own = emptyList()).write("50毫克"))
        assertEquals("50毫克", VoiceWriting.NONE.write("50毫克"))
        assertTrue(VoiceWriting.NONE.isEmpty)
    }

    @Test
    fun theUsersRulesGoLongestFirstOnceAndOverThePresets() {
        val own = VoiceWriting(
            units = true,
            own = listOf(Rule("微信", "WeChat"), Rule("微信支付", "WeChat Pay"), Rule("毫克", "毫克"), Rule("WeChat", "x"), Rule("克", "g", afterNumber = true)),
        )
        rows(
            "发微信给我" to "发WeChat给我",
            "用微信支付吧" to "用WeChat Pay吧",
            // the user's said over the preset's
            "50毫克" to "50毫克",
            // what was written is not written again
            "微信" to "WeChat",
            "5克，克服" to "5g，克服",
            "5万克" to "5万g",
        ) { own.write(it) }
        assertEquals("WeChat和5g" to 2, own.written("微信和5克"))
        assertEquals("没有" to 0, own.written("没有"))
    }

    @Test
    fun afterANumberIsADigitRightBefore() {
        val own = VoiceWriting(units = false, own = listOf(Rule("度", "°", afterNumber = true)))
        rows("零下10度" to "零下10°", "一度" to "一度", "百度" to "百度", "10亿度" to "10亿°", "10万亿度" to "10万亿度") { own.write(it) }
    }

    @Test
    fun aRuleIsCheckedAsTheFileAndThePageKeepIt() {
        rows(
            ("" to "x") to Problem.NO_SAID,
            ("一二三四五六七八九十一二三四五六七" to "x") to Problem.SAID_TOO_LONG,
            ("一二三四五六七八九十一二三四五六" to "x") to null,
            ("微 信" to "x") to Problem.MARK_IN_SAID,
            ("微信。" to "x") to Problem.MARK_IN_SAID,
            ("微信" to "") to Problem.NO_WRITTEN,
            ("微信" to "x".repeat(33)) to Problem.WRITTEN_TOO_LONG,
            ("微信" to "We\tChat") to Problem.TAB_IN_WRITTEN,
            ("wifi" to "Wi-Fi") to null,
            ("5G" to "5G 网络") to null,
        ) { (said, written) -> VoiceWriting.problem(said, written) }
    }

    // contract: the file's header, TAB fields and 数字后 as VoiceWritingManager, the backup, uat/fixtures/voice-writing.txt and ime-eval's --writing read them
    @Test
    fun theFileReadsBackAsWritten() {
        val rules = listOf(Rule("微信", "WeChat"), Rule("克", "g", afterNumber = true))
        val text = VoiceWriting.format(rules, listOf("# mine"))
        assertEquals("# youmo-voice-writing 1\n微信\tWeChat\n克\tg\t数字后\n# mine\n", text)
        val read = VoiceWriting.parse(text)
        assertEquals(rules, read.rules)
        assertEquals(listOf("# mine"), read.unread)
        assertTrue(read.skipped.isEmpty() && !read.newer)
    }

    @Test
    fun linesThatDoNotReadAreSkippedAndKeptTheRestRead() {
        val read = VoiceWriting.parse("﻿# youmo-voice-writing 1\n微信\tWeChat\n微 信\tx\n克\tg\t也许\n空\n\n公斤 → kg\n微信\tWeixin\n")
        assertEquals(listOf(Rule("微信", "Weixin"), Rule("公斤", "kg")), read.rules)
        assertEquals(listOf(3 to Problem.MARK_IN_SAID, 4 to Problem.BAD_FLAG, 5 to Problem.NO_WRITTEN), read.skipped.map { it.line to it.problem })
        assertEquals(listOf("微 信\tx", "克\tg\t也许", "空"), read.unread)
        assertEquals("# youmo-voice-writing 1\n微信\tWeixin\n公斤\tkg\n微 信\tx\n克\tg\t也许\n空\n", VoiceWriting.format(read.rules, read.unread))
    }

    // contract: the version in the header, which this build and older ones read so
    @Test
    fun aLaterVersionReadsAsNone() {
        val read = VoiceWriting.parse("# youmo-voice-writing 2\n微信\tWeChat\t{\"new\": 1}\n")
        assertTrue(read.newer && read.rules.isEmpty())
        assertEquals(Problem.NEWER, read.skipped.single().problem)
        // an earlier or missing header reads as this one
        assertEquals(listOf(Rule("微信", "WeChat")), VoiceWriting.parse("微信\tWeChat").rules)
    }

    @Test
    fun atMostSoManyRules() {
        val text = (0..VoiceWriting.MAX_RULES).joinToString("\n") { "说$it\t写$it" }
        val read = VoiceWriting.parse(text)
        assertEquals(VoiceWriting.MAX_RULES, read.rules.size)
        assertEquals(Problem.TOO_MANY, read.skipped.single().problem)
    }

    @Test
    fun anImportReplacesTheSameSaidAndAddsTheRestTillFull() {
        val mine = listOf(Rule("微信", "WeChat"), Rule("克", "g"))
        val imported = VoiceWriting.importing(mine, listOf(Rule("克", "g", afterNumber = true), Rule("微信", "WeChat"), Rule("公斤", "kg")))
        assertEquals(listOf(Rule("微信", "WeChat"), Rule("克", "g", afterNumber = true), Rule("公斤", "kg")), imported.rules)
        assertEquals(1 to 1, imported.added to imported.updated)
        val full = (1..VoiceWriting.MAX_RULES).map { Rule("说$it", "写$it") }
        assertEquals(listOf(Rule("新", "x")), VoiceWriting.importing(full, listOf(Rule("新", "x"))).full)
    }

    @Test
    fun whatIsBeforeIsLookedAtNeitherWrittenNorMatchedAcross() {
        assertEquals("mg，" to 1, units.written("毫克，", before = "吃了50"))
        assertEquals("毫克", units.write("毫克", before = "50毫克，"))
        val own = VoiceWriting(units = false, own = listOf(Rule("微信", "WeChat")))
        assertEquals("信给我", own.write("信给我", before = "发微"))
        assertEquals("WeChat", own.write("微信", before = "发微"))
    }

    @Test
    fun aUsersOwnUnitAfterANumberKeepsThePresetsExceptions() = rows(
        "5克拉，3克隆" to "5克拉，3克隆",
        "1克2" to "1克2",
        "2克" to "2g",
    ) { VoiceWriting(units = false, own = listOf(Rule("克", "g", afterNumber = true))).write(it) }

    @Test
    fun aSaidWrittenAsItselfIsNoRewrite() {
        assertEquals("50毫克，5m" to 1, VoiceWriting(units = true, own = listOf(Rule("毫克", "毫克"))).written("50毫克，5米"))
    }

    // contract: the flag as the file writes it, as theFileReadsBackAsWritten
    @Test
    fun theFlagWrittenInTraditionalCharactersReadsAndIsWrittenBackSimplified() {
        val read = VoiceWriting.parse("克\tg\t數字後\n")
        assertEquals(listOf(Rule("克", "g", afterNumber = true)), read.rules)
        assertEquals("# youmo-voice-writing 1\n克\tg\t数字后\n", VoiceWriting.format(read.rules, read.unread))
    }

    @Test
    fun theHeaderIsFoundUnderCommentsAndLinesNotReadAreKeptAsTheyWere() {
        assertTrue(VoiceWriting.parse("# 我的\n# youmo-voice-writing 2\n微信\tWeChat\n").newer)
        val read = VoiceWriting.parse("# 我的\n# youmo-voice-writing 1\n微信\tWeChat\n  微 信\tx\t\n")
        assertEquals(listOf(Rule("微信", "WeChat")), read.rules)
        assertEquals(listOf("# 我的", "  微 信\tx\t"), read.unread)
    }
}
