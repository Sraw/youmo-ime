/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.input.ContextReads
import org.fcitx.fcitx5.android.input.FieldPolicy
import org.fcitx.fcitx5.android.input.KeptCommits
import org.fcitx.fcitx5.android.input.LastPosted
import org.fcitx.fcitx5.android.input.PostedCommit
import org.fcitx.fcitx5.android.input.SettleWaiters
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.cursor.CursorTracker
import org.fcitx.fcitx5.android.input.editing.ArrowKeys
import org.fcitx.fcitx5.android.input.editing.CodeInField
import org.fcitx.fcitx5.android.input.editing.CodePoints
import org.fcitx.fcitx5.android.input.editing.CommitCheck
import org.fcitx.fcitx5.android.input.editing.CommitPieces
import org.fcitx.fcitx5.android.input.editing.ContextMemory
import org.fcitx.fcitx5.android.input.editing.EditorKeyPolicy
import org.fcitx.fcitx5.android.input.editing.EditingSession
import org.fcitx.fcitx5.android.input.editing.EditingSession.CursorUpdate
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.fcitx.fcitx5.android.input.editing.ForwardedKeys
import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.editing.StickyMetaState
import org.fcitx.fcitx5.android.input.editing.WatchedEditor
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.text.BreakIterator
import kotlin.random.Random

/**
 * The Rust board crate's golden files for editing (lib/engine-rs/parity/editing/): made-up scripts through
 * [CodePoints], [CursorTracker], [FakeEditor], and the field's rules ([EditorKeyPolicy], [CodeInField], [ForwardedKeys],
 * [ContextReads]), a state line after each. Surrogates are written `\uXXXX`, paired or
 * not, so an unpaired one compares byte for byte. `-Pparity.record=true` writes them anew.
 * contract: read by lib/engine-rs/replay/src/editing.rs.
 */
// one oracle per golden file, each beside the shared editor ops and session run it drives
@Suppress("LargeClass")
class EditingParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinEditsAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "editing")
        check(dir, "code-points", codePointCases(Random(SEED)), ::codePoints)
        check(dir, "cursor", cursorCases(Random(SEED + 1)), ::cursor)
        check(dir, "fake-editor", editorCases(Random(SEED + 2)), ::editor)
        check(dir, "field", fieldCases(Random(SEED + 3)), ::field)
        check(dir, "graphemes", graphemeCases(Random(SEED + 4)), ::graphemes)
        check(dir, "context-memory", memoryCases(Random(SEED + 5)), ::memory)
        check(dir, "field-policy", policyCases(Random(SEED + 6)), ::policy)
        check(dir, "arrow-keys", arrowCases(Random(SEED + 7)), ::arrows)
        check(dir, "commit-check", commitCheckCases(Random(SEED + 8)), ::commitCheck)
        check(dir, "session", sessionCases(Random(SEED + 9))) { lines -> SessionRun().let { r -> lines.map(r::line) } }
        check(dir, "posted", postedCases(Random(SEED + 10))) { lines -> SessionRun(posted = true).let { r -> lines.map(r::line) } }
        check(dir, "delayed", delayedCases(Random(SEED + 11))) { lines -> SessionRun(posted = true).let { r -> lines.map(r::line) } }
        check(dir, "context", contextCases(Random(SEED + 12))) { lines -> CaretRun().let { r -> lines.map(r::line) } }
    }

    private fun check(dir: File, name: String, made: List<String>, run: (List<String>) -> List<String>) {
        val input = File(dir, "$name-in.txt")
        val output = File(dir, "$name.tsv")
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(run(made).joinToString("") { "$it\n" })
        }
        golden.check(input.name, input.readLines(), made)
        golden.check(output.name, output.readLines(), run(input.readLines()))
    }

    private fun codePointCases(random: Random): List<String> = List(COUNT) { tok(text(random, 6)) }

    private fun codePoints(lines: List<String>): List<String> = lines.map { line ->
        val t = untok(line)
        val counts = 0..5
        counts.joinToString(" ") { "${CodePoints.lengthOfLast(t, it)}" } + "\t" +
            counts.joinToString(" ") { "${CodePoints.lengthOfFirst(t, it)}" }
    }

    private fun cursorCases(random: Random): List<String> = List(COUNT) {
        fun n() = random.nextInt(6)
        when (random.nextInt(10)) {
            0 -> "new"
            1 -> "reset ${n()} ${n()}"
            2 -> "start ${random.nextInt(2)} ${n()} ${n()}"
            3, 4, 5 -> "predict ${n()} ${n()}"
            6 -> "offset ${random.nextInt(-2, 3)} ${random.nextInt(-2, 3)}"
            else -> "consume ${n()} ${n()}"
        }
    }

    private fun cursor(lines: List<String>): List<String> {
        var t = CursorTracker()
        return lines.map { line ->
            val f = line.split(' ')
            fun i(k: Int) = f[k].toInt()
            val result = when (f[0]) {
                "new" -> "-".also { t = CursorTracker() }
                "reset" -> "-".also { t.resetTo(i(1), i(2)) }
                "start" -> "-".also { t.startInput(i(1) == 1, i(2), i(3)) }
                "predict" -> "-".also { t.predict(i(1), i(2)) }
                "offset" -> "-".also { t.predictOffset(i(1), i(2)) }
                "consume" -> "${t.consume(i(1), i(2))}"
                else -> error(line)
            }
            "$result\t${t.current}\t${t.latest}\t${t.settled}\t${t.changes}"
        }
    }

    /** Each script starts `new`, then its calls, chosen against the text as it stands so positions stay in reach. */
    private fun editorCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        repeat(SCRIPTS) {
            val initial = text(random, 6)
            val cursor = random.nextInt(initial.length + 1)
            lines += "new ${tok(initial)} $cursor ${random.nextInt(2)}"
            val e = FakeEditor(initial, cursor, lines.last().endsWith("1"))
            repeat(OPS) {
                lines += editorOp(random, e.text.length)
                apply(e, lines.last())
            }
        }
        return lines
    }

    @Suppress("CyclomaticComplexMethod")
    private fun editorOp(random: Random, length: Int): String {
        fun p() = random.nextInt(length + 1)
        fun wide() = random.nextInt(-1, length + 2)
        fun t() = tok(text(random, 4))
        return when (random.nextInt(24)) {
            0, 1, 2 -> "commit ${t()} ${random.nextInt(-2, 4)}"
            3, 4, 5 -> "compose ${t()} ${random.nextInt(-2, 4)}"
            6 -> "select ${wide()} ${wide()}"
            7 -> "finish"
            8 -> "region ${wide()} ${wide()}"
            9 -> "before ${random.nextInt(6)}"
            10 -> "after ${random.nextInt(6)}"
            11, 12 -> "delete ${random.nextInt(4)} ${random.nextInt(4)} ${random.nextInt(2)}"
            13 -> "batch ${t()}"
            14 -> "appSets ${t()}"
            15 -> p().let { from -> "appReplace $from ${random.nextInt(from, length + 1)} ${t()}" }
            16 -> "appDrop"
            17 -> "appSelect ${p()} ${p()}"
            18 -> "avail ${if (random.nextInt(4) == 0) 0 else 1}"
            19 -> "drops ${if (random.nextInt(4) == 0) 1 else 0}"
            20 -> "reveal ${listOf("null", "0", "2", "${Int.MAX_VALUE}").random(random)}"
            21 -> "snap ${random.nextInt(2)}"
            22 -> "rewriter ${listOf("none", "trim").random(random)}"
            else -> if (random.nextBoolean()) "region?" else "fails ${listOf("-", "0", "3").random(random)}"
        }
    }

    @Suppress("CyclomaticComplexMethod")
    private fun apply(e: FakeEditor, line: String): String {
        val f = line.split(' ')
        fun i(k: Int) = f[k].toInt()
        fun s(k: Int) = untok(f[k])
        return when (f[0]) {
            "commit" -> "${e.commitText(s(1), i(2))}"
            "compose" -> "-".also { e.setComposingText(s(1), i(2)) }
            "select" -> "-".also { e.setSelection(i(1), i(2)) }
            "finish" -> "-".also { e.finishComposingText() }
            "region" -> "-".also { e.setComposingRegion(i(1), i(2)) }
            "before" -> e.textBeforeCursor(i(1))?.let(::esc) ?: "null"
            "after" -> e.textAfterCursor(i(1))?.let(::esc) ?: "null"
            "delete" -> "-".also { e.deleteSurroundingText(i(1), i(2), i(3) == 1) }
            "batch" -> {
                var r = false
                e.batchEdit { r = e.commitText(s(1), 1) }
                "$r"
            }
            "appSets" -> "-".also { e.appSetsText(s(1)) }
            "appReplace" -> "-".also { e.appReplace(i(1), i(2), s(3)) }
            "appDrop" -> "-".also { e.appDropSpan() }
            "appSelect" -> "-".also { e.appSelect(i(1), i(2)) }
            "avail" -> "-".also { e.isAvailable = i(1) == 1 }
            "drops" -> "-".also { e.dropsWrites = i(1) == 1 }
            "reveal" -> "-".also { e.revealLimit = f[1].toIntOrNull() }
            "snap" -> "-".also { e.snapshots = i(1) == 1 }
            "region?" -> "${e.composingRegion()}"
            "rewriter" -> "-".also { e.rewriter = if (f[1] == "trim") ({ if (it.length > TRIM) it.substring(0, TRIM) else it }) else null }
            "fails" -> "-".also { val n = f[1].toIntOrNull(); e.commitFails = { n != null && it.length > n } }
            else -> error(line)
        }
    }

    private fun editor(lines: List<String>): List<String> {
        var e = FakeEditor()
        var seen = 0
        return lines.map { line ->
            val f = line.split(' ')
            val result = if (f[0] == "new") {
                e = FakeEditor(untok(f[1]), f[2].toInt(), f[3] == "1")
                seen = 0
                "-"
            } else {
                apply(e, line)
            }
            val calls = e.calls.drop(seen).joinToString(" ; ") { esc(it) }
            seen = e.calls.size
            listOf(
                esc(e.text), e.owners, "${e.selectionStart} ${e.selectionEnd}", "${e.composingStart} ${e.composingEnd}",
                "${e.batchDepth} ${e.maxBatchDepth}", result, calls,
            ).joinToString("\t")
        }
    }

    /** Traits as one token: 14 flags, then the number kind, the custom and the editor action (`-` for none). */
    private fun traitsCase(random: Random): String {
        val bits = (0 until FLAGS).joinToString("") { if (random.nextInt(5) == 0) "1" else "0" }
        fun id() = if (random.nextBoolean()) "-" else "${random.nextInt(1, 8)}"
        return "$bits,${listOf("-", "N", "P", "D").random(random)},${id()},${id()}"
    }

    private fun traits(token: String): EditorTraits {
        val p = token.split(',')
        fun b(i: Int) = p[0][i] == '1'
        return EditorTraits(
            isRawKeyInput = b(0), isUri = b(1), isEmail = b(2), isPassword = b(3), isNumber = b(4), isSearch = b(5),
            isSensitive = b(6), acceptsDeleteSurrounding = b(7), noEnterAction = b(8), sends = b(9), isMultiLine = b(10),
            showsLines = b(11), isShortMessage = b(12), isPlainText = b(13),
            number = mapOf("N" to NumberKind.NUMBER, "P" to NumberKind.PHONE, "D" to NumberKind.DATETIME)[p[1]],
            customActionId = p[2].toIntOrNull(), imeAction = p[3].toIntOrNull(),
        )
    }

    @Suppress("CyclomaticComplexMethod")
    private fun fieldCases(random: Random): List<String> = List(COUNT) {
        fun n() = random.nextInt(-1, 5)
        fun t() = if (random.nextInt(4) == 0) "null" else tok(text(random, 3))
        fun bit() = random.nextInt(2)
        when (random.nextInt(14)) {
            0, 1 -> "traits ${traitsCase(random)} ${if (random.nextBoolean()) "L" else "R"} ${n()} ${n()} ${t()} ${t()}"
            2 -> "start ${traitsCase(random)} ${bit()}"
            3 -> "view ${traitsCase(random)}"
            4 -> listOf("finish", "fallBack", "floats").random(random)
            5, 6 -> {
                // mostly a collapsed cursor and plain code, so the field's route is reached too
                val start = n()
                val code = if (random.nextInt(6) == 0) tok(text(random, 2) + "\uE000") else t()
                "route ${bit()} $code $start ${if (random.nextInt(4) == 0) n() else start} ${if (random.nextInt(4) == 0) 1 else 0}"
            }
            7 -> "decide ${listOf(0, 0, 0, 4, 66).random(random)} ${bit()} ${listOf(-1, 0, 65, 0x4E2D, 0x1F600, 0xEF01).random(random)}"
            8 -> "down ${random.nextInt(16)}"
            9 -> "up ${random.nextInt(16)}"
            10 -> "picker ${listOf(0xEF01, 65).random(random)}"
            11 -> "ask"
            12 -> "latest ${random.nextInt(-1, 6)}"
            else -> "forget"
        }
    }

    @Suppress("CyclomaticComplexMethod")
    private fun field(lines: List<String>): List<String> {
        val code = CodeInField()
        val sticky = StickyMetaState()
        val reads = ContextReads()
        return lines.map { line ->
            val f = line.split(' ')
            fun i(k: Int) = f[k].toInt()
            fun text(k: Int) = f[k].takeIf { it != "null" }?.let(::untok)
            val routed = { r: Any? -> "${if (r == Unit) "-" else r}\t${code.fallenBack} ${code.route}" }
            when (f[0]) {
                "traits" -> {
                    val t = traits(f[1])
                    val before = text(5)
                    val after = text(6)
                    val dir = if (f[2] == "L") EditorKeyPolicy.Direction.Left else EditorKeyPolicy.Direction.Right
                    val arrow = EditorKeyPolicy.onArrow(t, dir, i(3), i(4), { before?.takeLast(it) }, { after?.take(it) })
                    "${EditorKeyPolicy.onReturn(t)}\t${CodeInField.takes(t)}\t$arrow"
                }
                "start" -> routed(code.startInput(traits(f[1]), i(2) == 1))
                "view" -> routed(code.startInputView(traits(f[1])))
                "finish" -> routed(code.finishInput())
                "fallBack" -> routed(code.fallBack())
                "floats" -> routed(code.floats())
                "route" -> routed(code.route(i(1) == 1, text(2), CursorRange(i(3), i(4)), i(5) == 1))
                "decide" -> "${ForwardedKeys.decide(i(1), i(2) == 1, i(3))}"
                "down" -> "-".also { sticky.onModifierDown(i(1)) }
                "up" -> "${sticky.onModifierUp(i(1))}"
                "picker" -> "${ForwardedKeys.opensCharacterPicker(i(1))}"
                "ask" -> "${reads.ask()}"
                "latest" -> "${reads.isLatest(i(1))}"
                "forget" -> "-".also { reads.forget() }
                else -> error(line)
            }
        }
    }

    /** Code units in hex (a field's text may hold CR, LF or an unpaired surrogate), "-" for none. */
    private fun graphemeCases(random: Random): List<String> =
        (GRAPHEMES + List(COUNT) { buildString { repeat(random.nextInt(11)) { append(CLUSTER_PIECES.random(random)) } } })
            .map { t -> if (t.isEmpty()) "-" else t.map { "%04X".format(it.code) }.joinToString(" ") }

    /** The boundaries [BreakIterator] gives, then [CommitPieces.split]'s piece lengths for a few maxima. */
    private fun graphemes(lines: List<String>): List<String> = lines.map { line ->
        val t = if (line == "-") "" else line.split(' ').map { it.toInt(16).toChar() }.joinToString("")
        val characters = BreakIterator.getCharacterInstance().apply { setText(t) }
        val bounds = generateSequence(characters.first()) { characters.next().takeIf { b -> b != BreakIterator.DONE } }.joinToString(" ")
        bounds + "\t" + listOf(2, 3, 4, 5, 8).joinToString("\t") { max -> CommitPieces.split(t, max).joinToString(" ") { "${it.length}" } }
    }

    private fun memoryCases(random: Random): List<String> {
        var now = 0L
        return List(COUNT) {
            now += random.nextInt(5)
            fun t() = tok(text(random, 4))
            when (random.nextInt(12)) {
                0, 1 -> "focus ${if (random.nextInt(6) == 0) "null" else APP_NAMES.random(random)}"
                2 -> "remembers $now"
                3, 4, 5 -> "context ${if (random.nextBoolean()) "=" else t()} $now ${if (random.nextInt(4) == 0) "null" else if (random.nextBoolean()) "=" else t()}"
                6, 7 -> "committed ${t()} ${random.nextInt(-1, 5)} $now"
                8 -> "cut"
                9 -> "deleted"
                else -> "backspace ${random.nextInt(3)} ${random.nextInt(3)}"
            }
        }
    }

    private fun memory(lines: List<String>): List<String> {
        val m = ContextMemory(keep = 5, fresh = 10, apps = 3)
        return lines.map { line ->
            val f = line.split(' ')
            when (f[0]) {
                "focus" -> "-".also { m.focus(f[1].takeIf { it != "null" }) }
                "remembers" -> "${m.remembers(f[1].toLong())}"
                "context" -> {
                    var asked = false
                    val got = m.context(untok(f[1]), f[2].toLong()) { asked = true; f[3].takeIf { it != "null" }?.let(::untok) }
                    "${tok(got)} $asked"
                }
                "committed" -> "-".also { m.committed(untok(f[1]), f[2].toInt(), f[3].toLong()) }
                "cut" -> "-".also { m.cut() }
                "deleted" -> "-".also { m.deleted() }
                "backspace" -> "-".also { m.backspace(f[1].toInt(), f[2].toInt()) }
                else -> error(line)
            }
        }
    }

    private fun policyCases(random: Random): List<String> {
        var now = 0L
        return List(COUNT) {
            now += random.nextInt(5)
            fun t() = if (random.nextInt(5) == 0) "null" else if (random.nextInt(3) == 0) "=" else tok(text(random, 4))
            fun bit() = if (random.nextInt(4) == 0) 1 else 0
            when (random.nextInt(14)) {
                0, 1 -> "focus ${APP_NAMES.random(random)} ${bit()} ${bit()}"
                2 -> "im ${listOf("pinyin", "rime", "keyboard").random(random)}"
                3 -> "finish"
                4 -> "pairs ${random.nextInt(2)} ${bit()} ${bit()}"
                5, 6 -> "committed ${tok(text(random, 4))} $now"
                7, 8, 9 -> "context $now ${t()} ${t()}"
                else -> "told $now ${t()} ${t()} ${random.nextInt(2)} ${random.nextInt(2)}"
            }
        }
    }

    private fun policy(lines: List<String>): List<String> {
        val m = ContextMemory(keep = 5, fresh = 10, apps = 3)
        val p = FieldPolicy(m)
        return lines.map { line ->
            val f = line.split(' ')
            fun text(k: Int) = f[k].takeIf { it != "null" }?.let(::untok)
            val reads = StringBuilder()
            val out = when (f[0]) {
                "focus" -> "${p.focusAnother(f[1], f[2] == "1", f[3] == "1")}"
                "im" -> "${p.inputMethodChanged(f[1])}"
                "finish" -> "-".also { p.finish() }
                "pairs" -> "${p.pairs(f[1] == "1", f[2] == "1", f[3] == "1")}"
                "committed" -> "-".also { m.committed(untok(f[1]), now = f[2].toLong()) }
                "context" -> p.context(f[1].toLong(), { reads.append('b'); text(2) }, { reads.append('a'); text(3) })
                    ?.let(::tok) ?: "null"
                "told" -> p.told(f[1].toLong(), { reads.append('b'); text(2) }, { reads.append('a'); text(3) }, f[4] == "1", f[5] == "1")
                    ?.let { c ->
                        "${tok(c.before)} ${c.cleared} ${c.host} ${c.started} ${c.after?.let(::tok) ?: "null"} ${c.selected} ${c.said}"
                    } ?: "null"
                else -> error(line)
            }
            "$out\t${reads.ifEmpty { "-" }}\t${p.password} ${p.sensitive}"
        }
    }

    private fun arrowCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        repeat(SCRIPTS) {
            val t = text(random, 6)
            lines += "new ${tok(t)} ${random.nextInt(t.length + 1)}"
            repeat(OPS) {
                lines += when (random.nextInt(12)) {
                    in 0..4 -> "arrow ${if (random.nextBoolean()) "L" else "R"} " +
                        "${if (random.nextInt(8) == 0) traitsCase(random) else "0".repeat(FLAGS) + ",-,-,-"} ${if (random.nextInt(6) == 0) 0 else 1}"
                    5, 6, 7 -> "report next"
                    8 -> "report ${random.nextInt(-1, 8)} ${random.nextInt(-1, 8)}"
                    9 -> "predict ${random.nextInt(8)} ${random.nextInt(8)}"
                    10 -> "text ${tok(text(random, 6))}"
                    else -> "forget"
                }
            }
        }
        return lines
    }

    /** The editor's text and cursor; an arrow's move is reported at "report next", in order. */
    @Suppress("CyclomaticComplexMethod")
    private fun arrows(lines: List<String>): List<String> {
        var selection = CursorTracker()
        var keys = ArrowKeys(selection, readAhead = 4)
        var text = ""
        var start = 0
        var end = 0
        val moved = ArrayDeque<Int>()
        fun report(s: Int, e: Int): String {
            start = s.coerceIn(0, text.length)
            end = e.coerceIn(0, text.length)
            val consumed = selection.consume(start, end)
            keys.cursorReported(start, end)
            return "$consumed"
        }
        return lines.map { line ->
            val f = line.split(' ')
            val reads = StringBuilder()
            val out = when (f[0]) {
                "new" -> {
                    text = untok(f[1])
                    start = f[2].toInt()
                    end = start
                    selection = CursorTracker().apply { resetTo(start, end) }
                    keys = ArrowKeys(selection, readAhead = 4)
                    moved.clear()
                    "-"
                }
                "arrow" -> {
                    val answers = f[3] == "1"
                    keys.onArrow(
                        traits(f[2]),
                        if (f[1] == "L") EditorKeyPolicy.Direction.Left else EditorKeyPolicy.Direction.Right,
                        textBefore = { n -> reads.append("b$n "); if (answers) text.substring((start - n).coerceAtLeast(0), start) else null },
                        textAfter = { n -> reads.append("a$n "); if (answers) text.substring(end, (end + n).coerceAtMost(text.length)) else null },
                    ).also { if (it is EditorKeyPolicy.ArrowAction.MoveCursor) moved.addLast(it.position) }.toString()
                }
                "report" -> if (f[1] == "next") moved.removeFirstOrNull()?.let { report(it, it) } ?: "none" else report(f[1].toInt(), f[2].toInt())
                "predict" -> "-".also { selection.predict(f[1].toInt(), f[2].toInt()) }
                "text" -> "-".also {
                    text = untok(f[1])
                    start = start.coerceAtMost(text.length)
                    end = end.coerceAtMost(text.length)
                }
                "forget" -> "-".also { keys.forget() }
                else -> error(line)
            }
            "$out\t${reads.toString().trim().ifEmpty { "-" }}\t${selection.latest}"
        }
    }

    @Suppress("CyclomaticComplexMethod")
    private fun commitCheckCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        repeat(SCRIPTS) {
            val t = text(random, 6)
            lines += "new ${tok(t)} ${random.nextInt(t.length + 1)}"
            repeat(OPS) {
                fun t() = tok(text(random, 3))
                lines += when (random.nextInt(22)) {
                    in 0..5 -> "send ${t()} ${random.nextInt(2)}"
                    6 -> "on ${if (random.nextInt(5) == 0) 0 else 1}"
                    7 -> "toWrite ${if (random.nextInt(3) == 0) 1 else 0}"
                    8 -> "committed ${t()} ${random.nextInt(-1, 6)}"
                    9 -> "tick ${random.nextInt(0, 900)}"
                    10 -> "left"
                    11, 12 -> "reported"
                    13 -> "moved"
                    14, 15 -> "judge"
                    16 -> "take"
                    17 -> "forget"
                    18 -> "drops ${if (random.nextInt(3) == 0) 0 else 1}"
                    19 -> "appSets ${tok(text(random, 6))}"
                    20 -> "reveal ${listOf("null", "0", "2").random(random)}"
                    else -> "avail ${if (random.nextInt(4) == 0) 0 else 1}"
                }
            }
        }
        return lines
    }

    /** As [org.fcitx.fcitx5.android.input.editing.EditingSession.commitText] uses it, on a [FakeEditor] that may drop writes. */
    @Suppress("CyclomaticComplexMethod")
    private fun commitCheck(lines: List<String>): List<String> {
        var e = FakeEditor()
        var now = 0L
        var changes = 0
        var c = CommitCheck(e)
        return lines.map { line ->
            val f = line.split(' ')
            fun i(k: Int) = f[k].toInt()
            val out = when (f[0]) {
                "new" -> "-".also {
                    e = FakeEditor(untok(f[1]), i(2), false)
                    c = CommitCheck(e).apply { on = true; clock = { now }; changed = { changes++ } }
                    changes = 0
                }
                "send" -> {
                    val t = untok(f[1])
                    val plain = f[2] == "1"
                    val at = e.selectionStart
                    val before = c.before(t, at, plain)
                    val r = e.commitText(t, 1)
                    c.committed(t, before, if (plain) at + t.length else -1)
                    "${before?.let(::esc) ?: "null"} $r"
                }
                "on" -> "-".also { c.on = f[1] == "1" }
                "toWrite" -> "-".also { c.toWrite = f[1] == "1" }
                "committed" -> "-".also { c.committed(untok(f[1]), null, i(2)) }
                "tick" -> "-".also { now += i(1) }
                "left" -> "${c.waitLeft()}"
                "reported" -> "-".also { c.reported() }
                "moved" -> "-".also { c.moved() }
                "judge" -> "${c.judge()}"
                "take" -> esc(c.take())
                "forget" -> "-".also { c.forget() }
                else -> apply(e, line)
            }
            "$out\t${esc(c.kept)} ${c.isWaiting} ${c.toWrite} $changes\t${esc(e.text)}"
        }
    }

    private fun sessionCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        val run = SessionRun()
        repeat(SCRIPTS) {
            val t = text(random, 6)
            lines += "new ${tok(t)} ${random.nextInt(t.length + 1)} ${if (random.nextInt(3) == 0) 0 else 1}"
            run.line(lines.last())
            val focus = random.nextInt(4)
            repeat(OPS) {
                lines += sessionOp(random, run, focus)
                run.line(lines.last())
            }
        }
        // a key's whole pair, after the random scripts so those stay as they were
        for ((start, script) in WHOLE_PAIRS) {
            lines += "new ${tok(start.replace("|", ""))} ${start.indexOf('|')} 1"
            lines += script
        }
        return lines
    }

    private fun contextCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        val run = CaretRun()
        repeat(SCRIPTS) {
            lines += "new ${random.nextInt(2)}"
            run.line(lines.last())
            repeat(OPS) {
                lines += caretOp(random, run.c.shown())
                run.line(lines.last())
            }
        }
        return lines
    }

    /** The session's writes, and what the field shows: as the edits left it, cut short, the cursor moved, new text. */
    @Suppress("CyclomaticComplexMethod")
    private fun caretOp(random: Random, shown: ContextCaret.Context): String {
        val all = shown.before + shown.selected + shown.after
        fun p() = random.nextInt(all.length + 1)
        fun wide() = random.nextInt(-1, all.length + 2)
        fun t() = tok(text(random, 4))
        fun seen(before: String, selected: String, after: String) = "seen ${tok(before)} ${tok(selected)} ${tok(after)}"
        return when (random.nextInt(17)) {
            0, 1, 2 -> "commit ${t()} ${random.nextInt(-2, 4)}"
            3, 4, 5 -> "compose ${t()} ${random.nextInt(-2, 4)}"
            6 -> "select ${wide()} ${wide()}"
            7 -> "finish"
            8 -> "region ${wide()} ${wide()}"
            9 -> "delete ${random.nextInt(4)} ${random.nextInt(4)} ${random.nextInt(2)}"
            10 -> "batch ${t()} ${t()}"
            11 -> seen(shown.before, shown.selected, shown.after)
            12 -> seen(
                shown.before.drop(random.nextInt(shown.before.length + 1)), shown.selected,
                shown.after.dropLast(random.nextInt(shown.after.length + 1)),
            )
            13 -> p().let { a -> p().let { b -> seen(all.take(minOf(a, b)), all.substring(minOf(a, b), maxOf(a, b)), all.drop(maxOf(a, b))) } }
            14 -> seen(text(random, 4), if (random.nextInt(4) == 0) text(random, 2) else "", text(random, 4))
            15 -> "before ${random.nextInt(6)}"
            else -> "after ${random.nextInt(6)}"
        }
    }

    /** A [ContextCaret], a line at a time; the line's result, the edits it made, and the text around the cursor after it. */
    private class CaretRun {
        var c = ContextCaret(false)

        @Suppress("CyclomaticComplexMethod")
        fun line(line: String): String {
            val f = line.split(' ')
            fun i(k: Int) = f[k].toInt()
            fun s(k: Int) = untok(f[k])
            val out = when (f[0]) {
                "new" -> "-".also { c = ContextCaret(i(1) == 1) }
                "commit" -> "${c.commitText(s(1), i(2))}"
                "compose" -> "-".also { c.setComposingText(s(1), i(2)) }
                "select" -> "-".also { c.setSelection(i(1), i(2)) }
                "finish" -> "-".also { c.finishComposingText() }
                "region" -> "-".also { c.setComposingRegion(i(1), i(2)) }
                "delete" -> "-".also { c.deleteSurroundingText(i(1), i(2), i(3) == 1) }
                "batch" -> {
                    var r = false
                    c.batchEdit {
                        r = c.commitText(s(1), 1)
                        c.setComposingText(s(2), 1)
                    }
                    "$r"
                }
                "seen" -> c.observed(ContextCaret.Context(s(1), s(2), s(3))).joinToString(" ")
                "before" -> c.textBeforeCursor(i(1))?.let(::esc) ?: "null"
                "after" -> c.textAfterCursor(i(1))?.let(::esc) ?: "null"
                else -> error(line)
            }
            val edits = c.takeEdits().joinToString(" ; ") {
                when (it) {
                    is ContextCaret.Edit.Move -> "move ${it.by}"
                    is ContextCaret.Edit.Delete -> "delete ${tok(it.gone)}"
                    is ContextCaret.Edit.Insert -> "insert ${tok(it.text)}"
                    is ContextCaret.Edit.Mark -> "mark ${tok(it.text)} ${it.cursor}"
                    ContextCaret.Edit.Unmark -> "unmark"
                }
            }
            val around = "${c.textBeforeCursor(AROUND)?.let(::esc)} ${c.textAfterCursor(AROUND)?.let(::esc)}"
            return "$out\t$edits\t$around"
        }
    }

    private fun postedCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        val run = SessionRun(posted = true)
        repeat(SCRIPTS) {
            val t = text(random, 6)
            lines += "new ${tok(t)} ${random.nextInt(t.length + 1)} ${if (random.nextInt(4) == 0) 0 else 1}"
            run.line(lines.last())
            val focus = random.nextInt(4)
            var last = ""
            repeat(OPS) {
                lines += if (focus < 3 && random.nextInt(4) == 0) sessionOp(random, run) else postedOp(random, run, focus, last)
                run.line(lines.last())
                if (lines.last().startsWith("post")) last = untok(lines.last().split(' ')[2])
            }
        }
        return lines
    }

    /**
     * Commits sent to the host whose replies come `~delay N` lines later, in the order sent, among cursor reports,
     * late ones, a password field, and now and then anything else.
     */
    private fun delayedCases(random: Random): List<String> {
        val lines = ArrayList<String>()
        val run = SessionRun(posted = true)
        repeat(SCRIPTS) {
            val t = text(random, 6)
            lines += "new ${tok(t)} ${random.nextInt(t.length + 1)} ${if (random.nextInt(4) == 0) 0 else 1}"
            run.line(lines.last())
            var last = ""
            repeat(OPS) {
                lines += when (random.nextInt(8)) {
                    0 -> sessionOp(random, run)
                    1 -> postedOp(random, run, 2, last)
                    2 -> "~delay ${random.nextInt(5)}"
                    else -> listOf(
                        "send ${tok(last)} ${tok(text(random, 2))}", "send ${tok(text(random, 2))} ${tok(text(random, 2))}", "report", "stash", "late",
                    ).random(random)
                }
                run.line(lines.last())
                if (lines.last().startsWith("post") || lines.last().startsWith("send")) last = untok(lines.last().split(' ')[2])
            }
        }
        return lines
    }

    /**
     * [focus] leans a script towards kept commits (0), settle waiters (1), posted commits (2, often over [last]) or a
     * kept write and a judge due in one tick (3).
     */
    private fun postedOp(random: Random, run: SessionRun, focus: Int, last: String): String {
        val length = run.e.text.length
        fun p() = random.nextInt(length + 1)
        fun t() = tok(text(random, 3))
        fun long() = tok(text(random, 12))
        fun timeout() = listOf(-1, 0, 100, 300, random.nextInt(500)).random(random)
        fun bit() = random.nextInt(2)
        val common = listOf("report", "stash", "late", "tick ${random.nextInt(1000)}", "pre ${formattedCase(random, run.session.composingText)}", "finishC")
        return when (focus) {
            // a dropped commit is kept only if no report comes within the wait
            0 -> return listOf(
                "drops ${if (random.nextInt(4) == 0) 0 else 1}", "put ${t()} -1", "put ${long()} -1", "put ${long()} -1", "tick ${random.nextInt(300, 1000)}",
                "tick ${random.nextInt(300, 1000)}", "ktick", "ktick", "ktick", "kwrite", "kwrite", "kwrite", "kbefore", "kchanged", "kcancel",
                "started ${if (random.nextInt(4) == 0) 0 else 1}", "judge", "report", "pre ${formattedCase(random, run.session.composingText)}", "finishC",
            ).random(random)
            3 -> return listOf(
                "drops 1", "put ${long()} -1", "put ${long()} -1", "kwrite", "kwrite", "tick ${random.nextInt(300, 1000)}", "ktick", "ktick", "report",
                "kbefore",
            ).random(random)
            1 -> listOf("wadd ${timeout()}", "wadd ${timeout()}", "wadd ${timeout()}", "wwake", "wwake", "wtick", "wtick", "wdrop", "sel ${p()} ${p()}", "put ${t()} -1")
            else -> listOf(
                "post ${tok(if (random.nextBoolean()) last else text(random, 2))} ${t()}", "post ${tok(last)} ${t()}", "postland ${tok(last)} ${t()}", "postland ${tok(last)} ${t()}", "land", "land", "land",
                "sens ${bit()}", "sens 1", "report", "report", "field ${random.nextInt(3)}", "lforget", "drops ${bit()}", "appSets ${tok(text(random, 6))}",
            )
        }.plus(common).random(random)
    }

    /** One piece or two with flags, the cursor anywhere in it; often the last one again or one longer, as typing goes. */
    private fun formattedCase(random: Random, last: FormattedText): String {
        val strings: List<String>
        val flags: List<Int>
        when {
            random.nextInt(8) == 0 -> return "-1"
            last.isNotEmpty() && random.nextInt(3) == 0 -> {
                strings = last.strings.toList()
                flags = last.flags.toList()
            }
            last.isNotEmpty() && random.nextInt(2) == 0 -> {
                strings = last.strings.toList().let { it.dropLast(1) + (it.last() + text(random, 1)) }
                flags = last.flags.toList()
            }
            else -> {
                strings = List(random.nextInt(1, 3)) { text(random, 3) }
                flags = strings.map { if (random.nextBoolean()) 0 else 8 }
            }
        }
        val length = strings.sumOf { it.length }
        val cursor = if (random.nextBoolean()) length else random.nextInt(-1, length + 1)
        return "$cursor" + strings.indices.joinToString("") { ",${flags[it]}${tok(strings[it])}" }
    }

    /** [focus] leans a script towards the code (1), pairs (2) or long commits a field refuses (3). */
    @Suppress("CyclomaticComplexMethod")
    private fun sessionOp(random: Random, run: SessionRun, focus: Int = 0, quiet: Boolean = false): String {
        val length = run.e.text.length
        fun p() = random.nextInt(length + 1)
        fun wide() = random.nextInt(-1, length + 2)
        fun t() = tok(text(random, 3))
        fun bit() = random.nextInt(2)
        fun ft() = formattedCase(random, run.session.composingText)
        if (quiet) {
            return when (random.nextInt(4)) {
                0 -> "put ${t()} -1"
                1 -> "back 1 0"
                2 -> "sel ${p()} ${p()}"
                else -> "del 1 0 1"
            }
        }
        if (focus > 0 && random.nextBoolean()) {
            return when (focus) {
                1 -> listOf("code ${ft()}", "code ${ft()}", "code ${ft()}", "report", "stash", "late", "appSelect ${p()} ${p()}")
                2 -> listOf("type ${tok(QUOTE_TEXT.random(random))}", "type ${tok(QUOTE_TEXT.random(random))}", "pback", "report", "back 1 0")
                else -> listOf("fails ${listOf("-", "0", "3", "5").random(random)}", "put ${tok(text(random, 8))} ${random.nextInt(-1, 4)}", "report")
            }.random(random)
        }
        return when (random.nextInt(46)) {
            in 0..3 -> "pre ${ft()}"
            4, 5 -> "voice ${ft()}"
            in 6..8 -> "code ${ft()}"
            9 -> "record ${ft()}"
            in 10..12 -> "put ${t()} ${random.nextInt(-1, 4)}"
            13 -> "around ${random.nextInt(3)} ${random.nextInt(3)} ${t()} ${random.nextInt(-1, 3)}"
            14 -> "leave ${bit()}"
            15 -> "finishC"
            16 -> "restart ${bit()}"
            17 -> "vrestart ${bit()} ${wide()} ${wide()}"
            in 18..21 -> "report"
            22 -> "stash"
            23 -> "late"
            24 -> "jump ${wide()} ${wide()} ${wide()} ${wide()}"
            25 -> "delsel"
            26 -> "offset ${random.nextInt(-2, 3)} ${random.nextInt(-2, 3)}"
            27 -> "sel ${wide()} ${wide()}"
            28 -> "from ${p()} ${p()}"
            29 -> "cancel"
            30 -> "del ${random.nextInt(3)} ${random.nextInt(3)} ${bit()}"
            31, 32 -> "back ${if (random.nextInt(4) == 0) 0 else 1} ${if (random.nextInt(6) == 0) 1 else 0}"
            33, 34 -> "type ${tok(PAIR_TEXT.random(random))}"
            35 -> listOf("pback", "pforget", "pcommitted ${tok(PAIR_TEXT.random(random) + PAIR_TEXT.random(random))} ${bit()} ${p()}")
                .random(random)
            36 -> listOf("judge", "tick ${random.nextInt(900)}", "on ${bit()}", "inline ${bit()}", "resetC", "changing").random(random)
            37 -> "${if (random.nextBoolean()) "bcode" else "acode"} ${if (random.nextInt(4) == 0) "null" else t()}"
            38 -> "quiet ${sessionOp(random, run, quiet = true)}"
            39, 40 -> "appSelect ${p()} ${p()}"
            41 -> "appSets ${tok(text(random, 6))}"
            42 -> p().let { from -> "appReplace $from ${random.nextInt(from, length + 1)} ${t()}" }
            43 -> "appDrop"
            44 -> "avail ${if (random.nextInt(4) == 0) 0 else 1}"
            else -> listOf(
                "drops ${if (random.nextInt(3) == 0) 1 else 0}", "reveal ${listOf("null", "0", "2").random(random)}",
                "snap ${bit()}", "fails ${listOf("-", "0", "3").random(random)}",
            ).random(random)
        }
    }

    /** An [EditingSession] over a [WatchedEditor] over a [FakeEditor], a line at a time; the line's state after it. */
    private inner class SessionRun(private val posted: Boolean = false) {
        var e = FakeEditor()
        var session = EditingSession(e)
        private var watched = WatchedEditor(e) {}
        private var now = 0L
        private var changed = 0
        private var fell = 0
        private var taken = ""
        private var paused = 0L
        private var seen = 0
        private val queue = ArrayDeque<IntArray>()
        private var kept = KeptCommits(session, { true }) {}
        private var started = true
        private var shown = 0
        private val settle = SettleWaiters { session.selection.settled }
        private var ids = 0
        private var woke = ""
        private val lastPosted = LastPosted()
        private val asked = ArrayDeque<PostedCommit>()
        private var sensitive = false
        private var field: Any? = Any()
        private var fieldNo = 1
        private var deleted = ""
        private var delay = 0
        private var lineNo = 0
        private var seq = 0
        private val sent = ArrayDeque<Pair<Int, PostedCommit>>()
        private val due = ArrayDeque<Int>()
        private var answered = ""
        private val postedField = object : LastPosted.Field {
            override val sensitive get() = this@SessionRun.sensitive
            override val composing get() = session.composing.isNotEmpty()

            override fun textBefore(length: Int) = e.textBeforeCursor(length)

            override fun delete(deletion: PostedCommit.Deletion) {
                deleted += "${deletion.count}${if (deletion.inCodePoints) "c" else "u"}"
                session.deleteSurrounding(deletion.count, 0, deletion.inCodePoints)
            }

            override fun commit(text: String) {
                kept.writeBeforeCommit()
                session.commitText(text)
            }
        }

        private fun waiter(id: Int): () -> Unit = {
            woke += "$id,"
            when (id % 4) {
                0 -> settle.drop()
                1 -> settle.add(now, 0, waiter(++ids))
            }
        }

        private fun land(asked: PostedCommit): String {
            if (!asked.lands(field)) return "x"
            lastPosted.putIn(asked, postedField, session.selection)
            return "in"
        }

        @Suppress("CyclomaticComplexMethod")
        private fun postedOp(f: List<String>): String? {
            fun i(k: Int) = f[k].toInt()
            fun b(k: Int) = f[k] == "1"
            return when (f[0]) {
                "kchanged" -> "-".also { kept.changed() }
                "ktick" -> "-".also { kept.tick(now) }
                "kwrite" -> "-".also { kept.write() }
                "kbefore" -> "-".also { kept.writeBeforeCommit() }
                "kcancel" -> "-".also { kept.cancel() }
                "started" -> "-".also { started = b(1) }
                "wadd" -> "-".also { settle.add(now, i(1).toLong(), waiter(++ids)) }
                "wwake" -> "-".also { settle.wake() }
                "wtick" -> "-".also { settle.tick(now) }
                "wdrop" -> "-".also { settle.drop() }
                "post" -> "-".also { asked.addLast(PostedCommit(field, untok(f[1]), untok(f[2]))) }
                "land" -> asked.removeFirstOrNull()?.let(::land) ?: "-"
                // as where the host answers at once
                "postland" -> land(PostedCommit(field, untok(f[1]), untok(f[2])))
                "sens" -> "-".also { sensitive = b(1) }
                "field" -> "-".also {
                    // 2: the same field restarted
                    if (i(1) < 2) {
                        field = if (i(1) == 0) null else Any()
                        fieldNo = if (i(1) == 0) 0 else fieldNo + 1
                        lastPosted.forget()
                    }
                }
                "lforget" -> "-".also { lastPosted.forget() }
                "~delay" -> "-".also { delay = i(1) }
                // the host answers in order: never before the one sent earlier
                "send" -> "${++seq}".also {
                    sent.addLast(seq to PostedCommit(field, untok(f[1]), untok(f[2])))
                    due.addLast(maxOf(lineNo + delay, due.lastOrNull() ?: 0))
                }
                else -> null
            }
        }

        private fun answer() {
            answered = ""
            while (due.isNotEmpty() && due.first() <= lineNo) {
                due.removeFirst()
                val (n, asked) = sent.removeFirst()
                answered += "$n${land(asked)},"
            }
            lineNo++
        }

        fun line(line: String): String {
            val f = line.split(' ')
            val out = if (f[0] == "quiet") watched.quietly { op(f.drop(1)) } else (if (posted) postedOp(f) else null) ?: op(f)
            if (posted) answer()
            val calls = e.calls.drop(seen).joinToString(" ; ") { esc(it) }
            seen = e.calls.size
            val s = session
            val sel = s.selection
            val composed = s.composingText
            return listOf(
                out, esc(e.text), e.owners, "${e.selectionStart} ${e.selectionEnd}", "${e.composingStart} ${e.composingEnd}",
                "${e.batchDepth} ${e.maxBatchDepth}", calls,
                "${sel.latest.start} ${sel.latest.end} ${sel.current.start} ${sel.current.end} ${sel.settled}",
                "${s.composing.start} ${s.composing.end} ${esc(composed.toString())}@${composed.cursor} ${s.kind}",
                "${s.codeInField} ${s.commitStart} ${s.cursorUpdateIndex} ${s.quoteLeftOpen} ${s.pairs.quoteOpen}",
                "${esc(s.commits.kept)} ${s.commits.isWaiting} $changed $fell _$taken $paused",
            ).let { state ->
                if (!posted) return@let state
                val shownNow = kept.shown?.let(::esc) ?: "null"
                state + "${kept.wakeAt} _$shownNow $shown $started ${s.commits.toWrite}\t${settle.wakeAt} _$woke\t${asked.size} $fieldNo $sensitive _$deleted\t${sent.size} $delay _$answered"
            }.joinToString("\t")
        }

        private fun start(text: String, cursor: Int, on: Boolean) {
            e = FakeEditor(text, cursor, false)
            now = 0
            changed = 0
            fell = 0
            taken = ""
            paused = 0
            seen = 0
            queue.clear()
            watched = WatchedEditor(e) { changed++ }
            session = EditingSession(watched, commitPiece = PIECE, pause = { paused += it })
            session.commits.on = on
            session.commits.clock = { now }
            session.codeFellBack = { fell++ }
            session.provisionalTaken = { taken += it.name[0] }
            if (posted) {
                started = true
                shown = 0
                kept = KeptCommits(session, { started }) { shown++ }
                session.commits.changed = { kept.changed() }
                settle.drop()
                ids = 0
                woke = ""
                lastPosted.forget()
                asked.clear()
                sensitive = false
                field = Any()
                fieldNo = 1
                deleted = ""
                delay = 0
                lineNo = 0
                seq = 0
                sent.clear()
                due.clear()
                answered = ""
            }
        }

        private fun report(u: CursorUpdate) = when (u) {
            CursorUpdate.None -> "none"
            CursorUpdate.ResetIfNotEmpty -> "reset"
            CursorUpdate.FocusOutIn -> "focus"
            is CursorUpdate.MovePreeditCursor -> "move ${u.codePointPosition} ${u.updateIndex}"
        }

        private fun formatted(token: String): FormattedText {
            val p = token.split(',')
            val pieces = p.drop(1)
            return FormattedText(
                pieces.map { untok(it.substring(it.indexOf('='))) }.toTypedArray(),
                pieces.map { it.substringBefore('=').toInt() }.toIntArray(),
                p[0].toInt(),
            )
        }

        @Suppress("CyclomaticComplexMethod", "LongMethod")
        private fun op(f: List<String>): String {
            fun i(k: Int) = f[k].toInt()
            fun s(k: Int) = untok(f[k])
            fun b(k: Int) = f[k] == "1"
            fun maybe(k: Int) = f[k].takeIf { it != "null" }?.let(::untok)
            val session = session
            return when (f[0]) {
                "new" -> "-".also { start(s(1), i(2), b(3)) }
                "pre" -> "-".also { session.updateComposingText(formatted(f[1])) }
                "voice" -> "-".also { session.updateComposingText(formatted(f[1]), provisional = true) }
                "code" -> "${session.writeCode(formatted(f[1]))}"
                "record" -> "-".also { session.setComposingText(formatted(f[1])) }
                "put" -> esc(session.commitText(s(1), i(2)))
                "around" -> "-".also { session.replaceAround(i(1), i(2), s(3), i(4)) }
                "leave" -> "-".also { session.leaveComposition(b(1)) }
                "finishC" -> "-".also { session.finishComposition() }
                "resetC" -> "-".also { session.resetComposingState() }
                "restart" -> "-".also { session.codeRestarted(b(1)) }
                "vrestart" -> "-".also { session.provisionalRestarted(b(1), i(2), i(3)) }
                "report" -> report(session.onCursorUpdate(e.selectionStart, e.selectionEnd, e.composingStart, e.composingEnd))
                "stash" -> "-".also { queue.addLast(intArrayOf(e.selectionStart, e.selectionEnd, e.composingStart, e.composingEnd)) }
                "late" -> queue.removeFirstOrNull()?.let { report(session.onCursorUpdate(it[0], it[1], it[2], it[3])) } ?: "-"
                "jump" -> report(session.onCursorUpdate(i(1), i(2), i(3), i(4)))
                "delsel" -> "-".also { session.deleteSelection() }
                "offset" -> "-".also { session.applySelectionOffset(i(1), i(2)) }
                "sel" -> "-".also { session.select(i(1), i(2)) }
                "from" -> "-".also { session.selectFrom(i(1), i(2)) }
                "cancel" -> "-".also { session.cancelSelection() }
                "del" -> "-".also { session.deleteSurrounding(i(1), i(2), b(3)) }
                "back" -> "${session.backspace(EditorTraits(acceptsDeleteSurrounding = b(1), isRawKeyInput = b(2)))}"
                "type" -> "${session.pairs.type(s(1))}"
                "pcommitted" -> "-".also { session.pairs.committed(s(1), i(2), i(3)) }
                "pback" -> "-".also { session.pairs.backspace() }
                "pforget" -> "-".also { session.pairs.forget() }
                "judge" -> "-".also { session.judgeCommit() }
                "tick" -> "-".also { now += i(1) }
                "on" -> "-".also { session.commits.on = b(1) }
                "inline" -> "-".also { session.inlineCompletion = b(1) }
                "changing" -> "-".also { watched.changing() }
                "bcode" -> session.beforeCode(maybe(1))?.let(::esc) ?: "null"
                "acode" -> session.afterCode(maybe(1))?.let(::esc) ?: "null"
                else -> apply(e, f.joinToString(" "))
            }
        }
    }

    companion object {
        const val FLAGS = 14
        const val SEED = 20261208
        const val COUNT = 800
        const val SCRIPTS = 300
        const val OPS = 24
        const val TRIM = 6
        const val PIECE = 4
        const val AROUND = 100
        private val APP_NAMES = listOf("a", "b", "c", "d", "e")

        /** Emoji ZWJ, flags (an odd count too), keycaps, skin tones, combining marks, Hangul, CRLF, unpaired surrogates. */
        private val GRAPHEMES = listOf(
            "", "a\uD83D\uDC68\u200D\uD83D\uDC69\u200D\uD83D\uDC67b", "\uD83C\uDDE8\uD83C\uDDF3\uD83C\uDDFA\uD83C\uDDF8\uD83C\uDDEF",
            "1\uFE0F\u20E3#\u20E3", "\uD83D\uDC4D\uD83C\uDFFDx\uD83C\uDFFD", "e\u0301\u0301a", "\u4E2D\u0301", "\u1100\u1161\u11A8\uAC00\u11A8\uAC01\u1161",
            "a\r\n\n\rb\r\u0301", "\uD83D\u0301\uDE00\u0301", "\uFFFD\u0301", "\u0600\u0661\u0915\u093F", "a\u200Db\u200D",
            "\uD83D\uDE00\u200Da\u2764\uFE0F", "\uD83C\uDFF4\uDB40\uDC67\uDB40\uDC62\uDB40\uDC65\uDB40\uDC6E\uDB40\uDC67\uDB40\uDC7Fz",
            "\uD83D\uDC69\uD83C\uDFFD\u200D\uD83D\uDCBB",
        )

        /**
         * Assigned in Unicode 15.0 (Java 21's tables) and not where Rust's newer ones differ: no Indic conjunct (GB9c,
         * Unicode 15.1), for which a whole-range sweep found the two apart besides Java taking unassigned ones as controls.
         */
        private val CLUSTER_PIECES = listOf(
            "a", "1", "#", "\u4E2D", "\r", "\n", "\u0001", "\u0301", "\u200D", "\u200C", "\uFE0F", "\u20E3", "\uD83D\uDE00", "\uD83D\uDC4D",
            "\uD83C\uDFFD", "\uD83C\uDDE8", "\uD83C\uDDF3", "\u2764", "\u1100", "\u1161", "\u11A8", "\uAC00", "\uAC01", "\u0600", "\u093F",
            "\u0915", "\u0E33", "\uDB40\uDC67", "\uDB40\uDC7F", "\uD83C\uDFF4", "\uD83D", "\uDE00", "\uFFFD",
        )
        /** Openers, closers, quotes either way, an ideographic space, and text after a closer. */
        private val PAIR_TEXT = listOf(
            "(", ")", "\"", "\u201C", "\u201D", "\u2018", "\u2019", "\u300C", "\u300D", "\u300A", "a", "\u3002", ")a", "\u201D\u3002",
            "\uFF02", "\u3000",
        )
        // fix/swipe-pair's AutoPairsTest cases: in place, stepped over, taken back, beside words, nested, refused
        private val WHOLE_PAIRS by lazy {
            fun type(text: String) = "type ${tok(text)}"
            listOf(
                "|" to listOf("report", type("\u201C\u201D"), "report", "put ${tok("好")} -1", type("\u201D"), "report"),
                "|" to listOf("report", type("\uFF08\uFF09"), "report", "pback", "back 1 0"),
                "|词" to listOf("report", type("\u300A\u300B"), "report"),
                "hi|" to listOf("report", type("\"\""), "report"),
                "|" to listOf("report", type("\""), "report", type("\"\""), "report", type("\""), type("\""), "report"),
                "abc|" to listOf("sel 0 3", type("()"), "report", type("(好)")),
            )
        }
        private val QUOTE_TEXT = listOf("\u201C", "\u2018", "\u201D", "\u2019", "(", ")", "\"")
        private val PIECES = listOf("a", "b", "x", "中", "文", "。", "😀", "\uD83D", "\uDE00")

        fun text(random: Random, most: Int) = buildString { repeat(random.nextInt(most + 1)) { append(PIECES.random(random)) } }

        /** Surrogates as `\uXXXX`, so an unpaired one survives the file; the pieces hold no space, tab or backslash. */
        fun esc(s: CharSequence) = buildString { s.forEach { if (it.isSurrogate()) append("\\u%04X".format(it.code)) else append(it) } }

        fun tok(s: String) = "=" + esc(s)

        fun untok(t: String): String {
            val s = t.removePrefix("=")
            return buildString {
                var i = 0
                while (i < s.length) {
                    if (s.startsWith("\\u", i)) {
                        append(s.substring(i + 2, i + 6).toInt(16).toChar())
                        i += 6
                    } else {
                        append(s[i++])
                    }
                }
            }
        }
    }
}
