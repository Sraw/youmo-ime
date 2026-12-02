/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.learn.ImportedWords
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry

/**
 * The entries of [LongWords.MIN] syllables or more of [model] offered whole where the input reads their start:
 * the user's in one tree, the imported-only in another, so tens of thousands of imports never crowd theirs out.
 */
class LongCompletions internal constructor(private val model: UserModel) {

    /** A sentence of the user's dictionary whose start the input reads: [mine] if added or owned, else only imported. */
    class Completion(val id: Int, val entry: Entry, val mine: Boolean, val count: Float)

    // the user's rebuilt as long entries become theirs or stop being; the imports' as they come or go, its places only
    private var changes = 0
    private var mine: LongWords? = null
    private var mineOf = -1
    private var mineIds = IntArray(0)
    private var mineEntries: List<Entry> = emptyList()
    private var imported: LongWords? = null
    private var importedOf = -1
    private var importedTo = 0
    private var importedGrown = 0
    private var importedFrom: ImportedWords? = null

    /** For tests: what the last [completions] walked, both trees. */
    var walked = 0
        private set

    /** For tests: the trees made or merged anew. */
    var made = 0
        private set

    internal fun changed() {
        changes++
    }

    internal fun mineLong(): LongWords {
        mine?.takeIf { mineOf == changes }?.let { return it }
        val ids = ArrayList<Int>()
        val entries = ArrayList<Entry>()
        // by id, then reading: equal starts must not come in a hash map's order
        val taken = model.entryIds().entries.filter { (entry, id) -> entry.syllables.size >= LongWords.MIN && model.mine(id, entry) }
            .sortedWith { a, b -> if (a.value != b.value) a.value.compareTo(b.value) else compareSyllables(a.key.syllables, b.key.syllables) }
        for ((entry, id) in taken) {
            ids += id
            entries += entry
        }
        made++
        mineIds = ids.toIntArray()
        mineEntries = entries
        val keys = object : LongWords.Keys {
            override fun length(index: Int) = entries[index].syllables.size

            override fun syllable(index: Int, at: Int) = entries[index].syllables[at]
        }
        return LongWords.of(IntArray(entries.size) { it }, keys).also {
            mine = it
            mineOf = changes
        }
    }

    /** The imported long ones by place: those come since merged in, those gone let go. */
    internal fun importLong(): LongWords? {
        val imports = model.importedWords() ?: return null
        val was = imported
        if (was != null && imports === importedFrom && importedOf == imports.version) return was
        // a gone place taken again (撤销, the same file imported anew) does not grow places: all sorted anew
        val revived = imports.grown - importedGrown > imports.places - importedTo
        val kept = if (revived || imports !== importedFrom) null else was?.keeping(imports::has)
        val tree = kept ?: LongWords.of(IntArray(0), object : LongWords.Keys {
            override fun length(index: Int) = imports.length(index)

            override fun syllable(index: Int, at: Int) = imports.syllable(index, at)
        })
        made++
        val from = if (kept != null) importedTo else 0
        val added = IntArray(imports.places - from)
        var n = 0
        for (place in from until imports.places) if (imports.length(place) >= LongWords.MIN && imports.has(place)) added[n++] = place
        return tree.with(added.copyOf(n)).also {
            imported = it
            importedOf = imports.version
            importedTo = imports.places
            importedGrown = imports.grown
            importedFrom = imports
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
            imported.find(graph, importsTyped, typedOnly = true) { place ->
                imports.has(place) && Entry(imports.text(place), imports.syllables(place)).let { entry ->
                    // one the dictionary or the user has as another word is that word
                    val id = model.importId(place)
                    !model.importIsAnother(entry, id) && offer(found, id, entry, mine = false)
                }
            }
            walked += imported.walked
        }
        // then by reading: which of a text's readings stays must not hang on a hash map's order
        return found.values.sortedWith(compareBy<Completion>({ !it.mine }, { -it.count }, { it.entry.syllables.size }, { it.entry.text }).thenComparator { a, b -> compareSyllables(a.entry.syllables, b.entry.syllables) })
            .distinctBy { it.entry.text }.take(max)
    }

    private fun offer(found: HashMap<Entry, Completion>, id: Int, entry: Entry, mine: Boolean): Boolean {
        if (entry in found || model.mine(id, entry) != mine || model.blockedEntry(id, entry)) return false
        found[entry] = Completion(id, entry, mine, model.count(id))
        return true
    }

    private fun compareSyllables(a: IntArray, b: IntArray): Int {
        for (i in 0 until minOf(a.size, b.size)) if (a[i] != b[i]) return a[i].compareTo(b[i])
        return a.size.compareTo(b.size)
    }
}
