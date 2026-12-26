/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.keys.Item
import org.fcitx.fcitx5.android.scene.keys.KeyId

/** What a key's long press, swipes and marks depend on that changes while a keyboard shows. */
data class KeyState(
    val caps: Boolean = false,
    val roots: ((Char) -> String?)? = null,
    /** The punctuation the engine types now (`.` 。): an item typed as a key is shown as it would be typed. */
    val punctuation: Map<String, String> = emptyMap(),
    /** A table's keys labelled with its roots: a letter's corner the letter. */
    val letterCorners: Boolean = false,
    val ways: KeySwipe.Ways = KeySwipe.Ways.Both,
    val spots: KeyMarks.Spots = KeyMarks.Spots(KeyMarks.At.SymbolDefault, KeyMarks.At.ShortcutDefault),
    /** A character key's left and right swipes' places, drawn by the Rust scene with [ways]' left and right on. */
    val leftAt: KeyMarks.At = KeyMarks.At.Left,
    val rightAt: KeyMarks.At = KeyMarks.At.Right,
    /** The second or the minute, as fast as the user's lists or slots of variables move, else 0: a new one is a new state. */
    val moment: Long = 0,
    /** A command's short name by the app's language, for a slot drawn as text ([SwipeSlot.Command.asText]); one map kept, compared at once. */
    val commandTexts: Map<KeyCommand, String> = emptyMap(),
    val besideOne: BesideOne = BesideOne(),
)

/**
 * The nine keys' left column, which 1 shows what it lacks of: [lists] the stored scroll lists, [field] as their rule
 * reads it (`url`, `email`, null).
 */
data class BesideOne(val lists: String = "", val english: Boolean = false, val field: String? = null)

/** [focus] the first item, under the finger; [own] the row's middle (-1 with no row), where the row centres when the first is not in it. */
sealed interface KeyPopup {
    /** [templates]: by item, the variables text it was filled in from (null: none; empty: no item has any). */
    data class Items(
        val items: List<Item>,
        val labels: List<String>,
        val inRow: Int,
        val focus: Int,
        val own: Int = -1,
        val templates: List<String?> = emptyList(),
    ) : KeyPopup

    data class Roots(val text: String) : KeyPopup
}

/** As the settings' editor starts it: [first] null for none, [user] null when unset. */
data class KeyEdit(val items: List<String>, val first: String?, val user: UserList?) {
    companion object {
        /** `*` for the list's first item, `!` for none, else the item. */
        fun firstToStore(first: String?, items: List<String>): First = when (first) {
            null -> First.None
            UserList.firstOf(First.Default, items) -> First.Default
            else -> First.Literal(first)
        }
    }
}

/** [first]: what 长按首选 types, the corner shows and the long press opens on; [corner] as a screen reader says it. */
data class ResolvedKey(
    val id: KeyId,
    val popup: KeyPopup?,
    val first: Item?,
    val firstShown: String?,
    val swipe: KeySwipe.Key,
    val upMark: MarkContent,
    val downMark: MarkContent,
    val corner: String? = null,
    val firstTemplate: String? = null,
)
