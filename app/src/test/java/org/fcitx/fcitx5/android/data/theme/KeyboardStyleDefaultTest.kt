/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import androidx.preference.ListPreference
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.ui.main.modified.hasDefault
import org.fcitx.fcitx5.android.ui.main.modified.restore
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 横屏/竖屏键盘样式's 默认: the width's own again, not the first of the list stored for every width. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class KeyboardStyleDefaultTest {

    private val prefs get() = ThemeManager.prefs
    private val stored get() = listOf(prefs.keyboardStyleLandscape, prefs.keyboardStyleUnderLandscape).map { it.sharedPreferences.contains(it.key) }

    @After
    fun unset() = listOf(prefs.keyboardStyleLandscape, prefs.keyboardStyleUnderLandscape).forEach { it.setValue("") }

    @Test
    fun itsDefaultButtonLeavesTheStyleToTheWidthAgain() {
        val wide = KeyboardStyles.shown(appContext, landscape = true)
        assertEquals("a phone on its side", KeyboardStyle.SPLIT, wide)
        val list = prefs.managedPreferencesUi.first { it.key == "keyboard_style_landscape_list" }.createUi(appContext) as ListPreference
        assertTrue(list.hasDefault())
        list.value = KeyboardStyle.FLOATING.ordinal.toString()
        assertEquals(KeyboardStyle.FLOATING, KeyboardStyles.shown(appContext, landscape = true))
        list.restore()
        assertEquals(wide, KeyboardStyles.shown(appContext, landscape = true))
        assertEquals("nothing stored", listOf(false, false), stored)
        assertEquals("the list shows it", wide.ordinal.toString(), list.value)
        list.restore()
        assertEquals("nor pressed again", listOf(false, false), stored)
    }
}
