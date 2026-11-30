/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.content.Context
import android.widget.TextView
import androidx.annotation.StringRes
import splitties.dimensions.dp

/** A line of a guide page built in code, spaced as the others; [res] 0 for one set later. */
internal fun Context.guideText(@StringRes res: Int = 0, size: Float = 16f) = TextView(this).apply {
    if (res != 0) setText(res)
    textSize = size
    setPadding(0, dp(8), 0, dp(8))
}
