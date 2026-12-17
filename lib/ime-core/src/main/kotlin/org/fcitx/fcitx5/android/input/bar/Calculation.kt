/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/** The sum just written (`12*3.5=`) worked out, for the bar to offer after the `=`. */
object Calculation {

    /** [sum] as written, its `=` too: replaced by [result] where the user would have the sum replaced. */
    data class Worked(val result: String, val sum: String)
}
