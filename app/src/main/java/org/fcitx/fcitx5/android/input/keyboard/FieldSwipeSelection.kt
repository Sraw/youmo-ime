/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.os.SystemClock
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.engine.rs.RustSwipeSelection
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.MainWake
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.shortcut.ClearedText

/** 滑选 and backspace's swipe in the field: [RustSwipeSelection]'s steps put in it, and taken back or deleted as they end. */
class FieldSwipeSelection(private val editor: Editor) {

    /** The field typed in, as the service has it. */
    interface Editor {
        val startedField: EditorInfo?
        fun sameField(said: EditorInfo?, now: EditorInfo?): Boolean

        /** As the editor last reported it, and as expected once all that is written is. */
        val reportedSelection: CursorRange
        val currentInputSelection: CursorRange
        val selectionSettled: Boolean
        fun whenSelectionSettled(timeoutMs: Long, block: () -> Unit)

        /** Told a report that was not expected. */
        var unpredictedSelection: ((CursorRange) -> Unit)?
        fun readForSwipeSelect(): ClearedText.Read?
        fun select(start: Int, end: Int)
        fun extendLine(line: SpaceCursor.Line, anchor: Int, head: Int, anchored: Boolean): Boolean
        fun forgetSelection(range: CursorRange)
        fun deleteSelection()

        /** The engine's code and what it knows it committed, forgotten. */
        fun dropTyped()
    }

    private val steps = RustSwipeSelection()

    private fun select(range: CursorRange) {
        lineReversed = false
        editor.select(range.start, range.end)
    }

    // a line left the free end on the left: the selection runs from the anchor to it, not in order
    private var lineReversed = false

    // the same field restarted (restartInput after a commit) is the same: only its EditorInfo is new
    private var field: EditorInfo? = null

    private fun inField() = editor.sameField(field, editor.startedField)

    // backspace's swipe selects as 滑选 does: one under way, its field (restarted, another), its touch, whether that
    // began, whether lifted to delete
    private var backHeld = false
    private var backField: EditorInfo? = null
    private var backTouch = 0
    private var backBegun = false
    private var backDeletes = false

    /** 滑选's finger is down, what is typed still to go in: its steps are kept till [begin] of the touch returned. */
    fun reached(): Int {
        end()
        field = editor.startedField
        return steps.reached()
    }

    fun move(by: Int, lines: List<SpaceCursor.Line>) = if (inField()) extend(by, lines) else end()

    /** Lifted; one backspace's swipe took over from goes on with that. */
    fun lift() {
        if (!backHeld) end(lifted = true)
    }

    fun backspace(by: Int, lines: List<SpaceCursor.Line>) {
        if (!backHeld) {
            end()
            backHeld = true
            field = editor.startedField
            backField = editor.startedField
            backTouch = steps.reached(back = true)
            backBegun = false
            begin(backTouch)
        }
        if (inField()) extend(by, lines)
    }

    /** What backspace's swipe selected goes; one another key ended (a second finger), what is selected now. */
    fun backspaceLifted() {
        if (!backHeld) return deleteSelected()
        backHeld = false
        backDeletes = true
        end(lifted = true)
    }

    // a selection past the field's known end that the editor never took is no longer predicted
    fun end(lifted: Boolean = false) {
        val reported = editor.reportedSelection
        val settled = editor.selectionSettled
        val untaken = if (lifted) steps.end(reported, settled) else steps.cancel(reported, settled)
        if (steps.awaitingLines) linesAfterTouch()
        if (!lifted) backHeld = false
        if (inField()) {
            untaken?.let(editor::forgetSelection)
            // put in order, as any other is (a line past the anchor left it in order already)
            val reversed = lineReversed && steps.headAt < steps.anchorAt
            if (untaken == null && reversed && !steps.lining) select(CursorRange(steps.headAt, steps.anchorAt))
        }
        // another action first: what it selected goes now, before that acts; nothing where it never began
        if (backDeletes) if (lifted) deleteWhenSelected() else if (backBegun) deleteBack() else backDeletes = false
    }

    // lines still landing or its steps not begun yet: deleted once they are
    private fun deleteWhenSelected() {
        if (backBegun && !steps.awaitingLines) deleteBack()
    }

    // what the swipe selected, whatever the editor reports now (a line it moved past the cursor)
    private fun deleteBack() {
        backDeletes = false
        if (editor.startedField !== backField) return
        val (head, anchor) = steps.headAt to steps.anchorAt
        if (head >= anchor) return
        select(CursorRange(head, anchor))
        deleteSelected()
    }

    // the engine first forgets what it committed, maybe deleted with the selection: the cursor reports of both are
    // predicted and bring no Context
    private fun deleteSelected() {
        editor.dropTyped()
        editor.deleteSelection()
    }

    private fun extend(by: Int, lines: List<SpaceCursor.Line>) {
        val range = if (by != 0) steps.move(by, editor.reportedSelection, editor.selectionSettled) else null
        // a step past the end the editor ignored: no longer predicted
        steps.untaken?.let(editor::forgetSelection)
        range?.let(::select)
        // the editor moves the free end, the anchor kept
        lines.forEach { line ->
            if (!steps.lineable(down = line == SpaceCursor.Line.Down)) return@forEach
            // lines already on their way left it so: set again from the unmoved free end, it would undo them
            val anchored = steps.lining
            if (steps.headAt < steps.anchorAt) lineReversed = true
            if (editor.extendLine(line, steps.anchorAt, steps.headAt, anchored)) {
                steps.lineSent()
                awaitLines()
            }
        }
    }

    private val linesWake = MainWake({ steps.linesWakeAt }, ::linesTick)

    // each unpredicted report is a line landing; none a while on (an editor ignoring shift+arrow), the
    // waiting steps go on, a later report still where the free end is
    private fun awaitLines() {
        editor.unpredictedSelection = { reported ->
            if (inField()) {
                val range = steps.lineLanded(reported, editor::readForSwipeSelect)
                if (range != null) select(range) else lineReversed = steps.headAt < steps.anchorAt
            }
            if (!steps.awaitingLines) linesDone()
        }
        steps.linesWait(SystemClock.uptimeMillis(), touchEnded = false)
        linesWake.rewake()
    }

    // waited a while more, then a report is the editor's own, not a line to set in order
    private fun linesAfterTouch() {
        steps.linesWait(SystemClock.uptimeMillis(), touchEnded = true)
        linesWake.rewake()
    }

    private fun linesTick(now: Long) {
        val touchEnded = steps.linesTimedOut(now) ?: return
        if (inField()) steps.linesUnreported()?.let(::select)
        if (touchEnded) steps.linesForgotten()
        if (touchEnded || !steps.awaitingLines) linesDone()
    }

    private fun linesDone() {
        editor.unpredictedSelection = null
        steps.linesWaitDone()
        linesWake.rewake()
        if (backDeletes) deleteWhenSelected()
    }

    // below Android 12 the field's read has only the tracked place, true once all predicted is reported.
    // Not reported a while on, begun by UTF-16 units
    fun begin(touch: Int) = editor.whenSelectionSettled(SETTLE_MS) {
        if (inField()) {
            steps.begin(touch, editor.currentInputSelection, editor.readForSwipeSelect())?.let(::select)
        }
        if (touch == backTouch) {
            backBegun = true
            if (backDeletes) deleteWhenSelected()
        }
    }

    private companion object {
        // at most, for the editor's report of what was committed first
        const val SETTLE_MS = 200L
    }
}

internal class ServiceEditor(private val service: FcitxInputMethodService) : FieldSwipeSelection.Editor {
    override val startedField get() = service.startedField
    override fun sameField(said: EditorInfo?, now: EditorInfo?) = service.sameField(said, now)
    override val reportedSelection get() = service.reportedSelection
    override val currentInputSelection get() = service.currentInputSelection
    override val selectionSettled get() = service.selectionSettled
    override fun whenSelectionSettled(timeoutMs: Long, block: () -> Unit) = service.whenSelectionSettled(timeoutMs, block)
    override var unpredictedSelection by service::unpredictedSelection
    override fun readForSwipeSelect() = service.readForSwipeSelect()
    override fun select(start: Int, end: Int) = service.select(start, end)
    override fun extendLine(line: SpaceCursor.Line, anchor: Int, head: Int, anchored: Boolean) = service.extendLine(line, anchor, head, anchored)
    override fun forgetSelection(range: CursorRange) = service.forgetSelection(range)
    override fun deleteSelection() = service.deleteSelection()
    override fun dropTyped() = service.dropTyped()
}
