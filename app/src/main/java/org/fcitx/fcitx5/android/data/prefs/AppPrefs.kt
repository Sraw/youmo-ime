/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.prefs

import android.content.SharedPreferences
import androidx.annotation.Keep
import androidx.core.content.edit
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.guide.GuideState
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.InputFeedbacks.InputFeedbackMode
import org.fcitx.fcitx5.android.data.InputFeedbacks.KeySoundSource
import org.fcitx.fcitx5.android.data.clipboard.CLIPBOARD_UNLIMITED
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceUi.Levels.Level
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.input.address.AddressLists
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.candidates.floating.FloatingCandidatesMode
import org.fcitx.fcitx5.android.input.candidates.floating.FloatingCandidatesOrientation
import org.fcitx.fcitx5.android.input.floating.FloatingKeyboard
import org.fcitx.fcitx5.android.input.handwriting.HandwritingPause
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.DoubleSpaceText
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.PanelLayouts
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.StrokeLift
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.keyboard.OfferedLayouts
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.pet.PetSpotStore
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.input.keyboard.LetterCaseChoice
import org.fcitx.fcitx5.android.input.keyboard.SpaceLongPressBehavior
import org.fcitx.fcitx5.android.input.keyboard.SwipeLayers
import org.fcitx.fcitx5.android.input.keyboard.SwipeLayersChoice
import org.fcitx.fcitx5.android.input.keyboard.T9EnglishTyping
import org.fcitx.fcitx5.android.input.keyboard.T9MultiTap
import org.fcitx.fcitx5.android.input.keyboard.VoiceEndMark
import org.fcitx.fcitx5.android.input.keyboard.VoiceSensitivity
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyListsCache
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.popup.EmojiModifier
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.ui.main.settings.behavior.SwipePlacesRow
import org.fcitx.fcitx5.android.ui.main.settings.behavior.SwipeWaysRow
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber

class AppPrefs(private val sharedPreferences: SharedPreferences) {

    /** For a restore, which writes it by the keys alone. */
    internal fun store() = (sharedPreferences as? HeldStore)?.store ?: sharedPreferences

    /** [block], which may replace the settings' file, with every write before it on disk and none after it; where it throws, or [goesOn], the settings are written again. */
    internal fun <T> held(goesOn: (T) -> Boolean = { false }, block: () -> T): T {
        val store = sharedPreferences as? HeldStore
        store?.hold(true)
        var released = true
        try {
            awaitWritten()
            return block().also { released = goesOn(it) }
        } finally {
            if (released) store?.hold(false)
        }
    }

    inner class Internal : ManagedPreferenceInternal(sharedPreferences) {
        val firstRun = bool("first_run", true)
        val lastSymbolLayout = string("last_symbol_layout", PickerWindow.Key.Symbol.name)
        val lastPickerType = string("last_picker_type", PickerWindow.Key.Emoji.name)
        // its row is on the 输入法 page, a list and no preference page
        val quickSwitchInputMethods = bool("quick_switch_input_methods", true)
        /** The input method in use before the current one, for 🌐 to go back to after a restart (InputMethodQuickSwitch). */
        val lastOtherInputMethod = string("last_other_input_method", "")
        val symbolPanelLocked = bool("symbol_panel_locked", false)
        /** A [org.fcitx.fcitx5.android.input.clipboard.ClipboardPage]'s name. */
        val clipboardPage = string("clipboard_page", "Recent")
        // a restored 0.6.2 backup sets it back: its pins are favourites again
        val clipboardPinsMovedTold = bool("clipboard_pins_moved_told", false)

        // 快速输入 shown as a list in place of the keys: chosen on its settings page, not a screen of switches
        val quickPhraseList = bool("quick_phrase_list", false)

        /** The symbol panel's category picked last, by its [org.fcitx.fcitx5.android.input.picker.PickerData.Category.id] (`arrows`); empty, none yet (PAN-29). */
        val symbolPanelCategory = string("symbol_panel_category", "")

        /**
         * U-93 「用我的输入习惯」, from the ⋯ menu or the lexicon page: off, the engine as installed but
         * for the blocks (Engines.useHabits), nothing learned, nothing shown of what was.
         */
        val useHabits = bool("learning.use_habits", true)
        val verboseLog = bool("verbose_log", false)
        val pid = int(PID, 0)
        val editorInfoInspector = bool("editor_info_inspector", false)

        /** The Rust engine's panics caught so far, for the developer page. */
        val rustEnginePanics = int("rust_engine_panics", 0)

        /** [org.fcitx.fcitx5.android.ui.main.AppLanguage]'s tag, read where appcompat cannot know it yet */
        val appLanguage = string("app_language", "")

        /**
         * See [org.fcitx.fcitx5.android.input.shortcut.SwipeSlots] for the format: every key's 上滑 and 下滑
         * the user set (060-swipe-slots); 0.5's `key_shortcuts` and 滑动 move here ([dropRetired]).
         */
        val keySwipes = string(KEY_SWIPES, "")

        /** 两指手势: `on` or `off`, then each way's command (the board crate's `two_finger`, RustTwoFinger). */
        val twoFingerGestures = string("two_finger_gestures", TWO_FINGER_GESTURES)

        /**
         * Every key's long press the user set, of every keyboard ([org.fcitx.fcitx5.android.input.keys.KeyLists],
         * `@2` first; 060-keys-unify §2, 060-row-unlock §1.2): 0.5's [POPUP_OVERRIDES] and [T9_SYMBOLS] moved here
         * once ([dropRetired]), those kept as they were for a downgrade (§4.4), no longer settings of this version. A plain setting, never `hidden`: a backup's
         * would be reset after its import and the old ones migrated again (m2). 全部恢复默认 writes [KeyLists.HEADER], the
         * default, never removes it: the old ones would come back at the next start. Whether to migrate is read from what
         * is stored ([storedKeyLists]), never through this, which reads the default where nothing is.
         */
        val keyLists = string(KEY_LISTS, KeyLists.HEADER)

        /** The scroll lists the user set ([ScrollListStore]); not `hidden`, for the reason [keyLists] is not. */
        val scrollLists = string(SCROLL_LISTS, ScrollListStore.HEADER)

        /** What tapping, double-tapping and swiping the theme's pet, wherever it stands, run ([PetActionStore]); not `hidden`, as [keyLists]. */
        val petActions = string(PET_ACTIONS, PetActionStore.HEADER)

        /** The style 候选词注音 had as its quick command turned it off, which that turns back on. */
        val lastCandidateReading = string("candidate_reading_last", "")

        /** Where the user dragged the pet ([PetSpotStore]), whatever the theme; not `hidden`, as [keyLists]. */
        val petSpots = string(PET_SPOTS, PetSpotStore.HEADER)

        /**
         * The bar's buttons, their order, which show and which are pinned at either side (the board crate's
         * `ToolbarConfig`; empty, as never set, is the bar as it always was): set on its own page from the 按键 page,
         * and by a long press on a button.
         */
        val toolbarButtons = string("toolbar_buttons", "")

        /** The menu key at the bar's start; off, the toolbar opens by a swipe across the bar or a command. */
        val toolbarExpandButton = bool("toolbar_expand_button", true)

        /** Counts only while [toolbarExpandButton] is off. */
        val toolbarEvenSpacing = bool("toolbar_even_spacing", false)

        /** Whether [offerHandwriting] ran: its first look at [toolbarButtons], once. */
        val toolbarHandwritingLooked = bool("toolbar_handwriting_looked", false)

        /** Whether the punctuation table the user edited before 0.6.1 was deleted (HostConfigDir.resetPunctuationOnce). */
        val punctuationReset061 = bool("punctuation_reset_061", false)

        /**
         * Whether the toolbar's 手写 is on (061-handwriting-toolbar §3.4, the user's Q1): the letters written on
         * in every input method that writes (HandwritingMode), till the button is tapped again; kept across
         * keyboards, input methods and restarts. On for a user whose first input method was 0.6.0's 手写
         * (KotlinHost.retireHandwriting).
         */
        val handwritingOpen = bool("handwriting_open", false)

        /**
         * Whether 0.6.0's 手写 input method was moved onto the toolbar (KotlinHost.retireHandwriting): the toolbar's
         * 手写 pinned and turned on once, though the profile could not be written back. Not a 0.6.0 backup's, so one
         * restored is moved again.
         */
        val handwritingRetired = bool("handwriting_retired", false)

        /**
         * The notice of that still to be seen ([handwritingRetired]): what it says besides, KotlinHost's markers
         * comma-separated, empty for none; kept till it is said on the keyboard.
         */
        val handwritingRetiredUnseen = string("handwriting_retired_unseen", "")

        /**
         * 筛选方式: tones ([FILTER_TONE]) or strokes ([FILTER_STROKE]), as 展开候选's 调/笔 key, a two-finger swipe or the quick
         * command last chose; a line drawn on the keys reads it too, so strokes by default as 笔画筛选 always drew.
         */
        val expandedFilterKind = string("expanded_filter_kind", FILTER_STROKE)

        /** How often 展开候选's mask named its two parts, as the board crate's `expanded_zones` keeps it; empty, never. */
        val expandedZonesHintSeen = string("expanded_zones_hint_seen", "")

        /** Whether 0.6.0's 键盘手写 (在键上划, now 关) is still to be told it is the toolbar's 手写 ([migrateKeyHandwriting]). */
        val keyHandwritingUnseen = bool("key_handwriting_unseen", false)

        /** Whether a zhuyin keyboard has said once that 繁体 is in ⋯ (KeyboardWindow). */
        val zhuyinTraditionalTold = bool("zhuyin_traditional_told", false)

        /**
         * What the theme packs' boards made layouts of the user's at an upgrade or a restore tell (ThemeLayoutsToList,
         * 061-custom-layout §11: which are chosen now), as said; empty, nothing to say. Kept till it is said on the keyboard.
         */
        val themeLayoutsUnseen = string("theme_layouts_unseen", "")

        /**
         * Whether 双拼's scheme was settled for 0.5 on this install (KotlinHost): a new install's at its
         * first start, an upgrade's once 自然码 is pinned. Not a 0.4 backup's, so one restored is pinned too.
         */
        val schemeSettled = bool("shuangpin_scheme_settled", false)

        /**
         * Where the lone floating keyboard button was dragged in an editor that tells no cursor, as
         * fractions of its window (so a rotation still finds it); negative for none, the top end then.
         */
        val keyboardButtonX = float("keyboard_button_x", -1f)
        val keyboardButtonY = float("keyboard_button_y", -1f)
        // where the floating keyboard was dragged to before 0.6.1, one place for 竖屏 and 横屏: FloatingKeyboard.Spot, its
        // middle at the bottom first. Read, never written: each shape's own falls back to it (FloatingStore)
        val floatingKeyboardX = float("floating_keyboard_x", FloatingKeyboard.DEFAULT.x)
        val floatingKeyboardY = float("floating_keyboard_y", FloatingKeyboard.DEFAULT.y)

        /**
         * The floating keyboard's place and width (dp) the user dragged and resized it to, 竖屏 and 横屏 each its own
         * (061-floating-resize §2.6; FloatingStore). Negative: never kept, the old place and the default width then.
         */
        val floatingPortraitX = float("floating_portrait_x", -1f)
        val floatingPortraitY = float("floating_portrait_y", -1f)
        val floatingLandscapeX = float("floating_landscape_x", -1f)
        val floatingLandscapeY = float("floating_landscape_y", -1f)
        val floatingPortraitWidthDp = float("floating_portrait_width_dp", -1f)
        val floatingLandscapeWidthDp = float("floating_landscape_width_dp", -1f)

        /** 悬浮语音键盘 open, in the ordinary keyboard's stead wherever it fits; this phone's alone, not in a backup. */
        val voiceBoardOn = bool("voice_board_on", false)

        /** Its four slots, as `voice_board::with_slot` writes them; empty, the defaults. */
        val voiceBoardSlots = string("voice_board_slots", "")
        val voiceBoardUndo = bool("voice_board_undo", true)

        /** As the floating keyboard's; negative: never dragged. */
        val voiceBoardPortraitX = float("voice_board_portrait_x", -1f)
        val voiceBoardPortraitY = float("voice_board_portrait_y", -1f)
        val voiceBoardLandscapeX = float("voice_board_landscape_x", -1f)
        val voiceBoardLandscapeY = float("voice_board_landscape_y", -1f)

        /** U-106's switch, at the lexicon page's top beside 用我的输入习惯 (UserWordsFragment): a backup of the learning every few typing days. */
        val learningAutoBackup = bool("learning.auto_backup", true)

        /**
         * 语音先问再记's switch, the lexicon page's third (061-voice-learn-from-edits.md, Q4): a word of
         * voice's deleted and typed again, read the same, asked about (「让语音记住『徐婧』？」).
         */
        val voiceAskRemember = bool("learning.voice_ask_remember", true)

        /** How often it was asked, and the word remembered (an undo taking one back): the developer page's line. */
        val voiceAskShown = int("learning.voice_ask_shown", 0)
        val voiceAskTaken = int("learning.voice_ask_taken", 0)

        /** 「把整个词删掉重打，语音才能记住」 said, once (Q3). */
        val voiceAskHintShown = bool("learning.voice_ask_hint_shown", false)

        /**
         * What the address suggestions learned ([org.fcitx.fcitx5.android.input.address.AddressBook]'s two
         * strings): how often each suffix ended an address, and the email addresses remembered. In the
         * backup with the rest of this file; never in the device-protected copy (AddressStrip learns nothing before the first unlock).
         */
        val addressCounts = string("address.counts", "")
        val rememberedAddresses = string("address.remembered", "")

        /**
         * The newest version intro seen (IntroPages.INTROS), "" for none; absent till the first start judged a new install
         * from an upgrade ([guideState]). With the three below in the backup, never in the device-protected copy.
         */
        val introSeen = string("intro_seen", "")
        val introNever = bool("intro_never", false)
        val guidePending = bool("guide_pending", false)

        /** The full guide's page left on (GuidePolicy's page ids). */
        val guideStep = string("guide_step", "")

        fun guideState() = GuideState(
            introSeen.getValue().takeIf { introSeen.sharedPreferences.contains(introSeen.key) },
            introNever.getValue(),
            guidePending.getValue(),
            guideStep.getValue(),
        )
    }

    inner class Advanced : ManagedPreferenceCategory(R.string.advanced, sharedPreferences) {
        val disableAnimation = switch(R.string.disable_animation, "disable_animation", false)

        /** 键盘动效 (060-render-p3 A1): a theme's keys move as it says (KeyMotionSwitch); off, they are drawn as a theme without motion. */
        val keyboardMotion = switch(R.string.keyboard_motion, "keyboard_motion", true, R.string.keyboard_motion_summary)
    }

    inner class Keyboard : ManagedPreferenceCategory(R.string.virtual_keyboard, sharedPreferences) {
        init {
            section(R.string.section_key_face)
        }

        val popupOnKeyPress = switch(R.string.popup_on_key_press, "popup_on_key_press", true)
        /** 中文键盘字母大小写: a Chinese input method's letter keys' faces ([LetterCaseChoice]); English's follow Shift whatever it is. */
        val letterCase = enumList(R.string.letter_case, "letter_case", LetterCaseChoice.Shift)

        init {
            section(R.string.section_long_press_swipe)
        }

        val longPressDelay = hidden {
            int(
                R.string.keyboard_long_press_delay,
                "keyboard_long_press_delay",
                300,
                100,
                700,
                "ms",
                10
            )
        }

        init {
            levels(
                R.string.keyboard_long_press_delay, "keyboard_long_press_delay_level",
                listOf(longPressDelay.key to longPressDelay.defaultValue),
                listOf(Level(R.string.level_short, 200), Level(R.string.level_medium, 300), Level(R.string.level_long, 450))
            )
        }
        /** 上滑 on every key (060-swipe-slots): off, a swipe up is a character key's tap, a function key as it was. */
        val swipeUp = hidden { switch(R.string.swipe_up, SWIPE_UP, true) }
        /** 下滑 on every key. */
        val swipeDown = hidden { switch(R.string.swipe_down, SWIPE_DOWN, true) }
        /** 左滑, 右滑 on the character keys alone (a function key's sideways swipes are its own); 滑行输入 on, neither works. */
        val swipeLeft = hidden { switch(R.string.swipe_left, SWIPE_LEFT, false) }
        val swipeRight = hidden { switch(R.string.swipe_right, SWIPE_RIGHT, false) }
        /**
         * Where every key draws what its swipe up reaches ([KeyMarkPosition]). Picked on 滑动图标位置's page, never where
         * another way on is but 不显示; one stored where 下滑 is (an import) is moved off at a start ([settleMarkPositions]).
         */
        // small in the corner, as Sogou's: under the letter, it crowded the key
        val swipeUpPosition = hidden { enumList(R.string.swipe_up_position, SWIPE_UP_POSITION, KeyMarkPosition.TopRight) }
        val swipeDownPosition = hidden { enumList(R.string.swipe_down_position, SWIPE_DOWN_POSITION, KeyMarkPosition.TopLeft) }
        val swipeLeftPosition = hidden { enumList(R.string.swipe_mark_places, SWIPE_LEFT_POSITION, KeyMarkPosition.Left) }
        val swipeRightPosition = hidden { enumList(R.string.swipe_mark_places, SWIPE_RIGHT_POSITION, KeyMarkPosition.Right) }

        init {
            // the eight above shown as two rows: the ways in one dialog, the places on a page of their own
            SwipeWaysRow(SWIPE_WAYS).registerUi()
            SwipePlacesRow(SWIPE_MARK_PLACES).registerUi()
        }

        /**
         * While something is typed (TypingClock), the swipes that edit on the keys a stroke starts on do
         * nothing; 笔画筛选 on, the stroke is drawn instead (key_swipe::guard).
         */
        val swipeGuardTyping = switch(R.string.swipe_guard_typing, SWIPE_GUARD_TYPING, true, R.string.swipe_guard_typing_summary)

        init {
            section(R.string.section_space)
        }

        // voice input, as Sogou's long press on the space (without the voice pack holding the space types a space, as 0.5's
        // text build; the toolbar's microphone is what asks for the pack)
        val spaceKeyLongPressBehavior = enumList(
            R.string.space_long_press_behavior,
            "space_long_press_behavior",
            SpaceLongPressBehavior.Voice,
        )
        val spaceSwipeMoveCursor =
            switch(R.string.space_swipe_move_cursor, "space_swipe_move_cursor", true)
        val showLangSwitchKey =
            switch(R.string.show_lang_switch_key, "show_lang_switch_key", true)

        init {
            section(R.string.section_voice_talk)
        }

        val voicePausePlayback = switch(R.string.voice_pause_playback, "voice_pause_playback", true, R.string.voice_pause_playback_summary)
        val voiceSensitivity = enumList(R.string.voice_sensitivity, "voice_sensitivity", VoiceSensitivity.Normal)

        init {
            section(R.string.section_voice_text)
        }

        val voiceEndMark = enumList(R.string.voice_end_mark, "voice_end_mark", VoiceEndMark.Auto)
        /** On, the end mark is none whatever [voiceEndMark] says: the page greys that row. */
        val voiceMarksAsSpaces = switch(R.string.voice_marks_as_spaces, "voice_marks_as_spaces", false, R.string.voice_marks_as_spaces_summary)
        /** 单位写成符号, on the 语音写法 page (VoiceWritingFragment) with the user's own. */
        val voiceUnitSymbols = bool("voice_unit_symbols", false)
        // set on an input method's page or the shared one, with no UI here
        private fun bool(key: String, defaultValue: Boolean) =
            ManagedPreference.PBool(sharedPreferences, key, defaultValue).apply { register() }

        private fun string(key: String, defaultValue: String) =
            ManagedPreference.PString(sharedPreferences, key, defaultValue).apply { register() }

        private fun <T : Any> stringLike(key: String, codec: ManagedPreference.StringLikeCodec<T>, defaultValue: T) =
            ManagedPreference.PStringLike(sharedPreferences, key, defaultValue, codec).apply { register() }

        /** Shown in the 九键 section of pinyin's and English's pages (InputMethodSettings), while the nine keys are their keyboard. */
        val t9MultiTap = stringLike(T9_MULTI_TAP, ManagedPreference.enumCodec<T9MultiTap>(), T9MultiTap.Off)

        /** Shown in the 九键 section of English's page: how the nine keys type English. */
        val t9EnglishTyping = stringLike(T9_ENGLISH_TYPING, ManagedPreference.enumCodec<T9EnglishTyping>(), T9EnglishTyping.Predictive)

        /**
         * What each of 九键's digit keys types ([NineKeyLetters.serialize], empty as on a phone):
         * set on its own page from the 九键 section of an input method's page, read by the keyboard and the engine alike.
         */
        val t9Letters = string(T9_LETTERS, "")

        /**
         * Shown on the pinyin page and in ⋯'s 键盘: the on-screen keyboard pinyin is typed on, the
         * nine keys 0.4's 九键拼音. A hardware keyboard types 全拼 still.
         */
        val pinyinKeyboard = stringLike(PINYIN_KEYBOARD, ManagedPreference.enumCodec<PinyinKeyboard>(), PinyinKeyboard.Full)

        /**
         * Shown on the 双拼 page and in ⋯'s 键盘: the on-screen keyboard 双拼 is typed on; the 14 keys
         * not under 微软 (ImKeyboards.choices): chosen before 微软 is, they give way to the 18 keys,
         * which are then stored (EngineBridge.configure). A hardware keyboard types the full one still.
         */
        val shuangpinKeyboard = stringLike(SHUANGPIN_KEYBOARD, ManagedPreference.enumCodec<ShuangpinKeyboard>(), ShuangpinKeyboard.Full)

        /** Shown on the English page and in ⋯'s 键盘: the 26 keys for everyone, upgrades too (I1 Q3), or the nine keys. */
        val englishKeyboard = stringLike(ENGLISH_KEYBOARD, ManagedPreference.enumCodec<EnglishKeyboard>(), EnglishKeyboard.Full)

        /**
         * The layout of the user's each input method chose where its keyboard is [ImKeyboard.CUSTOM], by its id
         * (061-custom-layout §5.2): pinyin's, 双拼's, English's; and the tables' one ("": the full keyboard, Q6), kept for those never chosen for by themselves. Left
         * as they are where the file stops reading (§4.4: its base drawn meanwhile); set anew as it is deleted.
         */
        val pinyinKeyboardLayout = string(PINYIN_KEYBOARD_LAYOUT, "")
        val shuangpinKeyboardLayout = string(SHUANGPIN_KEYBOARD_LAYOUT, "")
        val englishKeyboardLayout = string(ENGLISH_KEYBOARD_LAYOUT, "")
        val tableKeyboardLayout = string(TABLE_KEYBOARD_LAYOUT, "")

        /** Each table's own keyboard, then its own layout ("": never chosen, [tableKeyboardLayout] says it), by its input method. */
        val eachTableKeyboard = InputMethodCatalog.TABLES.keys.zip(TABLE_KEYBOARDS.map { string(it, "") }).toMap()
        val eachTableKeyboardLayout = InputMethodCatalog.TABLES.keys.zip(TABLE_KEYBOARDS.map { string("${it}_layout", "") }).toMap()

        /**
         * Which of the user's layouts each input method's keyboard choice lists ([OfferedLayouts]; "": never stored). Here, not in
         * [Internal], so the copy a direct boot reads is synced with the rest; read as stored ([offeredLayouts]), never through this.
         */
        val keyboardLayoutsOffered = string(KEYBOARD_LAYOUTS_OFFERED, "")

        // as stored, null where it is not (or is another type): getValue would write its default back
        private fun storedOffered(): String? = runCatching { this@AppPrefs.sharedPreferences.getString(KEYBOARD_LAYOUTS_OFFERED, null) }.getOrNull()

        /** Where none is stored (not migrated yet, a later version's): each input method's current one alone. */
        fun offeredLayouts(chosen: ImKeyboards.Chosen = imKeyboards { null }): OfferedLayouts = OfferedLayouts.read(storedOffered(), chosen)

        /** On the main thread alone: read, changed and written whole. */
        fun setOfferedLayouts(offered: OfferedLayouts) {
            val text = offered.serialize()
            if (text != storedOffered().orEmpty()) keyboardLayoutsOffered.setValue(text)
        }

        /** Before any change is stored: at the first start of this version, and the first after an older backup's restore. */
        fun migrateOfferedLayouts() {
            if (!storedOffered().isNullOrEmpty()) return
            runCatching { setOfferedLayouts(offeredLayouts()) }.onFailure { Timber.w(it, "the layouts offered not stored") }
        }

        /**
         * The number keyboard's and the symbol panel's layout of the user's, by its id ("": the app's), one for every input
         * method (061-custom-layout §7, §8, L5: 外观 → 布局). Left as they are where the file stops reading (the app's drawn
         * meanwhile); set back to the app's as it is deleted.
         */
        val numberKeyboardLayout = string(NUMBER_KEYBOARD_LAYOUT, "")
        val symbolsPanelLayout = string(SYMBOLS_PANEL_LAYOUT, "")

        /** [panel]'s layout of the user's ([numberKeyboardLayout], [symbolsPanelLayout]). */
        fun panelLayout(panel: PanelLayouts.Panel) = when (panel) {
            PanelLayouts.Panel.NUMBER -> numberKeyboardLayout
            PanelLayouts.Panel.SYMBOLS -> symbolsPanelLayout
        }

        /** Each panel's id as set ("": the app's). */
        fun panelLayouts(): Map<PanelLayouts.Panel, String> = PanelLayouts.Panel.entries.associateWith { panelLayout(it).getValue() }

        /** The layout of the user's [panel] draws as its file reads now (read by [custom]); null where the app's is drawn. */
        fun drawnPanelLayout(panel: PanelLayouts.Panel, custom: (String) -> CustomChoice? = CustomKeyboards::choice): CustomChoice? =
            panelLayout(panel).getValue().takeIf { it.isNotEmpty() }?.let { id -> PanelLayouts.drawn(panel, runCatching { custom(id) }.getOrNull()) }

        // [slot]'s ([ImKeyboards.SLOTS], ImKeyboards.TABLE) layout of the user's
        private fun layoutPref(slot: String) = when (slot) {
            InputMethodCatalog.PINYIN -> pinyinKeyboardLayout
            InputMethodCatalog.SHUANGPIN -> shuangpinKeyboardLayout
            InputMethodCatalog.ENGLISH -> englishKeyboardLayout
            ImKeyboards.TABLE -> tableKeyboardLayout
            else -> eachTableKeyboardLayout.getValue(slot)
        }

        /**
         * Each input method's keyboard as set, for ImKeyboards to decide the layout from; the layouts of the user's chosen
         * read by [custom] (null: one that does not read), the app's own by default (CustomKeyboards: a file stat each,
         * read again where it changed).
         */
        fun imKeyboards(custom: (String) -> CustomChoice? = CustomKeyboards::choice): ImKeyboards.Chosen {
            val layouts = (ImKeyboards.SLOTS + ImKeyboards.TABLE).associateWith { layoutPref(it).getValue() }.filterValues { it.isNotEmpty() }
            val chosen = ImKeyboards.Chosen(
                pinyinKeyboard.getValue().keyboard,
                shuangpinKeyboard.getValue().keyboard,
                englishKeyboard.getValue().keyboard,
                if (ImKeyboards.TABLE in layouts) ImKeyboard.CUSTOM else ImKeyboard.FULL,
                eachTableKeyboard.mapNotNull { (im, k) -> TableKeyboard.stored(k.getValue())?.let { im to it } }.toMap(),
                layouts,
            )
            val used = layouts.filterKeys { chosen.of(it) == ImKeyboard.CUSTOM }.values.toSet()
            // one that throws as it is read is one that does not read: its base drawn, never the keyboard (and the IME) gone
            return chosen.copy(customs = used.mapNotNull { id -> runCatching { custom(id) }.getOrNull()?.let { id to it } }.toMap())
        }

        /** [im]'s keyboard set to [keyboard], one it offers (ImKeyboards.choices); [layout] the id of the user's layout where it is [ImKeyboard.CUSTOM]. */
        fun setImKeyboard(im: String, keyboard: ImKeyboard, layout: String? = null) {
            if (keyboard == ImKeyboard.CUSTOM) {
                // read before the change: where none is stored yet, the one it replaces stays listed
                val offered = offeredLayouts()
                layoutPref(im).setValue(requireNotNull(layout))
                setOfferedLayouts(offered.with(im, layout))
            }
            when {
                im == InputMethodCatalog.PINYIN -> pinyinKeyboard.setValue(PinyinKeyboard.of(keyboard))
                im == InputMethodCatalog.SHUANGPIN -> shuangpinKeyboard.setValue(ShuangpinKeyboard.of(keyboard))
                im == InputMethodCatalog.ENGLISH -> englishKeyboard.setValue(EnglishKeyboard.of(keyboard))
                InputMethodCatalog.hasTableKeys(im) -> eachTableKeyboard.getValue(im).setValue(TableKeyboard.of(keyboard).name)
            }
        }

        /** Shown on the English page (InputMethodSettings), not here: English's alone. */
        val englishAutoCaps = bool(ENGLISH_AUTO_CAPS, true)

        /**
         * Shown on the page of what every input method shares (InputMethodSettings.SHARED), one list
         * for what a finger drawn across the keys does ([KeyDrawing], GlideInput): a word glided across
         * its keys in every input method that glides (InputMethodCatalog.glides), a stroke or tone drawn
         * while Chinese is typed that filters its candidates (笔画/声调筛选, InputMethodCatalog.filtersByStrokes),
         * or nothing. Off till chosen: a fast tap may glide. 0.5's two switches move over ([dropRetired]);
         * 0.6.0's 键盘手写 is the toolbar's 手写 now ([migrateKeyHandwriting]).
         */
        val keyDrawing = stringLike(KEY_DRAWING, ManagedPreference.enumCodec<KeyDrawing>(), KeyDrawing.Off)

        /** Shown under it while 笔画筛选 is chosen: how far a stroke drawn goes before it is no tap ([StrokeLift]). */
        val strokeLift = stringLike(STROKE_LIFT, ManagedPreference.enumCodec<StrokeLift>(), StrokeLift.Medium)

        /** Shown under it while 笔画筛选 is chosen: a key with a swipe down of a command or text never starts a stroke. */
        val strokePlainKeys = bool(STROKE_PLAIN_KEYS, false)

        /** Shown on the shared page too: every input method types a bracket or a quote. */
        val autoPairs = bool(AUTO_PAIRS, true)

        /** Shown on the shared page: Return sends in a chat whose Return types a new line (RustEditing.returnSends). */
        val enterSends = bool(ENTER_SENDS, false)

        /** Shown on the shared page: what a second tap of the space soon after the first types in Chinese ([DoubleSpaceText]). */
        val doubleSpace = stringLike(DOUBLE_SPACE, ManagedPreference.enumCodec<DoubleSpaceText>(), DoubleSpaceText.Off)

        /**
         * 「通用输入 → 网址和邮箱」's (AddressSettingsFragment): the bar's suggestions' two lists, one entry a
         * line ([AddressLists.serialize]), and whether the email addresses typed are remembered.
         */
        val emailSuffixes = string("address_email_suffixes", AddressLists.serialize(AddressLists.DEFAULT_EMAIL))
        val urlSuffixes = string("address_url_suffixes", AddressLists.serialize(AddressLists.DEFAULT_URL))
        val rememberAddresses = bool("address_remember", true)

        /** Shown on the shared page (InputMethodSettings, under 在键上划): how long the pen stays up before a character written on the keys is done. */
        val handwritingPause = stringLike(HANDWRITING_PAUSE, ManagedPreference.enumCodec<HandwritingPause>(), HandwritingPause.Medium)

        val keyboardHeightPercent: ManagedPreference.PInt
        val keyboardHeightPercentLandscape: ManagedPreference.PInt

        init {
            val (primary, secondary) = hidden {
                twinInt(
                    R.string.keyboard_height,
                    R.string.portrait,
                    "keyboard_height_percent",
                    30,
                    R.string.landscape,
                    "keyboard_height_percent_landscape",
                    49,
                    10,
                    90,
                    "%"
                )
            }
            keyboardHeightPercent = primary
            keyboardHeightPercentLandscape = secondary
        }

        val keyboardSidePadding: ManagedPreference.PInt
        val keyboardSidePaddingLandscape: ManagedPreference.PInt

        init {
            val (primary, secondary) = hidden {
                twinInt(
                    R.string.keyboard_side_padding,
                    R.string.portrait,
                    "keyboard_side_padding",
                    0,
                    R.string.landscape,
                    "keyboard_side_padding_landscape",
                    0,
                    0,
                    300,
                    "dp"
                )
            }
            keyboardSidePadding = primary
            keyboardSidePaddingLandscape = secondary
        }

        val keyboardBottomPadding: ManagedPreference.PInt
        val keyboardBottomPaddingLandscape: ManagedPreference.PInt

        init {
            val (primary, secondary) = hidden {
                twinInt(
                    R.string.keyboard_bottom_padding,
                    R.string.portrait,
                    "keyboard_bottom_padding",
                    0,
                    R.string.landscape,
                    "keyboard_bottom_padding_landscape",
                    0,
                    0,
                    100,
                    "dp"
                )
            }
            keyboardBottomPadding = primary
            keyboardBottomPaddingLandscape = secondary
        }

        // 1: docked, no room is left for the navigation bar (键盘底部边距 贴底), for ROMs that hide
        // the gesture line yet still report its insets, leaving a blank strip under the keys. The paddings are then the
        // user's distance from the screen's edge (自己调)
        val keyboardBottomFlush = hidden {
            int(R.string.keyboard_bottom_padding, "keyboard_bottom_flush", 0, 0, 1)
        }

        // 自己调 kept with one slider not moved: that way up stays this far over the navigation bar, as it was, whatever the bar
        // turns out to be there; its padding is then only a guess, for versions without these. -1: from the edge
        val keyboardBottomOver = hidden {
            int(R.string.keyboard_bottom_padding, "keyboard_bottom_over", -1, -1, 100)
        }
        val keyboardBottomOverLandscape = hidden {
            int(R.string.keyboard_bottom_padding, "keyboard_bottom_over_landscape", -1, -1, 100)
        }

        /** 贴底 or 自己调 chosen ([keyboardBottomFlush]). */
        val bottomFlush: Boolean get() = keyboardBottomFlush.getValue() == 1

        // 跟随主题 of each of the three (060-render-p3 T5): the theme's size where it gives one, else
        // the numbers above, which 跟随主题 puts back to their defaults. The default, for 0.6.0's own;
        // an upgrade's are ThemePrefs.migrateSizeFollow's (a size set kept, not following)
        val keyboardHeightFollowTheme = hidden {
            switch(R.string.follow_theme, "keyboard_height_follow_theme", true)
        }
        val keyboardSidePaddingFollowTheme = hidden {
            switch(R.string.follow_theme, "keyboard_side_padding_follow_theme", true)
        }
        val keyboardBottomPaddingFollowTheme = hidden {
            switch(R.string.follow_theme, "keyboard_bottom_padding_follow_theme", true)
        }

        init {
            section(R.string.section_sound_and_vibration)
        }

        val hapticOnKeyPress =
            enumList(
                R.string.button_haptic_feedback,
                "haptic_on_keypress",
                InputFeedbackMode.FollowingSystem
            )

        val buttonPressVibrationMilliseconds: ManagedPreference.PInt
        val buttonLongPressVibrationMilliseconds: ManagedPreference.PInt

        init {
            val (primary, secondary) = hidden {
                twinInt(
                    R.string.button_vibration_milliseconds,
                    R.string.button_press,
                    "button_vibration_press_milliseconds",
                    0,
                    R.string.button_long_press,
                    "button_vibration_long_press_milliseconds",
                    0,
                    0,
                    100,
                    "ms",
                    defaultLabel = R.string.system_default,
                    enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "button_vibration_press_milliseconds"),
                )
            }
            buttonPressVibrationMilliseconds = primary
            buttonLongPressVibrationMilliseconds = secondary
        }

        val buttonPressVibrationAmplitude: ManagedPreference.PInt
        val buttonLongPressVibrationAmplitude: ManagedPreference.PInt

        init {
            val (primary, secondary) = hidden {
                twinInt(
                    R.string.button_vibration_amplitude,
                    R.string.button_press,
                    "button_vibration_press_amplitude",
                    0,
                    R.string.button_long_press,
                    "button_vibration_long_press_amplitude",
                    0,
                    0,
                    255,
                    defaultLabel = R.string.system_default,
                    enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "button_vibration_press_amplitude"),
                )
            }
            buttonPressVibrationAmplitude = primary
            buttonLongPressVibrationAmplitude = secondary
            // how long and how hard together: a felt strength, not milliseconds and an amplitude
            levels(
                R.string.vibration_strength, "vibration_strength_level",
                listOf(
                    buttonPressVibrationMilliseconds, buttonLongPressVibrationMilliseconds,
                    buttonPressVibrationAmplitude, buttonLongPressVibrationAmplitude,
                ).map { it.key to it.defaultValue },
                listOf(
                    Level(R.string.system_default, 0, 0, 0, 0),
                    Level(R.string.level_light, 10, 20, 60, 90),
                    Level(R.string.level_medium, 20, 30, 128, 160),
                    Level(R.string.level_strong, 35, 45, 220, 255),
                ),
                enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "vibration_strength_level"),
            )
        }

        val soundOnKeyPress = enumList(
            R.string.button_sound,
            "sound_on_keypress",
            InputFeedbackMode.FollowingSystem
        )
        // 按键音音色 (060-theme-sounds-icons §1.4): which sound, apart from whether one plays; the theme's
        // where it has one, so a theme without sounds sounds as before
        val keySoundSource = enumList(
            R.string.key_sound_source,
            "key_sound_source",
            KeySoundSource.FollowTheme,
            enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "key_sound_source"),
        )
        // a slider (owner, 2026-11-11): 0 the system's volume, shown 系统默认; a sound plays as it is let go
        val soundOnKeyPressVolume = int(
            R.string.button_sound_volume,
            "button_sound_volume",
            0,
            0,
            100,
            "%",
            defaultLabel = R.string.system_default,
            preview = { InputFeedbacks.previewSound(it) },
            enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "button_sound_volume"),
        )
    }

    inner class Candidates :
        ManagedPreferenceCategory(R.string.candidates_window, sharedPreferences) {
        val mode = enumList(
            R.string.show_candidates_window,
            "show_candidates_window",
            FloatingCandidatesMode.InputDevice
        )

        // the hardware keyboard's other settings are here: this is its page
        val switchShortcuts = switch(
            R.string.hardware_switch_shortcuts, "hardware_switch_shortcuts", true, R.string.hardware_switch_shortcuts_summary
        )

        val orientation = enumList(
            R.string.candidates_orientation,
            "candidates_window_orientation",
            FloatingCandidatesOrientation.Automatic
        )

        val fontSize =
            int(R.string.candidates_font_size, "candidates_window_font_size", 20, 4, 64, "sp")
    }

    inner class Clipboard : ManagedPreferenceCategory(R.string.clipboard, sharedPreferences) {
        val clipboardListening = switch(R.string.clipboard_listening, "clipboard_enable", true)
        /** [CLIPBOARD_UNLIMITED] for 「无上限」, 0 keeping none. */
        val clipboardHistoryLimit = int(
            R.string.clipboard_limit,
            "clipboard_limit",
            10,
            special = ManagedPreferenceUi.EditTextInt.Special(
                CLIPBOARD_UNLIMITED, R.string.clipboard_unlimited, R.string.clipboard_unlimited_summary
            ),
            enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "clipboard_limit"),
        )
        val clipboardMoveUsedFirst = switch(
            R.string.clipboard_move_used_first,
            "clipboard_move_used_first",
            true,
            R.string.clipboard_move_used_first_summary,
            enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "clipboard_move_used_first"),
        )
        val clipboardSuggestion = switch(
            R.string.clipboard_suggestion, "clipboard_suggestion", true,
            enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "clipboard_suggestion"),
        )
        // not tied to the history: they rule the favourites too, which stay usable with it off
        val clipboardReturnAfterPaste = switch(
            R.string.clipboard_return_after_paste, "clipboard_return_after_paste", true
        )
        val clipboardMaskSensitive = switch(
            R.string.clipboard_mask_sensitive, "clipboard_mask_sensitive", true
        )
        val clipboardClearUrls = switch(
            R.string.clipboard_clear_urls,
            "clipboard_clear_urls",
            true,
            R.string.clipboard_clear_urls_summary,
            enableUiOn = SettingConditions.enabled(this@AppPrefs::valueOf, "clipboard_clear_urls"),
        )
    }

    inner class Symbols : ManagedPreferenceCategory(R.string.emoji_and_symbols, sharedPreferences) {
        val defaultEmojiSkinTone = enumList(
            R.string.default_emoji_skin_tone,
            "default_emoji_skin_tone",
            EmojiModifier.SkinTone.Default,
        )
    }

    private val providers = mutableListOf<ManagedPreferenceProvider>()

    /** [key]'s value as stored or its default, in whichever provider (ThemePrefs too, once registered); null for none. */
    fun valueOf(key: String): Any? = providers.firstNotNullOfOrNull { it.managedPreferences[key] }?.getValue()

    /**
     * Waits for the settings written so far to be on disk: a setting's write (apply) is written later on another thread,
     * and a commit, even of nothing, is written after them. Not on the main thread. For what copies the settings' files
     * over (a restore) after a write of another thread (R26 F8423).
     */
    fun awaitWritten() {
        store().edit(commit = true) {}
    }

    fun <T : ManagedPreferenceProvider> registerProvider(
        providerF: (SharedPreferences) -> T
    ): T {
        val provider = providerF(sharedPreferences)
        providers.add(provider)
        return provider
    }

    private fun <T : ManagedPreferenceProvider> T.register() = this.apply {
        registerProvider { this }
    }

    val internal = Internal().register()
    val keyboard = Keyboard().register()
    val candidates = Candidates().register()
    val clipboard = Clipboard().register()
    val symbols = Symbols().register()
    val advanced = Advanced().register()

    @Keep
    private val onSharedPreferenceChangeListener =
        SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
            if (key == null) return@OnSharedPreferenceChangeListener
            providers.forEach {
                it.fireChange(key)
            }
        }

    // what a direct boot reads, but the keys' long press lists ([syncToDeviceEncryptedStorage])
    private val readLocked by lazy {
        val internals = listOf(
            internal.verboseLog,
            internal.editorInfoInspector,
            // every key's swipe: a password may be typed with it before the first unlock (its long press apart)
            internal.keySwipes,
            internal.twoFingerGestures,
            // the bar is there before the first unlock too
            internal.toolbarButtons,
            internal.toolbarExpandButton,
            internal.toolbarEvenSpacing,
            // the nine keys' and the number pad's column, there before the first unlock too
            internal.scrollLists,
            // the pet stands there before the first unlock too
            internal.petActions,
            internal.petSpots,
            advanced.disableAnimation,
            advanced.keyboardMotion,
        )
        internals.associateBy { it.key } + listOf(keyboard, candidates, clipboard).flatMap { it.managedPreferences.entries }.associate { it.key to it.value }
    }

    @Keep
    private val changedUnlocked = ManagedPreferenceProvider.OnChangeListener { key ->
        val changed = readLocked[key] ?: return@OnChangeListener
        PreferenceManager.getDefaultSharedPreferences(appContext.createDeviceProtectedStorageContext()).edit { changed.putValueTo(this) }
    }

    /**
     * Unlocked: the device-protected copies kept as the settings change, for a restart before the next unlock: the
     * keyboard changes some (its own choice, the bar's buttons, a column's list, a pet's place) with no settings page
     * stopping after to sync.
     */
    fun followKeyboardEditsInDeviceEncryptedStorage() {
        listOf(internal, advanced, keyboard, candidates, clipboard).forEach { it.registerOnChangeListener(changedUnlocked) }
    }

    fun syncToDeviceEncryptedStorage() {
        val ctx = appContext.createDeviceProtectedStorageContext()
        val sp = PreferenceManager.getDefaultSharedPreferences(ctx)
        sp.edit {
            readLocked.values.forEach { it.putValueTo(this@edit) }
            // every key's long press as stored, never the `@2` the setting reads where none is, which would hide the old
            // ones there for good. None stored (a 0.5 or beta backup imported, or 撤销 putting that back, not migrated till
            // the next start): the three old ones copied as they are, so a direct boot migrates them in memory
            // (KeyListsCache) as this side does, never left with neither (an earlier sync dropped the old ones there).
            // Stored: the old ones dropped there (060-s6-review L5: no direct boot reads them past that). Not synced at a
            // backup's import, whose settings file is copied over AppPrefs' (UserDataManager): migrated and synced at the start after
            val lists = storedKeyLists()
            if (lists == null) {
                remove(KEY_LISTS)
                listOf(POPUP_OVERRIDES, KEY_POPUPS, T9_SYMBOLS).forEach { key ->
                    // one this side has not: the copy's own kept (it is all a direct boot has)
                    storedOldLongPress(key)?.let { putString(key, it) }
                }
            } else {
                putString(KEY_LISTS, lists)
                listOf(POPUP_OVERRIDES, KEY_POPUPS, T9_SYMBOLS).forEach(::remove)
            }
        }
    }

    /**
     * The settings no version reads any more removed, as a 0.4 install or a backup of one has them,
     * and 标点位置 stored where 快捷键图标位置 is moved ([settleMarkPositions]): at every start, a
     * backup restored (an import) being read at the next.
     */
    fun dropRetired() {
        // gone with the old drawing (060-render-p2 S8): 0.6's betas' switch of the redraw, vivo's touch routing to
        // the key views (the scene's keys always take their touches so), and 扩大按键触摸区 (the engine always
        // gives a key its cell to the edge); voice_polish, the voice's 整理 switch, gone with it always on; and
        // last_candidate_reading, the 注音 style 0.6.0's handwriting pad's 注 key turned back on, gone with the pad;
        // calculation_replaces_sum, gone with the bar offering both of a sum's results; a stored one, of any type, read
        // by nothing
        val stale = RETIRED.filter(sharedPreferences::contains)
        if (stale.isNotEmpty()) sharedPreferences.edit { stale.forEach(::remove) }
        migrateSwipe()
        migrateSwipeSlots()
        migrateKeyDrawing()
        migrateKeyHandwriting()
        offerHandwriting()
        settleMarkPositions()
        migrateKeyLists()
        // after: a new install's key_lists is written by the migration, and the mark must be in it
        RustKeySettings.KeyCopy.entries.forEach(::copyOnce)
        keyboard.migrateOfferedLayouts()
        moveLayoutGestures()
    }

    /** `key_lists` and `key_swipes` where [moveLayoutGestures] is still to do, else null. */
    fun unmovedGestures(): Pair<String, String>? {
        val lists = storedKeyLists() ?: return null
        val swipes = runCatching { sharedPreferences.getString(KEY_SWIPES, "") }.getOrNull() ?: return null
        return (lists to swipes).takeIf { RustKeySettings.layoutGesturesDone(lists, swipes) == false }
    }

    /** What 0.8.0 took from the user's layouts' files held and swiped, made the user's settings once; both texts in one write, so a kill loses none. */
    fun moveLayoutGestures() {
        val (lists, swipes) = unmovedGestures() ?: return
        val used = keyboard.imKeyboards().layouts.values + PanelLayouts.Panel.entries.map { keyboard.panelLayout(it).getValue() }
        // one not read for now: tried again at the next start
        val texts = CustomLayouts.texts(used.toSet()) ?: return
        val (movedLists, movedSwipes) = RustKeySettings.layoutGestures(lists, swipes, texts) ?: return
        sharedPreferences.edit { putString(KEY_LISTS, movedLists).putString(KEY_SWIPES, movedSwipes) }
    }

    /** `key_lists` as stored, null where it is not (or is another type): read so, nothing written back. */
    fun storedKeyLists(): String? = runCatching { sharedPreferences.getString(KEY_LISTS, null) }.getOrNull()

    /** `key_lists` [text] as stored, or removed where null (not stored yet: migrated at the next start, read from the old ones till then). */
    fun setStoredKeyLists(text: String?) = sharedPreferences.edit { if (text == null) remove(KEY_LISTS) else putString(KEY_LISTS, text) }

    /** An old long press as stored, null where it is not (or is another type): read so, nothing written back. */
    fun storedOldLongPress(key: String): String? = runCatching { sharedPreferences.getString(key, null) }.getOrNull()

    /**
     * 0.5's long presses ([POPUP_OVERRIDES], [T9_SYMBOLS]; beta2's [KEY_POPUPS] no longer read) as [Internal.keyLists]
     * (060-keys-unify §4.3), through `@1` to `@2` (060-row-unlock §5, its rows by the user's 按键字母):
     * run while it is neither `@2` nor later (never stored, a 0.5 or beta backup restored), once. A stored `@1` (a beta's) is not
     * kept: rebuilt from 0.5's as if none were stored. A later version's (`@4`) left as it is. The old ones kept as
     * they are, for a downgrade (§4.4).
     */
    private fun migrateKeyLists() {
        val sp = sharedPreferences
        // stored as another type (a bad backup): read as unset, never a crash at every start
        fun storedString(key: String) = runCatching { sp.getString(key, null) }.getOrNull()
        if (!KeyLists.needsMigration(storedKeyLists())) return
        // not migrated: as they are till a start that can
        val moved = KeyListsCache.migrated(KeyListsCache.Old(storedString(POPUP_OVERRIDES), storedString(T9_SYMBOLS)), storedString(T9_LETTERS)) ?: return
        moved.lost.forEach { Timber.i("long press not kept: %s", it) }
        sp.edit { putString(KEY_LISTS, moved.text) }
    }

    private fun copyOnce(copy: RustKeySettings.KeyCopy) {
        val swipes = runCatching { sharedPreferences.getString(KEY_SWIPES, null) }.getOrNull()
        val (lists, slots) = runCatching { RustKeySettings.copied(copy, storedKeyLists(), swipes) }
            .onFailure { Timber.w(it, "a renamed key's settings not copied") }.getOrNull() ?: return
        if (lists == null && slots == null) return
        sharedPreferences.edit {
            lists?.let { putString(KEY_LISTS, it) }
            // none stored: 0.5's swipes wait for a start that can migrate them, and one stored would drop them there
            slots?.takeIf { sharedPreferences.contains(KEY_SWIPES) }?.let { putString(KEY_SWIPES, it) }
        }
    }

    /**
     * 上滑图标位置 stored in 下滑图标位置's place, which the settings page never stores (an import, a
     * backup), stored as the keyboard reads it ([KeyMarks.settled]): 滑动图标位置's page shows where it is drawn.
     */
    private fun settleMarkPositions() {
        val up = keyboard.swipeUpPosition.getValue()
        val settled = settledUp(up, keyboard.swipeDownPosition.getValue())
        if (settled != up) keyboard.swipeUpPosition.setValue(settled)
    }

    /**
     * 0.5's 滑动 ([SWIPE_LAYERS]), the shortcuts set (`key_shortcuts`), 标点位置 and 快捷键图标位置 as
     * 0.6's slots, 上滑 and 下滑 and their places: what a swipe did on every key it
     * does after. Run while any of the old ones is stored (a 0.5 backup restored too) or the slots never
     * were; the old ones removed. 滑动 never set: 0.5's default on an upgrade ([PID] stored: a start ran
     * before), the new one on a new install, stored without the library: at the next start it would pass for an upgrade.
     */
    private fun migrateSwipeSlots() {
        val sp = sharedPreferences
        val old = OLD_SWIPE.any(sp::contains)
        if (!old && sp.contains(KEY_SWIPES)) return
        if (!old && !sp.contains(PID)) {
            sp.edit { putString(KEY_SWIPES, SwipeSlots.Default.serialize()) }
            return
        }
        // each read as unset where it is stored as another type (a bad backup): never a crash at every start
        fun storedString(key: String) = runCatching { sp.getString(key, null) }.getOrNull()
        fun storedPosition(key: String, default: KeyMarkPosition) =
            storedString(key)?.let { v -> KeyMarkPosition.entries.firstOrNull { it.name == v } }?.at ?: default.at
        val layers = storedString(SWIPE_LAYERS)?.let { v -> SwipeLayersChoice.entries.firstOrNull { it.name == v } }?.layers
        // the library not loaded, or its code panicked: the old ones wait for a start that can
        val moved = runCatching {
            RustKeySettings.swipes(
                layers,
                upgraded = sp.contains(PID),
                shortcuts = storedString(KEY_SHORTCUTS).orEmpty(),
                symbolAt = storedPosition(PUNCTUATION_POSITION, KeyMarkPosition.TopRight),
                shortcutAt = storedPosition(SHORTCUT_MARK_POSITION, KeyMarkPosition.TopLeft),
            )
        }.onFailure { Timber.e(it, "the old swipes not migrated") }.getOrNull() ?: return
        // a 0.6 setting already there (set, then a 0.5 backup's old ones merged in by hand) is the user's newer
        val keep = sp.contains(KEY_SWIPES)
        sp.edit {
            if (!keep) {
                putString(KEY_SWIPES, moved.slots)
                // one stored was set while the old ones waited: the user's newer
                if (!moved.up && !sp.contains(SWIPE_UP)) putBoolean(SWIPE_UP, false)
                if (!moved.down && !sp.contains(SWIPE_DOWN)) putBoolean(SWIPE_DOWN, false)
                if (moved.upAt != KeyMarks.At.TopRight && !sp.contains(SWIPE_UP_POSITION)) putString(SWIPE_UP_POSITION, KeyMarkPosition.of(moved.upAt).name)
                if (moved.downAt != KeyMarks.At.TopLeft && !sp.contains(SWIPE_DOWN_POSITION)) putString(SWIPE_DOWN_POSITION, KeyMarkPosition.of(moved.downAt).name)
            }
            OLD_SWIPE.forEach(::remove)
        }
    }

    /**
     * 0.5's 划动输入标点符号及数字 as 滑动 ([SwipeLayers.fromLegacy]): the symbol the way it was, the
     * shortcuts the other, off both off. A 滑动 set already is kept, the old one dropped all the same.
     */
    private fun migrateSwipe() {
        if (!sharedPreferences.contains(SWIPE_SYMBOL_BEHAVIOR)) return
        // stored as another type (a bad backup, edited by hand): read as unset, never a crash at every start
        val legacy = runCatching { sharedPreferences.getString(SWIPE_SYMBOL_BEHAVIOR, null) }.getOrNull()
        sharedPreferences.edit {
            if (!sharedPreferences.contains(SWIPE_LAYERS)) {
                putString(SWIPE_LAYERS, SwipeLayersChoice.of(SwipeLayers.fromLegacy(legacy)).name)
            }
            remove(SWIPE_SYMBOL_BEHAVIOR)
        }
    }

    /**
     * 0.5's two switches 滑行输入 and 笔画筛选 as 在键上划: glide if it was on, else the stroke filter if
     * that was, else off. Both on (the page never stored that: a backup, edited by hand) reads as glide, the
     * older and wider of the two. One set already is kept, the old two dropped all the same.
     */
    private fun migrateKeyDrawing() {
        if (!sharedPreferences.contains(GLIDE_TYPING) && !sharedPreferences.contains(STROKE_FILTER)) return
        // stored as another type: read as off, never a crash at every start
        fun on(key: String) = runCatching { sharedPreferences.getBoolean(key, false) }.getOrDefault(false)
        sharedPreferences.edit {
            if (!sharedPreferences.contains(KEY_DRAWING)) {
                val drawing = when {
                    on(GLIDE_TYPING) -> KeyDrawing.Glide
                    on(STROKE_FILTER) -> KeyDrawing.StrokeFilter
                    else -> KeyDrawing.Off
                }
                putString(KEY_DRAWING, drawing.name)
            }
            remove(GLIDE_TYPING)
            remove(STROKE_FILTER)
        }
    }

    /**
     * 0.6.0's 在键上划 = 键盘手写 as 关, the toolbar's 手写 pinned for it (061-handwriting-toolbar §6.2): not turned
     * on, as one that wrote on the keys only now and then would find the letters not typing. The stored name is
     * read as it is, not through [KeyDrawing], which no longer has it. Told once ([Internal.keyHandwritingUnseen]).
     */
    private fun migrateKeyHandwriting() {
        val stored = runCatching { sharedPreferences.getString(KEY_DRAWING, null) }.getOrNull()
        if (stored != OLD_KEY_HANDWRITING) return
        sharedPreferences.edit {
            putString(KEY_DRAWING, KeyDrawing.Off.name)
            putBoolean(internal.keyHandwritingUnseen.key, true)
        }
        pinHandwriting()
    }

    /**
     * The toolbar's 手写 shown first at the bar's right, where the user arranged the bar ([Internal.toolbarButtons]
     * stored); one never arranged has it so already (the crate's default).
     */
    fun pinHandwriting() {
        val stored = internal.toolbarButtons.getValue()
        if (stored.isEmpty()) return
        // the library's code panicked: left as it is rather than a crash at every start
        runCatching { RustBarRules.withHandwritingPinned(stored) }.onSuccess(internal.toolbarButtons::setValue)
    }

    /**
     * The toolbar's 手写 shown at the bar's right after 表情 where the user arranged the bar before it was there to
     * choose (RustBarRules.handwritingNeverOffered): at every start, a 0.6.0 backup restored too; one the user took
     * off since is left so.
     */
    private fun offerHandwriting() {
        val stored = internal.toolbarButtons.getValue()
        val firstLook = !internal.toolbarHandwritingLooked.getValue()
        // the list's own answer: asking would load the library on the main thread at every start
        val answered = stored.isEmpty() || (!firstLook && stored.split(',').any { it.removePrefix(HIDDEN_BUTTON) == ToolbarButton.Handwriting.key })
        if (!answered) {
            // unanswered (no library, or its code panicked), the first look is kept for a start that has it
            val offered = runCatching {
                RustBarRules.handwritingNeverOffered(stored, firstLook)?.let { never -> if (never) RustBarRules.withHandwritingOffered(stored) else stored }
            }.onFailure { Timber.w(it, "handwriting not offered on the toolbar") }.getOrNull() ?: return
            if (offered != stored) internal.toolbarButtons.setValue(offered)
        }
        if (firstLook) internal.toolbarHandwritingLooked.setValue(true)
    }

    /**
     * At the start after an import of the user's data: the punctuation mark it brings is the backup's, saying nothing of
     * this phone's data; cleared, the table a restore could not delete is tried again (HostConfigDir.resetPunctuationOnce).
     */
    fun afterImport() {
        // on disk before the import's marker goes
        sharedPreferences.edit(commit = true) { putBoolean(internal.punctuationReset061.key, false) }
        Timber.i("punctuation mark cleared after an import")
    }

    companion object {
        private var instance: AppPrefs? = null

        // keys an input method's page names its rows by (InputMethodSettings); the others are only this file's
        const val T9_MULTI_TAP = "t9_multi_tap"
        const val T9_ENGLISH_TYPING = "t9_english_typing"
        const val PINYIN_KEYBOARD = "pinyin_keyboard"

        const val SHUANGPIN_KEYBOARD = "shuangpin_keyboard"
        const val ENGLISH_KEYBOARD = "english_keyboard"
        const val PINYIN_KEYBOARD_LAYOUT = "pinyin_keyboard_layout"
        const val SHUANGPIN_KEYBOARD_LAYOUT = "shuangpin_keyboard_layout"
        const val ENGLISH_KEYBOARD_LAYOUT = "english_keyboard_layout"
        const val TABLE_KEYBOARD_LAYOUT = "table_keyboard_layout"
        private val TABLE_KEYBOARDS = listOf("wubi_keyboard", "cangjie_keyboard", "ziranma_keyboard", "erbi_keyboard", "wubipinyin_keyboard")
        const val NUMBER_KEYBOARD_LAYOUT = "number_keyboard_layout"
        const val SYMBOLS_PANEL_LAYOUT = "symbols_panel_layout"
        const val KEYBOARD_LAYOUTS_OFFERED = "keyboard_layouts_offered"

        // expandedFilterKind's values, the settings schema's
        const val FILTER_TONE = "Tone"
        const val FILTER_STROKE = "Stroke"

        // 0.4's: English on the nine keys while 九键's 中/英 had brought it there, gone with the key (I1)
        private const val ENGLISH_ON_NINE_KEYS = "english_on_nine_keys"
        private val RETIRED = listOf(
            ENGLISH_ON_NINE_KEYS, "canvas_keyboard", "vivo_keypress_workaround", "expand_keypress_area", "voice_polish", "last_candidate_reading",
            "rust_engine", "rust_engine_off_by_panics", "stroke_page_hint_shown", "swipe_guard_hint_shown",
            "calculation_replaces_sum",
        )

        // before an unticked button's name in [Internal.toolbarButtons]
        private const val HIDDEN_BUTTON = "-"

        // 0.5's swipe setting, and 0.5.1's that took its place
        private const val SWIPE_SYMBOL_BEHAVIOR = "swipe_symbol_behavior"
        const val SWIPE_LAYERS = "swipe_layers"

        // 0.6's swipe slots (060-swipe-slots), and the 0.5 settings they took the place of
        const val KEY_SWIPES = "key_swipes"
        const val TWO_FINGER_GESTURES = "on;up=none;down=panel;left=filter_kind;right=filter_kind"
        const val SWIPE_UP = "swipe_up"
        const val SWIPE_DOWN = "swipe_down"
        const val SWIPE_GUARD_TYPING = "swipe_guard_typing"
        const val SWIPE_UP_POSITION = "swipe_up_position"
        const val SWIPE_DOWN_POSITION = "swipe_down_position"
        const val SWIPE_LEFT = "swipe_left"
        const val SWIPE_RIGHT = "swipe_right"
        const val SWIPE_LEFT_POSITION = "swipe_left_position"
        const val SWIPE_RIGHT_POSITION = "swipe_right_position"

        // rows of the eight above, stored nowhere themselves
        const val SWIPE_WAYS = "swipe_ways"
        const val SWIPE_MARK_PLACES = "swipe_mark_places"
        private const val KEY_SHORTCUTS = "key_shortcuts"
        private const val PUNCTUATION_POSITION = "punctuation_position"
        private const val SHORTCUT_MARK_POSITION = "shortcut_mark_position"
        private val OLD_SWIPE = listOf(SWIPE_LAYERS, KEY_SHORTCUTS, PUNCTUATION_POSITION, SHORTCUT_MARK_POSITION)
        private const val PID = "pid"

        // 0.6's long presses of every key (060-keys-unify), and 0.5's and the betas' they are made of
        const val KEY_LISTS = "key_lists"
        const val SCROLL_LISTS = "scroll_lists"
        const val PET_ACTIONS = "pet_actions"
        const val PET_SPOTS = "pet_spots"
        const val POPUP_OVERRIDES = "popup_overrides"
        const val KEY_POPUPS = "key_popups"
        const val T9_SYMBOLS = "t9_symbols"

        /** 九键's letters as the user set them (按键字母): what `@1`'s rows upgrade by. */
        const val T9_LETTERS = "t9_letters"

        const val ENGLISH_AUTO_CAPS = "english_auto_caps"
        // 0.5's two switches, and 0.6's one list that took their place
        private const val GLIDE_TYPING = "glide_typing"
        private const val STROKE_FILTER = "stroke_filter"
        const val KEY_DRAWING = "key_drawing"
        const val STROKE_LIFT = "stroke_lift"
        const val STROKE_PLAIN_KEYS = "stroke_plain_keys"

        // 0.6.0's 在键上划 = 键盘手写, now the toolbar's 手写 (migrateKeyHandwriting)
        private const val OLD_KEY_HANDWRITING = "Handwriting"

        const val AUTO_PAIRS = "auto_pairs"
        const val ENTER_SENDS = "enter_sends"
        const val DOUBLE_SPACE = "double_space"
        const val HANDWRITING_PAUSE = "handwriting_pause"

        /**
         * MUST call before use
         */
        fun init(sharedPreferences: SharedPreferences) {
            if (instance != null)
                return
            instance = AppPrefs(sharedPreferences)
            sharedPreferences.registerOnSharedPreferenceChangeListener(getInstance().onSharedPreferenceChangeListener)
        }

        /**
         * Fails with an explanation rather than a bare NPE.
         *
         * Many classes read a preference in their initialiser, so a test that touches one of
         * them transitively blows up here. The message says what to do: `AppPrefs.init()` with
         * a `SharedPreferences` -- a relaxed mock is enough, nothing reads a real stored value.
         */
        fun getInstance(): AppPrefs = instance
            ?: error(
                "AppPrefs has not been initialised. FcitxApplication.onCreate does this on " +
                        "device; a unit test must call AppPrefs.init(sharedPreferences) itself."
            )
    }
}

/** Pinyin's on-screen keyboard ([ImKeyboard]): the full one, the 18 keys, the 14 keys (拼音双键), the nine keys. Kept by name: never rename one. */
enum class PinyinKeyboard(override val stringRes: Int, val keyboard: ImKeyboard) : ManagedPreferenceEnum {
    Full(R.string.pinyin_keyboard_full, ImKeyboard.FULL),
    Keys18(R.string.keyboard_18, ImKeyboard.KEYS18),
    Keys14(R.string.pinyin_keyboard_14, ImKeyboard.KEYS14),
    NineKeys(R.string.keyboard_nine, ImKeyboard.NINE_KEYS),
    ZhuyinNine(R.string.keyboard_zhuyin_nine, ImKeyboard.ZHUYIN_NINE),
    ZhuyinFull(R.string.keyboard_zhuyin_full, ImKeyboard.ZHUYIN_FULL),

    // a layout of the user's: which one, pinyinKeyboardLayout (061-custom-layout §5.2)
    Custom(R.string.keyboard_custom, ImKeyboard.CUSTOM);

    companion object {
        fun of(keyboard: ImKeyboard) = entries.first { it.keyboard == keyboard }
    }
}

/** 双拼's on-screen keyboard ([ImKeyboard]): the full one, the 18 keys, the 14 keys, or the nine keys (many more alike). Kept by name: never rename one. */
enum class ShuangpinKeyboard(override val stringRes: Int, val keyboard: ImKeyboard) : ManagedPreferenceEnum {
    Full(R.string.pinyin_keyboard_full, ImKeyboard.FULL),
    Keys18(R.string.keyboard_18, ImKeyboard.KEYS18),
    Keys14(R.string.pinyin_keyboard_14, ImKeyboard.KEYS14),
    NineKeys(R.string.keyboard_nine, ImKeyboard.NINE_KEYS),

    // a layout of the user's: which one, shuangpinKeyboardLayout
    Custom(R.string.keyboard_custom, ImKeyboard.CUSTOM);

    companion object {
        fun of(keyboard: ImKeyboard) = entries.first { it.keyboard == keyboard }
    }
}

/** A 码表's on-screen keyboard ([ImKeyboard]), "" where never chosen. Kept by name: never rename one. */
enum class TableKeyboard(override val stringRes: Int, val keyboard: ImKeyboard) : ManagedPreferenceEnum {
    Full(R.string.pinyin_keyboard_full, ImKeyboard.FULL),
    Keys18(R.string.keyboard_18, ImKeyboard.KEYS18),
    Keys14(R.string.pinyin_keyboard_14, ImKeyboard.KEYS14),
    NineKeys(R.string.keyboard_nine, ImKeyboard.NINE_KEYS),

    // a layout of the user's: which one, eachTableKeyboardLayout
    Custom(R.string.keyboard_custom, ImKeyboard.CUSTOM);

    companion object {
        fun of(keyboard: ImKeyboard) = entries.first { it.keyboard == keyboard }

        /** What is stored; one this version does not know is the full keyboard, null for never chosen. */
        fun stored(name: String): ImKeyboard? = if (name.isEmpty()) null else entries.firstOrNull { it.name == name }?.keyboard ?: ImKeyboard.FULL
    }
}

/** English's on-screen keyboard ([ImKeyboard]): the 26 keys or the nine keys. Kept by name: never rename one. */
enum class EnglishKeyboard(override val stringRes: Int, val keyboard: ImKeyboard) : ManagedPreferenceEnum {
    Full(R.string.pinyin_keyboard_full, ImKeyboard.FULL),
    NineKeys(R.string.keyboard_nine, ImKeyboard.NINE_KEYS),

    // a layout of the user's: which one, englishKeyboardLayout
    Custom(R.string.keyboard_custom, ImKeyboard.CUSTOM);

    companion object {
        fun of(keyboard: ImKeyboard) = entries.first { it.keyboard == keyboard }
    }
}

// where the up mark is drawn with the down one's at [down]: moved off it if it is there (KeyMarks.settled)
private fun settledUp(up: KeyMarkPosition, down: KeyMarkPosition) =
    KeyMarkPosition.of(KeyMarks.settled(up.at, down.at).symbol)
