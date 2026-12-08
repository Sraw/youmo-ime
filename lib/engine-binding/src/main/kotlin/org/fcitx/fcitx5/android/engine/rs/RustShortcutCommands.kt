/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.host.HostCore
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutCommands
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutCommands.Said
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import java.util.Calendar
import java.util.WeakHashMap

/**
 * What 恢复 puts back, kept by the board crate's `ClearedText` through plain JNI (the ffi crate's `edit_door.rs`), as
 * ime-core's [ClearedText]. Main thread only; nothing calls back. Where the library did not load nothing is kept.
 */
class RustClearedText {
    // at the first call, not with the service: by then the library is loaded off the main thread
    internal val handle: Long by lazy {
        if (TouchLibrary.loaded) make().also { made -> Cleaner.getCleaner().register(this) { release(made) } } else NOT_LOADED
    }

    // a field is a number there; EditorInfo has no equals, so each is told apart by identity
    private val numbers = WeakHashMap<Any, Long>()
    private var last = 0L

    internal fun numberOf(field: Any): Long = numbers.getOrPut(field) { ++last }

    /** What was being typed at the last clear that kept it: remembering one forgets any before. */
    internal var typed: HostCore.Retyping? = null

    private fun call(op: Int, field: Long = 0, selection: Boolean = false, read: String? = null): Boolean {
        if (handle == NOT_LOADED) return false
        TouchLibrary.checkThread()
        return call(handle, op, field, if (selection) 1 else 0, read) == 1
    }

    fun forget() {
        typed = null
        call(FORGET)
    }

    /** [ClearedText.deleting]. */
    fun deleting(field: Any, selection: Boolean, read: (before: Int, after: Int) -> ClearedText.Read?) {
        val number = numberOf(field)
        val now = if (call(READS, number, selection)) read(ClearedText.READ_BEFORE, ClearedText.READ_AFTER) else null
        call(DELETING, number, selection, now?.let { packed(it.field, it.at) })
    }

    /** [ClearedText.edited]. */
    fun edited() {
        call(EDITED)
    }

    /** [ClearedText.moved]. */
    fun moved() {
        call(MOVED)
    }

    private external fun call(handle: Long, op: Int, field: Long, selection: Int, read: String?): Int

    internal companion object {
        const val NOT_LOADED = 0L

        // edit_door.rs's
        private const val FORGET = 0
        private const val EDITED = 1
        private const val MOVED = 2
        private const val READS = 3
        private const val DELETING = 4

        @JvmStatic private external fun make(): Long
        @JvmStatic private external fun release(handle: Long)
    }
}

/**
 * What a key's shortcut does to the field, decided by the board crate's `shortcut_commands` through plain JNI, as ime-core's
 * [KeyShortcutCommands]. Main thread only. It keeps nothing but [cleared], which no callback finds in use: an edit made
 * from one tells it so at once. Where the library did not load nothing is run.
 */
class RustShortcutCommands(
    private val cleared: RustClearedText,
    private val calendar: () -> Calendar,
    private val port: KeyShortcutCommands.Port,
) {
    fun run(shortcut: KeyShortcut) = when (shortcut) {
        is KeyShortcut.Text -> call(RUN, (if (shortcut.variables) "v" else "t") + shortcut.text)
        is KeyShortcut.Command -> call(RUN, "c" + shortcut.command.key)
        KeyShortcut.None -> {}
    }

    /** [KeyShortcutCommands.clear]. */
    fun clear(typing: HostCore.Retyping?, field: Any? = port.field) {
        if (field == null || field !== port.field) return
        if (typing?.keys != null) cleared.typed = typing
        call(if (typing == null) CLEAR else if (typing.keys != null) CLEAR_TYPED else CLEAR_LOST)
    }

    fun restore() = call(RESTORE)

    private var quiet = 0
    private var batches = 0

    private fun call(op: Int, arg: String? = null) {
        if (cleared.handle == RustClearedText.NOT_LOADED) return
        TouchLibrary.checkThread()
        val (quiet, batches) = quiet to batches
        try {
            run(cleared.handle, op, arg)
        } finally {
            // left open by a callback that threw
            while (this.batches > batches) batch(false)
            while (this.quiet > quiet) quiet(false)
        }
    }

    private fun batch(begins: Boolean) {
        batches += if (begins) 1 else -1
        if (begins) port.editor.beginBatch() else port.editor.endBatch()
    }

    private fun quiet(on: Boolean) {
        quiet += if (on) 1 else -1
        port.quiet(on)
    }

    // what edit_door.rs calls, by these names and signatures

    private fun ask(what: Int): Long = when (what) {
        ASK_FIELD -> port.field?.let(cleared::numberOf) ?: 0
        ASK_SELECTION -> packed(port.selection)
        ASK_NOW -> clockNumber(calendar())
        else -> {
            val on = when (what) {
                ASK_CONNECTED -> port.connected
                ASK_RAW_KEYS -> port.rawKeys
                ASK_SENSITIVE -> port.sensitive
                ASK_COPY_SAID -> port.copySaid
                else -> port.typing
            }
            if (on) 1 else 0
        }
    }

    private fun text(what: Int, limit: Int): String? = when (what) {
        TEXT_BEFORE -> port.textBefore(limit)
        TEXT_AFTER -> port.textAfter(limit)
        else -> port.selectedText()
    }

    private fun act(what: Int, a: Int, b: Int, text: String?) {
        when (what) {
            ACT_SAY -> port.say(Said.entries[a], if (b != 0) ::restore else null)
            ACT_COMMIT -> port.commit(text.orEmpty())
            ACT_QUIET -> quiet(a != 0)
            ACT_PAST_SESSION -> port.changedPastSession()
            ACT_MENU -> port.menu(EditPlan.Menu.entries[a])
            ACT_FIELD_EDGE -> port.fieldEdge(start = a != 0, shift = b != 0)
            ACT_RETYPE -> cleared.typed?.let { typed -> port.retype(typed) { port.say(Said.NothingToRestore) } }
            ACT_PASS -> port.pass(checkNotNull(KeyCommand.ofKey(text.orEmpty())))
            ACT_BATCH -> batch(begins = a != 0)
            ACT_SELECT -> port.editor.setSelection(a, b)
            ACT_COMMIT_TEXT -> port.editor.commitText(text.orEmpty(), 1)
            else -> port.editor.deleteSurroundingText(a, b, false)
        }
    }

    private external fun run(cleared: Long, op: Int, arg: String?)

    private companion object {
        // edit_door.rs's
        const val RUN = 0
        const val CLEAR = 1
        const val CLEAR_TYPED = 2
        const val CLEAR_LOST = 3
        const val RESTORE = 4
        const val ASK_FIELD = 0
        const val ASK_SELECTION = 1
        const val ASK_CONNECTED = 2
        const val ASK_RAW_KEYS = 3
        const val ASK_SENSITIVE = 4
        const val ASK_COPY_SAID = 5
        const val ASK_NOW = 7
        const val TEXT_BEFORE = 0
        const val TEXT_AFTER = 1
        const val ACT_SAY = 0
        const val ACT_COMMIT = 1
        const val ACT_QUIET = 2
        const val ACT_PAST_SESSION = 3
        const val ACT_MENU = 4
        const val ACT_FIELD_EDGE = 5
        const val ACT_RETYPE = 6
        const val ACT_PASS = 7
        const val ACT_BATCH = 8
        const val ACT_SELECT = 9
        const val ACT_COMMIT_TEXT = 10
    }
}
