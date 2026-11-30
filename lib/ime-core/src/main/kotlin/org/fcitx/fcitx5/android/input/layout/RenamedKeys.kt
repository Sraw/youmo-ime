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
    private val LUAN17_RENAMES: Map<String, String> = "hszbxmldywjncqgft".associate { "full/$it" to "luan17/$it" }

    const val LUAN17_COPIED = "luan17"

    /**
     * The user's [LUAN17_RENAMES] settings copied to 乱序17's own keys once: the texts to store, null where one stays (a later version's).
     * The mark is written even with nothing to copy, else later full-keyboard edits would be copied at the next start.
     */
    fun luan17(lists: String?, swipes: String?): Pair<String?, String?> = copiedOnce(lists, swipes, LUAN17_RENAMES, LUAN17_COPIED)

    /** 笔画's 3×3 by the nine key each sits on (`t9/1`, now `stroke/1`). */
    private val STROKE_RENAMES: Map<String, String> = (1..9).associate { "t9/$it" to "stroke/$it" }

    const val STROKE_COPIED = "stroke"

    /** The user's nine-key settings copied to 笔画's own keys once, as [luan17]. */
    fun stroke(lists: String?, swipes: String?): Pair<String?, String?> = copiedOnce(lists, swipes, STROKE_RENAMES, STROKE_COPIED)

    /** 笔画's 0 by the nine keys' (`fn/zero`, now `stroke/0`). */
    private val STROKE_ZERO_RENAMES: Map<String, String> = mapOf("fn/zero" to "stroke/0")

    // a mark of its own: 0.7.0's test builds have [STROKE_COPIED] from before 笔画 had a 0, and a 3×3 copied again would undo a reset
    const val STROKE_ZERO_COPIED = "stroke0"

    /** The user's nine-key 0 copied to 笔画's once, as [stroke]. */
    fun strokeZero(lists: String?, swipes: String?): Pair<String?, String?> = copiedOnce(lists, swipes, STROKE_ZERO_RENAMES, STROKE_ZERO_COPIED)

    private fun copiedOnce(lists: String?, swipes: String?, renames: Map<String, String>, mark: String): Pair<String?, String?> {
        val l = KeyLists.parse(lists)?.takeIf { mark !in it.copied }?.let { parsed ->
            val copied = keyLists(lists, renames)?.let(KeyLists::parse) ?: parsed
            copied.copied(mark).serialize()
        }
        val s = swipes.orEmpty().takeUnless(SwipeSlots::isLater)?.let(SwipeSlots::parse)?.takeIf { mark !in it.copied }?.let { parsed ->
            val copied = keySwipes(swipes, renames)?.let(SwipeSlots::parse) ?: parsed
            copied.copied(mark).serialize()
        }
        return l to s
    }
}
