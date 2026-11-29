/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.engine.lattice.Candidate
import org.fcitx.fcitx5.android.engine.learn.HabitRanker.Tier
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.user.LongWords
import org.fcitx.fcitx5.android.engine.user.LongCompletions.Completion
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry

/** Where the sentences of the user's dictionary ([Completion]) go among a [PinyinSession]'s candidates. */
internal object LongPlacing {
    // a sentence or two: more would push the words typed off the first page
    const val SHOWN = 2

    // the keyed keyboards' keys stand for a score of readings each: an import's start must be typed further
    const val KEYED_IMPORTS = 4

    /** The syllables an import's start takes on keys of [letters]: 大千's one symbol a key reads as few as letters do. */
    fun importsTyped(letters: NineKeyLetters?) = if (letters != null && letters !== ZhuyinKeys.DACHEN) KEYED_IMPORTS else LongWords.TYPED

    /** A sentence shown whole: its [entry], and [tier] if pinned or picked first under the keys. */
    class Shown(val entry: Entry, val tier: Tier?)

    /**
     * [list] with [long] put in as candidates to [rest]: second, after the first read or a pin ([pinFirst]); first
     * where its text is [pinned] or [firstHere] under these keys, as habits put a word. With each one's [Shown].
     */
    fun place(list: List<Candidate>, pinFirst: Boolean, long: List<Completion>, rest: Int, pinned: String?, firstHere: String?): Pair<List<Candidate>, Map<Candidate, Shown>> {
        if (long.isEmpty()) return list to emptyMap()
        val score = list.firstOrNull()?.score ?: 0f
        val shown = LinkedHashMap<Candidate, Shown>()
        for (l in long) {
            if (list.any { it.text == l.entry.text }) continue
            val tier = when (l.entry.text) {
                pinned -> Tier.PINNED
                firstHere -> Tier.FIRST_HERE
                else -> null
            }
            shown[Candidate(l.entry.text, rest, score, intArrayOf(l.id), intArrayOf(rest))] = Shown(l.entry, tier)
        }
        val (front, after) = shown.keys.partition { shown.getValue(it).tier != null }
        val first = if (pinFirst) minOf(1, list.size) else 0
        val second = minOf(1, list.size).coerceAtLeast(first)
        return list.subList(0, first) + front + list.subList(first, second) + after + list.subList(second, list.size) to shown
    }
}
