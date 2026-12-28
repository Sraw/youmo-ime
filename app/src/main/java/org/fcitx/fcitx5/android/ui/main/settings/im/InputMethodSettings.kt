/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.content.Context
import android.widget.ArrayAdapter
import android.widget.ListView
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.preference.ListPreference
import androidx.preference.Preference
import androidx.preference.PreferenceCategory
import androidx.preference.PreferenceGroup
import androidx.preference.PreferenceManager
import androidx.preference.PreferenceScreen
import androidx.preference.SwitchPreferenceCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.core.ThisDevice
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.EnglishKeyboard
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.prefs.SettingConditions
import org.fcitx.fcitx5.android.data.prefs.ShuangpinKeyboard
import org.fcitx.fcitx5.android.data.prefs.TableKeyboard as OnTable
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.host.ModelChoice
import org.fcitx.fcitx5.android.input.handwriting.HandwritingPause
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.DoubleSpaceText
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.KeyboardLabels
import org.fcitx.fcitx5.android.input.keyboard.StrokeLift
import org.fcitx.fcitx5.android.input.keyboard.T9EnglishTyping
import org.fcitx.fcitx5.android.input.keyboard.T9MultiTap
import org.fcitx.fcitx5.android.ui.main.levelText
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.toast

/** A file to pick for [FileImport]; the page's fragment owns the picker. */
typealias ImPick = (FileImport) -> Unit

/** A file the user picks, read by [ImPick]; its summary is set by the page once it knows what is there. */
class FileImport(
    override val key: String,
    @StringRes override val title: Int,
    @StringRes override val summary: Int,
    val shown: (Map<String, String>) -> Boolean = { true },
    override val via: String? = null,
    override val notFor: List<String> = emptyList(),
) : InputMethodSettings.Titled

const val AUX_CODE_IMPORT = "aux_code_import"

private val AUX_CODES = mapOf(
    EngineSettings.AUX_OFF to R.string.aux_code_off,
    EngineSettings.AUX_ZIRANMA to R.string.aux_code_ziranma,
    EngineSettings.AUX_MORAN to R.string.aux_code_moran,
    EngineSettings.AUX_MOQI to R.string.aux_code_moqi,
    EngineSettings.AUX_HEXING to R.string.aux_code_hexing,
    EngineSettings.AUX_HUMA to R.string.aux_code_huma,
    EngineSettings.AUX_WUBI86 to R.string.aux_code_wubi86,
    EngineSettings.AUX_WUBI98 to R.string.aux_code_wubi98,
    EngineSettings.AUX_IMPORTED to R.string.aux_code_imported,
)

/** The schemes the text pack has no table for (all but 自然码 before v5). A test's says. */
@VisibleForTesting
internal var auxCodesLacking: () -> List<String> = PackStore::auxCodesLacking

private val auxCode = InputMethodSettings.Choice(
    EngineSettings.AUX_CODE, R.string.aux_code, AUX_CODES.keys.toList(), R.string.aux_code_summary,
    label = { ctx, v ->
        val name = ctx.getString(AUX_CODES[v] ?: R.string.aux_code_off)
        if (v in auxCodesLacking()) ctx.getString(R.string.aux_code_needs_pack_label, name) else name
    },
    nearest = { v -> if (v in AUX_CODES) v else EngineSettings.AUX_OFF },
    refused = { v -> R.string.aux_code_needs_pack.takeIf { v in auxCodesLacking() } },
    notFor = listOf(InputMethodCatalog.ZHUYIN_NINE, InputMethodCatalog.ZHUYIN),
)

// each filter's own: 首字, 逐字 or 任意字
private val FILTER_WAYS = mapOf(
    EngineSettings.STROKE_HEAD to R.string.filter_way_head,
    EngineSettings.STROKE_PER_CHAR to R.string.filter_way_per_char,
    EngineSettings.STROKE_ANY to R.string.filter_way_any,
)

private fun filterWay(
    key: String, @StringRes title: Int, @StringRes summary: Int, default: String,
    notFor: List<String> = emptyList(), shown: (Map<String, String>) -> Boolean = { true }, via: String? = null,
) = InputMethodSettings.Choice(
    key, title, FILTER_WAYS.keys.toList(), summary,
    label = { ctx, v -> ctx.getString(FILTER_WAYS.getValue(if (v in FILTER_WAYS) v else default)) },
    nearest = { v -> if (v in FILTER_WAYS) v else default },
    notFor = notFor, shown = shown, via = via,
)

private val auxMode = filterWay(
    EngineSettings.AUX_MODE, R.string.aux_mode, R.string.aux_mode_summary, EngineSettings.STROKE_HEAD, auxCode.notFor,
    shown = SettingConditions.shown(EngineSettings.AUX_MODE), via = EngineSettings.AUX_CODE,
)

private fun auxToggle(key: String, @StringRes title: Int, @StringRes summary: Int, notFor: List<String> = emptyList()) = InputMethodSettings.Toggle(
    key, { it.getString(title) }, summary, notFor = notFor, shown = SettingConditions.shown(key), via = EngineSettings.AUX_CODE,
)

private val auxButton = auxToggle(EngineSettings.AUX_BUTTON, R.string.aux_button, R.string.aux_button_summary, auxCode.notFor)

private val auxDirect = auxToggle(EngineSettings.AUX_DIRECT, R.string.aux_direct, R.string.aux_direct_summary)

private val auxCodeImport = FileImport(
    AUX_CODE_IMPORT, R.string.aux_code_import, R.string.aux_code_import_none,
    shown = { it[EngineSettings.AUX_CODE] == EngineSettings.AUX_IMPORTED }, via = EngineSettings.AUX_CODE,
)

private fun fileImportRow(context: Context, item: FileImport, pick: ImPick, options: Map<String, String>, refreshers: MutableList<() -> Unit>) =
    Preference(context).apply {
        key = item.key
        isPersistent = false
        isIconSpaceReserved = false
        isSingleLineTitle = false
        setTitle(item.title)
        if (item.summary != 0) setSummary(item.summary)
        setOnPreferenceClickListener {
            pick(item)
            true
        }
        val refresh = { isVisible = item.shown(options) }
        refresh()
        refreshers += refresh
    }

/**
 * fcitx stores the values, but names, visibility and grouping are decided here: fcitx's descriptions named every
 * engine knob. A page saves only what it shows ([only]), so one left open behind another writes back nothing older.
 */
object InputMethodSettings {

    sealed interface Item

    /** 0 for no summary; settings search finds it by its [key]. */
    sealed interface Titled : Item {
        val key: String
        @get:StringRes val title: Int
        @get:StringRes val summary: Int
        val notFor: List<String>
        /** The row settings search points at while this one is hidden. */
        val via: String? get() = null
    }

    /** [key] a/b is b under a; "True" or "False" unless [read] and [write] say otherwise. */
    class Toggle(
        val key: String,
        val title: (Context) -> String,
        @StringRes val summary: Int = 0,
        val read: (String) -> Boolean = { it == "True" },
        val write: (Boolean) -> String = { if (it) "True" else "False" },
        val notFor: List<String> = emptyList(),
        val unless: Unless? = null,
        val shown: (Map<String, String>) -> Boolean = { true },
        /** As [Titled.via]. */
        val via: String? = null,
    ) : Item

    /**
     * A toggle greyed and shown off, its value kept, while the schema's condition for [setting] fails; [key] is watched for it,
     * [why] said under it then. [group]: the table whose page it is on, its options there without the group the schema names.
     */
    class Unless(val key: String, val setting: String, @StringRes val why: Int, val group: String? = null) {
        fun holds(options: Map<String, String>) =
            !SettingConditions.enabledIn(setting, if (group == null) options else options.mapKeys { "$group/${it.key}" })
    }

    /** A stored value not among [values] shows as the one [nearest] to it. */
    class Choice(
        override val key: String,
        @StringRes override val title: Int,
        val values: List<String>,
        @StringRes override val summary: Int = 0,
        val label: (Context, String) -> String,
        val nearest: (String) -> String = { it },
        override val notFor: List<String> = emptyList(),
        val shown: (Map<String, String>) -> Boolean = { true },
        override val via: String? = null,
        /** Why a value cannot be picked now (told, the pick refused); null where it can. */
        val refused: (String) -> Int? = { null },
        /** Its values now, beyond [values]: 双拼's schemes, the user's among them. */
        val offered: ((Context, String) -> List<String>)? = null,
    ) : Titled

    class Flag(val name: String, val label: (Context) -> String, @StringRes val summary: Int = 0)

    /** Options on or off under [path], ticked in one dialog; [key] is the row's. */
    class Flags(
        val path: String,
        @StringRes val title: Int,
        @StringRes val none: Int,
        val flags: List<Flag>,
        val notFor: Map<String, List<String>> = emptyMap(),
        val key: String = path,
    ) : Item

    /** Kept by the app, not fcitx; [pref] is asked only when the page is made. A value not [offered] shows as [instead] has it. */
    class AppChoice<T>(
        override val key: String,
        @StringRes override val title: Int,
        @StringRes override val summary: Int,
        val values: List<T>,
        override val notFor: List<String> = emptyList(),
        val offered: (Map<String, String>) -> List<T> = { values },
        val instead: (T, Map<String, String>) -> T? = { _, _ -> null },
        val shown: (Map<String, String>) -> Boolean = { true },
        override val via: String? = null,
        /** Where set, the user's layouts are listed after the app's, valued `Custom:<id>`. */
        val customIm: String? = null,
        val pref: () -> ManagedPreference.PStringLike<T>,
    ) : Titled where T : Enum<T>, T : ManagedPreferenceEnum

    /** The table [im]'s own, one never chosen for on what the tables chose alike. */
    class TableKeyboard(
        val im: String,
        override val key: String,
        @StringRes override val title: Int,
        @StringRes override val summary: Int,
        override val notFor: List<String> = emptyList(),
    ) : Titled

    class AppToggle(
        override val key: String,
        @StringRes override val title: Int,
        @StringRes override val summary: Int,
        override val notFor: List<String> = emptyList(),
        val shown: (Map<String, String>) -> Boolean = { true },
        override val via: String? = null,
        val pref: () -> ManagedPreference<Boolean>,
    ) : Titled

    /** Opened as the app's settings open one: not an fcitx option. */
    class Page(
        override val key: String,
        @StringRes override val title: Int,
        @StringRes override val summary: Int,
        val route: SettingsRoute,
        override val notFor: List<String> = emptyList(),
        val shown: (Map<String, String>) -> Boolean = { true },
    ) : Titled

    /** [via]: the row that shows the group when [shown] hides it; settings search opens that row instead. */
    class Section(
        @StringRes val title: Int,
        val items: List<Item>,
        val shown: (Map<String, String>) -> Boolean = { true },
        val via: String? = null,
    ) : Item

    private fun text(@StringRes id: Int): (Context) -> String = { it.getString(id) }

    private fun numbers(range: IntRange): (String) -> String = { v ->
        v.toIntOrNull()?.coerceIn(range)?.toString() ?: range.first.toString()
    }

    private val PAGE_SIZES = EngineSettings.PAGE_SIZES.map { it.toString() }

    private val STROKE_SINGLES = EngineSettings.STROKE_SINGLES_RANGE.map { it.toString() }

    private val READING_STYLES = mapOf(
        ReadingStyle.OFF to R.string.im_candidate_reading_off,
        ReadingStyle.PINYIN to R.string.im_candidate_reading_pinyin,
        ReadingStyle.ZHUYIN to R.string.im_candidate_reading_zhuyin,
    )

    private val MODEL_LEVELS = mapOf(
        ModelChoice.LOW to R.string.im_model_level_low,
        ModelChoice.MEDIUM to R.string.im_model_level_medium,
        ModelChoice.HIGH to R.string.im_model_level_high,
    )

    internal fun modelLevelLabel(context: Context, value: String): String = when (val choice = ModelChoice.of(value)) {
        ModelChoice.AUTO -> context.getString(R.string.im_model_level_auto, ThisDevice.profile?.let { levelText(context, it.autoLevel) } ?: context.getString(R.string.tier_engine_failed))
        else -> context.getString(MODEL_LEVELS.getValue(choice))
    }

    // keyed by Fuzzy's names, as the engine reads them
    private val FUZZY = listOf(
        Fuzzy.V_U to "u ↔ v", Fuzzy.AN_ANG to "an ↔ ang", Fuzzy.EN_ENG to "en ↔ eng", Fuzzy.IAN_IANG to "ian ↔ iang",
        Fuzzy.IN_ING to "in ↔ ing", Fuzzy.U_OU to "u ↔ ou", Fuzzy.UAN_UANG to "uan ↔ uang", Fuzzy.C_CH to "c ↔ ch",
        Fuzzy.F_H to "f ↔ h", Fuzzy.L_N to "l ↔ n", Fuzzy.L_R to "l ↔ r", Fuzzy.S_SH to "s ↔ sh", Fuzzy.Z_ZH to "z ↔ zh",
    ).map { (fuzzy, label) -> Flag(fuzzy.name, { label }) }

    /** 纠错's row. */
    const val CORRECTIONS = "Corrections"
    private val CORRECTIONS_FLAGS = listOf(
        Flag(EngineSettings.TYPOS, text(R.string.im_typos), R.string.im_typos_summary),
        Flag(EngineSettings.KEY_TWICE, text(R.string.im_key_twice), R.string.im_key_twice_summary),
        Flag(EngineSettings.KEY_MISSED, text(R.string.im_key_missed), R.string.im_key_missed_summary),
        Flag(EngineSettings.KEYS_SWAPPED, text(R.string.im_keys_swapped), R.string.im_keys_swapped_summary),
    )

    const val SHARED_LINK = "shared_input"

    // a keyboard list's values are the enums' names; `Custom` is a user layout, listed as `Custom:<id>`
    private const val CUSTOM = "Custom"
    private const val CUSTOM_VALUE = "Custom:"
    private const val FULL_VALUE = "Full"

    const val ADDRESSES = "addresses"

    private val strokes = listOf(InputMethodCatalog.STROKE)

    private val zhuyin = listOf(InputMethodCatalog.ZHUYIN_NINE, InputMethodCatalog.ZHUYIN)

    val SHARED: List<Item> = listOf(
        Section(
            R.string.shared_section_all, listOf(
                AppChoice(AppPrefs.KEY_DRAWING, R.string.key_drawing, 0, KeyDrawing.entries, notFor = strokes) { AppPrefs.getInstance().keyboard.keyDrawing },
                // 首页单字 also shows where a swipe is set to a stroke, which the filter reorders the same
                AppChoice(AppPrefs.STROKE_LIFT, R.string.stroke_lift, R.string.stroke_lift_summary, StrokeLift.entries, notFor = strokes,
                    shown = SettingConditions.shown(AppPrefs.STROKE_LIFT), via = AppPrefs.KEY_DRAWING) {
                    AppPrefs.getInstance().keyboard.strokeLift
                },
                AppToggle(AppPrefs.STROKE_PLAIN_KEYS, R.string.stroke_plain_keys, R.string.stroke_plain_keys_summary, notFor = strokes,
                    shown = SettingConditions.shown(AppPrefs.STROKE_PLAIN_KEYS), via = AppPrefs.KEY_DRAWING) {
                    AppPrefs.getInstance().keyboard.strokePlainKeys
                },
                Choice(
                    EngineSettings.STROKE_SINGLES, R.string.stroke_singles, STROKE_SINGLES, R.string.stroke_singles_summary,
                    label = { ctx, v -> if (v == "0") ctx.getString(R.string.swipe_off) else v },
                    nearest = numbers(EngineSettings.STROKE_SINGLES_RANGE),
                ),
                filterWay(EngineSettings.STROKE_MODE, R.string.stroke_mode, R.string.stroke_mode_summary, EngineSettings.STROKE_HEAD),
                filterWay(EngineSettings.TONE_MODE, R.string.tone_mode, R.string.tone_mode_summary, EngineSettings.STROKE_PER_CHAR),
                AppToggle(AppPrefs.AUTO_PAIRS, R.string.auto_pairs, 0) { AppPrefs.getInstance().keyboard.autoPairs },
                AppToggle(AppPrefs.ENTER_SENDS, R.string.enter_sends, R.string.enter_sends_summary) { AppPrefs.getInstance().keyboard.enterSends },
                Page(ADDRESSES, R.string.address_suggestions, R.string.address_suggestions_summary, SettingsRoute.Addresses),
            )
        ),
        Section(
            R.string.handwriting, listOf(
                AppChoice(AppPrefs.HANDWRITING_PAUSE, R.string.handwriting_pause, R.string.handwriting_pause_summary, HandwritingPause.entries) {
                    AppPrefs.getInstance().keyboard.handwritingPause
                },
            )
        ),
        // English reads none of these: only exceptions are said under a row
        Section(
            R.string.shared_section_chinese, listOf(
                Toggle(EngineSettings.PREDICTION, text(R.string.im_prediction), R.string.im_prediction_summary),
                Toggle(EngineSettings.SPACE_PICKS_PREDICTION, text(R.string.im_space_picks_prediction), R.string.im_space_picks_prediction_summary),
                AppChoice(AppPrefs.DOUBLE_SPACE, R.string.double_space, R.string.double_space_summary, DoubleSpaceText.entries) {
                    AppPrefs.getInstance().keyboard.doubleSpace
                },
                // HandwritingSession offers no emoji: its summary says so
                Toggle(EngineSettings.EMOJI, text(R.string.im_emoji), R.string.im_emoji_summary),
                Toggle(EngineSettings.SYMBOLS, text(R.string.im_symbols), R.string.im_symbols_summary),
                Toggle(EngineSettings.BUILT_IN_PHRASES, text(R.string.im_built_in_phrases), R.string.im_built_in_phrases_summary),
                Choice(
                    EngineSettings.MODEL_LEVEL, R.string.im_model_level, ModelChoice.entries.map { it.key }, R.string.im_model_level_summary,
                    label = ::modelLevelLabel,
                    // what the engine reads as the default
                    nearest = { v -> ModelChoice.of(v).key },
                ),
                Choice(
                    EngineSettings.CANDIDATE_READING, R.string.im_candidate_reading, ReadingStyle.entries.map { it.key }, R.string.im_candidate_reading_summary,
                    label = { ctx, v -> ctx.getString(READING_STYLES.getValue(ReadingStyle.of(v))) },
                    nearest = { v -> ReadingStyle.of(v).key },
                ),
            )
        ),
        Section(
            R.string.shared_section_pinyin, listOf(
                Flags(EngineSettings.FUZZY, R.string.im_corrections, R.string.im_fuzzy_none, CORRECTIONS_FLAGS, key = CORRECTIONS),
                Toggle(EngineSettings.LATIN_WORDS, text(R.string.im_latin_words), R.string.im_latin_words_summary, notFor = zhuyin),
                Toggle(EngineSettings.CHAIZI, text(R.string.im_chaizi), R.string.im_chaizi_summary, notFor = zhuyin),
                Toggle(EngineSettings.ABBREVIATIONS, text(R.string.im_abbreviations), R.string.im_abbreviations_summary),
                auxCode,
                auxButton,
                auxMode,
                auxDirect,
                auxCodeImport,
                // u and v share pinyin's nine-key 8; zhuyin keeps ㄨ and ㄩ apart
                Flags(EngineSettings.FUZZY, R.string.im_fuzzy, R.string.im_fuzzy_none, FUZZY, notFor = mapOf(Fuzzy.V_U.name to listOf(InputMethodCatalog.T9, InputMethodCatalog.SHUANGPIN_NINE))),
                Toggle(
                    EngineSettings.FUZZY_EVEN, text(R.string.im_fuzzy_even), R.string.im_fuzzy_even_summary,
                    shown = SettingConditions.shown(EngineSettings.FUZZY_EVEN), via = EngineSettings.FUZZY,
                ),
            )
        ),
    )

    /** No touch keyboard's bar has it (it shows as many as fit). */
    val HARDWARE_KEYBOARD: List<Item> = listOf(
        Choice(EngineSettings.PAGE_SIZE, R.string.im_page_size, PAGE_SIZES, R.string.im_page_size_summary, label = { _, v -> v }, nearest = numbers(EngineSettings.PAGE_SIZES)),
    )

    private val sharedLink = Page(SHARED_LINK, R.string.shared_input_link, R.string.shared_input_link_summary, SettingsRoute.SharedInput)

    /** [row]: the schema's key for the section, shown while [fact] (the keyboard draws as the nine keys, [chosen]) holds. */
    private fun nineKeysSection(items: List<Item>, keyboard: String, row: String, fact: String, chosen: () -> Boolean) =
        Section(R.string.keyboard_nine, items, shown = { SettingConditions.shown(row, it, mapOf(fact to chosen())) }, via = keyboard)

    private val multiTap = AppChoice(AppPrefs.T9_MULTI_TAP, R.string.t9_multi_tap, R.string.t9_multi_tap_summary, T9MultiTap.entries) {
        AppPrefs.getInstance().keyboard.t9MultiTap
    }
    private val nineKeyLetters = Page(T9_LETTERS, R.string.t9_letters, R.string.t9_letters_summary, SettingsRoute.T9Letters)

    val NINE_KEYS: List<Item> = listOf(multiTap, nineKeyLetters)

    private val pinyin = listOf(
        sharedLink,
        // in no section: a section 键盘 over a row 键盘 said it twice
        AppChoice(AppPrefs.PINYIN_KEYBOARD, R.string.pinyin_keyboard, R.string.pinyin_keyboard_summary, PinyinKeyboard.entries, customIm = InputMethodCatalog.PINYIN) {
            AppPrefs.getInstance().keyboard.pinyinKeyboard
        },
        nineKeysSection(NINE_KEYS, AppPrefs.PINYIN_KEYBOARD, "pinyin_nine_keys", "pinyin_nine_drawn") { drawn(InputMethodCatalog.PINYIN) == ImKeyboards.Layout.PINYIN_NINE },
    )

    private fun schemeOf(options: Map<String, String>) = ShuangpinNames.inUse(appContext, options[EngineSettings.SHUANGPIN_PROFILE]).scheme

    private val shuangpin = listOf(
        sharedLink,
        Section(
            R.string.im_section_scheme, listOf(
                Choice(
                    EngineSettings.SHUANGPIN_PROFILE, R.string.im_shuangpin_scheme, EngineSettings.SCHEMES.keys.toList(),
                    label = { ctx, v -> ShuangpinNames.of(ctx, v) ?: v },
                    nearest = { v ->
                        when {
                            v in EngineSettings.SCHEMES -> v
                            EngineSettings.isOwnScheme(v) -> ShuangpinNames.inUse(appContext, v).stored
                            else -> EngineSettings.XIAOHE
                        }
                    },
                    offered = ShuangpinNames::offered,
                ),
                Page(SHUANGPIN_SCHEMES, R.string.shuangpin_schemes, R.string.shuangpin_schemes_summary, SettingsRoute.ShuangpinSchemes()),
                // the 14 keys are not offered under 微软, so the list changes with the scheme
                AppChoice(
                    AppPrefs.SHUANGPIN_KEYBOARD, R.string.shuangpin_keyboard, R.string.shuangpin_keyboard_summary, ShuangpinKeyboard.entries,
                    offered = { options ->
                        val offered = RustImKeyboards.choices(InputMethodCatalog.SHUANGPIN, schemeOf(options))
                        ShuangpinKeyboard.entries.filter { it.keyboard in offered }
                    },
                    // 14 keys under 微软 show as 18, as the keyboard types and stores them
                    instead = { chosen, options -> ShuangpinKeyboard.of(RustImKeyboards.effective(InputMethodCatalog.SHUANGPIN, chosen.keyboard, schemeOf(options))) },
                    customIm = InputMethodCatalog.SHUANGPIN,
                ) {
                    AppPrefs.getInstance().keyboard.shuangpinKeyboard
                },
            )
        ),
        Section(
            R.string.im_section_typing, listOf(
                Toggle(EngineSettings.SHUANGPIN_KEYS_SHOWN, text(R.string.im_shuangpin_keys_shown), R.string.im_shuangpin_keys_shown_summary),
                // with 简拼 two keys that make no syllable are two initials: the engine reads none mid-key then, whatever is stored
                Toggle(
                    EngineSettings.SHUANGPIN_UNPAIRED_SLIPS, text(R.string.im_shuangpin_unpaired_slips), R.string.im_shuangpin_unpaired_slips_summary,
                    unless = Unless(EngineSettings.ABBREVIATIONS, EngineSettings.SHUANGPIN_UNPAIRED_SLIPS, R.string.im_shuangpin_unpaired_slips_off),
                ),
            )
        ),
    )

    private fun table(im: String, keys: List<Item> = emptyList(), sentences: List<Item> = emptyList()) = listOf(
        sharedLink,
        TableKeyboard(im, AppPrefs.TABLE_KEYBOARD_LAYOUT, R.string.table_keyboard, R.string.table_keyboard_summary),
        // pressed again a key is the code's next one: no 连按选字母
        Section(R.string.keyboard_nine, listOf(nineKeyLetters), shown = { drawn(im) == ImKeyboards.Layout.TABLE_NINE }, via = AppPrefs.TABLE_KEYBOARD_LAYOUT),
        Section(
            R.string.im_section_typing, keys + listOf(
                Toggle(TableSettings.AUTO_SELECT, text(R.string.im_auto_select), R.string.im_auto_select_summary, unless = inSentences(im, TableSettings.AUTO_SELECT)),
                Toggle(TableSettings.TOP_ON_NEXT, text(R.string.im_top_on_next), R.string.im_top_on_next_summary, unless = inSentences(im, TableSettings.TOP_ON_NEXT)),
            ) + sentences + Toggle(TableSettings.HINT, text(R.string.im_hint), R.string.im_hint_summary)
        ),
    )

    // null for a table with no 整句连打
    private fun inSentences(im: String, key: String): Unless? {
        if (im != InputMethodCatalog.WUBI && im != InputMethodCatalog.WUBI_PINYIN) return null
        val group = InputMethodCatalog.TABLES.getValue(im).group
        return Unless(TableSettings.SENTENCE, "$group/$key", R.string.im_in_sentences_off, group)
    }

    // its own keyboard, no 自动上屏 or 提示: a stroke code is no table's
    private val stroke = listOf(sharedLink)

    private val sentences = Toggle(TableSettings.SENTENCE, text(R.string.im_sentence), R.string.im_sentence_summary)

    private val cangjie = table(
        InputMethodCatalog.CANGJIE,
        listOf(
            Toggle(
                TableSettings.KEY_LABELS, text(R.string.im_cangjie_roots), R.string.im_cangjie_roots_summary,
                read = { it != KeyLabels.NONE.key }, write = { if (it) KeyLabels.NAMES.key else KeyLabels.NONE.key },
            ),
        ),
    )

    /** Whether the text pack has 98's tables (v2 on): 98 is offered then only. A test's says. */
    @VisibleForTesting
    internal var wubi98Here: () -> Boolean = PackStore::hasWubi98

    private val wubi = listOf(
        Choice(
            EngineSettings.WUBI_VERSION, R.string.im_wubi_version, listOf(EngineSettings.WUBI_86, EngineSettings.WUBI_98), R.string.im_wubi_version_summary,
            label = { c, v ->
                c.getString(
                    when {
                        v != EngineSettings.WUBI_98 -> R.string.im_wubi_version_86
                        wubi98Here() -> R.string.im_wubi_version_98
                        else -> R.string.im_wubi_version_98_needs_pack
                    },
                )
            },
            nearest = { v -> if (v == EngineSettings.WUBI_98) v else EngineSettings.WUBI_86 },
            refused = { v -> R.string.im_wubi_version_needs_pack.takeIf { v == EngineSettings.WUBI_98 && !wubi98Here() } },
        ),
        Choice(
            TableSettings.KEY_LABELS, R.string.im_wubi_key_labels, KeyLabels.entries.map { it.key }, R.string.im_wubi_key_labels_summary,
            label = { c, v ->
                c.getString(
                    when (KeyLabels.of(v)) {
                        KeyLabels.NAMES -> R.string.im_wubi_key_labels_names
                        KeyLabels.ROOTS -> R.string.im_wubi_key_labels_roots
                        else -> R.string.im_wubi_key_labels_none
                    },
                )
            },
            // an unknown value reads as 五笔's preset: letters alone
            nearest = { v -> KeyLabels.of(v)?.key ?: KeyLabels.NONE.key },
        ),
    )
    private fun englishOnNineKeys() = drawn(InputMethodCatalog.ENGLISH) == ImKeyboards.Layout.ENGLISH_NINE

    // a user layout of the nine-key family reads the nine keys' settings too
    private fun drawn(im: String) = RustImKeyboards.layoutOf(im, AppPrefs.getInstance().keyboard.imKeyboards(), EngineState.shuangpinScheme)

    private val english = listOf(
        sharedLink,
        AppChoice(AppPrefs.ENGLISH_KEYBOARD, R.string.english_keyboard, R.string.english_keyboard_summary, EnglishKeyboard.entries, customIm = InputMethodCatalog.ENGLISH) {
            AppPrefs.getInstance().keyboard.englishKeyboard
        },
        nineKeysSection(
            listOf(
                AppChoice(AppPrefs.T9_ENGLISH_TYPING, R.string.t9_english_typing, R.string.t9_english_typing_summary, T9EnglishTyping.entries) {
                    AppPrefs.getInstance().keyboard.t9EnglishTyping
                },
            ) + NINE_KEYS,
            AppPrefs.ENGLISH_KEYBOARD,
            "english_nine_keys",
            "english_nine_drawn",
            ::englishOnNineKeys,
        ),
        Section(
            R.string.im_section_typing, listOf(
                Toggle(EngineSettings.ENGLISH_SUGGEST, text(R.string.im_word_hint), R.string.im_word_hint_summary),
                Toggle(EngineSettings.ENGLISH_AUTO_SPACE, text(R.string.im_auto_space), R.string.im_auto_space_summary),
                AppToggle(AppPrefs.ENGLISH_AUTO_CAPS, R.string.im_auto_caps, R.string.im_auto_caps_summary) {
                    AppPrefs.getInstance().keyboard.englishAutoCaps
                },
            )
        ),
        Section(
            R.string.im_section_words, listOf(
                Page(
                    ENGLISH_WORDS, R.string.english_words, R.string.english_words_summary,
                    SettingsRoute.UserWordList(UserWord.Kind.LEARNED.name, english = true),
                ),
            )
        ),
    )

    const val ENGLISH_WORDS = "english_words"

    const val T9_LETTERS = "t9_letters"
    const val SHUANGPIN_SCHEMES = "shuangpin_schemes"

    val BUILT_IN: List<String> =
        listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN) + InputMethodCatalog.TABLES.keys + InputMethodCatalog.STROKE + InputMethodNames.KEYBOARD

    fun of(uniqueName: String): List<Item>? = when (uniqueName) {
        // 0.4's 九键拼音 (a saved route): pinyin's, not a table's
        InputMethodCatalog.PINYIN, InputMethodCatalog.T9 -> pinyin
        InputMethodCatalog.SHUANGPIN -> shuangpin
        InputMethodNames.KEYBOARD -> english
        InputMethodCatalog.CANGJIE -> cangjie
        InputMethodCatalog.WUBI, InputMethodCatalog.WUBI_PINYIN -> table(uniqueName, wubi, listOf(sentences))
        InputMethodCatalog.STROKE -> stroke
        // a retired route: no input method now, so no page
        InputMethodCatalog.HANDWRITING_RETIRED -> null
        else -> if (uniqueName.startsWith("engine-")) table(uniqueName) else null
    }

    /** Options these [items] grey by ([Unless]), most of them other pages': read again when the page is come back to. */
    fun readAgain(items: List<Item>): Set<String> {
        val keys = HashSet<String>()
        fun walk(item: Item) {
            when (item) {
                is Section -> item.items.forEach(::walk)
                is Toggle -> item.unless?.let { keys += it.key }
                else -> Unit
            }
        }
        items.forEach(::walk)
        return keys
    }

    /** The host keeps what it is not given, so a page left open behind the shared one writes back nothing it read before. */
    fun only(items: List<Item>, options: Map<String, String>): Map<String, String> {
        val shown = LinkedHashMap<String, String>()
        fun copy(path: String) {
            shown[path] = options[path] ?: return
        }
        fun walk(item: Item) {
            when (item) {
                is Section -> item.items.forEach(::walk)
                is Toggle -> copy(item.key)
                is Choice -> copy(item.key)
                is Flags -> item.flags.forEach { copy("${item.path}/${it.name}") }
                is AppChoice<*>, is TableKeyboard, is AppToggle, is Page, is FileImport -> Unit
            }
        }
        items.forEach(::walk)
        return shown
    }

    private class Slot(private val options: MutableMap<String, String>, private val path: String) {
        init {
            options.getOrPut(path) { "" }
        }

        var value: String
            get() = options.getValue(path)
            set(value) {
                options[path] = value
            }
    }

    internal fun summaryOf(context: Context, @StringRes summary: Int, notFor: List<String>): String? =
        listOfNotNull(if (summary == 0) null else context.getString(summary), notForText(context, notFor))
            .joinToString("\n").ifEmpty { null }

    private fun notForText(context: Context, notFor: List<String>): String? =
        if (notFor.isEmpty()) null
        else context.getString(R.string.im_not_for, notFor.joinToString(context.getString(R.string.list_separator)) { InputMethodNames.of(context, it, it) })

    private fun category(context: Context, item: Section) = PreferenceCategory(context).apply {
        setTitle(item.title)
        isIconSpaceReserved = false
    }

    private fun page(context: Context, item: Page, open: (SettingsRoute) -> Unit) = Preference(context).apply {
        key = item.key
        isPersistent = false
        isIconSpaceReserved = false
        isSingleLineTitle = false
        setTitle(item.title)
        summary = summaryOf(context, item.summary, item.notFor)
        setOnPreferenceClickListener {
            open(item.route)
            true
        }
    }

    fun create(
        manager: PreferenceManager,
        items: List<Item>,
        options: MutableMap<String, String>,
        save: () -> Unit,
        pick: ImPick = {},
        open: (SettingsRoute) -> Unit,
    ): PreferenceScreen = manager.createPreferenceScreen(manager.context).also { addTo(it, items, options, save, pick, open) }

    // shown now, and the refresh that shows it again as the options change
    private fun shownBy(p: Preference, shown: (Map<String, String>) -> Boolean, options: Map<String, String>): () -> Unit =
        { p.isVisible = shown(options) }.also { it() }

    fun addTo(
        group: PreferenceGroup,
        items: List<Item>,
        options: MutableMap<String, String>,
        save: () -> Unit,
        pick: ImPick = {},
        open: (SettingsRoute) -> Unit,
    ) {
        val context = group.context
        fun slotOf(path: String) = Slot(options, path)
        val refreshers = mutableListOf<() -> Unit>()
        fun changed() = refreshers.forEach { it() }
        val saved = {
            save()
            changed()
        }
        fun add(item: Item, into: (Preference) -> Unit) {
            when (item) {
                is Section -> {
                    val category = category(context, item)
                    refreshers += shownBy(category, item.shown, options)
                    into(category)
                    item.items.forEach { add(it, category::addPreference) }
                }
                is Toggle -> into(toggle(context, item, slotOf(item.key), options, saved, refreshers).also { refreshers += shownBy(it, item.shown, options) })
                is Choice -> into(choice(context, item, slotOf(item.key), saved).also { refreshers += shownBy(it, item.shown, options) })
                is Flags -> into(flagsPreference(context, item, item.flags.map { slotOf("${item.path}/${it.name}") }, saved))
                is AppChoice<*> -> into(appChoice(context, item, options, refreshers, ::changed))
                is TableKeyboard -> into(tableKeyboard(context, item, refreshers))
                is Page -> into(page(context, item, open).also { refreshers += shownBy(it, item.shown, options) })
                is FileImport -> into(fileImportRow(context, item, pick, options, refreshers))
                is AppToggle -> into(appToggle(context, item).also { refreshers += shownBy(it, item.shown, options) })
            }
        }
        items.forEach { add(it, group::addPreference) }
    }

    private fun choice(context: Context, item: Choice, slot: Slot, saved: () -> Unit) = ListPreference(context).apply {
        // its dialog finds it by key; never stored
        key = item.key
        isPersistent = false
        isIconSpaceReserved = false
        isSingleLineTitle = false
        setTitle(item.title)
        dialogTitle = title
        val offered = item.offered?.invoke(context, slot.value) ?: item.values
        entries = offered.map { item.label(context, it) }.toTypedArray()
        entryValues = offered.toTypedArray()
        value = item.nearest(slot.value)
        // a dialog message would replace the list of choices
        summaryProvider = choiceSummary(context, item)
        onPreferenceChangeListener = choiceChange(context, item, slot, saved)
    }

    private fun toggle(
        context: Context, item: Toggle, slot: Slot, options: Map<String, String>, saved: () -> Unit, refreshers: MutableList<() -> Unit>,
    ) = SwitchPreferenceCompat(context).apply {
        // the key a search result names it by; never stored
        key = item.key
        isPersistent = false
        isIconSpaceReserved = false
        isSingleLineTitle = false
        title = item.title(context)
        val refresh = {
            val why = item.unless?.takeIf { it.holds(options) }?.why
            isEnabled = why == null
            summary = summaryOf(context, why ?: item.summary, item.notFor)
            isChecked = why == null && item.read(slot.value)
        }
        refresh()
        if (item.unless != null) refreshers += refresh
        setOnPreferenceChangeListener { _, value ->
            slot.value = item.write(value as Boolean)
            saved()
            true
        }
    }

    private fun flagsPreference(context: Context, item: Flags, slots: List<Slot>, save: () -> Unit): Preference =
        object : Preference(context) {
            fun refresh() {
                val on = item.flags.filterIndexed { i, _ -> slots[i].value == "True" }
                summary = if (on.isEmpty()) context.getString(item.none) else on.joinToString("  ") { it.label(context) }
            }

            override fun onClick() {
                val checked = BooleanArray(slots.size) { slots[it].value == "True" }
                AlertDialog.Builder(context)
                    .setTitle(title)
                    .setView(flagList(context, item, checked))
                    .setNegativeButton(android.R.string.cancel, null)
                    .setPositiveButton(android.R.string.ok) { _, _ ->
                        checked.forEachIndexed { i, on -> slots[i].value = if (on) "True" else "False" }
                        refresh()
                        save()
                    }
                    .show()
            }
        }.apply {
            key = item.key
            isPersistent = false
            isIconSpaceReserved = false
            setTitle(item.title)
            refresh()
        }

    private fun <T> appChoice(
        context: Context,
        item: AppChoice<T>,
        options: Map<String, String>,
        refreshers: MutableList<() -> Unit>,
        changed: () -> Unit,
    ) where T : Enum<T>, T : ManagedPreferenceEnum =
        ListPreference(context).apply {
            val pref = item.pref()
            key = item.key
            // set by hand: this screen's store is fcitx's config
            isPersistent = false
            isIconSpaceReserved = false
            isSingleLineTitle = false
            setTitle(item.title)
            dialogTitle = title
            val im = item.customIm
            fun refresh() {
                val customs = im?.let { customEntries(context, it, schemeOf(options)) }
                // 乱序17 offers none of the app's but its own, listed only beside a user's made from it
                val own17 = im == InputMethodCatalog.SHUANGPIN && RustImKeyboards.ownKeyboard(schemeOf(options))
                val offered = if (own17 && customs?.usable == true) listOf(item.values.first()) else item.offered(options).filter { it.name != CUSTOM }
                if (offered.isEmpty()) {
                    isVisible = false
                    return
                }
                val set = pref.getValue()
                val labels = if (own17) listOf(context.getString(R.string.shuangpin_luan17)) else offered.map { keyboardLabel(context, it) }
                entries = (labels + customs?.entries.orEmpty().map { it.second }).toTypedArray()
                entryValues = (offered.map { it.name } + customs?.entries.orEmpty().map { it.first }).toTypedArray()
                // one set but not offered now shows as the one the keyboard types
                value = customs?.chosen?.takeIf { set.name == CUSTOM }
                    ?: (set.takeIf { it in offered } ?: item.instead(set, options)?.takeIf { it in offered } ?: offered.first()).name
                isVisible = item.shown(options)
            }
            refresh()
            refreshers += ::refresh
            val summary = summaryOf(context, item.summary, item.notFor)
            summaryProvider = Preference.SummaryProvider<ListPreference> { listOfNotNull(it.entry, summary).joinToString("\n") }
            setOnPreferenceChangeListener { _, value ->
                val id = (value as String).removePrefix(CUSTOM_VALUE).takeIf { im != null && value.startsWith(CUSTOM_VALUE) }
                if (id != null) {
                    AppPrefs.getInstance().keyboard.setImKeyboard(im!!, ImKeyboard.CUSTOM, id)
                } else if (!(im == InputMethodCatalog.SHUANGPIN && RustImKeyboards.ownKeyboard(schemeOf(options)) && customEntries(context, im, schemeOf(options)).chosen == null)) {
                    // 乱序17's own over what it stands for changes nothing: one of the app's keyboards, or a layout waiting for
                    // another scheme, stays for the other schemes
                    pref.setValue(item.values.first { it.name == value })
                }
                changed()
                refresh()
                true
            }
        }

    private fun tableKeyboard(context: Context, item: TableKeyboard, refreshers: MutableList<() -> Unit>) =
        ListPreference(context).apply {
            key = item.key
            isPersistent = false
            isIconSpaceReserved = false
            isSingleLineTitle = false
            setTitle(item.title)
            dialogTitle = title
            val im = item.im
            fun refresh() {
                val scheme = EngineState.shuangpinScheme
                val offered = RustImKeyboards.choices(im, scheme).map(OnTable::of)
                val customs = customEntries(context, im, scheme)
                entries = (offered.map { keyboardLabel(context, it) } + customs.entries.map { it.second }).toTypedArray()
                entryValues = (offered.map { it.name } + customs.entries.map { it.first }).toTypedArray()
                value = customs.chosen ?: OnTable.of(AppPrefs.getInstance().keyboard.imKeyboards { null }.of(im)).name
            }
            refresh()
            refreshers += ::refresh
            val summary = summaryOf(context, item.summary, item.notFor)
            summaryProvider = Preference.SummaryProvider<ListPreference> { listOfNotNull(it.entry, summary).joinToString("\n") }
            setOnPreferenceChangeListener { _, value ->
                val id = (value as String).removePrefix(CUSTOM_VALUE).takeIf { value.startsWith(CUSTOM_VALUE) }
                val keyboard = if (id != null) ImKeyboard.CUSTOM else OnTable.valueOf(value).keyboard
                AppPrefs.getInstance().keyboard.setImKeyboard(im, keyboard, id)
                refresh()
                true
            }
        }

    /** [usable]: some of [entries] may be typed on now. */
    private class CustomEntries(val entries: List<Pair<String, String>>, val chosen: String?, val usable: Boolean)

    /** Those turned on for [im] (用在…), and the chosen one where not among them, said with what is drawn instead: 「17 键（读不出，暂用 18 键）」. */
    private fun customEntries(context: Context, im: String, scheme: ShuangpinScheme): CustomEntries {
        val prefs = AppPrefs.getInstance().keyboard
        val chosen = prefs.imKeyboards()
        val usable = RustImKeyboards.customs(im, scheme, prefs.offeredLayouts(chosen).listed(im, chosen, CustomKeyboards.all()))
        val entries = usable.map { CUSTOM_VALUE + it.id to KeyboardLabels.custom(context, it) }.toMutableList()
        val id = chosen.layoutOf(im) ?: return CustomEntries(entries, null, usable.isNotEmpty())
        if (usable.none { it.id == id }) {
            // under 乱序17 one waiting for another scheme is not listed: 乱序17's own stands for it
            if (im == InputMethodCatalog.SHUANGPIN && RustImKeyboards.ownKeyboard(scheme)) return CustomEntries(entries, null, usable.isNotEmpty())
            val layout = chosen.customOf(im)
            val name = layout ?: CustomChoice(id, id, "", null, drawn = false)
            val instead = KeyboardLabels.builtInName(context, im, RustImKeyboards.effective(im, ImKeyboard.CUSTOM, scheme, layout))
            // not of this input method now (its file replaced by another of the same id): said so, not unreadable
            entries += CUSTOM_VALUE + id to if (layout?.drawn == true) {
                context.getString(R.string.keyboard_custom_unusable, KeyboardLabels.shortName(layout.name), instead)
            } else {
                KeyboardLabels.custom(context, name.copy(drawn = false), instead)
            }
        }
        return CustomEntries(entries, CUSTOM_VALUE + id, usable.isNotEmpty())
    }

    private fun keyboardLabel(context: Context, choice: ManagedPreferenceEnum): String {
        val own = context.getString(choice.stringRes)
        val (im, keyboard) = when (choice) {
            is PinyinKeyboard -> InputMethodCatalog.PINYIN to choice.keyboard
            is ShuangpinKeyboard -> InputMethodCatalog.SHUANGPIN to choice.keyboard
            is EnglishKeyboard -> InputMethodCatalog.ENGLISH to choice.keyboard
            else -> return own
        }
        return KeyboardLabels.label(context, im, keyboard, own)
    }

    private fun appToggle(context: Context, item: AppToggle) = SwitchPreferenceCompat(context).apply {
        val pref = item.pref()
        key = item.key
        // set by hand: this screen's store is fcitx's config
        isPersistent = false
        isIconSpaceReserved = false
        isSingleLineTitle = false
        setTitle(item.title)
        summary = summaryOf(context, item.summary, item.notFor)
        isChecked = pref.getValue()
        setOnPreferenceChangeListener { _, value ->
            pref.setValue(value as Boolean)
            true
        }
    }

    // one refused is told and not taken
    private fun choiceChange(context: Context, item: Choice, slot: Slot, saved: () -> Unit) = Preference.OnPreferenceChangeListener { _, value ->
        val refused = item.refused(value as String)
        if (refused != null) {
            context.toast(refused)
        } else {
            slot.value = value
            saved()
        }
        refused == null
    }

    private fun choiceSummary(context: Context, item: Choice): Preference.SummaryProvider<ListPreference> {
        val simple = ListPreference.SimpleSummaryProvider.getInstance()
        val summary = summaryOf(context, item.summary, item.notFor) ?: return simple
        // the simple provider says "Not set", not "null", for one not among the entries
        return Preference.SummaryProvider<ListPreference> { "${simple.provideSummary(it)}\n$summary" }
    }

    private fun flagList(context: Context, item: Flags, checked: BooleanArray): ListView {
        // on its own line: brackets around it would be one language's
        val labels = item.flags.map { f ->
            listOfNotNull(f.label(context), summaryOf(context, f.summary, item.notFor[f.name].orEmpty())).joinToString("\n")
        }
        val list = ListView(context)
        list.choiceMode = ListView.CHOICE_MODE_MULTIPLE
        list.adapter = ArrayAdapter(context, android.R.layout.simple_list_item_multiple_choice, labels)
        checked.forEachIndexed { i, on -> list.setItemChecked(i, on) }
        list.setOnItemClickListener { _, _, position, _ -> checked[position] = list.isItemChecked(position) }
        return list
    }

}
