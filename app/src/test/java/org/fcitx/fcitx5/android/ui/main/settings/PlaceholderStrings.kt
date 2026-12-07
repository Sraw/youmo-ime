/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.content.ContextWrapper
import android.content.res.Configuration
import android.content.res.Resources
import android.os.LocaleList
import java.util.Locale

/**
 * :app unit tests run without the app's resources, yet every preference resolves its title eagerly: "#<id>" answers.
 * In a language of their own: the app caches what it reads per language for the process (KeyShortcutLooks.markTexts),
 * where "#<id>" would stand for the real language's names.
 */
internal class PlaceholderStrings(base: Context) : ContextWrapper(base) {
    private val res = object : Resources(base.assets, base.resources.displayMetrics, base.resources.configuration) {
        // only as read: given to the constructor it would be put on the assets the app's own Resources share
        private val placeholders = Configuration(base.resources.configuration).apply { setLocales(LocaleList(Locale.forLanguageTag("und-x-placeholder"))) }

        override fun getConfiguration(): Configuration = placeholders
        override fun getText(id: Int): CharSequence = placeholder(id)
        override fun getString(id: Int): String = placeholder(id)
        override fun getString(id: Int, vararg formatArgs: Any?): String = placeholder(id)
        override fun getQuantityString(id: Int, quantity: Int, vararg formatArgs: Any?): String = placeholder(id)
    }

    override fun getResources(): Resources = res
}

internal fun placeholder(id: Int) = "#$id"
