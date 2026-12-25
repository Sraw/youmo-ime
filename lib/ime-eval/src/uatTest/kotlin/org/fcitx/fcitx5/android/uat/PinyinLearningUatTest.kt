/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.learn.Tier
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/06-pinyin.md: what full pinyin learns from a user's picks, and its pins and forgetting; each case from B0. */
class PinyinLearningUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun EngineReplay.wxm(): List<String> {
        focus("")
        commit("。")
        type("wxm")
        return candidates.also { backspace(3) }
    }

    @Test
    @Uat("PY-34")
    fun aNamePickedPieceByPieceTwiceIsAWordAndInItsInitials() = with(EngineReplay()) {
        val start = wangXiaoming()
        assertEquals("before anything learned: $start", "王小明", start.first())
        backspace("wangxiaoming".length)
        val initials = wxm()
        learnWangXiaoming { n, shown -> if (n == 1) assertEquals("once: $shown", listOf("王小明", "汪小明"), shown.take(2)) }
        assertEquals("twice", "汪小明", wangXiaoming().first())
        backspace("wangxiaoming".length)
        val after = wxm()
        assertEquals("wxm $after (before: ${initials.take(3)})", initials.first(), after.first())
        assertEquals("wxm $after", "汪小明", after[1])
    }

    @Test
    @Uat("PY-54")
    fun afterTheSameWordsPickedOnceIsSecondTwiceFirst() = with(EngineReplay()) {
        // the field emptied between them: after 他点了他 the model's own first is another
        // the model's own first, whichever it is: 的脸 and 得了 are 0.005 apart there, and compiling the data anew may swap them
        val first = afterTa("dl", "点了").first()
        assertNotEquals("点了", first)
        assertEquals(listOf(first, "点了"), afterTa("dl", "点了").take(2))
        assertEquals(listOf("点了", first), afterTa("dl", null).take(2))
    }
    // U-20 (D32 B): the input after 他, picked or not, the list as shown; the field then emptied
    private fun EngineReplay.afterTa(keys: String, pick: String?, after: Boolean = true): List<String> {
        if (after) {
            type("ta")
            pick("他")
        }
        type(keys)
        val shown = candidates
        if (pick != null) pick(pick) else backspace(keys.length)
        focus("")
        commit("。")
        return shown
    }

    @Test
    @Uat("PY-09")
    fun aWordTypedTwiceInFullGoesThirdUnderItsInitials() = with(EngineReplay()) {
        assertTrue("fresh", "奉化" !in afterTa("fh", null).take(4))
        val first = afterTa("dl", null).first()
        repeat(2) { afterTa("fenghua", "奉化") }
        val fh = afterTa("fh", "奉化")
        assertEquals("fh $fh", 2, fh.indexOf("奉化"))
        afterTa("fh", "奉化")
        assertEquals("picked twice under fh", "奉化", afterTa("fh", null).first())
        repeat(2) { afterTa("dianle", "点了") }
        val dl = afterTa("dl", null)
        assertEquals("dl $dl", first, dl.first())
        assertTrue("dl $dl", "点了" in dl.take(3))
    }

    @Test
    @Uat("PY-09")
    fun aWordUsedUnderTheInitialsStaysFirstThere() = with(EngineReplay()) {
        // 知道 made zd's first by two picks there (真的 is first fresh)
        repeat(2) {
            focus("")
            type("zd")
            pick("知道")
        }
        repeat(2) {
            focus("")
            type("zhidao")
            pick("指导")
        }
        focus("")
        type("zd")
        val zd = candidates
        assertEquals("zd $zd", "知道", zd.first())
        assertTrue("zd $zd", "指导" in zd.take(3))
    }

    private fun EngineReplay.fenghuaTwice() = repeat(2) { afterTa("fenghua", "奉化") }

    @Test
    @Uat("PY-09")
    fun aWordTypedTwiceInFullGoesThirdUnderPartsOfItToo() = with(EngineReplay()) {
        fenghuaTwice()
        for (keys in listOf("fengh", "feng'h")) {
            val shown = afterTa(keys, null)
            assertEquals("$keys $shown", 2, shown.indexOf("奉化"))
        }
        // the emoji of the first after the lifted word: one Android 14 draws
        repeat(2) { afterTa("shoujia", "售价") }
        val shown = afterTa("shouj", null)
        assertEquals("shouj $shown", listOf("手机", "收集", "售价", "📱"), shown.take(4))
    }

    // a pin in front, the rest a place down: the lifted word fourth (the pin the first word after it, its names' emoji skipped)
    @Test
    @Uat("PY-09c")
    fun aPinGoesFirstAndTheLiftedWordAPlaceDown() = with(EngineReplay()) {
        fenghuaTwice()
        type("ta")
        pick("他")
        type("fh")
        val before = candidates
        assertEquals("fh $before", 2, before.indexOf("奉化"))
        val c = before.drop(3).first { w -> w.all { it in '\u4e00'..'\u9fff' } }
        learn(LearningOp.Pin(before.indexOf(c), c))
        backspace(2)
        focus("")
        commit("。")
        // the pin's emoji (😡 of 发火) goes beside it: the words alone
        val after = afterTa("fh", null).filter { t -> t.all { it in '\u4e00'..'\u9fff' } }
        assertEquals("fh ${before.take(6)}", listOf(c, before[0], before[1], "奉化"), after.take(4))
    }

    private fun EngineReplay.why(text: String) = (learn(LearningOp.Menu(candidates.indexOf(text), text)) as LearningResult.Menu).why?.tier

    // 为什么排在这 (U-81): the lift and the floor have reasons of their own, the first not the lift's
    @Test
    @Uat("PY-09d")
    fun whyItIsHereTellsTheLiftAndTheFloor() = with(EngineReplay()) {
        fenghuaTwice()
        type("ta")
        pick("他")
        type("fh")
        assertEquals(Tier.LIFTED, why("奉化"))
        assertNotEquals(Tier.LIFTED, why(candidates.first()))
        backspace(2)
        focus("")
        afterTa("dl", "点了")
        type("dianl")
        assertEquals(Tier.FLOORED, why("点了"))
    }

    // 滑行 is full pinyin's full spelling (CommitRecorder.code)
    @Test
    @Uat("PY-77b")
    fun aWordGlidedTwiceGoesThirdUnderItsInitials() = with(EngineReplay()) {
        assertTrue("fresh", "奉化" !in afterTa("fh", null).take(5))
        repeat(2) {
            type("ta")
            pick("他")
            glide("fenghua")
            pick("奉化")
            focus("")
            commit("。")
        }
        val fh = afterTa("fh", null)
        assertTrue("fh $fh", "奉化" in fh.take(3))
    }

    @Test
    @Uat("PY-09b")
    fun aWordCorrectedToUnderTheInitialsIsNoLowerThanSecondInFullTillItExpires() = with(EngineReplay()) {
        // no word before: after 他, 他点了 is read so anyway
        assertTrue("fresh", "点了" !in afterTa("dianl", null, after = false).take(2))
        // picked after 他, where the dl list has it to pick; counted under dl whatever the word before
        afterTa("dl", "点了")
        assertTrue("dianl", "点了" in afterTa("dianl", null, after = false).take(2))
        assertTrue("dianle", "点了" in afterTa("dianle", null, after = false).take(2))
        // 30 typing days with no 点了 under dl: its row, its corrections and the floor gone
        repeat(31) {
            UatEngines.Clock.days(1)
            focus("")
            type("nihao")
            space()
        }
        // no word before (你好 just committed would read 你好点了 by context)
        focus("")
        type("dianl")
        assertTrue("expired: $candidates", "点了" !in candidates.take(2))
    }

    @Test
    @Uat("PY-31")
    fun pinnedFirstThenUnpinned() = with(EngineReplay()) {
        type("shi")
        val before = candidates
        val pinned = before[4]
        assertEquals(LearningResult.Done::class, learn(LearningOp.Pin(4, pinned))::class)
        focus("")
        type("shi")
        val after = candidates
        assertEquals("pinned first: $after", pinned, after.first())
        assertEquals("the rest a place down", before.filter { it != pinned }.take(3), after.subList(1, 4))
        // a pin looks at no context
        focus("")
        type("ta")
        pick("他")
        type("shi")
        expectFirst(pinned)
        assertEquals("a custom phrase written", "", UatEngines.phrases)
        focus("")
        type("shi")
        learn(LearningOp.Unpin(0, pinned))
        focus("")
        type("shi")
        expectFirst(before.first())
    }

    @Test
    @Uat("PY-32")
    fun forgettingWhatWasLearned() = with(EngineReplay()) {
        val start = repeat3TaDl()
        assertEquals("the precondition", "点了", candidates.first())
        learn(LearningOp.Delete(0, "点了"))
        while (preedit.isNotEmpty()) backspace()
        expectText("他")
        type("dl")
        val after = candidates
        assertEquals("forgotten: $after (before ${start.take(4)})", start.first(), after.first())
        assertNotEquals("点了", after[1])
    }

    // 他 dl, 点了 picked twice in a field emptied each time, then 他 dl a third time: what dl offered the first time
    private fun EngineReplay.repeat3TaDl(): List<String> {
        var first: List<String> = emptyList()
        repeat(3) { n ->
            focus("")
            type("ta")
            pick("他")
            type("dl")
            if (n == 0) first = candidates
            if (n < 2) pick("点了")
        }
        return first
    }
}
