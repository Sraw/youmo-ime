/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.table

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession.Companion.NO_PIECE
import org.fcitx.fcitx5.android.engine.handwriting.handwritingData
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Action.Backspace
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.Remember
import org.fcitx.fcitx5.android.engine.session.Action.Select
import org.fcitx.fcitx5.android.engine.session.Action.Unremember
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.user.UserScorer
import org.fcitx.fcitx5.android.input.WordOfferGate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

/** 码表学词: a run typed a character at a time offers its words; one tapped is remembered under its rule code, undoably. */
class TableWordLearningTest {

    // 汪 ig, 小 ih, 明 je; 水暖 alone at iije, 尖 leads ihj on to ihje's 小明
    private val wubi = dictionary(
        "ig 汪", "iggg 汪", "ih 小", "ihty 小", "je 明", "jeee 明", "iije 水暖", "ihjx 尖",
        "sb 李", "sbbb 李", "aa 工", "aaaa 工", "ua 的", "uaaa 的", "g 高", "g 歌", "igih 汪小",
    )

    private val learner = Learner(handwritingData)
    private val kind = Kinds.table("wubi")
    private var clock = 0L

    private fun language(d: PinyinData = handwritingData, learner: Learner = this.learner): TableLanguage {
        val readings = Predictor(d.model, d.vocabulary, d.dictionary, learner.model)
        return TableLanguage(
            TextWords(d.model, d.wordIndex, UserScorer(d.model, learner.model)), learner.model,
            reading = { text -> d.wordIndex.find(text).takeIf { it != NO_WORD }?.let(readings::reading) },
            predictor = readings, habits = learner.habits, kind = kind,
        )
    }

    private val saved = wubi.savedIn(learner.log)

    private fun session(options: TableOptions = TableOptions.WUBI, language: TableLanguage? = language()) =
        TableSession(wubi, options, saved = saved, language = language, now = { clock })

    // what each session shows being typed: a space then picks, as Keyboard sends it
    private val preedits = HashMap<TableSession, String>()

    // each key a while after the last, sent as Keyboard sends a typed key
    private fun TableSession.keys(keys: String): Snapshot {
        var last: Snapshot? = null
        for (c in keys) {
            clock += 1000
            val composing = preedits[this].orEmpty().isNotEmpty()
            last = when {
                reads(c) -> apply(Key(c))
                composing && c == ' ' -> apply(Select(0))
                else -> apply(Key(c)).let { if (it.preedit.isEmpty()) it.copy(handled = false) else it }
            }
            preedits[this] = last.preedit
        }
        return last!!
    }

    private val wangXiaoming = "ig ih je "

    @Test
    fun aRunTypedACharacterAtATimeOffersItsWholeAndItsLastTwo() {
        val s = session().keys(wangXiaoming)
        assertEquals(listOf(OfferedWord("汪小明", "iije"), OfferedWord("小明", "ihje")), s.wordOffer?.words)
        // nothing learned till one is tapped
        assertTrue(learner.log.state.tableWords.isEmpty())
    }

    @Test
    fun whatEndsARunOrIsNoWordIsNotOffered() {
        class Row(val why: String, val keys: String, val offered: List<String>?, val options: TableOptions = TableOptions.WUBI)
        assertRows(
            listOf(
                Row("one character is no word", "ig ", null),
                Row("a mark ends the run: 明 committed by 顶字 at it is not offered", "ig ih je,", null),
                Row("a space the app typed (no candidate) ends it", "ig  ih je ", listOf("小明")),
                Row("a word the table has", "ig ih ", null),
                Row("a run starting with a function word offers its last two", "ua ih je ", listOf("小明")),
                Row("the same character over and over", "aa aa ", null),
                Row("its prefix leads nowhere longer: 李明 sbje leads sb on, as a word from pinyin does", "sb je ", listOf("李明")),
                Row("the setting off", wangXiaoming, null, TableOptions.WUBI.copy(offerWords = false)),
            ),
            { it.why },
        ) { row ->
            val s = session(row.options).keys(row.keys)
            assertEquals(row.offered, s.wordOffer?.words?.map { it.text })
        }
    }

    @Test
    @Uat("TBL-11f")
    fun aTableWithNoRulesOffersNone() {
        // as 仓颉's: no 组词规则 to give a word its code
        val cangjie = CodeTable.Builder().header("键码", "abcdefghijklmnopqrstuvwxyz").header("码长", "5")
            .entry("ig", "汪").entry("ih", "小").entry("je", "明").build().toByteArray()
            .let { TableDictionary(CodeTable.load(ByteBuffer.wrap(it))) }
        val t = TableSession(cangjie, TableOptions.CANGJIE, saved = cangjie.savedIn(learner.log), language = language(), now = { clock })
        assertNull(t.keys(wangXiaoming).wordOffer)
    }

    // a comma the app typed leaves the field's text unseen to the session: the text read as tapped is what is checked
    @Test
    fun afterAPassedOnKeyTheTextReadAsTappedDecides() {
        val t = session()
        t.keys("ig ,")
        val offer = t.keys("ih je ").wordOffer!!
        assertEquals(listOf("小明"), offer.words.map { it.text })
        assertEquals(0, t.apply(Remember(offer.id, 0, "汪，小")).deleteBefore)
        assertFalse(saved.isSaved("ihje", "小明"))
        val u = session()
        u.keys("ig ,")
        val again = u.keys("ih je ").wordOffer!!
        assertEquals(2, u.apply(Remember(again.id, 0, "汪，小明")).deleteBefore)
        assertTrue(saved.isSaved("ihje", "小明"))
    }

    @Test
    fun withNoLearningNothingIsOffered() {
        val t = session()
        t.learning = false
        assertNull(t.keys(wangXiaoming).wordOffer)
        assertNull(session(language = null).keys(wangXiaoming).wordOffer)
    }

    @Test
    fun anOfferLeftOnceSeenIsNotOfferedAgainInTheField() {
        val t = session()
        val offer = t.keys(wangXiaoming).wordOffer!!
        // shown by the app, then left: the next key withdraws it
        assertEquals(offer, t.apply(Action.OfferShown(offer.id)).wordOffer)
        t.keys(",")
        assertNull(t.keys(wangXiaoming).wordOffer?.words?.firstOrNull { it.text == "汪小明" })
        // another field: offered again
        t.apply(Action.Context("", started = true, said = true))
        assertEquals("汪小明", t.keys(wangXiaoming).wordOffer?.words?.first()?.text)
    }

    // the app tells it seen once up WordOfferGate.SEEN_MS: one gone sooner was a flash, offered again in the field
    @Test
    @Uat("TBL-11b")
    fun anOfferGoneWithinASecondIsOfferedAgainInTheField() {
        val key: (TableSession, WordOfferGate) -> Unit = { t, gate -> gate.offered(t.keys(",").wordOffer) }
        val moved: (TableSession, WordOfferGate) -> Unit = { t, gate -> gate.offered(t.apply(Action.Context("汪小明", said = true)).wordOffer) }
        val another: (TableSession, WordOfferGate) -> Unit = { t, gate -> gate.offered(t.apply(Action.Context("", started = true, said = true)).wordOffer) }
        val notice: (TableSession, WordOfferGate) -> Unit = { _, gate -> gate.noticed() }
        class Row(val why: String, val goesAtMs: Long, val goes: (TableSession, WordOfferGate) -> Unit, val again: Boolean)
        assertRows(
            listOf(
                Row("the next key at 300 ms", 300, key, again = true),
                Row("the next key at 1000 ms", WordOfferGate.SEEN_MS, key, again = false),
                Row("the cursor moved in the field at 300 ms", 300, moved, again = true),
                Row("the cursor moved in the field at 1000 ms", WordOfferGate.SEEN_MS, moved, again = false),
                Row("another field at 1000 ms: a new field offers anything", WordOfferGate.SEEN_MS, another, again = true),
                Row("another notice in its place at 300 ms", 300, notice, again = true),
                Row("another notice in its place at 1000 ms", WordOfferGate.SEEN_MS, notice, again = false),
            ),
            { it.why },
        ) { row ->
            val t = session()
            val gate = WordOfferGate()
            val offer = t.keys(wangXiaoming).wordOffer!!
            gate.offered(offer)
            assertEquals(offer.id, gate.due(noticeShown = false, touchExploring = false, letters = true) { "汪小明" }?.id)
            gate.shown(offer.id, now = 0)
            // the app checks SEEN_MS after it went up: before what took it at that time, after what took it sooner
            val check = { gate.seen(now = WordOfferGate.SEEN_MS)?.let { t.apply(Action.OfferShown(it)) } }
            if (row.goesAtMs < WordOfferGate.SEEN_MS) row.goes(t, gate)
            check()
            if (row.goesAtMs >= WordOfferGate.SEEN_MS) row.goes(t, gate)
            t.keys(",")
            assertEquals(row.again, t.keys(wangXiaoming).wordOffer?.words?.any { it.text == "汪小明" } == true)
        }
    }

    // one the app held back (another notice up, a finger down) was never seen: offered again
    @Test
    @Uat("TBL-11b")
    fun anOfferNeverShownIsOfferedAgain() {
        val t = session()
        val offer = t.keys(wangXiaoming).wordOffer!!
        // an older offer's id is no showing of this one
        t.apply(Action.OfferShown(offer.id - 1))
        t.keys(",")
        assertEquals("汪小明", t.keys(wangXiaoming).wordOffer?.words?.first()?.text)
    }

    // a tap is checked against the field's text: where it does not read, a tap could only do nothing
    @Test
    @Uat("TBL-11a")
    fun aFieldThatDoesNotReadIsOfferedNothing() {
        val t = session()
        t.apply(Action.Context("", started = true))
        assertNull(t.keys(wangXiaoming).wordOffer)
        t.apply(Action.Context("", started = true, said = true))
        assertEquals("汪小明", t.keys(wangXiaoming).wordOffer?.words?.first()?.text)
    }

    // a word the table has under a shorter code of its own (a 简码) is no new word
    @Test
    fun aWordTheTableHasUnderAShorterCodeIsNotOffered() {
        val shorter = dictionary("ig 汪", "ih 小", "je 明", "iij 汪小明", "iije 水暖", "ihjx 尖")
        val t = TableSession(shorter, TableOptions.WUBI, saved = shorter.savedIn(learner.log), language = language(), now = { clock })
        assertEquals(listOf("小明"), t.keys(wangXiaoming).wordOffer?.words?.map { it.text })
    }

    // igi alone commits 江 before 汪小's igih is typed whole: offered, it could never be typed
    @Test
    @Uat("TBL-11b")
    fun aWordALoneShorterCodeCommitsFirstIsNotOffered() {
        val lone = dictionary("ig 汪", "ih 小", "igi 江")
        val t = TableSession(lone, TableOptions.WUBI, saved = lone.savedIn(learner.log), language = language(), now = { clock })
        assertNull(t.keys("ig ih ").wordOffer)
    }

    // 二笔's ; is a code key there: typed as one, it ends no run
    @Test
    @Uat("TBL-11f")
    fun erbisSemicolonInACodeEndsNoRun() {
        val erbi = CodeTable.Builder().header("键码", "abcdefghijklmnopqrstuvwxyz;").header("码长", "4")
            .rule("e2", "p11+p12+p21+p22").rule("e3", "p11+p21+p31+p32").rule("a4", "p11+p21+p31+n11")
            .entry("w;", "汪").entry("w;aa", "汪").entry("cx", "小").entry("cxaa", "小").entry("m;", "明").entry("m;aa", "明")
            .build().toByteArray().let { TableDictionary(CodeTable.load(ByteBuffer.wrap(it))) }
        val t = TableSession(erbi, TableOptions.ERBI, saved = erbi.savedIn(learner.log), language = language(), now = { clock })
        assertEquals(listOf(OfferedWord("汪小明", "wcm;"), OfferedWord("小明", "cxm;")), t.keys("w; cx m; ").wordOffer?.words)
    }

    @Test
    fun aDeletedCharacterRetypedGoesOnTheRun() {
        // 汪 小 工 ⌫ 明: the app's Backspace takes 工 off the run
        val t = session()
        t.keys("ig ih aa ")
        assertFalse(t.apply(Backspace).handled)
        assertEquals("汪小明", t.keys("je ").wordOffer?.words?.first()?.text)
    }

    // past KEPT and MAX_WHOLE the run's end is offered; deleted back past what is kept, its start is unknown and only
    // the end known is (a whole run there once threw)
    @Test
    fun aLongRunAndOneDeletedBackPastWhatIsKeptOfferTheirEnd() {
        class Row(val why: String, val keys: String, val offered: List<String>?, val deletes: Int = 0, val then: String = "")
        val nine = wangXiaoming.repeat(3)
        assertRows(
            listOf(
                Row("four: whole and its last three, two at most", "ig ih je ig ", listOf("汪小明汪", "小明汪")),
                Row("five: past MAX_WHOLE, not whole (汪小 the table's)", "ig ih je ig ih ", listOf("明汪小")),
                Row("nine: its last three and two", nine, listOf("汪小明", "小明")),
                Row("nine deleted back to two, then 明: three typed, its last two known", nine, listOf("小明"), deletes = 7, then = "je "),
            ),
            { it.why },
        ) { row ->
            val t = session()
            var s = t.keys(row.keys)
            repeat(row.deletes) { assertFalse(t.apply(Backspace).handled) }
            if (row.then.isNotEmpty()) s = t.keys(row.then)
            assertEquals(row.offered, s.wordOffer?.words?.map { it.text })
        }
    }

    // each key a while after the last, glided
    private fun TableSession.glided(keys: String): Snapshot {
        var last: Snapshot? = null
        for (c in keys) {
            clock += 1000
            last = apply(Key(c, glided = true))
            preedits[this] = last.preedit
        }
        return last!!
    }

    // a glide's commit ends the run, however the code it is in is committed; a tapped code topped by a glided key is no glide's
    @Test
    fun aGlidedCodeEndsTheRunATappedOneToppedByAGlideGoesOn() {
        class Row(val why: String, val offered: List<String>?, val typed: TableSession.() -> Snapshot)
        assertRows(
            listOf(
                Row("a tapped code topped by a glided key goes on the run", listOf("汪小明", "小明")) {
                    keys("ig ih")
                    assertEquals("小", glided("g").commit)
                    // the glided g taken back: the run goes on with 明
                    assertTrue(apply(Backspace).handled)
                    keys("je ")
                },
                Row("a glided code committed by a space ends it", listOf("小明")) { glided("ig"); keys(" ih je ") },
                Row("a code glided in part, committed by a space, ends it too", listOf("小明")) { glided("i"); keys("g ih je ") },
                Row("a glided code topped by a tapped key ends it", listOf("汪明")) { glided("ih"); keys("ig je ") },
                Row("the same tapped: 小 goes on the run", listOf("小汪明", "汪明")) { keys("ih ig je ") },
            ),
            { it.why },
        ) { row -> assertEquals(row.offered, row.typed(session()).wordOffer?.words?.map { it.text }) }
    }

    @Test
    @Uat("TBL-11")
    fun aLoneCodeTakesTheRememberedWordAndNothingElse() {
        // pinyin's 水手 coded iije too: kept out of a lone code as ever, the remembered word or not
        val pinyins = object : SharedWords by SharedWords.NONE {
            override fun words(prefix: String) = if ("iije".startsWith(prefix)) listOf("iije" to "水手") else emptyList()
        }
        val t = TableSession(wubi, TableOptions.WUBI, saved = saved, shared = pinyins, language = language(), now = { clock })
        assertEquals("水暖", t.keys("iije").commit)
        t.apply(Action.Reset)
        t.apply(Remember(t.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        t.keys(",")
        val typed = t.keys("iije")
        assertEquals("", typed.commit)
        assertEquals(listOf("水暖", "汪小明"), typed.candidates)
    }

    @Test
    fun tappedTheWordReplacesItsCharactersAndIsTypedByItsCode() {
        val t = session()
        val offer = t.keys(wangXiaoming).wordOffer!!
        val s = t.apply(Remember(offer.id, 0, "她叫汪小明"))
        assertEquals("汪小明", s.commit)
        assertEquals(3, s.deleteBefore)
        assertEquals(OfferedWord("汪小明", "iije"), s.remembered)
        assertEquals(setOf(Triple("engine-wubi", "iije", "汪小明")), learner.log.state.tableWords.keys)
        // a 重码 now: shown, not committed by itself; the table's first
        t.keys(",")
        val typed = t.keys("iije")
        assertEquals("", typed.commit)
        assertEquals(listOf("水暖", "汪小明"), typed.candidates)
        // its prefix as before
        t.apply(Action.Reset)
        assertEquals(listOf("尖"), t.keys("ihj").candidates)
    }

    @Test
    fun aTapNoLongerMatchingTheFieldDoesNothing() {
        class Row(val why: String, val act: (TableSession, Int) -> Snapshot)
        assertRows(
            listOf(
                Row("an older offer's id") { t, id -> t.apply(Remember(id + 1, 0, "汪小明")) },
                Row("the field no longer ends with the word") { t, id -> t.apply(Remember(id, 0, "汪小")) },
                Row("no such word") { t, id -> t.apply(Remember(id, 5, "汪小明")) },
            ),
            { it.why },
        ) { row ->
            learner.log.state.tableWords.keys.toList().forEach { (_, code, text) -> saved.forget(code, text) }
            val t = session()
            val id = t.keys(wangXiaoming).wordOffer!!.id
            assertEquals("", row.act(t, id).commit)
            assertTrue(learner.log.state.tableWords.isEmpty())
        }
    }

    @Test
    fun deletedWholeRightAfterItIsForgottenAndPartOfItIsKept() {
        val t = session()
        t.apply(Remember(t.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        assertFalse(t.apply(Backspace).handled)
        t.keys(",")
        assertTrue(saved.isSaved("iije", "汪小明"))
        saved.forget("iije", "汪小明")
        val u = session()
        u.apply(Remember(u.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        repeat(3) { assertFalse(u.apply(Backspace).handled) }
        u.apply(Action.Ink(NO_PIECE))
        assertFalse(saved.isSaved("iije", "汪小明"))
    }

    @Test
    fun theNoticesUndoTakesItBackWithItsPickAndTheTextStays() {
        val t = session()
        t.apply(Remember(t.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        assertTrue(learner.habits.uses(Code(kind, "iije"), Words.of("汪小明")) > 0)
        val s = t.apply(Unremember("汪小明", "iije"))
        assertEquals("", s.commit)
        assertFalse(saved.isSaved("iije", "汪小明"))
        assertEquals(0, learner.habits.uses(Code(kind, "iije"), Words.of("汪小明")))
        // unique again: commits itself
        t.keys(",")
        assertEquals("水暖", t.keys("iije").commit)
    }

    // an input method switched and back makes the session anew: the notice's 撤销 still takes back the commit's pick
    @Test
    fun theNoticesUndoReachesASessionMadeAnew() {
        val t = session()
        t.apply(Remember(t.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        session().apply(Unremember("汪小明", "iije"))
        assertFalse(saved.isSaved("iije", "汪小明"))
        assertEquals(0, learner.habits.uses(Code(kind, "iije"), Words.of("汪小明")))
    }

    // the space after a tapped prediction's next round is a space, as after any round just come
    @Test
    @Uat("PY-160")
    fun aSpaceJustAfterATappedPredictionsNextRoundIsASpace() {
        // 高 山 水: 山 tapped brings 水
        val chain = PinyinDataBuilder().unigram("<unk>", -7f, 0f).unigram("高", -3f, -1f).unigram("山", -3f, -1f).unigram("水", -3f, 0f)
            .bigram("高", "山", -0.2f, 0f).bigram("山", "水", -0.2f, 0f)
            .entry("高", intArrayOf(Syllables.id("gao"))).entry("山", intArrayOf(Syllables.id("shan"))).entry("水", intArrayOf(Syllables.id("shui")))
            .build().toByteArray().let { PinyinData.load(ByteBuffer.wrap(it)) }
        val t = TableSession(
            wubi, TableOptions.WUBI.copy(spacePicksPrediction = true, orderByUse = false), saved = saved,
            language = language(chain, Learner(chain)), now = { clock },
        )
        val first = t.keys("g ").candidates
        assertEquals("山", first.first())
        clock += 1000
        val next = t.apply(Select(0))
        assertEquals("山", next.commit)
        assertTrue(next.toString(), next.predicting && next.candidates != first)
        clock += 100
        assertFalse(t.apply(Key(' ')).handled)
    }

    // the tap and its 撤销 leave the bar marking what a space takes, as any act does
    @Test
    fun theTapAndItsUndoKeepTheSpaceMarks() {
        // 明 brings 山
        val chain = PinyinDataBuilder().unigram("<unk>", -7f, 0f).unigram("明", -3f, -1f).unigram("山", -3f, 0f)
            .bigram("明", "山", -0.2f, 0f)
            .entry("明", intArrayOf(Syllables.id("ming"))).entry("山", intArrayOf(Syllables.id("shan")))
            .build().toByteArray().let { PinyinData.load(ByteBuffer.wrap(it)) }
        val t = TableSession(
            wubi, TableOptions.WUBI.copy(spacePicksPrediction = true, orderByUse = false), saved = saved,
            language = language(chain, Learner(chain)), now = { clock },
        )
        val offer = t.keys(wangXiaoming).wordOffer!!
        clock += 1000
        val tapped = t.apply(Remember(offer.id, 0, "汪小明"))
        assertEquals("汪小明", tapped.commit)
        assertTrue(tapped.toString(), tapped.predicting)
        assertEquals(0 to true, tapped.spacePicks to tapped.spaceMarks)
        clock += 1000
        assertEquals(0 to true, t.apply(Unremember("汪小明", "iije")).let { it.spacePicks to it.spaceMarks })
    }

    // the run's last character committed itself (je): the tap that wrote the word comes after it, so a space takes again
    @Test
    fun aTapAfterASelfCommitLeavesTheSpaceToTakeThePrediction() {
        val chain = PinyinDataBuilder().unigram("<unk>", -7f, 0f).unigram("明", -3f, -1f).unigram("山", -3f, 0f)
            .bigram("明", "山", -0.2f, 0f)
            .entry("明", intArrayOf(Syllables.id("ming"))).entry("山", intArrayOf(Syllables.id("shan")))
            .build().toByteArray().let { PinyinData.load(ByteBuffer.wrap(it)) }
        val t = TableSession(
            wubi, TableOptions.WUBI.copy(spacePicksPrediction = true, orderByUse = false), saved = saved,
            language = language(chain, Learner(chain)), now = { clock },
        )
        val offer = t.keys("ig ih je").wordOffer!!
        clock += 1000
        assertEquals(0 to true, t.apply(Remember(offer.id, 0, "汪小明")).let { it.spacePicks to it.spaceMarks })
        clock += 1000
        assertEquals(0 to true, t.apply(Unremember("汪小明", "iije")).let { it.spacePicks to it.spaceMarks })
        clock += 1000
        assertEquals("山", t.apply(Key(' ')).commit)
    }

    // a tap that writes nothing (its offer gone) is no act after the space that took a prediction: the next is a space
    @Test
    fun aStaleTapLeavesTheSpaceAfterATakenPredictionASpace() {
        // 明 brings 山, 山 水
        val chain = PinyinDataBuilder().unigram("<unk>", -7f, 0f).unigram("明", -3f, -1f).unigram("山", -3f, -1f).unigram("水", -3f, 0f)
            .bigram("明", "山", -0.2f, 0f).bigram("山", "水", -0.2f, 0f)
            .entry("明", intArrayOf(Syllables.id("ming"))).entry("山", intArrayOf(Syllables.id("shan"))).entry("水", intArrayOf(Syllables.id("shui")))
            .build().toByteArray().let { PinyinData.load(ByteBuffer.wrap(it)) }
        val t = TableSession(
            wubi, TableOptions.WUBI.copy(spacePicksPrediction = true, orderByUse = false), saved = saved,
            language = language(chain, Learner(chain)), now = { clock },
        )
        val offer = t.keys(wangXiaoming).wordOffer!!
        clock += 1000
        val space = t.apply(Key(' '))
        assertEquals("山", space.commit)
        assertTrue(space.toString(), space.predicting)
        clock += 1000
        val tap = t.apply(Remember(offer.id, 0, "汪小明山"))
        assertEquals("", tap.commit)
        assertEquals("nothing a space takes", -1, tap.spacePicks)
        clock += 1000
        assertFalse(t.apply(Key(' ')).handled)
    }

    @Test
    fun remembered2ndUnderItsCodeAndFirstOncePickedThereWithOrderByUse() {
        val t = session()
        t.apply(Remember(t.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        t.keys(",")
        assertEquals(listOf("水暖", "汪小明"), t.keys("iije").candidates)
        assertEquals("汪小明", t.apply(Select(1)).commit)
        assertEquals(listOf("汪小明", "水暖"), t.keys("iije").candidates)
    }

    @Test
    fun withOrderByUseOffTheTablesOwnStaysFirst() {
        val t = session(TableOptions.WUBI.copy(orderByUse = false))
        t.apply(Remember(t.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        t.keys(",")
        assertEquals(listOf("水暖", "汪小明"), t.keys("iije").candidates)
        t.apply(Select(1))
        assertEquals(listOf("水暖", "汪小明"), t.keys("iije").candidates)
        // 为什么排在这 names it remembered, with its uses there (the tap that remembered it one); the table's own word is not
        assertRows(
            listOf(Triple(1, true, 2), Triple(0, false, 0)),
            { (at, remembered) -> "${t.candidates(at, 1).single().text}: remembered=$remembered" },
        ) { (at, remembered, uses) -> assertEquals(remembered to uses, t.why(at)!!.let { it.remembered to it.uses }) }
    }

    @Test
    fun deletedByALongPressItGoesFromItsCodeAlone() {
        val t = session()
        t.apply(Remember(t.keys(wangXiaoming).wordOffer!!.id, 0, "汪小明"))
        t.keys(",")
        t.keys("iije")
        assertEquals(setOf(Offer.FORGET, Offer.PIN, Offer.DEMOTE, Offer.BLOCK), t.offers(1))
        assertEquals(listOf("水暖"), t.apply(Action.Forget(1)).candidates)
        assertTrue(learner.log.state.tableWords.isEmpty())
    }

    @Test
    @Uat("PY-160", "KB-128")
    fun aSpaceTakesThePredictionShownOnlyWithTheSwitchOn() {
        class Row(val why: String, val on: Boolean, val wait: Long, val commit: String)
        assertRows(
            listOf(
                Row("off: a space as ever", on = false, wait = 1000, commit = " "),
                Row("on: the first prediction", on = true, wait = 1000, commit = "PREDICTION"),
                Row("on, but the predictions came just now: a space", on = true, wait = 100, commit = " "),
            ),
            { it.why },
        ) { row ->
            val t = session(TableOptions.WUBI.copy(spacePicksPrediction = row.on, orderByUse = false))
            // 高 picked by a space (no self-commit, whose next space is swallowed): the model's 山 may follow
            val shown = t.keys("g ")
            assertEquals("高", shown.commit)
            assertTrue(shown.predicting)
            val first = shown.candidates.first()
            assertEquals("山", first)
            assertEquals(if (row.on) 0 else -1, shown.spacePicks)
            assertEquals(row.on, shown.spaceMarks)
            // a space is a space for the first 0.3 s: the bar marks it after
            assertEquals(if (row.on) 300L else 0L, shown.spacePicksIn)
            clock += row.wait
            val s = t.apply(Key(' '))
            if (row.commit == " ") {
                assertFalse(s.handled)
            } else {
                assertEquals(first, s.commit)
                // a space after the one that took it is a space
                clock += 1000
                assertFalse(t.apply(Key(' ')).handled)
            }
        }
    }

    @Test
    @Uat("PY-160")
    fun noSpaceAfterASelfCommitTakesAPrediction() {
        // 水暖 alone at iije commits itself: the space next is swallowed within the second, a space after it
        val t = session(TableOptions.WUBI.copy(spacePicksPrediction = true))
        val committed = t.keys("iije")
        assertEquals("水暖", committed.commit)
        // no prediction marked: the bar shows this space is no pick
        if (committed.predicting) assertEquals(-1 to true, committed.spacePicks to committed.spaceMarks)
        clock += 100
        assertTrue(t.apply(Key(' ')).let { it.handled && it.commit.isEmpty() })
        clock += 2000
        assertFalse(t.apply(Key(' ')).handled)
    }

    @Test
    @Uat("TBL-47a")
    fun aCapitalLetterGoesInAsItIsAndEndsTheRun() {
        // ⇧ on a table's letters: typing a code, its first candidate goes in before the letter
        class Row(val why: String, val keys: String, val commit: String)
        assertRows(
            listOf(
                Row("nothing typed: the app's letter", "A", ""),
                Row("typing ih: 小 first, then the letter", "ihA", "小"),
            ),
            { it.why },
        ) { row ->
            val s = session().keys(row.keys)
            assertEquals(row.commit, s.commit)
            assertFalse(s.handled)
        }
        assertNull(session().keys("ig ih A je ").wordOffer?.words?.firstOrNull { it.text == "汪小明" })
    }
}
