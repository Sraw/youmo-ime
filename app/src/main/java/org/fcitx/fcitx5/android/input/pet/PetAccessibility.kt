/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.view.View
import androidx.core.view.ViewCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand

/** A pet standing above, to a screen reader: what its gestures run, and moving it a tenth of the way at a time. */
object PetAccessibility {

    private val GESTURES = mapOf(Gesture.TAP to R.string.pet_a11y_tap, Gesture.DOUBLE to R.string.pet_a11y_double, Gesture.SWIPE to R.string.pet_a11y_swipe)

    private val MOVES = listOf(
        R.string.pet_move_left to (-1 to 0),
        R.string.pet_move_right to (1 to 0),
        R.string.pet_move_up to (0 to 1),
        R.string.pet_move_down to (0 to -1),
        R.string.pet_move_reset to (0 to 0),
    )

    // the ids added last, so a change replaces them rather than piling up; not const: the compile-time R inlines 0
    private val TAG_KEY get() = R.id.pet_a11y_actions

    fun set(view: PetView, standing: Boolean, actions: PetActionStore, run: (KeyCommand) -> Unit, nudge: (Int, Int) -> Boolean) {
        @Suppress("UNCHECKED_CAST")
        (view.getTag(TAG_KEY) as? List<Int>)?.forEach { ViewCompat.removeAccessibilityAction(view, it) }
        view.importantForAccessibility = if (standing) View.IMPORTANT_FOR_ACCESSIBILITY_YES else View.IMPORTANT_FOR_ACCESSIBILITY_NO
        if (!standing) return view.setTag(TAG_KEY, null)
        val ctx = view.context
        view.contentDescription = ctx.getString(R.string.pet_name)
        val ids = ArrayList<Int>()
        for ((g, label) in GESTURES) {
            val command = actions[g] ?: continue
            val name = ctx.getString(label, ctx.getString(KeyShortcutLooks.of(command).label))
            ids += ViewCompat.addAccessibilityAction(view, name) { _, _ -> run(command).let { true } }
        }
        for ((label, d) in MOVES) ids += ViewCompat.addAccessibilityAction(view, ctx.getString(label)) { _, _ -> nudge(d.first, d.second) }
        view.setTag(TAG_KEY, ids)
    }
}
