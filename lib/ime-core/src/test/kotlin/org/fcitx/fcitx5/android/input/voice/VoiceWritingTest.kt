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
