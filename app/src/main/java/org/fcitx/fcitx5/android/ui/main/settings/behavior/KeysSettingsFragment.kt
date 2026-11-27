/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import androidx.lifecycle.lifecycleScope
import androidx.preference.Preference
import androidx.preference.PreferenceScreen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceFragment
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.utils.navigateWithAnim

/** The keys (按键): the first section of AppPrefs.Keyboard, the sound and vibration [SoundSettingsFragment]'s. */
class KeysSettingsFragment : ManagedPreferenceFragment(AppPrefs.getInstance().keyboard) {

    override fun createUi(screen: PreferenceScreen) = build(screen)

    private var engine: Preference? = null

    // back from 资源包 with another pack in: said anew. The pack's files and the runtime's library are read, not on main
    override fun onResume() {
        super.onResume()
        val pref = engine ?: return
        val context = pref.context
        lifecycleScope.launch { pref.summary = withContext(Dispatchers.IO) { VoiceFeature.engineLine(context) } }
    }

    override fun onPreferenceUiCreated(screen: PreferenceScreen) {
        voiceLine(screen)
        screen.addPreference(Preference(requireContext()).apply {
            // managed preferences don't reserve an icon slot; match them or the title sits indented
            isIconSpaceReserved = false
            isSingleLineTitle = false
            setTitle(R.string.long_press_characters)
            setSummary(R.string.long_press_characters_summary)
            setOnPreferenceClickListener {
                navigateWithAnim(SettingsRoute.PopupOverrides)
                true
            }
        })
        screen.addPreference(Preference(requireContext()).apply {
            isIconSpaceReserved = false
            isSingleLineTitle = false
            setTitle(R.string.toolbar_buttons)
            setSummary(R.string.toolbar_buttons_summary)
            setOnPreferenceClickListener {
                navigateWithAnim(SettingsRoute.ToolbarButtons)
                true
            }
        })
    }

    // under the voice rows: 语音写法, then which voice pack runs them, the 资源包 page to change it
    private fun voiceLine(screen: PreferenceScreen) {
        val after = screen.findPreference<Preference>(AppPrefs.getInstance().keyboard.voicePausePlayback.key) ?: return
        val at = after.order
        for (i in 0 until screen.preferenceCount) screen.getPreference(i).let { if (it.order > at) it.order += 2 }
        screen.addPreference(Preference(requireContext()).apply {
            isIconSpaceReserved = false
            isSingleLineTitle = false
            isPersistent = false
            order = at + 1
            setTitle(R.string.voice_writing)
            setSummary(R.string.voice_writing_summary)
            setOnPreferenceClickListener {
                navigateWithAnim(SettingsRoute.VoiceWriting)
                true
            }
        })
        screen.addPreference(Preference(requireContext()).apply {
            isIconSpaceReserved = false
            isSingleLineTitle = false
            isPersistent = false
            order = at + 2
            setTitle(R.string.voice_engine)
            setOnPreferenceClickListener {
                navigateWithAnim(SettingsRoute.Packs)
                true
            }
        }.also { engine = it })
    }

    companion object {
        /** The page's managed preferences, as SettingsIndex reads them too. */
        fun build(screen: PreferenceScreen) = AppPrefs.getInstance().keyboard.createUi(screen, R.string.section_keys)
    }
}
