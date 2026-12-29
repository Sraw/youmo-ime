/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.theme

import android.os.Bundle
import androidx.core.view.ViewCompat
import androidx.preference.Preference
import androidx.preference.PreferenceScreen
import androidx.preference.SwitchPreferenceCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceCategory
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceFragment
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemePrefs
import org.fcitx.fcitx5.android.ui.main.settings.BottomPaddingPreference
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.utils.navigateWithAnim

class ThemeSettingsFragment : ManagedPreferenceFragment(ThemeManager.prefs) {

    private val followSystemDayNightTheme = ThemeManager.prefs.followSystemDayNightTheme

    private var resumed = false

    private lateinit var switchPreference: SwitchPreferenceCompat

    // sync SwitchPreferenceCompat's state when `followSystemDayNightTheme` changed in ThemeListFragment
    private val listener = ManagedPreference.OnChangeListener<Boolean> { _, v ->
        if (resumed) return@OnChangeListener
        switchPreference.isChecked = v
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        followSystemDayNightTheme.registerOnChangeListener(listener)
    }

    override fun createUi(screen: PreferenceScreen) = build(screen)

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        super.onCreatePreferences(savedInstanceState, rootKey)
        switchPreference = findPreference(followSystemDayNightTheme.key)!!
        findPreference<Preference>(ThemePrefs.BOARD_STYLES_ROW)?.setOnPreferenceClickListener {
            navigateWithAnim(SettingsRoute.BoardStyles)
            true
        }
        findPreference<BottomPaddingPreference>(ThemePrefs.BOTTOM_PADDING_LIST)?.apply {
            insets = { view?.let(ViewCompat::getRootWindowInsets) }
            onTry = { (parentFragment as? ThemeFragment)?.previewBottom(it) }
        }
    }

    override fun onResume() {
        super.onResume()
        resumed = true
    }

    override fun onPause() {
        super.onPause()
        resumed = false
    }

    override fun onDestroy() {
        followSystemDayNightTheme.unregisterOnChangeListener(listener)
        super.onDestroy()
    }

    companion object {
        /** As SettingsIndex reads them too. */
        fun build(screen: PreferenceScreen) {
            ThemeManager.prefs.createUi(screen)
            // all of Advanced: a preference of it made visible later shows here too, so give it a page first
            val animation = ManagedPreferenceCategory.addSection(screen, R.string.section_animation)
            AppPrefs.getInstance().advanced.createUi(animation, ManagedPreferenceCategory.ALL)
        }
    }
}
