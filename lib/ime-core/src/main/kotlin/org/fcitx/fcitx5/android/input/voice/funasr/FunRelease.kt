/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/**
 * At the release, which blocks not yet recognized whole still are, within [FunConfig.releaseBudgetMs]: the last
 * first, then the rest from the newest back, as many as fit; the others take their parts' text.
 */
object FunRelease {

    /** [costs]: each pending block's predicted ms, oldest first; [lastIsTalks]: the last of them ends the talk. */
    fun plan(costs: List<Double>, lastIsTalks: Boolean, budgetMs: Long): BooleanArray {
        val chosen = BooleanArray(costs.size)
        var left = budgetMs.toDouble()
        var from = costs.size - 1
        if (lastIsTalks && from >= 0) {
            if (costs[from] <= left) {
                chosen[from] = true
                left -= costs[from]
            }
            from--
        }
        for (i in from downTo 0) {
            if (costs[i] <= left) {
                chosen[i] = true
                left -= costs[i]
            }
        }
        return chosen
    }

    /**
     * Then of those [chosen], which are recognized with the end before them ([seamCosts], null where there is none to
     * take): newest first, while what [plan] left of [budgetMs] pays the difference, so none chosen is put out.
     */
    fun seams(costs: List<Double>, seamCosts: List<Double?>, chosen: BooleanArray, budgetMs: Long): BooleanArray {
        val seams = BooleanArray(costs.size)
        var left = budgetMs - costs.indices.filter { chosen[it] }.sumOf { costs[it] }
        for (i in costs.indices.reversed()) {
            val extra = seamCosts[i]?.takeIf { chosen[i] }?.let { it - costs[i] } ?: continue
            if (extra <= left) {
                seams[i] = true
                left -= extra
            }
        }
        return seams
    }
}
