/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.editing

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AutoPairsTest {

    private class Typing(text: String, cursor: Int = text.length) {
        val editor = FakeEditor(text, cursor)
        val session = EditingSession(editor).also { it.selection.resetTo(cursor) }
        val pairs = session.pairs

        /** The pairs first, else committed, as the service types. */
        fun type(text: String) {
            for (c in text) if (!pairs.type(c.toString())) session.commitText(c.toString())
        }

        // as the service does: the pair's closing one, then the key event, here its deletion
        fun backspace() {
            pairs.backspace()
            assertTrue(session.backspace(EditorTraits(acceptsDeleteSurrounding = true)))
        }

        /** As the editor does after each change. */
        fun report() {
            session.onCursorUpdate(
                editor.selectionStart, editor.selectionEnd, editor.composingStart, editor.composingEnd,
            )
        }

        fun moveTo(p: Int) {
            editor.setSelection(p, p)
            report()
        }

        fun assertInStep() = assertTrue(
            "predicted ${session.selection.latest}, editor at ${editor.selectionStart}",
            session.selection.latest.rangeEquals(editor.selectionStart, editor.selectionEnd),
        )

        val shown get() = editor.text.substring(0, editor.selectionStart) + "|" + editor.text.substring(editor.selectionStart)
    }

    @Test
    fun anOpeningBracketPutsItsClosingOneAfterTheCursor() {
        val t = Typing("")
        t.type("（")
        assertEquals("（|）", t.shown)
        t.type("好")
        assertEquals("（好|）", t.shown)
    }

    /** Committed without asking the editor. */
    @Test
    fun aCharacterThatNeitherClosesNorOpensReadsNothing() {
        val t = Typing("")
        t.type("（")
        t.editor.calls.clear()
        t.type("好")
        assertEquals("（好|）", t.shown)
        assertFalse(t.editor.calls.any { it.startsWith("text") })
    }

    @Test
    fun theClosingOneTypedStepsOverTheOnePutIn() {
        val t = Typing("")
        t.type("（好）")
        assertEquals("（好）|", t.shown)
        // nested, the innermost first
        val n = Typing("")
        n.type("（《书》）")
        assertEquals("（《书》）|", n.shown)
    }

    // English takes back its space after a word for the bracket: the closing one put in is stepped over
    @Test
    fun aClosingOneCommittedWithMoreAfterItStepsOverTheOnePutIn() {
        val t = Typing("")
        t.type("(")
        t.session.commitText("see ")
        t.report()
        t.session.deleteSurrounding(1, 0, inCodePoints = true)
        t.report()
        assertTrue(t.pairs.type(") "))
        assertEquals("(see) |", t.shown)
        t.assertInStep()
        // a deletion reaching past the opening one leaves nothing to step over
        val past = Typing("")
        past.type("(")
        past.session.deleteSurrounding(1, 0, inCodePoints = true)
        past.report()
        assertFalse(past.pairs.type(") "))
    }

    @Test
    fun aClosingOneTheUserWroteIsNotSteppedOver() {
        val t = Typing("）", cursor = 0)
        t.type("）")
        assertEquals("）|）", t.shown)
    }

    @Test
    fun backspaceInAnEmptyPairTakesBoth() {
        val t = Typing("说")
        t.type("“")
        assertEquals("说“|”", t.shown)
        t.backspace()
        assertEquals("说|", t.shown)
        // not once something was typed in it
        t.type("“好")
        t.backspace()
        assertEquals("说“|”", t.shown)
        t.backspace()
        assertEquals("说|", t.shown)
    }

    @Test
    fun beforeAWordNothingIsPaired() {
        val t = Typing("abc", cursor = 0)
        t.type("(")
        assertEquals("(|abc", t.shown)
        // before a space or punctuation, as at the end
        val s = Typing(" x", cursor = 0)
        s.type("[")
        assertEquals("[|] x", s.shown)
        val p = Typing("。", cursor = 0)
        p.type("《")
        assertEquals("《|》。", p.shown)
    }

    @Test
    fun anAsciiQuoteAfterAWordClosesAndAnApostropheNeverPairs() {
        val t = Typing("say ")
        t.type("\"hi\"")
        assertEquals("say \"hi\"|", t.shown)
        val w = Typing("word")
        w.type("\"")
        assertEquals("word\"|", w.shown)
        val a = Typing("don")
        a.type("'t")
        assertEquals("don't|", a.shown)
    }

    /** The symbol panel's brackets and quotes: each pairs, its closing one steps over, Backspace takes both. */
    @Test
    @Uat("PAN-30")
    fun theSymbolPanelsBracketsPairEach() {
        val added = listOf("〖〗", "〘〙", "❨❩", "❲❳", "❴❵", "⟨⟩", "❛❜", "❝❞", "«»", "‹›")
        assertRows(added, { "$it pairs, its close steps over, Backspace takes both" }) { pair ->
            val (open, close) = pair[0].toString() to pair[1].toString()
            val t = Typing("")
            t.type(open)
            assertEquals("$open|$close", t.shown)
            t.type("书" + close)
            assertEquals("${open}书$close|", t.shown)
            val b = Typing("")
            b.type(open)
            b.backspace()
            assertEquals("|", b.shown)
        }
    }

    /** A full-width ＂ is an ASCII " here: it opens where something starts, closes after a word. */
    @Test
    fun aFullWidthQuoteOpensAndClosesAsTheAsciiOne() {
        val t = Typing("说 ")
        t.type("＂")
        assertEquals("说 ＂|＂", t.shown)
        t.type("好＂")
        assertEquals("说 ＂好＂|", t.shown)
        val w = Typing("word")
        w.type("＂")
        assertEquals("word＂|", w.shown)
        val b = Typing("")
        b.type("＂")
        b.backspace()
        assertEquals("|", b.shown)
    }

    /** ❛❜❝❞ are symbols to Unicode: read as the brackets and quotes they are, before and after the cursor. */
    @Test
    fun theOrnamentQuotesCountAsPunctuation() {
        val t = Typing("❜", cursor = 0)
        t.type("(")
        assertEquals("(|)❜", t.shown)
        val c = Typing("❝hi❞")
        c.type("\"")
        assertEquals("❝hi❞\"|", c.shown)
        val o = Typing("❝")
        o.type("\"")
        assertEquals("❝\"|\"", o.shown)
    }

    /** A letter beyond the basic plane is two units: the quote after it sees the whole letter. */
    @Test
    fun anAsciiQuoteAfterALetterBeyondTheBasicPlaneCloses() {
        val letter = String(Character.toChars(0x20000)) // a CJK Extension B ideograph
        val t = Typing(letter)
        t.type("\"")
        assertEquals("$letter\"|", t.shown)
    }

    @Test
    fun theCursorMovedElsewhereForgetsThePairs() {
        // the editor reports the cursor the IME put there, then one the user tapped to, and back
        fun movedAwayAndBack() = Typing("").apply {
            type("（")
            report()
            moveTo(0)
            moveTo(1)
        }
        val t = movedAwayAndBack()
        t.type("）")
        assertEquals("（）|）", t.shown)
        t.assertInStep()
        // nor does Backspace there take the closing one with the opening one
        val b = movedAwayAndBack()
        b.backspace()
        assertEquals("|）", b.shown)
        b.assertInStep()
    }

    /** Nothing composed is the range (0,0), which holds 0: a move there is a move all the same. */
    @Test
    fun theCursorMovedToTheStartForgetsThePairs() {
        val t = Typing("")
        t.type("“")
        t.session.onCursorUpdate(1, 1, -1, -1)
        t.editor.setSelection(0, 0)
        t.session.onCursorUpdate(0, 0, -1, -1)
        assertFalse(t.pairs.quoteOpen)
        // the app deleted what was before a closing one put in: one typed there is typed, not stepped over
        val d = Typing("")
        d.type("（")
        d.session.onCursorUpdate(1, 1, -1, -1)
        d.editor.deleteSurroundingText(1, 0, inCodePoints = false)
        d.session.onCursorUpdate(0, 0, -1, -1)
        d.type("）")
        assertEquals("）|）", d.shown)
    }

    @Test
    fun aSelectionOrAPreeditIsLeftToTheCaller() {
        val t = Typing("abc", cursor = 0)
        t.editor.setSelection(0, 3)
        t.session.selection.resetTo(0, 3)
        assertFalse(t.pairs.type("("))
        assertFalse(t.pairs.type("()"))
        val c = Typing("")
        c.session.setComposingText(FormattedText(arrayOf("ni"), intArrayOf(0), -1))
        c.session.composing.update(0, 2)
        assertFalse(c.pairs.type("("))
        assertFalse(c.pairs.type("()"))
        // a longer text opens no pair, and with none open steps over nothing: the caller's
        assertFalse(Typing("").pairs.type("(好)"))
        assertTrue(Typing("").pairs.type("("))
    }

    /** A key's text of both (a swipe's `“”`) as the panel's opening one: the cursor between, a pair to step over and take back. */
    @Test
    @Uat("KB-348")
    fun aWholePairTypedGoesInWithTheCursorBetween() {
        val t = Typing("")
        assertTrue(t.pairs.type("“”"))
        assertEquals("“|”", t.shown)
        t.assertInStep()
        assertTrue(t.pairs.quoteOpen)
        t.type("好”")
        assertEquals("“好”|", t.shown)
        val b = Typing("")
        assertTrue(b.pairs.type("（）"))
        b.backspace()
        assertEquals("|", b.shown)
    }

    // both typed, nothing is added: so before a word too, and an ASCII quote's pair after one
    @Test
    fun aWholePairGoesInBetweenWhateverFollowsOrPrecedes() {
        val t = Typing("词", 0)
        assertTrue(t.pairs.type("《》"))
        assertEquals("《|》词", t.shown)
        val q = Typing("say ")
        q.session.commitText("hi")
        assertTrue(q.pairs.type("\"\""))
        assertEquals("say hi\"|\"", q.shown)
    }

    // in "|" a pair of the same quote is a pair inside, not a step over the first and a lone one after
    @Test
    fun aWholePairInsideItsOwnKindNests() {
        val t = Typing("")
        t.type("\"")
        assertTrue(t.pairs.type("\"\""))
        assertEquals("\"\"|\"\"", t.shown)
        t.type("\"\"")
        assertEquals("\"\"\"\"|", t.shown)
    }

    @Test
    fun whichTextsAKeyTypesAsAPair() = assertRows(
        listOf(
            Triple("“”", true, true), Triple("()", true, true), Triple("\"\"", true, true), Triple("＂＂", true, true),
            Triple("(", false, true), Triple("”“", false, false), Triple("“你”", false, false),
            Triple("ab", false, false), Triple("\uD83D\uDE00", false, false), Triple("", false, false),
        ),
        { it.first },
    ) { (text, pair, asKey) ->
        assertEquals(pair, AutoPairs.isPair(text))
        assertEquals(asKey, AutoPairs.typesAsKey(text))
    }

    @Test
    fun eitherQuoteFcitxMakesStepsOverTheClosingOne() {
        val t = Typing("")
        t.type("“好")
        assertTrue(t.pairs.quoteOpen)
        // fcitx reset meanwhile: the quote key gives “ again
        t.type("“")
        assertEquals("“好”|", t.shown)
        // fcitx counts it open till the cursor report, where the service resets it; else the next quote is a lone ”
        assertTrue(t.pairs.quoteOpen)
        t.session.onCursorUpdate(3, 3, -1, -1)
        assertFalse(t.pairs.quoteOpen)
        // fcitx's own ” closed what it counted: nothing to reset
        val s = Typing("")
        s.type("“好”")
        assertFalse(s.pairs.quoteOpen)
    }

    /** A commit starting with “, a phrase or a candidate, is no quote key fcitx turned: the ” put in stays. */
    @Test
    fun aCommitStartingWithAnOpeningQuoteDoesNotStepOver() {
        val t = Typing("")
        t.type("“")
        assertFalse(t.pairs.type("“引用”"))
        assertEquals("“|”", t.shown)
        assertTrue(t.pairs.quoteOpen)
    }

    @Test
    fun aQuoteAfterPunctuationClosesAndOneAfterAnOpeningBracketOpens() {
        val t = Typing("\"Stop.")
        t.type("\"")
        assertEquals("\"Stop.\"|", t.shown)
        val o = Typing("(")
        o.type("\"")
        assertEquals("(\"|\"", o.shown)
    }

    @Test
    fun anEditorThatWillNotSayWhatFollowsGetsNoPair() {
        val t = Typing("")
        t.editor.revealLimit = null
        assertFalse(t.pairs.type("("))
    }

    @Test
    fun aPairFcitxPutInIsRememberedAsOnePutInHere() {
        val t = Typing("说")
        t.session.commitText("“”", 1)
        t.pairs.committed("“”", 1, start = 1)
        t.type("好”")
        assertEquals("说“好”|", t.shown)
    }

    @Test
    fun deletingASelectionForgetsThePairs() {
        val t = Typing("ab")
        t.type("(")
        t.session.applySelectionOffset(-3)
        t.session.deleteSelection()
        assertEquals("|)", t.shown)
        t.type(")")
        assertEquals(")|)", t.shown)
    }

    @Test
    fun aTapWithinWhatIsComposedBetweenThemKeepsThePairs() {
        val t = Typing("")
        t.type("“")
        t.session.onCursorUpdate(1, 1, -1, -1)
        t.session.setComposingText(FormattedText(arrayOf("ni"), intArrayOf(0), -1))
        t.session.composing.update(1, 3)
        t.session.onCursorUpdate(2, 2, 1, 3)
        assertTrue(t.pairs.quoteOpen)
        // out of it: gone
        t.session.onCursorUpdate(0, 0, 1, 3)
        assertFalse(t.pairs.quoteOpen)
    }
}
