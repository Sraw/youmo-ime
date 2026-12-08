/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.host.HostCore
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.fcitx.fcitx5.android.input.editing.WatchedEditor
import org.fcitx.fcitx5.android.input.keyboard.BackspaceSwipeBehavior
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutCommands
import org.fcitx.fcitx5.android.input.keyboard.SwipeSelection
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SelectToEdge
import org.junit.Test
import java.text.BreakIterator
import java.util.GregorianCalendar

/**
 * The Rust board crate's golden files for what a swipe or a shortcut does to the field: 滑选 with the editor's reports
 * late, lost or of another's making, 复制 to 恢复 and the runs of deletions put back, on X4b's [FakeEditor].
 * contract: read by lib/engine-rs/board/tests/edit_shortcut_parity.rs, which has the same field and answers.
 */
class EditShortcutParityTest : KeyParity(SEED) {
    @Test
    fun kotlinEditShortcutsAsTheGoldenFilesSay() {
        check("swipe-selection", { listOf(selectionLine(), if (began) text(8) else "") }, ::selection, cases = 9000)
        check("backspace-swipe", { listOf(pick(listOf("down", "move true", "move false", "move false", "up -1", "up 0", "up 1"))) }, ::backspace, cases = 300)
        check("edit-plan", ::planCase, ::plan, cases = 2500)
        line = 0
        val written = WRITTEN.flatMap { (text, limit, lines) -> listOf(listOf("new 0 0 1 1 1 1 1 0 0 1 0 1 1 $limit", text)) + lines.map { listOf(it, "") } }.iterator()
        check("shortcut-commands", { if (written.hasNext()) written.next() else commandCase() }, ::command, cases = 12_000)
    }

    private fun commandCase() = listOf(commandLine(), if (!began) "" else if (random.nextBoolean()) text(9) else pick(REPEATED).repeat(random.nextInt(2, 14)))

    private fun text(most: Int) = List(random.nextInt(most + 1)) { pick(CHARACTERS) }.joinToString("")

    private var began = false
    private var line = 0

    private fun selectionLine(): String {
        began = line++ % 50 == 0
        if (began) {
            script.clear()
            return "new ${random.nextInt(9)} ${pick(listOf(0, 2, 5, 500))} ${random.nextInt(3)}"
        }
        if (random.nextInt(12) == 0) return selectionAct()
        // a touch at a time: what it moves before the host answers, then on, its lift, and some reports after
        if (script.isEmpty()) {
            script += "reach"
            repeat(random.nextInt(2)) { script += "move ${pick(STEPS)}" }
            script += "begin ${pick(listOf("now", "now", "now", "late", "stale"))}"
            repeat(random.nextInt(12)) { script += selectionAct() }
            script += pick(listOf("end", "end", "cancel"))
            repeat(random.nextInt(4)) { script += "report" }
        }
        return script.removeFirst()
    }

    private val script = ArrayDeque<String>()

    private fun selectionAct() = when (random.nextInt(16)) {
        in 0..6 -> "move ${pick(STEPS)}"
        7, 8 -> "line ${pick(listOf(-1, 1))} ${random.nextInt(5) > 0}"
        in 9..12 -> "report"
        13 -> pick(listOf("tap ${random.nextInt(9)}", "unknown", "report", "report"))
        14 -> pick(listOf("wait true", "wait false", "done", "forget"))
        else -> "timeout ${pick(listOf(299, 300))}"
    }

    /** The field as the editor has it, and its selections on their way to the keyboard. */
    private var field = ""
    private var editor = 0 to 0
    private var reported = 0 to 0
    private val reports = ArrayDeque<Pair<Int, Int>>()
    private var select = SwipeSelection()
    private val graphemes = SwipeSelection::class.java.getDeclaredField("graphemes").apply { isAccessible = true }
    private var touch = 0
    private var limit = 0
    private var atKnown = 0

    private fun set(range: CursorRange?) {
        // past its end an editor ignores it
        if (range != null && range.end <= field.length) told(range.start to range.end)
    }

    private fun told(selection: Pair<Int, Int>) {
        editor = selection
        reports += selection
    }

    private fun range(p: Pair<Int, Int>) = CursorRange(p.first, p.second)

    private fun around(): EditPlan.Field? {
        val (start, end) = editor
        if (limit == 0 || start < 0) return null
        return EditPlan.Field(field.substring(0, start).takeLast(limit), field.substring(start, end), field.substring(end).take(limit))
    }

    private fun said(r: CursorRange?) = r?.let { "${it.start},${it.end}" }

    private fun selection(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        fun n(i: Int) = op[i].toInt()
        // Java 21's has nothing preceding the end it last moved to; Android's ICU and Rust have
        (graphemes.get(select) as BreakIterator).first()
        var answer: CursorRange? = null
        var more = ""
        when (op[0]) {
            "new" -> {
                field = f[1]
                select = SwipeSelection()
                touch = 0
                reports.clear()
                told(minOf(n(1), field.length).let { it to it })
                reported = reports.removeFirst()
                limit = n(2)
                atKnown = n(3)
            }
            "reach" -> touch = select.reached()
            "begin" -> {
                val at = if (atKnown == 0) -1 else editor.first
                answer = select.begin(if (op[1] == "stale") touch - 1 else touch, range(if (op[1] == "late") reported else editor), around(), at)
                set(answer)
            }
            "move" -> {
                answer = select.move(n(1), range(reported), reports.isEmpty())
                set(answer)
            }
            "report" -> reports.removeFirstOrNull()?.let {
                reported = it
                if (select.awaitingLines) {
                    answer = select.lineLanded(range(it)) {
                        more = "read"
                        if (atKnown == 2) null else around() to (if (atKnown == 0) -1 else editor.first)
                    }
                    set(answer)
                }
            }
            "end" -> answer = select.end(range(reported), reports.isEmpty())
            "cancel" -> answer = select.cancel(range(reported), reports.isEmpty())
            "timeout" -> {
                more = "${select.linesTimedOut(1000L + n(1))}"
                answer = select.linesUnreported()
                set(answer)
            }
            else -> noAnswer(op)
        }
        return listOf(
            said(answer), more, said(select.untaken), select.anchorAt, select.headAt, "${select.lineable} ${select.lining} ${select.awaitingLines}",
            select.linesWakeAt == SwipeSelection.NEVER, "$editor",
        )
    }

    // the editor's own line, or one it ignores
    private fun line(way: Int, taken: Boolean) {
        if (!select.lineable) return
        select.lineSent()
        val head = if (way < 0) field.lastIndexOf('\n', select.headAt - 1) else field.indexOf('\n', select.headAt) + 1
        if (taken && head >= 0) told(minOf(head, select.anchorAt) to maxOf(head, select.anchorAt))
    }

    private fun noAnswer(op: List<String>) = when (op[0]) {
        "line" -> line(op[1].toInt(), op[2] == "true")
        "tap" -> told(minOf(op[1].toInt(), field.length).let { it to it })
        "unknown" -> told(-1 to -1)
        "wait" -> select.linesWait(1000, op[1] == "true")
        "done" -> select.linesWaitDone()
        else -> select.linesForgotten()
    }

    private val swipe = BackspaceSwipeBehavior()

    private fun backspace(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val effect = when (op[0]) {
            "down" -> swipe.onTouchDown().let { "" }
            "move" -> swipe.onMove(op[1] == "true") == BackspaceSwipeBehavior.MoveEffect.ExtendSelection
            else -> swipe.onRelease(op[1].toInt())
        }
        return listOf(effect, swipe.state)
    }

    private fun planCase() = List(3) { if (random.nextInt(3) == 0) "" else text(4) } +
        listOf(random.nextInt(-1, 7), random.nextInt(-1, 7).takeIf { random.nextInt(3) == 0 } ?: -9, pick(listOf(3, 5, 99)), random.nextInt(6)).map { "$it" } +
        List(2) { "${random.nextInt(6) > 0}" } + "${random.nextInt(-1, 5)}"

    private fun said(s: EditPlan.Step) = when (s) {
        is EditPlan.Step.ContextMenu -> "${s.action}"
        is EditPlan.Step.Select -> "select ${s.start} ${s.end}"
        is EditPlan.Step.Replace -> "replace ${s.text}"
        is EditPlan.Step.Delete -> "delete ${s.before} ${s.after}"
    }

    private fun said(steps: List<EditPlan.Step>) = steps.joinToString(", ", transform = ::said)

    private fun plan(f: List<String>): List<Any?> {
        val field = EditPlan.Field(f[0], f[1], f[2])
        val start = f[3].toInt()
        val end = f[4].toInt().takeIf { it != -9 } ?: start
        val c = EditPlan.clear(field, start, end, f[5].toInt(), f[6] == "0", f[7] == "true", f[8] == "true")
        return listOf(
            said(c.steps), c.cleared?.let { "${it.left.before}|${it.left.selected}|${it.left.after} ${said(it.restore)} ${it.whole} ${it.cursorBefore}" },
            c.cleared?.let { said(it.restoreAt(f[9].toInt())) }, c.cleared?.let { "${it.leaves(it.left)} ${it.leaves(field)} ${it.leaves(EditPlan.Field("", "", f[2]))}" },
            EditPlan.nothingToTake(start, end, field, f[6] == "1"), EditPlan.nothingToTake(start, end, null), said(EditPlan.copy(start, end)), said(EditPlan.cut(start, end)),
            SelectToEdge.collapseAt(start, end, true), SelectToEdge.collapseAt(start, end, false),
        )
    }

    /** Runs of deletions, a tap or a selection between, put back one by one. */
    private fun deletions() {
        val taps = random.nextInt(3)
        repeat(pick(listOf(2, 4, 20))) {
            script += "delete ${pick(DELETES)}"
            if (taps > 0) script += pick(listOf("moved", "moved", "delete cluster", if (taps == 1) "moved" else "select ${random.nextInt(7)} ${random.nextInt(7)}"))
        }
        repeat(random.nextInt(20)) { script += "run restore" }
    }

    private fun flags(): String {
        fun flag(often: Int) = if (random.nextInt(often) > 0) 1 else 0
        return listOf(flag(12), flag(9), flag(9), flag(9), 1 - flag(9), 1 - flag(9), flag(2), 1 - flag(9), flag(2), flag(9), pick(listOf(3, 5, 10, 10_000, 10_000, 10_000))).joinToString(" ")
    }

    private fun commandLine(): String {
        began = line++ % 80 == 0
        val flags = flags()
        if (began) script.clear()
        if (began) return "new ${random.nextInt(10)} ${random.nextInt(2)} ${pick(listOf(1, 1, 1, 1, 1, 1, 1, 1, 400, 3000))} $flags"
        if (script.isEmpty() && random.nextInt(8) == 0) deletions()
        if (random.nextInt(12) > 0) script.removeFirstOrNull()?.let { return it }
        return when (random.nextInt(24)) {
            0 -> "set $flags"
            22, 23 -> "app ${pick(listOf("z", "a"))}"
            1, 2 -> "run ${pick(KeyCommand.entries).key}"
            in 3..5 -> "run ${pick(EDITS).key}"
            6, 7 -> "run restore"
            8 -> "text ${pick(listOf("false hi", "true \$no", "true \$minute", "false \$no"))}"
            9 -> "typed ${pick(listOf("kept", "kept", "lost", "moved"))}"
            in 10..15 -> "delete ${pick(DELETES)}"
            16 -> "type ${pick(listOf("x", "a", "b́"))}"
            17, 18 -> "select ${random.nextInt(7)} ${random.nextInt(7)}"
            19 -> pick(listOf("moved", "edited", "forget"))
            20 -> "field ${random.nextInt(2)}"
            else -> "undo"
        }
    }

    private val told = mutableListOf<String>()
    private var cleared = ClearedText()
    private var inner = FakeEditor()
    private var watched = WatchedEditor(inner) {}
    private val fields = listOf(Any(), Any())
    private var on = 0
    private var set = emptyList<Int>()
    private var undo: (() -> Unit)? = null

    private val start get() = minOf(inner.selectionStart, inner.selectionEnd)
    private val end get() = maxOf(inner.selectionStart, inner.selectionEnd)

    private val port = object : KeyShortcutCommands.Port {
        override val field get() = fields[on].takeIf { set[9] == 1 }
        override val selection get() = if (set[8] == 1) CursorRange(start, end) else minOf(start + 1, inner.text.length).let { CursorRange(it, it) }
        override val editor get() = watched
        override val connected get() = set[0] == 1
        override fun textBefore(limit: Int) = inner.text.substring(0, start).takeLast(minOf(limit, set[10])).takeIf { set[1] == 1 }
        override fun textAfter(limit: Int) = inner.text.substring(end).take(minOf(limit, set[10])).takeIf { set[2] == 1 }
        override fun selectedText() = inner.text.substring(start, end).takeIf { set[3] == 1 }
        override val rawKeys get() = set[4] == 1
        override val sensitive get() = set[5] == 1
        override val copySaid get() = set[6] == 1
        override val typing get() = set[7] == 1
        override fun say(said: KeyShortcutCommands.Said, undo: (() -> Unit)?) {
            told += "say $said ${undo != null}"
            this@EditShortcutParityTest.undo = undo
        }
        override fun commit(text: String) {
            told += "commit $text"
            watched.commitText(text, 1)
        }
        override fun quiet(on: Boolean) = watched.quiet(on)
        override fun changedPastSession() {
            told += "past"
        }
        override fun menu(action: EditPlan.Menu) {
            told += "menu $action"
            watched.changing()
            when (action) {
                EditPlan.Menu.SelectAll -> inner.setSelection(0, inner.text.length)
                EditPlan.Menu.Copy -> {}
                EditPlan.Menu.Cut -> inner.commitText("", 1)
            }
        }
        override fun fieldEdge(start: Boolean, shift: Boolean) {
            told += "edge $start $shift"
        }
        override fun retype(typed: HostCore.Retyping, failed: () -> Unit) {
            told += "retype ${typed.im}"
        }
        override fun pass(command: KeyCommand) {
            told += "pass ${command.key}"
        }
    }

    private fun command(f: List<String>): List<Any?> {
        told.clear()
        val op = f[0].split(' ')
        val commands = KeyShortcutCommands(cleared, { GregorianCalendar(2026, 11, 8, 9, 5, 7) }, port)
        when (op[0]) {
            "new" -> {
                val text = f[1].repeat(op[3].toInt())
                inner = FakeEditor(text, text.length - minOf(op[1].toInt() / 5, text.length))
                cleared = ClearedText()
                // told of no edit, the runs before are put back too
                val tells = op[2] == "1"
                watched = WatchedEditor(inner) { if (tells) cleared.edited() }
                undo = null
                on = 0
                set = op.drop(4).map(String::toInt)
            }
            "set" -> set = op.drop(1).map(String::toInt)
            "run" -> commands.run(KeyShortcut.Command(KeyCommand.entries.first { it.key == op[1] }))
            "text" -> commands.run(KeyShortcut.Text(op[2], variables = op[1] == "true"))
            "typed" -> commands.clear(HostCore.Retyping("im", if (op[1] == "lost") null else emptyList()), if (op[1] == "moved") fields[1 - on] else port.field)
            "delete" -> delete(op[1])
            "app" -> inner.appReplace(inner.text.length, inner.text.length, op[1])
            "type" -> watched.commitText(op[1], 1)
            "select" -> inner.setSelection(minOf(op[1].toInt(), inner.text.length), minOf(op[2].toInt(), inner.text.length))
            "moved" -> cleared.moved()
            "edited" -> cleared.edited()
            "forget" -> cleared.forget()
            "field" -> on = op[1].toInt()
            else -> undo?.invoke()
        }
        val text = inner.text
        return told + listOf(if (text.length > 60) "${text.length} ${esc(text.takeLast(20))} ${text.hashCode()}" else esc(text), "$start $end")
    }

    // half a pair has no UTF-8
    private fun esc(text: String) = text.map { if (it.isSurrogate()) "<%04X>".format(it.code) else "$it" }.joinToString("")

    // as the service tells a Backspace, then the editor's own idea of a character
    private fun delete(unit: String) {
        val selection = start != end
        cleared.deleting(fields[on], selection) { before, after ->
            told += "read $before $after"
            val cut = minOf(before, set[10])
            val read = EditPlan.Field(inner.text.substring(0, start).takeLast(cut), inner.text.substring(start, end), inner.text.substring(end).take(after))
            if (set[0] == 1) ClearedText.Read(read, if (set[6] == 1) start else -1) else null
        }
        if (selection) {
            inner.commitText("", 1)
            return
        }
        val before = inner.text.substring(0, start)
        val n = when {
            before.isEmpty() || unit == "none" -> 0
            unit == "cp" -> before.length - before.offsetByCodePoints(before.length, -1)
            else -> before.length - BreakIterator.getCharacterInstance().apply { setText(before) }.preceding(before.length)
        }
        inner.deleteSurroundingText(n, 0, false)
    }

    private companion object {
        const val SEED = 20261214
        val CHARACTERS = listOf("a", "a", "a", "b", "你", "\n", "é", "😀", "👨‍👩‍👧", "🇨🇳", "‍", "́", "\r\n")
        val DELETES = listOf("cp", "cp", "cluster", "cluster", "cluster", "none")
        val STEPS = listOf(-3, -2, -1, -1, 0, 1, 1, 1, 2, 4)

        // ends of a short read that fit a deletion in several places
        val REPEATED = listOf("a", "ab", "\u0301", "e\u0301", "\uD83D\uDE00", "\uD83D\uDC68\u200D", "\uD83C\uDDE8", "a\uD83D\uDE00")

        // a text, how much of it a read gives, and what is done: what chance rarely comes to
        val WRITTEN = listOf(
            // more runs than are kept
            Triple("abcdefghijklmnopqrstuvwxyz", 10_000, List(36) { if (it % 2 == 0) "delete cp" else "moved" } + List(18) { "run restore" }),
            // two selections within a run
            Triple("abcdefgh", 10_000, listOf("delete cp", "select 5 7", "delete cp", "delete cp", "select 2 4", "delete cp", "delete cp", "run restore")),
            // a run given up at a selection, though the field comes to fit it after
            Triple("abcde", 10_000, listOf("delete none", "delete none", "select 4 5", "delete cp", "run restore", "select 3 5", "run cut", "run restore")),
            // something selected where the run fits
            Triple("abc", 10_000, listOf("delete cp", "delete none", "select 1 2", "run restore")),
            // a short read: several ends fit; an end of fewer code points than presses does not
            Triple("\u0301".repeat(8), 5, listOf("delete cp", "run restore")),
            Triple("\uD83D\uDE00".repeat(6), 6, listOf("delete cp", "delete cp", "run restore")),
        )
        val EDITS = listOf(KeyCommand.Clear, KeyCommand.Clear, KeyCommand.Copy, KeyCommand.Cut, KeyCommand.SelectToStart, KeyCommand.SelectToEnd)
    }
}
