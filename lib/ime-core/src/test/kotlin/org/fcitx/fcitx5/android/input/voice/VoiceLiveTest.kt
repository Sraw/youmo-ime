/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class VoiceLiveTest {

    private val tags = VoicePolishTags(listOf("keep", "del"), listOf("", "，", "。"), listOf("none", "value", "digits", "date"))

    // 嗯 deleted, a 。 after 了, digits a date: a tagger as small as the tests need
    private val tagger = VoicePolishStream.Tagger { w ->
        VoicePolishStream.Labels(
            IntArray(w.size) { if (w[it] == '嗯'.code) VoicePolishTags.DEL else VoicePolishTags.KEEP },
            IntArray(w.size) { if (w[it] == '了'.code) 2 else 0 },
            IntArray(w.size) { if (w[it].toChar() in "零一二三四五六七八九") 3 else 0 },
        )
    }

    private fun polished() = VoiceLive(VoicePolishStream(tags, tagger, freezeAfter = 2, window = 8))

    @Test
    fun segmentsJoinedWithNothingWhereTheyHaveNoMark() {
        val live = VoiceLive()
        live.closed("今天天气不错")
        live.closed("我们出去走走。")
        // a mark at the pause is the tagger's: none without it
        assertEquals("今天天气不错我们出去走走。", live.raw)
        assertEquals("今天天气不错我们出去走走。", live.finish())
    }

    @Test
    fun digitsAcrossAPauseStayOneNumberWhenTheTaggerSaysSo() {
        // the tagger's number head marks every digit said: one number across the pause, no mark
        val live = VoiceLive(VoicePolishStream(tags, tagger))
        live.closed("一二三四五")
        live.closed("六七")
        assertEquals("1234567", live.finish())
    }

    @Test
    fun aSegmentStartingWithAMarkEndsTheOneBeforeWithIt() {
        val live = VoiceLive()
        live.closed("然后就教我们")
        live.closed("。然后那会")
        live.closed("，还小")
        assertEquals("然后就教我们。然后那会，还小", live.raw)
        val marked = VoiceLive()
        marked.closed("可以直接付款，")
        marked.closed("。而且")
        assertEquals("可以直接付款。而且", marked.raw)
    }

    @Test
    fun englishWordsAcrossSegmentsKeepASpace() {
        assertEquals("hello world", VoiceLive.join("hello", "world"))
        assertEquals("你好world", VoiceLive.join("你好", "world"))
        // numbers in digits too: glued, 2026 and 11 would be one
        assertEquals("2026 11", VoiceLive.join("2026", "11"))
        assertEquals("你好世界", VoiceLive.join("你好", "世界"))
        assertEquals("hello。你好", VoiceLive.join("hello。", "你好"))
        assertEquals("你好", VoiceLive.join("", "你好"))
        assertEquals("你好", VoiceLive.join("你好", ""))
    }

    @Test
    fun aSegmentOfASoundOnlyIsLeftOut() {
        val live = VoiceLive()
        live.closed("嗯。")
        live.closed("咳咳。")
        assertEquals("", live.raw)
        assertNull(live.finish())
        live.closed("好的")
        assertEquals("好的", live.finish())
    }

    @Test
    fun englishWordsKeepTheirSpacePolished() {
        val keep = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size)) }
        val live = VoiceLive(VoicePolishStream(tags, keep, freezeAfter = 2, window = 8))
        live.closed("我用 Google Maps 找")
        assertEquals("我用Google Maps找", live.finish())
    }

    private fun VoiceLive.Heard.settledText() = whole.substring(0, settled)

    @Test
    fun settledPolishedIsTheFrozenPartOnly() {
        val live = VoiceLive(VoicePolishStream(tags, tagger, freezeAfter = 2, window = 8))
        val heard = live.closed("嗯我到了马上走")
        assertEquals("我到了。马上走", heard.whole)
        // 「我到了。马」 frozen (two after it): up to its mark
        assertEquals("我到了。", heard.settledText())
    }

    @Test
    fun settledEndIsAfterAMarkFollowedByText() {
        assertEquals(0, VoiceLive.settledEnd(""))
        assertEquals(0, VoiceLive.settledEnd("你好，"))
        assertEquals(3, VoiceLive.settledEnd("你好，我"))
        assertEquals(4, VoiceLive.settledEnd("你好！？我"))
        // a space after it, a colon or a decimal point: not there
        assertEquals(0, VoiceLive.settledEnd("hello, world"))
        assertEquals(0, VoiceLive.settledEnd("如下：一"))
        assertEquals(0, VoiceLive.settledEnd("3.5"))
    }

    @Test
    fun nothingSettledWhereWhatShowsDoesNotStartWithWhatStays() {
        assertEquals(3, VoiceLive.settled("你好，我们", "你好，我"))
        // the frozen text and what shows out of step: nothing typed, rather than the wrong thing
        assertEquals(0, VoiceLive.settled("您好，我们", "你好，我"))
        assertEquals(0, VoiceLive.settled("你好", "你好，我"))
    }

    @Test
    fun anEnglishSentencesMarkIsFollowedByASpace() {
        assertEquals("OK. Thanks", VoiceLive.join("OK.", "Thanks"))
        assertEquals("Yes, I", VoiceLive.join("Yes,", "I"))
        assertEquals("好。Thanks", VoiceLive.join("好。", "Thanks"))
        assertEquals("OK.好的", VoiceLive.join("OK.", "好的"))
    }
}
