/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.table.KeyLabels

/** The user's input-method settings from the androidengine addon's config; keys are libime pinyin's so old settings carried over. */
data class EngineSettings(
    val shuangpin: String = ZIRANMA,
    /** 双拼's code shows the keys pressed, not the pinyin they read. */
    val shuangpinKeysShown: Boolean = false,
    /** 双拼: two keys typed as no syllable read a slip tapped mid-key too; only while [abbreviations] is off. */
    val shuangpinUnpairedSlips: Boolean = false,
    val fuzzy: Set<Fuzzy> = emptySet(),
    /** 模糊音和精确的一起排: what a [fuzzy] pair reads ranks with the exact. */
    val fuzzyEven: Boolean = false,
    /** Whether neighbour slips and common misspellings are read as meant. */
    val typos: Boolean = true,
    /** Whether a key pressed twice, one left out and two neighbouring ones swapped are read as meant. */
    val keyTwice: Boolean = false,
    val keyMissed: Boolean = false,
    val keysSwapped: Boolean = false,
    val prediction: Boolean = true,
    /** 空格上屏联想词: a space takes the first prediction shown, in pinyin and the tables. */
    val spacePicksPrediction: Boolean = false,
    val emoji: Boolean = true,
    /** niuniuniu 犇, on every pinyin keyboard: full pinyin's u, 双拼's ⇧U, a grouped keyboard's U. */
    val chaizi: Boolean = true,
    /** rq, sj, xq (CustomPhrases.BUILT_IN). */
    val builtInPhrases: Boolean = true,
    val pageSize: Int = DEFAULT_PAGE_SIZE,
    /** 性能档位. */
    val modelLevel: ModelLevel = ModelLevel.HIGH,
    /** iphone for iPhone. */
    val latinWords: Boolean = true,
    /** 简拼: `zg` for 中国; off, a key reads as an initial alone only at the end, as a syllable still being typed. */
    val abbreviations: Boolean = true,
    /** By config group (`Wubi`). */
    val tables: Map<String, TableSettings> = emptyMap(),
    /** Set by the keyboard, not the addon's config. */
    val nineKeys: NineKeyLetters = NineKeyLetters.STANDARD,
    /** A layout's own letter groups replacing the 14/18 keys (`letters=` per key, rows space-separated), typed by [org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN_KEYS_OWN]; rows kept since tap lean goes by them. */
    val ownKeys: List<String>? = null,
    /** The keyboard's to know; the engine's copy is the addon's. */
    val englishSuggest: Boolean = true,
    /** 自动加空格: a word picked from the bar, or a corrected one before punctuation, takes a space after it. */
    val englishAutoSpace: Boolean = true,
    /** 句首自动大写, the keyboard's: Shift is its own, the words offered at a sentence's start go by this. */
    val englishSentenceCaps: Boolean = true,
    /** 候选词注音. */
    val candidateReading: ReadingStyle = ReadingStyle.OFF,
    /** 首页单字: how many single characters a stroke moves right after the first candidate, 0 none. */
    val strokeSingles: Int = DEFAULT_STROKE_SINGLES,
    /** 笔画筛选方式, [STROKE_HEAD], [STROKE_PER_CHAR] or [STROKE_ANY]. */
    val strokeMode: String = STROKE_HEAD,
    /** 五笔 and 五笔拼音 type with 98's tables: the config's [WUBI_VERSION], and the text pack having them (the app's to tell). */
    val wubi98: Boolean = false,
    /** 符号候选. */
    val symbols: Boolean = false,
    /** 辅助码's table, one of [AUX_CODES]. */
    val auxCode: String = AUX_OFF,
    /** Its letters' way, as [strokeMode]. */
    val auxMode: String = STROKE_HEAD,
    /** 候选栏显示「形」, and a hardware keyboard's ` with it. */
    val auxButton: Boolean = true,
    /** 辅助码直接接着打: the last keys are the aux code too, without 形. */
    val auxDirect: Boolean = false,
    /** The tones' way. */
    val toneMode: String = STROKE_PER_CHAR,
) {

    companion object {
        const val SHUANGPIN_PROFILE = "ShuangpinProfile"
        const val SHUANGPIN_KEYS_SHOWN = "ShuangpinKeysShown"
        const val SHUANGPIN_UNPAIRED_SLIPS = "ShuangpinUnpairedSlips"
        const val PAGE_SIZE = "PageSize"
        const val PREDICTION = "Prediction"
        const val SPACE_PICKS_PREDICTION = "SpacePicksPrediction"
        const val EMOJI = "Emoji"
        const val SYMBOLS = "Symbols"
        const val CHAIZI = "Chaizi"
        const val BUILT_IN_PHRASES = "BuiltInPhrases"
        const val FUZZY = "Fuzzy"
        const val FUZZY_EVEN = "FuzzyEven"
        const val MODEL_LEVEL = "ModelLevel"
        const val LATIN_WORDS = "LatinWords"
        const val ABBREVIATIONS = "Abbreviations"
        const val CANDIDATE_READING = "CandidateReading"
        const val STROKE_SINGLES = "StrokeSingles"
        const val STROKE_MODE = "StrokeMode"
        const val STROKE_HEAD = "Head"
        const val STROKE_PER_CHAR = "PerChar"
        const val STROKE_ANY = "Any"
        const val AUX_CODE = "AuxCode"
        const val AUX_OFF = "Off"
        const val AUX_ZIRANMA = "Ziranma"
        const val AUX_MORAN = "Moran"
        const val AUX_MOQI = "Moqi"
        const val AUX_HEXING = "Hexing"
        const val AUX_HUMA = "Huma"
        const val AUX_WUBI86 = "Wubi86"
        const val AUX_WUBI98 = "Wubi98"
        const val AUX_IMPORTED = "Imported"
        val AUX_CODES = listOf(
            AUX_OFF, AUX_ZIRANMA, AUX_MORAN, AUX_MOQI, AUX_HEXING, AUX_HUMA, AUX_WUBI86, AUX_WUBI98, AUX_IMPORTED,
        )
        const val AUX_MODE = "AuxCodeMode"
        const val AUX_BUTTON = "AuxCodeButton"
        const val AUX_DIRECT = "AuxCodeDirect"
        const val TONE_MODE = "ToneMode"

        /** 五笔's version, `86` or `98`, one for 五笔 and 五笔拼音. */
        const val WUBI_VERSION = "WubiVersion"
        const val WUBI_86 = "86"
        const val WUBI_98 = "98"

        /** 笔画's group: a table's [TableSettings.ORDER_POLICY]. */
        const val STROKE_GROUP = "Stroke"

        /** Read by the addon: off, English gets no keys and they type themselves; the nine keys then type English a letter at a time (连按). */
        const val ENGLISH_SUGGEST = "EnglishSuggest"

        const val ENGLISH_AUTO_SPACE = "EnglishAutoSpace"

        /** libime's key for its misspellings (gn for ng); here it turns slips on too. */
        const val TYPOS = "NG_GN"
        const val KEY_TWICE = "KEY_TWICE"
        const val KEY_MISSED = "KEY_MISSED"
        const val KEYS_SWAPPED = "KEYS_SWAPPED"

        const val DEFAULT_PAGE_SIZE = 7
        val PAGE_SIZES = 3..10

        const val DEFAULT_STROKE_SINGLES = 2
        val STROKE_SINGLES_RANGE = 0..5

        /** libime's and 0.4's default, which upgrades with none stored are pinned to ([SchemeMigration]); still this class's default, the app's is EngineOptions'. */
        const val ZIRANMA = "Ziranma"

        /** The app's default (EngineOptions), and what stands in for a user's scheme that does not read. */
        const val XIAOHE = "Xiaohe"

        const val MS = "MS"

        /** Not libime's: the app's own name. */
        const val SHOUDAO = "Shoudao"

        /** Not libime's either; typed on a keyboard of its own (ImKeyboards.ownKeyboard). */
        const val LUAN17 = "Luan17"

        /** The app's own, by libime's config names. */
        val SCHEMES: Map<String, ShuangpinScheme> = linkedMapOf(
            ZIRANMA to ShuangpinScheme.ZIRANMA,
            MS to ShuangpinScheme.MICROSOFT,
            XIAOHE to ShuangpinScheme.XIAOHE,
            SHOUDAO to ShuangpinScheme.SHOUDAO,
            LUAN17 to ShuangpinScheme.LUAN17,
        )

        // scheme_file.rs's is_id: 现成的方案, 0.4's names among them, and an import's
        private val READY_MADE = setOf("ABC", "PinyinJiajia", "Ziguang", "GB Standard", "Zhongwenzhixing", "Sogou")
        private val OWN = Regex("own-[0-9a-f]{8}")

        /** Whether [name] can be stored as 双拼's scheme: the app's own, or the id of one of the user's. */
        fun isScheme(name: String): Boolean = name in SCHEMES || isOwnScheme(name)

        fun isOwnScheme(name: String): Boolean = name in READY_MADE || OWN.matches(name)
    }
}

/** 性能档位, by config [key]: how much of the sentence models pinyin runs; 自动 is the host's to resolve (`ModelChoice`), so it never reaches an engine. */
enum class ModelLevel(val key: String) {
    /** The decoder's n-gram alone. */
    LOW("Low"),

    /** Plus the small sentence model at every key. */
    MEDIUM("Medium"),

    /** Plus the large one where the small one is unsure, within the key. */
    HIGH("High"),
}

/** A table's settings under libime table's keys; null keeps the table's own. */
data class TableSettings(
    val autoSelect: Boolean? = null,
    val hint: Boolean? = null,
    /** What 0.7.3's 调频 left, no setting now: the engine moves the tables' old firsts by it, and tells whom it was off. */
    val orderByUse: Boolean? = null,
    val keyLabels: KeyLabels? = null,
    /** 顶字: a key that cannot go on commits the first candidate. */
    val topOnNext: Boolean? = null,
    /** 整句连打: codes typed on end are a sentence. 五笔's and 五笔拼音's, each its own. */
    val sentence: Boolean? = null,
) {
    companion object {
        const val AUTO_SELECT = "AutoSelect"
        const val HINT = "Hint"
        const val ORDER_POLICY = "OrderPolicy"

        const val KEY_LABELS = "KeyLabels"
        const val TOP_ON_NEXT = "TopOnNext"
        const val SENTENCE = "Sentence"

        /** [ORDER_POLICY] on (Fast orders by use too). */
        const val ORDER_BY_USE = "Freq"

        /** Every table's settings. 自动造词's two keys and OfferWords are gone: an older config's are ignored and fcitx drops them at its next save. */
        val KEYS = setOf(AUTO_SELECT, TOP_ON_NEXT, HINT)
    }
}
