/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.rules.KeyMarks

/** 按键字符和快捷键's actions on its settings, by the board crate's `swipe_editor`; each null where the library did not load or its code panicked, but for [resetAll]. */
object RustKeyPage {

    /** The settings the page edits, as stored; [lists] null where not yet migrated (an old backup imported, migrated at the next start). */
    data class Stored(
        val swipes: String, val lists: String?,
        val up: Boolean, val down: Boolean, val upAt: KeyMarks.At, val downAt: KeyMarks.At,
        val scroll: String, val pet: String,
    )

    /** [tooLong]: refused, as it would have grown past what a backup restores. */
    class Outcome(val tooLong: Boolean, val stored: Stored)

    fun preset(now: Stored, orientation: SwipeOrientation) = act(PRESET, now) { flag(orientation == SwipeOrientation.FirstUp) }

    fun flipAll(now: Stored) = act(FLIP_ALL, now) { }

    fun flip(now: Stored, keys: List<String>) = act(FLIP, now) { texts(keys) }

    fun resetKeys(now: Stored, keys: List<String>) = act(RESET_KEYS, now) { texts(keys) }

    /** [way]: up or down, null all four. */
    fun setFirst(now: Stored, keys: List<String>, way: SwipeWay?) = act(SET_FIRST, now) { way(way).texts(keys) }

    fun setEmpty(now: Stored, keys: List<String>, way: SwipeWay?) = act(SET_EMPTY, now) { way(way).texts(keys) }

    /** [longPress]: whose list goes too, null for none. */
    fun resetKey(now: Stored, slotKey: String, longPress: KeyId?) = act(RESET_KEY, now) { text(slotKey).text(longPress?.name) }

    /** Without the library the scroll lists alone, which need none. */
    fun resetAll(now: Stored): Outcome = act(RESET_ALL, now) { } ?: ScrollListStore.parse(now.scroll).let {
        Outcome(tooLong = false, if (it.newer) now else now.copy(scroll = it.without(ScrollDefaults.IDS).serialize()))
    }

    /** A key's dialog's OK, its long press [RustListEditor.save]'s: only the ways not as they were are set. */
    fun save(now: Stored, slotKey: String, chosen: Map<SwipeWay, SwipeSlot>) = act(SAVE, now) { chosen(slotKey, chosen) }

    /** What 撤销 of a step from [before] to [after] stores over [now], null where something changed since; [cards]: it reset the cards of no keys too. */
    fun undone(before: Stored, after: Stored, cards: Boolean, now: Stored): Stored? {
        val without = before.takeIf { now == after }
        return unlessPanicked(without) {
            val read = KeyPolicyDoor.ask(UNDONE) { stored(before).stored(after).flag(cards).stored(now) } ?: return without
            if (read.flag()) read.stored() else null
        }
    }

    private inline fun act(op: Int, now: Stored, values: Packed.() -> Unit): Outcome? =
        unlessPanicked(null) { KeyPolicyDoor.ask(op) { stored(now); values() }?.outcome() }

    internal fun Packed.stored(s: Stored) =
        text(s.swipes).text(s.lists).flag(s.up).flag(s.down).number(s.upAt.ordinal).number(s.downAt.ordinal).text(s.scroll).text(s.pet)

    private fun Packed.way(way: SwipeWay?) = number(way?.ordinal ?: -1)

    internal fun Packed.chosen(slotKey: String, chosen: Map<SwipeWay, SwipeSlot>): Packed {
        text(slotKey).text(chosen.entries.fold(SwipeSlots.Default) { s, (way, slot) -> s.with(slotKey, way, slot) }.serialize())
        number(chosen.size)
        return apply { chosen.keys.forEach { way(it) } }
    }

    internal fun Packed.Reader.outcome() = Outcome(flag(), stored())

    private fun Packed.Reader.stored() =
        Stored(text()!!, text(), flag(), flag(), KeyMarks.At.entries[number()], KeyMarks.At.entries[number()], text()!!, text()!!)

    // policy_door.rs's
    private const val PRESET = 1010
    private const val FLIP_ALL = 1011
    private const val FLIP = 1012
    private const val RESET_KEYS = 1013
    private const val SET_FIRST = 1014
    private const val SET_EMPTY = 1015
    private const val RESET_KEY = 1016
    private const val RESET_ALL = 1017
    private const val UNDONE = 1018
    private const val SAVE = 1019
}
