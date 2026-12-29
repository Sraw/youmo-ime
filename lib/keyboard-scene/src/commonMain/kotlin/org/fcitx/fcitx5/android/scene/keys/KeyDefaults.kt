/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.keys

import org.fcitx.fcitx5.android.scene.layout.Popup

/** What a layout's key tells its default long press. */
data class NodeFacts(
    val text: String? = null,
    val label: String? = null,
    val typing: Boolean = false,
    val popup: Popup? = null,
    val letters: String? = null,
    val layoutFirst: String? = null,
    val place: Int = -1,
    val function: Boolean = false,
    val markOff: Boolean = false,
)

/** The keys' built-in long presses the app asks for by name; a layout's own are the Rust engine's (key_defaults.rs). */
object KeyDefaults {

    val COMMA = listOf(".", "?", "!", ":", ";", "\"", "'", "(", ")", "~")
    val PERIOD = listOf(",", "?", "!", ":", ";", "_", "%", "$", "^", "&")

    fun function(name: String): DefaultList? = when (name) {
        "comma" -> plain(COMMA)
        "period" -> plain(PERIOD)
        else -> null
    }

    fun preset(text: String, caps: Boolean = false): DefaultList? {
        val key = if (caps && text.length == 1 && text[0].isLowerCase()) text.uppercase() else text
        return PresetLists.of(key)?.takeIf { it.isNotEmpty() }?.let(::plain)
    }

    /** Never the user's full keyboard's symbols. */
    fun grouped(group: String, corner: String?): DefaultList {
        // ;'s capital is :, as Shift gives it: no second ; beside the lower one
        val upper = group.map { if (it == ';') ":" else it.uppercase() }
        val lower = group.map { it.toString() }
        val first = corner?.takeIf { it.isNotEmpty() }?.let { c -> if (c.length == 1 && c[0] in '0'..'9') Item(c, Commit.Keypad(c[0])) else itemOf(c) }
        val symbols = group.flatMap { PresetLists.of(it.toString()).orEmpty() }
            .filter { s -> s != first?.text && s !in upper && s !in lower && s.none(::isLetterOrDigit) }
            .distinct()
        val row = upper.map(::Item) + listOfNotNull(first) + lower.map(::Item)
        return DefaultList(row, symbols.map(::Item), first, focus = upper.size)
    }

    private fun itemOf(written: String): Item = when {
        written.startsWith("keypad:") && written.length == "keypad:".length + 1 ->
            written.last().let { Item(it.toString(), Commit.Keypad(it)) }
        written.startsWith("commit:") -> Item(written.removePrefix("commit:"), Commit.AsIs)
        written.startsWith("key:") -> Item(written.removePrefix("key:"))
        written.startsWith("code:") -> codePoint(written)?.let { Item(text(it)) } ?: Item("", Commit.Action(written))
        ACTION.matches(written) -> Item("", Commit.Action(written))
        // a bare word is an action as the reader reads it, never its letters typed
        written == "caps" || written in WORDS -> Item("", Commit.Action(written))
        else -> Item(written)
    }

    private val WORDS = setOf(
        "lang", "ime-picker", "quickphrase", "unicode", "panel-back", "panel-lock", "space-long-press", "begin-selection-swipe",
        "delete-selection", "move-selection", "lookup", "newline",
    )

    /** A half of a surrogate pair is no character to send. */
    private fun codePoint(raw: String): Int? = CODE.matchEntire(raw)?.groupValues?.get(1)?.toInt(HEX)?.takeIf { it <= MAX_CODE_POINT && it !in SURROGATES }

    private val CODE = Regex("code:U\\+([0-9A-F]{4,6})")
    private const val HEX = 16
    private const val MAX_CODE_POINT = 0x10FFFF
    private val SURROGATES = 0xD800..0xDFFF

    private val ACTION = Regex("[a-z-]+:.+")

    private fun text(cp: Int): String {
        if (cp < SUPPLEMENTARY) return cp.toChar().toString()
        val v = cp - SUPPLEMENTARY
        return charArrayOf((HIGH_SURROGATE + (v shr TEN_BITS)).toChar(), (LOW_SURROGATE + (v and LOW_MASK)).toChar()).concatToString()
    }

    private const val SUPPLEMENTARY = 0x10000
    private const val HIGH_SURROGATE = 0xD800
    private const val LOW_SURROGATE = 0xDC00
    private const val TEN_BITS = 10
    private const val LOW_MASK = 0x3FF

    // a letter here is one with two cases, as the Rust engine takes it
    private fun isLetterOrDigit(c: Char): Boolean = c in '0'..'9' || c.toString().let { it.lowercase() != it.uppercase() }

    private fun plain(texts: List<String>): DefaultList = texts.map(::Item).let { DefaultList(emptyList(), it, it.first()) }
}
