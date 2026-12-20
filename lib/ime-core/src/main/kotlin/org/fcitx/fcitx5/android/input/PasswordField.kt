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
     * them apart: the action asked for, and an empty field after one typed in. A view that is one field ([alone]) restarts
     * as itself only, so emptied by its app (a wrong password) it goes on.
     * [cursor]: last reported in the one before. [identical]: the same editor object (the screen turned), its cursor old.
     */
    fun goesOn(was: Start?, now: Start, cursor: Int, identical: Boolean): Boolean = identical ||
        (was != null && was.field == now.field && was.imeOptions == now.imeOptions && (alone(now.field) || now.cursor > 0 || cursor <= 0))

    // an id of a layout's: Compose's view has none, Flutter's one made at run time (below the resources'). A WebView may
    // have one too, its passwords say they are the web's
    private fun alone(field: VoiceCommit.Field) = field.fieldId >= FIRST_RESOURCE_ID && field.inputType and VARIATION != WEB_PASSWORD

    private const val FIRST_RESOURCE_ID = 0x01000000

    // InputType's TYPE_MASK_VARIATION and TYPE_TEXT_VARIATION_WEB_PASSWORD
    private const val VARIATION = 0xff0
    private const val WEB_PASSWORD = 0xe0
}
