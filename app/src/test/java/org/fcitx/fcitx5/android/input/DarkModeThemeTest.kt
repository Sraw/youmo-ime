/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.rs.TestScenes
import org.fcitx.fcitx5.android.scene.SceneConsts
import android.content.res.Configuration
import android.os.Build
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemeMonet
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The system's dark mode switched: the keyboard remade with the slot's version, Monet's from the system from Android 12 and fallbacks before. Run at 35 and 29. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class DarkModeThemeTest {

    private val h = KeyboardHarness()

    private val prefs = ThemeManager.prefs

    @After
    fun tearDown() {
        FcitxApplication.getInstance().onConfigurationChanged(night(false))
        prefs.lightModeTheme.setValue(prefs.lightModeTheme.defaultValue)
        prefs.darkModeTheme.setValue(prefs.darkModeTheme.defaultValue)
        prefs.followSystemDayNightTheme.setValue(prefs.followSystemDayNightTheme.defaultValue)
        h.close()
    }

    private fun night(on: Boolean) = Configuration(appContext.resources.configuration).apply {
        uiMode = (uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or
            (if (on) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO)
    }

    private fun switch(on: Boolean) {
        val config = night(on)
        FcitxApplication.getInstance().onConfigurationChanged(config)
        h.service.onConfigurationChanged(config)
        h.idle()
    }

    private fun shown(): Theme = h.inputView.theme

    @Test
    fun theKeyboardFollowsTheSystemsDarkMode() {
        prefs.followSystemDayNightTheme.setValue(true)
        prefs.lightModeTheme.setValue(ThemeManager.builtin("pixel#light"))
        prefs.darkModeTheme.setValue(ThemeManager.builtin("monet#dark"))
        h.start()
        switch(false)
        assertEquals("pixel#light", shown().name)
        switch(true)
        val dark = shown() as Theme.Builtin
        assertEquals("monet#dark", dark.name)
        assertTrue(dark.isDark && dark.followsSystem)
        assertSame(ThemeManager.activeTheme, dark)
        assertEquals(ThemeMonet.systemColors(appContext).dark["primary"]?.value ?: 0xffaac7ff.toInt(), dark.accentKeyBackgroundColor)
        switch(false)
        assertEquals("pixel#light", shown().name)
    }

    @Test
    fun monetIsTheSystemsColoursFromAndroid12AndItsFallbacksBefore() {
        val light = ThemeManager.builtin("monet#light")
        val dark = ThemeManager.builtin("monet#dark")
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            assertEquals(SystemColors.NONE, ThemeMonet.systemColors(appContext))
            // below Android 12: monet.xml's fallbacks
            assertEquals(0xffededf4.toInt(), light.backgroundColor)
            assertEquals(0xff415f91.toInt(), light.accentKeyBackgroundColor)
            assertEquals(0xff1d2024.toInt(), dark.backgroundColor)
            assertEquals(0xffaac7ff.toInt(), dark.accentKeyBackgroundColor)
        } else {
            // the roles from Android 14; on 12 and 13 the palette's tones
            fun color(id: Int) = appContext.getColor(id)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                assertEquals(color(android.R.color.system_surface_container_light), light.backgroundColor)
                assertEquals(color(android.R.color.system_surface_container_highest_light), light.barColor)
                assertEquals(color(android.R.color.system_primary_light), light.accentKeyBackgroundColor)
                assertEquals(color(android.R.color.system_surface_container_dark), dark.backgroundColor)
                assertEquals(color(android.R.color.system_surface_container_high_dark), dark.barColor)
                assertEquals(color(android.R.color.system_primary_dark), dark.accentKeyBackgroundColor)
            }
            assertNotEquals(0xff415f91.toInt(), light.accentKeyBackgroundColor)
            val system = ThemeMonet.systemColors(appContext)
            assertThemesNames(system)
        }
        // the text's colour at 12% (light) and 20% (dark)
        assertEquals(light.keyTextColor and 0xffffff or (0x1f shl 24), light.keyPressHighlightColor)
        assertEquals(dark.keyTextColor and 0xffffff or (0x33 shl 24), dark.keyPressHighlightColor)
    }

    // each a name a theme may write, and all of them
    private fun assertThemesNames(system: SystemColors) {
        val roles = Regex("\"([a-z-]+)\"").findAll(SceneConsts.source("theme/colors.rs").substringAfter("fn system_name").substringBefore("\n}")).map { it.groupValues[1] }
        assertEquals(system.light.keys, system.dark.keys)
        assertTrue(roles.none { it !in system.light && "$it-500" !in system.light })
        for (name in system.light.keys) TestScenes.theme(TestScenes.themeXml(TestThemes.PixelLight.look, "t", false).replace(Regex("(<color name=\"key\" value=)\"[^\"]*\""), "$1\"system($name, #ffffff)\""))
    }

    // Android 12 and 13 have no roles: the palette tones ThemeMonet approximates with. Not run at 29
    @Test
    @Config(sdk = [Build.VERSION_CODES.TIRAMISU])
    fun onAndroid13MonetIsThePalettesTonesForTheRoles() {
        fun color(id: Int) = appContext.getColor(id)
        val system = ThemeMonet.systemColors(appContext)
        assertThemesNames(system)
        fun light(role: String) = system.light.getValue(role).value
        fun dark(role: String) = system.dark.getValue(role).value
        assertEquals(color(android.R.color.system_neutral1_50), light("surface-container"))
        assertEquals(color(android.R.color.system_neutral1_100), light("surface-container-high"))
        assertEquals(color(android.R.color.system_neutral2_100), light("surface-container-highest"))
        assertEquals(color(android.R.color.system_accent1_600), light("primary"))
        assertEquals(color(android.R.color.system_neutral1_900), dark("surface-container"))
        assertEquals(color(android.R.color.system_neutral2_900), dark("surface-container-high"))
        assertEquals(color(android.R.color.system_neutral2_800), dark("surface-container-highest"))
        assertEquals(color(android.R.color.system_accent1_200), dark("primary"))
        assertEquals(color(android.R.color.system_accent3_300), light("accent3-300"))
        val monetLight = ThemeManager.builtin("monet#light")
        val monetDark = ThemeManager.builtin("monet#dark")
        assertEquals(light("surface-container"), monetLight.backgroundColor)
        assertEquals(light("surface-container-highest"), monetLight.barColor)
        assertEquals(light("primary"), monetLight.accentKeyBackgroundColor)
        assertEquals(dark("surface-container"), monetDark.backgroundColor)
        assertEquals(dark("surface-container-high"), monetDark.barColor)
        assertEquals(dark("primary"), monetDark.accentKeyBackgroundColor)
    }
}
