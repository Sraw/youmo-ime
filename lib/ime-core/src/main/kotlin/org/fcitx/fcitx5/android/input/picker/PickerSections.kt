/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.picker

/** The emoji and symbol pickers as a list of headed categories. */
object PickerSections {
    class Row(val text: String, val category: Int, val header: Boolean)
}
