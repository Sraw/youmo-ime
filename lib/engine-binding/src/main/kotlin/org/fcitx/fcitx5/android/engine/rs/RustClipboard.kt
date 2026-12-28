/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.input.clipboard.ClipboardAction
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunks
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunks.Chunk
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPage
import org.fcitx.fcitx5.android.input.clipboard.ClipboardShows
import org.fcitx.fcitx5.android.input.clipboard.FavoritesEmpty
import org.fcitx.fcitx5.android.input.clipboard.Unfavorited

// The clipboard panel by the board crate's `clipboard_pages`, `clipboard_chunks` and `clipboard_search` through panel_door.rs.

private fun asked(op: Int, vararg values: Double): Int? = KeyPolicyDoor.figures(op, *values)?.get(0)?.toInt()

private fun figure(page: ClipboardPage) = page.ordinal.toDouble()

/** On any thread. Where the library did not load the panel lists its entries, with no menu. */
object RustClipboardPages {
    fun opening(remembered: ClipboardPage, copiesAtLeave: Long, copies: Long, listening: Boolean, backFrom: ClipboardPage? = null): ClipboardPage =
        asked(60, figure(remembered), copiesAtLeave.toDouble(), copies.toDouble(), figure(listening), backFrom?.let(::figure) ?: -1.0)?.let(ClipboardPage.entries::get) ?: remembered

    fun shows(page: ClipboardPage, listening: Boolean, empty: Boolean): ClipboardShows =
        asked(61, figure(page), figure(listening), figure(empty))?.let(ClipboardShows.entries::get) ?: ClipboardShows.List

    fun favoritesEmpty(listening: Boolean, limit: Int): FavoritesEmpty =
        asked(62, figure(listening), limit.toDouble())?.let(FavoritesEmpty.entries::get) ?: FavoritesEmpty.LongPressARecent

    /** Back to the keys where the library did not load. */
    fun returnsAfterPaste(locked: Boolean, returnAfterPaste: Boolean): Boolean = asked(63, figure(locked), figure(returnAfterPaste)) != 0

    /** The panel's ⏎ for pastes on lines of their own; none where the library did not load. */
    fun showsEnter(locked: Boolean, returnAfterPaste: Boolean): Boolean =
        asked(68, figure(locked), figure(returnAfterPaste)) == 1

    fun unfavorited(dropped: Boolean, moved: Boolean): Unfavorited = asked(64, figure(dropped), figure(moved))?.let(Unfavorited.entries::get) ?: Unfavorited.Moved

    /** The menu's in its order, and those of them a screen reader offers; [starred]: one of 最近 a search shows as a favourite. */
    fun actions(page: ClipboardPage, sensitive: Boolean, masked: Boolean, first: Boolean, starred: Boolean = false): Pair<List<ClipboardAction>, List<ClipboardAction>> {
        val told = KeyPolicyDoor.ask(560) { number(page.ordinal).flag(sensitive).flag(masked).flag(first).flag(starred) }
            ?.all { flag() to number() }.orEmpty()
        // the folders' two are not in the menu yet
        val menu = told.mapNotNull { (readOut, at) -> ClipboardAction.entries.getOrNull(at)?.let { it to readOut } }
        return menu.map { it.first } to menu.filter { it.second }.map { it.first }
    }

    /** Rust is told which texts are the same, not the texts. */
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

    /** The kinds [text] holds, [ClipboardKind.bit]s; none where the library did not load. */
    fun kinds(text: String): Int = KeyPolicyDoor.ask(148) { text(text) }?.number() ?: 0

    /** The kind still chosen once a page's entries hold the kinds [offered]. */
    fun kindKept(chosen: Int, offered: Int): Int = asked(76, chosen.toDouble(), offered.toDouble()) ?: 0

    /** In dp: the filter row's height, how far below it a finger still means it; whether it [stays] as the cards scroll. */
    data class FilterRow(val height: Float, val reach: Float, val stays: Boolean)

    /** In a panel [height] dp high. */
    fun filterRow(height: Float): FilterRow =
        KeyPolicyDoor.figures(77, height.toDouble(), 0.0, 0.0)?.let { FilterRow(it[0].toFloat(), it[1].toFloat(), it[2] != 0.0) }
            ?: FilterRow(0f, 0f, stays = true)

    private const val BULLET = "•"

    // what the crate looks at: four lines of 128 and their breaks
    private const val LOOKED_AT = 4 * 129

    /** All dots where the library did not load and it is [mask]ed. */
    fun excerpt(text: String, mask: Boolean): String = text.take(LOOKED_AT).let { start ->
        KeyPolicyDoor.ask(143) { text(start).flag(mask) }?.text() ?: if (mask) BULLET.repeat(start.length) else start
    }
}

/** 收藏's own folders, each its name, by the board crate's `clip_folders`; on any thread. Where the library did not load there are none. */
object RustClipFolders {
    /** [New]: ＋, which stays at the row's end as the others scroll. */
    enum class Button { All, Folder, Kind, New }

    /** [folder]: a [Button.Folder]'s name; [kind]: a [Button.Kind]'s [ClipboardKind.bit]. */
    data class Chip(val what: Button, val folder: String, val kind: Int)

    /** [Out]: 未分类. */
    enum class Line { Out, Folder, New }

    /** A line of 收藏到… or 移到分类; [on]: ticked. */
    data class Target(val what: Line, val folder: String, val on: Boolean)

    enum class Action { Rename, Left, Right, Delete }

    /** [name] as it is kept, or [wrong]: `reserved` or `invalid`. */
    data class Name(val name: String?, val wrong: String?)

    fun name(raw: String): Name = KeyPolicyDoor.ask(561) { text(raw) }?.run { text().let { Name(if (it == null) text() else null, it) } } ?: Name(null, "invalid")

    /** The filter's row on [page]; none of it where there is nothing to choose. */
    fun chips(page: ClipboardPage, folders: List<String>, offered: Int): List<Chip> =
        KeyPolicyDoor.ask(562) { number(page.ordinal).texts(folders).number(offered) }?.all { Chip(Button.entries[number()], text()!!, number()) }.orEmpty()

    /** What is still chosen once 收藏 is read again: a folder ("" for none) while it is there, a kind while any is of it. */
    fun kept(folder: String, kind: Int, folders: List<String>, offered: Int): Pair<String, Int> =
        KeyPolicyDoor.ask(563) { text(folder).number(kind).texts(folders).number(offered) }?.run { text()!! to number() } ?: ("" to 0)

    /** [now]: 移到分类's, the folder the favourite is in ("" for none); null for 收藏到…. */
    fun targets(folders: List<String>, now: String?): List<Target> =
        KeyPolicyDoor.ask(564) { texts(folders).text(now) }?.all { Target(Line.entries[number()], text()!!, flag()) }.orEmpty()

    /** Of a folder's long press. */
    fun menu(folders: List<String>, name: String): List<Action> =
        KeyPolicyDoor.ask(565) { texts(folders).text(name) }?.all { Action.entries[number()] }.orEmpty()

    /** [name] moved [by] places, left below 0; null where it stays. */
    fun moved(folders: List<String>, name: String, by: Int): List<String>? =
        KeyPolicyDoor.ask(566) { texts(folders).text(name).number(by) }?.all { text()!! }?.ifEmpty { null }

    /** The phone's, then the backup's that it has not. */
    fun merged(phone: List<String>, backup: List<String>): List<String> =
        KeyPolicyDoor.ask(567) { texts(phone).texts(backup) }?.all { text()!! } ?: phone
}

/** [ClipboardChunks]; on any thread. The text is one piece where the library did not load. */
object RustClipboardChunks {
    fun hanRuns(text: String): List<String> = KeyPolicyDoor.ask(144) { text(text) }?.all { text()!! }.orEmpty()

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

    fun cut(text: String, max: Int): String {
        if (text.length <= max) return text
        // the character after tells whether one ends there
        return text.substring(0, KeyPolicyDoor.ask(146) { text(text.substring(0, minOf(text.length, max + 2))).number(max) }?.number() ?: max)
    }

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

/** 删除前一个词, by the board crate's `word_before`; on any thread. Where the library did not load a character goes. */
object RustWordBefore {
    /** word_before.rs's: UTF-16 units read before the cursor. */
    const val READ = 256

    /** The run the engine is asked to split; null where the word is no Chinese one. */
    fun asks(before: String): String? = KeyPolicyDoor.ask(149) { flag(true).text(before) }?.text()

    fun units(before: String, words: Map<String, IntArray>): Int = KeyPolicyDoor.ask(149) {
        flag(false).text(before).number(words.size)
        for ((run, bounds) in words) {
            text(run).number(bounds.size)
            bounds.forEach { number(it) }
        }
    }?.number() ?: before.codePoints().toArray().lastOrNull()?.let(Character::charCount) ?: 0
}

/** Main thread only. It picks nothing more where the library did not load. */
class RustSwipePick<T>(private val all: List<T>, private val before: List<T>, anchor: Int) {
    private val kept = KeyPolicyDoor.Kept(62) {
        val at = HashMap<T, Int>().apply { all.forEachIndexed { i, t -> put(t, i) } }
        number(all.size).number(before.size)
        before.forEach { number(at.getValue(it)) }
        number(anchor)
    }

    private var last = Int.MIN_VALUE
    private var picked = before

    /** Asked only as the finger comes to another piece. */
    fun to(index: Int): List<T> {
        if (index != last) {
            last = index
            picked = kept.call(0) { number(index) }?.all { all[number()] } ?: before
        }
        return picked
    }

    companion object {
        private val figures = DoubleArray(6)

        /** A scroll where the library did not load. */
        fun startsSwipe(dx: Float, dy: Float, slop: Float): Boolean? = when (asked(66, dx.toDouble(), dy.toDouble(), slop.toDouble())) {
            -1 -> null
            1 -> true
            else -> false
        }

        /** At every move and frame of a sweep. */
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

/** Over the engine's [readings] (a character's syllable ids); on any thread. It finds nothing where the library did not load. */
class RustClipboardSearch(readings: Map<Int, IntArray>) {
    private val handle: Long = if (!TouchLibrary.loaded) 0 else make(flat(readings)).also { made -> if (made != 0L) Cleaner.getCleaner().register(this) { release(made) } }

    @Synchronized
    fun find(text: String, query: String): IntRange? {
        // held while it runs: its matcher is released with it
        val found = if (handle == 0L) -1 else find(handle, text, query)
        return if (found < 0) null else found.first until found.second
    }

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
        const val LIMIT = 64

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

        fun letters(query: String): String = KeyPolicyDoor.ask(140) { text(query) }?.text().orEmpty()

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
