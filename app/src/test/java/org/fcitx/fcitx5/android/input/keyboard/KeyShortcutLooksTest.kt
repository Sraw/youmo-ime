/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.content.res.Configuration
import android.os.LocaleList
import androidx.test.core.app.ApplicationProvider
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class KeyShortcutLooksTest {

    private fun inLanguage(tags: String): Context = ApplicationProvider.getApplicationContext<Context>().let { app ->
        app.createConfigurationContext(Configuration(app.resources.configuration).apply { setLocales(LocaleList.forLanguageTags(tags)) })
    }

    // the keyboard in the system's language, the settings in Android 13+'s app language, asking in turn: KeyState's
    // equality takes the same map as the same marks, so neither makes it anew
    @Test
    fun twoLanguagesAskingInTurnEachKeepTheirMap() {
        val en = inLanguage("en-US")
        val zh = inLanguage("zh-CN")
        val first = KeyShortcutLooks.markTexts(en)
        val chinese = KeyShortcutLooks.markTexts(zh)
        assertNotEquals(first[KeyCommand.Copy], chinese[KeyCommand.Copy])
        assertSame(first, KeyShortcutLooks.markTexts(en))
        assertSame(chinese, KeyShortcutLooks.markTexts(zh))
        // another context of the same language: its own LocaleList, equal
        assertSame(first, KeyShortcutLooks.markTexts(inLanguage("en-US")))
    }

    // a language no other test asks for, so no earlier class of the JVM has its map made: the placeholders' would be the one kept
    @Test
    fun aPlaceholderStringsKeyboardLeavesTheLanguagesNamesAlone() {
        KeyShortcutLooks.markTexts(PlaceholderStrings(inLanguage("en-AU")))
        assertEquals("Copy", KeyShortcutLooks.markTexts(inLanguage("en-AU"))[KeyCommand.Copy])
    }
}
