/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.input.clipboard.ClipboardAction
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunks
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunks.Chunk
import org.fcitx.fcitx5.android.input.clipboard.ClipboardExcerpt
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPage
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPages
import org.fcitx.fcitx5.android.input.clipboard.ClipboardSearch
import org.fcitx.fcitx5.android.input.clipboard.ClipboardShows
import org.fcitx.fcitx5.android.input.clipboard.FavoritesEmpty
import org.fcitx.fcitx5.android.input.clipboard.SwipePick
import org.fcitx.fcitx5.android.input.clipboard.Unfavorited

// The clipboard panel by the board crate's `clipboard_pages`, `clipboard_chunks` and `clipboard_search` through panel_door.rs,
// as ime-core's of each name.

private fun asked(op: Int, vararg values: Double): Int? = KeyPolicyDoor.figures(op, *values)?.get(0)?.toInt()

private fun figure(page: ClipboardPage) = page.ordinal.toDouble()

/** [ClipboardPages]; on any thread. Where the library did not load the panel lists its entries, with no menu. */
object RustClipboardPages {
    /** [ClipboardPages.opening]. */
    fun opening(remembered: ClipboardPage, copiesAtLeave: Long, copies: Long, listening: Boolean, backFrom: ClipboardPage? = null): ClipboardPage =
        asked(60, figure(remembered), copiesAtLeave.toDouble(), copies.toDouble(), figure(listening), backFrom?.let(::figure) ?: -1.0)?.let(ClipboardPage.entries::get) ?: remembered

    /** [ClipboardPages.shows]. */
    fun shows(page: ClipboardPage, listening: Boolean, empty: Boolean): ClipboardShows =
        asked(61, figure(page), figure(listening), figure(empty))?.let(ClipboardShows.entries::get) ?: ClipboardShows.List

    /** [ClipboardPages.favoritesEmpty]. */
    fun favoritesEmpty(listening: Boolean, limit: Int): FavoritesEmpty =
        asked(62, figure(listening), limit.toDouble())?.let(FavoritesEmpty.entries::get) ?: FavoritesEmpty.LongPressARecent

    /** [ClipboardPages.returnsAfterPaste]; back to the keys where the library did not load. */
    fun returnsAfterPaste(locked: Boolean, returnAfterPaste: Boolean): Boolean = asked(63, figure(locked), figure(returnAfterPaste)) != 0

    /** The panel's ⏎ for pastes on lines of their own; none where the library did not load. */
    fun showsEnter(locked: Boolean, returnAfterPaste: Boolean, takesLines: Boolean): Boolean =
        asked(68, figure(locked), figure(returnAfterPaste), figure(takesLines)) == 1

    /** [ClipboardPages.unfavorited]. */
    fun unfavorited(dropped: Boolean, moved: Boolean): Unfavorited = asked(64, figure(dropped), figure(moved))?.let(Unfavorited.entries::get) ?: Unfavorited.Moved

    /** [ClipboardPages.actions] and of them [ClipboardPages.A11Y_ACTIONS]. */
    fun actions(page: ClipboardPage, sensitive: Boolean, masked: Boolean, first: Boolean): Pair<List<ClipboardAction>, List<ClipboardAction>> {
        val (menu, readOut) = KeyPolicyDoor.figures(65, figure(page), figure(sensitive), figure(masked), figure(first)) ?: return emptyList<ClipboardAction>() to emptyList()
        fun of(bits: Double) = ClipboardAction.entries.filter { bits.toInt() shr it.ordinal and 1 != 0 }
        return of(menu) to of(readOut)
    }

    /** [ClipboardPages.searched]; Rust is told which texts are the same, not the texts. */
    fun <T> searched(page: ClipboardPage, listening: Boolean, recent: List<T>, favorites: List<T>, masked: (T) -> Boolean, text: (T) -> String): List<T> {
        val numbers = HashMap<String, Int>()
        val all = recent + favorites
        return KeyPolicyDoor.ask(142) {
            number(page.ordinal).flag(listening)
            for (list in listOf(recent, favorites)) {
                number(list.size)
                list.forEach { number(numbers.getOrPut(text(it)) { numbers.size }).flag(masked(it)) }
            }
        }?.all { all[number()] }.orEmpty()
    }

    // what [ClipboardExcerpt.of] looks at: four lines of 128 and their breaks
    private const val LOOKED_AT = 4 * 129

    /** [ClipboardExcerpt.of]; all dots where the library did not load and it is [mask]ed. */
    fun excerpt(text: String, mask: Boolean): String = text.take(LOOKED_AT).let { start ->
        KeyPolicyDoor.ask(143) { text(start).flag(mask) }?.text() ?: if (mask) ClipboardExcerpt.BULLET.repeat(start.length) else start
    }
}

/** [ClipboardChunks]; on any thread. The text is one piece where the library did not load. */
object RustClipboardChunks {
    /** [ClipboardChunks.hanRuns]. */
    fun hanRuns(text: String): List<String> = KeyPolicyDoor.ask(144) { text(text) }?.all { text()!! }.orEmpty()

    /** [ClipboardChunks.chunks]. */
    fun chunks(text: String, words: Map<String, IntArray> = emptyMap()): List<Chunk> {
        val read = KeyPolicyDoor.ask(145) {
            text(text).number(words.size)
            for ((run, bounds) in words) {
                text(run).number(bounds.size)
                bounds.forEach { number(it) }
            }
        } ?: return listOf(Chunk(text, 0, text.length))
        return read.all { number().let { from -> number().let { to -> Chunk(text.substring(from, to), from, to) } } }
    }

    /** [ClipboardChunks.cut]. */
    fun cut(text: String, max: Int): String {
        if (text.length <= max) return text
        // the character after tells whether one ends there
        return text.substring(0, KeyPolicyDoor.ask(146) { text(text.substring(0, minOf(text.length, max + 2))).number(max) }?.number() ?: max)
    }

    /** [ClipboardChunks.join]. */
    fun join(text: String, all: List<Chunk>, picked: List<Chunk>): String {
        val at = HashMap<Chunk, Int>().apply { all.forEachIndexed { i, c -> put(c, i) } }
        return KeyPolicyDoor.ask(147) {
            text(text).number(all.size)
            all.forEach { number(it.from).number(it.to) }
            number(picked.size)
            picked.forEach { number(at.getValue(it)) }
        }?.text() ?: picked.joinToString("") { it.text }
    }
}

/** [SwipePick]; main thread only. It picks nothing more where the library did not load. */
class RustSwipePick<T>(private val all: List<T>, private val before: List<T>, anchor: Int) {
    private val kept = KeyPolicyDoor.Kept(62) {
        val at = HashMap<T, Int>().apply { all.forEachIndexed { i, t -> put(t, i) } }
        number(all.size).number(before.size)
        before.forEach { number(at.getValue(it)) }
        number(anchor)
    }

    private var last = Int.MIN_VALUE
    private var picked = before

    /** [SwipePick.to]; asked only as the finger comes to another piece. */
    fun to(index: Int): List<T> {
        if (index != last) {
            last = index
            picked = kept.call(0) { number(index) }?.all { all[number()] } ?: before
        }
        return picked
    }

    companion object {
        private val figures = DoubleArray(6)

        /** [SwipePick.startsSwipe]; a scroll where the library did not load. */
        fun startsSwipe(dx: Float, dy: Float, slop: Float): Boolean? = when (asked(66, dx.toDouble(), dy.toDouble(), slop.toDouble())) {
            -1 -> null
            1 -> true
            else -> false
        }

        /** [SwipePick.scrollDirection], at every move and frame of a sweep. */
        @Suppress("LongParameterList")
        fun scrollDirection(y: Float, minY: Float, maxY: Float, height: Int, band: Int, slop: Float): Int {
            if (!TouchLibrary.loaded) return 0
            val f = figures
            f[0] = y.toDouble()
            f[1] = minY.toDouble()
            f[2] = maxY.toDouble()
            f[3] = height.toDouble()
            f[4] = band.toDouble()
            f[5] = slop.toDouble()
            KeyPolicyDoor.figure(67, f)
            return f[0].toInt()
        }
    }
}

/** [ClipboardSearch] over the engine's [readings] (a character's syllable ids); on any thread. It finds nothing where the library did not load. */
class RustClipboardSearch(readings: Map<Int, IntArray>) {
    private val handle: Long = if (!TouchLibrary.loaded) 0 else make(flat(readings)).also { made -> if (made != 0L) Cleaner.getCleaner().register(this) { release(made) } }

    /** [ClipboardSearch.find]. */
    @Synchronized
    fun find(text: String, query: String): IntRange? {
        // held while it runs: its matcher is released with it
        val found = if (handle == 0L) -1 else find(handle, text, query)
        return if (found < 0) null else found.first until found.second
    }

    /** [ClipboardSearch.search]. */
    fun <T> search(entries: List<T>, query: String, limit: Int = LIMIT, beforeEach: () -> Unit = {}, text: (T) -> String): List<Pair<T, IntRange>> {
        val found = ArrayList<Pair<T, IntRange>>()
        for (e in entries) {
            if (found.size >= limit) break
            beforeEach()
            find(text(e), query)?.let { found += e to it }
        }
        return found
    }

    companion object {
        const val LIMIT = ClipboardSearch.LIMIT

        private const val BEFORE = 6
        private const val CHARS = 80

        // more than an excerpt looks at on either side of its match
        private const val ROOM = 16

        private fun flat(readings: Map<Int, IntArray>): IntArray {
            val out = IntArray(readings.entries.sumOf { 2 + it.value.size })
            var at = 0
            for ((c, ids) in readings) {
                out[at++] = c
                out[at++] = ids.size
                ids.copyInto(out, at)
                at += ids.size
            }
            return out
        }

        /** [ClipboardSearch.letters]. */
        fun letters(query: String): String = KeyPolicyDoor.ask(140) { text(query) }?.text().orEmpty()

        /** [ClipboardSearch.excerpt]. */
        fun excerpt(text: String, match: IntRange): Pair<String, IntRange> {
            val from = maxOf(0, match.first - ROOM)
            val near = text.substring(from, minOf(text.length, maxOf(match.last + 1, match.first + CHARS) + ROOM))
            return KeyPolicyDoor.ask(141) { text(near).number(match.first - from).number(match.last + 1 - from).number(BEFORE).number(CHARS) }
                ?.run { text()!! to (number() until number()) } ?: (near to (match.first - from..match.last - from))
        }

        @JvmStatic private external fun make(readings: IntArray): Long
        @JvmStatic private external fun find(handle: Long, text: String, letters: String): Long
        @JvmStatic private external fun release(handle: Long)
    }
}

/** 快速输入's list, by the board crate's `quick_list`; on any thread. Where the library did not load the keys stay. */
object RustQuickList {
    fun opens(list: Boolean, entered: Boolean, typedEmpty: Boolean): Boolean = asked(69, figure(list), figure(entered), figure(typedEmpty)) == 1

    fun closes(quick: Boolean, typedEmpty: Boolean): Boolean = asked(70, figure(quick), figure(typedEmpty)) != 0
}
