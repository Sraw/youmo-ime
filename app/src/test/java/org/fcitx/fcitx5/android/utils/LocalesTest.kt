/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.utils

import android.app.LocaleManager
import android.os.LocaleList
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
class LocalesTest {

    // below 13 the app's copy, from 13 the system's alone
    @Test
    @Config(sdk = [29], application = FcitxApplication::class)
    fun nothingPickedBeforeAndroid13IsThePhonesLanguages() {
        assertEquals("", Locales.picked(appContext).toLanguageTags())
    }

    @Test
    @Config(sdk = [29], application = FcitxApplication::class)
    fun theAppsCopyStandsInBeforeAndroid13UntilAppcompatKnowsThePick() {
        val copy = AppPrefs.getInstance().internal.appLanguage
        copy.setValue("zh-TW")
        try {
            assertEquals("zh-TW", Locales.picked(appContext).toLanguageTags())
        } finally {
            copy.setValue("")
        }
    }

    @Test
    @Config(sdk = [29], application = FcitxApplication::class)
    fun theAppsCopyComesFirstBeforeAndroid13AsAppcompatHasTheLastPickTillToldTheNew() {
        val copy = AppPrefs.getInstance().internal.appLanguage
        copy.setValue("zh-TW")
        AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags("en"))
        try {
            assertEquals("zh-TW", Locales.picked(appContext).toLanguageTags())
            copy.setValue("")
            assertEquals("the phone's picked again", "", Locales.picked(appContext).toLanguageTags())
        } finally {
            AppCompatDelegate.setApplicationLocales(LocaleListCompat.getEmptyLocaleList())
            copy.setValue("")
        }
    }

    @Test
    @Config(sdk = [35], application = FcitxApplication::class)
    fun fromAndroid13ThePickIsTheSystemsAndTheAppsCopyIsNotRead() {
        val copy = AppPrefs.getInstance().internal.appLanguage
        val system = appContext.getSystemService(LocaleManager::class.java)
        copy.setValue("zh-TW")
        try {
            system.applicationLocales = LocaleList.getEmptyLocaleList()
            assertEquals("", Locales.picked(appContext).toLanguageTags())
            system.applicationLocales = LocaleList.forLanguageTags("en")
            assertEquals("en", Locales.picked(appContext).toLanguageTags())
        } finally {
            copy.setValue("")
        }
    }
}
