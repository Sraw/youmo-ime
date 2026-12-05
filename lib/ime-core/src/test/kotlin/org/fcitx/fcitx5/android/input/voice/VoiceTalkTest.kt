/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceTalkTest {

    private fun VoiceTalk.step(whole: String, settled: Int) = heard(VoiceLive.Heard(whole, settled)).let { it.type to it.composing }

    @Test
    fun holdingTypesNothingTillTheEnd() {
        val talk = VoiceTalk(asItGoes = false)
        assertEquals("" to "今天天气不错，我们", talk.step("今天天气不错，我们", 7))
        assertFalse(talk.typedAny)
        assertEquals("今天天气不错，我们走", talk.rest("今天天气不错，我们走"))
    }

    @Test
    fun tapToTalkTypesTheSettledPartAsItGoesAndComposesTheTail() {
        val talk = VoiceTalk(asItGoes = true)
        // nothing settled yet: all of it composes
        assertEquals("" to "今天天气不错", talk.step("今天天气不错", 0))
        assertEquals("今天天气不错，" to "我们出去", talk.step("今天天气不错，我们出去", 7))
        assertTrue(talk.typedAny)
        // the same settled part again: typed once
        assertEquals("" to "我们出去走走", talk.step("今天天气不错，我们出去走走", 7))
        assertEquals("我们出去走走。" to "好吗", talk.step("今天天气不错，我们出去走走。好吗", 14))
        // stopped: only what is left
        assertEquals("好吗？", talk.rest("今天天气不错，我们出去走走。好吗？"))
    }

    @Test
    fun eachPartIsCleanedOnItsOwn() {
        val talk = VoiceTalk(asItGoes = true)
        assertEquals("二零二六年，" to "我们", talk.step("二零二六年，我们", 6))
        assertEquals("我们见", talk.rest("二零二六年，我们见"))
    }

    @Test
    fun aSoundAloneBetweenMarksTypesNothing() {
        val talk = VoiceTalk(asItGoes = true)
        assertEquals("" to "我们走", talk.step("嗯，我们走", 2))
        assertFalse(talk.typedAny)
        assertNull(talk.rest("嗯，"))
    }

    @Test
    fun whatWasHeardLastIsLeftWhenItEndsEarly() {
        val talk = VoiceTalk(asItGoes = true)
        assertNull(talk.restNow())
        talk.step("今天天气不错，我们出去", 7)
        assertEquals("我们出去", talk.restNow())
    }

    // tapped to end: what shows, ending with the stop the end's polish would have put there; only what is not typed yet
    @Test
    @Uat("VO-78")
    fun tappedToEndWhatShowsEndsWithAStop() = assertRows(
        listOf(
            // heard last, settled, step by step; what is typed at the tap; why the row is there where its text does not say
            Triple(listOf("今天天气不错，我们出去" to 7), "我们出去。", null),
            Triple(listOf("今天天气不错，我们出去，" to 7), "我们出去。", null),
            Triple(listOf("今天天气不错，我们出去吗？" to 7), "我们出去吗？", null),
            Triple(listOf("今天天气不错，我们出去！" to 7), "我们出去！", null),
            Triple(listOf("如下：" to 0), "如下：", null),
            Triple(listOf("see you tomorrow" to 0), "see you tomorrow.", null),
            Triple(listOf("see you 明天" to 0), "see you明天。", null),
            Triple(listOf("我们去 Costco" to 0), "我们去Costco。", null),
            Triple(listOf("嗯，" to 0), null, null),
            Triple(emptyList<Pair<String, Int>>(), null, "nothing heard: nothing added"),
            Triple(listOf("今天天气不错，我们" to 7, "今天天气不错，我们走。好" to 11), "好。", "two steps: only what the second left untyped"),
            Triple(listOf("我们走，" to 3), null, "a comma alone after the typed part: no stray mark"),
            Triple(listOf("我们走；" to 3), null, "a semicolon alone after the typed part: no stray mark"),
        ),
        { (steps, _, why) -> why ?: steps.last().first },
    ) { (steps, typed, _) ->
        val talk = VoiceTalk(asItGoes = true)
        for ((whole, settled) in steps) talk.step(whole, settled)
        assertEquals(steps.toString(), typed, talk.restShown())
    }

    @Test
    fun aSettledPartChangedAfterAllIsNotDropped() {
        val talk = VoiceTalk(asItGoes = true)
        talk.step("今天天气不错，我们", 7)
        // a rewrite before what was typed: from where they differ
        assertEquals("很好，我们", talk.rest("今天天气很好，我们"))
        assertNull(talk.rest(null))
        // a later step that does not start with it types nothing more
        assertEquals("" to "很好，我们走", talk.step("今天天气很好，我们走", 7))
    }

    @Test
    fun whatTheAppTookIsNotTypedAgain() {
        val talk = VoiceTalk(asItGoes = true)
        talk.step("今天天气不错，我们出去", 7)
        // the app sent the field's text, the composing 我们出去 with it
        talk.consumed()
        assertTrue(talk.typedAny)
        // what is heard next is a new utterance (VoiceLive.restart), typed from its start
        assertEquals("" to "走走", talk.step("走走", 0))
        assertEquals("走走。", talk.rest("走走。"))
        // holding to talk: the same, all it composed taken
        val held = VoiceTalk(asItGoes = false)
        held.step("你好", 0)
        held.consumed()
        // what is said next, the new utterance alone: nothing of what went
        assertNull(held.rest(""))
        assertEquals("我们", held.rest("我们"))
        assertNull(held.restNow())
        // left in the field as text (EditingSession.Taken.LEFT): counted as typed, the talk goes on after it
        val left = VoiceTalk(asItGoes = false)
        left.step("你好", 0)
        left.kept()
        assertTrue(left.typedAny)
        assertEquals("我们", left.rest("你好我们"))
    }

    @Test
    fun nothingTypedWhileTheFieldComposesTheEngines() {
        val talk = VoiceTalk(asItGoes = true)
        assertEquals("", talk.heard(VoiceLive.Heard("今天天气不错，我们出去", 7), typing = false).type)
        assertFalse(talk.typedAny)
        // typing again: the settled part typed then, once
        assertEquals("今天天气不错，" to "我们出去走", talk.step("今天天气不错，我们出去走", 7))
    }

    @Test
    fun aPolishFailingStopsTypingAsItGoes() {
        val talk = VoiceTalk(asItGoes = true)
        assertEquals("今天天气不错，" to "我们", talk.step("今天天气不错，我们", 7))
        // the raw text instead, the 嗯 the polish took out back in: nothing more typed as it goes
        val step = talk.heard(VoiceLive.Heard("嗯今天天气不错，我们出去。走吧", 0, fallback = true))
        assertEquals("", step.type)
        // what composes is what follows the part typed, found in the raw text
        assertEquals("我们出去。走吧", step.composing)
        assertEquals("", talk.step("今天天气不错，我们出去。走吧", 14).first)
    }

    @Test
    fun thePolishFailingAtTheEndTheRawTextAfterWhatWasTypedIsTyped() {
        val talk = VoiceTalk(asItGoes = true)
        assertEquals("我到了。" to "马上", talk.step("我到了。马上", 4))
        // polished 「我到了。」 typed; the end's polish failed: the raw text, its 嗯 back, no marks
        assertEquals("马上走", talk.rest("嗯我到了马上走", raw = true))
        // as heard last, the talk cut short
        talk.heard(VoiceLive.Heard("嗯我到了马上走", 0, fallback = true))
        assertEquals("马上走", talk.restNow())
        // not raw: the polished text, after what was typed as it is
        assertEquals("马上走。", talk.rest("我到了。马上走。"))
        // what was typed not all in it (it should be): what differs is typed, not dropped
        assertEquals("你好", talk.rest("你好", raw = true))
    }

    // each form a number is written in, found in the raw text as said
    @Test
    @Uat("VO-29")
    fun thePolishFailingAfterANumberWrittenInDigitsTypesWhatFollowsItOnce() = assertRows(
        listOf(
            // typed polished, settled; the raw text when the polish failed; what is left to type
            Triple("我买了3个苹果。", "我买了三个苹果再见", "再见"),
            Triple("涨了50%。", "涨了百分之五十然后", "然后"),
            // a clock's 分 goes with it
            Triple("8:05到。", "八点五分到再见", "再见"),
            // 点 between two digits
            Triple("长12.5米。", "长十二点五米然后", "然后"),
            // a letter the polish cased otherwise
            Triple("V1.23版。", "v一点二三版然后", "然后"),
            // 万 and 亿 inside the number
            Triple("共336005元。", "共三十三万六千零五元再见", "再见"),
            Triple("共100070000元。", "共一亿零七万元再见", "再见"),
            // a 万 written as a character stays one
            Triple("共5万元。", "共五万元再见", "再见"),
        ),
        { (typed, raw, _) -> "$typed then $raw" },
    ) { (typed, raw, left) ->
        val talk = VoiceTalk(asItGoes = true)
        assertEquals(typed to "", talk.step(typed, typed.length))
        assertEquals(left, talk.rest(raw, raw = true))
    }

    @Test
    fun whatItGivesOutIsWrittenAsSetWhatItKeepsIsAsHeard() {
        val writing = VoiceWriting(units = true, own = listOf(VoiceWriting.Rule("微信", "WeChat")))
        val talk = VoiceTalk(asItGoes = true, writing)
        assertEquals("" to "吃了50mg", talk.step("吃了50毫克", 0))
        assertEquals("吃了50mg，" to "发微", talk.step("吃了50毫克，发微", 7))
        assertEquals("吃了50mg，发WeChat", talk.shown(VoiceLive.Heard("吃了50毫克，发微信", 7)))
        assertEquals("" to "发WeChat", talk.step("吃了50毫克，发微信", 7))
        assertEquals("发WeChat给我。", talk.rest("吃了50毫克，发微信给我。"))
        // the polish failed: what was typed found in the raw text as heard, not as written
        assertEquals("发WeChat给我", talk.rest("吃了五十毫克发微信给我", raw = true))
        val holding = VoiceTalk(asItGoes = false, writing)
        assertEquals("" to "发WeChat", holding.step("发微信", 3))
        assertEquals("发WeChat。", holding.rest("发微信。"))
    }

    // left in the field mid-word (Taken.LEFT): what follows is written after it as the card shows it, never across it
    @Test
    fun whatFollowsTextLeftInTheFieldIsWrittenAfterItAsTheCardShowsIt() {
        val writing = VoiceWriting(units = true, own = listOf(VoiceWriting.Rule("微信", "WeChat")))
        val number = VoiceTalk(asItGoes = true, writing)
        assertEquals("" to "吃了50", number.step("吃了50", 0))
        number.kept()
        assertEquals("mg，" to "发微", number.step("吃了50毫克，发微", 7))
        assertEquals("吃了50mg，发微", number.shown(VoiceLive.Heard("吃了50毫克，发微", 7)))
        val word = VoiceTalk(asItGoes = true, writing)
        word.step("发微", 0)
        word.kept()
        assertEquals("信给我，" to "", word.step("发微信给我，", 6))
        assertEquals("发微信给我，", word.shown(VoiceLive.Heard("发微信给我，", 6)))
        assertEquals("WeChat。", word.rest("发微信给我，微信。"))
        assertEquals("发微信给我，WeChat。", word.shown(VoiceLive.Heard("发微信给我，微信。", 6)))
        // left twice in one utterance: the card cut at both, as the field has it
        val twice = VoiceTalk(asItGoes = true, writing)
        twice.step("发微", 0)
        twice.kept()
        assertEquals("" to "信给我", twice.step("发微信给我", 0))
        twice.kept()
        assertEquals("发微信给我", twice.shown(VoiceLive.Heard("发微信给我", 0)))
        assertEquals("发微信给我，WeChat", twice.shown(VoiceLive.Heard("发微信给我，微信", 0)))
        // the polish failed: the number left there still goes before the unit
        val raw = VoiceTalk(asItGoes = false, writing)
        raw.step("吃了50", 0)
        raw.kept()
        assertEquals("mg", raw.rest("吃了五十毫克", raw = true))
    }
}
