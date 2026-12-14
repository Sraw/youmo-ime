/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.KeyedRows
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Word
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

class StrokeSessionTest {

    private fun StrokeSession.type(keys: String): Snapshot {
        var s: Snapshot? = null
        for (k in keys) s = apply(Action.Key(screen(k)))
        return s!!
    }

    // h s p n z * ' as the screen's keys send them
    private fun screen(k: Char): Char = when (k) {
        StrokeKeys.WILDCARD -> StrokeKeys.ANY
        StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
        else -> StrokeKeys.CHARS[Strokes.KEYS.indexOf(k)]
    }

    @Test
    fun `strokes show as typed and find their characters`() {
        val s = strokeSession()
        val shown = s.type("sz")
        assertEquals("丨乛", shown.preedit)
        assertEquals(listOf("中", "国", "口", "日"), shown.candidates)
        assertTrue(shown.actionable)
        val wild = s.type("*")
        assertEquals("丨乛＊", wild.preedit)
        val picked = s.apply(Action.Select(0))
        assertEquals("中", picked.commit)
        assertEquals("", picked.preedit)
    }

    @Test
    fun `a character of just the strokes typed comes second`() {
        // 二 (hh) is less likely than 三 and 王 (hh…) but wanted now
        val s = strokeSession()
        val shown = s.type("hh")
        assertEquals(listOf("天", "二", "三", "王"), shown.candidates)
        // already first: stays
        assertEquals("人", s.apply(Action.Reset).let { s.type("pn") }.candidates[0])
        // 中 of just p already third, 二 of just p too: 二 comes second and 中 stays third, not pushed to fourth
        val strokes = strokeTable("...\n一\tpnn\n人\tpss\n中\tp\n大\tph\n二\tp\n")
        val two = StrokeSession(StrokeIndex(strokes), strokeWords(strokes), strokeLanguage())
        assertEquals(listOf("一", "二", "中", "人", "大"), two.type("p").candidates)
    }

    @Test
    fun `the text before reorders the first candidates`() {
        val s = strokeSession()
        assertEquals("中", s.type("sz").candidates[0])
        s.apply(Action.Reset)
        s.apply(Action.Context("中", host = true))
        // 国 follows 中 (中国)
        assertEquals("国", s.type("sz").candidates[0])
    }

    @Test
    fun `idle the wildcard and split keys type their faces, 重输 does nothing`() {
        val s = strokeSession()
        assertEquals("、", s.apply(Action.Key(StrokeKeys.SPLIT)).commit)
        assertEquals("*", s.apply(Action.Key(StrokeKeys.ANY)).commit)
        val clear = s.apply(Action.Key(StrokeKeys.CLEAR))
        assertEquals("", clear.commit)
        assertTrue(clear.handled)
        // a hardware * or ' is the app's while idle, a hardware h a stroke
        assertFalse(s.reads('*'))
        assertFalse(s.reads('\''))
        assertTrue(s.reads('h'))
        s.apply(Action.Key('h'))
        assertTrue(s.reads('*'))
        assertTrue(s.reads('\''))
        assertFalse(s.reads('a'))
    }

    @Test
    fun `重输 and Backspace take back what is typed`() {
        val s = strokeSession()
        s.type("szh")
        assertEquals("丨乛", s.apply(Action.Backspace).preedit)
        val cleared = s.apply(Action.Key(StrokeKeys.CLEAR))
        assertEquals("", cleared.preedit)
        assertTrue(cleared.candidates.isEmpty())
        // nothing typed: the app's Backspace
        assertFalse(s.apply(Action.Backspace).handled)
    }

    @Test
    fun `Enter puts in the strokes as shown, another key the first candidate before it`() {
        val s = strokeSession()
        s.type("hs")
        assertEquals("一丨", s.apply(Action.CommitRaw).commit)
        s.type("pn")
        val ended = s.apply(Action.Key('，'))
        assertEquals("人", ended.commit)
        assertFalse(ended.handled)
    }

    @Test
    fun `split types a word a character's first strokes each`() {
        val s = strokeSession()
        val shown = s.type("sz'sz")
        assertEquals("丨乛'丨乛", shown.preedit)
        assertEquals("中国", shown.candidates[0])
        // an empty last part: any character, nothing composed; the first part's characters after
        assertEquals(listOf("人口", "人心", "人"), s.apply(Action.Reset).let { s.type("p'") }.candidates)
        // a second split in a row adds nothing
        assertEquals("丿'", s.type("'").preedit)
        // nor one past the twelfth character
        s.apply(Action.Reset)
        assertEquals(List(12) { "一" }.joinToString("'"), s.type("h'".repeat(12)).preedit)
    }

    @Test
    @Uat("TBL-92")
    fun `words the user added by hand are typed a part a character, up to twelve, read anew as they change`() {
        var added = listOf("中国人口心", "王")
        var changes = 0
        val s = strokeSession(Learner(strokeData), added = StrokeSession.Added({ changes }) { added })
        assertEquals("中国人口心", s.type("s's'p's'n").candidates[0])
        s.apply(Action.Reset)
        val twelve = "一二三十王大天人口日中国"
        added = listOf(twelve)
        changes++
        assertEquals(twelve, s.type("h'h'h'h'h'h'h'p's's's's").candidates[0])
        s.apply(Action.Reset)
        assertTrue("中国人口心" !in s.type("s's'p's'n").candidates)
    }

    @Test
    @Uat("TBL-92")
    fun `a word put in whole leads after under any strokes of its characters, the most used first`() {
        val learner = Learner(strokeData)
        val s = strokeSession(learner)
        s.apply(Action.Context("", host = true, started = true))
        assertEquals(listOf("人口", "人心"), s.type("p'").candidates.take(2))
        s.apply(Action.Reset)
        // picked under strokes 人口 has not: 人心 alone, no 调频 of p' learned
        assertEquals("人心", s.type("p'n").let { s.apply(Action.Select(0)) }.commit)
        assertEquals(listOf("人心", "人口"), s.type("p'").candidates.take(2))
        s.apply(Action.Reset)
        repeat(2) { s.type("pn'sz"); s.apply(Action.Select(0)) }
        assertEquals(listOf("人口", "人心"), s.type("p'").candidates.take(2))
        // forgotten, it is put in whole no more
        learner.habits.forget("人口")
        s.apply(Action.Reset)
        assertEquals(listOf("人心", "人口"), s.type("p'").candidates.take(2))
    }

    @Test
    fun `with no word the sentence model's pairs lead, the first part's characters after go in alone`() {
        val s = strokeSession()
        s.type("hh'h")
        val all = s.candidates(0, 1000).map { it.text }
        assertEquals("天一", all[0])
        val at = all.indexOf("天")
        assertTrue(all.subList(0, at).all { it.length == 2 })
        val picked = s.apply(Action.Pick(at))
        assertEquals("天", picked.commit)
        assertEquals("一", picked.preedit)
        assertEquals("一", picked.candidates[0])
    }

    @Test
    fun `words the dictionary has not whole come after its own, by the sentence model, then the first part's characters`() {
        val s = strokeSession()
        s.type("sz'sz")
        val all = s.candidates(0, 1000).map { it.text }
        assertEquals("中国", all[0])
        val firstChar = all.indexOfFirst { it.length == 1 }
        val composed = all.subList(1, firstChar)
        assertTrue(composed.toString(), composed.isNotEmpty() && composed.all { it.length == 2 && it != "中国" })
        assertEquals(composed.size, composed.toSet().size)
        // likeliest first, as the text before has them: 中 is likelier than 口 and 国
        assertEquals("中中", composed[0])
        // the characters the first part starts, as typed alone; one picked leaves the rest typed
        assertEquals(listOf("中", "国", "口", "日"), all.subList(firstChar, firstChar + 4))
        val picked = s.apply(Action.Pick(firstChar))
        assertEquals("中", picked.commit)
        assertEquals("丨乛", picked.preedit)
        // the rest by the text before: 国 after 中
        assertEquals("国", picked.candidates[0])
    }

    @Test
    fun `a word picked under a split keeps its 调频 ranks with the first part's characters after it`() {
        val learner = Learner(strokeData)
        val s = strokeSession(learner)
        s.apply(Action.Context("", host = true, started = true))
        repeat(2) {
            s.type("sz'sz")
            assertEquals("中国", s.apply(Action.Select(0)).commit)
        }
        s.type("sz'sz")
        assertTrue(Offer.FORGET in s.offers(0))
        assertNotNull(s.why(0))
    }

    @Test
    fun `a word pinned or picked under a split stays listed, though the sentence model would leave it out`() {
        val learner = Learner(strokeData)
        val s = strokeSession(learner)
        s.apply(Action.Context("", host = true, started = true))
        val listed = s.type("sz'sz").let { s.candidates(0, 1000).map { it.text } }
        val chars = listOf("中", "国", "口", "日")
        val left = chars.flatMap { a -> chars.map { b -> a + b } }.filter { it !in listed }
        assertTrue(listed.toString(), left.size >= 2)
        val code = Code(Kinds.table(StrokeLookup.BLOCK_TABLE), "sz'sz")
        learner.habits.pin(code, left[0], "", true)
        s.apply(Action.Reset)
        assertEquals(left[0], s.type("sz'sz").candidates[0])
        assertTrue(Offer.UNPIN in s.offers(0))
        // picked there (调频), not pinned
        val kind = Kinds.table(StrokeLookup.BLOCK_TABLE)
        learner.habits.record(KeyedRows.of(kind, listOf(KeyedRows.Pick("sz'sz", left[1], Row.HOW_PICKED, listed[0])), listOf(Word(left[1], "")), ""))
        s.apply(Action.Reset)
        val now = s.type("sz'sz").let { s.candidates(0, 1000).map { it.text } }
        assertTrue(now.toString(), left[1] in now)
        assertTrue(Offer.FORGET in s.offers(now.indexOf(left[1])))
    }

    @Test
    fun `what was pinned or picked under an order no longer the table's does not come back`() {
        val learner = Learner(strokeData)
        val s = strokeSession(learner)
        val kind = Kinds.table(StrokeLookup.BLOCK_TABLE)
        // kept from a table that had Taiwan's 必 pnznn too
        learner.habits.pin(Code(kind, "pn"), "必", "", true)
        learner.habits.record(KeyedRows.of(kind, listOf(KeyedRows.Pick("p'n", "必心", Row.HOW_PICKED, "人心")), listOf(Word("必心", "")), ""))
        assertEquals(listOf("人"), s.type("pn").candidates)
        assertTrue("必心" !in s.apply(Action.Reset).let { s.type("p'n") }.let { s.candidates(0, 1000).map { it.text } })
        // pinned under its one order, it leads
        learner.habits.pin(Code(kind, "n"), "必", "", true)
        assertEquals("必", s.apply(Action.Reset).let { s.type("n") }.candidates[0])
    }

    @Test
    fun `no word is composed of a part starting with a wildcard`() {
        val s = strokeSession()
        s.type("sz'*z")
        val words = s.candidates(0, 1000).map { it.text }.filter { it.length > 1 }
        assertTrue(words.toString(), words.isNotEmpty() && words.all { it in setOf("中国", "人口", "人心") })
    }

    @Test
    fun `a character picked for a split with nothing after it ends the typing and 联想 follows`() {
        val s = strokeSession(predict = true)
        val shown = s.type("sz'").candidates
        val picked = s.apply(Action.Pick(shown.indexOf("中")))
        assertEquals("中", picked.commit)
        assertEquals("", picked.preedit)
        assertTrue(picked.predicting)
        assertTrue("心" in picked.candidates || "国" in picked.candidates)
    }

    @Test(timeout = 20_000)
    fun `while the warm-up makes the word buckets a split shows characters, not waiting`() {
        val strokes = strokeTable()
        val asked = CountDownLatch(1)
        val go = CountDownLatch(1)
        val words = StrokeWords(strokes, strokeData.vocabulary.size, strokeData.vocabulary::word, {
            asked.countDown()
            go.await()
            strokeData.model.score(it)
        })
        val warmUp = Thread { words.build() }.apply { start() }
        try {
            asked.await()
            assertTrue(words.making)
            val s = StrokeSession(StrokeIndex(strokes), words, strokeLanguage())
            assertEquals(listOf("中", "国", "口", "日"), s.type("sz'sz").candidates)
            go.countDown()
            warmUp.join()
            assertFalse(words.making)
            assertEquals("中国", s.apply(Action.Reset).let { s.type("sz'sz") }.candidates[0])
        } finally {
            go.countDown()
        }
    }

    private fun StrokeWords.awaitReady() {
        while (!ready()) Thread.sleep(5)
    }

    @Test(timeout = 20_000)
    fun `word buckets no warm-up made, or whose warm-up failed, are made aside, a split showing characters till then`() {
        // the making held at its first word till the characters alone are seen
        fun madeAside(warmUpThrows: Boolean) {
            val strokes = strokeTable()
            val go = CountDownLatch(1)
            val thrown = AtomicBoolean(!warmUpThrows)
            val words = StrokeWords(strokes, strokeData.vocabulary.size, strokeData.vocabulary::word, {
                if (thrown.compareAndSet(false, true)) throw OutOfMemoryError("as a phone may")
                go.await()
                strokeData.model.score(it)
            })
            if (warmUpThrows) assertTrue(runCatching { words.build() }.isFailure)
            val s = StrokeSession(StrokeIndex(strokes), words, strokeLanguage())
            try {
                assertEquals(listOf("中", "国", "口", "日"), s.type("sz'sz").candidates)
                assertTrue(words.making)
            } finally {
                go.countDown()
            }
            words.awaitReady()
            assertEquals("中国", s.apply(Action.Reset).let { s.type("sz'sz") }.candidates[0])
        }
        assertRows(
            "no warm-up made" to { madeAside(warmUpThrows = false) },
            "a warm-up that threw once (out of memory), made again aside" to { madeAside(warmUpThrows = true) },
        )
    }

    @Test(timeout = 20_000)
    fun `word buckets whose making failed are made once more aside, then no more, characters alone`() {
        val strokes = strokeTable()
        // a making throws at the first word it scores: one count a making
        val makings = AtomicInteger()
        val words = StrokeWords(strokes, strokeData.vocabulary.size, strokeData.vocabulary::word, {
            makings.incrementAndGet()
            throw OutOfMemoryError("as a phone may")
        })
        // the warm-up's build failing
        assertTrue(runCatching { words.build() }.isFailure)
        assertFalse(words.making)
        val s = StrokeSession(StrokeIndex(strokes), words, strokeLanguage())
        // the second, aside: an Error too is caught on its thread
        assertEquals(listOf("中", "国", "口", "日"), s.type("sz'sz").candidates)
        while (words.making) Thread.sleep(5)
        assertEquals(2, makings.get())
        repeat(2) {
            assertEquals(listOf("中", "国", "口", "日"), s.apply(Action.Reset).let { s.type("sz'sz") }.candidates)
            assertFalse(words.making)
        }
        assertEquals(2, makings.get())
        assertFalse(words.built)
    }

    @Test
    @Uat("TBL-67")
    fun `picks are learned under the strokes and reorder them, none under a wildcard`() {
        val learner = Learner(strokeData)
        val s = strokeSession(learner)
        // learned only where the field is known
        s.apply(Action.Context("", host = true, started = true))
        s.type("sz")
        assertEquals("口", s.apply(Action.Select(2)).commit)
        // once: right after the first; twice running: first
        assertEquals(listOf("中", "口"), s.type("sz").candidates.take(2))
        s.apply(Action.Select(1))
        assertEquals("口", s.type("sz").candidates[0])
        assertNotNull(s.why(0))
        s.apply(Action.Reset)
        // a wildcard's pick is no code of the character
        s.type("*z")
        s.apply(Action.Select(4))
        assertTrue(learner.habits.uses(Code(Kinds.table(StrokeLookup.BLOCK_TABLE), "*z"), Words.of("日")) == 0)
        assertEquals(emptySet<Offer>(), s.type("*z").let { s.offers(0) - Offer.FORGET })
        // a first part's character picked under a split: learned under neither the split's strokes nor its own
        s.apply(Action.Reset)
        val sz = Code(Kinds.table(StrokeLookup.BLOCK_TABLE), "sz")
        val was = learner.habits.uses(sz, Words.of("口"))
        val split = s.type("sz'sz").let { s.candidates(0, 1000).map { it.text } }
        assertEquals("口", s.apply(Action.Pick(split.indexOf("口"))).commit)
        assertEquals(0, learner.habits.uses(Code(Kinds.table(StrokeLookup.BLOCK_TABLE), "sz'sz"), Words.of("口")))
        assertEquals(was, learner.habits.uses(sz, Words.of("口")))
        // the rest left typed, a pick as any other: learned
        assertEquals("口", s.apply(Action.Pick(s.candidates(0, 1000).indexOfFirst { it.text == "口" })).commit)
        assertTrue(learner.habits.uses(sz, Words.of("口")) > was)
    }

    @Test
    @Uat("TBL-67")
    fun `调频 off keeps the order, pins and blocks still hold`() {
        val learner = Learner(strokeData)
        val s = strokeSession(learner, StrokeSession.Options(orderByUse = false))
        s.type("sz")
        s.apply(Action.Select(2))
        s.type("sz")
        s.apply(Action.Select(2))
        assertEquals("中", s.type("sz").candidates[0])
        assertTrue(Offer.PIN in s.offers(3))
        s.apply(Action.Pin(3))
        assertEquals("日", s.apply(Action.Reset).let { s.type("sz") }.candidates[0])
        assertTrue(Offer.UNPIN in s.offers(0))
        s.apply(Action.Block(0))
        assertFalse("日" in s.apply(Action.Reset).let { s.type("sz") }.candidates)
    }

    @Test
    fun `after a pick 联想 is offered and taken`() {
        val s = strokeSession(predict = true)
        s.type("szhs")
        val picked = s.apply(Action.Select(0))
        assertEquals("中", picked.commit)
        assertTrue(picked.predicting)
        assertTrue("心" in picked.candidates || "国" in picked.candidates)
        val next = s.apply(Action.Select(0))
        assertTrue(next.commit.isNotEmpty())
    }

    @Test
    fun `a character goes ahead after text it follows well, and only by its one order`() {
        val s = strokeSession()
        assertEquals(listOf("心", "必"), s.type("nz").candidates)
        s.apply(Action.Reset)
        s.apply(Action.Context("一", host = true))
        assertEquals(listOf("必", "心"), s.type("nz").candidates)
        // Taiwan's order of 必, not the table's
        assertEquals(listOf("人"), s.apply(Action.Reset).let { s.type("pn") }.candidates)
    }

    @Test
    fun `a key no stroke puts in every part before it, strokes of nothing dropped`() {
        val s = strokeSession()
        s.type("hhsh'h")
        val put = s.apply(Action.Key(','))
        assertEquals("王一", put.commit)
        assertEquals("", put.preedit)
        assertFalse(put.handled)
        s.type("zzzzzzzz")
        val none = s.apply(Action.Key(','))
        assertEquals("", none.commit)
        assertEquals("", none.preedit)
        assertFalse(none.handled)
    }

    @Test
    fun `the users words lead the dictionarys two at most`() {
        val learner = Learner(strokeData)
        val own = listOf("人王" to "wang", "人日" to "ri", "人十" to "shi")
        own.forEach { (w, r) -> learner.model.own(UserModel.Entry(w, syl("ren", r))) }
        val s = strokeSession(learner)
        val shown = s.type("p'").candidates
        assertEquals(listOf("人口", "人心"), shown.subList(2, 4))
        assertEquals(own.map { it.first }.toSet(), (shown.take(2) + shown.drop(4)).toSet())
        // one saved after the session read them (as 记住 does), typed most: read anew, it leads
        s.apply(Action.Reset)
        learner.model.setCount(learner.model.own(UserModel.Entry("人大", syl("ren", "da"))), 5f)
        assertEquals("人大", s.type("p'").candidates[0])
    }

    @Test
    fun `characters typed one at a time are offered as a word, its reading the likeliest`() {
        val learner = Learner(strokeData)
        val s = strokeSession(learner)
        s.apply(Action.Context("", host = true, started = true))
        s.type("szhh")
        // 国 first, 日 of just these strokes second
        assertEquals("日", s.apply(Action.Select(1)).commit)
        s.type("hhsh")
        val second = s.apply(Action.Select(0))
        assertEquals("王", second.commit)
        val offer = second.wordOffer!!
        assertEquals("日王", offer.words.single().text)
        assertEquals("ri'wang", offer.words.single().code)
        s.apply(Action.OfferShown(offer.id))
        val tapped = s.apply(Action.Remember(offer.id, 0, "日王"))
        assertEquals("日王", tapped.commit)
        assertEquals(2, tapped.deleteBefore)
        assertEquals("日王", tapped.remembered?.text)
        // a dictionary word is not offered
        s.type("szhs")
        s.apply(Action.Select(0))
        s.type("szhhshnh")
        assertNull(s.apply(Action.Select(0)).wordOffer)
    }

    @Test
    fun `characters typed one at a time are not always offered as a word`() {
        // 日 then 王, each picked: the run a word is offered for where it is
        fun StrokeSession.typeRiWang(): Snapshot {
            type("szhh")
            apply(Action.Select(1))
            type("hhsh")
            return apply(Action.Select(0))
        }
        assertRows(
            "where nothing is learned nothing is recorded nor offered" to {
                val learner = Learner(strokeData)
                val s = strokeSession(learner)
                s.apply(Action.Context("", host = true, started = true))
                s.learning = false
                s.type("sz")
                assertEquals("口", s.apply(Action.Select(2)).commit)
                assertEquals(0, learner.habits.uses(Code(Kinds.table(StrokeLookup.BLOCK_TABLE), "sz"), Words.of("口")))
                assertNull(s.typeRiWang().wordOffer)
            },
            "an offer made while learning, tapped once it is off (a password field now): not remembered" to {
                val s = strokeSession(Learner(strokeData))
                s.apply(Action.Context("", host = true, started = true))
                val offer = s.typeRiWang().wordOffer!!
                s.apply(Action.OfferShown(offer.id))
                s.learning = false
                assertNull(s.apply(Action.Remember(offer.id, 0, "日王")).remembered)
            },
            "a blocked word is not offered to remember" to {
                val learner = Learner(strokeData)
                learner.model.block(UserModel.Entry("日王", syl("ri", "wang")))
                val s = strokeSession(learner)
                s.apply(Action.Context("", host = true, started = true))
                assertNull(s.typeRiWang().wordOffer)
            },
            "a blocked word is not found by 分词" to {
                val learner = Learner(strokeData)
                learner.model.block(UserModel.Entry("中国", syl("zhong", "guo")))
                assertFalse("中国" in strokeSession(learner).type("sz'sz").candidates)
            },
            "with 记住逐字打出的词 off nothing is offered" to {
                assertNull(strokeSession(Learner(strokeData), StrokeSession.Options(offerWords = false)).typeRiWang().wordOffer)
            },
        )
    }

    @Test
    fun `空格上屏联想词 takes the first prediction after a moment`() {
        var now = 0L
        val s = strokeSession(predict = true, options = StrokeSession.Options(spacePicksPrediction = true), now = { now })
        s.type("szhs")
        val picked = s.apply(Action.Select(0))
        assertEquals(0, picked.spacePicks)
        assertEquals(300L, picked.spacePicksIn)
        // in its first moments the bar counts down and a space is still a space
        now = 100
        assertEquals(200L, s.apply(Action.OfferShown(-1)).spacePicksIn)
        val early = s.apply(Action.Key(' '))
        assertFalse(early.handled)
        assertEquals("", early.commit)
        s.type("szhs")
        s.apply(Action.Select(0))
        assertTrue(s.reads(' '))
        now = 1000
        val spaced = s.apply(Action.Key(' '))
        assertTrue(spaced.commit.isNotEmpty())
        // the next space is a space
        assertFalse(s.reads(' '))
    }

    @Test
    fun `pages turn and hand back past the last`() {
        val s = strokeSession(options = StrokeSession.Options(pageSize = 3))
        val first = s.type("h")
        assertEquals(3, first.candidates.size)
        assertTrue(first.hasNextPage)
        val second = s.apply(Action.NextPage)
        assertEquals(1, second.page)
        assertEquals(3, second.first)
        assertEquals("三", s.apply(Action.Select(0)).commit)
    }
}
