/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.keys.KeyId

/** A pack's key settings copied from old to new names as its layout is converted, the old kept; never over the user's; null where nothing changes or the text is not this version's. */
object RenamedKeys {

    /** Whole lists: items, first and marks. */
    fun keyLists(text: String?, renames: Map<String, String>): String? {
        val lists = KeyLists.parse(text) ?: return null
        var out = lists
        for ((old, new) in renames) {
            val list = lists[KeyId(old)]
            if (list != null && out[KeyId(new)] == null) out = out.plus(KeyId(new), list)
        }
        return out.takeIf { it != lists }?.serialize()
    }

    /** Up and down apart. */
    fun keySwipes(text: String?, renames: Map<String, String>): String? {
        val slots = SwipeSlots.parse(text.orEmpty())
        var out = slots
        for ((old, new) in renames) {
            for (up in listOf(true, false)) {
                if (slots.isSet(old, up) && !out.isSet(new, up)) out = out.with(new, up, slots.resolve(old, up))
            }
        }
        return out.takeIf { it != slots }?.serialize()
    }

    /** What every 乱序17 key was named before it had its own (`full/h`, now `luan17/h`). */
    val LUAN17: Map<String, String> = "hszbxmldywjncqgft".associate { "full/$it" to "luan17/$it" }

    const val LUAN17_COPIED = "luan17"

    /**
     * The user's [LUAN17] settings copied to 乱序17's own keys once, as they are, its mark written with them (a new
     * install's too, or the full keyboard's later settings would be copied at the next start): the texts to store, each null where it stays.
     * A later version's text is left alone.
     */
    fun luan17(lists: String?, swipes: String?): Pair<String?, String?> {
        val l = KeyLists.parse(lists)?.takeIf { LUAN17_COPIED !in it.copied }?.let { parsed ->
            val copied = keyLists(lists, LUAN17)?.let(KeyLists::parse) ?: parsed
            copied.copied(LUAN17_COPIED).serialize()
        }
        val s = swipes.orEmpty().takeUnless(SwipeSlots::isLater)?.let(SwipeSlots::parse)?.takeIf { LUAN17_COPIED !in it.copied }?.let { parsed ->
            val copied = keySwipes(swipes, LUAN17)?.let(SwipeSlots::parse) ?: parsed
            copied.copied(LUAN17_COPIED).serialize()
        }
        return l to s
    }
}
