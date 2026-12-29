/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.voice.VoiceCommit

/** Whether a restarted input is the same box still: what was written in it may then be put in with no tap. */
object FieldRestart {

    /** One of a page's or a Compose screen's, which share their view. */
    fun shares(field: VoiceCommit.Field): Boolean = !PasswordField.alone(field)

    /**
     * The boxes of one page or Compose screen share a view and restart into one another. Told apart by nothing, it counts as
     * another: what was written is then offered, never lost nor put where it was not meant.
     * [cursor]: last reported in the one before. [otherText]: whether the text before it is surely another's, asked only where
     * the cursor tells them the same. [identical]: the same editor object (the screen turned), its cursor old.
     */
    fun same(was: PasswordField.Start?, now: PasswordField.Start, cursor: Int, identical: Boolean, otherText: () -> Boolean): Boolean = identical ||
        (was != null && was.field == now.field && was.imeOptions == now.imeOptions &&
            (PasswordField.alone(now.field) || cursor > 0 && now.cursor == cursor && !otherText()))
}
