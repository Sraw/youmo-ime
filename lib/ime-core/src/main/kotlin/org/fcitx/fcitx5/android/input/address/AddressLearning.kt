/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.address

object AddressLearning {
    /** An address field left with its text changed by the user; [started]: what was in it before, the app's, not learned. */
    data class Left(val field: AddressField, val text: String, val started: String = "")
}
