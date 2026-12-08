/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.picker.EmojiSearchQuery
import org.fcitx.fcitx5.android.input.picker.EmojiSearchQuery.Outcome
import org.fcitx.fcitx5.android.input.picker.EmojiTones
import org.fcitx.fcitx5.android.input.picker.PickerLongPress
import org.fcitx.fcitx5.android.input.picker.PickerSections
import org.fcitx.fcitx5.android.input.picker.RecentItems
import org.fcitx.fcitx5.android.input.picker.SymbolPanel

// The emoji and symbol panels by the board crate's `picker` and `emoji_tones` through popup_door.rs, as ime-core's of
// each name.

/** [EmojiSearchQuery]; main thread only. Where the library did not load nothing is typed and ⌫ is the field's. */
class RustSearchQuery {
    private val kept = KeyPolicyDoor.Kept(42)

    var text = ""
        private set

    private fun told(op: Int, values: Packed.() -> Unit = {}): Outcome? = kept.call(op, values)?.run {
        val outcome = Outcome.entries[number()]
        this@RustSearchQuery.text = text()!!
        outcome
    }

    /** [EmojiSearchQuery.type]. */
    fun type(letters: String): Outcome = told(0) { text(letters) } ?: Outcome.SWALLOWED

    /** [EmojiSearchQuery.backspace]. */
    fun backspace(repeat: Boolean): Outcome = told(1) { flag(repeat) } ?: Outcome.PASSED

    /** [EmojiSearchQuery.clearAll]. */
    fun clearAll(): Outcome = told(2) ?: Outcome.SWALLOWED

    /** [EmojiSearchQuery.restore]. */
    fun restore(): Outcome = told(3) ?: Outcome.SWALLOWED

    /** [EmojiSearchQuery.clear]. */
    fun clear() {
        told(4)
    }
}

/** [PickerSections]; on any thread. Where the library did not load every category is listed, without a header. */
class RustPickerSections(lists: List<List<String>>, only: Int? = null) {
    val rows: List<PickerSections.Row>
    private val starts: List<Int>

    init {
        val rows = ArrayList<PickerSections.Row>()
        val read = KeyPolicyDoor.ask(85) {
            number(only ?: -1).number(lists.size)
            lists.forEach { number(it.size) }
        }
        starts = lists.mapIndexed { i, list ->
            val start = read?.number() ?: rows.size
            if (read?.flag() == true) rows += PickerSections.Row("", i, header = true)
            if (read?.flag() != false) list.mapTo(rows) { PickerSections.Row(it, i, header = false) }
            start
        }
        this.rows = rows
    }

    /** [PickerSections.startOf]. */
    fun startOf(category: Int): Int = starts[category]

    /** [PickerSections.categoryAt]. */
    fun categoryAt(position: Int): Int = rows.getOrNull(position)?.category ?: 0

    companion object {
        val Empty = RustPickerSections(emptyList())
    }
}

/** [RecentItems]; on any thread, one at a time. Where the library did not load nothing stored is shown, and it stays as it is until cleared. */
class RustRecentItems(private val limit: Int) {
    var stored: List<String> = emptyList()
        private set
    var storedTimes: List<Long> = emptyList()
        private set

    private var read = false

    private fun told(values: Packed.() -> Unit): Boolean? {
        val answer = KeyPolicyDoor.ask(86) {
            number(limit).texts(stored).number(storedTimes.size)
            storedTimes.forEach(::number)
            values()
        } ?: return null
        val changed = answer.flag()
        val items = answer.all { text()!! to text()!!.toLong() }
        stored = items.map { it.first }
        storedTimes = items.map { it.second }
        return changed
    }

    /** [RecentItems.load]. */
    fun load(stored: List<String>, at: List<Long>) {
        this.stored = stored
        storedTimes = at
        read = told { number(0) } != null
    }

    /** [RecentItems.shown]. */
    fun shown(habits: Boolean): List<String> = if (habits && read) stored.asReversed() else emptyList()

    /** [RecentItems.use]. */
    fun use(text: String, at: Long, habits: Boolean): Boolean = habits && told { number(1).text(text).number(at) } == true

    /** [RecentItems.clearSince]; all of it where the library did not load: too much forgotten, never too little. */
    fun clearSince(from: Long): Boolean = told { number(2).number(from) } ?: stored.isNotEmpty().also {
        stored = emptyList()
        storedTimes = emptyList()
    }
}

/** [SymbolPanel]; main thread only. Where the library did not load a category is shown as it is picked, not kept. */
class RustSymbolPanel(categories: Int, first: Int, remembered: Int? = null) {
    private val kept = KeyPolicyDoor.Kept(43) { number(categories).number(first).number(remembered ?: -1) }

    var selected = kept.told(0, 0, 0, first.toLong()).toInt()
        private set

    /** [SymbolPanel.open]. */
    fun open(recentEmpty: Boolean) {
        selected = kept.told(1, if (recentEmpty) 1 else 0, 0, selected.toLong()).toInt()
    }

    /** [SymbolPanel.shows]. */
    fun shows(category: Int, recentEmpty: Boolean): Boolean = kept.told(if (recentEmpty) 4 else 3, category.toLong(), 0, 1) == 1L

    /** [SymbolPanel.select]. */
    fun select(category: Int) {
        selected = kept.told(2, category.toLong(), 0, category.toLong()).toInt()
    }
}

/** A long press in the two panels; on any thread. None where the library did not load. */
object RustPickerPopups {
    /** [PickerLongPress.get]. */
    fun symbol(symbol: String): Array<String>? =
        KeyPolicyDoor.ask(87) { text(symbol) }?.all { text()!! }?.takeIf { it.isNotEmpty() }?.toTypedArray()

    /** [EmojiTones.preferred]: [tone] its place in [EmojiTones.TONES], [valid] whether it draws as one emoji. */
    fun preferredTone(emoji: String, tone: Int, valid: (String) -> Boolean): String {
        if (tone == 0) return emoji
        val toned = KeyPolicyDoor.ask(88) { text(emoji).number(tone) }?.text() ?: return emoji
        return if (toned == emoji || valid(toned)) toned else emoji
    }

    /** [EmojiTones.others]. */
    fun otherTones(emoji: String, excluded: Int, valid: (String) -> Boolean): Array<String>? =
        KeyPolicyDoor.ask(89) { text(emoji).number(excluded) }?.all { text()!! }?.filter(valid)?.takeIf { it.isNotEmpty() }?.toTypedArray()
}
