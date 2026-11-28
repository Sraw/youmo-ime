/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry

/**
 * The entries of [LongWords.MIN] syllables or more of [model] offered whole where the input reads their start:
 * the user's in one tree, the imported-only in another, so tens of thousands of imports never crowd theirs out.
 */
internal class LongCompletions(private val model: UserModel) {

    /** A sentence of the user's dictionary whose start the input reads: [mine] if added or owned, else only imported. */
    class Completion(val id: Int, val entry: Entry, val mine: Boolean, val count: Float)

    // rebuilt as long entries become the user's or imports change; one that stops being so is left out when found
    private var changes = 0
    private var mine: LongWords? = null
    private var mineOf = -1
    private var imported: LongWords? = null
    private var importedOf = -1

    /** For tests: what the last [completions] walked, both trees. */
    var walked = 0
        private set

    fun changed() {
        changes++
    }

    fun mineLong(): LongWords {
        mine?.takeIf { mineOf == changes }?.let { return it }
        val ids = ArrayList<Int>()
        val entries = ArrayList<Entry>()
        for ((entry, id) in model.entryIds()) {
            if (entry.syllables.size >= LongWords.MIN && model.mine(id, entry)) {
                ids += id
                entries += entry
            }
        }
        return LongWords(ids.toIntArray(), entries, IntArray(ids.size) { -1 }).also {
            mine = it
            mineOf = changes
        }
    }

    fun importLong(): LongWords? {
        val imports = model.importedWords() ?: return null
        imported?.takeIf { importedOf == imports.version }?.let { return it }
        val ids = ArrayList<Int>()
        val entries = ArrayList<Entry>()
        val places = ArrayList<Int>()
        for (place in 0 until imports.places) {
            if (imports.length(place) < LongWords.MIN || !imports.has(place)) continue
            val entry = Entry(imports.text(place), imports.syllables(place))
            if (!model.importIsAnother(entry, model.importId(place))) {
                ids += model.importId(place)
                entries += entry
                places += place
            }
        }
        return LongWords(ids.toIntArray(), entries, places.toIntArray()).also {
            imported = it
            importedOf = imports.version
        }
    }

    /**
     * Those whose start all of [graph] reads: theirs first, then by use, then the shorter; none blocked. Imported
     * ones only over no initial alone and [importsTyped] syllables typed, as tens of thousands would take any keys' place.
     */
    fun completions(graph: SyllableGraph, max: Int, importsTyped: Int): List<Completion> {
        val found = LinkedHashMap<Entry, Completion>()
        val mine = mineLong()
        mine.find(graph, LongWords.TYPED, typedOnly = false) { i -> offer(found, mine, i, mine = true) }
        walked = mine.walked
        val imported = importLong()
        imported?.find(graph, importsTyped, typedOnly = true) { i -> offer(found, imported, i, mine = false) }
        walked += imported?.walked ?: 0
        return found.values.sortedWith(compareBy<Completion>({ !it.mine }, { -it.count }, { it.entry.syllables.size }, { it.entry.text })).take(max)
    }

    private fun offer(found: HashMap<Entry, Completion>, words: LongWords, i: Int, mine: Boolean) {
        val entry = words.entry(i)
        if (entry in found) return
        val id = words.id(i)
        val isMine = model.mine(id, entry)
        val still = if (mine) isMine else !isMine && model.importedWords()?.has(words.place(i)) == true
        if (still && !model.blockedEntry(id, entry)) found[entry] = Completion(id, entry, mine, model.count(id))
    }
}
