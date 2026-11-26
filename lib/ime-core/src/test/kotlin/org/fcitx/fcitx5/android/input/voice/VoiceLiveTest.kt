/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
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
    fun aRestartStartsANewUtteranceNothingJoinedToTheLast() {
        val live = polished()
        val shown = live.closed("今天天气不错").upTo
        live.restart(1, shown)
        assertEquals(1, live.utterance)
        // nothing of the last in it
        assertEquals("我们走吧", live.closed("我们走吧").whole)
        assertEquals(1, live.closed("好").utterance)
        assertEquals("我们走吧好", live.raw)
        // asked twice for the same: once
        live.restart(1, live.mark())
        assertEquals("我们走吧好", live.raw)
    }

    @Test
    fun aRestartMidSegmentLeavesOutWhatOfItWasHeard() {
        val live = polished()
        live.restart(1, live.heard("我到了吗").upTo)
        assertEquals("好的", live.heard("我到了吗，好的").whole)
        live.closed("我到了吗好的")
        assertEquals("好的", live.raw)
        // the next segment as it comes
        live.closed("再见")
        assertEquals("好的再见", live.raw)
    }

    @Test
    fun twoRestartsInOneSegmentEachLeaveOutWhatWentWithThem() {
        val live = polished()
        live.restart(1, live.heard("我到了吗").upTo)
        val second = live.heard("我到了吗好的")
        assertEquals("好的", second.whole)
        live.restart(2, second.upTo)
        assertEquals("再见", live.heard("我到了吗好的再见").whole)
        live.closed("我到了吗好的再见")
        assertEquals("再见", live.raw)
    }

    @Test
    fun whatWasHeardAfterTheLastShownStaysForTheNextUtterance() = assertRows(
        "heard after the field last showed it, before the app took the text: never shown, kept" to {
            val live = polished()
            val shown = live.closed("今天天气不错").upTo
            live.closed("我们走吧")
            live.heard("马上")
            live.restart(1, shown)
            assertEquals("我们走吧马上", live.raw)
        },
        "the segment being said when it showed closed since: what of it showed left out" to {
            val live = polished()
            val mid = live.heard("你好").upTo
            live.closed("你好世界")
            live.restart(1, mid)
            assertEquals("世界", live.raw)
        },
        "the segment then closed after one ending in a mark: the mark is no edit, a short one's sent character not typed again" to {
            val live = VoiceLive()
            live.closed("你好。")
            val mid = live.heard("好").upTo
            live.closed("好的")
            live.restart(1, mid)
            assertEquals("的", live.raw)
        },
        "the segment being said then closed as a sound only (nothing kept): the next one whole" to {
            val live = polished()
            val noise = live.heard("嗯").upTo
            live.closed("嗯。")
            live.closed("嗯好的")
            live.restart(1, noise)
            assertEquals("嗯好的", live.raw)
        },
        "none of the utterance shown: nothing left out" to {
            val live = polished()
            live.closed("你好")
            live.restart(1, null)
            assertEquals(1, live.utterance)
            assertEquals("你好", live.raw)
        },
    )

    @Test
    fun theEndpointsChoiceWritingASentCharacterOtherwiseTypesItNotAgain() {
        val live = polished()
        live.restart(1, live.heard("我到了吗").upTo)
        // its last character written otherwise: as likely a new word's, typed again rather than lost
        live.closed("我到了嘛好的")
        assertEquals("嘛好的", live.raw)
        assertEquals("好的", VoiceLive.cut("我到了吗", "我到了吗，好的"))
        // the sent one's last character gone: the new word whole
        assertEquals("好的", VoiceLive.cut("我到了吗", "我到了好的"))
        // all of it written otherwise: nothing left out
        assertEquals("你说好的", VoiceLive.cut("那个", "你说好的"))
        assertEquals("", VoiceLive.cut("我到了吗", "我"))
        assertEquals("", VoiceLive.cut("我到了吗", "我到"))
        assertEquals("你好", VoiceLive.cut("", "你好"))
    }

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
    fun theSegmentBeingSaidShowsAfterTheClosedOnesAndIsReplacedAsItGrows() {
        val live = VoiceLive()
        live.closed("订了 C E P 的票，")
        assertEquals("订了CEP的票，hello", live.heard("hello").text)
        assertEquals("订了CEP的票，hello world", live.heard("hello world").text)
        live.closed("hello world")
        assertEquals("订了CEP的票，hello world二零二六年", live.heard("二零二六年").text)
        assertEquals("订了CEP的票，hello world二零二六年", live.closed("二零二六年").text)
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
    fun theSegmentBeingSaidWhenItEndsIsTyped() {
        val live = VoiceLive()
        live.closed("我们走吧，")
        live.heard("马上")
        assertEquals("我们走吧，马上", live.finish())
    }

    @Test
    fun polishedAsItStreamsTheRulesAfter() {
        val live = VoiceLive(VoicePolishStream(tags, tagger, freezeAfter = 2, window = 8))
        // 嗯 frozen (two follow it): deleted; the rest as heard
        assertEquals("我到", live.heard("嗯我到").text)
        assertEquals("我到了。马上走", live.heard("嗯我到了马上走").text)
        live.heard("嗯我到了二零二六年")
        // the numbers in digits once polished, the tagger reading them as said
        assertEquals("我到了。2026年", live.finish())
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
    fun settledIsTheClosedSegmentsUpToAMarkWithMoreAfterIt() {
        val live = VoiceLive()
        // the segment being said may change anywhere: nothing of it settled
        assertEquals(0, live.heard("今天天气不错，我们").settled)
        // closed: up to its last mark with something after it
        assertEquals("今天天气不错，", live.closed("今天天气不错，我们出去").settledText())
        assertEquals("今天天气不错，", live.heard("走走").settledText())
        // a closed segment's own end mark is not: the next one may bring its own
        val end = VoiceLive()
        assertEquals(0, end.closed("今天天气不错。").settled)
        assertEquals(0, end.heard("我们").settled)
        assertEquals("今天天气不错。", end.closed("我们").settledText())
    }

    @Test
    fun settledPolishedIsTheFrozenPartOnly() {
        val live = VoiceLive(VoicePolishStream(tags, tagger, freezeAfter = 2, window = 8))
        val heard = live.closed("嗯我到了马上走")
        assertEquals("我到了。马上走", heard.whole)
        // 「我到了。马」 frozen (two after it): up to its mark
        assertEquals("我到了。", heard.settledText())
    }

    // a tagger writing 「，」 after 到 and keeping a 。 the recognizer wrote: 「，。」 is 「。」 once both are polished
    @Test
    fun aPauseMarkAMarkMayTakeAwayIsNotSettledAtTheEnd() {
        val comma = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size) { if (w[it] == '到'.code) 1 else 0 }) }
        val live = VoiceLive(VoicePolishStream(tags, comma, freezeAfter = 1, window = 8))
        live.closed("我到")
        // the closed segment polished alone is 「我到，」; the next starts with the recognizer's 。: not typed up to the 「，」
        val heard = live.heard("。走吧")
        assertEquals("我到。走吧", heard.whole)
        assertEquals(0, heard.settled)
        val more = live.closed("。走吧")
        assertEquals("我到。", more.settledText())
        assertTrue(live.finished().startsWith(more.settledText()))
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

    // Fun-ASR: the block being said is ticks then the whole block recognized again, its writing changed anywhere at its close
    @Test
    fun aWholeBlockReplacedAtItsCloseIsTypedOnce() = assertRows(
        "the ticks then the whole block: once, nothing of the ticks left" to {
            val live = polished()
            assertEquals(0, live.heard("今天天器很好我们").settled)
            live.heard("今天天器很好我们出去走走")
            val closed = live.closed("今天天气很好，我们出去走走吧。")
            assertEquals("今天天气很好，我们出去走走吧。", live.raw)
            assertEquals("今天天气很好，", closed.whole.substring(0, closed.settled))
            live.heard("好的")
            assertEquals("今天天气很好，我们出去走走吧。好的", live.raw)
        },
        "the field cleared while a tick showed, the block then replaced whole: only what came after the tick" to {
            val live = VoiceLive()
            live.restart(1, live.heard("今天天器很好我们").upTo)
            live.closed("今天天气很好，我们出去走走吧。")
            assertEquals("出去走走吧。", live.raw)
        },
        "cleared after the block closed, the next block replaced whole: none of the first again" to {
            val live = VoiceLive()
            live.closed("今天天气很好。")
            live.restart(1, live.heard("我们出").upTo)
            live.heard("我们出去走走")
            live.closed("我们出去走走吧。")
            assertEquals("去走走吧。", live.raw)
            // four characters: no 。 typed
            assertEquals("去走走吧", live.finish())
        },
        "cleared twice in one block, the block's whole recognition rewriting both: each left out once" to {
            val live = VoiceLive()
            live.restart(1, live.heard("今天").upTo)
            live.restart(2, live.heard("今天天气很好").upTo)
            live.closed("今天，天气很好，我们走吧。")
            assertEquals("我们走吧。", live.raw)
        },
    )

    @Test
    fun aShortReplyOrANumberAloneEndsWithNoFullStop() = assertRows(
        "five characters or fewer: no 。 nor ；" to {
            assertEquals("好的", VoiceLive.unended("好的。"))
            assertEquals("我们走吧好", VoiceLive.unended("我们走吧好；"))
            assertEquals("OK", VoiceLive.unended("OK。"))
        },
        "marks inside are not counted" to { assertEquals("好，走吧", VoiceLive.unended("好，走吧。")) },
        "digits and marks only, however long" to { assertEquals("13800138000", VoiceLive.unended("13800138000。")) },
        "a decimal point stays, the end goes" to { assertEquals("3.14159", VoiceLive.unended("3.14159；")) },
        "a character beyond the BMP counts as one" to { assertEquals("𠮷𠮷𠮷𠮷𠮷𠮷2。", VoiceLive.unended("𠮷𠮷𠮷𠮷𠮷𠮷2。")) },
        "two short sentences: only the end goes" to { assertEquals("好。走吧", VoiceLive.unended("好。走吧。")) },
        "longer text keeps its end" to { assertEquals("今天天气很好。", VoiceLive.unended("今天天气很好。")) },
        "a question or an exclamation was meant" to { assertEquals("好的？", VoiceLive.unended("好的？")) },
        "through finish, polished or not" to {
            val live = VoiceLive()
            live.closed("2026。")
            assertEquals("2026", live.finish())
        },
    )

    @Test
    fun anEnglishSentencesMarkIsFollowedByASpace() {
        assertEquals("OK. Thanks", VoiceLive.join("OK.", "Thanks"))
        assertEquals("Yes, I", VoiceLive.join("Yes,", "I"))
        assertEquals("好。Thanks", VoiceLive.join("好。", "Thanks"))
        assertEquals("OK.好的", VoiceLive.join("OK.", "好的"))
    }
}

