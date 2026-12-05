/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.english.EnglishDecoderTest
import org.fcitx.fcitx5.android.engine.english.EnglishSession
import org.fcitx.fcitx5.android.engine.english.GlideDecoderTest
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.session.WordOffer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class KeyboardTest {

    // one glide over h-e-l-l-o, its path carried with the key
    private fun Keyboard.glideHello() = onEvent(EngineEvent.CHAR, Keyboard.GLIDE, payload = Action.Glide(GlideDecoderTest.glide("hello")))

    /** Reads lower-case letters; offers the input upper-cased, then with a `!`; a pick offers `next`. */
    private class FakeSession(private val nineKeys: Boolean = false) : Session {
        val actions = ArrayList<Action>()
        val learned = ArrayList<Boolean>()
        private var input = ""
        private var predicting = false

        override var learning = true

        var endsInPart = false

        // a key it does not read ends the input but still says it was handled: the keyboard decides
        var endsHandled = false
        var offer: WordOffer? = null

        override fun reads(c: Char) = c in 'a'..'z' || nineKeys && c in '2'..'9'

        override fun candidates(from: Int, count: Int) = all().drop(from).take(count).map { Choice(it) }
        override fun offers(index: Int) = emptySet<Offer>()

        private fun all() = when {
            predicting -> listOf("next")
            input.isEmpty() -> emptyList()
            else -> listOf(input.uppercase(), input.take(1) + "!")
        }

        override fun apply(action: Action): Snapshot {
            actions += action
            learned += learning
            var commit = ""
            var handled = true
            when (action) {
                is Action.Key -> {
                    predicting = false
                    if (reads(action.char)) {
                        input += action.char
                    } else if (endsInPart && input.length > 1) {
                        commit = input.take(1).uppercase()
                        input = input.drop(1)
                    } else {
                        commit = input.uppercase()
                        input = ""
                        handled = endsHandled
                    }
                }
                Action.Backspace -> if (input.isEmpty()) {
                    predicting = false
                    handled = false
                } else {
                    input = input.dropLast(1)
                }
                is Action.Select, is Action.Pick -> {
                    val index = if (action is Action.Select) action.index else (action as Action.Pick).index
                    val picked = all().getOrNull(index)
                    when {
                        picked == null -> handled = input.isNotEmpty()
                        predicting -> {
                            commit = picked
                            predicting = false
                        }
                        index == 1 -> {
                            commit = picked
                            input = input.drop(1)
                        }
                        else -> {
                            commit = picked
                            input = ""
                            predicting = true
                        }
                    }
                }
                Action.CommitRaw -> {
                    commit = input
                    input = ""
                }
                Action.Reset, is Action.Context -> {
                    input = ""
                    predicting = false
                }
                Action.DropPredictions -> predicting = false
                Action.NextPage, Action.PreviousPage, is Action.Forget, is Action.Pin, is Action.Unpin, is Action.Demote, is Action.Block, is Action.Ink, is Action.Glide, is Action.Stroke, is Action.Syllable, is Action.Letter, is Action.NineKey, is Action.Cursor, is Action.Step, Action.LookUp, is Action.Remember, is Action.Unremember, is Action.OfferShown, is Action.Shown -> {}
            }
            val shown = all()
            val remembered = (action as? Action.Remember)?.let { OfferedWord(it.before, "iije") }
            return Snapshot(commit, input, shown, 0, false, false, handled, predicting, remembered = remembered, wordOffer = offer)
        }
    }

    private val session = FakeSession()
    private val keyboard = Keyboard(session, nineKeys = false)

    private fun char(c: Char) = keyboard.onEvent(EngineEvent.CHAR, c.code)

    private fun type(text: String) = text.forEach { char(it) }

    // told by the tap's own snapshot alone: the last shown again (a recall, a cursor tap while idle) says it no more
    @Test
    fun aWordRememberedIsToldOnce() {
        val tapped = keyboard.onEvent(EngineEvent.CHAR, Keyboard.REMEMBER, payload = Action.Remember(1, 0, "汪小明"))
        assertEquals(OfferedWord("汪小明", "iije"), tapped.remembered)
        assertNull(keyboard.onEvent(EngineEvent.CHAR, Keyboard.RECALL).remembered)
    }

    // the words offered are those before the cursor: a tap elsewhere in the field withdraws them
    @Test
    fun aCursorTapWhileIdleWithdrawsTheOffer() {
        session.offer = WordOffer(1, listOf(OfferedWord("汪小明", "iije")))
        assertEquals(session.offer, keyboard.onEvent(EngineEvent.CHAR, Keyboard.REMEMBER, payload = Action.OfferShown(1)).wordOffer)
        assertNull(keyboard.onEvent(EngineEvent.CURSOR, 0).wordOffer)
    }

    @Test
    fun aStrokesKeyComesThroughAsItsStrokeHandledWhateverTheSession() {
        type("ni")
        for (c in "hspnz") {
            val s = keyboard.onEvent(EngineEvent.CHAR, Keyboard.strokeKey(c))
            assertEquals(Action.Stroke(c), session.actions.last())
            assertTrue(s.handled)
        }
        assertEquals(Keyboard.STROKES.toList(), "hspnz".map(Keyboard::strokeKey))
        assertThrows(IllegalArgumentException::class.java) { Keyboard.strokeKey('x') }
    }

    @Test
    fun aSyllablePickComesThroughAsItsIndexAndList() {
        val nine = FakeSession(nineKeys = true)
        val keyboard = Keyboard(nine, nineKeys = true)
        for ((index, id) in listOf(0 to 0, 5 to 7, Action.Syllable.MAX - 1 to Action.Syllable.IDS - 1)) {
            keyboard.onEvent(EngineEvent.CHAR, Keyboard.syllableKey(index, id).code)
        }
        assertEquals(Keyboard.SYLLABLES.last, Keyboard.syllableKey(Action.Syllable.MAX - 1, Action.Syllable.IDS - 1))
        assertEquals(
            listOf(Action.Syllable(0, 0), Action.Syllable(5, 7), Action.Syllable(Action.Syllable.MAX - 1, Action.Syllable.IDS - 1)),
            nine.actions,
        )
    }

    @Test
    fun onlyOnTheNineKeysIsEscapeWithNothingTypedSwallowedOrACharacterASyllable() {
        val digits = FakeSession(nineKeys = true)
        val table = Keyboard(digits, nineKeys = false)
        assertFalse(table.onEvent(EngineEvent.ESCAPE, 0).handled)
        val c = Keyboard.syllableKey(0, 0)
        assertFalse(table.onEvent(EngineEvent.CHAR, c.code).handled)
        assertEquals(listOf<Action>(Action.Key(c)), digits.actions)
        assertTrue(Keyboard(FakeSession(), nineKeys = true).onEvent(EngineEvent.ESCAPE, 0).handled)
    }

    @Test
    fun offTheNineKeysADigitTheSessionDoesNotReadPicksWhileComposing() {
        // a table whose codes are the digits 2 to 9: 1 is no code, it picks the first
        val digits = FakeSession(nineKeys = true)
        val table = Keyboard(digits, nineKeys = false)
        table.onEvent(EngineEvent.CHAR, '2'.code)
        table.onEvent(EngineEvent.CHAR, '1'.code)
        assertEquals(listOf(Action.Key('2'), Action.Select(0)), digits.actions)
    }

    @Test
    fun aKeypadDigitIsNeverANineKeysKeyWithNothingTypedItIsTheApps() {
        // the number keyboard's 2 on the nine keys: the digit typed, not abc
        val nine = FakeSession(nineKeys = true)
        val keyboard = Keyboard(nine, nineKeys = true)
        for (c in "2390") assertFalse(keyboard.onEvent(EngineEvent.KEYPAD, c.code).handled)
        assertTrue(nine.actions.none { it is Action.Key || it is Action.Select })
    }

    @Test
    fun aKeypadDigitPicksWhileComposingAsPinyinsDigitDoes() {
        val nine = FakeSession(nineKeys = true)
        val keyboard = Keyboard(nine, nineKeys = true)
        keyboard.onEvent(EngineEvent.CHAR, '6'.code)
        keyboard.onEvent(EngineEvent.CHAR, '4'.code)
        val s = keyboard.onEvent(EngineEvent.KEYPAD, '2'.code)
        assertTrue(s.handled)
        assertEquals("6!", s.commit)
        assertEquals(listOf(Action.Key('6'), Action.Key('4'), Action.Select(1)), nine.actions)
        val digits = FakeSession(nineKeys = true)
        val table = Keyboard(digits, nineKeys = false)
        table.onEvent(EngineEvent.CHAR, '2'.code)
        table.onEvent(EngineEvent.KEYPAD, '1'.code)
        assertEquals(listOf(Action.Key('2'), Action.Select(0)), digits.actions)
    }

    @Test
    fun aKeypadDigitEndsAnOfferOfWhatMayFollowAndIsTheApps() {
        val nine = FakeSession(nineKeys = true)
        val keyboard = Keyboard(nine, nineKeys = true)
        keyboard.onEvent(EngineEvent.CHAR, '6'.code)
        assertTrue(keyboard.onEvent(EngineEvent.CHAR, ' '.code).predicting)
        val s = keyboard.onEvent(EngineEvent.KEYPAD, '5'.code)
        assertFalse(s.handled)
        assertFalse(s.predicting)
    }

    @Test
    fun aKeypadMarkGoesAsTheKeyboardsOwn() {
        val s = keyboard.onEvent(EngineEvent.KEYPAD, '.'.code)
        assertFalse(s.handled)
        assertEquals(listOf<Action>(Action.Key('.')), session.actions)
    }

    @Test
    fun lettersTheSessionReadsAreTyped() {
        type("ni")
        val s = char('h')
        assertTrue(s.handled)
        assertEquals("nih", s.preedit)
        assertEquals(listOf(Action.Key('n'), Action.Key('i'), Action.Key('h')), session.actions)
    }

    @Test
    fun withNothingTypedOtherKeysAreTheApps() {
        for (c in " 1,A") assertFalse(char(c).handled)
        // characters still reach the session, to end what it would run on from
        assertEquals(" 1,A".map { Action.Key(it) }, session.actions)
        session.actions.clear()
        assertFalse(keyboard.onEvent(EngineEvent.ENTER, 0).handled)
        assertFalse(keyboard.onEvent(EngineEvent.ESCAPE, 0).handled)
        assertFalse(keyboard.onEvent(EngineEvent.PAGE_DOWN, 0).handled)
        assertFalse(keyboard.onEvent(EngineEvent.OTHER, 0).handled)
        assertTrue(session.actions.isEmpty())
    }

    @Test
    fun anEmojiKeyEndsTheInputThoughNothingReadsIt() {
        type("ab")
        val s = keyboard.onEvent(EngineEvent.CHAR, 0x1F600)
        assertEquals("AB", s.commit)
        assertFalse(s.handled)
        assertEquals(Action.Key('\uFFFD'), session.actions.last())
    }

    @Test
    fun keysThatAreNoCharactersAreSwallowedWhileComposing() {
        type("ab")
        val s = keyboard.onEvent(EngineEvent.OTHER, 0)
        assertTrue(s.handled)
        assertEquals("ab", s.preedit)
        assertEquals("", s.commit)
        assertEquals(Action.Key('b'), session.actions.last())
    }

    // androidengine deletes before the cursor for any snapshot it shows, handled or not
    @Test
    fun theLastSnapshotShownAgainDeletesNothingAgain() {
        // a session that deletes before the cursor with each key, as English its space after a word
        var preedit = "a"
        val deleting = object : Session {
            override var learning = true
            override fun reads(c: Char) = true
            override fun candidates(from: Int, count: Int) = emptyList<Choice>()
            override fun offers(index: Int) = emptySet<Offer>()
            override fun apply(action: Action) = Snapshot(",", preedit, emptyList(), 0, false, false, true, false, deleteBefore = 1)
        }
        val keyboard = Keyboard(deleting, nineKeys = false)
        assertEquals(1, keyboard.onEvent(EngineEvent.CHAR, ','.code).deleteBefore)
        assertEquals(0, keyboard.onEvent(EngineEvent.OTHER, 0).deleteBefore)
        preedit = ""
        keyboard.onEvent(EngineEvent.CHAR, ','.code)
        assertEquals(0, keyboard.onEvent(EngineEvent.CURSOR, 0).deleteBefore)
    }

    @Test
    fun whetherToLearnReachesTheSessionWithEachEvent() {
        keyboard.onEvent(EngineEvent.CHAR, 'a'.code, learning = false)
        keyboard.onEvent(EngineEvent.CHAR, ' '.code, learning = false)
        keyboard.onEvent(EngineEvent.CHAR, 'b'.code)
        assertEquals(listOf(false, false, true), session.learned)
    }

    @Test
    fun spaceAndDigitsPick() {
        type("ab")
        assertEquals("AB", char(' ').commit)
        type("ab")
        assertEquals("a!", char('2').commit)
        assertEquals(Action.Select(1), session.actions.last())
        type("c")
        char('0')
        assertEquals(Action.Select(9), session.actions.last())
    }

    @Test
    fun enterKeepsTheInputAsTypedAndEscapeDropsIt() {
        type("ab")
        val enter = keyboard.onEvent(EngineEvent.ENTER, 0)
        assertEquals("ab", enter.commit)
        assertTrue(enter.handled)
        type("ab")
        val escape = keyboard.onEvent(EngineEvent.ESCAPE, 0)
        assertEquals("", escape.commit)
        assertEquals("", escape.preedit)
        assertTrue(escape.handled)
    }

    @Test
    fun punctuationEndsTheInputInTheSessionThenGoesToTheApp() {
        type("ab")
        val s = char(',')
        assertEquals("AB", s.commit)
        assertFalse(s.handled)
        assertEquals(Action.Key(','), session.actions.last())
        assertFalse(s.predicting)
        assertTrue(s.candidates.isEmpty())
    }

    // the app typing it would put it before what is still composing
    @Test
    fun aKeyNotReadIsTheAppsOnlyIfNothingIsLeftTyped() {
        data class Row(
            val why: String,
            val nineKeys: Boolean,
            val inPart: Boolean,
            val key: Int,
            val handled: Boolean,
            val commit: String,
            val preedit: String,
            val sessionSaysHandled: Boolean = false,
        )
        assertRows(
            listOf(
                Row("punctuation, the rest left typed: taken", false, true, ','.code, true, "A", "b"),
                Row("punctuation, nothing left: the app's", false, false, ','.code, false, "AB", ""),
                Row(
                    "punctuation, nothing left though the session says handled: still the app's",
                    false, false, ','.code, false, "AB", "", sessionSaysHandled = true,
                ),
                Row("the nine keys' 0, the rest left typed: taken, no 0", true, true, Keyboard.pinyinNineKey('0'), true, "A", "b"),
                Row("the nine keys' 0, nothing left: typed after the input", true, false, Keyboard.pinyinNineKey('0'), true, "AB0", ""),
            ),
            Row::why,
        ) { row ->
            val session = FakeSession(nineKeys = row.nineKeys).apply {
                endsInPart = row.inPart
                endsHandled = row.sessionSaysHandled
            }
            val keyboard = Keyboard(session, nineKeys = row.nineKeys)
            "ab".forEach { keyboard.onEvent(EngineEvent.CHAR, it.code) }
            val s = keyboard.onEvent(EngineEvent.CHAR, row.key)
            assertEquals(Triple(row.handled, row.commit, row.preedit), Triple(s.handled, s.commit, s.preedit))
        }
    }

    @Test
    fun aPredictionIsDroppedByAKeyTheSessionDoesNotRead() {
        type("ab")
        assertTrue(char(' ').predicting)
        val s = char(' ')
        assertFalse(s.handled)
        assertFalse(s.predicting)
        assertEquals(Action.Key(' '), session.actions.last())
    }

    @Test
    fun theTextBeforeTheCursorGoesToTheSessionOnlyWithNothingShown() {
        keyboard.context("你好")
        assertEquals(Action.Context("你好", host = true), session.actions.last())
        type("ab")
        keyboard.context("x")
        assertEquals(Action.Key('b'), session.actions.last())
        char(' ')
        keyboard.context("x")
        assertEquals(Action.Select(0), session.actions.last())
        keyboard.onEvent(EngineEvent.RESET, 0)
        keyboard.context("x")
        assertEquals(Action.Context("x", host = true), session.actions.last())
        // set for it as for a key: it comes first in a field just focused
        keyboard.context("y", learning = false)
        assertFalse(session.learning)
        keyboard.context("z")
        assertTrue(session.learning)
    }

    // a field started, the text after the cursor: as the host read them, for what it may take back
    @Test
    fun aFieldStartedAndTheTextAfterGoToTheSession() {
        keyboard.context("你好", started = true)
        assertEquals(Action.Context("你好", host = true, started = true), session.actions.last())
        keyboard.context("你", after = "好")
        assertEquals(Action.Context("你", host = true, after = "好"), session.actions.last())
    }

    @Test
    fun aPredictionIsDroppedByEnterAndEscapeToo() {
        type("ab")
        char(' ')
        assertFalse(keyboard.onEvent(EngineEvent.ENTER, 0).handled)
        assertEquals(Action.Reset, session.actions.last())
        type("ab")
        char(' ')
        assertTrue(keyboard.onEvent(EngineEvent.ESCAPE, 0).handled)
    }

    @Test
    fun aLetterAfterAPredictionStartsNewInput() {
        type("ab")
        char(' ')
        val s = char('c')
        assertTrue(s.handled)
        assertEquals("c", s.preedit)
    }

    @Test
    fun pagesTurnOnlyWhileComposing() {
        type("ab")
        keyboard.onEvent(EngineEvent.PAGE_DOWN, 0)
        assertEquals(Action.NextPage, session.actions.last())
        keyboard.onEvent(EngineEvent.PAGE_UP, 0)
        assertEquals(Action.PreviousPage, session.actions.last())
    }

    @Test
    fun aTapInWhatIsTypedGoesToTheSession() {
        type("ab")
        keyboard.onEvent(EngineEvent.CURSOR, 1)
        assertEquals(Action.Cursor(1), session.actions.last())
    }

    @Test
    fun aPickIsByIndexAmongAll() {
        type("ab")
        assertEquals("a!", keyboard.onEvent(EngineEvent.PICK, 1).commit)
        assertEquals(Action.Pick(1), session.actions.last())
    }

    // the session read on since the host fetched its list: the word the host showed is the one taken, or none
    @Test
    fun anActCarryingItsTextActsOnThatWordWhereItIsNowOrNone() {
        // each row its own session, "ab" typed: a! is at 1
        fun typed(): Pair<FakeSession, Keyboard> {
            val session = FakeSession()
            val keyboard = Keyboard(session, nineKeys = false)
            "ab".forEach { keyboard.onEvent(EngineEvent.CHAR, it.code) }
            return session to keyboard
        }
        assertRows(
            "a pick carrying its text takes that word where it is now" to {
                val (session, keyboard) = typed()
                assertEquals("a!", keyboard.onEvent(EngineEvent.PICK, 0, payload = Action.Shown("a!")).commit)
                assertEquals(Action.Pick(1), session.actions.last())
            },
            "a pick of a word no longer listed takes nothing" to {
                val (session, keyboard) = typed()
                val s = keyboard.onEvent(EngineEvent.PICK, 0, payload = Action.Shown("XY"))
                assertEquals("", s.commit)
                assertEquals("ab", s.preedit)
                assertTrue(s.handled)
                assertTrue(session.actions.none { it is Action.Pick })
            },
            "a long press carrying its text acts on that word, or on none" to {
                val (session, keyboard) = typed()
                keyboard.onEvent(EngineEvent.BLOCK, 0, payload = Action.Shown("a!"))
                assertEquals(Action.Block(1), session.actions.last())
                keyboard.onEvent(EngineEvent.PIN, 1, payload = Action.Shown("XY"))
                assertEquals(Action.Block(1), session.actions.last())
            },
        )
    }

    @Test
    fun aForgetIsByIndexAmongAll() {
        type("ab")
        val s = keyboard.onEvent(EngineEvent.FORGET, 1)
        assertEquals(Action.Forget(1), session.actions.last())
        assertEquals("ab", s.preedit)
        assertTrue(s.handled)
    }

    @Test
    fun aPinAnUnpinAndABlockAreByIndexAmongAll() {
        type("ab")
        keyboard.onEvent(EngineEvent.PIN, 1)
        assertEquals(Action.Pin(1), session.actions.last())
        keyboard.onEvent(EngineEvent.UNPIN, 0)
        assertEquals(Action.Unpin(0), session.actions.last())
        keyboard.onEvent(EngineEvent.BLOCK, 2)
        assertEquals(Action.Block(2), session.actions.last())
        keyboard.onEvent(EngineEvent.DEMOTE, 1)
        assertEquals(Action.Demote(1), session.actions.last())
        keyboard.onEvent(EngineEvent.UNDEMOTE, 3)
        assertEquals(Action.Demote(3, on = false), session.actions.last())
    }

    @Test
    fun backspaceAndResetGoToTheSession() {
        type("ab")
        assertEquals("a", keyboard.onEvent(EngineEvent.BACKSPACE, 0).preedit)
        keyboard.onEvent(EngineEvent.RESET, 0)
        assertEquals(Action.Reset, session.actions.last())
        assertFalse(keyboard.onEvent(EngineEvent.BACKSPACE, 0).handled)
        assertFalse(keyboard.onEvent(99, 0).handled)
    }

    /** Where English suggests nothing the app types the screen's keys, each told the session: a glide after one knows whether to space. */
    @Test
    fun aGlideAfterWhatTheAppTypedWhereEnglishSuggestsNothing() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        fun glided(): String? {
            return keyboard.glideHello().commit
        }
        assertFalse(keyboard.onEvent(EngineEvent.TYPED, 'c'.code).handled)
        assertEquals(" hello ", glided())
        keyboard.onEvent(EngineEvent.ENTER, 0)
        assertEquals("hello ", glided())
        // nor is Enter's arg a char typed (a hardware key's, which androidengine sends as Enter)
        keyboard.onEvent(EngineEvent.ENTER, 'c'.code)
        assertEquals("hello ", glided())
    }

    @Test
    fun theOfferPutAwayWhereEnglishSuggestsNothingLetsTheTextBeRead() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        assertTrue(keyboard.glideHello().candidates.isNotEmpty())
        val away = keyboard.onEvent(EngineEvent.TYPED, 0)
        assertFalse(away.handled)
        assertTrue(away.candidates.isEmpty())
        keyboard.context("abc")
        assertEquals(" hello ", keyboard.glideHello().commit)
    }

    @Test
    fun whatTheAppTypedIsPassedOnPastTheBmpOrNotEnglish() {
        val fake = FakeSession()
        assertFalse(Keyboard(fake, nineKeys = false).onEvent(EngineEvent.TYPED, 'c'.code).handled)
        assertTrue(fake.actions.isEmpty())
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        keyboard.onEvent(EngineEvent.TYPED, 'c'.code)
        // the emoji forgets the c before it: no space before the glide
        assertFalse(keyboard.onEvent(EngineEvent.TYPED, 0x1F600).handled)
        assertEquals("hello ", keyboard.glideHello().commit)
    }

    @Test
    fun aGlideAfterOnlySpacesAddsNone() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        keyboard.context("   ")
        val commit = keyboard.glideHello().commit
        assertFalse(commit.startsWith(" "))
        assertTrue(commit.endsWith(" "))
    }

    /** TYPED while a word is typed (the field's flags changed under it): the word committed as an Enter would, not dropped, and the char still known after it. */
    @Test
    fun whatTheAppTypedWhileAWordIsTypedCommitsIt() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        keyboard.onEvent(EngineEvent.CHAR, 'h'.code)
        keyboard.onEvent(EngineEvent.CHAR, 'e'.code)
        val typed = keyboard.onEvent(EngineEvent.TYPED, ' '.code)
        assertEquals("he", typed.commit)
        assertEquals("", typed.preedit)
        // the space typed is before the cursor: none added before the glide
        assertEquals("hello ", keyboard.glideHello().commit)
    }

    @Test
    fun aLetterOrABackspaceTheAppTypedWhileAWordIsTypedCommitsIt() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        keyboard.onEvent(EngineEvent.CHAR, 'h'.code)
        keyboard.onEvent(EngineEvent.CHAR, 'e'.code)
        assertEquals("he", keyboard.onEvent(EngineEvent.TYPED, 'c'.code).commit)
        assertEquals(" hello ", keyboard.glideHello().commit)
        keyboard.onEvent(EngineEvent.TYPED, 0)
        keyboard.context("ab ")
        keyboard.onEvent(EngineEvent.CHAR, 'h'.code)
        assertEquals("h", keyboard.onEvent(EngineEvent.TYPED, BACKSPACE).commit)
        assertEquals("hello ", keyboard.glideHello().commit)
    }

    /** TYPED past the BMP while a word is typed: the word committed, then passed on as a key the session knows nothing of. */
    @Test
    fun anEmojiTheAppTypedWhileAWordIsTypedCommitsItAndForgets() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        keyboard.context("")
        keyboard.onEvent(EngineEvent.CHAR, 'h'.code)
        keyboard.onEvent(EngineEvent.CHAR, 'e'.code)
        val typed = keyboard.onEvent(EngineEvent.TYPED, 0x1F600)
        assertEquals("he", typed.commit)
        assertEquals("", typed.preedit)
        assertFalse(typed.handled)
        // the emoji after the word: nothing known before the cursor, no space before the glide
        assertEquals("hello ", keyboard.glideHello().commit)
    }

    /** The app's own Backspace where English suggests nothing (TYPED of Session.ERASED): the last char known taken off, not all of it forgotten. */
    @Test
    fun aBackspaceTheAppDidTakesOffTheLastCharKnown() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        keyboard.context("")
        "abc".forEach { keyboard.onEvent(EngineEvent.TYPED, it.code) }
        assertFalse(keyboard.onEvent(EngineEvent.TYPED, BACKSPACE).handled)
        assertEquals(" hello ", keyboard.glideHello().commit)
        keyboard.onEvent(EngineEvent.TYPED, 0)
        keyboard.context("ab ")
        keyboard.onEvent(EngineEvent.TYPED, BACKSPACE)
        assertEquals(" hello ", keyboard.glideHello().commit)
        // only the edge known (no Context): its char gone, nothing is known, no space added
        keyboard.onEvent(EngineEvent.ENTER, 0)
        keyboard.onEvent(EngineEvent.TYPED, 'c'.code)
        keyboard.onEvent(EngineEvent.TYPED, BACKSPACE)
        assertEquals("hello ", keyboard.glideHello().commit)
    }

    /** The app's Backspaces with only the edge known (no Context): a char at a time, across a space, up to its last 128 chars before the spaces after them. */
    @Test
    fun theAppsBackspacesTakeTheEdgeACharAtATime() {
        fun glidedAfter(typed: String, backspaces: Int): String {
            val english = EnglishSession(EnglishDecoderTest.data())
            val keyboard = Keyboard(english, nineKeys = false)
            typed.forEach { keyboard.onEvent(EngineEvent.TYPED, it.code) }
            repeat(backspaces) { keyboard.onEvent(EngineEvent.TYPED, BACKSPACE) }
            return keyboard.glideHello().commit
        }
        // no text read (no context sent): one Backspace takes the last char typed off what the session keeps, not all it knows
        assertEquals(" hello ", glidedAfter("abc", 1))
        assertEquals(" hello ", glidedAfter("ab c", 2))
        assertEquals(" hello ", glidedAfter("ab c", 3))
        assertEquals("hello ", glidedAfter("ab c", 4))
        val long = "a".repeat(129) + "  "
        assertEquals(" hello ", glidedAfter(long, 2 + 127))
        assertEquals("hello ", glidedAfter(long, 2 + 128))
    }

    /** The app's Backspace: a code point taken that may belong to a cluster (outside the BMP, a mark), or one left last, has the session forget; a plain char or a lone "\n", it is taken off; a "\r\n", forgotten. */
    @Test
    fun theAppsBackspaceForgetsWhatACodePointOfAClusterMayLeave() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        fun glidedAfter(before: String): String {
            keyboard.onEvent(EngineEvent.TYPED, 0)
            keyboard.context(before)
            keyboard.onEvent(EngineEvent.TYPED, BACKSPACE)
            return keyboard.glideHello().commit
        }
        assertEquals(" hello ", glidedAfter("abcd"))
        assertEquals("hello ", glidedAfter("abc\uD83D\uDE00"))
        assertFalse(glidedAfter("").startsWith(" "))
        // a family's last person gone, a ZWJ left; a skin tone, a flag's half apart
        assertEquals("hello ", glidedAfter("ab\uD83D\uDC68\u200D\uD83D\uDC69"))
        assertEquals("hello ", glidedAfter("ab\uD83D\uDC4D\uD83C\uDFFD"))
        assertEquals("hello ", glidedAfter("ab\uD83C\uDDEF\uD83C\uDDF5"))
        // an accent: the editor may take it alone or with its letter, so nothing is known
        assertEquals("hello ", glidedAfter("abe\u0301"))
        assertEquals("hello ", glidedAfter("ab\u2764\uFE0Fc"))
        // a keycap's mark (Me), a vowel sign (Mc), a ZWJ taken: forgotten
        assertEquals("hello ", glidedAfter("ab1\u20E3"))
        assertEquals("hello ", glidedAfter("ab\u0915\u093F"))
        assertEquals("hello ", glidedAfter("ab\u200D"))
        // a lone "\n" taken off; a CR taken (else "ab" known, a space added): forgotten
        assertEquals(" hello ", glidedAfter("ab\n"))
        assertEquals("hello ", glidedAfter("ab\r"))
        keyboard.onEvent(EngineEvent.TYPED, 0)
        keyboard.context("ab\r\n")
        repeat(2) { keyboard.onEvent(EngineEvent.TYPED, BACKSPACE) }
        assertEquals("hello ", keyboard.glideHello().commit)
    }

    /** What was written in a chat's box now empty: the reply follows it, but nothing is before the cursor. */
    @Test
    fun aGlideInAFieldClearedSinceItWasWrittenHasNoSpaceBefore() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        fun glided(): String {
            return keyboard.glideHello().commit
        }
        // not learning, the service tells no such context (FieldPolicy.told): the edge kept empty all the same
        for (learning in listOf(true, false)) {
            keyboard.onEvent(EngineEvent.TYPED, 0)
            keyboard.context("ok", learning, cleared = true)
            assertFalse(glided().startsWith(" "))
            // a Backspace takes nothing of it (else "ok" would be before the cursor)
            keyboard.onEvent(EngineEvent.TYPED, 0)
            keyboard.context("ok", learning, cleared = true)
            keyboard.onEvent(EngineEvent.TYPED, BACKSPACE)
            assertFalse(glided().startsWith(" "))
            keyboard.onEvent(EngineEvent.TYPED, 0)
            keyboard.context("ok", learning, cleared = true)
            glided()
            keyboard.onEvent(EngineEvent.BACKSPACE, 0)
            keyboard.onEvent(EngineEvent.TYPED, BACKSPACE)
            assertFalse(glided().startsWith(" "))
            keyboard.onEvent(EngineEvent.TYPED, 0)
            keyboard.context("ok", learning, cleared = true)
            keyboard.onEvent(EngineEvent.TYPED, 'a'.code)
            assertEquals(" hello ", glided())
            // typed and taken back to the field's start, nothing before the cursor again
            keyboard.onEvent(EngineEvent.TYPED, 0)
            keyboard.context("ok", learning, cleared = true)
            "hi ".forEach { keyboard.onEvent(EngineEvent.TYPED, it.code) }
            repeat(4) { keyboard.onEvent(EngineEvent.TYPED, BACKSPACE) }
            assertFalse(glided().startsWith(" "))
        }
        keyboard.onEvent(EngineEvent.TYPED, 0)
        keyboard.context("ok")
        assertEquals(" hello ", glided())
    }

    /** Only the edge known (no Context): an accent typed after a letter, the app's Backspace has the edge forgotten, the editor's unit unknown. */
    @Test
    fun theAppsBackspaceOnTheEdgeForgetsAfterAnAccent() {
        val english = EnglishSession(EnglishDecoderTest.data())
        val keyboard = Keyboard(english, nineKeys = false)
        "ab\u0301".forEach { keyboard.onEvent(EngineEvent.TYPED, it.code) }
        keyboard.onEvent(EngineEvent.TYPED, BACKSPACE)
        assertEquals("hello ", keyboard.glideHello().commit)
    }

    @Test
    fun whatTheAppTypedWhileAWordIsTypedInAnotherSessionCommitsIt() {
        type("ab")
        val typed = keyboard.onEvent(EngineEvent.TYPED, 'c'.code)
        assertEquals("ab", typed.commit)
        assertEquals("", typed.preedit)
        assertTrue(typed.candidates.isEmpty())
        assertFalse(typed.handled)
    }

    private companion object {
        val BACKSPACE = Session.ERASED.single().code
    }

    /** English on the nine keys: their digits spell, a keypad's digit picks while they do, any other digit is typed. */
    @Test
    fun englishOnTheNineKeys() {
        val keyboard = Keyboard(EnglishSession(EnglishDecoderTest.data()), nineKeys = false)
        fun nine(d: Char, upper: Boolean = false) = keyboard.onEvent(EngineEvent.CHAR, Keyboard.nineKey(d, upper))
        nine('4', upper = true)
        assertEquals("He", nine('3').preedit)
        assertEquals("Hello ", keyboard.onEvent(EngineEvent.KEYPAD, '2'.code).commit)
        keyboard.onEvent(EngineEvent.RESET, 0)
        assertFalse(keyboard.onEvent(EngineEvent.KEYPAD, '2'.code).handled)
        // a digit not the nine keys' (a hardware key) ends the word shown and is the app's
        nine('4')
        nine('3')
        val digit = keyboard.onEvent(EngineEvent.CHAR, '4'.code)
        assertEquals("he", digit.commit)
        assertFalse(digit.handled)
        nine('4')
        nine('3')
        assertEquals("he", keyboard.onEvent(EngineEvent.ENTER, 0).commit)
        // a letter a long press pinned, either case: itself among the keys
        keyboard.onEvent(EngineEvent.CHAR, Keyboard.nineKey('4', upper = false))
        assertEquals("hE", keyboard.onEvent(EngineEvent.CHAR, Keyboard.nineLetter('E')).preedit)
        keyboard.onEvent(EngineEvent.RESET, 0)
        // a word typed by its letters (the full keyboard): a keypad's digit is no pick, as before
        keyboard.onEvent(EngineEvent.CHAR, 'h'.code)
        keyboard.onEvent(EngineEvent.CHAR, 'e'.code)
        val keypad = keyboard.onEvent(EngineEvent.KEYPAD, '2'.code)
        assertEquals("he", keypad.commit)
        assertFalse(keypad.handled)
    }
}
