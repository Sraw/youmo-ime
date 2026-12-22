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
     * Shown and hidden by its app's 显示密码 (another input type) it is the same one too.
     * [cursor]: last reported in the one before. [identical]: the same editor object (the screen turned), its cursor old.
     */
    fun goesOn(was: Start?, now: Start, cursor: Int, identical: Boolean): Boolean = identical ||
        (was != null && was.imeOptions == now.imeOptions && when {
            was.field == now.field -> alone(now.field) || now.cursor > 0 || cursor <= 0
            else -> alone(now.field) && shownOrHidden(was.field, now.field)
        })

    private fun shownOrHidden(was: VoiceCommit.Field, now: VoiceCommit.Field) =
        was.copy(inputType = 0) == now.copy(inputType = 0) && isPassword(was) && isPassword(now)

    private fun isPassword(field: VoiceCommit.Field) = (field.inputType and KIND).let { it == PASSWORD || it == SHOWN_PASSWORD }

    // an id of a layout's: Compose's view has none, Flutter's one made at run time (below the resources'). A WebView may
    // have one too, its fields say they are the web's
    internal fun alone(field: VoiceCommit.Field) = field.fieldId >= FIRST_RESOURCE_ID && field.inputType and VARIATION !in WEB

    private const val FIRST_RESOURCE_ID = 0x01000000

    // InputType's TYPE_MASK_VARIATION and TYPE_TEXT_VARIATION_WEB_EDIT_TEXT, _WEB_EMAIL_ADDRESS and _WEB_PASSWORD
    private const val VARIATION = 0xff0
    private val WEB = setOf(0xa0, 0xd0, 0xe0)

    // TYPE_MASK_CLASS with the variation; TYPE_CLASS_TEXT's TYPE_TEXT_VARIATION_PASSWORD and _VISIBLE_PASSWORD
    private const val KIND = 0xfff
    private const val PASSWORD = 0x81
    private const val SHOWN_PASSWORD = 0x91
}
