/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

/** Where emoji go among pinyin and table candidates: the first [NAMES] candidates' ([EmojiData.of]), at most [MAX], after the first [AFTER]; never learned. */
object EmojiCandidates {
    const val AFTER = 2
    const val MAX = 2

    /** The candidates whose emoji are offered: about what the bar shows before scrolling, so a name in sight brings its own. */
    const val NAMES = 5

    /** None if none of the first [NAMES] is [whole] (a word from the input's start) or all are listed already. */
    fun <T> place(candidates: List<T>, emoji: (String) -> List<String>, text: (T) -> String, whole: (T) -> Boolean = { true }, make: (String) -> T): List<T> =
        placed(candidates, candidates, emoji, text, whole, make = make).first

    /**
     * [candidates] with the emoji of [shown]'s first [NAMES] after the first [AFTER], plus the emoji added. With none
     * added, returns [candidates] itself: PinyinSession.place reuses work by that identity. A word [lifted] to the
     * emoji's place keeps it, the emoji right after: the user's habit beats an aside.
     */
    fun <T> placed(
        candidates: List<T>,
        shown: List<T>,
        emoji: (String) -> List<String>,
        text: (T) -> String,
        whole: (T) -> Boolean,
        phrases: (String) -> List<String> = { emptyList() },
        lifted: (T) -> Boolean = { false },
        make: (String) -> T,
    ): Pair<List<T>, List<String>> {
        val top = shown.take(NAMES)
        val names = top.filter(whole).map(text)
        if (names.isEmpty()) return candidates to emptyList()
        // the built-ins stay the first candidate's alone
        val firstPhrases = if (whole(top[0])) phrases else { _ -> emptyList() }
        val added = pick(names, emoji, firstPhrases) { e -> candidates.any { text(it) == e } }
        if (added.isEmpty()) return candidates to added
        // the lifted words are one run (HabitRanker.raise): the emoji go after it, never inside
        var at = (AFTER..minOf(AFTER + 1, candidates.size - 1)).firstOrNull { lifted(candidates[it]) } ?: minOf(AFTER, candidates.size)
        while (at < candidates.size && lifted(candidates[at])) at++
        return candidates.subList(0, at) + added.map(make) + candidates.subList(at, candidates.size) to added
    }

    /** [words]' emoji in their order (at most [MAX] in all, none [listed] already nor twice), preceded by the built-in phrases the first stands for (日期's dates), so methods without `rq` get them too. */
    fun pick(words: List<String>, emoji: (String) -> List<String>, phrases: (String) -> List<String> = { emptyList() }, listed: (String) -> Boolean): List<String> {
        val picked = ArrayList<String>(words.firstOrNull()?.let(phrases).orEmpty().filterNot(listed))
        val phrased = picked.size
        for (w in words) {
            if (picked.size - phrased == MAX) break
            for (e in emoji(w).take(MAX + AFTER)) if (picked.size - phrased < MAX && !listed(e) && e !in picked.subList(phrased, picked.size)) picked += e
        }
        return picked
    }
}
