/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor.Line
import org.fcitx.fcitx5.android.input.keyboard.SwipeLayers
import org.fcitx.fcitx5.android.input.keys.ScrollListMenu
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.rules.KeyMarks

/** The keys' settings moved from an older version's or name, by the board crate; on any thread, each null where the library did not load. */
object RustKeySettings {
    /** False: nothing can be moved at this start, so nothing is to be stored over what waits. */
    val loaded: Boolean get() = TouchLibrary.loaded

    /** [text] as stored now; [lost]: what could not be kept, a line each. */
    class Lists(val text: String, val lost: List<String>)

    /** 0.5's long presses and 九键 symbols as 按键长按's lists, 九键's digits by the user's [nineLetters]: the board's `key_lists_migration`. */
    fun lists(popupOverrides: String?, t9Symbols: String?, nineLetters: Map<Char, String>): Lists? = KeyPolicyDoor.ask(LISTS) {
        text(popupOverrides.orEmpty()).text(t9Symbols.orEmpty()).pairs(nineLetters.mapKeys { "${it.key}" })
    }?.run { Lists(text()!!, all { text()!! }) }

    /** `key_lists` with the settings of a pack's keys copied to their new names, the old kept, never over the user's; null where nothing changes: the board's `renamed_keys`. */
    fun renamedLists(text: String?, renames: Map<String, String>): String? = text?.let { KeyPolicyDoor.ask(RENAMED_LISTS) { text(it).pairs(renames) }?.text() }

    /** `key_swipes`, as [renamedLists], up and down apart. */
    fun renamedSwipes(text: String?, renames: Map<String, String>): String? =
        KeyPolicyDoor.ask(RENAMED_SWIPES) { text(text.orEmpty()).pairs(renames) }?.text()

    /** A keyboard whose keys got names of their own: 乱序17's (once the full keyboard's), 笔画's 3×3 and its 0 (once the nine keys'). */
    enum class KeyCopy { LUAN17, STROKE, STROKE_ZERO }

    /**
     * `key_lists` and `key_swipes` to store with the old keys' settings copied to [copy]'s own once, null for one that stays
     * (copied before, a later version's, no [lists] stored). Marked even with nothing to copy, else later edits of the old keys would be copied at the next start.
     */
    fun copied(copy: KeyCopy, lists: String?, swipes: String?): Pair<String?, String?> =
        KeyPolicyDoor.ask(COPIED) { number(copy.ordinal).text(lists).text(swipes.orEmpty()) }?.run { text() to text() } ?: (null to null)

    /** Whether the long presses and swipes of the user's layouts were made settings already ([layoutGestures]); null without the library. */
    fun layoutGesturesDone(lists: String, swipes: String): Boolean? = KeyPolicyDoor.ask(GESTURES_DONE) { text(lists).text(swipes) }?.flag()

    /** `key_lists` and `key_swipes` with what 0.8.0 took from the user's [layouts] (their files' texts, those in use first): the board's `file_gestures`. */
    fun layoutGestures(lists: String, swipes: String, layouts: List<String>): Pair<String, String>? =
        KeyPolicyDoor.ask(GESTURES) { text(lists).text(swipes).texts(layouts) }?.run { if (flag()) text()!! to text()!! else null }

    /** Its slots as stored. */
    data class Swipes(val slots: String, val up: Boolean, val down: Boolean, val upAt: KeyMarks.At, val downAt: KeyMarks.At)

    /** [shortcuts] as stored. */
    fun swipes(layers: SwipeLayers?, upgraded: Boolean, shortcuts: String, symbolAt: KeyMarks.At, shortcutAt: KeyMarks.At): Swipes? = KeyPolicyDoor.ask(SWIPES) {
        flag(layers != null)
        layers?.let { number(it.up.ordinal).number(it.down.ordinal) }
        flag(upgraded).text(shortcuts).number(symbolAt.ordinal).number(shortcutAt.ordinal)
    }?.run { Swipes(text()!!, flag(), flag(), KeyMarks.At.entries[number()], KeyMarks.At.entries[number()]) }

    /**
     * 滑动图标位置's nine places, by the scene crate's key_marks::mark_places: each with the way of the four ([on], [at]: up,
     * down, left, right) on there, by index, the first where two are; null at 不显示 and a place none on has.
     */
    fun markPlaces(on: List<Boolean>, at: List<KeyMarks.At>): List<Pair<KeyMarks.At, Int?>>? = KeyPolicyDoor.ask(MARK_PLACES) {
        on.forEach { flag(it) }
        at.forEach { number(it.ordinal) }
    }?.run { all { KeyMarks.At.entries[number()] to number().takeIf { it >= 0 } } }

    private const val LISTS = 20
    private const val RENAMED_LISTS = 21
    private const val RENAMED_SWIPES = 22
    private const val SWIPES = 23
    private const val MARK_PLACES = 32
    private const val GESTURES_DONE = 38
    private const val GESTURES = 39
    private const val COPIED = 550
}

private fun Packed.item(item: ScrollItem) = when (item) {
    is ScrollItem.Text -> flag(item.asIs).text(item.text)
    is ScrollItem.Command -> number(2).text(item.key)
    is ScrollItem.Variables -> number(3).text(item.text)
}

private fun Packed.menu(menu: ScrollListMenu, store: ScrollListStore, readOnly: Boolean) =
    text(menu.list).number(menu.index).item(menu.item).text(store.serialize()).flag(readOnly)

/** A scroll column's menu, decided by the board crate's; no menu where the library did not load. */
object RustScrollMenu {
    fun entries(menu: ScrollListMenu, store: ScrollListStore, readOnly: Boolean): List<ScrollListMenu.Entry>? =
        KeyPolicyDoor.ask(ENTRIES) { menu(menu, store, readOnly) }?.run {
            if (flag()) all { ScrollListMenu.Entry(ScrollListMenu.Op.entries[number()], flag()) } else null
        }

    /** [text]: the lists to store; [undo]: for [undone]. */
    class Change(val text: String, val undo: Undo)

    /** The list and its items before and after, as the crate told them. */
    class Undo internal constructor(internal val told: Packed)

    fun change(menu: ScrollListMenu, store: ScrollListStore, shows: String?, op: ScrollListMenu.Op, readOnly: Boolean): Change? =
        KeyPolicyDoor.ask(CHANGE) { menu(menu, store, readOnly).text(shows).number(op.ordinal) }?.run {
            if (flag()) Change(text()!!, Undo(Packed().rest(this))) else null
        }

    /** The lists to store. */
    fun undone(undo: Undo, store: ScrollListStore, readOnly: Boolean): String? =
        KeyPolicyDoor.ask(UNDONE) { text(store.serialize()).flag(readOnly).add(undo.told) }?.text()

    private const val ENTRIES = 24
    private const val CHANGE = 25
    private const val UNDONE = 26
}

/** The lines a slide sends the editor, by the board crate's `space_cursor`; main thread only. None goes where the library did not load. */
class RustLineRush {
    private val kept = KeyPolicyDoor.Kept(RUSH)

    private fun Packed.line(line: Line) = flag(line == Line.Down)

    fun unlanded(line: Line, now: Long, side: CharSequence?): Int = kept.call(0) { line(line).number(now).text(side?.toString()) }?.number() ?: 0

    fun unmoved(line: Line, now: Long, read: Int): Boolean = kept.call(1) { line(line).number(now).number(read) }?.flag() == true

    fun sent(line: Line, now: Long, read: Int, lines: Int) {
        kept.call(2) { line(line).number(now).number(read).number(lines) }
    }

    fun sendable(line: Line, before: CharSequence?, after: CharSequence?, rushed: Int): Boolean =
        KeyPolicyDoor.ask(SENDABLE) { line(line).text(before?.toString()).text(after?.toString()).number(rushed) }?.flag() == true

    fun toEdge(line: Line, before: CharSequence?, after: CharSequence?, rushed: Int, whole: Boolean): Boolean =
        KeyPolicyDoor.ask(TO_EDGE) { line(line).text(before?.toString()).text(after?.toString()).number(rushed).flag(whole) }?.flag() == true

    private companion object {
        const val RUSH = 8
        const val SENDABLE = 27
        const val TO_EDGE = 28
    }
}
