/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.replay
import org.fcitx.fcitx5.android.engine.rs.ffi.replayCheck
import org.fcitx.fcitx5.android.input.editing.EditingSession
import org.fcitx.fcitx5.android.input.editing.EditorKeyPolicy
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/**
 * youmo-replay's cases through this binding: the Rust core called by UniFFI on the JVM answers each layer's scripts
 * byte for byte as `cargo test` does; iOS and HarmonyOS run the same check through theirs, and play the doors' scripts
 * (parity/doors, replay/src/doors.rs) whose answers are Android's: held here to Kotlin's session, which
 * `-Pparity.record=true` records them from, and to the app's own door.
 */
class RustReplayTest {
    private val repo = File(System.getProperty("parity.dir") ?: "../engine-rs/parity").absoluteFile.resolve("../../..")

    @Test
    fun everyCaseReplaysAsItsGoldenFile() {
        val report = replayCheck(repo.path)
        assertEquals(report, "replay 163 cases, 0 failed", report.lines().last())
    }

    @Test
    fun oneScriptReplaysThroughTheBinding() {
        val dump = File(repo, "lib/engine-rs/parity/host/case-0.tsv").readText()
        val script = dump.lines().filter { l -> listOf("@", ">", "?", "#", "tick ").any { l.startsWith(it) } }
        assertEquals(dump, replay("host", script.joinToString("\n"), repo.path))
    }

    @Test
    fun theEditingDoorsScriptsAreAnsweredByKotlinsSession() = doors(record = System.getProperty("parity.record") == "true") { KotlinDoor(it) }

    @Test
    fun theEditingDoorsScriptsAreAnsweredByTheAppsDoor() = doors(record = false) { RustDoor(it) }

    private fun doors(record: Boolean, door: (FakeEditor) -> Door) = listOf("editing", "pairs").forEach { name ->
        val file = File(repo, "lib/engine-rs/parity/doors/$name.txt")
        val expected = file.readText()
        val played = play(expected.lines().filter { it.isNotEmpty() && !it.startsWith("=") }, door)
        if (record) file.writeText(played) else assertEquals(name, expected, played)
    }

    private interface Door {
        fun commit(text: String)
        fun takeBack(codePoints: Int)

        /** False where the app sends the field a Delete key. */
        fun backspace(): Boolean
        fun type(text: String): Boolean
        fun moved(field: FakeEditor): Boolean
    }

    private class KotlinDoor(field: FakeEditor) : Door {
        private val s = EditingSession(field, pause = {}).apply { selection.resetTo(field.selectionStart, field.selectionEnd) }
        override fun commit(text: String) { s.commitText(text) }
        override fun takeBack(codePoints: Int) = s.deleteSurrounding(codePoints, 0, true)
        override fun backspace(): Boolean { s.pairs.backspace(); return s.backspace(EditorTraits()) }
        override fun type(text: String) = s.pairs.type(text)
        override fun moved(field: FakeEditor) =
            s.onCursorUpdate(field.selectionStart, field.selectionEnd, -1, -1) != EditingSession.CursorUpdate.None
    }

    private class RustDoor(field: FakeEditor) : Door {
        private val s = RustEditing(field).apply { selection.resetTo(field.selectionStart, field.selectionEnd) }
        override fun commit(text: String) { s.commitText(text) }
        override fun takeBack(codePoints: Int) = s.deleteSurrounding(codePoints, 0, true)
        override fun backspace(): Boolean { s.pairs.backspace(); return s.backspace(EditorTraits()) }
        override fun type(text: String) = s.pairs.type(text)
        override fun moved(field: FakeEditor) =
            s.onCursorUpdate(field.selectionStart, field.selectionEnd, -1, -1) != RustEditing.CursorUpdate.None
    }

    private fun play(script: List<String>, door: (FakeEditor) -> Door) = buildString {
        var field = FakeEditor("")
        var d = door(field)
        for (line in script) {
            appendLine(line)
            val op = line.substringBefore(' ')
            val rest = line.substringAfter(' ', "")
            if (op == "#") continue
            var told = ""
            when (op) {
                "field" -> {
                    field = FakeEditor(rest.replace("|", ""), rest.indexOf('|'))
                    d = door(field)
                }
                "reply" -> {
                    val back = rest.substringBefore(' ').toInt()
                    if (back > 0) d.takeBack(back)
                    rest.substringAfter(' ', "").takeIf { it.isNotEmpty() }?.let(d::commit)
                }
                "back" -> if (!d.backspace()) field.deleteKey()
                "type" -> if (!d.type(rest)) d.commit(rest)
                "tap", "tell" -> {
                    if (op == "tap") rest.split(' ').map(String::toInt).let { field.appSelect(it.first(), it.last()) }
                    told = if (d.moved(field)) "user " else "own "
                }
                "enter" -> when (val does = EditorKeyPolicy.onReturn(EditorTraits(imeAction = rest.toIntOrNull()))) {
                    is EditorKeyPolicy.ReturnAction.PerformEditorAction -> told = "action ${does.actionId} "
                    else -> field.insert("\n")
                }
                else -> error(line)
            }
            appendLine("= $told${shown(field)}")
        }
    }

    // the app's part: what its view does for the keys it is sent
    private fun FakeEditor.deleteKey() {
        val from = if (selectionStart == selectionEnd) text.offsetByCodePoints(selectionStart, -1) else selectionStart
        replace(from, selectionEnd, "")
    }

    private fun FakeEditor.insert(text: String) = replace(selectionStart, selectionEnd, text)

    private fun FakeEditor.replace(from: Int, to: Int, with: String) {
        appReplace(from, to, with)
        appSelect(from + with.length)
    }

    private fun shown(f: FakeEditor): String {
        val (a, b) = f.selectionStart to f.selectionEnd
        val at = if (a == b) "|" else "[${f.text.substring(a, b)}]"
        return (f.text.take(a) + at + f.text.drop(b)).replace("\n", "\\n")
    }
}
