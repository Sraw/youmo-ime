/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.content.Context
import android.os.Bundle
import org.fcitx.fcitx5.android.ui.common.PaddingPreferenceFragment
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.ui.setup.SetupActivity
import org.fcitx.fcitx5.android.utils.addPreference

/** 关于 → 版本介绍: each version's intro, newest first, opened whole (every stand-in too, not filtered by input method, no 不再显示). */
class IntroListFragment : PaddingPreferenceFragment() {

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        preferenceScreen = preferenceManager.createPreferenceScreen(requireContext()).apply {
            for ((version, summary) in rows(requireContext())) {
                addPreference(version, summary, key = keyOf(version)) {
                    startActivity(SetupActivity.view(requireContext(), version))
                }
            }
        }
    }

    companion object : SearchablePage {
        private fun keyOf(version: String) = "intro_$version"

        private fun rows(context: Context) = IntroPages.INTROS.asReversed().map { (version, _) ->
            version to IntroPages.whole(version).mapNotNull { IntroPages.page(it) }.joinToString("、") { context.getString(it.title) }
        }

        override fun searchEntries(context: Context) = rows(context).map { (version, summary) ->
            PageEntry(version, SearchHighlight.PREF + keyOf(version), summary = summary)
        }
    }
}
