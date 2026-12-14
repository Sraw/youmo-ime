/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.layout.LayoutCheck.Finding

/** What a layout lacks of what the app's board and its family have, and a number board's letters: [LayoutCheck]'s warnings. */
internal object LayoutLacks {
    /**
     * What [layout] lacks of its [base] and its family, each thing told once: a function key, a slot, the digits, the
     * letters. A number board's digits are held by what they type, each pad's by its scenes ([padNeeds]).
     */
    fun lacks(
        layout: Layout,
        fragments: Map<String, Fragment>,
        base: Layout,
        baseFragments: Map<String, Fragment>,
        padNeeds: Map<String, List<String>>,
    ): List<Finding> {
        if (layout.family !in LayoutCheck.FAMILIES) return emptyList()
        val everywhere = everywhere(layout, fragments, LayoutCheck.cells(base, baseFragments))
        return findings((everywhere + onPads(padNeeds, everywhere)).toList())
    }

    /** A thing lacked: a role, a slot's kind, a key the family wants; [item] one digit or letter of [what]. */
    private data class Lack(val what: String, val item: String? = null)

    private fun everywhere(layout: Layout, fragments: Map<String, Fragment>, theirs: List<Cell>): Set<Lack> {
        val mine = LayoutCheck.cells(layout, fragments)
        val own = roles(mine)
        val out = LinkedHashSet<Lack>()
        (slots(theirs) - slots(mine)).mapTo(out) { Lack(it) }
        (roles(theirs).filter { it in LayoutCheck.ROLES } - own).mapTo(out) { Lack(it) }
        // 大千's number row is 注音 symbols and tones, told as those
        if (layout.family != "number" && layout.family != "zhuyin") (digits(theirs) - digits(mine)).mapTo(out) { Lack(DIGITS, it) }
        out += familyLacks(layout, fragments, mine, own, theirs)
        return out
    }

    private fun familyLacks(layout: Layout, fragments: Map<String, Fragment>, mine: List<Cell>, own: Set<String>, theirs: List<Cell>): List<Lack> = when (layout.family) {
        "letters" -> listOf(SPACE, "shift").filter { it !in own }.map { Lack(it) } + letters(LayoutCheck.lettersLacking(layout, fragments))
        "grouped" -> listOf(SPACE).filter { it !in own }.map { Lack(it) } + letters(Groups.missing(LayoutCheck.groups(layout, fragments)))
        LUAN17 -> {
            val ids = mine.mapNotNull { it.id }.toSet()
            listOf(SPACE).filter { it !in own }.map { Lack(it) } + LUAN17_LETTERS.filter { it.toString() !in ids }.map { Lack(LUAN17, it.toString()) }
        }
        in LayoutCheck.ZHUYIN_FAMILIES -> (zhuyinTyped(theirs) - zhuyinTyped(mine)).map { Lack(ZHUYIN, it) }
        "symbols" -> if (mine.filterIsInstance<Key>().any { it.attrs.actions["send"] == PANEL_BACK }) emptyList() else listOf(Lack(PANEL_BACK))
        else -> emptyList()
    }

    // what a 注音 board's keys and their lists type: a symbol as its key shows it (注音九键's group as one), a tone's mark
    private fun zhuyinTyped(cells: List<Cell>): Set<String> {
        fun typed(send: String?, shown: String?): String? = when {
            send == "action:zhuyin" -> shown
            send != null && send.startsWith("action:tone-") -> LayoutCheck.typed(send)
            else -> null
        }
        return cells.filterIsInstance<Key>().flatMapTo(LinkedHashSet()) { k ->
            LayoutCheck.states(k, k.attrs).mapNotNull { typed(it.actions["send"], (it.label as? Text.Literal)?.text) } +
                k.popup?.items.orEmpty().mapNotNull { (text, send) -> typed(send, text) }
        }
    }

    private fun letters(missing: String): List<Lack> = missing.map { Lack(LETTERS, it.toString()) }

    // each pad's needs not lacked everywhere
    private fun onPads(padNeeds: Map<String, List<String>>, everywhere: Set<Lack>): Set<Lack> =
        padNeeds.values.flatten().map { n -> if (LayoutCheck.DIGIT.matches(n)) Lack(PAD_DIGITS, n) else Lack(n) }.filterTo(LinkedHashSet()) { it !in everywhere }

    private fun findings(lacks: List<Lack>): List<Finding> {
        // 地球键's way round (长按空格) needs the space bar: lacking both, one finding says both
        val noSpace = Lack(LANG) in lacks && Lack(SPACE) in lacks
        return lacks.filter { !noSpace || it != Lack(SPACE) }.groupBy { it.what }.toList().sortedBy { (what, _) -> order(what) }
            .flatMap { (what, each) -> told(what, each, noSpace) }
    }

    // the digits and letters in one finding
    private fun told(what: String, each: List<Lack>, noSpace: Boolean): List<Finding> = when (what) {
        DIGITS, PAD_DIGITS, LETTERS, LUAN17, ZHUYIN -> listOf(finding(what, each.mapNotNull { it.item }.sorted().joinToString(" ")))
        LANG -> listOf(finding(if (noSpace) LANG_NO_SPACE else what))
        else -> each.map { finding(what) }
    }

    private fun finding(what: String, items: String = "") = Finding(0, "lacks", listOf(what, items).dropLastWhile { it.isEmpty() })

    private fun order(what: String): Int = LACKS_ORDER.indexOf(what).let { if (it < 0) LACKS_ORDER.size else it }

    private fun slots(c: List<Cell>) = c.filterIsInstance<Slot>().map { it.kind }.filter { it in LayoutReader.NEEDED_SLOTS }.toSet()

    private fun roles(c: List<Cell>) = c.filterIsInstance<Key>().mapNotNull { it.attrs.role }.toSet()

    private fun digits(c: List<Cell>) = c.filterIsInstance<Key>().map { it.id }.filter { LayoutCheck.DIGIT.matches(it) }.toSet()

    const val DIGITS = "digits"
    const val PAD_DIGITS = "pad-digits"
    const val LETTERS = "letters"
    const val ZHUYIN = "zhuyin"

    /** 乱序17's family: its keys each a letter the engine reads as the full keyboard's 双拼, so 双拼's alone, under 乱序17. */
    const val LUAN17 = "luan17"

    // the letters 乱序17's keys send, by key id
    private const val LUAN17_LETTERS = "hszbxmldywjncqgft"
    private const val LANG = "lang"
    private const val LANG_NO_SPACE = "lang-no-space"
    private const val SPACE = "space"
    private const val PANEL_BACK = "panel-back"

    /** What 0.6.0 refused any theme pack's board for lacking, drawing the app's (its `judge`): a slot, ⌫, 回车, 地球键, a digit. */
    val REFUSED_060: Set<String> = LayoutCheck.ROLES + LayoutReader.NEEDED_SLOTS + setOf(LANG_NO_SPACE, DIGITS, PAD_DIGITS)

    private val LACKS_ORDER = listOf("backspace", "enter", "back", PANEL_BACK, LANG, SPACE, "shift", DIGITS, PAD_DIGITS, LETTERS, LUAN17, ZHUYIN) + LayoutReader.NEEDED_SLOTS

    /** A number board's keys typing a letter (a tap's text, or `letters=`): told, a number field wants none. */
    fun padLetters(layout: Layout, fragments: Map<String, Fragment>): List<Finding> {
        if (layout.family != "number") return emptyList()
        fun letter(send: String?) = LayoutCheck.typed(send)?.any { it in 'a'..'z' || it in 'A'..'Z' } == true
        return LayoutCheck.keysOf(layout, fragments).filter { (k, a) -> k.letters != null || LayoutCheck.states(k, a).any { letter(it.actions["send"]) } }
            .map { (k, _) -> Finding(k.line, "pad-letters", listOf(k.id)) }.distinct()
    }
}
