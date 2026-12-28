/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import android.content.SharedPreferences
import androidx.core.content.edit
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.engine.rs.SceneFiles

class ManagedThemePreference(
    sharedPreferences: SharedPreferences,
    key: String,
    defaultValue: Theme,
) : ManagedPreference<Theme>(
    sharedPreferences, key, defaultValue
) {

    /** Whether the version [getValue] names is the user's: false for one written before 0.8.1 (youmo_themes::Slots). */
    val kept = PBool(sharedPreferences, "${key}_kept", false)

    override fun setValue(value: Theme) {
        sharedPreferences.edit {
            putString(key, value.name)
            putBoolean(kept.key, value is Theme.Versioned && value.name != value.file)
        }
    }

    override fun getValue(): Theme =
        // a restored file may hold another type
        runCatching { sharedPreferences.getString(key, null) }.getOrNull()?.let { name ->
            ThemeManager.getTheme(name)
        } ?: defaultValue

    override fun putValueTo(editor: SharedPreferences.Editor) {
        // no user theme is listed without the library: the name kept, not the default's
        val kept = if (SceneFiles.loaded) null else runCatching { sharedPreferences.getString(key, null) }.getOrNull()
        editor.putString(key, kept ?: getValue().name)
    }

}