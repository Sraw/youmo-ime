/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.theme

import org.fcitx.fcitx5.android.engine.rs.TestScenes
import org.fcitx.fcitx5.android.scene.look.LookDefaults
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.junit.Assert.assertEquals
import org.junit.Test

class ThemePackCheckTest {
    private fun theme(colors: Map<String, String>): Theme {
        var xml = TestScenes.themeXml(LookDefaults.look(LookFixtures.PALETTE), "t", false)
        colors.forEach { (name, value) ->
            xml = xml.replace(Regex("""<color name="$name" value="[^"]*"/>"""), """<color name="$name" value="$value"/>""")
        }
        return TestScenes.theme(xml)
    }

    @Test
    fun wordsHardToReadOnTheirKeysAreFoundByVersion() {
        assertEquals(emptyList<Boolean>(), ThemePackCheck.lowContrast(theme(mapOf("keyText" to "#000000", "key" to "#ffffff"))))
        assertEquals(listOf(false), ThemePackCheck.lowContrast(theme(mapOf("keyText" to "#777777", "key" to "#888888"))))
    }
}
