/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** `mine.mb` as read and `mine.used`, and what each change makes of them; null where nothing is to be written. */
class QuickPhraseStore(val mine: QuickPhraseMine, val used: Map<QuickPhraseEntry, Long>) {

    /** Null for a duplicate; if [old] is gone meanwhile (deleted from the keyboard), [new] is added. */
    fun put(old: QuickPhraseEntry?, new: QuickPhraseEntry, now: Long): QuickPhraseStore? {
        val entries = mine.entries
        val at = old?.let(::indexOf) ?: -1
        if (entries.withIndex().any { (i, e) -> i != at && e.sameAs(new) }) return null
        return with(if (at >= 0) entries.toMutableList().also { it[at] = new } else entries + new, used + (new.unfiled to now))
    }

    class Removed(val entry: QuickPhraseEntry, val index: Int, val usedAt: Long?)

    fun remove(entry: QuickPhraseEntry): Pair<QuickPhraseStore, Removed>? {
        val index = indexOf(entry)
        val there = mine.entries.getOrNull(index) ?: return null
        return with(mine.entries.filterIndexed { i, _ -> i != index }) to Removed(there, index, used[there.unfiled])
    }

    /** Null where one the same was added meanwhile, which is kept; its folder deleted meanwhile is made again. */
    fun restore(removed: Removed): QuickPhraseStore? {
        if (mine.entries.any { it.sameAs(removed.entry) }) return null
        val entries = mine.entries.toMutableList().also { it.add(removed.index.coerceIn(0, it.size), removed.entry) }
        return with(entries, removed.usedAt?.let { used + (removed.entry.unfiled to it) } ?: used)
    }

    /** `mine.used` alone to write. */
    fun used(entry: QuickPhraseEntry, at: Long): QuickPhraseStore? =
        if (indexOf(entry) < 0) null else with(used = used + (entry.unfiled to at))

    fun addFolder(name: String): QuickPhraseStore? {
        require(QuickPhraseFiles.validFolder(name)) { "no folder name: $name" }
        return if (name in mine.folders) null else with(folders = mine.folders + name)
    }

    fun renameFolder(old: String, new: String): QuickPhraseStore? {
        require(QuickPhraseFiles.validFolder(new)) { "no folder name: $new" }
        if (old !in mine.folders || (new != old && new in mine.folders)) return null
        return with(moved(old, new), folders = mine.folders.map { if (it == old) new else it })
    }

    /** Its entries are kept out of any folder, and how many. */
    fun deleteFolder(name: String): Pair<QuickPhraseStore, Int>? =
        if (name !in mine.folders) null else with(moved(name, ""), folders = mine.folders - name) to mine.entries.count { it.folder == name }

    /** [keyless]: added with an all-Chinese key, now their note. */
    data class Imported(val added: Int, val duplicates: Int, val tooLong: Int, val badKey: Int = 0, val keyless: Int = 0, val overLimit: Int = 0)

    fun import(bytes: ByteArray): Pair<QuickPhraseStore?, Imported> {
        val file = QuickPhraseFiles.parse(bytes)
        val size = mine.entries.size
        val merged = QuickPhraseFiles.merge(mine.entries, file.entries, mine.folders, file.folders)
        // a list already past the limit (older) is kept whole, nothing added
        val entries = merged.entries.take(maxOf(MAX_ENTRIES, size))
        val added = entries.subList(size, entries.size)
        val out = if (added.isEmpty() && merged.folders == mine.folders) null else with(entries, folders = merged.folders)
        return out to Imported(added.size, merged.duplicates, merged.tooLong, merged.badKey, added.count { it.keyless }, merged.entries.size - entries.size)
    }

    fun mineText(): String = QuickPhraseFiles.formatMine(mine.entries, mine.folders)

    /** A changed or deleted one leaves no line. */
    fun usedText(): String = QuickPhraseFiles.formatUsed(used, mine.entries)

    // folder aside: the keyboard's entry, from a read before the page moved it, still finds it
    private fun indexOf(entry: QuickPhraseEntry) = mine.entries.indexOfFirst { it.unfiled == entry.unfiled }

    private fun moved(from: String, to: String) = mine.entries.map { if (it.folder == from) it.copy(folder = to) else it }

    private fun with(entries: List<QuickPhraseEntry> = mine.entries, used: Map<QuickPhraseEntry, Long> = this.used, folders: List<String> = mine.folders) =
        QuickPhraseStore(QuickPhraseMine(entries, folders), used)

    companion object {
        /** Each use and change rewrites the whole file, which a million short lines (8 MB) would make seconds a tap. */
        const val MAX_ENTRIES = 5000
    }
}
