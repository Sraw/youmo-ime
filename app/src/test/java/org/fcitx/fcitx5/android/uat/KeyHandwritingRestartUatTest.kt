/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.Looper
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.handwriting.HandwritingPause
import org.fcitx.fcitx5.android.input.handwriting.HandwritingRecognition
import org.fcitx.fcitx5.android.input.handwriting.InkPad
import org.fcitx.fcitx5.android.input.keyboard.BaseKeyboard
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.fcitx.fcitx5.android.until as waitUntil

/** The toolbar's 手写 with the field's input restarted while a character is half written. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class KeyHandwritingRestartUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var open: KeyboardHarness? = null
    private val h get() = open!!

    private val shared = HandwritingRecognition.shared
    private val reader = shared.reader.also {
        shared.reader = object : HandwritingRecognition.Reader {
            override val loadable = true
            override fun load() = Unit
            override fun read(strokes: List<FloatArray>) = InkReading(listOf("人", "入"), doubleArrayOf(-1.0, -2.0))
        }
    }

    @After
    fun close() {
        shared.reader = reader
        open?.close()
    }

    private fun harness(): KeyboardHarness {
        prefs.set(AppPrefs.getInstance().internal.handwritingOpen, true)
        // an id of its layout's: a restart is the same field's even with nothing in it (FieldRestart)
        return KeyboardHarness(im = KeyboardHarness.PINYIN).also { open = it }.start(fieldId = 0x7f0a0012)
    }

    private fun until(what: String, test: () -> Boolean) =
        waitUntil(what, { h.api.calls }, 5_000, step = { shadowOf(Looper.getMainLooper()).idle() }, done = test)

    private fun board(): BaseKeyboard = KeyboardHarness.find<TextKeyboard>(h.keyboard) ?: error("no keyboard")

    private fun draw(k: ShownKey) {
        val b = h.box(k)
        h.drag(k, b.exactCenterX(), b.exactCenterY() + b.height())
    }

    private fun inks() = h.api.calls.filter { it.startsWith("offerInk(") }
    private fun keysSent() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    // an app may restart its field's input after every edit; the engine ends the piece it has a reading of then
    @Uat("HW-62")
    @Test
    fun theFieldRestartedTheCharacterHalfWrittenStaysAndInAnotherFieldItGoes() {
        prefs.set(AppPrefs.getInstance().keyboard.handwritingPause, HandwritingPause.Slowest)
        fun written(begin: KeyboardHarness.() -> Unit, penDown: Boolean): InkPad {
            open?.close()
            EngineState.inkEnded.value = Action.Ink.NO_PIECE
            harness()
            h.api.calls.clear()
            draw(h.key("t"))
            until("read") { inks().isNotEmpty() }
            val pad = board().keyInkForTest!!.pad
            val read = pad.piece
            val key = h.key("g")
            val finger = if (penDown) h.finger(key, h.at(key)).also { f -> for (i in 1..6) f.move(h.at(key, dy = 8f * i)) } else null
            h.begin()
            EngineState.inkEnded.value = read
            h.idle()
            finger?.up(h.at(key, dy = 48f))
            return pad
        }
        try {
            assertRows(
                "the stroke drawn" to { assertEquals(1, written({ restart() }, penDown = false).finished.size) },
                "and the one under the finger" to {
                    val pad = written({ restart() }, penDown = true)
                    assertEquals(2, pad.finished.size)
                    until("read as one the engine takes") { inks().any { it.startsWith("offerInk(${pad.piece},") } }
                    assertEquals("no key typed", emptyList<String>(), keysSent())
                },
                "another field: neither is for it" to { assertEquals(0, written({ another() }, penDown = true).finished.size) },
            )
        } finally {
            EngineState.inkEnded.value = Action.Ink.NO_PIECE
        }
    }

    // the boxes of a page share one view and restart into one another; the character of the first is offered in the second
    // (FieldLeftUatTest), so it is not on the pad there too
    @Uat("HW-09")
    @Test
    fun aCharacterHalfWrittenDoesNotGoOnInThePagesNextBox() {
        prefs.set(AppPrefs.getInstance().keyboard.handwritingPause, HandwritingPause.Slowest)
        prefs.set(AppPrefs.getInstance().internal.handwritingOpen, true)
        open = KeyboardHarness(im = KeyboardHarness.PINYIN)
        h.start(fieldId = -1) { it.setText("abc"); it.setSelection(3) }
        draw(h.key("t"))
        until("read") { inks().isNotEmpty() }
        val pad = board().keyInkForTest!!.pad
        h.api.calls.clear()
        h.field.setText("")
        h.restart()
        assertEquals("the pad", 0, pad.finished.size)
        assertEquals("given to the engine again", emptyList<String>(), inks().filter { it.endsWith("人)") })
    }

    // the cursor alone tells no box: the next one's text may end where the first one's did
    @Uat("HW-09")
    @Test
    fun aCharacterHalfWrittenDoesNotGoOnInABoxWhoseCursorStandsWhereTheFirstOnesDid() {
        prefs.set(AppPrefs.getInstance().keyboard.handwritingPause, HandwritingPause.Slowest)
        prefs.set(AppPrefs.getInstance().internal.handwritingOpen, true)
        // [written]: what the box started with, [then] what is in it as the character is drawn, [next] at the restart
        fun finishedAfter(written: String, then: String, next: String): Int {
            open?.close()
            open = KeyboardHarness(im = KeyboardHarness.PINYIN)
            h.start(fieldId = -1) { it.setText(written); it.setSelection(written.length) }
            if (then != written) {
                h.field.setText(then)
                h.field.setSelection(then.length)
                h.service.onUpdateSelection(written.length, written.length, then.length, then.length, -1, -1)
            }
            draw(h.key("t"))
            until("read") { inks().isNotEmpty() && h.service.inkFieldKnown }
            val pad = board().keyInkForTest!!.pad
            h.field.setText(next)
            h.field.setSelection(next.length)
            h.restart()
            return pad.finished.size
        }
        assertRows(
            "its own restart" to { assertEquals(1, finishedAfter("abc", "abc", "abc")) },
            "its own, a letter changed for another before" to { assertEquals(1, finishedAfter("abc", "abd", "abd")) },
            "its own, rewritten by the page before" to { assertEquals(1, finishedAfter("abc", "ABC", "ABC")) },
            "another text as long" to { assertEquals(0, finishedAfter("abc", "abc", "xyz")) },
            "another, this one's typed since it started" to { assertEquals(0, finishedAfter("", "abc", "xyz")) },
        )
    }

    // the engine's focus out puts in what it was given: what it read of the piece going on is taken back first, and given
    // again under the new number once the field is focused, so the character goes in once (HostCasesUatTest has the
    // engine's half). Restarted before a reading came, the read waiting, of the number the focus out ended, goes in under
    // the new one.
    @Uat("HW-62")
    @Test
    fun theFieldRestartedThePieceWrittenIsTakenBackBeforeTheFocusOutAndGivenAgainAfter() {
        prefs.set(AppPrefs.getInstance().keyboard.handwritingPause, HandwritingPause.Slowest)
        val fake = shared.reader
        fun toldOnce(readWaits: Boolean) {
            open?.close()
            // the first stroke's read held on the worker as it reads, the second's waiting behind it
            val held = CountDownLatch(if (readWaits) 1 else 0)
            val reading = CountDownLatch(1)
            shared.reader = object : HandwritingRecognition.Reader by fake {
                override fun read(strokes: List<FloatArray>) =
                    fake.read(strokes).also { reading.countDown(); held.await(5, TimeUnit.SECONDS) }
            }
            try {
                harness().readsAwaited = !readWaits
                draw(h.key("t"))
                // a newer stroke drops a read the worker hasn't taken yet, so the first must be on the worker first
                if (readWaits) {
                    assertTrue("the first read reached the worker", reading.await(5, TimeUnit.SECONDS))
                    draw(h.key("g"))
                } else {
                    until("read") { inks().isNotEmpty() }
                }
                assertEquals("read before the restart: ${inks()}", !readWaits, inks().isNotEmpty())
                val pad = board().keyInkForTest!!.pad
                val was = pad.piece
                h.api.calls.clear()
                h.restart()
                val now = pad.piece
                assertTrue("a new number", now != was)
                until("focused again") { "focus(true)" in h.api.calls }
                // what the engine's focus out does, which FakeHostApi does not
                EngineState.inkEnded.value = was
                held.countDown()
                h.readsAwaited = true
                // waiting: the held read's, then the one behind it, of the number the engine ended
                val given = List(if (readWaits) 2 else 1) { "offerInk($now, 人)" }
                until("given again") { inks().count { it.startsWith("offerInk($now,") } >= given.size }
                h.idle()
                val told = h.api.calls.filter { it.startsWith("offerInk(") || it.startsWith("focus(") }
                assertEquals(listOf("offerInk($was, null)", "focus(false)", "focus(true)"), told.take(3))
                if (!readWaits) assertEquals("given again as the field is focused", given[0], told[3])
                assertEquals(listOf("offerInk($was, null)") + given, inks())
                assertEquals("the ink stays", given.size, pad.finished.size)
            } finally {
                held.countDown()
                shared.reader = fake
                EngineState.inkEnded.value = Action.Ink.NO_PIECE
            }
        }
        assertRows(
            "its reading given" to { toldOnce(readWaits = false) },
            "its read still waiting" to { toldOnce(readWaits = true) },
        )
    }
}
