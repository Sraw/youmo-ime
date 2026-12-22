/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.input.editing.ContextMemory
import org.fcitx.fcitx5.android.input.editing.EditorKeyPolicy
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.fcitx.fcitx5.android.input.editing.InputEditor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread
import kotlin.random.Random

/**
 * The board door on a [FakeEditor]: every call a random script makes on its field, the field's text and what each step
 * answered (the crossing: each port method, the batches, the told events, the codes). The Rust side's own goldens hold
 * its logic.
 */
class RustEditingTest {
    @get:Rule
    val t = Told()

    private class World(seed: Int) {
        val random = Random(seed)
        var now = 1_000L
        var started = true
        val field = FakeEditor("ab“c”(d)", 3)
        val r = RustEditing(field)
        val told = mutableListOf<String>()

        init {
            r.commits.clock = { now }
            r.provisionalTaken = { told += "taken ${it.name}" }
            r.codeFellBack = { told += "fell back" }
            r.keptChanged = { told += "shown" }
        }
    }

    private fun text(random: Random): String = buildString {
        repeat(random.nextInt(1, 4)) { append("ni好(“😀 ".random(random)) }
    }

    @Suppress("CyclomaticComplexMethod")
    private fun step(w: World, i: Int): Any? {
        val (r, f, random) = Triple(w.r, w.field, w.random)
        val a = random.nextInt(-1, 6)
        val b = random.nextInt(-1, 6)
        return when (i) {
            0 -> r.commitText(text(random), if (random.nextBoolean()) -1 else 1)
            1 -> r.updateComposingText(FormattedText(arrayOf(text(random)), intArrayOf(0), a), b == 0)
            2 -> r.writeCode(FormattedText(arrayOf("ni'h"), intArrayOf(0), 2))
            3 -> r.leaveComposition(a > 2)
            4 -> r.finishComposition()
            5 -> r.resetComposingState()
            6 -> r.onCursorUpdate(f.selectionStart, f.selectionEnd, f.composingStart, f.composingEnd).also { r.arrows.cursorReported(f.selectionStart, f.selectionEnd) }
            7 -> f.appSelect(random.nextInt(f.text.length + 1))
            8 -> f.appSetsText(text(random))
            9 -> r.deleteSurrounding(a.coerceAtLeast(0), b.coerceAtLeast(0), a > 2)
            10 -> r.backspace(EditorTraits(acceptsDeleteSurrounding = a > 1))
            11 -> r.select(a, b)
            12 -> r.selectFrom(a, b)
            13 -> { r.cancelSelection(); r.deleteSelection() }
            14 -> r.applySelectionOffset(a % 2, b % 2)
            15 -> r.pairs.type(listOf("(", "“", ")", "”", "”x").random(random))
            16 -> { r.pairs.backspace(); r.pairs.quoteOpen }
            17 -> { f.dropsWrites = a > 2; r.commits.on = b > 0 }
            18 -> { w.now += a * 400; r.kept.tick(w.now, w.started) }
            19 -> r.kept.write(w.started)
            20 -> { r.commits.moved(); r.judgeCommit() }
            21 -> { r.codeRestarted(a > 2); r.provisionalRestarted(b > 2, a, a) }
            22 -> r.arrows.onArrow(EditorTraits(), if (a > 2) EditorKeyPolicy.Direction.Left else EditorKeyPolicy.Direction.Right)
            23 -> {
                r.putIn(
                    listOf("", "x", "😀", "好").random(random), listOf("x", "😀", "好").random(random),
                    object : RustEditing.PostedField {
                        override val sensitive = b > 1
                        override fun delete(count: Int, inCodePoints: Boolean) = r.deleteSurrounding(count, 0, inCodePoints)
                        override fun commit(text: String) { r.commitText(text) }
                    },
                )
                if (a == 0) r.forgetPosted() else Unit
            }
            24 -> {
                r.settle.add(w.now, a * 300L) { w.told += "settled"; if (b == 0) r.settle.drop() }
                r.settle.wakeAt
            }
            25 -> { r.settle.wake(); r.settle.tick(w.now) }
            in 26..29 -> place(w, a, b)
            30 -> {
                // a chat's field cleared and left, another, and back
                val (name, password, hidden) = Triple("f${random.nextInt(10)}".takeIf { a > 3 } ?: "f", a == 0, b == 0)
                if (a == 1) {
                    r.policy.finish()
                    r.policy.inputMethodChanged("im${b / 3}")
                } else {
                    r.policy.focusAnother(name, password, hidden)
                }
            }
            31 -> r.policy.inputMethodChanged("im${b / 3}")
            32 -> r.policy.pairs(a > 0, b == 0, b == 1)
            33 -> when (random.nextInt(3)) {
                0 -> r.memory.deleted(a)
                1 -> r.memory.backspace(a, b)
                else -> if (a == 0) r.memory.cut() else Unit
            }
            34, 35 -> r.memory.committed(text(random).repeat(1 + 20 * (a / 4)), b, w.now)
            in 36..38 -> {
                if (a == 0) w.now += ContextMemory.FRESH_MILLIS
                val before = listOf(null, "", "", "ni", "😀".repeat(40)).random(random)
                val after = listOf(null, "", "", "x").random(random)
                r.policy.told(w.now, { r.beforeCode(before) }, { r.afterCode(after) }, a > 2, b > 2)
            }
            else -> { r.replaceAround(a.coerceAtLeast(0), 0, "x", -1); r.beforeCode("abni") }
        }
    }

    private fun place(w: World, a: Int, b: Int): Any? {
        val r = w.r
        val traits = EditorTraits(isRawKeyInput = a == 0, isPassword = a == 1, isNumber = a == 2)
        return when (w.random.nextInt(9)) {
            0 -> r.codeStartsInput(traits, b > 2)
            1 -> r.codeStartsInputView(traits)
            2 -> if (b == 0) r.codeFinishesInput() else Unit
            3 -> w.field.revealLimit = if (b > 2) null else Int.MAX_VALUE
            else -> {
                val code = listOf("n", "ni'h", "ni", "n\uE001", null).random(w.random)?.let { FormattedText(arrayOf(it), intArrayOf(0), 1) }
                r.placeCode(code, inField = b > 0)
                r.codeInField
            }
        }
    }

    private fun state(w: World): String = w.r.let { s ->
        listOf(
            w.field.text, w.field.calls.joinToString(), s.selection.latest, s.selection.current, s.selection.settled,
            s.composing, s.kind.name, s.commitStart, s.cursorUpdateIndex, s.pairs.quoteOpen, s.kept.shown, w.told,
            s.policy.password, s.policy.sensitive,
        ).joinToString(" / ")
    }

    @Test
    fun random_scripts_call_the_field() {
        val told = sortedSetOf<String>()
        CoreLog.sink = { line -> if (TIMED.none(line::startsWith)) t += "  $line" }
        try {
            repeat(SCRIPTS) { seed ->
                val w = World(seed)
                repeat(STEPS) {
                    // half of them the code's place alone, its fall-backs rare among all the steps
                    val i = if (seed % 2 == 0) w.random.nextInt(40) else PLACING.random(w.random)
                    val answer = step(w, i)
                    t += "$i ${if (answer == Unit) "" else answer}"
                    t += state(w)
                    w.field.calls.clear()
                }
                told += w.told
            }
        } finally {
            CoreLog.sink = null
        }
        assertEquals("every event told by some script", sortedSetOf("fell back", "settled", "shown", "taken AWAY", "taken GONE", "taken LEFT"), told)
    }

    /** A field of this app's own on Android 10 to 13: each edit reports the cursor before it returns. */
    private class OwnField(val field: FakeEditor, val report: (FakeEditor) -> Unit) : InputEditor by field {
        private var last = listOf(field.selectionStart, field.selectionEnd, field.composingStart, field.composingEnd)

        private fun <T> edited(answer: T): T {
            val now = listOf(field.selectionStart, field.selectionEnd, field.composingStart, field.composingEnd)
            if (field.batchDepth == 0 && now != last) {
                last = now
                report(field)
            }
            return answer
        }

        override fun commitText(text: String, newCursorPosition: Int) = edited(field.commitText(text, newCursorPosition))
        override fun setComposingText(text: CharSequence, newCursorPosition: Int) = edited(field.setComposingText(text, newCursorPosition))
        override fun setSelection(start: Int, end: Int) = edited(field.setSelection(start, end))
        override fun finishComposingText() = edited(field.finishComposingText())
        override fun deleteSurroundingText(before: Int, after: Int, inCodePoints: Boolean) = edited(field.deleteSurroundingText(before, after, inCodePoints))
        override fun endBatch() = edited(field.endBatch())
        override fun batchEdit(block: () -> Unit) = edited(field.batchEdit(block))
    }

    @Test
    fun a_field_reporting_inside_each_edit_is_answered_after_it() {
        val field = FakeEditor("ab")
        val answers = mutableListOf<String>()
        lateinit var r: RustEditing
        r = RustEditing(OwnField(field) { f ->
            val (s, e) = f.selectionStart to f.selectionEnd
            val (cs, ce) = f.composingStart to f.composingEnd
            r.reported { answers += "${r.onCursorUpdate(s, e, cs, ce)}" }
        })
        r.selection.resetTo(2)
        val code = FormattedText(arrayOf("ni'h"), intArrayOf(0), 4)
        val steps: List<Pair<String, () -> Unit>> = listOf(
            "a commit" to { r.commitText("你好") },
            "with the cursor inside" to { r.commitText("“”", 1) },
            "the code" to { r.writeCode(code) },
            "chosen" to { r.commitText("你") },
            "voice's" to { r.updateComposingText(code, true) },
            "finished" to { r.finishComposition() },
            "Backspace" to { r.backspace(EditorTraits(acceptsDeleteSurrounding = true)) },
            "a selection" to { r.applySelectionOffset(-2) },
            "deleted" to { r.deleteSelection() },
        )
        for ((name, step) in steps) {
            step()
            assertTrue("$name reported", answers.isNotEmpty())
            t += "$name: ${field.text} ${r.selection.latest} ${r.composing} ${r.selection.settled} $answers"
            answers.clear()
        }
    }

    // the second comes of an edit the first's answer makes
    @Test
    fun reports_are_answered_in_their_order_each_ended_before_the_next() {
        val field = FakeEditor("ab")
        val done = mutableListOf<String>()
        lateinit var r: RustEditing
        r = RustEditing(object : InputEditor by field {
            override fun commitText(text: String, newCursorPosition: Int): Boolean {
                r.reported {
                    done += "$text starts"
                    if (text == "c") r.commitText("d")
                    done += "$text ends"
                }
                done += "$text written"
                return field.commitText(text, newCursorPosition)
            }
        })
        r.commitText("c")
        assertEquals(listOf("c written", "c starts", "d written", "c ends", "d starts", "d ends"), done)
        r.reported { done += "at once" }
        assertEquals("at once", done.last())
    }

    // the field reports as its batch ends, the batch a throw broke too
    @Test
    fun a_call_that_throws_leaves_no_report_to_the_next_input_start() {
        val field = FakeEditor("ab")
        var answered = 0
        lateinit var r: RustEditing
        r = RustEditing(object : InputEditor by field {
            override fun setComposingText(text: CharSequence, newCursorPosition: Int) = error("cause")
            override fun endBatch() {
                field.endBatch()
                r.reported { error("answer") }
                r.reported {
                    r.onCursorUpdate(1, 1, -1, -1)
                    answered++
                }
            }
        })
        r.selection.resetTo(2)
        val thrown = assertThrows(IllegalStateException::class.java) { r.updateComposingText(FormattedText(arrayOf("c"), intArrayOf(0), 0)) }
        assertEquals(listOf("cause", "answer"), listOf(thrown.message, thrown.suppressed.single().message))
        assertEquals(1, answered)
        r.selection.startInput(false, 7, 7)
        assertEquals(7, r.selection.latest.start)
    }

    @Test
    fun a_report_whose_answer_throws_keeps_none_behind_it_waiting() {
        val done = mutableListOf<String>()
        lateinit var r: RustEditing
        val field = FakeEditor("ab")
        r = RustEditing(object : InputEditor by field {
            override fun commitText(text: String, newCursorPosition: Int): Boolean {
                r.reported { error("first") }
                r.reported { done += "second" }
                return field.commitText(text, newCursorPosition)
            }
        })
        assertEquals("first", assertThrows(IllegalStateException::class.java) { r.commitText("c") }.message)
        assertEquals(listOf("second"), done)
    }

    @Test
    fun a_call_from_inside_a_call_is_refused_and_ends_the_batch_it_broke() {
        val field = FakeEditor("ab")
        lateinit var r: RustEditing
        val inner = object : InputEditor by field {
            override fun setComposingText(text: CharSequence, newCursorPosition: Int) = r.commits.moved()
        }
        r = RustEditing(inner)
        r.selection.resetTo(2)
        assertThrows(IllegalStateException::class.java) { r.updateComposingText(FormattedText(arrayOf("c"), intArrayOf(0), 0)) }
        assertEquals(listOf(1, 0), listOf(field.maxBatchDepth, field.batchDepth))
        r.commitText("d")
        assertEquals("abd", field.text)
    }

    @Test
    fun a_batch_that_throws_as_it_is_ended_hides_no_cause_and_leaves_the_session_usable() {
        val field = FakeEditor("ab")
        var broken = true
        val r = RustEditing(object : InputEditor by field {
            override fun setComposingText(text: CharSequence, newCursorPosition: Int) = if (broken) error("cause") else field.setComposingText(text, newCursorPosition)
            override fun endBatch() {
                field.endBatch()
                if (broken) error("ending")
            }
        })
        r.selection.resetTo(2)
        val thrown = assertThrows(IllegalStateException::class.java) { r.updateComposingText(FormattedText(arrayOf("c"), intArrayOf(0), 0)) }
        assertEquals(listOf("cause", "ending"), listOf(thrown.message, thrown.suppressed.single().message))
        broken = false
        r.commitText("d")
        assertEquals("abd", field.text)
    }

    @Test
    fun a_panic_is_told_and_thrown_with_its_place() {
        val r = RustEditing(FakeEditor("ab"))
        var told = 0
        r.panicked = { told++ }
        val thrown = assertThrows(IllegalStateException::class.java) { r.op(-1) }
        assertTrue("${thrown.message}", thrown.message!!.let { "no op -1" in it && "board_door.rs:" in it })
        assertEquals(1, told)
        r.commitText("c")
        assertEquals(1, told)
    }

    // what did not go in is lost: the exported log keeps the line
    @Test
    fun a_long_commit_cut_short_is_logged_as_an_error() {
        val field = FakeEditor("")
        val r = RustEditing(object : InputEditor by field {
            override fun commitText(text: String, newCursorPosition: Int): Boolean {
                field.isAvailable = false
                return false
            }
        })
        val errors = mutableListOf<String>()
        CoreLog.errorSink = { errors += it }
        try {
            assertEquals("", r.commitText("x".repeat(200_000)))
        } finally {
            CoreLog.errorSink = null
        }
        assertEquals(listOf("long commit cut short: 0 of 200000 units, piece 1 not taken"), errors)
    }

    // an entry on another thread waits for a call to end, the taking of what it tells too: thousands of chances to come between
    @Test
    fun what_a_call_tells_is_taken_before_another_threads_call() {
        val r = RustEditing(FakeEditor("ab"))
        val main = Thread.currentThread()
        val (here, elsewhere) = AtomicInteger() to AtomicInteger()
        r.provisionalTaken = { (if (Thread.currentThread() === main) here else elsewhere).incrementAndGet() }
        r.selection.resetTo(2)
        val done = AtomicBoolean()
        val other = thread { while (!done.get()) r.commits.moved() }
        try {
            repeat(TOLD) {
                r.updateComposingText(FormattedText(arrayOf("c"), intArrayOf(0), 1), provisional = true)
                r.provisionalRestarted(sameField = false, selStart = 0, selEnd = 0)
            }
        } finally {
            done.set(true)
            other.join()
        }
        assertEquals(TOLD to 0, here.get() to elsewhere.get())
    }

    // the host's thread asks it while the main thread may be waiting for the app to answer a read
    @Test
    fun the_update_index_is_read_during_a_call() {
        val field = FakeEditor("ab")
        lateinit var r: RustEditing
        val seen = mutableListOf<Int>()
        r = RustEditing(object : InputEditor by field {
            override fun commitText(text: String, newCursorPosition: Int): Boolean {
                seen += r.cursorUpdateIndex
                return field.commitText(text, newCursorPosition)
            }
        })
        r.onCursorUpdate(1, 1, -1, -1)
        r.commitText("c")
        assertEquals(listOf(1), seen)
    }

    // a job queued for the report before must not pass while this one waits for the app
    @Test
    fun a_report_counts_before_the_app_is_read_for_it() {
        val field = FakeEditor("ab")
        lateinit var r: RustEditing
        val seen = mutableListOf<Int>()
        r = RustEditing(object : InputEditor by field {
            override fun textBeforeCursor(length: Int): CharSequence? {
                seen += r.cursorUpdateIndex
                return field.textBeforeCursor(length)
            }
        })
        r.selection.resetTo(2)
        r.writeCode(FormattedText(arrayOf("ni"), intArrayOf(0), 2))
        seen.clear()
        r.onCursorUpdate(field.selectionStart, field.selectionEnd, field.composingStart, field.composingEnd)
        assertEquals(setOf(1), seen.toSet())
    }

    @Test
    fun the_composing_text_goes_in_as_the_app_shows_it() {
        val shown = mutableListOf<CharSequence>()
        val field = FakeEditor("ab")
        val r = RustEditing(object : InputEditor by field {
            override fun setComposingText(text: CharSequence, newCursorPosition: Int) {
                shown += text
                field.setComposingText(text, newCursorPosition)
            }
        })
        val styled = StringBuilder("ni")
        r.updateComposingText(FormattedText(arrayOf("n", "i"), intArrayOf(0, 8), 2)) { styled }
        assertSame(styled, shown.single())
    }

    @Test
    fun enter_does_what_the_field_asks() {
        for (raw in listOf(false, true)) for (none in listOf(false, true)) for (custom in listOf(null, 0, 7)) for (ime in listOf(null, 4)) {
            val t = EditorTraits(isRawKeyInput = raw, noEnterAction = none, customActionId = custom, imeAction = ime)
            this.t += RustEditing.onReturn(t)
        }
    }

    @Test
    fun a_sensitive_field_and_none_are_not_read() {
        val r = RustEditing(FakeEditor("ab"))
        val unread: () -> CharSequence? = { error("read") }
        assertEquals(null, r.policy.told(0, unread, unread))
        r.policy.focusAnother("f", password = false, sensitive = true)
        assertEquals(Action.Context(before = "", host = true), r.policy.told(0, unread, unread))
        r.policy.finish()
        assertEquals(null, r.policy.told(0, unread, unread))
    }

    @Test
    fun without_the_library_a_hidden_field_stays_hidden_and_none_is_read() {
        val r = RustEditing(FakeEditor("ab"), {}) { throw UnsatisfiedLinkError("none") }
        assertEquals(true, r.policy.focusAnother("f", password = true, sensitive = false))
        assertEquals(listOf(true, true), listOf(r.policy.password, r.policy.sensitive))
        assertEquals(null, r.policy.told(0, { error("read") }, { error("read") }))
    }

    // field.rs' newline_commits through the door: the traits packed in the order board_door.rs reads them
    @Test
    fun long_press_returns_newline_breaks_the_line_only_in_a_field_of_lines() {
        assertTrue(RustEditing.newlineCommits(EditorTraits(isMultiLine = true)))
        assertFalse("a terminal takes Return as its key", RustEditing.newlineCommits(EditorTraits(isMultiLine = true, isRawKeyInput = true)))
        assertFalse("the next bit, not the multi-line one", RustEditing.newlineCommits(EditorTraits(showsLines = true)))
        assertFalse(RustEditing.newlineCommits(EditorTraits()))
        assertTrue("a chat box of one line whose Return sends", RustEditing.newlineCommits(EditorTraits(sends = true, isPlainText = true)))
    }

    // field.rs' return_sends through the door, the package passed as it is
    @Test
    fun return_sends_where_a_chats_return_is_a_new_line() {
        val lines = EditorTraits(isMultiLine = true, isPlainText = true)
        assertEquals(EditorKeyPolicy.ReturnSend.Key, RustEditing.returnSends(lines.copy(isShortMessage = true), "any"))
        assertEquals(
            EditorKeyPolicy.ReturnSend.Action(4),
            RustEditing.returnSends(lines.copy(sends = true, imeAction = 4, noEnterAction = true), "any"),
        )
        // QQ's chat box, told from its other boxes by no-suggestions
        val qq = lines.copy(showsLines = true, imeAction = 6, noEnterAction = true, noSuggestions = true)
        assertEquals(EditorKeyPolicy.ReturnSend.Action(4), RustEditing.returnSends(qq, "com.tencent.mobileqq"))
        assertEquals(null, RustEditing.returnSends(qq.copy(noSuggestions = false), "com.tencent.mobileqq"))
        // WeChat's and Telegram's, told by the content they take
        val chat = lines.copy(showsLines = true, imeAction = 6, noEnterAction = true, takesContent = true)
        for (app in listOf("com.tencent.mm", "org.telegram.messenger")) {
            assertEquals(app, EditorKeyPolicy.ReturnSend.Action(4), RustEditing.returnSends(chat, app))
            assertEquals(app, null, RustEditing.returnSends(chat.copy(takesContent = false), app))
        }
        assertEquals("not read as no-suggestions", null, RustEditing.returnSends(chat, "com.tencent.mobileqq"))
        assertEquals(null, RustEditing.returnSends(lines, "com.example.notes"))
        assertEquals("Return sends already", null, RustEditing.returnSends(chat.copy(imeAction = 4, noEnterAction = false), "com.tencent.mm"))
        // an app's own action id may be any int, -1 too: not read as the hardware Return
        assertEquals(
            EditorKeyPolicy.ReturnSend.Action(-1),
            RustEditing.returnSends(lines.copy(sends = true, customActionId = -1, noEnterAction = true), "any"),
        )
    }

    @Test
    fun a_library_that_does_not_load_leaves_text_and_deletions_to_the_field() {
        val field = FakeEditor("abc")
        val r = RustEditing(field, {}) { throw UnsatisfiedLinkError("none") }
        assertEquals("de", r.commitText("de"))
        r.deleteSurrounding(1, 0, inCodePoints = false)
        assertEquals("abcd", field.text)
        assertEquals(
            listOf<Any?>(RustEditing.CursorUpdate.None, false, "x", null, Long.MAX_VALUE, EditorKeyPolicy.ArrowAction.SendKey, true),
            listOf(
                r.onCursorUpdate(4, 4, -1, -1), r.backspace(EditorTraits()), r.beforeCode("x"), r.commitStart, r.kept.wakeAt,
                r.arrows.onArrow(EditorTraits(), EditorKeyPolicy.Direction.Left), r.composing.isEmpty(),
            ),
        )
    }

    private companion object {
        const val SCRIPTS = 600
        const val STEPS = 60
        const val TOLD = 5_000
        // a timing in them
        val TIMED = listOf("composing ", "current: ", "unable to consume ", "long commit: ")
        val PLACING = listOf(0, 6, 7, 8, 17, 26, 27, 28, 29)
    }
}
