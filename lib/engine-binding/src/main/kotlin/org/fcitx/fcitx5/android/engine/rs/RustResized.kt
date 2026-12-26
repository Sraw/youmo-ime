/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

/**
 * youmo-board's `resized::Kept`, HarmonyOS's too: an app that remakes its screen for the new size finishes the input and
 * starts its same field anew; another restarts the field in place. The engine's code is kept through it for [withinMs]
 * after the resize, and taken away where another field starts. Main thread only; where the library did not load
 * nothing is kept, as before the rule.
 */
class RustResizeKept(withinMs: Long) {
    private val kept = KeyPolicyDoor.Kept(70) { number(withinMs) }

    enum class Start { NONE, KEEP, DROP }

    /** The window resized in [field] (`FieldWritten.field`'s key); [composing]: there is code the engine holds for it. */
    fun resized(field: String?, composing: Boolean, now: Long) {
        kept.call(0) { text(field).flag(composing).number(now) }
    }

    /** At a finish, the view's or the input's: true where the engine keeps its code (its focus out left out). */
    fun finishing(now: Long): Boolean = kept.call(1) { number(now) }?.flag() == true

    /** At a start: the kept code stays for the same field ([Start.KEEP]), or goes now where a finish kept it ([Start.DROP]). */
    fun started(field: String?, now: Long): Start = kept.call(2) { text(field).number(now) }?.let { Start.entries[it.number()] } ?: Start.NONE
}

/** youmo-board's `keyboard_style::split_dock_offered`, HarmonyOS's settings page's too. */
object RustKeyboardStyles {
    /**
     * Either shape splits by its stored style and under ([portrait], [turned]; "" none stored), or a board of its own
     * style does ([boards], as stored; [users]: the user's layouts that split), so 键盘停靠 means something. [upright],
     * [other]: each screen's `ScreenShape.landscape` and width in dp. False where the library did not load.
     */
    fun splitDockOffered(portrait: Pair<String, String>, turned: Pair<String, String>, upright: Pair<Boolean, Int>, other: Pair<Boolean, Int>, boards: String, users: List<String>): Boolean =
        KeyPolicyDoor.ask(108) {
            text(portrait.first).text(portrait.second).text(turned.first).text(turned.second)
            flag(upright.first).number(upright.second).flag(other.first).number(other.second).text(boards).text(users.joinToString("\n"))
        }?.flag() == true

    /** A shape's 键盘样式: its [style] and [under] as stored ("" none), the screen's width in dp. */
    data class General(val style: String, val under: String, val landscape: Boolean, val widthDp: Int)

    private fun Packed.general(g: General) = text(g.style).text(g.under).flag(g.landscape).number(g.widthDp)

    /**
     * youmo-board's `board_styles` ([boards], as stored): whether the letter board of layout id [board] splits, in halves
     * or at a side as its layout says. False where the library did not load.
     */
    fun splits(general: General, boards: String, board: String): Boolean =
        KeyPolicyDoor.ask(109) { general(general).text(boards).text(board) }?.flag() == true

    /** The same as before: every board made then splits as it did. */
    fun madeWith(general: General, boards: String): String? = KeyPolicyDoor.ask(110) { general(general).text(boards) }?.text()

    /** Null: follows the general style. */
    fun own(boards: String, landscape: Boolean, board: String): Boolean? =
        when (KeyPolicyDoor.ask(111) { text(boards).flag(landscape).text(board) }?.number()) {
            1 -> false
            2 -> true
            else -> null
        }

    /** [boards] with [board]'s own style set, or following again; the lines of layouts not among [users] go. */
    fun with(boards: String, landscape: Boolean, board: String, splits: Boolean?, users: List<String>): String =
        KeyPolicyDoor.ask(112) { text(boards).flag(landscape).text(board).number(if (splits == null) 0 else if (splits) 2 else 1).text(users.joinToString("\n")) }?.text() ?: boards
}
