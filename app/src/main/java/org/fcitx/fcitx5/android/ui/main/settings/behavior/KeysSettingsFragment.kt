/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import androidx.annotation.StringRes
import androidx.preference.Preference
import androidx.preference.PreferenceScreen
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceCategory
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.utils.navigateWithAnim

/** The keys (按键): three sections of AppPrefs.Keyboard under the two pages most went to; voice's are [VoiceSettingsFragment]'s. */
class KeysSettingsFragment : ManagedPreferenceFragment(AppPrefs.getInstance().keyboard) {

    override fun createUi(screen: PreferenceScreen) {
        link(screen, R.string.long_press_characters, R.string.long_press_characters_summary, SettingsRoute.PopupOverrides)
        link(screen, R.string.toolbar_buttons, R.string.toolbar_buttons_summary, SettingsRoute.ToolbarButtons)
        link(screen, R.string.gestures, R.string.gestures_summary, SettingsRoute.Gestures)
        build(screen)
        screen.findPreference<Preference>(AppPrefs.SWIPE_MARK_PLACES)?.setOnPreferenceClickListener {
            navigateWithAnim(SettingsRoute.SwipeMarkPlaces)
            true
        }
    }

    private fun link(screen: PreferenceScreen, @StringRes title: Int, @StringRes summary: Int, route: SettingsRoute) {
        screen.addPreference(Preference(requireContext()).apply {
            // managed preferences don't reserve an icon slot; match them or the title sits indented
            isIconSpaceReserved = false
            isSingleLineTitle = false
            setTitle(title)
            setSummary(summary)
            setOnPreferenceClickListener {
                navigateWithAnim(route)
                true
            }
        })
    }

    companion object {
        private val SECTIONS = listOf(R.string.section_key_face, R.string.section_long_press_swipe, R.string.section_space)

        /** The page's managed preferences under their titles, as SettingsIndex reads them too; not the links, each a page found on its own. */
        fun build(screen: PreferenceScreen) {
            val keyboard = AppPrefs.getInstance().keyboard
            for (title in SECTIONS) keyboard.createUi(ManagedPreferenceCategory.addSection(screen, title), title)
        }
    }
}
