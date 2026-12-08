/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.view.View
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustPetActions
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import kotlin.math.roundToInt

/**
 * A pet that takes touches, to a screen reader: what its gestures run and, standing above, where it is and moving it a
 * tenth of the way at a time. Faded over the cursor, or decoration with no gesture set, not there for it.
 */
object PetAccessibility {

    private val GESTURES = mapOf(Gesture.TAP to R.string.pet_a11y_tap, Gesture.DOUBLE to R.string.pet_a11y_double, Gesture.SWIPE to R.string.pet_a11y_swipe)

    /** A tenth of the way at a time, or [BACK] where the theme puts it. */
    enum class Move(val label: Int, val dx: Int, val dy: Int) {
        LEFT(R.string.pet_move_left, -1, 0),
        RIGHT(R.string.pet_move_right, 1, 0),
        UP(R.string.pet_move_up, 0, 1),
        DOWN(R.string.pet_move_down, 0, -1),
        BACK(R.string.pet_move_reset, 0, 0),
    }

    // the ids added last, so a change replaces them rather than piling up; not const: the compile-time R inlines 0
    private val TAG_KEY get() = R.id.pet_a11y_actions

    /**
     * [tap]: a double tap on it, as the screen reader's click; otherwise it taps its centre, which may be the app's or a
     * key's. [moves]: standing above, where it can be moved.
     */
    fun set(view: PetView, shown: Boolean, moves: Boolean, actions: RustPetActions, run: (KeyCommand) -> Unit, move: (Move) -> Boolean, tap: () -> Unit) {
        @Suppress("UNCHECKED_CAST")
        (view.getTag(TAG_KEY) as? List<Int>)?.forEach { ViewCompat.removeAccessibilityAction(view, it) }
        view.importantForAccessibility = if (shown) View.IMPORTANT_FOR_ACCESSIBILITY_YES else View.IMPORTANT_FOR_ACCESSIBILITY_NO
        if (!shown) {
            view.setTag(TAG_KEY, null)
            // the click's tap holds the gestures as they were set
            ViewCompat.replaceAccessibilityAction(view, AccessibilityActionCompat.ACTION_CLICK, null, null)
            view.contentDescription = null
            return
        }
        val ctx = view.context
        view.contentDescription = ctx.getString(R.string.pet_name)
        val ids = ArrayList<Int>()
        for ((g, label) in GESTURES) {
            val command = actions[g] ?: continue
            val name = ctx.getString(label, ctx.getString(KeyShortcutLooks.of(command).label))
            ids += ViewCompat.addAccessibilityAction(view, name) { _, _ ->
                run(command)
                true
            }
        }
        if (moves) {
            for (m in Move.entries) ids += ViewCompat.addAccessibilityAction(view, ctx.getString(m.label)) { _, _ -> move(m) }
        } else {
            // where it stood above, said last, is not where it is
            ViewCompat.setStateDescription(view, null)
        }
        view.setTag(TAG_KEY, ids)
        val label = actions[Gesture.TAP]?.let { ctx.getString(KeyShortcutLooks.of(it).label) }
        ViewCompat.replaceAccessibilityAction(view, AccessibilityActionCompat.ACTION_CLICK, label) { _, _ ->
            tap()
            true
        }
    }

    /** Where it is now, [edge]: a move asked for went no further. */
    fun say(view: PetView, spot: PetPlacement.Spot, edge: Boolean) {
        val ctx = view.context
        val across = when {
            spot.x <= 0.0 -> ctx.getString(R.string.pet_a11y_left)
            spot.x >= 1.0 -> ctx.getString(R.string.pet_a11y_right)
            else -> ctx.getString(R.string.pet_a11y_across, (spot.x * PERCENT).roundToInt())
        }
        val up = when {
            spot.y < 0 -> ctx.getString(R.string.pet_a11y_sunk)
            spot.y == 0.0 -> ctx.getString(R.string.pet_a11y_standing)
            else -> ctx.getString(R.string.pet_a11y_up, (spot.y * PERCENT).roundToInt())
        }
        val at = ctx.getString(R.string.pet_a11y_place, across, up)
        ViewCompat.setStateDescription(view, if (edge) ctx.getString(R.string.pet_a11y_edge, at) else at)
    }

    private const val PERCENT = 100
}
