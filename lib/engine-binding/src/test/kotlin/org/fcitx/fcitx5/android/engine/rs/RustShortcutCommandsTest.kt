/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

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
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import java.text.BreakIterator
import java.util.GregorianCalendar
import kotlin.random.Random

/** edit_door.rs's doors beside Kotlin's classes, the oracle: the same steps on the same field do and say the same. */
class RustShortcutCommandsTest {

    private interface Clears {
        fun forget()
        fun edited()
        fun moved()
        fun deleting(field: Any, selection: Boolean, read: (Int, Int) -> ClearedText.Read?)
        fun run(shortcut: KeyShortcut)
        fun clear(typing: HostCore.Retyping?, field: Any?)
    }

    private val clock = { GregorianCalendar(2026, 11, 8, 9, 5, 7) }

    private inner class Kotlin(port: KeyShortcutCommands.Port) : Clears {
        private val cleared = ClearedText()
        private val commands = KeyShortcutCommands(cleared, clock, port)
        override fun forget() = cleared.forget()
        override fun edited() = cleared.edited()
        override fun moved() = cleared.moved()
        override fun deleting(field: Any, selection: Boolean, read: (Int, Int) -> ClearedText.Read?) = cleared.deleting(field, selection, read)
        override fun run(shortcut: KeyShortcut) = commands.run(shortcut)
        override fun clear(typing: HostCore.Retyping?, field: Any?) = commands.clear(typing, field)
    }

    private inner class Rust(port: KeyShortcutCommands.Port) : Clears {
        private val cleared = RustClearedText()
        private val commands = RustShortcutCommands(cleared, clock, port)
        override fun forget() = cleared.forget()
        override fun edited() = cleared.edited()
        override fun moved() = cleared.moved()
        override fun deleting(field: Any, selection: Boolean, read: (Int, Int) -> ClearedText.Read?) = cleared.deleting(field, selection, read)
        override fun run(shortcut: KeyShortcut) = commands.run(shortcut)
        override fun clear(typing: HostCore.Retyping?, field: Any?) = commands.clear(typing, field)
    }

    /** A field of the app's and what was done to it, each edit telling the clears as the service does. */
    private class World(text: String, make: (KeyShortcutCommands.Port) -> Clears) : KeyShortcutCommands.Port {
        val told = mutableListOf<String>()
        val fields = listOf(Any(), Any())
        var on = 0
        var undo: (() -> Unit)? = null
        var gives = true
        var throws = false
        val inner = FakeEditor(text, text.length)
        private val watched = WatchedEditor(inner) { sut.edited() }
        override val editor get() = watched
        val sut: Clears = make(this)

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
        override fun retype(typed: HostCore.Retyping, failed: () -> Unit) {
            told += "retype ${typed.im}"
            if (typed.im.length > 3) failed()
        }
        override fun pass(command: KeyCommand) {
            told += "pass ${command.key}"
        }

        fun delete(selection: Boolean) {
            sut.deleting(fields[on], selection) { before, after ->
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
            1, 2 -> w.sut.run(KeyShortcut.Command(KeyCommand.entries.random(random)))
            3, 4 -> w.sut.run(KeyShortcut.Command(KeyCommand.Clear))
            5, 6 -> w.sut.run(KeyShortcut.Command(KeyCommand.Restore))
            7 -> w.sut.run(KeyShortcut.Text(listOf("hi", "\$year\$hour", "\uD83D\uDE00").random(random), variables = random.nextBoolean()))
            8 -> w.sut.clear(
                HostCore.Retyping(listOf("im", "other").random(random), if (random.nextInt(3) == 0) null else emptyList()),
                w.fields[if (random.nextInt(4) == 0) 1 - w.on else w.on],
            )
            in 9..11 -> w.delete(selection = w.start != w.end)
            12 -> List(2) { random.nextInt(w.inner.text.length + 1) }.sorted().let { (start, end) -> w.inner.setSelection(start, end) }
            13 -> listOf(w.sut::moved, w.sut::edited, w.sut::forget).random(random)()
            14 -> w.on = random.nextInt(2)
            else -> w.undo?.invoke()
        }
    }

    @Test
    fun shortcutsAndClearsDoAndSayWhatKotlinsDo() {
        for (seed in 1..SEEDS) {
            val text = Random(seed).let { r -> List(r.nextInt(12)) { CHARACTERS.random(r) }.joinToString("") }
            val kotlin = World(text) { Kotlin(it) }
            val rust = World(text) { Rust(it) }
            val (a, b) = Random(seed) to Random(seed)
            repeat(STEPS) { n ->
                step(kotlin, a)
                step(rust, b)
                assertEquals("seed $seed step $n", kotlin.state(), rust.state())
            }
        }
    }

    @Test
    fun aCallbackThatThrowsLeavesNoBatchOpenNorTheEditsQuiet() {
        for (make in listOf<(KeyShortcutCommands.Port) -> Clears>({ Kotlin(it) }, { Rust(it) })) {
            val w = World("abc", make).apply { throws = true }
            assertThrows(IllegalStateException::class.java) { w.sut.run(KeyShortcut.Command(KeyCommand.Copy)) }
            assertEquals("before 1;quiet true;past;quiet false | abc 3 3", w.state())
            w.throws = false
            w.sut.run(KeyShortcut.Command(KeyCommand.SelectAll))
            assertEquals("menu SelectAll | abc 0 3", w.state())
        }
    }

    /** Both sides' touches of 滑选 on one field whose reports come late. */
    private class Selecting(random: Random) {
        private val field = List(random.nextInt(9)) { CHARACTERS.random(random) }.joinToString("")
        private val kotlin = SwipeSelection()
        private val rust = RustSwipeSelection()
        private val graphemes = SwipeSelection::class.java.getDeclaredField("graphemes").apply { isAccessible = true }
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

        private fun same(k: CursorRange?, r: CursorRange?) {
            assertEquals(k?.let { it.start to it.end }, r?.let { it.start to it.end })
            if (k != null && k.end <= field.length) tell(k.start to k.end)
        }

        private fun tell(selection: Pair<Int, Int>) {
            editor = selection
            reports += selection
        }

        fun step(random: Random) {
            // Java 21's has nothing preceding the end it last moved to; Android's ICU and Rust have
            (graphemes.get(kotlin) as BreakIterator).first()
            val (at, settled) = range(reported) to reports.isEmpty()
            when (random.nextInt(14)) {
                0 -> {
                    touch = kotlin.reached()
                    assertEquals(touch, rust.reached())
                }
                1, 2 -> read().let { same(kotlin.begin(touch, range(editor), it?.field, it?.at ?: -1), rust.begin(touch, range(editor), it)) }
                in 3..6 -> (random.nextInt(9) - 4).let { same(kotlin.move(it, at, settled), rust.move(it, at, settled)) }
                7, 8 -> if (kotlin.lineable) {
                    kotlin.lineSent()
                    rust.lineSent()
                    val head = random.nextInt(field.length + 1)
                    tell(minOf(head, kotlin.anchorAt) to maxOf(head, kotlin.anchorAt))
                }
                in 9..11 -> reports.removeFirstOrNull()?.let {
                    reported = it
                    val was = reads
                    val k = kotlin.lineLanded(range(it)) { read()?.let { r -> r.field to r.at } }
                    val asked = reads - was
                    val r = rust.lineLanded(range(it), ::read)
                    assertEquals(asked, reads - was - asked)
                    same(k, r)
                }
                12 -> if (random.nextBoolean()) same(kotlin.end(at, settled), rust.end(at, settled)) else same(kotlin.cancel(at, settled), rust.cancel(at, settled))
                else -> lines(random)
            }
            assertEquals(
                listOf(kotlin.untaken?.start, kotlin.untaken?.end, kotlin.anchorAt, kotlin.headAt, kotlin.lineable, kotlin.lining, kotlin.awaitingLines, kotlin.linesWakeAt),
                listOf(rust.untaken?.start, rust.untaken?.end, rust.anchorAt, rust.headAt, rust.lineable, rust.lining, rust.awaitingLines, rust.linesWakeAt),
            )
        }

        private fun lines(random: Random) {
            val ended = random.nextBoolean()
            when (random.nextInt(4)) {
                0 -> kotlin.linesWait(1000, ended).also { rust.linesWait(1000, ended) }
                1 -> kotlin.linesWaitDone().also { rust.linesWaitDone() }
                2 -> kotlin.linesForgotten().also { rust.linesForgotten() }
                else -> {
                    val now = if (ended) 1299L else 1300L
                    assertEquals(kotlin.linesTimedOut(now), rust.linesTimedOut(now))
                    same(kotlin.linesUnreported(), rust.linesUnreported())
                }
            }
        }
    }

    @Test
    fun aSwipesSelectionIsKotlins() {
        for (seed in 1..SEEDS) {
            val random = Random(seed)
            Selecting(random).run { repeat(STEPS) { step(random) } }
        }
    }

    @Test
    fun aSwipeAcrossBackspaceIsKotlins() {
        val (kotlin, rust) = BackspaceSwipeBehavior() to RustBackspaceSwipe()
        val random = Random(1)
        repeat(STEPS * STEPS) {
            val n = random.nextInt(5) - 2
            when (random.nextInt(4)) {
                0 -> kotlin.onTouchDown().also { rust.onTouchDown() }
                1 -> assertEquals(kotlin.onRelease(n), rust.onRelease(n))
                else -> assertEquals(kotlin.onMove(n > 0), rust.onMove(n > 0))
            }
        }
    }

    private companion object {
        const val SEEDS = 600
        const val STEPS = 60
        val CHARACTERS = listOf("a", "b", "中", "\n", "\uD83D\uDE00", "e\u0301", "\uD83D\uDC68\u200D\uD83D\uDC69", "a")
    }
}
