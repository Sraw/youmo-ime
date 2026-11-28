/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import android.text.InputType
import android.view.View
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.handwriting.HandwritingRecognition
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The candidate bar's 手写 and the toolbar's buttons after it, in the toolbar's slots, while handwriting is on. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class CandidateBarHandwritingUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var h = KeyboardHarness()

    // the app's recognizer is native, not on the JVM
    private val reader = HandwritingRecognition.shared.reader.also {
        HandwritingRecognition.shared.reader = object : HandwritingRecognition.Reader {
            override val loadable = true
            override fun load() = Unit
            override fun read(strokes: List<FloatArray>): InkReading? = null
        }
    }

    @After
    fun close() {
        HandwritingRecognition.shared.reader = reader
        h.close()
    }

    private fun start() {
        prefs.set(AppPrefs.getInstance().internal.handwritingOpen, true)
        h.start(InputType.TYPE_CLASS_TEXT)
    }

    private fun candidateBar(predicting: Boolean = false, words: Int = 30) {
        h.api.candidates = Array(words) { CandidateWord("", "字$it", "") }
        h.emit(HostEvent.Candidates(words, h.api.candidates.toList(), predicting = predicting, lead = -1))
        h.idle()
        h.relayout()
    }

    private fun barBox(id: Int) = h.box(h.inputView.findViewById<View>(id))

    /** 手写 [fromEnd] slots from the bar's end on the candidate bar, as 联想 comes too; on the toolbar there as well where [aligned]. */
    private fun handwritingSlot(buttons: String?, fromEnd: Int, aligned: Boolean, style: () -> Unit = {}) {
        h.close()
        h = KeyboardHarness()
        style()
        AppPrefs.getInstance().internal.toolbarButtons.let { prefs.set(it, buttons ?: it.defaultValue) }
        start()
        h.relayout()
        val toolbar = h.toolbarHandwriting()?.let(h::box)
        idleRight = toolbar?.let { rightSide(it.left) }.orEmpty()
        candidateBar()
        val written = barBox(R.id.candidate_handwriting_btn)
        val expand = barBox(R.id.expand_candidate_btn)
        val end = h.box(h.inputView.findViewById<View>(R.id.expand_candidate_btn).parent as View).right
        assertEquals("⌄ in the last slot", end, expand.right)
        assertEquals("slots of one width", expand.width(), written.width())
        assertEquals("$fromEnd slots from the end", end - fromEnd * expand.width(), written.right)
        if (aligned) {
            assertEquals("where the toolbar has it", toolbar, written)
            assertEquals("the toolbar's right side from 手写, ⌄ for its last", idleRight, rightSide(written.left))
        }
        candidateBar(predicting = true)
        assertEquals("联想: ⌄ where it was", expand, barBox(R.id.expand_candidate_btn))
        assertEquals("联想: 手写 where it was", written, barBox(R.id.candidate_handwriting_btn))
        if (aligned) assertEquals("联想: the right side as it was", idleRight, rightSide(written.left))
        assertEquals("the × just before 手写", written.left, barBox(R.id.drop_predictions_btn).right)
    }

    private var idleRight: List<Pair<String, Rect>> = emptyList()

    // the bar's buttons from [from] on, the last (收起 or ⌄) left out
    private fun rightSide(from: Int) = KeyboardHarness.all(h.inputView).filterIsInstance<ToolButton>().filter { h.shown(it) }
        .map { it.contentDescription.toString() to h.box(it) }.filter { it.second.left >= from }.sortedBy { it.second.left }.toList().dropLast(1)

    // the toolbar's 手写 and the candidate bar's in one place, so it never moves under the finger as the words come and go
    @Test
    @Uat("HW-54", "TB-86")
    fun theCandidateBarsHandwritingSitsWhereTheToolbarsDoes() {
        assertRows(
            "the default (表情 手写 语音 收起): the third slot from the end, 语音 after it as on the toolbar" to {
                handwritingSlot(null, fromEnd = 2, aligned = true)
            },
            "rearranged (手写 语音 表情 收起): the fourth, 语音 and 表情 after it as on the toolbar" to {
                handwritingSlot("undo,redo,|,handwriting,voice,emoji,hide", fromEnd = 3, aligned = true)
            },
            "last at the right, where ⌄ goes: just before it" to {
                handwritingSlot("undo,redo,|,emoji,hide,handwriting", fromEnd = 1, aligned = false)
            },
            "on the toolbar, not at the right: just before ⌄" to {
                handwritingSlot("undo,redo,handwriting,|,emoji,hide", fromEnd = 1, aligned = false)
            },
            "floating, a narrower bar of narrower slots: the same" to {
                handwritingSlot(null, fromEnd = 2, aligned = true) {
                    prefs.setStyle(KeyboardStyle.FLOATING)
                    AppPrefs.getInstance().internal.run {
                        prefs.set(floatingKeyboardX, floatingKeyboardX.defaultValue)
                        prefs.set(floatingKeyboardY, floatingKeyboardY.defaultValue)
                    }
                }
            },
        )
    }

    // a toolbar button after 手写 is the toolbar's on the candidate bar too: its tap, its state
    @Test
    @Uat("HW-54")
    fun theToolbarsButtonsAfterHandwritingWorkFromTheCandidateBar() {
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "undo,redo,|,emoji,handwriting,habits,hide")
        prefs.set(AppPrefs.getInstance().internal.useHabits, true)
        start()
        h.relayout()
        val idle = h.box(h.described(h.service.getString(R.string.learning_habits_off)))
        candidateBar()
        val habits = h.described(h.service.getString(R.string.learning_habits_off))
        assertEquals("in the toolbar's slot", idle, h.box(habits))
        h.tap(habits)
        h.idle()
        h.relayout()
        assertFalse("tapped as the toolbar's", AppPrefs.getInstance().internal.useHabits.getValue())
        assertEquals("its state shown", idle, h.box(h.described(h.service.getString(R.string.learning_habits_on))))
    }

    // greyed where it does not write, as on the toolbar, and its slot kept as it is turned off: the × never moves
    @Test
    @Uat("HW-54")
    fun theCandidateBarsHandwritingKeepsItsSlot() {
        start()
        candidateBar(predicting = true)
        val written = barBox(R.id.candidate_handwriting_btn)
        val cross = barBox(R.id.drop_predictions_btn)
        val button = h.inputView.findViewById<ToolButton>(R.id.candidate_handwriting_btn)
        assertRows(
            "English: greyed in its place, its tap saying why" to {
                h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
                candidateBar(predicting = true)
                assertTrue(h.shown(button))
                assertEquals(0.38f, button.alpha, 0.01f)
                assertEquals(written, barBox(R.id.candidate_handwriting_btn))
                assertEquals(cross, barBox(R.id.drop_predictions_btn))
                button.performClick()
                h.idle()
                assertTrue("still on", AppPrefs.getInstance().internal.handwritingOpen.getValue())
                h.emit(HostEvent.InputMethodChanged(KeyboardHarness.PINYIN))
                candidateBar(predicting = true)
                assertEquals(1f, button.alpha, 0.01f)
            },
            "turned off here: gone from sight, its slot kept while the words show" to {
                button.performClick()
                h.idle()
                h.relayout()
                assertFalse(AppPrefs.getInstance().internal.handwritingOpen.getValue())
                assertFalse(h.shown(button))
                assertEquals(cross, barBox(R.id.drop_predictions_btn))
            },
            "another field, the words still shown: no slot for it" to {
                candidateBar(predicting = true)
                assertEquals(View.INVISIBLE, button.visibility)
                h.restart()
                candidateBar(predicting = true)
                assertEquals(View.GONE, button.visibility)
                assertEquals(barBox(R.id.expand_candidate_btn).left, barBox(R.id.drop_predictions_btn).right)
                AppPrefs.getInstance().internal.handwritingOpen.setValue(true)
                h.idle()
                candidateBar(predicting = true)
                button.performClick()
                h.idle()
                h.relayout()
                assertEquals("turned off again, its slot kept", View.INVISIBLE, button.visibility)
            },
            "the words gone, then typed again: no slot for it, the × just before ⌄" to {
                candidateBar(words = 0)
                candidateBar(predicting = true)
                assertEquals(View.GONE, button.visibility)
                assertEquals(barBox(R.id.expand_candidate_btn).left, barBox(R.id.drop_predictions_btn).right)
            },
        )
    }
}
