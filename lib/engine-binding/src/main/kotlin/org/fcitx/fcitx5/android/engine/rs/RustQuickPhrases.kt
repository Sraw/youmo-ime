/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.io.IOException
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.host.QuickPhraseStore

/**
 * A change of the user's quick phrases, as [QuickPhraseStore] makes it, by the host crate's `quickphrase_store` through
 * panel_door.rs: [mine] and [used] the two files as they are, null for one not there; on any thread. What it answers is what
 * to write. Where the library did not load nothing is: a change says so, for one written by no rule could lose the rest.
 */
class RustQuickPhrases(private val mine: ByteArray?, private val used: String?) {
    /** [mine] null where only the times changed. */
    class Write(val mine: String?, val used: String)

    private fun <T> change(op: Int, values: Packed.() -> Unit, read: Packed.Reader.(Write?) -> T): T {
        val told = KeyPolicyDoor.ask(op) { text(mine?.let { String(it, Charsets.ISO_8859_1) }).text(used).values() } ?: throw IOException("The engine library did not load")
        val mine = told.text()
        return told.read(told.text()?.let { Write(mine, it) })
    }

    private fun Packed.entry(e: QuickPhraseEntry) = text(e.key).text(e.content).text(e.note).text(e.folder)

    /** [QuickPhraseStore.put]. */
    fun put(old: QuickPhraseEntry?, new: QuickPhraseEntry, now: Long): Write? = change(160, {
        flag(old != null)
        old?.let { entry(it) }
        entry(new).number(now)
    }) { it }

    /** [QuickPhraseStore.remove]. */
    fun remove(entry: QuickPhraseEntry): Pair<Write, QuickPhraseStore.Removed>? = change(161, { entry(entry) }) { write ->
        write?.let { w -> number().let { at -> w to QuickPhraseStore.Removed(QuickPhraseEntry(text()!!, text()!!, text()!!, text()!!), at, text()?.toLong()) } }
    }

    /** [QuickPhraseStore.restore]. */
    fun restore(removed: QuickPhraseStore.Removed): Write? = change(162, { entry(removed.entry).number(removed.index).text(removed.usedAt?.toString()) }) { it }

    /** [QuickPhraseStore.used]. */
    fun used(entry: QuickPhraseEntry, at: Long): Write? = change(163, { entry(entry).number(at) }) { it }

    /** [QuickPhraseStore.addFolder]. */
    fun addFolder(name: String): Write? = change(164, { text(name) }) { it }

    /** [QuickPhraseStore.renameFolder]. */
    fun renameFolder(old: String, new: String): Write? = change(165, { text(old).text(new) }) { it }

    /** [QuickPhraseStore.deleteFolder]. */
    fun deleteFolder(name: String): Pair<Write, Int>? = change(166, { text(name) }) { write -> write?.let { it to number() } }

    /** [QuickPhraseStore.import]. */
    fun import(bytes: ByteArray): Pair<Write?, QuickPhraseStore.Imported> = change(167, { text(String(bytes, Charsets.ISO_8859_1)) }) {
        it to QuickPhraseStore.Imported(number(), number(), number(), number(), number(), number())
    }
}
