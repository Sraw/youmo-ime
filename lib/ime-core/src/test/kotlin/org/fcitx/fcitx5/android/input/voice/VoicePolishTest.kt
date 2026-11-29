/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class VoicePolishTest {

    // contract: a fixture written by resources/voice/polish_golden.py (voice-eval's tags.py and fusion_exp.py's freeze rule)
    private val golden = javaClass.getResourceAsStream("/voice/polish-golden.tsv")!!.bufferedReader().readLines()
        .filter { it.isNotEmpty() }.map { it.split('\t') }

    private val tags = VoicePolishTags(golden.first { it[0] == "ops" }.drop(1), golden.first { it[0] == "afters" }.drop(1), listOf("none"))

    private fun cases(kind: String) = golden.filter { it[0] == kind }.also { assertTrue("$kind cases", it.isNotEmpty()) }

    private fun codePoints(s: String) = s.codePoints().toArray()

    private fun indices(s: String) = if (s.isEmpty()) IntArray(0) else s.split(' ').map { it.toInt() }.toIntArray()

    // polish_golden.py's fake(): labels from the character, where it is in the window and the window's length
    private fun fake(w: IntArray): VoicePolishStream.Labels {
        val reps = tags.ops.size - 2
        val op = IntArray(w.size) { i ->
            val r = (w[i] * 31 + i * 7 + w.size * 3) % 11
            if (r < 7) 0 else if (r == 7) 1 else 2 + w[i] % reps
        }
        val after = IntArray(w.size) { i ->
            val r = (w[i] * 17 + i * 5 + w.size) % 9
            if (r < 6) 0 else 1 + (w[i] + i) % (tags.afters.size - 1)
        }
        return VoicePolishStream.Labels(op, after)
    }

    @Test
    fun normsAsPython() {
        for ((_, input, out) in cases("norm")) {
            assertEquals(input, out, String(VoicePolishTags.norm(input), 0, VoicePolishTags.norm(input).size))
        }
    }

    @Uat("VO-35")
    @Test
    fun appliesAsPython() {
        for (c in cases("apply")) {
            assertEquals(c[1], c[4], tags.apply(codePoints(c[1]), indices(c[2]), indices(c[3])))
        }
    }

    @Test
    fun englishLettersAreKeptAndAFullStopGetsNoMarkAfter() {
        // the tagger on a 6T labelled del on the second r and 。 after the full stop: 「I'm sory」 once the end's marks went
        val text = VoicePolishTags.norm("I'm sorry.")
        val op = IntArray(text.size)
        op[6] = VoicePolishTags.DEL
        op[0] = tags.ops.indexOf("的")
        val after = IntArray(text.size)
        after[text.size - 1] = tags.afters.indexOf("。")
        tags.guarded(text, op, after)
        // no spaces passed: the letters and marks only (guarded changed the labels in place)
        assertEquals("I'msorry.", tags.apply(text, op, after))
        // a Chinese character's labels still apply, a digit's too (「2个」 to 「两个」)
        val zh = VoicePolishTags.norm("嗯2个")
        val zop = intArrayOf(VoicePolishTags.DEL, tags.ops.indexOf("两"), 0)
        val zafter = intArrayOf(0, 0, tags.afters.indexOf("。"))
        tags.guarded(zh, zop, zafter)
        assertEquals("两个。", tags.apply(zh, zop, zafter))
        val stream = VoicePolishStream(tags, { t ->
            VoicePolishStream.Labels(IntArray(t.size) { if (t[it] == 'r'.code) VoicePolishTags.DEL else 0 }, IntArray(t.size) { if (t[it] == '.'.code) tags.afters.indexOf("。") else 0 })
        })
        assertEquals("I'm sorry.", stream.finish("I'm sorry."))
        val bare = VoicePolishStream(tags, { t ->
            VoicePolishStream.Labels(IntArray(t.size) { if (t[it] == 'r'.code) VoicePolishTags.DEL else 0 }, IntArray(t.size))
        }, guard = false)
        assertEquals("I'm soy.", bare.finish("I'm sorry."))
    }

    @Test
    fun freezesAsFusionExp() {
        for (c in cases("stream")) {
            val text = codePoints(c[1])
            val step = c[2].toInt()
            val stream = VoicePolishStream(tags, ::fake, freezeAfter = c[3].toInt(), window = c[4].toInt(), guard = false)
            var p = step
            while (p < text.size) {
                stream.update(String(text, 0, p))
                p += step
            }
            assertEquals("${c[1]} step $step K ${c[3]} W ${c[4]}", c[5], stream.finish(c[1]))
        }
    }

    @Test
    fun showsTheFrozenPrefixPolishedAndTheRestAsHeard() {
        val calls = ArrayList<String>()
        val keepAll = VoicePolishStream.Tagger { w ->
            calls += String(w, 0, w.size)
            VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size) { 1 }) // keep, a comma after each
        }
        val stream = VoicePolishStream(tags, keepAll, freezeAfter = 2, window = 4)
        assertEquals(VoicePolishStream.Shown("", "一"), stream.update("一"))
        assertEquals(VoicePolishStream.Shown("一，", "二三"), stream.update("一二 三"))
        assertEquals(VoicePolishStream.Shown("一，二，", "三四"), stream.update("一二三四"))
        // tagged again only from what changed, on the last four at most
        assertEquals(listOf("一", "一二三", "一二三四"), calls)
        assertEquals("一，二，三，四，", stream.finish("一二三四"))
    }

    @Test
    fun aRevisedCharacterIsTaggedAgainFrozenOrNot() {
        var mark = 1
        val tagger = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size) { mark }) }
        val stream = VoicePolishStream(tags, tagger, freezeAfter = 1, window = 8)
        assertEquals(VoicePolishStream.Shown("我，想，", "去"), stream.update("我想去"))
        mark = 2 // 。
        // the recogniser wrote 想 again as 要: from there on tagged again, the frozen 想 too
        assertEquals(VoicePolishStream.Shown("我，要。", "去"), stream.update("我要去"))
        assertEquals("我，要。去。", stream.finish("我要去"))
    }

    @Test
    fun aShorterTextDropsWhatWentAndNormedMarksAreOne() {
        val tagger = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size) { 1 }) }
        val stream = VoicePolishStream(tags, tagger, freezeAfter = 1, window = 8)
        assertEquals(VoicePolishStream.Shown("我，想，", "去"), stream.update("我想去"))
        assertEquals(VoicePolishStream.Shown("我，", ""), stream.update("我"))
        // . then ...: one 「…」 in place of the 「.」, tagged again; the frozen 好 keeps its labels
        assertEquals(VoicePolishStream.Shown("好，", "."), stream.update("好."))
        assertEquals(VoicePolishStream.Shown("好，", "…"), stream.update("好..."))
        assertEquals("好……，", stream.finish("好..."))
    }

    @Test
    fun labelsAndTheirListsAreChecked() {
        assertThrows(IllegalArgumentException::class.java) { VoicePolishTags(listOf("del", "keep"), listOf(""), listOf("none")) }
        assertThrows(IllegalArgumentException::class.java) { VoicePolishTags(listOf("keep", "del"), listOf("，"), listOf("none")) }
        assertThrows(IllegalArgumentException::class.java) { tags.apply(intArrayOf(1, 2), intArrayOf(0), intArrayOf(0, 0)) }
        assertThrows(IllegalArgumentException::class.java) { VoicePolishStream(tags, ::fake, freezeAfter = 4, window = 4) }
        val short = VoicePolishStream(tags, { VoicePolishStream.Labels(IntArray(0), IntArray(0)) })
        assertThrows(IllegalStateException::class.java) { short.finish("好") }
        assertThrows(IllegalArgumentException::class.java) { VoicePolishVocab.best(FloatArray(5), n = 2, width = 3) }
        // ties: the first; a word of two code points is no character's
        assertArrayEquals(intArrayOf(1), VoicePolishVocab.best(floatArrayOf(0f, 2f, 2f), n = 1, width = 3))
        val vocab = VoicePolishVocab(listOf("[UNK]", "好吗", "好"), cls = 3, sep = 4, unk = 0)
        assertArrayEquals(longArrayOf(3, 2, 0, 4), vocab.encode(codePoints("好吗")))
    }

    @Test
    fun aJumpLongerThanAStepIsTaggedInSteps() {
        val lengths = ArrayList<Int>()
        val tagger = VoicePolishStream.Tagger { w -> lengths += w.size; VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size)) }
        val stream = VoicePolishStream(tags, tagger, freezeAfter = 2, window = 4)
        // ten characters at once: steps of window - freezeAfter, so none leaves the window untagged
        assertEquals("零一二三四五六七八九", stream.finish("零一二三四五六七八九"))
        assertEquals(listOf(2, 4, 4, 4, 4), lengths)
    }

    @Test
    fun nothingSaidIsNothing() {
        val stream = VoicePolishStream(tags, { error("not tagged") })
        assertEquals(VoicePolishStream.Shown("", ""), stream.update(" "))
        assertEquals("", stream.finish(""))
    }

    @Test
    fun vocabularyEncodesCodePointsBetweenClsAndSep() {
        val vocab = VoicePolishVocab(listOf("[PAD]", "[UNK]", "好", "😀"), cls = 4, sep = 5, unk = 1)
        assertArrayEquals(longArrayOf(4, 2, 3, 1, 5), vocab.encode(codePoints("好😀吗")))
        assertArrayEquals(intArrayOf(2, 0), VoicePolishVocab.best(floatArrayOf(0f, 1f, 3f, 5f, -1f, 2f), n = 2, width = 3))
    }

    @Test
    fun theSpaceBetweenTwoEnglishWordsIsKeptPolished() {
        val raw = "用 Google Maps 和 3 D 打印"
        val normed = VoicePolishTags.norm(raw)
        val spaced = VoicePolishTags.spaces(raw, normed)
        // before M and D only: a space beside a Chinese character is not one between words
        assertEquals(listOf("M", "D"), normed.indices.filter { spaced[it] }.map { String(Character.toChars(normed[it])) })
        val keep = IntArray(normed.size)
        assertEquals("用Google Maps和3 D打印", tags.apply(normed, keep, keep, spaced))
        // a word deleted before: no space at the start
        val op = IntArray(normed.size).also { for (i in 1..6) it[i] = VoicePolishTags.DEL }
        assertEquals("用Maps和3 D打印", tags.apply(normed, op, keep, spaced))
    }

    // the number head: num classes as N.json has them
    private val numTags = VoicePolishTags(
        listOf("keep", "del"),
        listOf("", "，", "。"),
        listOf("none", "value", "digits", "date", "time", "money", "percent", "model", "ratio"),
    )

    private fun classes(s: String) = s.map { if (it == '.') 0 else it.digitToInt() }.toIntArray()

    @Test
    fun adjacentMarkedCharactersAreOneNumberOfTheirMostClass() {
        val text = codePoints("涨了百分之三点五共十二个")
        val none = IntArray(text.size)
        // 百分之三点五 percent but 五 value: most are percent
        assertEquals("涨了3.5%共12个", numTags.apply(text, none, none, num = classes("..666661.11.")))
        // a mark after a character ends the number there: two runs, 点五 no number
        val after = IntArray(text.size).also { it[5] = 1 }
        assertEquals("涨了3%，点五共12个", numTags.apply(text, none, after, num = classes("..666661.11.")))
        assertEquals("涨了百分之三点五共十二个", numTags.apply(text, none, none))
        assertThrows(IllegalArgumentException::class.java) { numTags.apply(text, none, none, num = IntArray(1)) }
        assertThrows(IllegalArgumentException::class.java) { VoicePolishTags(listOf("keep", "del"), listOf(""), listOf("value")) }
    }

    @Test
    fun aDeletedCharacterIsInNoNumberAndLeavesItWhole() {
        // 「幺三八，幺二三四」: the recognizer's pause comma deleted inside a phone number
        val text = codePoints("幺三八，幺二三四")
        val op = IntArray(text.size).also { it[3] = VoicePolishTags.DEL }
        val none = IntArray(text.size)
        assertEquals("1381234", numTags.apply(text, op, none, num = classes("22202222")))
        // kept, the comma breaks the run though marked
        assertEquals("138，1234", numTags.apply(text, none, none, num = classes("22222222")))
    }

    @Test
    fun aNumbersCharacterIsNeverDeletedNorAnIdiomMarkedANumber() {
        // 「一点一点」 lost an 一 to a del, 「十全十美」 written 10全十美
        val slowly = codePoints("一点一点黑")
        val op = intArrayOf(VoicePolishTags.DEL, VoicePolishTags.DEL, 0, 0, VoicePolishTags.DEL)
        val none = IntArray(slowly.size)
        val after = none.copyOf()
        numTags.guarded(slowly, op, after)
        assertEquals("一点一点", numTags.apply(slowly, op, after))
        val perfect = codePoints("十全十美三个")
        val num = classes("1.1.1.")
        numTags.guarded(perfect, IntArray(perfect.size), IntArray(perfect.size), num)
        assertEquals("十全十美3个", numTags.apply(perfect, IntArray(perfect.size), IntArray(perfect.size), num = num))
        // a number's character replaced still is: only deleting one is undone (二个 written 两个)
        val two = codePoints("二个")
        val twoOp = intArrayOf(tags.ops.indexOf("两"), 0)
        tags.guarded(two, twoOp, IntArray(two.size))
        assertEquals("两个", tags.apply(two, twoOp, IntArray(two.size)))
        val stream = VoicePolishStream(numTags, { w ->
            VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size), IntArray(w.size) { if (w[it] == '十'.code) 1 else 0 })
        })
        assertEquals("十全十美，10个", stream.finish("十全十美，十个"))
    }

    @Test
    @Uat("VO-38")
    fun theUsersWordsVoicePutInAreNoNumber() {
        // the model's worst: every number character but 点 a number
        val tagger = VoicePolishStream.Tagger { w ->
            VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size), IntArray(w.size) { if (w[it] in VoicePolishTags.NUMBER_CHARS && w[it] != '点'.code) 1 else 0 })
        }
        assertRows(
            "none put in: numbers, as the model says" to { assertEquals("11郎有3个", VoicePolishStream(numTags, tagger).finish("十一郎有三个")) },
            "十一郎 put in: as it is, the number after it still one" to {
                assertEquals("十一郎有3个", VoicePolishStream(numTags, tagger, words = setOf("十一郎")).finish("十一郎有三个"))
            },
            "一帆 put in" to { assertEquals("一帆说了3遍", VoicePolishStream(numTags, tagger, words = setOf("一帆")).finish("一帆说了三遍")) },
            "a word put in once the stream began: read as the talk puts them in" to {
                val words = HashSet<String>()
                val stream = VoicePolishStream(numTags, tagger, words = words)
                words += "十一郎"
                assertEquals("十一郎来了", stream.finish("十一郎来了"))
            },
            "a word put in that is cut by a window's start: still kept" to {
                val before = "好".repeat(28)
                assertEquals(before + "十一郎" + "好".repeat(70), VoicePolishStream(numTags, tagger, words = setOf("十一郎")).finish(before + "十一郎" + "好".repeat(70)))
            },
        )
    }

    @Test
    @Uat("VO-68")
    fun aWordSaidAgainApartIsKeptAStutterStillGoes() {
        // the tagger's dels at the characters marked ^ under the text
        fun guarded(raw: String, deleted: String): String {
            val text = codePoints(raw)
            val op = IntArray(text.size) { if (deleted.getOrElse(it) { ' ' } == '^') VoicePolishTags.DEL else 0 }
            val after = IntArray(text.size)
            tags.guarded(text, op, after)
            return tags.apply(text, op, after)
        }
        assertRows(
            "said again further on: kept" to { assertEquals("这个东西可能有两三种可能吧", guarded("这个东西可能有两三种可能吧", "          ^^ ")) },
            "a word said again further on: kept" to { assertEquals("还是一个比较大的一个问题", guarded("还是一个比较大的一个问题", "        ^^  ")) },
            "said three times in a row: the stutter goes" to { assertEquals("可能吧", guarded("可能可能可能吧", "^^^^   ")) },
            "beside itself: goes" to { assertEquals("我们去", guarded("我们我们去", "^^   ")) },
            "a word's start said twice: goes" to { assertEquals("平台", guarded("平平台", "^  ")) },
            "inside two copies side by side, less one character: goes" to { assertEquals("不能去", guarded("不不能不能去", "^^^  ")) },
            "a sound said again: goes" to { assertEquals("嗯好的走", guarded("嗯好的嗯走", "   ^ ")) },
            "said first more than 20 characters before: goes" to {
                assertEquals("可能" + "好".repeat(21) + "吧", guarded("可能" + "好".repeat(21) + "可能吧", "  " + " ".repeat(21) + "^^ "))
            },
            "not Chinese: as the tagger says" to { assertEquals("OK好OK", guarded("OK好OK", "     ")) },
            // an earlier copy apart, so only the checks below decide
            "said apart before, then beside the copy before it: goes" to { assertEquals("我们去我们走", guarded("我们去我们我们走", "     ^^ ")) },
            "said apart before, then beside the copy after it: goes" to { assertEquals("我们去我们走", guarded("我们去我们我们走", "   ^^   ")) },
            "said apart before, then inside two copies side by side: goes" to {
                assertEquals("能不能去不能走", guarded("能不能去不能不能走", "     ^^  "))
            },
            "a word of two same characters said again: kept" to {
                assertEquals("我妈妈说明天我们去看妈妈吧", guarded("我妈妈说明天我们去看妈妈吧", "          ^^ "))
            },
            // the copy before deleted too still keeps it: 就是, 然后 said again are more often meant than not (measured on blk12)
            "a word deleted both times: the second kept" to {
                assertEquals("我想问一下那个明天几点开会", guarded("那个我想问一下那个明天几点开会", "^^     ^^      "))
            },
            "A not A: kept" to { assertEquals("你喜欢不喜欢", guarded("你喜欢不喜欢", "    ^^")) },
            "only a sound between: goes" to { assertEquals("我们嗯去", guarded("我们嗯我们去", "   ^^ ")) },
        )
        // the first copy before the window the second is tagged in: still found
        val raw = "好".repeat(26) + "可能有两三种可能吧" + "好".repeat(40)
        val ba = "吧".codePointAt(0)
        val stream = VoicePolishStream(tags, { w ->
            // 可能 before 吧 deleted
            val op = IntArray(w.size)
            for (i in 0 until w.size - 2) if (w[i] == '可'.code && w[i + 2] == ba) op.fill(VoicePolishTags.DEL, i, i + 2)
            VoicePolishStream.Labels(op, IntArray(w.size))
        })
        assertEquals(raw, stream.finish(raw))
    }

    @Test
    @Uat("VO-68", "VO-72")
    fun aSentenceSaidAgainAfterAStopOrAPauseIsKept() {
        // as the voice pack's tagger labels Fun's text read without marks: the second of two copies side by side deleted
        fun tagger(second: Boolean) = VoicePolishStream.Tagger { w ->
            val op = IntArray(w.size)
            // the longest copy side by side
            val pair = (w.size / 2 downTo 1).firstNotNullOfOrNull { n ->
                (0..w.size - 2 * n).firstOrNull { s -> (0 until n).all { w[s + it] == w[s + n + it] } }?.let { it to n }
            }
            pair?.let { (s, n) -> if (second) op.fill(VoicePolishTags.DEL, s + n, s + 2 * n) else op.fill(VoicePolishTags.DEL, s, s + n) }
            VoicePolishStream.Labels(op, IntArray(w.size))
        }
        fun said(raw: String, second: Boolean = true) = VoicePolishStream(tags, tagger(second), addMarks = false).finish(raw)
        assertRows(
            "after Fun's stop: both kept" to { assertEquals("发微信给我。发微信给我。", said("发微信给我。发微信给我。")) },
            "after Fun's question mark: both kept" to { assertEquals("好了吗？好了吗？", said("好了吗？好了吗？")) },
            "the first one deleted instead: both kept" to { assertEquals("发微信给我。发微信给我。", said("发微信给我。发微信给我。", second = false)) },
            "a character of the second copy deleted: kept" to {
                val xin = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size) { if (it == 7) VoicePolishTags.DEL else 0 }, IntArray(w.size)) }
                assertEquals("发微信给我。发微信给我。", VoicePolishStream(tags, xin, addMarks = false).finish("发微信给我。发微信给我。"))
                assertEquals("发微信给我发微给我。", VoicePolishStream(tags, xin, addMarks = false).finish("发微信给我发微信给我。"))
            },
            "after a block's pause (a seam's mark): both kept" to {
                assertEquals(2, Regex("发微信给我").findAll(said("发微信给我${VoiceMarks.SEAM}发微信给我。")).count())
            },
            "a word again across a cut's stop: the cut's overlap still goes" to { assertEquals("你就要。费心。", said("你就要。就要费心。")) },
            "a sentence's end said again: the overlap still goes" to { assertEquals("买手机。", said("买手机。手机。")) },
            "after a comma: a stutter still" to { assertEquals("我们去。", said("我们，我们去。", second = false)) },
            "no mark between: a stutter still" to { assertEquals("发微信给我。", said("发微信给我发微信给我。")) },
        )
        // the voice pack's recognizer writes no marks: its segments' ends (a pause past its endpoint) tell the same
        fun segments(vararg said: String, second: Boolean = true): String {
            val live = VoiceLive(VoicePolishStream(tags, tagger(second)))
            for (s in said) live.closed(s)
            return live.finished()
        }
        assertRows(
            "two segments: both kept" to { assertEquals("发微信给我发微信给我", segments("发微信给我", "发微信给我")) },
            "the first one deleted instead: both kept" to { assertEquals("发微信给我发微信给我", segments("发微信给我", "发微信给我", second = false)) },
            "after a third: both kept" to { assertEquals("好的好的我知道了", segments("好的", "好的", "我知道了")) },
            "a character of the second deleted: kept" to {
                val xin = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size) { if (it == 7) VoicePolishTags.DEL else 0 }, IntArray(w.size)) }
                val live = VoiceLive(VoicePolishStream(tags, xin))
                live.closed("发微信给我")
                live.closed("发微信给我")
                assertEquals("发微信给我发微信给我", live.finished())
            },
            "a word said again after a pause, more following: a stutter still" to { assertEquals("我们去吧", segments("我们", "我们去吧")) },
            "a segment's end said again: a stutter still" to { assertEquals("买手机", segments("买手机", "手机")) },
            "in one segment: a stutter still" to { assertEquals("发微信给我", segments("发微信给我发微信给我")) },
        )
    }

    @Test
    @Uat("VO-69")
    fun aTalkFunLeftUnmarkedEndsWithTheTaggersStop() {
        // the tagger's stop after every 的 and 啊, a comma after 块; Fun's marks are written back
        val stop = tags.afters.indexOf("。")
        val comma = tags.afters.indexOf("，")
        val tagger = VoicePolishStream.Tagger { w ->
            VoicePolishStream.Labels(
                IntArray(w.size) { if (w[it] == '啊'.code) VoicePolishTags.DEL else 0 },
                IntArray(w.size) { if (w[it] == '的'.code || w[it] == '啊'.code) stop else if (w[it] == '块'.code) comma else 0 },
            )
        }
        fun keep(raw: String) = VoicePolishStream(tags, tagger, addMarks = false).finish(raw)
        assertRows(
            "no mark at the end: the tagger's stop, none inside" to {
                assertEquals("需要改正的也就是通顺和标点符号的正确位置大概就应该是最后的整句处理的。", keep("需要改正的也就是通顺和标点符号的正确位置大概就应该是最后的整句处理的"))
            },
            "after a deleted sound at the end" to { assertEquals("好的。", keep("好的啊")) },
            "Fun's own end mark stays" to { assertEquals("好的？", keep("好的？")) },
            "a comma at the end is no end: none" to { assertEquals("第一块", keep("第一块")) },
            "inside, only Fun's marks" to { assertEquals("我说的对，你说的。", keep("我说的对，你说的")) },
        )
        // a block's end inside the talk is not the talk's end
        val live = VoiceLive(VoicePolishStream(tags, tagger, addMarks = false))
        live.closed("我们去的")
        live.closed("地方")
        assertEquals("我们去的地方", live.finished())
        // the field's end rules come after: a short whole talk in 按输入框 drops it, 照说的 keeps it
        assertEquals("好的", VoiceEnd.apply(keep("好的"), VoiceEnd.Field.OTHER, VoiceEnd.Mode.AUTO))
        assertEquals("好的。", VoiceEnd.apply(keep("好的"), VoiceEnd.Field.OTHER, VoiceEnd.Mode.KEEP))
        // the recognizer's marks not written back: the tagger's own, as before
        assertEquals("第一块，", VoicePolishStream(tags, tagger).finish("第一块"))
        // English alone ends as English does, after Chinese as Chinese
        val atEnd = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size) { if (it == w.size - 1) stop else 0 }) }
        assertEquals("see you tomorrow.", VoicePolishStream(tags, atEnd, addMarks = false).finish("see you tomorrow"))
        assertEquals("我用的是iPhone。", VoicePolishStream(tags, atEnd, addMarks = false).finish("我用的是iPhone"))
    }

    @Test
    fun aHeldEndsMarkSettlesWithThePolishOnceWhatFollowsIsFrozenAndKept() {
        val sound = VoicePolishStream.Tagger { w ->
            VoicePolishStream.Labels(IntArray(w.size) { if (w[it] == '嗯'.code) VoicePolishTags.DEL else 0 }, IntArray(w.size))
        }
        val head = "今天天气不错，"
        fun typed(next: String, held: Boolean = true): String = VoiceLive(VoicePolishStream(tags, sound, freezeAfter = 1, addMarks = false)).run {
            closed(head, held = held)
            heard(next).let { it.whole.substring(0, it.settled) }
        }
        assertRows(
            "a kept character after it, frozen: the mark settles" to { assertEquals(head, typed("我们去公园")) },
            // the polish may yet write another mark there, or none
            "a sound after it, deleted: not until the segment closes" to {
                assertFalse(typed("嗯").endsWith("，"))
                assertFalse(typed("嗯我们去公园").endsWith("，"))
            },
            "not held: a closed segment's end mark never settles" to { assertFalse(typed("我们去公园", held = false).endsWith("，")) },
        )
        // the held tail closed as a noise: the end before it is the said end again
        val live = VoiceLive(VoicePolishStream(tags, sound, freezeAfter = 1, addMarks = false))
        live.closed(head, held = true)
        live.closed("嗯。")
        val after = live.heard("我们去公园")
        assertFalse(after.whole.substring(0, after.settled).endsWith("，"))
    }

    @Test
    @Uat("VO-70")
    fun aSeamsTakenOutStopIsTheTaggersMarkThereAndNeverTyped() {
        // the tagger's comma after 去 and 行, a stop after 步; FunTalk took the block's 。 out after 去, 好 and ”
        val stop = tags.afters.indexOf("。")
        val comma = tags.afters.indexOf("，")
        val tagger = VoicePolishStream.Tagger { w ->
            VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size) { if (w[it] == '去'.code || w[it] == '行'.code) comma else if (w[it] == '步'.code) stop else 0 })
        }
        val seam = VoiceMarks.SEAM
        fun keep(raw: String) = VoicePolishStream(tags, tagger, addMarks = false).finish(raw)
        assertRows(
            "the tagger's mark where the 。 was" to { assertEquals("我们去，公园散步。", keep("我们去${seam}公园散步。")) },
            "none where the tagger has none" to { assertEquals("你好我们", keep("你好${seam}我们")) },
            "after Fun's closing quote" to { assertEquals("他说“行”，公园", keep("他说“行”${seam}公园")) },
        )
        val live = VoiceLive(VoicePolishStream(tags, tagger, addMarks = false))
        live.closed("我们去$seam")
        assertFalse(seam in live.heard("公园").whole)
        // no polish: Fun-ASR's 。 again, as it wrote it
        val plain = VoiceLive(null)
        plain.closed("我们去${seam}公园。")
        assertEquals("我们去。公园。", plain.finished())
        assertEquals("我们去。公园。", plain.raw)
        assertEquals("我们去。公园。", plain.heard("").whole)
        assertEquals("我们去。公园。", VoiceText.clean("我们去${seam}公园。"))
    }

    @Test
    fun aHotwordsDigitsAreNeverDeleted() {
        // the vocabulary has ASCII digits 1–8 alone (0 and 9 are <unk>): digits the recognizer wrote are kept
        fun deletesDigits() = VoicePolishStream(tags, { t ->
            VoicePolishStream.Labels(IntArray(t.size) { if (t[it] in '0'.code..'9'.code || t[it] == '嗯'.code) VoicePolishTags.DEL else 0 }, IntArray(t.size))
        })
        assertRows(
            "a hotword's digits after its letters (the letters were already kept)" to { assertEquals("我想买一个iPhone15", deletesDigits().finish("嗯我想买一个iPhone15")) },
            "digits between Chinese characters, every one of them" to { assertEquals("我住在3号楼2单元", deletesDigits().finish("我住在3号楼2单元")) },
            "a run of digits and letters, the filler before it still dropped" to { assertEquals("在B站2233看到的", deletesDigits().finish("嗯在B站2233看到的")) },
        )
        // a digit's replacement still applies: only deleting it is undone
        val two = VoicePolishTags.norm("2个")
        val twoOp = intArrayOf(tags.ops.indexOf("两"), 0)
        tags.guarded(two, twoOp, IntArray(two.size))
        assertEquals("两个", tags.apply(two, twoOp, IntArray(two.size)))
    }

    @Test
    fun anIdiomCutByAStreamWindowsStartIsStillNoNumber() {
        // the second step's window starts inside 十全十美, whose tail tagged alone was written 十全10美
        val before = "好".repeat(30)
        val after = "好".repeat(70)
        val stream = VoicePolishStream(numTags, { w ->
            VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size), IntArray(w.size) { if (w[it] == '十'.code) 1 else 0 })
        })
        assertEquals(before + "十全十美" + after, stream.finish(before + "十全十美" + after))
        // only an idiom across the window's start unmarks a number there
        val numbered = VoicePolishStream(numTags, { w ->
            VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size), IntArray(w.size) { if (w[it] == '十'.code && it + 1 < w.size && w[it + 1] == '个'.code) 1 else 0 })
        })
        val idiomBefore = "好".repeat(28) + "十全十美"
        assertEquals(idiomBefore + "10个" + after, numbered.finish(idiomBefore + "十个" + after))
    }

    @Test
    fun eachIdiomIsListedOnce() {
        val idioms = VoicePolishTags.IDIOMS
        assertEquals(idioms.groupBy { it }.filterValues { it.size > 1 }.keys.toString(), idioms.size, idioms.toSet().size)
    }

    @Test
    fun theStreamFreezesNumberClassesWithTheRest() {
        var kind = 3
        val tagger = VoicePolishStream.Tagger { w ->
            VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size), IntArray(w.size) { if (w[it] == '年'.code) 0 else kind })
        }
        val stream = VoicePolishStream(numTags, tagger, freezeAfter = 1, window = 8)
        assertEquals(VoicePolishStream.Shown("2026", "年"), stream.update("二零二六年"))
        // tagged again as no number: the frozen digits keep their date
        kind = 0
        assertEquals("2026年", stream.finish("二零二六年"))
        assertEquals("2026", stream.frozenPrefix(4))
    }

    @Test
    fun anEnglishWordIsNoPartOfANumber() {
        // the tagger marking 「Windows 11」's digits: they keep their space and stay as typed
        val raw = "Windows 11"
        val text = VoicePolishTags.norm(raw)
        val none = IntArray(text.size)
        val num = IntArray(text.size).also { it[7] = 7; it[8] = 7 }
        assertEquals("Windows 11", numTags.apply(text, none, none, VoicePolishTags.spaces(raw, text), num))
    }

    // what is typed as it is said is cut after VoiceLive.ENDS: each ends a number, so no cut is inside one
    @Test
    fun everyMarkATalkIsTypedUpToEndsANumber() {
        for (c in VoiceLive.ENDS) assertTrue("$c", "$c" in VoicePolishTags.NUMBER_BREAKS)
    }

    @Test
    fun aNumberGoingOnPastTheFrozenEndShowsWholeInTheRest() {
        val tagger = VoicePolishStream.Tagger { w -> VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size), IntArray(w.size) { 3 }) }
        val stream = VoicePolishStream(numTags, tagger, freezeAfter = 1, window = 8)
        // 二零二 frozen, 六 not: not 「202」 then 「六」
        assertEquals(VoicePolishStream.Shown("", "二零二六"), stream.update("二零二六"))
        assertEquals("2026", stream.finish("二零二六"))
    }

    // a raw text kept whole, as the stream polishes it: spaces and marks' widths from the raw text
    private fun keptWhole(raw: String, t: VoicePolishTags = tags, num: IntArray? = null): String {
        val text = VoicePolishTags.norm(raw)
        val keep = IntArray(text.size)
        return t.apply(text, keep, keep, VoicePolishTags.spaces(raw, text), num, VoicePolishTags.asciiMarks(raw, text))
    }

    // English marks and their spaces; a full width mark said in Chinese stays
    @Test
    @Uat("VO-36")
    fun aMarkKeepsTheWidthTheRecognizerWroteItIn() = assertRows(
        "an English sentence's marks stay ASCII, the space after its comma kept (F5885)" to {
            assertEquals("Yes, I know?好的？", keptWhole("Yes, I know? 好的？"))
        },
        "ASCII English stays ASCII (F6513)" to { assertEquals("Hello, world", keptWhole("Hello, world")) },
        "a full width comma after an English word in Chinese stays full width (F6513)" to {
            assertEquals("我买了iPhone，很好用", keptWhole("我买了iPhone，很好用"))
        },
        "a full width ！ after an English word stays (F6513)" to { assertEquals("我喜欢Python！", keptWhole("我喜欢Python！")) },
        "after a number written from Chinese, the mark follows the number, not the word before it (F6513)" to {
            val num = IntArray(VoicePolishTags.norm("买了iPhone十五，").size).also { it[8] = 1; it[9] = 1 }
            assertEquals("买了iPhone15，", keptWhole("买了iPhone十五，", numTags, num))
        },
        "an ASCII comma after a number written from Chinese is the number's, full width: the word before it is not what it follows" to {
            val num = IntArray(VoicePolishTags.norm("买了iPhone十五,").size).also { it[8] = 1; it[9] = 1 }
            assertEquals("买了iPhone15，", keptWhole("买了iPhone十五,", numTags, num))
        },
        "after digits the full width comma stays (F6513)" to { assertEquals("Windows 11，", keptWhole("Windows 11，")) },
        "a non-breaking space is one to spaces as to norm (F6490)" to { assertEquals("Windows 11", keptWhole("Windows\u00a011")) },
    )

    // nothing after 。 either (。。 would read as an ellipsis)
    @Test
    @Uat("VO-36")
    fun nothingIsWrittenAfterAFullStop() {
        val stop = VoicePolishTags.norm("好。")
        val after = intArrayOf(0, tags.afters.indexOf("。"))
        tags.guarded(stop, IntArray(stop.size), after)
        assertEquals(0, after[1])
    }

    // the polished prefix shown is cached while its characters, spaces and marks' widths hold
    @Test
    fun theShownPrefixFollowsAChangeInsideIt() {
        fun stream() = VoicePolishStream(tags, { w -> VoicePolishStream.Labels(IntArray(w.size), IntArray(w.size)) }, freezeAfter = 1, window = 8)
        assertRows(
            "a space coming between two frozen letters shows" to {
                val s = stream()
                assertEquals(VoicePolishStream.Shown("ab", "c"), s.update("abc"))
                assertEquals(VoicePolishStream.Shown("a b", "c"), s.update("a bc"))
                assertEquals("a bc", s.finish("a bc"))
            },
            "a frozen character revised shows revised" to {
                val s = stream()
                s.update("abc")
                assertEquals(VoicePolishStream.Shown("xb", "c"), s.update("xbc"))
            },
            "a frozen mark recognised again in ASCII shows ASCII" to {
                val s = stream()
                assertEquals(VoicePolishStream.Shown("Hi，", "a"), s.update("Hi，a"))
                assertEquals(VoicePolishStream.Shown("Hi,", " a"), s.update("Hi, a"))
            },
        )
    }

    @Test
    fun funMarksStrippedLeaveWhatTheTaggerReads() = assertRows(
        "Chinese marks and quotes" to { assertEquals("他说好的我们走吧", VoicePolishTags.unmarked("他说：“好的。”我们走吧！")) },
        "an English sentence's marks, a space kept between its words" to { assertEquals("Hello world", VoicePolishTags.unmarked("Hello,world.")) },
        "a point inside a number or a word, and an apostrophe, stay" to { assertEquals("涨了3.5万Node.js don't", VoicePolishTags.unmarked("涨了3.5万，Node.js don't。")) },
        "nothing to strip: as it is" to { assertEquals("今天天气不错", VoicePolishTags.unmarked("今天天气不错")) },
    )

    // the tagger trained on text without marks: with addMarks off it reads Fun-ASR's text without them, and Fun's marks are typed
    @Test
    fun withoutAddMarksTheRecognizersMarksAreWrittenInPlaceOfTheTaggers() {
        val read = mutableListOf<String>()
        // 嗯 deleted, 。 after 了 (never written here), 二零二六 a date
        val tagger = VoicePolishStream.Tagger { w ->
            read += String(w, 0, w.size)
            VoicePolishStream.Labels(
                IntArray(w.size) { if (w[it] == '嗯'.code) VoicePolishTags.DEL else VoicePolishTags.KEEP },
                IntArray(w.size) { if (w[it] == '了'.code) 2 else 0 },
                IntArray(w.size) { if (w[it].toChar() in "二零六") 3 else 0 },
            )
        }
        fun stream() = VoicePolishStream(numTags, tagger, freezeAfter = 2, window = 8, addMarks = false)
        assertRows(
            "the tagger reads no mark; Fun's comma stays, the tagger's 。 is not written" to {
                assertEquals("我到了，二零二六年见。".let { stream().finish(it) }, "我到了，2026年见。")
                assertTrue(read.toString(), read.none { w -> w.any { it in "，。" } })
            },
            "a deleted sound's mark at the start goes, inside it is one mark" to {
                assertEquals("我，想", stream().finish("嗯，我，嗯，想"))
                assertEquals("我们走吧。好的", stream().finish("我们走吧。嗯，好的"))
                assertEquals("今天很好。", stream().finish("今天很好，嗯。"))
            },
            "an English word's ASCII mark stays ASCII" to { assertEquals("OK,好的", stream().finish("OK, 好的")) },
            "a point between sentences is a mark with its space, inside a number or e.g part of it" to {
                assertEquals("OK. Thanks.", stream().finish("OK. Thanks."))
                assertEquals("Windows 11. Next", stream().finish("Windows 11. Next"))
                assertEquals("3.5个e.g", stream().finish("3.5个e.g"))
                // a spaced ... is one 「…」 as the tagger reads it, the number's point after it still the number's
                val r = VoicePolishTags.read("等等. .. 3.5个", unmarked = true)
                assertEquals("等等3.5个", String(r.text, 0, r.text.size))
                assertEquals("…", r.marks!![1])
            },
            "what is not frozen shows with its marks, the frozen part counted without them" to {
                val s = stream()
                assertEquals(VoicePolishStream.Shown("我到，", "了吗？"), s.update("我到，了吗？"))
                assertEquals(VoicePolishStream.Shown("我到，了吗？", "你，好"), s.update("我到，了吗？你，好"))
                assertEquals("我到，", s.frozenPrefix("我到，"))
            },
            "a mark changed inside the frozen part shows changed" to {
                val s = stream()
                s.update("我到，了吗？你好")
                assertEquals(VoicePolishStream.Shown("我到、了吗？", "你好"), s.update("我到、了吗？你好"))
            },
        )
    }

    // Fun-ASR writes some numbers in digits itself: the characters next to them are no part of a number the tagger marks
    @Test
    fun charactersNextToTheRecognizersDigitsStayAsSaid() {
        fun guardedNum(raw: String, marked: String): String {
            val text = VoicePolishTags.norm(raw)
            val op = IntArray(text.size)
            val after = IntArray(text.size)
            val num = IntArray(text.size) { if (raw[it] in marked) 1 else 0 }
            numTags.guarded(text, op, after, num)
            return numTags.apply(text, op, after, num = num)
        }
        assertRows(
            "a 十 after digits: not 310" to { assertEquals("3十个人", guardedNum("3十个人", "3十")) },
            "before digits too" to { assertEquals("十5个", guardedNum("十5个", "十5")) },
            "a number of characters apart from the digits is still one" to { assertEquals("3个和20个", guardedNum("3个和二十个", "3二十")) },
            "the digits themselves never deleted, as written" to { assertEquals("2002年", guardedNum("2002年", "2002")) },
            "digits ending the frozen part before it count too" to {
                val text = VoicePolishTags.norm("十个")
                val num = intArrayOf(1, 0)
                numTags.guarded(text, IntArray(2), IntArray(2), num, lead = VoicePolishTags.norm("3"))
                assertEquals(listOf(0, 0), num.toList())
            },
        )
    }
}
