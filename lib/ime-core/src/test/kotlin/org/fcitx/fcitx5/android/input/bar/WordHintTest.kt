/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.host.Capability
import org.fcitx.fcitx5.android.input.bar.ToolbarButton.Hide
import org.fcitx.fcitx5.android.input.bar.ToolbarButton.More
import org.fcitx.fcitx5.android.input.bar.ToolbarButton.Undo
import org.fcitx.fcitx5.android.input.bar.ToolbarButton.WordHint as WordHintButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Item
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Layout
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Situation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WordHintTest {

    private val anywhere = Situation(voice = true, tradSimp = true, oneHanded = true, keyboards = true)

    @Test
    @Uat("TB-89")
    fun offeredInEnglishAloneAndNotWhereItNeverSuggests() {
        assertTrue(WordHint.offered(InputMethodCatalog.ENGLISH, 0L))
        assertTrue(WordHint.offered(InputMethodCatalog.ENGLISH, Capability.PREEDIT or Capability.SENSITIVE))
        for (im in listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, "wbx")) assertFalse(im, WordHint.offered(im, 0L))
        for (field in listOf(Capability.PASSWORD, Capability.NO_SPELL_CHECK, Capability.URL, Capability.EMAIL)) {
            assertFalse("$field", WordHint.offered(InputMethodCatalog.ENGLISH, field or Capability.PREEDIT))
        }
    }

    @Test
    @Uat("TB-87")
    fun aTapFlipsTheEnglishPagesSwitch() {
        val key = EngineSettings.ENGLISH_SUGGEST
        assertTrue(WordHint.on(null))
        assertTrue(WordHint.on(mapOf(key to "True")))
        assertFalse(WordHint.on(mapOf(key to "False")))
        assertEquals(mapOf(key to "False"), WordHint.flipped(mapOf(key to "True")))
        assertEquals(mapOf(key to "True"), WordHint.flipped(mapOf(key to "False")))
        // never stored: on, as EngineOptions reads it
        assertEquals(mapOf(key to "False"), WordHint.flipped(emptyMap()))
        assertFalse(WordHint.on(WordHint.flipped(null)))
    }

    @Test
    @Uat("TB-89")
    fun hiddenWhereNotOfferedLikeAnySituationalButton() {
        val config = ToolbarConfig.parse("word_hint,undo,|,hide")
        assertEquals(Layout(listOf(Undo, More), listOf(Hide)), config.layout(anywhere))
        assertEquals(Layout(listOf(WordHintButton, Undo, More), listOf(Hide)), config.layout(anywhere.copy(wordHint = true)))
        assertEquals(Layout(listOf(Undo, More), listOf(WordHintButton, Hide)), ToolbarConfig.parse("undo,|,word_hint,hide").layout(anywhere.copy(wordHint = true)))
    }

    @Test
    @Uat("TB-87")
    fun itComesInHiddenBeforeTheDividerOnABarArrangedBefore() {
        val old = ToolbarConfig.parse("undo,|,hide")
        // the cursor arrows, then key sound and vibration, came after it
        assertEquals(Item.Button(WordHintButton, false), old.items[old.items.indexOf(Item.Divider) - 5])
        assertTrue(Item.Button(WordHintButton, false) in ToolbarConfig.DEFAULT.items)
    }

    // contract: the key is what toolbar_buttons stores, the icons' names what a theme names them by (Icons.TOOLBAR)
    @Test
    fun itsStoredKeyAndIconNamesStay() {
        assertEquals("word_hint", WordHintButton.key)
        assertEquals(listOf("word-hint", "word-hint-off"), listOf(BarIcons.of(ToolbarButton.WordHint, true).name, BarIcons.of(ToolbarButton.WordHint, false).name))
    }
}
