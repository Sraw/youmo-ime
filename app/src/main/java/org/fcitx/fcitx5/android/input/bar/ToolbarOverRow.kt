/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.doOnNextLayout
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.engine.rs.RustCodeRow
import org.fcitx.fcitx5.android.input.preedit.PreeditComponent
import splitties.dimensions.dp

/** 工具栏占满编码行, on and with the row in the keyboard: the toolbar over the row above it too while that is empty. [onMoved]: the bar's top is elsewhere. */
internal class ToolbarOverRow(private val bar: KawaiiBarComponent, private val preedit: PreeditComponent, private val onMoved: () -> Unit) {

    fun attach() {
        preedit.onShown = ::place
        bar.onToolbarShown = ::place
        place()
    }

    // in the same layout as the row's and the bar's own change: no frame with neither or both
    fun place() {
        val row = preedit.ui.root
        val rowEmpty = !preedit.ui.visible && !preedit.ui.syllables.isVisible
        val fills = RustCodeRow.toolbarFills(on = true, rowInKeyboard = true, rowEmpty, bar.toolbarShown)
        val h = row.context.dp(KawaiiBarComponent.heightDp(row.context)) + if (fills) row.layoutParams.height else 0
        if (bar.view.layoutParams.height == h) return
        bar.view.updateLayoutParams<ConstraintLayout.LayoutParams> {
            height = h
            topToTop = if (fills) row.id else ConstraintLayout.LayoutParams.UNSET
            topToBottom = if (fills) ConstraintLayout.LayoutParams.UNSET else row.id
        }
        bar.view.doOnNextLayout { it.post(onMoved) }
    }
}
