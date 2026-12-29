/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.keys.ScrollLists

/** The nine keys' side column as the defaults have it: what the keyboard's (ScrollColumns, the user's lists) is held to. */
object T9Side {
    private fun sideShown(state: T9State, english: Boolean, address: AddressKeys) = ScrollLists.shown(
        kind = ScrollLists.NINE_SIDE,
        list = null,
        field = ScrollColumn.fieldOf(address),
        ime = if (english) "english" else "pinyin",
        composing = !english && state.composing && state.syllables.isNotEmpty(),
    )

    /** Its rows. */
    fun labels(
        state: T9State,
        english: Boolean = false,
        address: AddressKeys = AddressKeys.NONE,
        marks: Map<String, String> = emptyMap(),
    ): List<String> = when (val shown = sideShown(state, english, address)) {
        ScrollLists.Shown.Syllables -> state.syllables
        is ScrollLists.Shown.Category -> ScrollDefaults.of(shown.id).orEmpty().map { ScrollColumn.text(shown.id, it as ScrollItem.Text, english, marks) }
    }

    /** What tapping its [i]th types. */
    fun pick(
        state: T9State,
        i: Int,
        english: Boolean = false,
        address: AddressKeys = AddressKeys.NONE,
        marks: Map<String, String> = emptyMap(),
    ): KeyAction = when (val shown = sideShown(state, english, address)) {
        ScrollLists.Shown.Syllables ->
            KeyAction.SymAction(KeySym(UNICODE + Keyboard.syllableKey(i, state.id).code), KeyStates.Virtual)
        is ScrollLists.Shown.Category -> ScrollColumn.typed(shown.id, ScrollDefaults.of(shown.id).orEmpty()[i], english, marks)!!
    }
}
