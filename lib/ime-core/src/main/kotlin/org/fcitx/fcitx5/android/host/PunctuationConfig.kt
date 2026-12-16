/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** `conf/punctuation.conf`: [enabled] is the toggle (saved, hidden); the hotkey is fixed at Ctrl+. */
data class PunctuationConfig(
    val enabled: Boolean = true,
    // off by default, as the app always set it: a Chinese comma after 3 stays one
    val halfWidthAfterLatinOrNumber: Boolean = false,
    val typePairedTogether: Boolean = false,
)
