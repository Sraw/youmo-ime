/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

/**
 * 往后排: the words the user demoted moved off the first page, once, as a list is made. The host acts on the
 * indexes it fetched, so nothing before [place]'s `frozen` moves; what is read later only goes after.
 */
internal object Demotions {

    /**
     * [list] with the [demoted] ones of its first [page] (from `frozen` on) moved to [page] (or `frozen`, if
     * later), keeping their order, the rest moved up; to the end where the list is shorter. [anchored] ones (a
     * custom phrase at its order) keep their places, the others go round them.
     */
    fun <T> place(list: List<T>, frozen: Int, page: Int, demoted: (T) -> Boolean, anchored: (T) -> Boolean = { false }): List<T> {
        val head = minOf(page, list.size)
        if (frozen >= head) return list
        val moving = (frozen until head).filter { demoted(list[it]) && !anchored(list[it]) }
        if (moving.isEmpty()) return list
        val gone = moving.toHashSet()
        val fixed = (frozen until list.size).filter { it !in gone && anchored(list[it]) }.toHashSet()
        val others = (frozen until list.size).filter { it !in gone && it !in fixed }.map { list[it] }
        val to = maxOf(page, frozen)
        // the free places before [to] are filled first, by those that stay
        val before = (frozen until to).count { it !in fixed }
        val order = (others.take(before) + moving.map { list[it] } + others.drop(before)).iterator()
        val out = ArrayList<T>(list.size)
        for (i in list.indices) out += if (i < frozen || i in fixed) list[i] else order.next()
        return out
    }
}
