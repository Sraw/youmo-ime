/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.host.HostCore
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutCommands.Said
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.Calendar

class KeyShortcutCommandsTest {

    private val did = mutableListOf<String>()
    private var editor = FakeEditor()
    private var field: Any? = Any()
    private var connected = true
    private var rawKeys = false
    private var typing = false
    private var retypes = true
    private var undo: (() -> Unit)? = null

    private val commands = KeyShortcutCommands(ClearedText(), { Calendar.getInstance() }, object : KeyShortcutCommands.Port {
        override val field get() = this@KeyShortcutCommandsTest.field
        override val selection get() = CursorRange(editor.selectionStart, editor.selectionEnd)
        override val editor get() = this@KeyShortcutCommandsTest.editor
        override val connected get() = this@KeyShortcutCommandsTest.connected
        override fun textBefore(limit: Int) = editor.textBeforeCursor(limit)?.toString()
        override fun textAfter(limit: Int) = editor.textAfterCursor(limit)?.toString()
        override fun selectedText() = editor.text.substring(editor.selectionStart, editor.selectionEnd)
        override val rawKeys get() = this@KeyShortcutCommandsTest.rawKeys
        override val sensitive = false
        override val copySaid = true
        override val typing get() = this@KeyShortcutCommandsTest.typing
        override fun say(said: Said, undo: (() -> Unit)?) {
            did += "say $said${if (undo != null) " undo" else ""}"
            this@KeyShortcutCommandsTest.undo = undo
        }
        override fun commit(text: String) {
            did += "commit $text"
        }
        override fun quietly(block: () -> Unit) {
            did += "quietly"
            block()
        }
        override fun changedPastSession() {
            did += "moved"
        }
        override fun menu(action: EditPlan.Menu) {
            did += "menu $action"
        }
        override fun fieldEdge(start: Boolean, shift: Boolean) {
            did += "edge ${if (start) "start" else "end"}${if (shift) " shift" else ""}"
        }
        override fun retype(typed: HostCore.Retyping, failed: () -> Unit) {
            did += "retype ${typed.im}"
            if (!retypes) failed()
        }
        override fun pass(command: KeyCommand) {
            did += "pass $command"
        }
    })

    private fun run(command: KeyCommand) = commands.run(KeyShortcut.Command(command))

    @Test
    fun aTextIsCommittedAndAnEmptyOneIsNot() {
        commands.run(KeyShortcut.Text("hi"))
        commands.run(KeyShortcut.Text("\$nothing", variables = true))
        commands.run(KeyShortcut.None)
        assertEquals(listOf("commit hi"), did)
    }

    @Test
    fun copyAndCutInAnEmptyFieldSaySoAndTakeNothing() {
        run(KeyCommand.Copy)
        run(KeyCommand.Cut)
        assertEquals(listOf("say NothingToCopy", "say NothingToCut"), did)
    }

    @Test
    fun copyInAFieldNotReadTakesItWhole() {
        editor = FakeEditor("abc")
        connected = false
        run(KeyCommand.Copy)
        assertEquals(listOf("quietly", "moved", "menu SelectAll", "menu Copy"), did.take(4))
        assertEquals("say TextCopied", did.last())
    }

    @Test
    fun aSelectionIsCopiedQuietlyAndCutAsIs() {
        editor = FakeEditor("abc").apply { setSelection(0, 2) }
        run(KeyCommand.Copy)
        assertEquals(listOf("quietly", "moved", "menu Copy", "say TextCopied"), did)
        did.clear()
        editor = FakeEditor("abc").apply { setSelection(0, 2) }
        run(KeyCommand.Cut)
        assertEquals(listOf("moved", "menu Cut"), did)
    }

    @Test
    fun aClearIsSaidWithUndoAndPutBack() {
        editor = FakeEditor("hello")
        run(KeyCommand.Clear)
        assertEquals("", editor.text)
        assertEquals("say FieldCleared undo", did.last())
        did.clear()
        undo!!()
        assertEquals("hello", editor.text)
        assertEquals(listOf("moved"), did)
    }

    @Test
    fun nothingIsPutBackOverWhatIsTypedNorWithNoClearKept() {
        run(KeyCommand.Restore)
        editor = FakeEditor("hello")
        run(KeyCommand.Clear)
        typing = true
        did.clear()
        run(KeyCommand.Restore)
        assertEquals(listOf("say NothingToRestore"), did)
        assertEquals("", editor.text)
    }

    @Test
    fun aClearOnceInputMovedOnIsNotDone() {
        editor = FakeEditor("hello")
        val before = field
        field = Any()
        commands.clear(null, before)
        field = null
        commands.clear(null)
        assertEquals(emptyList<String>(), did)
        assertEquals("hello", editor.text)
    }

    @Test
    fun whatWasTypedIsTypedAgainOrSaidGone() {
        editor = FakeEditor("hello")
        commands.clear(HostCore.Retyping("pinyin", emptyList()))
        assertEquals(listOf("say FieldCleared undo"), did)
        did.clear()
        retypes = false
        undo!!()
        assertEquals(listOf("retype pinyin", "say NothingToRestore"), did)
    }

    @Test
    fun typingWithNoKeysKeptIsSaidClearedWithNoUndo() {
        commands.clear(HostCore.Retyping("pinyin", null))
        assertEquals(listOf("say FieldCleared"), did)
    }

    @Test
    fun aFieldEdgeIsSentAndATerminalSelectsNothing() {
        editor = FakeEditor("abc").apply { setSelection(1, 2) }
        run(KeyCommand.FieldStart)
        run(KeyCommand.SelectToEnd)
        assertEquals(listOf("edge start", "moved", "edge end shift"), did)
        assertEquals(1, editor.selectionStart)
        did.clear()
        rawKeys = true
        run(KeyCommand.SelectToStart)
        assertEquals(listOf("say CannotSelectHere"), did)
    }

    @Test
    fun theCommandsThatDecideNothingOfTheFieldArePassedOn() {
        run(KeyCommand.SelectAll)
        run(KeyCommand.Paste)
        run(KeyCommand.HideKeyboard)
        run(KeyCommand.SwipeSelect)
        run(KeyCommand.StrokeHeng)
        assertEquals(listOf("menu SelectAll", "pass Paste", "pass HideKeyboard"), did)
    }
}
