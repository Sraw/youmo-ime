/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.engine.Expand
import org.fcitx.fcitx5.android.scene.engine.ExpandedKey
import org.fcitx.fcitx5.android.scene.rules.KeyNames

/** Which code tables a layout has every key of. */
object TableKeys {
    private val LETTERS = KeyNames.LETTERS.joinToString("")

    /**
     * The keys each table's codes are typed with, by its input method. No key is asked for that no code has (仓颉's and
     * 二笔's wildcard `*`), nor one no board of the app's has (二笔's `/` and `'`). The first's are in every other's.
     */
    val TABLES = mapOf(
        "engine-wubi" to LETTERS.dropLast(1),
        "engine-cangjie" to LETTERS,
        "engine-ziranma" to LETTERS,
        "engine-erbi" to "$LETTERS;,.",
        "engine-wubipinyin" to LETTERS.dropLast(1),
    )

    /** The families a table is typed on. */
    val FAMILIES = setOf("letters", "grouped", "nine")

    // the 18 keys': 双拼's `;` beside their l, which a table does not read there
    private val G18 = listOf("q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l;", "z", "xc", "v", "bn", "m").sorted()

    // a digit's as on a phone; which the user gave it is no matter of the layout's
    private val NINE = mapOf("2" to "abc", "3" to "def", "4" to "ghi", "5" to "jkl", "6" to "mno", "7" to "pqrs", "8" to "tuv", "9" to "wxyz")

    /**
     * The letters, `;`, `,` and `.` a tap types on [layout] while a table is on, one of a key's several too; a swipe or a long press is
     * no code. None on a family no table is typed on.
     */
    fun typed(layout: Layout, fragments: Map<String, Fragment>): String {
        if (layout.family !in FAMILIES) return ""
        val sends = LayoutCheck.tableEnvs().flatMap { env -> Expand.rows(layout, fragments, env).orNull().orEmpty() }
            .flatMap { it.items }.filterIsInstance<ExpandedKey>().mapNotNull { it.attrs.actions["send"] }.toSet()
        val several = when (layout.family) {
            "grouped" -> grouped(LayoutCheck.groups(layout, fragments))
            "nine" -> NINE.filterKeys { it in sends }.values.joinToString("")
            else -> ""
        }
        return "$LETTERS;,.".filter { "$it" in sends || LayoutCommands.press(it) in sends || it in several }
    }

    // as NineKeyLetters.custom tells the app's: the groups in any order, a group's letters in theirs
    private fun grouped(groups: List<String>): String = groups.map { it.replace(" ", "") }.sorted().let { if (it == G18) LETTERS else it.joinToString("") }

    /** Each table and those of its keys [layout] lacks, empty where it may be typed there; none for a family no table is typed on. */
    fun of(layout: Layout, fragments: Map<String, Fragment>): Map<String, String> =
        if (layout.family in FAMILIES) typed(layout, fragments).let { typed -> TABLES.mapValues { missing(it.key, typed) } } else emptyMap()

    /** The keys of table [im] that are not among the [typed]. */
    fun missing(im: String, typed: String): String = TABLES[im].orEmpty().filter { it !in typed }

    /** [missing] as a page names them: `C、;`. */
    fun said(missing: String): String = missing.uppercase().toList().joinToString("、")

    /** One where not even the first table can be typed, else one for each that cannot. */
    internal fun findings(typed: String): List<LayoutCheck.Finding> {
        val none = missing(TABLES.keys.first(), typed)
        if (none.isNotEmpty()) return listOf(LayoutCheck.Finding(0, "table-none", listOf(none)))
        return TABLES.keys.map { it to missing(it, typed) }.filter { it.second.isNotEmpty() }.map { (im, m) -> LayoutCheck.Finding(0, "table-some", listOf(im, m)) }
    }
}
