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

    // rebuilt as long entries become the user's, or as imports come: one that stops being either is left out when found
    private var changes = 0
    private var mine: LongWords? = null
    private var mineOf = -1
    private var mineIds = IntArray(0)
    private var mineEntries: List<Entry> = emptyList()
    private var imported: LongWords? = null
    private var importedOf = -1
    private var importPlaces = IntArray(0)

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
        mineIds = ids.toIntArray()
        mineEntries = entries
        return LongWords(ids.size) { entries[it].syllables }.also {
            mine = it
            mineOf = changes
        }
    }

    fun importLong(): LongWords? {
        val imports = model.importedWords() ?: return null
        imported?.takeIf { importedOf == imports.grown }?.let { return it }
        val places = ArrayList<Int>()
        for (place in 0 until imports.places) {
            if (imports.length(place) < LongWords.MIN || !imports.has(place)) continue
            if (!model.importIsAnother(Entry(imports.text(place), imports.syllables(place)), model.importId(place))) places += place
        }
        importPlaces = places.toIntArray()
        return LongWords(places.size) { imports.syllables(places[it]) }.also {
            imported = it
            importedOf = imports.grown
        }
    }

    /**
     * Those whose start all of [graph] reads: theirs first, then by use, then the shorter; none blocked, a text once.
     * Imported ones only over no initial alone and [importsTyped] syllables typed, as tens of thousands would take any keys' place.
     */
    fun completions(graph: SyllableGraph, max: Int, importsTyped: Int): List<Completion> {
        val found = LinkedHashMap<Entry, Completion>()
        val mine = mineLong()
        mine.find(graph, LongWords.TYPED, typedOnly = false) { i -> offer(found, mineIds[i], mineEntries[i], mine = true) }
        walked = mine.walked
        val imported = importLong()
        val imports = model.importedWords()
        if (imported != null && imports != null) {
            imported.find(graph, importsTyped, typedOnly = true) { i ->
                val place = importPlaces[i]
                imports.has(place) && offer(found, model.importId(place), Entry(imports.text(place), imports.syllables(place)), mine = false)
            }
            walked += imported.walked
        }
        return found.values.sortedWith(compareBy<Completion>({ !it.mine }, { -it.count }, { it.entry.syllables.size }, { it.entry.text }))
            .distinctBy { it.entry.text }.take(max)
    }

    private fun offer(found: HashMap<Entry, Completion>, id: Int, entry: Entry, mine: Boolean): Boolean {
        if (entry in found || model.mine(id, entry) != mine || model.blockedEntry(id, entry)) return false
        found[entry] = Completion(id, entry, mine, model.count(id))
        return true
    }
}
