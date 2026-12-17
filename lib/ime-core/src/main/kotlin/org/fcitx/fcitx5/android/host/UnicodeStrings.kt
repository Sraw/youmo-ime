/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** The Unicode mode's texts, translated by the app. */
data class UnicodeStrings(
    val aux: String = "Unicode: ",
    val hint: String = "(Type to search unicode by code or description)",
    val names: CharNames = CharNames(),
)
