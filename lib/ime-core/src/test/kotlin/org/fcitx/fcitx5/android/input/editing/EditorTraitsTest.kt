/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.editing

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

class EditorTraitsTest {
    // 连按两下空格打出 leaves these fields their two spaces, as iOS's FieldTraits.typedAsIs and HarmonyOS's plain fields
    @Test
    @Uat("KB-371")
    fun aTerminalAPasswordANumberAPhoneOrADateIsTypedAsIs() = assertRows(
        // keys go to it raw, nothing rewritten
        "a terminal" to { assertEquals(true, EditorTraits(isRawKeyInput = true).typedAsIs) },
        // its spaces are the password's
        "a password" to { assertEquals(true, EditorTraits(isPassword = true).typedAsIs) },
        // digits and signs: no sentence there to end
        "a number" to { assertEquals(true, EditorTraits(isNumber = true, number = NumberKind.NUMBER).typedAsIs) },
        "a phone" to { assertEquals(true, EditorTraits(isNumber = true, number = NumberKind.PHONE).typedAsIs) },
        "a date" to { assertEquals(true, EditorTraits(isNumber = true, number = NumberKind.DATETIME).typedAsIs) },
        // written text: two spaces end a sentence there as anywhere
        "not an email" to { assertEquals(false, EditorTraits(isEmail = true).typedAsIs) },
        "not plain text" to { assertEquals(false, EditorTraits(isPlainText = true).typedAsIs) },
        "not a field of no kind" to { assertEquals(false, EditorTraits().typedAsIs) },
    )
}
