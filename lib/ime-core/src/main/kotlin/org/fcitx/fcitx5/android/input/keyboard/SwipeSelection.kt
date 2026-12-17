/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** 滑选: the cursor moved and text selected by a slide. */
object SwipeSelection {
    const val NEVER = Long.MAX_VALUE

    /** How much is read on either side of the selection. */
    const val READ = 500
}
