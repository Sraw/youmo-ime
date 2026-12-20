/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.voice.VoiceCommit

/** Whether a password field restarted is the one before: the input method chosen in it is that one's alone. */
object PasswordField {

    data class Start(val field: VoiceCommit.Field, val imeOptions: Int, val cursor: Int)

    /**
     * The fields of one page or Compose screen share a view, so moving between two restarts it too, with little to tell
     * them apart: the action asked for, and an empty field after one typed in (a field the app emptied counts as another).
     * [cursor]: last reported in the one before. [identical]: the same editor object (the screen turned), its cursor old.
     */
    fun goesOn(was: Start?, now: Start, cursor: Int, identical: Boolean): Boolean = identical ||
        (was != null && was.field == now.field && was.imeOptions == now.imeOptions && (now.cursor > 0 || cursor <= 0))
}
