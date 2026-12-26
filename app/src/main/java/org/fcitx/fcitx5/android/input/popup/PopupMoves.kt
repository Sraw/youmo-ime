/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

import android.view.View
import android.view.animation.PathInterpolator
import org.fcitx.fcitx5.android.engine.rs.RustPopupMotion.Move
import splitties.dimensions.dp

/** [Move]s played on the view's own properties alone (alpha, scale, translation: its RenderNode's, nothing drawn again). */
internal object PopupMoves {
    /** About the pivot, in the view's own pixels. */
    fun come(view: View, m: Move, pivotX: Float, pivotY: Float) {
        settle(view)
        view.pivotX = pivotX
        view.pivotY = pivotY
        view.alpha = 0f
        view.scaleX = m.scale
        view.scaleY = m.scale
        view.translationY = view.dp(m.riseDp)
        view.animate().alpha(1f).scaleX(1f).scaleY(1f).translationY(0f).setDuration(m.ms).setInterpolator(curve(m)).start()
    }

    fun go(view: View, m: Move, gone: () -> Unit) {
        view.animate().cancel()
        view.animate().alpha(0f).setDuration(m.ms).setInterpolator(curve(m)).withEndAction(gone).start()
    }

    private fun curve(m: Move) = m.curve.let { PathInterpolator(it[0], it[1], it[2], it[3]) }

    /** What a move left of it undone (a bubble taken again from those kept). */
    fun settle(view: View) {
        view.animate().cancel()
        view.alpha = 1f
        view.scaleX = 1f
        view.scaleY = 1f
        view.translationY = 0f
        view.resetPivot()
    }
}
