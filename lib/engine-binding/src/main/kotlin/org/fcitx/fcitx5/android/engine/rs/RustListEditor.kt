/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyEdit
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.fcitx.fcitx5.android.scene.keys.DefaultList
import org.fcitx.fcitx5.android.scene.keys.KeyId

/**
 * A key's long press, edited where it pops up, or a scroll list, a column, as settings edit it, by the board crate's
 * `menu_editor` (popup_door.rs). Main thread only. Where the library did not load it stays as it started.
 */
class RustListEditor private constructor(items: List<String>, first: String?, marks: Map<String, ItemMark>, val max: Int, kind: Packed.() -> Unit) {

    enum class Toward { Left, Right, Up, Down }

    /** The key a long press pops up over, in px of its board; [outer] the room its popup has. */
    class On(val outer: Box, val trigger: Box, val keyHeight: Int, val lift: Int)

    /** Both from 1: the row from the top, the place in it from the left. */
    data class Spot(val row: Int, val place: Int)

    /** [rows] from the bottom, each place's item, -1 empty; [start] the item under the finger; [spots] each item's. */
    class Grid(val left: Int, val top: Int, val rows: List<List<Int>>, val start: Int, val spots: List<Spot>)

    private val kept = KeyPolicyDoor.Kept(LIST) {
        texts(items).text(first).number(max).number(marks.size)
        marks.forEach { (item, mark) -> text(item).number(mark.ordinal) }
        kind()
    }

    var items: List<String> = items.distinct()
        private set

    var marks: Map<String, ItemMark> = marks
        private set

    /** Null for none. */
    var first: String? = first
        private set

    /** The one a long press let go at once types, the first or with none the one it opens on; null in a scroll list. */
    var under: String? = null
        private set

    /** -1 for none. */
    var selected = -1
        private set

    var canMakeFirst = false
        private set

    private var steps = listOf(false, false)

    val canMoveLeft: Boolean get() = steps[0]
    val canMoveRight: Boolean get() = steps[1]
    val canDelete: Boolean get() = selected in items.indices

    /** Null with none (or nothing selected). */
    val selectedMark: ItemMark? get() = items.getOrNull(selected)?.let(marks::get)

    init {
        call(STATE)
    }

    private fun Packed.Reader.state() {
        val read = List(number()) { text()!! to number() }
        items = read.map { it.first }
        marks = read.filter { it.second >= 0 }.associate { (item, mark) -> item to ItemMark.entries[mark] }
        selected = number()
        first = text()
        under = items.getOrNull(number())
        canMakeFirst = flag()
        steps = listOf(flag(), flag())
    }

    private fun <T> asked(op: Int, values: Packed.() -> Unit = {}, answer: Packed.Reader.() -> T): T? =
        kept.call(op, values)?.run { answer().also { state() } }

    private fun call(op: Int, values: Packed.() -> Unit = {}) {
        asked(op, values) { }
    }

    /** Or nothing if it was selected already. */
    fun tap(index: Int) = call(TAP) { number(index) }

    fun makeFirst() = call(MAKE_FIRST)

    /** Changes places with the item next to it that way; false where it cannot. */
    fun step(index: Int, toward: Toward): Boolean = asked(STEP, { number(index).number(toward.ordinal) }) { flag() } == true

    fun steps(index: Int): Set<Toward> =
        kept.call(STEPS) { number(index) }?.all { flag() }.orEmpty().withIndex().filter { it.value }.mapTo(HashSet()) { Toward.entries[it.index] }

    fun moveLeft() {
        step(selected, Toward.Left)
    }

    fun moveRight() {
        step(selected, Toward.Right)
    }

    /** Dragged [from] onto [to]: the two of a long press change places, false where they cannot; a column's is put there. */
    fun dropOn(from: Int, to: Int): Boolean = asked(DROP, { number(from).number(to) }) { flag() } == true

    fun delete() = call(DELETE)

    /** [text]'s items not there yet, up to [max]; false when some did not fit. [keys]: the marks a Chinese punctuation table converts. */
    fun add(text: String, mark: ItemMark? = null, keys: Set<String> = emptySet()): Boolean =
        asked(ADD, { text(text).number(mark?.ordinal ?: -1).texts(keys) }) { flag() } != false

    fun canMark(mark: ItemMark, keys: Set<String>): Boolean = kept.call(CAN_MARK) { number(mark.ordinal).texts(keys) }?.flag() == true

    /** Or off where it has it. */
    fun toggle(mark: ItemMark) = call(TOGGLE) { number(mark.ordinal) }

    private fun Packed.on(on: On): Packed = apply {
        listOf(on.outer, on.trigger).forEach { number(it.left).number(it.top).number(it.right).number(it.bottom) }
        number(on.keyHeight).number(on.lift)
    }

    /** How many columns its keys share how much room in, for the engine to size them by before [place]. */
    class Sizing(val columns: Int, val room: Int)

    fun sizing(on: On): Sizing = kept.call(COLUMNS) { on(on) }?.run { Sizing(number(), number()) } ?: Sizing(1, on.outer.right - on.outer.left)

    /** [items] as the keyboard's popup shows them; one of variables as its text. */
    fun shown(punctuation: Map<String, String>): List<String> =
        kept.call(SHOWN) { number(punctuation.size).also { punctuation.forEach { (from, to) -> text(from).text(to) } } }?.all { text()!! } ?: items

    /** Where the long press pops up over [on]; [items] after it, as a list just added to is put in the order that keeps what was seen. */
    fun place(on: On, keyWidth: Int): Grid? = asked(PLACE, { on(on).number(keyWidth) }) {
        val (left, top) = number() to number()
        val (row, column) = number() to number()
        val rows = List(number()) { List(number()) { number() } }
        Grid(left, top, rows, rows[row][column], List(number()) { Spot(number(), number()) })
    }

    /**
     * A key's dialog's OK, [chosen] its swipes and this its long press, opened on [start] and [default]: the list untouched
     * while it is as it started, and none kept where it is the default.
     */
    @Suppress("LongParameterList")
    fun save(now: RustKeyPage.Stored, slotKey: String, chosen: Map<SwipeWay, SwipeSlot>, id: KeyId, start: KeyEdit, default: DefaultList?): RustKeyPage.Outcome? =
        with(RustKeyPage) {
            unlessPanicked(null) { kept.call(SAVE) { stored(now).chosen(slotKey, chosen).text(id.name).started(start).default(default) }?.outcome() }
        }

    companion object {
        /** [start] and [default] as [id]'s resolver gave them. */
        fun menu(id: KeyId, start: KeyEdit, default: DefaultList?) =
            RustListEditor(start.items, start.first, start.marks(), KeyLists.MAX_ITEMS) {
                flag(true).flag(start.user?.off == false).default(default).text(id.name)
            }

        private fun Packed.default(default: DefaultList?) = flag(default != null).apply {
            default?.let { d -> texts(d.row.map { it.text }).texts(d.symbols.map { it.text }).text(d.first?.text) }
        }

        private fun Packed.started(start: KeyEdit): Packed {
            val marks = start.marks()
            texts(start.items).text(start.first).number(marks.size)
            return apply { marks.forEach { (item, mark) -> text(item).number(mark.ordinal) } }
        }

        private fun KeyEdit.marks() = user?.marks.orEmpty().filterKeys { it in items }

        fun scroll(items: List<String>, marks: Map<String, ItemMark>, max: Int) = RustListEditor(items, null, marks, max) { flag(false) }

        /** Line breaks as spaces (the field is one line), trimmed, [KeyLists.MAX_TEMPLATE] code points at most. */
        fun template(text: String): String = KeyLists.clip(text.replace("\r\n", " ").replace('\n', ' ').replace('\r', ' ').trim(), ItemMark.Variables)

        // popup_door.rs's
        private const val LIST = 44
        private const val STATE = 0
        private const val TAP = 1
        private const val MAKE_FIRST = 2
        private const val STEP = 3
        private const val DROP = 4
        private const val DELETE = 5
        private const val ADD = 6
        private const val TOGGLE = 7
        private const val CAN_MARK = 8
        private const val COLUMNS = 9
        private const val SHOWN = 13
        private const val PLACE = 10
        private const val STEPS = 11
        private const val SAVE = 12
    }
}
