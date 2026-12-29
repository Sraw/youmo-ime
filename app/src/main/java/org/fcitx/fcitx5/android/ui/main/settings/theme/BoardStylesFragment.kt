/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.theme

import android.content.Context
import android.os.Bundle
import androidx.fragment.app.activityViewModels
import androidx.preference.ListPreference
import androidx.preference.Preference
import androidx.preference.PreferenceCategory
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceUi
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.keyboard.boardOf
import org.fcitx.fcitx5.android.input.keyboard.lettersOf
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.layout.OnSplit
import org.fcitx.fcitx5.android.ui.common.PaddingPreferenceFragment
import org.fcitx.fcitx5.android.ui.main.MainViewModel

/** 每个键盘单独设置: opens [BoardStylesFragment] (ThemeSettingsFragment gives it the way there); stored nowhere itself. */
class BoardStylesRow(key: String) : ManagedPreferenceUi<Preference>(key) {
    override fun createUi(context: Context) = Preference(context).apply {
        key = this@BoardStylesRow.key
        isIconSpaceReserved = false
        isSingleLineTitle = false
        isPersistent = false
        setTitle(R.string.board_styles)
        setSummary(R.string.board_styles_summary)
    }
}

/** Each letter keyboard's own 普通 or 分体, upright and turned ([KeyboardStyles.setOwn]); one by one or following the general style. */
class BoardStylesFragment : PaddingPreferenceFragment() {

    private val viewModel: MainViewModel by activityViewModels()

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        val ctx = requireContext()
        val screen = preferenceManager.createPreferenceScreen(ctx)
        preferenceScreen = screen
        val keyboards = AppPrefs.getInstance().keyboard
        val chosen = keyboards.imKeyboards()
        val scheme = EngineState.shuangpinScheme
        val used = viewModel.fcitx.cached { enabledImeCached }.map { boardOf(lettersOf(it.uniqueName, chosen, scheme)) }.toSet()
        for ((board, name) in BOARDS) group(board, getString(name), board in used)
        val offered = keyboards.offeredLayouts(chosen)
        val had = ImKeyboards.SLOTS.flatMap(offered::of) + chosen.customs.values.map { it.id }
        // one that does not read is drawn as its base, by whose own style it goes meanwhile
        for (custom in CustomKeyboards.all().filter { it.drawn && it.id in had }) {
            group(custom.id, getString(R.string.keyboard_custom_named, custom.name), custom.id in used, custom)
        }
    }

    private fun group(board: String, name: String, used: Boolean, custom: CustomChoice? = null) {
        val ctx = requireContext()
        val category = PreferenceCategory(ctx).apply {
            isIconSpaceReserved = false
            title = if (used) getString(R.string.board_styles_used, name) else name
        }
        preferenceScreen.addPreference(category)
        if (custom?.onSplit == OnSplit.None) {
            category.addPreference(Preference(ctx).apply {
                key = board
                isIconSpaceReserved = false
                isEnabled = false
                setSummary(R.string.board_styles_never)
            })
            return
        }
        category.addPreference(row(board, name, landscape = false))
        category.addPreference(row(board, name, landscape = true))
    }

    private fun row(board: String, name: String, landscape: Boolean) = ListPreference(requireContext()).apply {
        key = "$board/${if (landscape) "landscape" else "portrait"}"
        isPersistent = false
        isIconSpaceReserved = false
        setTitle(if (landscape) R.string.landscape else R.string.portrait)
        val general = KeyboardStyles.LABELS[KeyboardStyles.shown(context, landscape).ordinal]
        entries = arrayOf(
            getString(R.string.board_styles_follow, getString(general)),
            getString(R.string.keyboard_style_normal),
            getString(R.string.keyboard_style_split),
        )
        entryValues = arrayOf(FOLLOW, NORMAL, SPLIT)
        dialogTitle = "$name · $title"
        value = when (KeyboardStyles.own(landscape, board)) {
            null -> FOLLOW
            false -> NORMAL
            true -> SPLIT
        }
        summaryProvider = ListPreference.SimpleSummaryProvider.getInstance()
        setOnPreferenceChangeListener { _, picked ->
            KeyboardStyles.setOwn(landscape, board, if (picked == FOLLOW) null else picked == SPLIT)
            true
        }
    }

    private companion object {
        const val FOLLOW = "follow"
        const val NORMAL = "normal"
        const val SPLIT = "split"

        /** board_styles' BOARDS. */
        val BOARDS = listOf(
            KeyNames.QWERTY to R.string.board_styles_26,
            "nine" to R.string.keyboard_nine,
            "k14" to R.string.pinyin_keyboard_14,
            "k18" to R.string.keyboard_18,
            TextKeyboard.LUAN17 to R.string.shuangpin_luan17,
            KeyNames.STROKE to R.string.im_stroke,
            "zhuyin" to R.string.keyboard_zhuyin_full,
            "zhuyin-nine" to R.string.keyboard_zhuyin_nine,
        )
    }
}
