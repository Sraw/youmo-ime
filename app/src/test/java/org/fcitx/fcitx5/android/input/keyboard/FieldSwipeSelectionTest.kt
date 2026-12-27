/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.os.Looper
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class FieldSwipeSelectionTest {

    /** One that takes what it is told at once; a line is sent and lands when the test says. */
    private class Field(val text: String, at: Int) : FieldSwipeSelection.Editor {
        override var startedField: EditorInfo? = EditorInfo()
        override var currentInputSelection = CursorRange(at, at)
        override val reportedSelection get() = currentInputSelection
        override val selectionSettled = true
        override var unpredictedSelection: ((CursorRange) -> Unit)? = null
        val did = mutableListOf<String>()
        var waiting: (() -> Unit)? = null
        var slow = false

        override fun sameField(said: EditorInfo?, now: EditorInfo?) = said != null && said === now

        override fun whenSelectionSettled(timeoutMs: Long, block: () -> Unit) {
            if (slow) waiting = block else block()
        }

        override fun readForSwipeSelect() = currentInputSelection.let {
            ClearedText.Read(EditPlan.Field(text.substring(0, it.start), text.substring(it.start, it.end), text.substring(it.end)), it.start)
        }

        override fun select(start: Int, end: Int) {
            did += "$start..$end"
            currentInputSelection = CursorRange(start, end)
        }

        override fun extendLine(line: SpaceCursor.Line, anchor: Int, head: Int, anchored: Boolean): Boolean {
            did += "$line $anchor-$head"
            return true
        }

        override fun forgetSelection(range: CursorRange) {
            did += "forget ${range.start}..${range.end}"
        }

        override fun deleteSelection() {
            did += "delete"
        }

        override fun dropTyped() {
            did += "drop"
        }

        fun lands(start: Int, end: Int) {
            currentInputSelection = CursorRange(start, end)
            unpredictedSelection!!(currentInputSelection)
        }
    }

    private fun Field.did(vararg expected: String) {
        assertEquals(expected.toList(), did)
        did.clear()
    }

    private fun waitFor(ms: Long) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    @Test
    fun stepsSelectFromTheCursorAndStayAsLifted() {
        val field = Field("one two", 7)
        val swipe = FieldSwipeSelection(field)
        swipe.begin(swipe.reached())
        swipe.move(-1, emptyList())
        swipe.move(-2, emptyList())
        field.did("6..7", "4..7")
        swipe.lift()
        field.did()
    }

    @Test
    fun stepsBeforeItsBeginningAreKept() {
        val field = Field("one two", 7)
        val swipe = FieldSwipeSelection(field)
        val touch = swipe.reached()
        swipe.move(-3, emptyList())
        field.did()
        swipe.begin(touch)
        field.did("4..7")
    }

    @Test
    fun anotherFieldIsLeftAlone() {
        val field = Field("one two", 7)
        val swipe = FieldSwipeSelection(field)
        swipe.begin(swipe.reached())
        field.startedField = EditorInfo()
        swipe.move(-1, emptyList())
        swipe.lift()
        field.did()
    }

    @Test
    fun backspacesSwipeDeletesWhatItSelected() {
        val field = Field("one two", 7)
        val swipe = FieldSwipeSelection(field)
        swipe.backspace(-1, emptyList())
        swipe.backspace(-2, emptyList())
        // the finger's 滑选 lifted meanwhile ends nothing
        swipe.lift()
        swipe.backspaceLifted()
        field.did("6..7", "4..7", "4..7", "drop", "delete")
    }

    @Test
    fun liftedBeforeItBeganItIsDeletedOnceItHas() {
        val field = Field("one two", 7).apply { slow = true }
        val swipe = FieldSwipeSelection(field)
        swipe.backspace(-3, emptyList())
        swipe.backspaceLifted()
        field.did()
        field.waiting!!()
        field.did("4..7", "4..7", "drop", "delete")
    }

    @Test
    fun anotherKeyBeforeItBeganDeletesNothing() {
        val field = Field("one two", 7).apply { slow = true }
        val swipe = FieldSwipeSelection(field)
        swipe.backspace(-3, emptyList())
        swipe.backspaceLifted()
        swipe.end()
        field.waiting!!()
        assertEquals(emptyList<String>(), field.did.filter { it == "delete" })
    }

    @Test
    fun anotherKeyEndsTheSwipeAndItsLiftDeletesWhatIsSelected() {
        val field = Field("one two", 7)
        val swipe = FieldSwipeSelection(field)
        swipe.backspace(-1, emptyList())
        swipe.end()
        field.did("6..7")
        swipe.backspaceLifted()
        field.did("drop", "delete")
    }

    @Test
    fun aLineIsTheEditorsAndSetInOrderAtTheEnd() {
        val field = Field("one\ntwo\nsix", 11)
        val swipe = FieldSwipeSelection(field)
        swipe.begin(swipe.reached())
        swipe.move(-1, listOf(SpaceCursor.Line.Up))
        field.did("10..11", "Up 11-10")
        field.lands(6, 11)
        assertEquals("no more lines awaited", null, field.unpredictedSelection)
        swipe.lift()
        field.did("6..11")
    }

    @Test
    fun backspacesLineStillLandingIsWaitedForThenDeleted() {
        val field = Field("one\ntwo\nsix", 11)
        val swipe = FieldSwipeSelection(field)
        swipe.backspace(-1, listOf(SpaceCursor.Line.Up))
        swipe.backspaceLifted()
        field.did("10..11", "Up 11-10")
        field.lands(6, 11)
        field.did("6..11", "6..11", "drop", "delete")
    }

    @Test
    fun aLineTheEditorIgnoresIsGivenUp() {
        val field = Field("one\ntwo\nsix", 11)
        val swipe = FieldSwipeSelection(field)
        swipe.backspace(-1, listOf(SpaceCursor.Line.Up))
        swipe.backspaceLifted()
        field.did.clear()
        waitFor(2_000)
        field.did("10..11", "10..11", "drop", "delete")
        assertEquals(null, field.unpredictedSelection)
    }
}
