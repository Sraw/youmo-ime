/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

/** What the check of a layout found, whether it may be imported or saved. */
object LayoutCheck {
    data class Finding(val line: Int, val key: String, val args: List<String> = emptyList()) {
        override fun toString(): String = (if (line > 0) "line $line: " else "") + key + args.joinToString("") { " [$it]" }
    }

    /** [commits] lists only `commit:` texts the base's same-id keys do not type (the import shows what is new). */
    data class Report(
        val errors: List<Finding>,
        val warnings: List<Finding>,
        val family: String?,
        val ims: List<String>,
        val pads: List<String>,
        val commits: List<String>,
        val minApp: String,
        /** What each built-in table lacks on it. */
        val tables: Map<String, String> = emptyMap(),
    ) {
        val ok: Boolean get() = errors.isEmpty()
    }

    val FAMILIES = listOf("letters", "grouped", "nine", "luan17", "zhuyin", "zhuyin-nine", "number", "symbols")

    /** Prefixes of the app's key names (SlotDefaults, KeyCaps, KeyListsMigration rely on them): no own id or name may use one. */
    val NAME_PREFIXES = listOf("full", "luan17", "g14", "g18", "t9", "zy9", "zyfull", "num", "stroke", "fn")

    const val MAX_ID = 32

    /** [text] less what may not be in a layout's name: controls, format characters, line or paragraph separators. */
    fun plain(text: String): String = text.filterNot { it.category in HIDDEN }

    private val HIDDEN = setOf(CharCategory.CONTROL, CharCategory.FORMAT, CharCategory.LINE_SEPARATOR, CharCategory.PARAGRAPH_SEPARATOR)
}
