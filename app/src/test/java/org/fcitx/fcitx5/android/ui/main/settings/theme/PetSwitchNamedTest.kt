/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.theme

import android.content.Context
import android.content.res.Configuration
import android.os.LocaleList
import androidx.test.core.app.ApplicationProvider
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 宠物's note sends the user to the page with 宠物可以站到键盘上面, by the names that page and its tab show. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PetSwitchNamedTest {

    private fun inLanguage(tags: String): Context = ApplicationProvider.getApplicationContext<Context>().let { app ->
        app.createConfigurationContext(Configuration(app.resources.configuration).apply { setLocales(LocaleList.forLanguageTags(tags)) })
    }

    @Test
    fun theNoteNamesTheLookPageAndItsSizeTab() = assertRows(
        *listOf("en-US", "zh-CN", "zh-TW").map { tags ->
            tags to {
                val ctx = inLanguage(tags)
                val where = ctx.getString(R.string.theme_and_size) + " → " + ctx.getString(R.string.configure_look)
                val note = ctx.getString(R.string.pet_actions_off)
                assertTrue(note, where in note)
            }
        }.toTypedArray(),
    )
}
