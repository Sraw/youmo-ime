/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.input.FieldPolicy
import org.fcitx.fcitx5.android.input.KeptCommits
import org.fcitx.fcitx5.android.input.LastPosted
import org.fcitx.fcitx5.android.input.PostedCommit
import org.fcitx.fcitx5.android.input.SettleWaiters
import org.fcitx.fcitx5.android.input.editing.ArrowKeys
import org.fcitx.fcitx5.android.input.editing.CodeInField
import org.fcitx.fcitx5.android.input.editing.ContextMemory
import org.fcitx.fcitx5.android.input.editing.EditingSession
import org.fcitx.fcitx5.android.input.editing.EditorKeyPolicy
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.fcitx.fcitx5.android.input.editing.InputEditor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread
import kotlin.random.Random

/**
 * The board door against ime-core's Kotlin session, its oracle: the same random scripts on two [FakeEditor]s, every
 * call each made on its field, the fields' text and what each answered compared after every step. The Rust side's own
 * goldens hold its logic; this holds the crossing (each port method, the batches, the told events, the codes).
 */
class RustEditingTest {

    private class Pair(seed: Int) {
        val random = Random(seed)
        var now = 1_000L
        var started = true
        val kField = FakeEditor("ab“c”(d)", 3)
        val rField = FakeEditor("ab“c”(d)", 3)
        val k = EditingSession(kField, pause = {})
        val r = RustEditing(rField)
        val kTold = mutableListOf<String>()
        val rTold = mutableListOf<String>()
        val kKept = KeptCommits(k, { started }) { kTold += "shown" }
        val kArrows = ArrowKeys(k.selection)
        val kPosted = LastPosted()
        val kSettle = SettleWaiters { k.selection.settled }
        val kRoute = CodeInField()
        val kMemory = ContextMemory()
        val kPolicy = FieldPolicy(kMemory)

        init {
            k.commits.clock = { now }
            r.commits.clock = { now }
            k.commits.changed = { kKept.changed() }
            k.provisionalTaken = { kTold += "taken $it" }
            r.provisionalTaken = { rTold += "taken ${it.name}" }
            k.codeFellBack = { kRoute.fallBack(); kTold += "fell back" }
            r.codeFellBack = { rTold += "fell back" }
            r.keptChanged = { rTold += "shown" }
        }
    }

    private fun text(random: Random): String = buildString {
        repeat(random.nextInt(1, 4)) { append("ni好(“😀 ".random(random)) }
    }

    @Suppress("CyclomaticComplexMethod", "LongMethod")
    private fun step(p: Pair, i: Int): String {
        val (k, r, random) = Triple(p.k, p.r, p.random)
        val a = random.nextInt(-1, 6)
        val b = random.nextInt(-1, 6)
        return when (i) {
            0 -> text(random).let { t -> val c = if (random.nextBoolean()) -1 else 1; "${k.commitText(t, c)}|${r.commitText(t, c)}" }
            1 -> FormattedText(arrayOf(text(random)), intArrayOf(0), a).let { t -> k.updateComposingText(t, b == 0); r.updateComposingText(t, b == 0); "" }
            2 -> FormattedText(arrayOf("ni'h"), intArrayOf(0), 2).let { t -> "${k.writeCode(t)}|${r.writeCode(t)}" }
            3 -> { k.leaveComposition(a > 2); r.leaveComposition(a > 2); "" }
            4 -> { k.finishComposition(); r.finishComposition(); "" }
            5 -> { k.resetComposingState(); r.resetComposingState(); "" }
            6 -> {
                val (kf, rf) = p.kField to p.rField
                val ku = k.onCursorUpdate(kf.selectionStart, kf.selectionEnd, kf.composingStart, kf.composingEnd)
                val ru = r.onCursorUpdate(rf.selectionStart, rf.selectionEnd, rf.composingStart, rf.composingEnd)
                p.kArrows.cursorReported(kf.selectionStart, kf.selectionEnd)
                r.arrows.cursorReported(rf.selectionStart, rf.selectionEnd)
                "$ku|$ru"
            }
            7 -> { val at = random.nextInt(p.kField.text.length + 1); p.kField.appSelect(at); p.rField.appSelect(at); "" }
            8 -> { val t = text(random); p.kField.appSetsText(t); p.rField.appSetsText(t); "" }
            9 -> { k.deleteSurrounding(a.coerceAtLeast(0), b.coerceAtLeast(0), a > 2); r.deleteSurrounding(a.coerceAtLeast(0), b.coerceAtLeast(0), a > 2); "" }
            10 -> EditorTraits(acceptsDeleteSurrounding = a > 1).let { t -> "${k.backspace(t)}|${r.backspace(t)}" }
            11 -> { k.select(a, b); r.select(a, b); "" }
            12 -> { k.selectFrom(a, b); r.selectFrom(a, b); "" }
            13 -> { k.cancelSelection(); r.cancelSelection(); k.deleteSelection(); r.deleteSelection(); "" }
            14 -> { k.applySelectionOffset(a % 2, b % 2); r.applySelectionOffset(a % 2, b % 2); "" }
            15 -> listOf("(", "“", ")", "”", "”x").random(random).let { t -> "${k.pairs.type(t)}|${r.pairs.type(t)}" }
            16 -> { k.pairs.backspace(); r.pairs.backspace(); "${k.pairs.quoteOpen}|${r.pairs.quoteOpen}" }
            17 -> { p.kField.dropsWrites = a > 2; p.rField.dropsWrites = a > 2; k.commits.on = b > 0; r.commits.on = b > 0; "" }
            18 -> { p.now += a * 400; p.kKept.tick(p.now); r.kept.tick(p.now, p.started); "" }
            19 -> { p.kKept.write(); r.kept.write(p.started); "" }
            20 -> { k.commits.moved(); r.commits.moved(); k.judgeCommit(); r.judgeCommit(); "" }
            21 -> { k.codeRestarted(a > 2); r.codeRestarted(a > 2); k.provisionalRestarted(b > 2, a, a); r.provisionalRestarted(b > 2, a, a); "" }
            22 -> {
                val t = EditorTraits()
                val d = if (a > 2) EditorKeyPolicy.Direction.Left else EditorKeyPolicy.Direction.Right
                val kf = p.kField
                "${p.kArrows.onArrow(t, d, { kf.textBeforeCursor(it) }, { kf.textAfterCursor(it) })}|${r.arrows.onArrow(t, d)}"
            }
            23 -> {
                val (back, t, hidden) = Triple(listOf("", "x", "😀", "好").random(random), listOf("x", "😀", "好").random(random), b > 1)
                p.kPosted.putIn(
                    PostedCommit(p, back, t),
                    object : LastPosted.Field {
                        override val sensitive = hidden
                        override val composing get() = k.composing.isNotEmpty()
                        override fun textBefore(length: Int) = p.kField.textBeforeCursor(length)
                        override fun delete(deletion: PostedCommit.Deletion) = k.deleteSurrounding(deletion.count, 0, deletion.inCodePoints)
                        override fun commit(text: String) { k.commitText(text) }
                    },
                    k.selection,
                )
                r.putIn(
                    back, t,
                    object : RustEditing.PostedField {
                        override val sensitive = hidden
                        override fun delete(count: Int, inCodePoints: Boolean) = r.deleteSurrounding(count, 0, inCodePoints)
                        override fun commit(text: String) { r.commitText(text) }
                    },
                )
                if (a == 0) { p.kPosted.forget(); r.forgetPosted() }
                ""
            }
            24 -> {
                val n = p.kTold.size
                p.kSettle.add(p.now, a * 300L) { p.kTold += "settled"; if (b == 0) p.kSettle.drop() }
                r.settle.add(p.now, a * 300L) { p.rTold += "settled"; if (b == 0) r.settle.drop() }
                "$n ${p.kSettle.wakeAt}|$n ${r.settle.wakeAt}"
            }
            25 -> { p.kSettle.wake(); r.settle.wake(); p.kSettle.tick(p.now); r.settle.tick(p.now); "" }
            in 26..29 -> place(p, a, b)
            30 -> {
                // a chat's field cleared and left, another, and back
                val (name, password, hidden) = Triple("f${random.nextInt(10)}".takeIf { a > 3 } ?: "f", a == 0, b == 0)
                if (a == 1) { p.kPolicy.finish(); r.policy.finish() }
                val im = "im${b / 3}"
                if (a == 1) "${p.kPolicy.inputMethodChanged(im)}|${r.policy.inputMethodChanged(im)}"
                else "${p.kPolicy.focusAnother(name, password, hidden)}|${r.policy.focusAnother(name, password, hidden)}"
            }
            31 -> "im${b / 3}".let { "${p.kPolicy.inputMethodChanged(it)}|${r.policy.inputMethodChanged(it)}" }
            32 -> "${p.kPolicy.pairs(a > 0, b == 0, b == 1)}|${r.policy.pairs(a > 0, b == 0, b == 1)}"
            33 -> {
                when (random.nextInt(3)) {
                    0 -> { repeat(a) { p.kMemory.deleted() }; r.memory.deleted(a) }
                    1 -> { p.kMemory.backspace(a, b); r.memory.backspace(a, b) }
                    else -> if (a == 0) { p.kMemory.cut(); r.memory.cut() }
                }
                ""
            }
            34, 35 -> text(random).repeat(1 + 20 * (a / 4)).let { t -> p.kMemory.committed(t, b, p.now); r.memory.committed(t, b, p.now); "" }
            in 36..38 -> {
                if (a == 0) p.now += ContextMemory.FRESH_MILLIS
                val before = listOf(null, "", "", "ni", "😀".repeat(40)).random(random)
                val after = listOf(null, "", "", "x").random(random)
                "${p.kPolicy.told(p.now, { k.beforeCode(before) }, { k.afterCode(after) }, a > 2, b > 2)}|" +
                    "${r.policy.told(p.now, { r.beforeCode(before) }, { r.afterCode(after) }, a > 2, b > 2)}"
            }
            else -> { k.replaceAround(a.coerceAtLeast(0), 0, "x", -1); r.replaceAround(a.coerceAtLeast(0), 0, "x", -1); "${k.beforeCode("abni")}|${r.beforeCode("abni")}" }
        }
    }

    private fun place(p: Pair, a: Int, b: Int): String {
        val (k, r) = p.k to p.r
        val traits = EditorTraits(isRawKeyInput = a == 0, isPassword = a == 1, isNumber = a == 2)
        when (p.random.nextInt(9)) {
            0 -> { p.kRoute.startInput(traits, b > 2); r.codeStartsInput(traits, b > 2) }
            1 -> { p.kRoute.startInputView(traits); r.codeStartsInputView(traits) }
            2 -> if (b == 0) { p.kRoute.finishInput(); r.codeFinishesInput() }
            3 -> (if (b > 2) null else Int.MAX_VALUE).let { p.kField.revealLimit = it; p.rField.revealLimit = it }
            else -> {
                val code = listOf("n", "ni'h", "ni", "n\uE001", null).random(p.random)?.let { FormattedText(arrayOf(it), intArrayOf(0), 1) }
                // as the service placed it before Rust did
                val route = p.kRoute.route(b > 0, code?.toString(), k.selection.latest, k.composing.isNotEmpty() && !k.codeInField)
                if (route == CodeInField.Route.FIELD) {
                    if (!k.writeCode(code!!)) p.kRoute.floats()
                } else if (k.codeInField) {
                    k.leaveComposition()
                }
                r.placeCode(code, inField = b > 0)
                return "${route == CodeInField.Route.FIELD && k.codeInField}|${route == CodeInField.Route.FIELD && r.codeInField}"
            }
        }
        return ""
    }

    private fun state(p: Pair, field: FakeEditor, s: Any): String = when (s) {
        is EditingSession -> listOf(
            field.text, field.calls.joinToString(), s.selection.latest, s.selection.current, s.selection.settled,
            s.composing, s.kind.name, s.commitStart, s.cursorUpdateIndex, s.pairs.quoteOpen, p.kKept.shown, p.kTold,
            p.kPolicy.password, p.kPolicy.sensitive,
        ).joinToString(" / ")
        is RustEditing -> listOf(
            field.text, field.calls.joinToString(), s.selection.latest, s.selection.current, s.selection.settled,
            s.composing, s.kind.name, s.commitStart, s.cursorUpdateIndex, s.pairs.quoteOpen, s.kept.shown, p.rTold,
            s.policy.password, s.policy.sensitive,
        ).joinToString(" / ")
        else -> error(s)
    }

    // the lines both log: the cursor tracker's, a key's and a long commit's timing are Kotlin's alone
    private fun logged(block: (lines: MutableList<String>) -> Unit) {
        val lines = mutableListOf<String>()
        CoreLog.sink = { if (listOf("composing ", "current: ", "unable to consume ", "long commit: ").none(it::startsWith)) lines += it }
        try {
            block(lines)
        } finally {
            CoreLog.sink = null
        }
    }

    @Test
    fun random_scripts_call_the_field_as_the_kotlin_session_does() = logged { lines ->
        val told = sortedSetOf<String>()
        val logs = sortedSetOf<String>()
        repeat(SCRIPTS) { seed ->
            val p = Pair(seed)
            val done = mutableListOf<String>()
            repeat(STEPS) {
                // half of them the code's place alone, its fall-backs rare among all the steps
                val i = if (seed % 2 == 0) p.random.nextInt(40) else PLACING.random(p.random)
                val answer = step(p, i).split('|')
                done += "$i"
                val where = "seed $seed after ${done.joinToString(",")}"
                if (answer.size == 2) assertEquals(where, answer[0].replace("EditingSession", "RustEditing"), answer[1])
                assertEquals(where, state(p, p.kField, p.k), state(p, p.rField, p.r))
                assertEquals("$where: $lines", emptyList<String>(), lines.groupingBy { it }.eachCount().filterValues { it % 2 == 1 }.keys.toList())
                logs += lines.map { it.replace(Regex("-?\\d+"), "N") }
                lines.clear()
            }
            told += p.rTold
        }
        assertEquals("every event told by some script", sortedSetOf("fell back", "settled", "shown", "taken AWAY", "taken GONE", "taken LEFT"), told)
        // of 16: the scripts' reports seldom leave the code or select over it
        assertTrue("$logs", logs.size >= LOG_LINES)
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
    fun a_field_reporting_inside_each_edit_is_typed_in_as_through_the_kotlin_session() {
        val (kField, rField) = FakeEditor("ab") to FakeEditor("ab")
        val (kAnswers, rAnswers) = mutableListOf<String>() to mutableListOf<String>()
        lateinit var k: EditingSession
        lateinit var r: RustEditing
        k = EditingSession(OwnField(kField) { f -> kAnswers += "${k.onCursorUpdate(f.selectionStart, f.selectionEnd, f.composingStart, f.composingEnd)}" }, pause = {})
        r = RustEditing(OwnField(rField) { f ->
            val (s, e) = f.selectionStart to f.selectionEnd
            val (cs, ce) = f.composingStart to f.composingEnd
            r.reported { rAnswers += "${r.onCursorUpdate(s, e, cs, ce)}" }
        })
        k.selection.resetTo(2)
        r.selection.resetTo(2)
        val code = FormattedText(arrayOf("ni'h"), intArrayOf(0), 4)
        val steps: List<Triple<String, () -> Unit, () -> Unit>> = listOf(
            Triple("a commit", { k.commitText("你好") }, { r.commitText("你好") }),
            Triple("with the cursor inside", { k.commitText("“”", 1) }, { r.commitText("“”", 1) }),
            Triple("the code", { k.writeCode(code) }, { r.writeCode(code) }),
            Triple("chosen", { k.commitText("你") }, { r.commitText("你") }),
            Triple("voice's", { k.updateComposingText(code, true) }, { r.updateComposingText(code, true) }),
            Triple("finished", { k.finishComposition() }, { r.finishComposition() }),
            Triple("Backspace", { k.backspace(EditorTraits(acceptsDeleteSurrounding = true)) }, { r.backspace(EditorTraits(acceptsDeleteSurrounding = true)) }),
            Triple("a selection", { k.applySelectionOffset(-2) }, { r.applySelectionOffset(-2) }),
            Triple("deleted", { k.deleteSelection() }, { r.deleteSelection() }),
        )
        for ((name, kotlin, rust) in steps) {
            kotlin()
            rust()
            assertEquals(name, kField.text, rField.text)
            assertEquals(name, "${k.selection.latest} ${k.composing} ${k.selection.settled}", "${r.selection.latest} ${r.composing} ${r.selection.settled}")
            assertTrue("$name reported", rAnswers.isNotEmpty())
            assertEquals(name, kAnswers, rAnswers)
            kAnswers.clear()
            rAnswers.clear()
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
    fun enter_does_what_the_kotlin_policy_says() {
        for (raw in listOf(false, true)) for (none in listOf(false, true)) for (custom in listOf(null, 0, 7)) for (ime in listOf(null, 4)) {
            val t = EditorTraits(isRawKeyInput = raw, noEnterAction = none, customActionId = custom, imeAction = ime)
            assertEquals(EditorKeyPolicy.onReturn(t), RustEditing.onReturn(t))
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
        const val LOG_LINES = 10
        const val TOLD = 5_000
        val PLACING = listOf(0, 6, 7, 8, 17, 26, 27, 28, 29)
    }
}
