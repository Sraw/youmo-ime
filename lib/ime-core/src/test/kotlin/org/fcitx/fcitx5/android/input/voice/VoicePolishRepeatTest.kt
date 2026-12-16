/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

// a sentence said again is no stutter, wherever the tagger deletes it
class VoicePolishRepeatTest {

    private val golden = javaClass.getResourceAsStream("/voice/polish-golden.tsv")!!.bufferedReader().readLines()
        .filter { it.isNotEmpty() }.map { it.split('\t') }

    private val tags = VoicePolishTags(golden.first { it[0] == "ops" }.drop(1), golden.first { it[0] == "afters" }.drop(1), listOf("none"))

    // as the voice pack's tagger labels Fun's text read without marks: of copies side by side, all but the first
    // deleted, or the first
    private fun tagger(second: Boolean) = VoicePolishStream.Tagger { w ->
        val op = IntArray(w.size)
        // the longest copy side by side
        val pair = (w.size / 2 downTo 1).firstNotNullOfOrNull { n ->
            (0..w.size - 2 * n).firstOrNull { s -> (0 until n).all { w[s + it] == w[s + n + it] } }?.let { it to n }
        }
        pair?.let { (s, n) ->
            var copies = 2
            while (s + (copies + 1) * n <= w.size && (0 until n).all { w[s + it] == w[s + copies * n + it] }) copies++
            if (second) op.fill(VoicePolishTags.DEL, s + n, s + copies * n) else op.fill(VoicePolishTags.DEL, s, s + n)
        }
        VoicePolishStream.Labels(op, IntArray(w.size))
    }

    // a copy of [sentence] said after it, deleted as a restart while it is said: its part so far, or as much of the first
    private fun restarted(sentence: String, second: Boolean) = VoicePolishStream.Tagger { w ->
        val n = sentence.length
        val j = (w.size - 1 downTo n).firstOrNull { j -> (0 until n).all { w[j - n + it] == sentence[it].code } && (j until w.size).all { w[it] == sentence[it - j].code } }
        val op = IntArray(w.size)
        if (j != null) if (second) op.fill(VoicePolishTags.DEL, j, w.size) else op.fill(VoicePolishTags.DEL, j - n, j - n + w.size - j)
        VoicePolishStream.Labels(op, IntArray(w.size))
    }

    private fun deleting(vararg at: Int) = VoicePolishStream.Tagger { w ->
        VoicePolishStream.Labels(IntArray(w.size) { if (it in at) VoicePolishTags.DEL else 0 }, IntArray(w.size))
    }

    private val longTalk = "我们今天开会讨论了下个季度的计划大家都觉得应该先把产品的质量做好再考虑扩大市场另外还要招聘几位新同事来帮忙处理客户的问题顺便把办公室重新布置成更舒服的样子"

    @Test
    @Uat("VO-68", "VO-72")
    fun aSentenceSaidAgainAfterAStopOrAPauseIsKept() {
        fun said(raw: String, second: Boolean = true) = VoicePolishStream(tags, tagger(second), addMarks = false).finish(raw)
        assertRows(
            "after Fun's stop: both kept" to { assertEquals("发微信给我。发微信给我。", said("发微信给我。发微信给我。")) },
            "after Fun's question mark: both kept" to { assertEquals("好了吗？好了吗？", said("好了吗？好了吗？")) },
            "the first one deleted instead: both kept" to { assertEquals("发微信给我。发微信给我。", said("发微信给我。发微信给我。", second = false)) },
            "a character of the second copy deleted: kept" to {
                assertEquals("发微信给我。发微信给我。", VoicePolishStream(tags, deleting(7), addMarks = false).finish("发微信给我。发微信给我。"))
                assertEquals("发微信给我发微给我。", VoicePolishStream(tags, deleting(7), addMarks = false).finish("发微信给我发微信给我。"))
            },
            "a run over the stop between: both kept" to {
                assertEquals("发微信给我。发微信给我。", VoicePolishStream(tags, deleting(4, 5), addMarks = false).finish("发微信给我。发微信给我。"))
            },
            "three times: all kept" to { assertEquals("好的。好的。好的。", said("好的。好的。好的。")) },
            "with a digit or English in it: kept" to {
                assertEquals("我买了3个。我买了3个。", said("我买了3个。我买了3个。"))
                assertEquals("打开WiFi。打开WiFi。", said("打开WiFi。打开WiFi。"))
            },
            "with a character of Extension A in it: kept" to { assertEquals("我叫王㛃。我叫王㛃。", said("我叫王㛃。我叫王㛃。")) },
            "late in a long talk: kept" to { assertEquals("$longTalk。明天早上记得带伞。明天早上记得带伞。", said("$longTalk。明天早上记得带伞。明天早上记得带伞。")) },
            "after a block's pause (a seam's mark): both kept" to {
                assertEquals("发微信给我发微信给我。", said("发微信给我${VoiceMarks.SEAM}发微信给我。"))
            },
            "a word again across a cut's stop: the cut's overlap still goes" to { assertEquals("你就要。费心。", said("你就要。就要费心。")) },
            "a sentence's end said again: the overlap still goes" to { assertEquals("买手机。", said("买手机。手机。")) },
            "after a comma: a stutter still" to { assertEquals("我们去。", said("我们，我们去。", second = false)) },
            "no mark between: a stutter still" to { assertEquals("发微信给我。", said("发微信给我发微信给我。")) },
        )
    }
}
