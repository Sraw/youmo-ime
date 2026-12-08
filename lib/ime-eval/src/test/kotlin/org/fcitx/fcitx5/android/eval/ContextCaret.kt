/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.fcitx.fcitx5.android.input.editing.InputEditor

/**
 * The oracle of the Rust board crate's `ContextCaret` (lib/engine-rs/board/src/context.rs), which only iOS uses: the
 * session's writes into a field seen only around its cursor, as the edits that take what the field showed to them.
 */
class ContextCaret(private val cutShort: Boolean) : InputEditor {
    data class Context(val before: String, val selected: String, val after: String)

    sealed interface Edit {
        data class Move(val by: Int) : Edit
        data class Delete(val gone: String) : Edit
        data class Insert(val text: String) : Edit
        data class Mark(val text: String, val cursor: Int) : Edit
        data object Unmark : Edit
    }

    private class Shown(val text: String = "", var start: Int = 0, var end: Int = 0, var marked: Pair<Int, Int>? = null) {
        fun context() = Context(text.substring(0, start), text.substring(start, end), text.substring(end))
    }

    private val model = FakeEditor("", 0, true)
    private var shown = Shown()
    private var batch = 0
    private val edits = ArrayList<Edit>()

    override val isAvailable get() = true

    fun shown(): Context = shown.context()

    fun takeEdits(): List<Edit> = edits.toList().also { edits.clear() }

    fun observed(seen: Context): IntArray {
        val was = shown.context()
        fun cut(was: String, seen: String, fits: Boolean) = was == seen || (cutShort && seen.isNotEmpty() && fits)
        val same = cut(was.before, seen.before, was.before.endsWith(seen.before)) &&
            cut(was.after, seen.after, was.after.startsWith(seen.after)) && was.selected == seen.selected
        if (!same) {
            val text = seen.before + seen.selected + seen.after
            val start = seen.before.length
            val end = start + seen.selected.length
            model.appSetsText(text)
            model.reportSelection(start, end)
            shown = Shown(text, start, end)
        }
        return intArrayOf(model.selectionStart, model.selectionEnd, model.composingStart, model.composingEnd)
    }

    private fun without(text: String, span: Pair<Int, Int>?) =
        if (span == null) text else text.substring(0, span.first) + text.substring(span.second)

    @Suppress("CyclomaticComplexMethod", "ComplexCondition", "LongMethod", "ReturnCount")
    private fun flush() {
        if (batch > 0) return
        model.calls.clear()
        val text = model.text
        val focus = model.selectionEnd
        val a = minOf(model.selectionStart, focus)
        val b = maxOf(model.selectionStart, focus)
        val cs = model.composingStart
        val ce = model.composingEnd
        val mark = if (cs >= 0 && a == b && cs <= a && b <= ce) cs to ce else null
        val target = without(text, mark)
        val f = shown
        val marked = f.marked
        if (marked != null && mark != null && marked.first == cs && without(f.text, marked) == target) {
            if (f.text != text || f.start != a) edits += Edit.Mark(text.substring(cs, ce), a - cs)
            shown = Shown(text, a, a, mark)
            return
        }
        if (marked != null) {
            f.marked = null
            edits += Edit.Unmark
        }
        val old = f.text
        val longest = minOf(old.length, target.length)
        var prefix = 0
        while (prefix < longest && old[prefix] == target[prefix]) prefix++
        prefix = minOf(prefix, f.end)
        var suffix = 0
        while (suffix < longest - prefix && old[old.length - 1 - suffix] == target[target.length - 1 - suffix]) suffix++
        val to = old.length - suffix
        val new = target.substring(prefix, target.length - suffix)
        if (prefix < to || new.isNotEmpty()) {
            if (!(f.start == prefix && f.end == to)) edits += Edit.Move(to - f.end)
            if (prefix < to) edits += Edit.Delete(old.substring(prefix, to))
            if (new.isNotEmpty()) edits += Edit.Insert(new)
            val caret = prefix + new.length
            shown = Shown(target, caret, caret)
        }
        val g = shown
        val caret = mark?.first ?: focus
        val kept = mark == null && g.start == a && g.end == b
        if (!kept && (g.start != g.end || g.end != caret)) {
            edits += Edit.Move(caret - g.end)
            g.start = caret
            g.end = caret
            if (mark == null) model.reportSelection(caret, caret)
        }
        if (mark != null) {
            edits += Edit.Mark(text.substring(cs, ce), a - cs)
            shown = Shown(text, a, a, mark)
        }
    }

    override fun commitText(text: String, newCursorPosition: Int): Boolean =
        model.commitText(text, newCursorPosition).also { flush() }

    override fun setComposingText(text: CharSequence, newCursorPosition: Int) {
        model.setComposingText(text, newCursorPosition)
        flush()
    }

    override fun setSelection(start: Int, end: Int) {
        model.setSelection(start, end)
        flush()
    }

    override fun finishComposingText() {
        model.finishComposingText()
        flush()
    }

    override fun setComposingRegion(start: Int, end: Int) {
        model.setComposingRegion(start, end)
        flush()
    }

    override fun textBeforeCursor(length: Int): CharSequence? = model.textBeforeCursor(length)

    override fun textAfterCursor(length: Int): CharSequence? = model.textAfterCursor(length)

    override fun deleteSurroundingText(before: Int, after: Int, inCodePoints: Boolean) {
        model.deleteSurroundingText(before, after, inCodePoints)
        flush()
    }

    override fun batchEdit(block: () -> Unit) {
        beginBatch()
        try {
            block()
        } finally {
            endBatch()
        }
    }

    override fun beginBatch() {
        batch++
    }

    override fun endBatch() {
        batch--
        flush()
    }
}
