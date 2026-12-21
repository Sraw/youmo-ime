/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.handwriting

import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.input.handwriting.HandwritingRecognitionTest.Reader
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.Executor

/** A key held behind reads commits the piece as it was pressed; strokes drawn while it waited stay on the pad. */
class InkKeysTest {

    // run a step at a time, or all
    private class Steps : Executor {
        private val tasks = ArrayDeque<Runnable>()
        override fun execute(command: Runnable) {
            tasks += command
        }

        fun one() = tasks.removeFirst().run()

        fun run() {
            while (tasks.isNotEmpty()) one()
        }

        val size get() = tasks.size
    }

    // [of]: another keyboard's pad, its recognizer and engine shared
    private class Pad(of: Pad? = null) {
        val worker: Steps = of?.worker ?: Steps()
        val main: Steps = of?.main ?: Steps()

        // the latest piece the engine ended
        var ended = -1
        private val recognition: HandwritingRecognition = of?.recognition ?: HandwritingRecognition(worker, main, { ended }, Reader())
        val ink = InkPad()
        val delivered = ArrayList<Int>()

        // the reader's: the strokes read
        val readings = ArrayList<String>()
        var nexts = 0
        var undos = 0

        // true: taken by the pad; false: sent to the engine
        var took: Boolean? = null
        private val keys = InkKeys(
            recognition,
            object : InkKeys.Pad {
                override val pad = ink
                override fun undo() = (ink.undo(0) != null).also { if (it) undos++ }
                override fun next() {
                    nexts++
                    ink.next()
                }
            },
            { reading, piece ->
                delivered += piece
                readings += reading.texts.first()
            },
        )

        fun restartSameField() = keys.restartSameField()

        fun restart() = keys.restart()

        fun numbered(piece: Int) = recognition.numbered(piece)

        fun stroke(at: Float) {
            ink.down(at, at)
            ink.move(at + 1, at + 1)
            ink.up(0)?.let(keys::read)
        }

        fun press(act: String) = keys.onAction({ true }) { took = keys.took(KeyAction.HostKeyAction(act)) }

        fun backspace() = keys.onAction({ true }) {
            took = keys.took(KeyAction.SymAction(KeySym(FcitxKeyMapping.FcitxKey_BackSpace)))
        }

        fun runAll() {
            while (worker.size > 0 || main.size > 0) {
                worker.run()
                main.run()
            }
        }
    }

    private class Row(
        val why: String,
        val nexts: Int,
        val undos: Int,
        val strokes: Int,
        val took: Boolean,
        val drawing: Boolean = false,
        val acts: Pad.() -> Unit,
    )

    @Test
    fun aKeyHeldBehindReadsActsOnThePadAsItWasPressed() = assertRows(
        listOf(
            Row("a key held keeps the strokes drawn while it waited (the tap's dot, a stroke under the pen)", 0, 0, 1, false, drawing = true) {
                stroke(1f)
                ink.next() // the piece's pause ended, its read still pending
                press("z")
                stroke(5f)
                ink.down(9f, 9f)
            },
            Row("a key held still commits the piece it was pressed on", 1, 0, 0, false) {
                stroke(1f)
                press("z")
            },
            Row("a key held while its piece goes on commits the strokes added to it in its pause", 1, 0, 0, false) {
                stroke(1f)
                press("z")
                stroke(5f)
            },
            Row("a backspace held takes back no stroke drawn while it waited, nor goes to the engine", 0, 0, 2, true) {
                stroke(1f)
                backspace()
                stroke(5f)
            },
            Row("a backspace held takes back the stroke it was pressed on", 0, 1, 0, true) {
                stroke(1f)
                backspace()
            },
            Row("a backspace held with no stroke goes to the engine though one was drawn while it waited", 0, 0, 1, false) {
                stroke(1f)
                ink.next()
                backspace()
                stroke(5f)
            },
        ),
        Row::why,
    ) { row ->
        val pad = Pad()
        pad.(row.acts)()
        pad.runAll()
        assertEquals("taken by the pad", row.took, pad.took)
        assertEquals("pieces committed", row.nexts, pad.nexts)
        assertEquals("strokes taken back", row.undos, pad.undos)
        assertEquals("strokes left", row.strokes, pad.ink.finished.size)
        assertEquals("a stroke under the pen", row.drawing, pad.ink.drawing)
    }

    // the engine is told to take back what it read of the piece going on, and given it again under the new number: its
    // focus out would put it in, and the strokes read again would type it a second time
    @Test
    fun itsFieldRestartedTheStrokesGoOnAsAPieceTheEngineTakes() {
        val pad = Pad()
        pad.stroke(1f)
        pad.runAll()
        val first = pad.ink.piece
        pad.ink.down(9f, 9f)
        val goes = pad.restartSameField()!!
        assertEquals("taken back", first, goes.was)
        assertEquals("given again", pad.ink.piece to "1", goes.now to goes.reading?.texts?.first())
        pad.ended = first
        assertEquals("the engine's end of the one before", false, pad.ink.ended(first))
        assertEquals("the stroke under the pen", true, pad.ink.drawing)
        pad.ink.cancel()
        pad.stroke(5f)
        pad.runAll()
        assertEquals("both strokes read as the new piece", listOf(first, pad.ink.piece), pad.delivered)
        assertEquals(2, pad.ink.finished.size)
    }

    // nothing given yet: nothing given again; the reading on its way, of the number the engine ended, is the new piece's
    @Test
    fun itsFieldRestartedBeforeAReadingTheReadingOnItsWayIsOfThePieceGoingOn() {
        val pad = Pad()
        pad.stroke(1f)
        val piece = pad.ink.piece
        val goes = pad.restartSameField()!!
        assertEquals(piece, goes.was)
        assertNull(goes.reading)
        pad.ended = piece
        pad.runAll()
        assertEquals(listOf(pad.ink.piece), pad.delivered)
    }

    // only a stroke under the pen: no number the engine was given, nothing it ends
    @Test
    fun itsFieldRestartedWithNoStrokeFinishedThePieceIsTheSame() {
        val pad = Pad()
        val piece = pad.ink.piece
        pad.ink.down(1f, 1f)
        assertNull(pad.restartSameField())
        assertEquals(piece, pad.ink.piece)
    }

    @Test
    fun aReadAndAKeyFromBeforeTheRestartsAreOfThePieceGoingOn() {
        val pad = Pad()
        pad.stroke(1f)
        pad.runAll()
        val first = pad.ink.piece
        pad.stroke(5f)
        pad.press("z")
        pad.restartSameField()
        pad.ended = first
        val goesOn = pad.ink.piece
        pad.runAll()
        assertEquals("the reading on its way", goesOn to "2", pad.delivered.last() to pad.readings.last())
        assertEquals("the key wipes the piece it commits", 0, pad.ink.finished.size)
        assertEquals(1, pad.nexts)
    }

    // an app that restarts after every edit: a read and a key from before the first restart are of the piece's last number
    @Test
    fun restartedTwiceAReadAndAKeyFromBeforeTheFirstAreOfThePieceGoingOn() {
        val pad = Pad()
        pad.stroke(1f)
        pad.runAll()
        val first = pad.ink.piece
        pad.stroke(5f)
        pad.worker.one()
        pad.stroke(9f)
        pad.press("z")
        pad.restartSameField()
        pad.ended = first
        val second = pad.ink.piece
        pad.main.one()
        assertEquals("the second stroke's, given after the first restart", second to "2", pad.delivered.last() to pad.readings.last())
        val goes = pad.restartSameField()!!
        assertEquals("taken back and given again", Triple(second, pad.ink.piece, "2"), Triple(goes.was, goes.now, goes.reading?.texts?.first()))
        pad.ended = second
        pad.runAll()
        assertEquals("the third stroke's, waiting through both", goes.now to "3", pad.delivered.last() to pad.readings.last())
        assertEquals(listOf(first, second, goes.now), pad.delivered)
        assertEquals("the key wipes the piece it commits", 0, pad.ink.finished.size)
        assertEquals(1, pad.nexts)
    }

    // another keyboard's pad, made between two restarts, has a number among the piece's: its strokes are its own
    @Test
    fun aPadMadeBetweenTwoRestartsKeepsItsNumber() {
        val pad = Pad()
        pad.stroke(1f)
        pad.runAll()
        val first = pad.ink.piece
        pad.restartSameField()
        pad.ended = first
        val second = pad.ink.piece
        val other = Pad(pad)
        pad.restartSameField()
        pad.ended = second
        assertTrue("${other.ink.piece} is among $first..${pad.ink.piece}", other.ink.piece in first..pad.ink.piece)
        other.stroke(1f)
        pad.runAll()
        assertEquals(listOf(other.ink.piece), other.delivered)
    }

    // another input started: the piece that went on is done with, its numbers their own again
    @Test
    fun anotherInputStartedTheNumbersAreTheirOwnAgain() {
        val pad = Pad()
        pad.stroke(1f)
        pad.runAll()
        val first = pad.ink.piece
        pad.restartSameField()
        assertEquals(pad.ink.piece, pad.numbered(first))
        pad.restart()
        assertEquals(first, pad.numbered(first))
    }
}
