/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.host.Retyping
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.fcitx.fcitx5.android.input.editing.WatchedEditor
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutCommands
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Rule
import org.junit.Test
import java.util.GregorianCalendar
import kotlin.random.Random

/** edit_door.rs's doors: what steps on a field do and say. */
class RustShortcutCommandsTest {
    @get:Rule
    val t = Told()

    /** A field of the app's and what was done to it, each edit telling the clears as the service does. */
    private class World(text: String) : KeyShortcutCommands.Port {
        val told = mutableListOf<String>()
        val fields = listOf(Any(), Any())
        var on = 0
        var undo: (() -> Unit)? = null
        var gives = true
        var throws = false
        val inner = FakeEditor(text, text.length)
        private val watched = WatchedEditor(inner) { cleared.edited() }
        override val editor get() = watched
        val cleared = RustClearedText()
        val commands = RustShortcutCommands(cleared, { GregorianCalendar(2026, 11, 8, 9, 5, 7) }, this)

        val start get() = minOf(inner.selectionStart, inner.selectionEnd)
        val end get() = maxOf(inner.selectionStart, inner.selectionEnd)

        override val field: Any? get() = fields[on]
        override val selection get() = CursorRange(start, end)
        override var connected = true
        override fun textBefore(limit: Int) = inner.text.substring(0, start).takeLast(limit).also { told += "before $limit" }
        override fun textAfter(limit: Int) = inner.text.substring(end).take(limit).takeIf { gives }
        override fun selectedText() = inner.text.substring(start, end)
        override var rawKeys = false
        override var sensitive = false
        override var copySaid = false
        override var typing = false
        override fun say(said: KeyShortcutCommands.Said, undo: (() -> Unit)?) {
            told += "say $said ${undo != null}"
            this.undo = undo
        }
        override fun commit(text: String) {
            told += "commit $text"
            watched.commitText(text, 1)
        }
        override fun quiet(on: Boolean) {
            told += "quiet $on"
            watched.quiet(on)
        }
        override fun changedPastSession() {
            told += "past"
        }
        override fun menu(action: EditPlan.Menu) {
            check(!throws) { "thrown" }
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
        override fun retype(typed: Retyping, failed: () -> Unit) {
            told += "retype ${typed.im}"
            if (typed.im.length > 3) failed()
        }
        override fun pass(command: KeyCommand) {
            told += "pass ${command.key}"
        }

        fun delete(selection: Boolean) {
            cleared.deleting(fields[on], selection) { before, after ->
                told += "read $before $after"
                if (connected) ClearedText.Read(EditPlan.Field(inner.text.substring(0, start).takeLast(before), selectedText(), inner.text.substring(end).take(after)), start) else null
            }
            if (start != end) inner.commitText("", 1) else inner.deleteSurroundingText(1, 0, true)
        }

        fun state() = "${told.joinToString(";")} | ${inner.text} $start $end".also { told.clear() }
    }

    private fun settings(w: World, random: Random) {
        when (random.nextInt(6)) {
            0 -> w.connected = random.nextInt(4) > 0
            1 -> w.gives = random.nextInt(4) > 0
            2 -> w.rawKeys = random.nextInt(4) == 0
            3 -> w.sensitive = random.nextInt(4) == 0
            4 -> w.copySaid = random.nextBoolean()
            else -> w.typing = random.nextInt(4) == 0
        }
    }

    private fun step(w: World, random: Random) {
        when (random.nextInt(16)) {
            0 -> settings(w, random)
            1, 2 -> w.commands.run(KeyShortcut.Command(COMMANDS.random(random)))
            3, 4 -> w.commands.run(KeyShortcut.Command(KeyCommand.Clear))
            5, 6 -> w.commands.run(KeyShortcut.Command(KeyCommand.Restore))
            7 -> w.commands.run(KeyShortcut.Text(listOf("hi", "\$year\$hour", "\uD83D\uDE00").random(random), variables = random.nextBoolean()))
            8 -> w.commands.clear(
                Retyping(listOf("im", "other").random(random), random.nextInt(3) > 0),
                w.fields[if (random.nextInt(4) == 0) 1 - w.on else w.on],
            )
            in 9..11 -> w.delete(selection = w.start != w.end)
            12 -> List(2) { random.nextInt(w.inner.text.length + 1) }.sorted().let { (start, end) -> w.inner.setSelection(start, end) }
            13 -> listOf(w.cleared::moved, w.cleared::edited, w.cleared::forget).random(random)()
            14 -> w.on = random.nextInt(2)
            else -> w.undo?.invoke()
        }
    }

    @Test
    fun shortcutsAndClearsDoAndSayTheirSteps() {
        for (seed in 1..SEEDS) {
            val text = Random(seed).let { r -> List(r.nextInt(12)) { CHARACTERS.random(r) }.joinToString("") }
            val world = World(text)
            val random = Random(seed)
            repeat(STEPS) {
                step(world, random)
                t += world.state()
            }
        }
        // one new since the draws were recorded
        for (command in KeyCommand.entries - COMMANDS.toSet()) {
            val world = World("a中")
            world.commands.run(KeyShortcut.Command(command))
            t += "${command.key} ${world.state()}"
        }
    }

    @Test
    fun aCallbackThatThrowsLeavesNoBatchOpenNorTheEditsQuiet() {
        val w = World("abc").apply { throws = true }
        assertThrows(IllegalStateException::class.java) { w.commands.run(KeyShortcut.Command(KeyCommand.Copy)) }
        assertEquals("before 1;quiet true;past;quiet false | abc 3 3", w.state())
        w.throws = false
        w.commands.run(KeyShortcut.Command(KeyCommand.SelectAll))
        assertEquals("menu SelectAll | abc 0 3", w.state())
    }

    /** Touches of 滑选 on one field whose reports come late. */
    private inner class Selecting(random: Random) {
        private val field = List(random.nextInt(9)) { CHARACTERS.random(random) }.joinToString("")
        private val rust = RustSwipeSelection()
        private val limit = listOf(0, 2, 5, 500).random(random)
        private val atKnown = random.nextBoolean()
        private var editor = random.nextInt(field.length + 1).let { it to it }
        private var reported = editor
        private val reports = ArrayDeque<Pair<Int, Int>>()
        private var touch = 0
        private var reads = 0

        private fun read(): ClearedText.Read? {
            reads++
            val (start, end) = editor
            if (limit == 0) return null
            return ClearedText.Read(EditPlan.Field(field.substring(0, start).takeLast(limit), field.substring(start, end), field.substring(end).take(limit)), if (atKnown) start else -1)
        }

        private fun range(p: Pair<Int, Int>) = CursorRange(p.first, p.second)

        private fun took(range: CursorRange?) {
            t += range?.let { it.start to it.end }
            if (range != null && range.end <= field.length) tell(range.start to range.end)
        }

        private fun tell(selection: Pair<Int, Int>) {
            editor = selection
            reports += selection
        }

        fun step(random: Random) {
            val (at, settled) = range(reported) to reports.isEmpty()
            when (random.nextInt(14)) {
                0 -> {
                    touch = rust.reached()
                    t += touch
                }
                1, 2 -> read().let { took(rust.begin(touch, range(editor), it)) }
                in 3..6 -> took(rust.move(random.nextInt(9) - 4, at, settled))
                7, 8 -> if (rust.lineable(down = false)) {
                    rust.lineSent()
                    val head = random.nextInt(field.length + 1)
                    tell(minOf(head, rust.anchorAt) to maxOf(head, rust.anchorAt))
                }
                in 9..11 -> reports.removeFirstOrNull()?.let {
                    reported = it
                    val was = reads
                    took(rust.lineLanded(range(it), ::read))
                    t += reads - was
                }
                12 -> took(if (random.nextBoolean()) rust.end(at, settled) else rust.cancel(at, settled))
                else -> lines(random)
            }
            t += listOf(rust.untaken?.start, rust.untaken?.end, rust.anchorAt, rust.headAt, rust.lineable(down = false), rust.lining, rust.awaitingLines, rust.linesWakeAt)
        }

        private fun lines(random: Random) {
            val ended = random.nextBoolean()
            when (random.nextInt(4)) {
                0 -> rust.linesWait(1000, ended)
                1 -> rust.linesWaitDone()
                2 -> rust.linesForgotten()
                else -> {
                    val now = if (ended) 1299L else 1300L
                    t += rust.linesTimedOut(now)
                    took(rust.linesUnreported())
                }
            }
        }
    }

    @Test
    fun aSwipesSelection() {
        for (seed in 1..SEEDS) {
            val random = Random(seed)
            Selecting(random).run { repeat(STEPS) { step(random) } }
        }
    }

    // `down` crosses: backspace's swipe, its free end at the anchor, would take what follows the cursor
    @Test
    fun aBackspacesSwipeTakesNoLineDownFromItsAnchor() {
        for (back in listOf(true, false)) {
            val rust = RustSwipeSelection()
            val read = ClearedText.Read(EditPlan.Field("ab\nc", "", "d\ne"), 4)
            rust.begin(rust.reached(back), CursorRange(4, 4), read)
            assertEquals("back $back", listOf(true, !back), listOf(rust.lineable(down = false), rust.lineable(down = true)))
            rust.lineSent()
            rust.lineLanded(CursorRange(1, 4)) { null }
            assertEquals("above it, back $back", listOf(true, true), listOf(rust.lineable(down = false), rust.lineable(down = true)))
        }
    }

    @Test
    fun aSwipeAcrossBackspace() {
        val rust = RustBackspaceSwipe()
        val random = Random(1)
        repeat(STEPS * STEPS) {
            val n = random.nextInt(5) - 2
            when (random.nextInt(4)) {
                0 -> rust.onTouchDown()
                1 -> t += rust.onRelease(n)
                else -> t += rust.onMove(n > 0)
            }
        }
    }

    private companion object {
        const val SEEDS = 600
        const val STEPS = 60

        // by name: one added to the enum would move every draw after it, and so every line told; it is run after them
        val COMMANDS = (
            "select_all copy cut paste undo redo clear restore field_start field_end select_to_start select_to_end edit_menu swipe_select clipboard " +
                "quick_input emoji voice symbols number_pad chaizi trad_simp full_width punctuation candidate_reading handwriting floating choose_keyboard " +
                "switch_input_method choose_input_method hide_keyboard stroke_h stroke_s stroke_p stroke_n stroke_z filter_kind singles tone_1 tone_2 tone_3 tone_4 toolbar"
            ).split(' ').map { requireNotNull(KeyCommand.ofKey(it)) { it } }
        val CHARACTERS = listOf("a", "b", "中", "\n", "\uD83D\uDE00", "e\u0301", "\uD83D\uDC68\u200D\uD83D\uDC69", "a")
    }
}
