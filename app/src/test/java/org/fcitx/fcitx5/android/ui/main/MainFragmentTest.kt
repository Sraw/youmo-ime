/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustDataAge
import org.fcitx.fcitx5.android.engine.rs.ffi.InternalException
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MainFragmentTest {

    @Test
    fun theHomePageListsThePagesInTheirOrder() {
        assertEquals(
            listOf(
                R.string.input_methods, R.string.shared_input, R.string.word_packs, R.string.theme_and_size,
                R.string.virtual_keyboard, R.string.voice_settings, R.string.section_sound_and_vibration, R.string.clipboard_and_emoji,
                R.string.hardware_keyboard, R.string.user_data, R.string.packs,
            ),
            MainFragment.HOME.map { it.title },
        )
        assertEquals(
            listOf(
                SettingsRoute.InputMethodList, SettingsRoute.SharedInput, SettingsRoute.PinyinDict(""), SettingsRoute.Theme,
                SettingsRoute.Keys, SettingsRoute.Voice, SettingsRoute.SoundAndVibration, SettingsRoute.Clipboard,
                SettingsRoute.HardwareKeyboard, SettingsRoute.Backup(), SettingsRoute.Packs,
            ),
            MainFragment.HOME.map { it.route },
        )
        MainFragment.HOME.forEach { assertTrue(it.summary != 0) }
    }

    @Test
    fun theReleasesBuiltInHaveADay() {
        // a tag renamed out of the pattern would silently fall back to the build time
        MainFragment.DATA_RELEASES.forEach { assertNotNull(it, RustDataAge.madeAt(listOf(it))) }
    }

    @Test
    fun theHomePageHasNoOldDataCardWhereTheEngineLibraryFails() {
        assertTrue(MainFragment.dataOutdated { true })
        assertFalse(MainFragment.dataOutdated { throw UnsatisfiedLinkError() })
        assertFalse(MainFragment.dataOutdated { throw NoClassDefFoundError() })
        assertFalse(MainFragment.dataOutdated { throw InternalException("panic") })
    }
}
