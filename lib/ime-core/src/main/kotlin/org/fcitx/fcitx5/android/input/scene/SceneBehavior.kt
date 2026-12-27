/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.scene.theme.SoundKey

/** A layout action (the layout reader's action patterns) as what it does; [Placeholder]s map by the keyboard's own table. */
sealed interface SceneAction {
    data class Key(val text: String) : SceneAction

    data class Sym(val name: String) : SceneAction

    data class Layout(val name: String) : SceneAction

    /** [name] null (`picker:`): the one shown last. */
    data class Picker(val name: String?) : SceneAction

    data class Commit(val text: String) : SceneAction

    data class Code(val codePoint: Int) : SceneAction

    /** Typed, or its candidate picked while typing. */
    data class Keypad(val digit: Int) : SceneAction

    data class Caps(val lock: Boolean) : SceneAction

    data class Shortcut(val name: String) : SceneAction

    data class EmojiSearch(val arg: String) : SceneAction

    data class Command(val name: String) : SceneAction

    data class Placeholder(val name: String) : SceneAction

    /** A key's `letters=` with no `send=`: its code by where the finger fell, as the engine reads the groups. */
    data class Group(val letters: String) : SceneAction

    companion object {
        private const val HEX = 16
        private const val MAX_CODE_POINT = 0x10FFFF
        private val SURROGATES = 0xD800..0xDFFF
        private val CODE_LENGTH = 6..8

        private val NAMED = Regex("([a-z-]+):(.*)")

        /** Null for anything outside the vocabulary (logged: the reader lets none through). */
        fun of(raw: String): SceneAction? {
            if (raw.isNotEmpty() && raw.codePointCount(0, raw.length) == 1) return Key(raw)
            val m = NAMED.matchEntire(raw)
            if (m == null) {
                return when (raw) {
                    "caps" -> Caps(false)
                    else -> Command(raw)
                }
            }
            val (kind, arg) = m.destructured
            return named(raw, kind, arg).also { if (it == null) CoreLog.e("scene action: \"$raw\" is none the app has") }
        }

        // U+ and four to six capital hex digits, a scalar value, as the reader takes it
        private fun codePoint(arg: String): Int? = arg.takeIf { it.startsWith("U+") && it.length in CODE_LENGTH }
            ?.substring(2)?.takeIf { d -> d.all { it in '0'..'9' || it in 'A'..'F' } }?.toInt(HEX)
            ?.takeIf { it <= MAX_CODE_POINT && it !in SURROGATES }

        private fun named(raw: String, kind: String, arg: String): SceneAction? = when (kind) {
            "sym" -> Sym(arg)
            "layout" -> arg.ifEmpty { null }?.let(::Layout)
            "picker" -> Picker(arg.ifEmpty { null })
            "commit" -> Commit(arg)
            "code" -> codePoint(arg)?.let(::Code)
            "keypad" -> arg.toIntOrNull()?.takeIf { it in 0..9 }?.let(::Keypad)
            "caps" -> if (arg == "lock") Caps(true) else null
            "shortcut" -> Shortcut(arg)
            "emoji-search" -> arg.takeIf { it == "on" || it == "off" }?.let(::EmojiSearch)
            "action" -> Placeholder(arg)
            else -> null
        }
    }
}

/**
 * All a drawn key does, from its layout node; equal for nodes that do the same, so a remade scene keeps its keys.
 * A typing key shows a bubble, a function key none, unless its `preview=` says otherwise; a board's
 * `preview="off"` wins over its keys. A one-character key with no long press offers its character's preset.
 */
data class SceneBehavior(
    val id: String,
    val role: String?,
    val press: SceneAction?,
    val longPress: SceneAction?,
    val repeat: Boolean,
    val swipe: SceneAction?,
    val doubleTap: SceneAction?,
    val bubble: Bubble?,
    val popup: LongPopup?,
    val menu: List<MenuChoice>,
    /** Its sound= and, where that is `standard`, its kind (SoundKey.of). */
    val sound: SoundKey,
    /** Its sound= alone, so a key of no theme sound clicks as it always has. */
    val systemSound: SoundKey,
    /** Each swipe locked to its axis (the space's cursor, backspace's selection). */
    val bothWays: Boolean,
    val shortcut: String?,
) {
    /** [corner]: what a swipe types; a named key's is empty (its resolver's). */
    data class Bubble(val content: String, val corner: String?)

    sealed interface LongPopup {
        /** The user's 按键字符 for [label], mapped as punctuation where [transformPunctuation]. */
        data class Preset(val label: String, val transformPunctuation: Boolean) : LongPopup

        data class Listed(val items: List<String>, val asIs: Boolean) : LongPopup

        /** Made as it opens (GroupedKeyboard.longPressOf): `letters=` with no popup written, or `from="group"`. */
        data class Letters(val letters: String) : LongPopup

        data class Composed(val from: String) : LongPopup
    }

    data class MenuChoice(val label: String, val icon: String?, val action: SceneAction?)
}
