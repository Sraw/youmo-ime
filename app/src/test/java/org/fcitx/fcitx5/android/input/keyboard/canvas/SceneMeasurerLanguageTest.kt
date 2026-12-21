/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import android.os.LocaleList
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.junit.After
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.Locale

/** The text of a keyboard is measured in the languages it is drawn in, also once the system's change. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SceneMeasurerLanguageTest {
    private val before = LocaleList.getDefault()

    @After
    fun back() {
        LocaleList.setDefault(before)
        SceneBoard.forgetLooks()
    }

    private fun measurer() = SceneBoard.measurer(TestThemes.PixelLight, ThemeManager.shownLook(TestThemes.PixelLight))

    @Uat("ST-248")
    @Test
    fun anotherLanguageMeasuresAnew() {
        LocaleList.setDefault(LocaleList(Locale.US))
        val english = measurer()
        assertSame(english, measurer())
        LocaleList.setDefault(LocaleList(Locale.SIMPLIFIED_CHINESE))
        assertNotSame(english, measurer())
    }
}
