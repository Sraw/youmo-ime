/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.layout

import android.content.Context
import androidx.appcompat.app.AlertDialog
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.ui.common.TwoLineItem
import org.fcitx.fcitx5.android.ui.common.showTwoLineItems
import org.fcitx.fcitx5.android.utils.Const
import org.fcitx.fcitx5.android.utils.openUrl

/** Makes one on the web layout maker in a browser (the app has no network permission). */
object LayoutAddMenu {

    val makerUrl: String get() = Const.themeMakerUrl + "layout/"

    fun show(ctx: Context, import: () -> Unit): AlertDialog {
        val items = listOf(
            TwoLineItem(ctx.getString(R.string.layout_add_import)),
            TwoLineItem(ctx.getString(R.string.layout_add_web), ctx.getString(R.string.theme_add_web_hint)),
        )
        return AlertDialog.Builder(ctx)
            .setTitle(R.string.layout_add)
            .setNegativeButton(android.R.string.cancel, null)
            .showTwoLineItems(items) { if (it == 0) import() else ctx.openUrl(makerUrl) }
    }
}
