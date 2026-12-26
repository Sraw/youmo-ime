/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import androidx.core.content.edit
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemePrefs
import org.fcitx.fcitx5.android.engine.rs.RustKeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayout
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.layout.OnSplit
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard

/**
 * The one way in. The keyboard writes the shape it was made for, not the one there is when it writes (a
 * view taken out after a turn).
 */
object KeyboardStyles {

    /** In [KeyboardStyle]'s order. */
    val LABELS = listOf(R.string.keyboard_style_normal, R.string.keyboard_style_split, R.string.keyboard_style_floating, R.string.keyboard_style_one_handed)

    private val prefs: ThemePrefs get() = ThemeManager.prefs

    fun styleKey(landscape: Boolean): ThemePrefs.StyleKey = if (landscape) prefs.keyboardStyleLandscape else prefs.keyboardStylePortrait

    private fun underKey(landscape: Boolean): ThemePrefs.StyleKey = if (landscape) prefs.keyboardStyleUnderLandscape else prefs.keyboardStyleUnderPortrait

    fun of(landscape: Boolean, widthDp: Int): KeyboardStyleState = KeyboardStyleState.of(
        KeyboardStyle.entries.firstOrNull { it.name == styleKey(landscape).getValue() },
        KeyboardStyleUnder.entries.firstOrNull { it.name == underKey(landscape).getValue() },
        KeyboardStyleState.default(landscape, widthDp),
    )

    fun of(s: KeyboardArea.Screen): KeyboardStyleState = of(s.landscape, s.widthDp)

    private fun general(s: KeyboardArea.Screen) =
        RustKeyboardStyles.General(styleKey(s.landscape).getValue(), underKey(s.landscape).getValue(), s.landscape, s.widthDp)

    /** Whether the letter keyboard of layout id [board] splits, by its own style or [s]'s; its panels go as it does. */
    fun splits(s: KeyboardArea.Screen, board: String): Boolean =
        RustKeyboardStyles.splits(general(s), prefs.boardStyles.getValue(), board)

    /** Another answer than a view was made with: one of its keyboards splits otherwise. */
    fun madeWith(s: KeyboardArea.Screen): String? = RustKeyboardStyles.madeWith(general(s), prefs.boardStyles.getValue())

    /** Null: 跟着总的设置. */
    fun own(landscape: Boolean, board: String): Boolean? = RustKeyboardStyles.own(prefs.boardStyles.getValue(), landscape, board)

    fun setOwn(landscape: Boolean, board: String, splits: Boolean?) =
        prefs.boardStyles.setValue(RustKeyboardStyles.with(prefs.boardStyles.getValue(), landscape, board, splits, CustomKeyboards.ids()))

    /** Whether a split leaves the letter keyboard of layout id [board] where it is, in halves or whole; else it docks at a side. */
    fun inPlace(board: String): Boolean =
        CustomKeyboards.choice(board)?.takeIf { it.drawn }?.let { it.onSplit != OnSplit.Side } ?: (board == KeyNames.QWERTY)

    fun of(ctx: Context): KeyboardStyleState = of(KeyboardArea.screen(ctx))

    fun floating(ctx: Context): Boolean = of(ctx).floating

    fun oneHandedDock(s: KeyboardArea.Screen): SplitKeyboard.Dock =
        if (of(s).oneHanded) prefs.oneHandedSide.getValue().dock else SplitKeyboard.Dock.FULL

    // a settings page's own window may be half the display. A tablet is 横屏 both ways: 竖屏's then by the upright one
    private fun screenOf(ctx: Context, landscape: Boolean): KeyboardArea.Screen =
        KeyboardArea.screens(ctx).let { (upright, turned) -> listOf(upright, turned).firstOrNull { it.landscape == landscape } ?: upright }

    fun shown(ctx: Context, landscape: Boolean): KeyboardStyle = of(landscape, screenOf(ctx, landscape).widthDp).style

    fun set(ctx: Context, landscape: Boolean, to: KeyboardStyle) =
        write(landscape, of(landscape, screenOf(ctx, landscape).widthDp).set(to))

    /** The width's default again, whatever width that is then. */
    fun unset(landscape: Boolean) = styleKey(landscape).let { style ->
        style.sharedPreferences.edit {
            remove(style.key)
            remove(underKey(landscape).key)
        }
    }

    fun floatingOn(built: KeyboardArea.Screen) = write(built.landscape, of(built).floatingOn())

    fun floatingOff(built: KeyboardArea.Screen) = write(built.landscape, of(built).floatingOff())

    fun toggleFloating(built: KeyboardArea.Screen) = if (of(built).floating) floatingOff(built) else floatingOn(built)

    /** As it was before (the arrow beside it). */
    fun oneHandedOff(built: KeyboardArea.Screen) = write(built.landscape, of(built).oneHandedOff())

    fun toggleOneHanded(built: KeyboardArea.Screen) = of(built).let { write(built.landscape, if (it.oneHanded) it.oneHandedOff() else it.oneHandedOn()) }

    fun splitDockOffered(ctx: Context): Boolean {
        val (upright, turned) = KeyboardArea.screens(ctx)
        val stored = { landscape: Boolean -> styleKey(landscape).getValue() to underKey(landscape).getValue() }
        val boards = prefs.boardStyles.getValue()
        val users = if (boards.isEmpty()) emptyList() else CustomKeyboards.all().filter { it.drawn && it.onSplit != OnSplit.None }.map { it.id }
        return RustKeyboardStyles.splitDockOffered(stored(false), stored(true), upright.landscape to upright.widthDp, turned.landscape to turned.widthDp, boards, users)
    }

    // one edit: the service and the input view read both as either changes
    private fun write(landscape: Boolean, state: KeyboardStyleState) {
        val style = styleKey(landscape)
        style.sharedPreferences.edit {
            putString(style.key, state.style.name)
            putString(underKey(landscape).key, state.under.name)
        }
    }
}

/** Whether a keyboard draws a layout as split: it stays in place on a screen where it splits. Asked once a layout, as a style changed since makes the keyboard anew. */
class SplitInPlace(private val context: Context) {
    private val of = HashMap<String, Boolean>()

    operator fun invoke(layout: SceneLayout): Boolean =
        of.getOrPut(layout.id) { KeyboardStyles.splits(KeyboardArea.screen(context), layout.id) && KeyboardStyles.inPlace(layout.id) }
}
