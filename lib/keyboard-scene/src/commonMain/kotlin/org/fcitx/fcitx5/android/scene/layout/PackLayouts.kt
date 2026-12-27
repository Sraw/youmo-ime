/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

object PackLayouts {
    val FRAGMENTS = setOf("grouped-bottom")

    /** The app's boards a pack's file is drawn in place of. */
    private val REPLACED = setOf(
        "emoji", "emoji-search", "emoticon", "expanded-bottom", "expanded-side", "luan17", "number-row", "stroke", "wide-columns", "wide-pad",
        "zhuyin", "zhuyin-nine",
    )

    /** A board the user picks among their own layouts ([KeyData.LISTED]) is not stood for: its file becomes a user layout. */
    fun replaces(id: String): Boolean = id in REPLACED || id in FRAGMENTS

    const val MAX_BYTES = 128L * 1024

    /** A pack's 乱序17 made before its keys had their own lists names them as the full keyboard's: read as 乱序17's, or the app's would not match. */
    fun aliased(id: String, text: String): String = if (id != "luan17") text else OLD_LUAN17.replace(text) { it.groupValues[1] + "luan17/" }

    private val OLD_LUAN17 = Regex("""(shortcut\s*=\s*["'])full/""")

    sealed interface Converted {
        class Done(
            val id: String,
            val name: String,
            val text: String,
            val renames: Map<String, String>,
            val problems: List<LayoutCheck.Finding>,
            val own: String = name,
            val commits: List<String> = emptyList(),
            /** Lacking what 0.6.0 refused it for: its user drew the app's, so it is not switched in for them. */
            val refusedBy060: Boolean = false,
        ) : Converted

        class Not(val why: String) : Converted
    }

    fun idOf(theme: String, id: String): String = "t" + hash(theme) + "-" + id

    private fun hash(text: String): String {
        var h = FNV_OFFSET
        for (b in text.encodeToByteArray()) h = (h xor (b.toUInt() and 0xFFu)) * FNV_PRIME
        return h.toString(HEX).padStart(HEX_DIGITS, '0')
    }

    private const val FNV_OFFSET = 2166136261u
    private const val FNV_PRIME = 16777619u
    private const val HEX = 16
    private const val HEX_DIGITS = 8
}
