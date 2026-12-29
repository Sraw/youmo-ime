/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.BuiltinThemeFiles
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemePackFiles
import org.fcitx.fcitx5.android.engine.rs.TouchLibrary
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** A copy equal to an older one (system colours set anew) draws its own theme, so a pack of `system()` colours follows the wallpaper. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SceneThemesPackTest {

    private val dir = File(appContext.cacheDir, "scene-themes-pack")

    @After
    fun clean() {
        SceneThemes.forgetAll()
        dir.deleteRecursively()
    }

    @Test
    fun aCopyEqualToAnOlderPackDrawsItsOwnTheme() {
        dir.mkdirs()
        File(dir, ThemePackFiles.THEME_XML).writeText(BuiltinThemeFiles.text(appContext.resources, R.raw.scene_theme_nord))
        val old = Theme.Pack("mine#dark", true, "mine", dir.path, 1L)
        val look = ThemeManager.shownLook(old)
        assertSame(old.drawn, SceneThemes.of(old, look))
        val again = old.copy()
        assertNotSame(old.drawn, again.drawn)
        assertSame(again.drawn, SceneThemes.of(again, look))
    }

    @Test
    fun aThemeIsAskedOfTheEngineOnce() {
        val theme = ThemeManager.builtin("pixel#dark")
        SceneThemes.forgetAll()
        var asked = 0
        TouchLibrary.answerInTests = { asked++; true }
        try {
            val drawn = SceneThemes.of(theme, theme.look)!!
            val first = asked
            assertTrue(first > 0)
            assertSame(drawn, SceneThemes.of(theme, theme.look))
            assertEquals(first, asked)
        } finally {
            TouchLibrary.answerInTests = null
        }
    }
}
