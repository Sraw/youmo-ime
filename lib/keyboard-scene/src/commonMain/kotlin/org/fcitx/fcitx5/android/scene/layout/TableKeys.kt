/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.engine.Expand
import org.fcitx.fcitx5.android.scene.engine.ExpandedKey
import org.fcitx.fcitx5.android.scene.rules.KeyNames

/** Which code tables a layout for letters has every key of. */
object TableKeys {
    private val LETTERS = KeyNames.LETTERS.joinToString("")

    /**
     * The keys each table's codes are typed with, by its input method: 二笔 has codes with `;`, and `*` stands for any
     * key of a 仓颉 or 二笔 code. The first's are in every other's.
     */
    val TABLES = mapOf(
        "engine-wubi" to LETTERS.dropLast(1),
        "engine-cangjie" to "$LETTERS*",
        "engine-ziranma" to LETTERS,
        "engine-erbi" to "$LETTERS;*",
        "engine-wubipinyin" to LETTERS.dropLast(1),
    )

    /** The letters, `;` and `*` a tap types on [layout] while a table is on; a swipe or a long press is no code. */
    fun typed(layout: Layout, fragments: Map<String, Fragment>): String {
        val sends = LayoutCheck.tableEnvs().flatMap { env -> Expand.rows(layout, fragments, env).orNull().orEmpty() }
            .flatMap { it.items }.filterIsInstance<ExpandedKey>().mapNotNull { it.attrs.actions["send"] }.toSet()
        return "$LETTERS;*".filter { "$it" in sends || LayoutCommands.press(it) in sends }
    }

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
