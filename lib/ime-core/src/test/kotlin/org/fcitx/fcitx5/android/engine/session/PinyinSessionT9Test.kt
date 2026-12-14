/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import java.nio.ByteBuffer
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnTo
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.RecordingHabits
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.T9Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.g14
import org.fcitx.fcitx5.android.engine.pinyin.g14Code
import org.fcitx.fcitx5.android.engine.session.Action.Backspace
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PinyinSessionT9Test {

    private val data = pinyinDataOf(
        Triple("你", "ni", -2f),
        Triple("米", "mi", -3f),
        Triple("哦", "o", -4f),
        Triple("好", "hao", -2.5f),
        Triple("高", "gao", -3f),
        Triple("你好", "ni hao", -2.5f),
        Triple("米糕", "mi gao", -5f),
        Triple("爸爸", "ba ba", -4f),
    )

    private fun session(user: UserModel? = null, learner: Learner? = null) = PinyinSession(
        data, T9Segmenter(abbreviations = false), spell = true, user = learner?.model ?: user, prediction = false,
        learnTo = learner?.learnTo() ?: LearnTo(),
    )

    // a dictionary of [words], each with its score and its syllables apart by spaces
    private fun dataOf(vararg words: Triple<String, Float, String>) = PinyinData.load(
        ByteBuffer.wrap(
            PinyinDataBuilder().unigram("<unk>", -7f, 0f)
                .apply { words.forEach { (w, score, reading) -> unigram(w, score, 0f).entry(w, syl(*reading.split(' ').toTypedArray())) } }
                .build().toByteArray(),
        ),
    )

    private fun sessionOf(data: PinyinData) = PinyinSession(data, T9Segmenter(abbreviations = false), spell = true, prediction = false)

    private fun Session.type(keys: String): Snapshot = keys.map { apply(Key(it)) }.last()

    // [digit] pressed [times] fast (连按 on), as the keyboard sends it: the key, then each press again its next letter
    private fun Session.press(digit: Char, times: Int, keys: NineKeyLetters = NineKeyLetters.STANDARD): Snapshot {
        var s = apply(Key(digit))
        for (n in 1 until times) s = apply(Action.Letter(keys.letters(digit)[n % keys.letters(digit).length], again = true))
        return s
    }

    @Test
    fun digitsShowAsThePinyinOfTheBestReading() {
        val s = session().type("64426")
        assertEquals("你好", s.candidates[0])
        assertEquals("ni hao", s.preedit)
        // the first digits' syllables, the best reading's first, the initials of 6, then its letters
        assertEquals(listOf("ni", "mi", "o", "m", "n", "M", "N", "O"), s.syllables)
    }

    @Test
    fun theLettersAndTheBarFollowTheRankedFirst() {
        val learner = Learner(data)
        val s = session(learner = learner)
        val fresh = s.type("64426")
        assertEquals("你好", fresh.candidates.first())
        s.apply(Action.Reset)
        repeat(2) {
            s.apply(Action.Select(s.type("64426").candidates.indexOf("米糕")))
            s.apply(Action.Reset)
        }
        val ranked = s.type("64426")
        assertEquals("米糕", ranked.candidates.first())
        assertEquals("mi gao", ranked.preedit)
        assertEquals("mi", ranked.syllables.first())
        assertEquals(fresh.candidates.toSet(), ranked.candidates.toSet())
    }

    /** A syllable taken is counted as before; the code line's reading heads the bar (西安 learned: xi), then the longer xian. */
    @Test
    fun aSyllableTakenIsCountedAndTheCodeLinesReadingHeadsTheBar() {
        val data = dataOf(Triple("先", -2f, "xian"), Triple("一", -1f, "yi"), Triple("西", -3f, "xi"), Triple("安", -3f, "an"), Triple("西安", -4f, "xi an"))
        val learner = Learner(data)
        val s = PinyinSession(data, T9Segmenter(abbreviations = false), spell = true, user = learner.model, prediction = false, learnTo = learner.learnTo())
        val fresh = s.type("9426").syllables
        assertEquals("xian", fresh.first())
        assertTrue(fresh.toString(), fresh.indexOf("yi") < fresh.indexOf("xi"))
        s.apply(Action.Reset)
        repeat(2) {
            val typed = s.type("9426")
            val xi = s.apply(Action.Syllable(typed.syllables.indexOf("xi")))
            s.apply(Action.Select(xi.candidates.indexOf("西安")))
            s.apply(Action.Reset)
        }
        assertEquals(listOf(2), learner.log.state.bars.filterKeys { it.digits == "94" && it.syllable == "xi" }.values.map { it.count })
        val typed = s.type("9426")
        assertEquals("xi an", typed.preedit)
        val learned = typed.syllables
        assertEquals(listOf("xi", "xian"), learned.take(2))
        assertTrue(learned.toString(), learned.indexOf("xian") < learned.indexOf("yi"))
    }

    @Test
    fun keysHandedOverTogetherReadAsTypedOneByOne() {
        // the syllables offered with their id: a pick from the list shown names it
        assertEquals(session().type("64426"), session().typeAll("64426"))
    }

    @Test
    fun aSyllableTakenNarrowsTheReadingsAndBackspaceGivesItBack() {
        val session = session()
        session.type("64426")
        val taken = session.apply(Action.Syllable(1))
        assertEquals("米糕", taken.candidates[0])
        assertEquals("mi'gao", taken.preedit)
        assertTrue("gao" in taken.syllables && "hao" in taken.syllables)
        val back = session.apply(Backspace)
        assertEquals("你好", back.candidates[0])
        assertEquals(listOf("ni", "mi", "o", "m", "n", "M", "N", "O"), back.syllables)
        assertEquals("ni ha", session.apply(Backspace).preedit)
    }

    @Test
    fun aPinIsKeptAfterASyllableTakenOffTheBar() {
        val session = session(learner = Learner(data))
        val shown = session.type("64426").candidates
        session.apply(Action.Pin(shown.indexOf("米糕")))
        session.apply(Action.Reset)
        val typed = session.type("6464426")
        val ni = session.apply(Action.Syllable(typed.syllables.indexOf("ni")))
        assertTrue(ni.preedit, ni.preedit.startsWith("ni'"))
        assertEquals("你米糕", ni.candidates.first())
    }

    @Test
    fun aGlidedLetterAfterTheCursorMovedIsGlided() {
        val habits = RecordingHabits()
        val session = PinyinSession(data, T9Segmenter(abbreviations = false), spell = true, prediction = false, learnTo = LearnTo(habits))
        session.apply(Action.Cursor(0))
        val m = session.apply(Action.Letter('m', glided = true))
        assertTrue(m.candidates.toString(), m.candidates.isNotEmpty())
        session.apply(Action.Pin(0))
        assertTrue(habits.pins.toString(), habits.pins.single().startsWith("${Kinds.FULL}:"))
    }

    @Test
    fun twoTakenThenBackspaceGivesBackTheLast() {
        val session = session()
        session.type("64426")
        val first = session.apply(Action.Syllable(0))
        val both = session.apply(Action.Syllable(first.syllables.indexOf("hao")))
        assertEquals("你好", both.candidates[0])
        assertEquals(emptyList<String>(), both.syllables)
        val back = session.apply(Backspace)
        assertEquals("ni'hao", back.preedit)
        assertTrue("hao" in back.syllables)
    }

    @Test
    fun aKeyPressedAgainIsTheLetterItCameToAndNothingElse() {
        val session = session()
        val m = session.press('6', 4)
        assertEquals("m", m.preedit)
        assertTrue("m" in m.syllables)
        val s = session.type("4426")
        assertEquals("米糕", s.candidates[0])
        assertEquals("mi gao", s.preedit)
        // 2 four times fast is a, as the key's preview showed: not baba
        val a = session().press('2', 4)
        assertEquals("a", a.preedit)
        assertTrue("爸爸" !in a.candidates)
    }

    /** Read as keys too, a learned 广告 once overrode the h the key's preview showed. */
    @Test
    fun fourFourFastIsHEvenWithGuangGaoLearned() {
        val data = dataOf(Triple("广告", -2f, "guang gao"), Triple("哈哈", -2f, "ha ha"), Triple("和", -3f, "he"), Triple("会", -3f, "hui"))
        val user = UserModel(data.dictionary, data.vocabulary)
        fun session() = PinyinSession(data, T9Segmenter(abbreviations = false), spell = true, user = user, prediction = false)
        val slow = session()
        val keys = slow.type("44")
        assertTrue("广告" in keys.candidates)
        slow.apply(Action.Pick(keys.candidates.indexOf("广告")))
        val h = session().press('4', 2)
        assertEquals("h", h.preedit)
        assertTrue(h.candidates.containsAll(listOf("和", "会")))
        assertTrue("广告" !in h.candidates && "哈哈" !in h.candidates)
    }

    @Test
    fun sevenThenFourFourFastIsSAndH() {
        val data = dataOf(Triple("是", -2f, "shi"), Triple("啥", -3f, "sha"), Triple("撕", -1f, "si"), Triple("皮", -1f, "pi"))
        val session = sessionOf(data)
        session.type("7")
        val sh = session.press('4', 2)
        assertEquals("是", sh.candidates[0])
        assertTrue("啥" in sh.candidates)
        // not 744 as keys, which is shi typed whole: two letters on the way to shi, sha
        assertEquals("sh", sh.preedit)
        assertEquals("shi", sessionOf(data).type("744").preedit)
        assertEquals(sessionOf(data).type("7").preedit, session.apply(Backspace).preedit)
    }

    @Test
    fun aLetterChosenGoesAfterTheLastAndAgainAfterAnotherKeyIsTheKey() {
        val session = session()
        session.type("6")
        // 4 pressed again after 6, which the keyboard does not send: the key 4, any of g h i
        val again = session.apply(Action.Letter('h', again = true))
        assertEquals(session().type("64").preedit, again.preedit)
        session.apply(Backspace)
        // a letter chosen from the long press, after the last key though of the same
        val h = session.apply(Action.Letter('h'))
        assertTrue(h.preedit.endsWith("h"))
        assertEquals(h.preedit.lowercase(), h.preedit)
        session.apply(Action.Letter('i'))
        assertEquals(h.preedit, session.apply(Backspace).preedit)
    }

    @Test
    fun aKeyPressedAgainWithNoKeyBeforeItIsTheKeyAnyOfItsLetters() {
        // a candidate picked between the presses, on the bar: nothing typed is left
        val again = session().apply(Action.Letter('h', again = true))
        val four = session().type("4")
        assertEquals(four.preedit, again.preedit)
        assertEquals(four.syllables, again.syllables)
    }

    @Test
    fun aLetterTypedAsItselfShowsAsTheLetterInTheCandidatesToo() {
        val session = session()
        session.type("8")
        val u = session.apply(Action.Letter('u', again = true))
        assertTrue(u.candidates.none { it.any(Char::isUpperCase) })
        assertTrue(u.preedit.none(Char::isUpperCase))
    }

    @Test
    fun aWordIsPinnedUnderTheNineKeysOwnCodeALetterTypedAsItselfToo() {
        // m i, each typed as itself: pinned under the keys as pressed, no phrase key
        val habits = RecordingHabits()
        val session = PinyinSession(data, T9Segmenter(abbreviations = false), spell = true, prediction = false, learnTo = LearnTo(habits))
        session.apply(Action.Letter('m'))
        val mi = session.apply(Action.Letter('i'))
        assertEquals("米", mi.candidates[0])
        assertTrue(Offer.PIN in session.offers(0))
        session.apply(Action.Pin(0))
        assertEquals(1, habits.pins.size)
        assertTrue(habits.pins.single(), habits.pins.single().startsWith("${Kinds.nineKeys(NineKeyLetters.STANDARD.tag())}:"))
    }

    @Test
    fun aSyllableTakenOverALetterTypedAsItselfGivesItBack() {
        val session = session()
        session.press('6', 4)
        session.type("4")
        val taken = session.apply(Action.Syllable(0))
        assertEquals("mi", taken.preedit)
        assertTrue(taken.syllables.isEmpty())
        val back = session.apply(Backspace)
        assertEquals("mi", back.syllables.first())
        assertTrue("ni" !in back.syllables)
    }

    @Test
    fun theKeyboardSendsALetterTypedAsItselfPastThePlane() {
        val keyboard = Keyboard(session(), nineKeys = true)
        keyboard.onEvent(EngineEvent.CHAR, '6'.code)
        val n = keyboard.onEvent(EngineEvent.CHAR, Keyboard.letterKey('n', again = true))
        assertTrue(n.handled)
        assertTrue("n" in n.syllables)
        assertTrue(Keyboard.letterKey('z', again = true) in Keyboard.LETTERS && Keyboard.letterKey('a', again = false) == Keyboard.LETTERS.first)
        val letters = Keyboard(session(), nineKeys = false)
        assertFalse(letters.onEvent(EngineEvent.CHAR, Keyboard.letterKey('m', again = false)).handled)
    }

    @Test
    fun theKeyboardSendsASyllableAsACharacterOfThePrivateUseArea() {
        val keyboard = Keyboard(session(), nineKeys = true)
        val typed = "64426".map { keyboard.onEvent(EngineEvent.CHAR, it.code) }.last()
        val s = keyboard.onEvent(EngineEvent.CHAR, Keyboard.syllableKey(1, typed.syllablesId).code)
        assertEquals("米糕", s.candidates[0])
        val zero = keyboard.onEvent(EngineEvent.CHAR, '0'.code)
        assertEquals("米糕", zero.commit)
    }

    @Test
    fun aLetterTakenIsAnInitial() {
        val session = session()
        val s = session.type("64426")
        // m for the 6 alone: 米 its likeliest character, the rest read on
        val m = session.apply(Action.Syllable(s.syllables.indexOf("m")))
        assertTrue(m.preedit.startsWith("m'"))
        assertTrue(m.candidates[0].startsWith("米"))
    }

    @Test
    fun oneSeparatesWhileTypingAndIsTheAppsOtherwise() {
        val keyboard = Keyboard(session(), nineKeys = true)
        assertEquals(false, keyboard.onEvent(EngineEvent.CHAR, '1'.code).handled)
        "64".forEach { keyboard.onEvent(EngineEvent.CHAR, it.code) }
        val separated = keyboard.onEvent(EngineEvent.CHAR, '1'.code)
        assertEquals(true, separated.handled)
        "42".forEach { keyboard.onEvent(EngineEvent.CHAR, it.code) }
        assertEquals("ni'hao", keyboard.onEvent(EngineEvent.CHAR, '6'.code).preedit)
    }

    @Test
    fun enterCommitsThePinyinShownNotTheDigits() {
        val session = session()
        session.type("64426")
        assertEquals("nihao", session.apply(Action.CommitRaw).commit)
        session.type("64426")
        session.apply(Action.Syllable(1))
        assertEquals("migao", session.apply(Action.CommitRaw).commit)
        session.type("64")
        session.apply(Action.Syllable(0))
        val shown = session.type("9999").preedit
        val commit = session.apply(Action.CommitRaw).commit
        assertEquals(shown.filter { it != ' ' && it != '\'' }, commit)
        assertEquals("ni9999", commit)
    }

    @Test
    fun aFuzzyReadingShowsAndCommitsItsWholeSyllable() {
        val zhong = pinyinDataOf(
            Triple("中", "zhong", -3.5f),
        )
        val session = PinyinSession(zhong, T9Segmenter(setOf(Fuzzy.Z_ZH), abbreviations = false), spell = true, prediction = false)
        // 9664 types zong, and z stands for zh: zhong, not its first four letters
        val s = session.type("9664")
        assertEquals("中", s.candidates[0])
        assertEquals("zhong", s.preedit)
        assertEquals("zhong", session.apply(Action.CommitRaw).commit)
    }

    @Test
    fun startingOverWithNothingTypedIsNotTheApps() {
        val keyboard = Keyboard(session(), nineKeys = true)
        assertEquals(true, keyboard.onEvent(EngineEvent.ESCAPE, 0).handled)
        val full = Keyboard(PinyinSession(data, PinyinSegmenter(), prediction = false), nineKeys = false)
        assertEquals(false, full.onEvent(EngineEvent.CHAR, Keyboard.syllableKey(0, 0).code).handled)
        assertEquals(false, full.onEvent(EngineEvent.ESCAPE, 0).handled)
    }

    @Test
    fun aSyllableTakenAfterASeparatorTypedKeepsItAndDigitsTypedAfterAreDeletedFirst() {
        val session = session()
        session.type("641")
        session.apply(Action.Syllable(0))
        session.type("426")
        repeat(2) { session.apply(Backspace) }
        assertEquals("ni'", session.apply(Backspace).preedit)
        // all typed after it gone: backspace gives the syllable back, the separator typed stays
        val back = session.apply(Backspace)
        assertEquals(listOf("ni", "mi", "o", "m", "n", "M", "N", "O"), back.syllables)
        assertEquals("ni'", back.preedit)
    }

    @Test
    fun oneTypedLastShowsItsSeparatorAtOnceAndOnlyOnce() {
        val session = session()
        val read = session.type("64").preedit
        assertEquals("$read'", session.type("1").preedit)
        assertEquals("$read'", session.type("1").preedit)
        assertEquals(read, session.apply(Backspace).preedit)
    }

    @Test
    fun oneAfterASyllableTakenShowsTheSeparatorThatWasUnseenAndKeepsIt() {
        val session = session()
        session.type("64")
        assertEquals("ni", session.apply(Action.Syllable(0)).preedit)
        assertEquals("ni'", session.type("1").preedit)
        assertEquals("ni'", session.type("1").preedit)
        // the syllable given back, the separator pressed for stays as a typed one does
        val back = session.apply(Backspace)
        assertEquals(listOf("ni", "mi", "o", "m", "n", "M", "N", "O"), back.syllables)
        assertEquals("ni'", back.preedit)
    }

    @Test
    fun aPickFromAListAKeyReplacedIsDropped() {
        val session = session()
        val shown = session.type("6")
        assertEquals("o", shown.syllables[0])
        // 4 typed before the pick reached the engine: its list is another
        val typed = session.type("4")
        assertTrue(typed.syllablesId != shown.syllablesId)
        val stale = session.apply(Action.Syllable(0, shown.syllablesId))
        assertEquals("ni", stale.preedit)
        assertEquals(typed.syllables, stale.syllables)
        assertEquals("ni", session.apply(Action.Syllable(0, typed.syllablesId)).preedit)
        assertEquals(emptyList<String>(), session.apply(Action.Syllable(0, typed.syllablesId)).syllables)
        // the same list keeps its id: a forget re-reads the input and stales no pick
        val again = session(learner = Learner(data))
        again.type("64")
        again.apply(Action.Select(0))
        val first = again.type("64")
        val forgotten = again.apply(Action.Forget(0))
        assertEquals(first.syllables, forgotten.syllables)
        assertEquals(first.syllablesId, forgotten.syllablesId)
    }

    @Test
    fun theKeysTypeTheLettersTheUserPutOnThem() {
        val keys = NineKeyLetters.of(listOf("abc", "def", "gi", "jkli", "mnoh", "pqrs", "tuv", "wxyz"))
        fun session() = PinyinSession(data, T9Segmenter(abbreviations = false, letters = keys), spell = true, prediction = false)
        val s = session().type("65626")
        assertEquals("你好", s.candidates[0])
        assertTrue(s.syllables.containsAll(listOf("m", "n", "h")))
        // pressed again soon, a letter of the same key goes in place of the last: round to h
        val h = session().press('6', 4, keys)
        assertEquals("h", h.preedit)
    }

    @Test
    fun aLetterOnTwoKeysPressedAgainWithNoKeyBeforeGoesInAsItself() {
        // a on 2 and on 5: which was pressed is not told, so not 2's letters for it
        val keys = NineKeyLetters.of(listOf("abc", "def", "ghi", "jkla"))
        val session = PinyinSession(data, T9Segmenter(abbreviations = false, letters = keys), spell = true, prediction = false)
        assertEquals("a", session.apply(Action.Letter('a', again = true)).preedit)
        val one = PinyinSession(data, T9Segmenter(abbreviations = false, letters = keys), spell = true, prediction = false)
        one.apply(Action.Letter('h', again = true))
        assertTrue(one.apply(Key('4')).candidates.isNotEmpty())
    }

    @Test
    fun aKeyPressedAgainKeptAsTypedIsItsLetter() {
        val session = session()
        val s = session.press('9', 2)
        assertEquals("x", s.candidates[0])
        assertEquals("x", session.apply(Action.CommitRaw).commit)
    }

    @Test
    fun theFirstReadingShownNotACoarseOneHeldPastThePageIsWhatThePreeditShows() {
        val session = sessionOf(dataOf(Triple("屄", -1f, "bi"), Triple("爱", -6f, "ai")))
        val s = session.type("24")
        assertEquals("爱", s.candidates[0])
        assertEquals("ai", s.preedit)
        assertEquals("ai", s.syllables[0])
        assertEquals("ai", session.apply(Action.CommitRaw).commit)
    }

    @Test
    fun everyReadingHeldThePreeditGoesByTheCandidateShownFirst() {
        // five of the list, read bi here, each likelier than 啊 then 4 as typed: no reading of all of it is left
        val held = listOf("屄", "骚屄", "嫩屄", "肉棒", "鸡巴").mapIndexed { i, w -> Triple(w, -0.1f * (i + 1), "bi") }
        val session = sessionOf(dataOf(*held.toTypedArray(), Triple("啊", -2f, "a")))
        val s = session.type("24")
        assertEquals("啊", s.candidates[0])
        assertEquals("a 4", s.preedit)
        assertEquals("a", s.syllables[0])
        assertEquals("a4", session.apply(Action.CommitRaw).commit)
    }

    /** 3 3 fast is E, one char of the input: taking e takes it alone, not the 4 after it. */
    @Test
    fun aLetterOfAKeyPressedAgainTakenStandsForItsOneChar() {
        val session = sessionOf(dataOf(Triple("鹅", -2f, "e"), Triple("点", -2f, "dian"), Triple("的", -5f, "de"), Triple("好", -5f, "hao")))
        session.press('3', 2)
        val s = session.type("426")
        assertEquals("鹅好", s.candidates[0])
        assertEquals("e", s.syllables[0])
        val taken = session.apply(Action.Syllable(0))
        assertEquals("e'hao", taken.preedit)
        assertEquals("e", session.apply(Backspace).syllables[0])
    }

    /** What the preview showed wins: the 2 typed after the pick, then C. */
    @Test
    fun aPressAgainAfterAPickTheKeyboardDidNotSeeIsTheLetterItShowed() {
        val data = dataOf(Triple("不", -2f, "bu"), Triple("啊", -4f, "a"), Triple("出", -3f, "chu"))
        val session = sessionOf(data)
        session.apply(Action.Letter('b', again = true))
        session.apply(Action.Letter('c', again = true))
        val s = session.type("8")
        val c = sessionOf(data)
        c.apply(Action.Letter('c'))
        val shown = c.type("8")
        assertEquals(shown.candidates, s.candidates)
        assertEquals(shown.preedit, s.preedit)
        assertTrue("不" !in s.candidates)
    }

    // third under a part, by digits (33644) or 连按 (fengh); 连按 is the nine keys' too
    @Test
    fun aWordUsedTwiceInFullGoesThirdUnderAPartOfTheDigitsOrOf连按() {
        val data = dataOf(
            Triple("风格", -1.5f, "feng ge"), Triple("风光", -1.6f, "feng guang"), Triple("丰厚", -1.7f, "feng hou"),
            Triple("凤凰", -1.8f, "feng huang"), Triple("风化", -1.9f, "feng hua"), Triple("奉化", -6f, "feng hua"), Triple("风", -2f, "feng"),
        )
        val fengh: Session.() -> Snapshot = { press('3', 3); press('3', 2); press('6', 2); press('4', 1); press('4', 2) }
        val fenghua: Session.() -> Snapshot = { fengh(); press('8', 2); press('2', 1) }
        val digits: Session.() -> Snapshot = { type("33644") }
        class Case(val why: String, val learn: Session.() -> Snapshot, val ask: Session.() -> Snapshot)
        val rows = listOf(
            Case("learnt by digits, asked by digits", { type("3364482") }, digits),
            Case("learnt by digits, asked by 连按", { type("3364482") }, fengh),
            Case("learnt by 连按, asked by digits", fenghua, digits),
            Case("learnt by 连按, asked by 连按", fenghua, fengh),
        )
        assertRows(rows, { it.why }) { row ->
            val learner = Learner(data)
            val s = PinyinSession(data, T9Segmenter(abbreviations = false), spell = true, pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo())
            fun at() = row.ask(s).candidates.indexOf("奉化").also { s.apply(Action.Reset) }
            val fresh = at()
            assertTrue("${row.why}: fresh $fresh", fresh < 0 || fresh > 2)
            repeat(2) {
                val shown = row.learn(s).candidates
                assertTrue("${row.why}: $shown", "奉化" in shown)
                s.apply(Action.Select(shown.indexOf("奉化")))
                s.apply(Action.Reset)
            }
            assertEquals(row.why, 2, at())
        }
    }

    // the lift walks 奉化 in; the last assertion fails without the walk-in
    @Test
    fun aWordTheDecoderLeavesOffAPartIsWalkedIn() {
        val others = listOf("feng hou", "feng huang", "feng hui", "feng huo", "feng hong", "feng hun").flatMapIndexed { r, reading ->
            (0 until 14).map { i -> Triple(String(Character.toChars(0x4E00 + r * 20 + i)) + "风", -1f - i * 0.01f, reading) }
        }
        val data = dataOf(*(others + Triple("奉化", -6f, "feng hua") + Triple("风", -2f, "feng")).toTypedArray())
        val learner = Learner(data)
        val s = PinyinSession(data, T9Segmenter(abbreviations = false), spell = true, pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo())
        val fresh = s.type("33644").candidates
        assertTrue(fresh.toString(), "奉化" !in fresh)
        s.apply(Action.Reset)
        repeat(2) {
            val shown = s.type("3364482").candidates
            s.apply(Action.Select(shown.indexOf("奉化")))
            s.apply(Action.Reset)
        }
        assertEquals(2, s.type("33644").candidates.indexOf("奉化"))
    }

    // the 14 keys: ni hao is BN UI GH AS OP's codes (g14)
    private fun session14(habits: RecordingHabits? = null) = PinyinSession(
        data, T9Segmenter(abbreviations = false, letters = NineKeyLetters.G14), spell = true, prediction = false,
        learnTo = habits?.let { LearnTo(it) } ?: LearnTo(),
    )

    private val nihao14 = NineKeyLetters.G14.typings("nihao").single()

    @Test
    fun onTheFourteenKeysASentenceReadsAndTwoSyllablesTakenGoBackLastFirst() {
        val session = session14()
        val s = session.type(nihao14)
        assertEquals("你好", s.candidates[0])
        assertEquals("ni hao", s.preedit)
        assertEquals("ni", s.syllables.first())
        assertTrue(s.syllables.toString(), "bu" in s.syllables)
        val ni = session.apply(Action.Syllable(0))
        assertEquals("ni'hao", ni.preedit)
        assertTrue(ni.syllables.toString(), "hao" in ni.syllables && "gao" in ni.syllables)
        val both = session.apply(Action.Syllable(ni.syllables.indexOf("hao")))
        assertEquals("你好", both.candidates[0])
        assertTrue(both.syllables.isEmpty())
        val back = session.apply(Backspace)
        assertTrue(back.syllables.toString(), "hao" in back.syllables && "ni" !in back.syllables)
        assertEquals(s.syllables, session.apply(Backspace).syllables)
    }

    @Test
    fun onTheFourteenKeysTheApostropheSeparatesAndOneIsNoKey() {
        val session = session14()
        val separated = session.type(nihao14.substring(0, 2) + "'" + nihao14.substring(2))
        assertEquals("ni'hao", separated.preedit)
        // a 1 swiped off a key comes as the keypad's: typed it is no separator, nor read
        assertFalse(session.reads('1'))
        assertEquals("nihao", session.apply(Action.CommitRaw).commit)
    }

    @Test
    fun aKeyThatReadsNothingShowsAndCommitsAsItsFirstLetter() {
        val session = session14()
        val ui = session.type(g14("ui"))
        assertEquals("u", ui.preedit)
        assertTrue(ui.candidates.toString(), ui.candidates.none { c -> c.any { it.code in NineKeyLetters.CODES } })
        val commit = session.apply(Action.CommitRaw).commit
        assertEquals("u", commit)
        assertTrue(commit.none { it.code in NineKeyLetters.CODES })
        val keyboard = Keyboard(session14(), nineKeys = true)
        keyboard.onEvent(EngineEvent.CHAR, g14Code('u').code)
        keyboard.onEvent(EngineEvent.CHAR, g14Code('b').code)
        val entered = keyboard.onEvent(EngineEvent.ENTER, 0).commit
        assertEquals("un", entered)
    }

    @Test
    fun aWordIsPinnedUnderTheFourteenKeysOwnKind() {
        val habits = RecordingHabits()
        val session = session14(habits)
        session.type(nihao14)
        session.apply(Action.Pin(0))
        assertTrue(habits.pins.toString(), habits.pins.single().startsWith("${Kinds.keys(NineKeyLetters.G14.tag())}:"))
    }

    // a syllable taken off the bar reads its fuzzy partner as well, priced as typed: jing's 金 and 金鱼
    @Test
    fun aSyllableTakenReadsItsFuzzyPartnerToo() {
        val words = pinyinDataOf(Triple("金", "jin", -2.5f), Triple("经", "jing", -3f), Triple("鱼", "yu", -3f), Triple("金鱼", "jin yu", -4f))
        val habits = RecordingHabits()
        fun taken(fuzzy: Set<Fuzzy>): Pair<Session, Snapshot> {
            val s = PinyinSession(words, T9Segmenter(fuzzy, abbreviations = false), spell = true, prediction = false, learnTo = LearnTo(habits))
            val typed = s.type("5464")
            return s to s.apply(Action.Syllable(typed.syllables.indexOf("jing")))
        }
        assertTrue(taken(setOf(Fuzzy.IN_ING)).second.candidates.containsAll(listOf("金", "经")))
        val session = taken(setOf(Fuzzy.IN_ING)).first
        val jinyu = session.type("98")
        assertEquals("金鱼", jinyu.candidates[0])
        // picked, it is learned as read (jin yu) under the nine keys' kind
        session.apply(Action.Select(0))
        val row = habits.commits.last().single { it.words.text == "金鱼" }
        assertEquals("jin yu", row.words.reading)
        assertEquals(Kinds.nineKeys(NineKeyLetters.STANDARD.tag()), row.code.kind)
        assertFalse("金" in taken(emptySet()).second.candidates)
    }
}
