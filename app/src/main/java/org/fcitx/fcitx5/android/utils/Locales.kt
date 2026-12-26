/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.utils

import android.app.LocaleManager
import android.content.Context
import android.os.Build
import androidx.core.os.LocaleListCompat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs

object Locales {

    /** Empty for the phone's. Below 13 the app's copy: appcompat knows them only after an activity starts, and a pick only after the app's resources must have it. */
    fun picked(context: Context): LocaleListCompat =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            LocaleListCompat.wrap(context.getSystemService(LocaleManager::class.java).applicationLocales)
        } else {
            AppPrefs.getInstance().internal.appLanguage.getValue().let {
                if (it.isEmpty()) LocaleListCompat.getEmptyLocaleList() else LocaleListCompat.forLanguageTags(it)
            }
        }
}
