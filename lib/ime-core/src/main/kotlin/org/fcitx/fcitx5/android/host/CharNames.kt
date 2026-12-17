/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** Names for ranges the data does not list; `%X` is the code point in hex. */
data class CharNames(
    val cjkIdeograph: String = "CJK UNIFIED IDEOGRAPH-%X",
    val hangulSyllable: String = "HANGUL SYLLABLE %s",
    val nonPrivateHighSurrogate: String = "<Non Private Use High Surrogate>",
    val privateHighSurrogate: String = "<Private Use High Surrogate>",
    val lowSurrogate: String = "<Low Surrogate>",
    val privateUse: String = "<Private Use>",
    val tangutIdeograph: String = "TANGUT IDEOGRAPH-%X",
    val plane15PrivateUse: String = "<Plane 15 Private Use>",
    val plane16PrivateUse: String = "<Plane 16 Private Use>",
    val notAssigned: String = "<not assigned>",
)
