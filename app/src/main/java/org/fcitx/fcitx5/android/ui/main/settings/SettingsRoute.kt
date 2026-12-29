/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2025 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.net.Uri
import android.os.Parcelable
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.createGraph
import androidx.navigation.fragment.fragment
import kotlinx.parcelize.Parcelize
import kotlinx.serialization.Serializable
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.ui.main.AboutFragment
import org.fcitx.fcitx5.android.ui.main.DeveloperFragment
import org.fcitx.fcitx5.android.ui.main.IntroListFragment
import org.fcitx.fcitx5.android.ui.main.LicensesFragment
import org.fcitx.fcitx5.android.ui.main.MainFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.BackupFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.ClipboardSettingsFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.HardwareKeyboardFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.KeysSettingsFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.PacksFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.SoundSettingsFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.SwipeMarkPlacesFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.VoiceBoardFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.VoiceSettingsFragment
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodConfigFragment
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodListFragment
import org.fcitx.fcitx5.android.ui.main.settings.im.SharedInputFragment
import org.fcitx.fcitx5.android.ui.main.settings.im.ShuangpinSchemesFragment
import org.fcitx.fcitx5.android.ui.main.settings.search.SettingsSearchFragment
import org.fcitx.fcitx5.android.ui.main.settings.theme.BoardStylesFragment
import org.fcitx.fcitx5.android.ui.main.settings.theme.ThemeFragment

@Parcelize
sealed class SettingsRoute : Parcelable {

    @Serializable
    data object Index : SettingsRoute()

    @Serializable
    data object InputMethodList : SettingsRoute()

    @Serializable
    data class InputMethodConfig(val name: String, val uniqueName: String) : SettingsRoute()

    /** InputMethodSettings.SHARED. */
    @Serializable
    data object SharedInput : SettingsRoute()

    @Serializable
    data object Theme : SettingsRoute()

    /** 外观 with [uri], a theme or a keyboard layout opened from another app, asked about on arrival. */
    @Serializable
    data class OpenedLook(val uri: String, val layout: Boolean) : SettingsRoute() {
        constructor(uri: Uri, layout: Boolean) : this(uri.toString(), layout)
    }

    /** 按键, one of the three pages of AppPrefs.Keyboard. */
    @Serializable
    data object Keys : SettingsRoute()

    /** 语音输入, the second. */
    @Serializable
    data object Voice : SettingsRoute()

    /** Sound and vibration, the third. */
    @Serializable
    data object SoundAndVibration : SettingsRoute()

    @Serializable
    data object HardwareKeyboard : SettingsRoute()

    @Serializable
    data object Clipboard : SettingsRoute()

    /** [uri]: a backup opened from another app, asked about on arrival. */
    @Serializable
    data class Backup(val uri: String? = null) : SettingsRoute() {
        constructor(uri: Uri) : this(uri.toString())
    }

    @Serializable
    data object Packs : SettingsRoute()

    @Serializable
    data object Developer : SettingsRoute()

    @Serializable
    data object License : SettingsRoute()

    @Serializable
    data object About : SettingsRoute()

    @Serializable
    data object Intros : SettingsRoute()

    @Serializable
    data class PinyinDict(val uri: String? = null) : SettingsRoute() {
        constructor(uri: Uri) : this(uri.toString())
    }

    @Serializable
    data object PinyinCustomPhrase : SettingsRoute()

    @Serializable
    data object CommonWords : SettingsRoute()

    @Serializable
    data object RareChars : SettingsRoute()

    /** [edit]: opens the editor at once, on an existing entry if [existing], else a new one filled in so. */
    @Serializable
    data class QuickPhrase(
        val edit: Boolean = false,
        val key: String = "",
        val content: String = "",
        val existing: Boolean = false,
        val note: String = "",
        val folder: String = "",
    ) : SettingsRoute() {
        val entry get() = QuickPhraseEntry(key, content, note, folder)
    }

    @Serializable
    data object UserWords : SettingsRoute()

    @Serializable
    data object LearningBackups : SettingsRoute()

    @Serializable
    data class UserWordList(val kind: String, val english: Boolean = false) : SettingsRoute()

    /** The pins or the turned-off predictions; [what] a LearningOp.Listed's name. */
    @Serializable
    data class LearnedItems(val what: String) : SettingsRoute()

    @Serializable
    data object PopupOverrides : SettingsRoute()

    /** 按键字符和快捷键 at one scroll list's editor; [id] one of ScrollDefaults.IDS. */
    @Serializable
    data class ScrollList(val id: String) : SettingsRoute()

    /** 按键字符和快捷键 at one key's editor, by its one name; [layout]: the user's layout it was held on. */
    @Serializable
    data class KeyList(val name: String, val layout: String? = null) : SettingsRoute()

    /** [uri]: a scheme opened from another app, looked at on arrival. */
    @Serializable
    data class ShuangpinSchemes(val uri: String? = null) : SettingsRoute() {
        constructor(uri: Uri) : this(uri.toString())
    }

    // not NineKeyLetters, the letters' class that NineKeyLettersFragment edits
    @Serializable
    data object T9Letters : SettingsRoute()

    @Serializable
    data object Addresses : SettingsRoute()

    /** [kind] AddressSuffixesFragment's EMAIL or URL. */
    @Serializable
    data class AddressSuffixes(val kind: String) : SettingsRoute()

    @Serializable
    data object ToolbarButtons : SettingsRoute()

    @Serializable
    data object SwipeMarkPlaces : SettingsRoute()

    @Serializable
    data object BoardStyles : SettingsRoute()

    @Serializable
    data object Gestures : SettingsRoute()

    @Serializable
    data object VoiceWriting : SettingsRoute()

    @Serializable
    data object VoiceBoard : SettingsRoute()

    @Serializable
    data object Search : SettingsRoute()

    companion object {
        /** A saved route to 0.6.0's 手写 page (old link, restored back stack) opens 通用输入, where 停笔时间 went. */
        fun now(route: SettingsRoute): SettingsRoute =
            if (route is InputMethodConfig && route.uniqueName == InputMethodCatalog.HANDWRITING_RETIRED) SharedInput else route

        fun createGraph(controller: NavController) = controller.createGraph(Index) {
            val ctx = controller.context

            fragment<MainFragment, Index> {
                label = ctx.getString(R.string.app_name)
            }

            fragment<InputMethodListFragment, InputMethodList> {
                label = ctx.getString(R.string.input_methods)
            }
            fragment<InputMethodConfigFragment, InputMethodConfig>()
            fragment<SharedInputFragment, SharedInput>()

            fragment<ThemeFragment, Theme> { label = ctx.getString(R.string.theme_and_size) }
            fragment<ThemeFragment, OpenedLook> { label = ctx.getString(R.string.theme_and_size) }
            // titled as the home page's rows that open them (MainFragment.HOME)
            fragment<KeysSettingsFragment, Keys> {
                label = ctx.getString(R.string.virtual_keyboard)
            }
            fragment<VoiceSettingsFragment, Voice> {
                label = ctx.getString(R.string.voice_settings)
            }
            fragment<SoundSettingsFragment, SoundAndVibration> {
                label = ctx.getString(R.string.section_sound_and_vibration)
            }
            fragment<HardwareKeyboardFragment, HardwareKeyboard> {
                label = ctx.getString(R.string.hardware_keyboard)
            }
            fragment<ClipboardSettingsFragment, Clipboard> {
                label = ctx.getString(R.string.clipboard_and_emoji)
            }
            fragment<BackupFragment, Backup> {
                label = ctx.getString(R.string.user_data)
            }
            fragment<PacksFragment, Packs> {
                label = ctx.getString(R.string.packs)
            }
            fragment<DeveloperFragment, Developer> {
                label = ctx.getString(R.string.developer)
            }
            fragment<LicensesFragment, License> {
                label = ctx.getString(R.string.license)
            }
            fragment<AboutFragment, About> {
                label = ctx.getString(R.string.about)
            }
            fragment<IntroListFragment, Intros> {
                label = ctx.getString(R.string.version_intros)
            }

            wordPages(ctx)
            fragment<QuickPhraseFragment, QuickPhrase> {
                label = ctx.getString(R.string.quick_phrases)
            }
            fragment<PopupOverridesFragment, PopupOverrides> {
                label = ctx.getString(R.string.long_press_characters)
            }
            fragment<PopupOverridesFragment, ScrollList> {
                label = ctx.getString(R.string.long_press_characters)
            }
            fragment<PopupOverridesFragment, KeyList> { label = ctx.getString(R.string.long_press_characters) }
            fragment<ShuangpinSchemesFragment, ShuangpinSchemes> { label = ctx.getString(R.string.shuangpin_schemes) }
            fragment<NineKeyLettersFragment, T9Letters> {
                label = ctx.getString(R.string.t9_letters)
            }
            fragment<ToolbarButtonsFragment, ToolbarButtons> {
                label = ctx.getString(R.string.toolbar_buttons)
            }
            fragment<SwipeMarkPlacesFragment, SwipeMarkPlaces> { label = ctx.getString(R.string.swipe_mark_places) }
            fragment<BoardStylesFragment, BoardStyles> { label = ctx.getString(R.string.board_styles) }
            fragment<GestureSettingsFragment, Gestures> {
                label = ctx.getString(R.string.gestures)
            }
            fragment<VoiceWritingFragment, VoiceWriting> { label = ctx.getString(R.string.voice_writing) }
            fragment<VoiceBoardFragment, VoiceBoard> { label = ctx.getString(R.string.voice_board) }
            fragment<AddressSettingsFragment, Addresses> {
                label = ctx.getString(R.string.address_suggestions)
            }
            fragment<AddressSuffixesFragment, AddressSuffixes>()
            fragment<SettingsSearchFragment, Search> {
                label = ctx.getString(R.string.search_settings)
            }
        }

        // apart for createGraph's length
        private fun NavGraphBuilder.wordPages(ctx: Context) {
            fragment<PinyinDictionaryFragment, PinyinDict> {
                label = ctx.getString(R.string.word_packs)
            }
            fragment<UserWordsFragment, UserWords> {
                label = ctx.getString(R.string.my_words)
            }
            fragment<UserWordListFragment, UserWordList>()
            fragment<LearnedItemsFragment, LearnedItems>()
            fragment<LearningBackupsFragment, LearningBackups> {
                label = ctx.getString(R.string.learning_backups)
            }
            fragment<PinyinCustomPhraseFragment, PinyinCustomPhrase> {
                label = ctx.getString(R.string.custom_phrases)
            }
            fragment<CommonWordsFragment, CommonWords> {
                label = ctx.getString(R.string.common_words)
            }
            fragment<RareCharsFragment, RareChars> {
                label = ctx.getString(R.string.rare_chars)
            }
        }
    }
}
