/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.Row

/**
 * A layout's letter groups as the engine reads a grouped keyboard: exactly the built-in groups in any order is the
 * built-in [NineKeyLetters] (codes and learning unchanged); another grouping of a to z is one of its own.
 */
object SceneGroups {
    /** An included fragment's where it is included; a key's own letters, whatever its condition. */
    fun of(layout: Layout, fragments: Map<String, Fragment> = emptyMap()): List<String> =
        keys(layout, fragments).mapNotNull { it.letters?.group }

    private fun keys(layout: Layout, fragments: Map<String, Fragment>): List<Key> = layout.parts.flatMap { part ->
        when (part) {
            is Row -> listOf(part)
            is Include -> fragments[part.src]?.rows.orEmpty()
        }
    }.flatMap { row -> row.cells.filterIsInstance<Key>() }

    /** Null where they make none ([NineKeyLetters.problem]); pure: not in use till the session says so ([NineKeyLetters.inUse]). */
    fun letters(groups: List<String>): NineKeyLetters? = if (NineKeyLetters.problem(groups) != null) null else NineKeyLetters.custom(groups)

    /** Whose keyboard a layout's own groups would be: 双拼's hold every key its scheme types, `;` too for [SHUANGPIN_SEMICOLON]; a 码表's were asked as the layout was chosen. */
    enum class Typist { PINYIN, SHUANGPIN, SHUANGPIN_SEMICOLON, TABLE }

    sealed interface Taken {
        /** Its codes, record and wiring as they always were. */
        data object BuiltIn : Taken

        /** Typed as the input method's own keyboard. */
        class Own(val letters: NineKeyLetters, val written: List<String>) : Taken

        /** The layout gone by whole, the built-in keyboard drawn and typed. */
        class Refused(val why: String) : Taken
    }
}
