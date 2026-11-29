/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2024 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.utils

import android.os.Build
import android.view.inputmethod.InputConnection

/** [insertionOnly]: the insertion point is all that is read, not each character's box. */
fun InputConnection.monitorCursorAnchor(enable: Boolean = true, insertionOnly: Boolean = false): Boolean {
    if (!enable) {
        requestCursorUpdates(0)
        return false
    }
    // and at once: a field that reports nothing till its cursor moves would keep the last field's
    val mode = InputConnection.CURSOR_UPDATE_MONITOR or InputConnection.CURSOR_UPDATE_IMMEDIATE
    var scheduled = false
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        scheduled = requestCursorUpdates(
            mode,
            InputConnection.CURSOR_UPDATE_FILTER_INSERTION_MARKER or if (insertionOnly) 0 else InputConnection.CURSOR_UPDATE_FILTER_CHARACTER_BOUNDS
        )
    }
    if (!scheduled) {
        // no filter before Android 13: the editor works out every character's box too, a cost [insertionOnly] cannot spare
        scheduled = requestCursorUpdates(mode)
    }
    return scheduled
}
