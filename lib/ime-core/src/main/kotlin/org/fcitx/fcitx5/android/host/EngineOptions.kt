/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.SchemeMigration
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy

/**
 * `conf/androidengine.conf`: the `AndroidEngineConfig` option table with fcitx's `Configuration` semantics, its
 * pages, partial saves and [toSettings]. A bad value falls back to its default, not the nearest; an unknown key
 * is dropped at the next save, as fcitx's `save()` writes only its options.
 */
class EngineOptions {

    sealed interface Kind {
        fun read(value: String): String?
    }

    /** `True` or `False` exactly. */
    data object Flag : Kind {
        override fun read(value: String) = value.takeIf { it == "True" || it == "False" }
    }

    /** `std::from_chars` (a leading `-`, digits, the rest ignored), then the range. */
    class Number(val range: IntRange) : Kind {
        override fun read(value: String): String? {
            var end = if (value.startsWith('-')) 1 else 0
            while (end < value.length && value[end] in '0'..'9') end++
            return value.substring(0, end).toIntOrNull()?.takeIf { it in range }?.toString()
        }
    }

    class Names(val names: List<String>) : Kind {
        override fun read(value: String) = value.takeIf { it in names }
    }

    /** 双拼's: the app's own, or the id of one of the user's. */
    object Scheme : Kind {
        override fun read(value: String) = value.takeIf(EngineSettings::isScheme)
    }

    class Option(val key: String, val kind: Kind, val default: String)

    /**
     * A sub-configuration option. Its [options]' defaults are a fresh sub-config's (what a bad item falls back to);
     * [defaults] are the option's own (`engineTable(hint)`), used when the file has no `[group]`.
     */
    class Group(val key: String, val options: List<Option>, val defaults: Map<String, String> = emptyMap()) {
        fun default(option: Option) = defaults[option.key] ?: option.default
    }

    // each option written once and shared by the pages
    private val shuangpin = Option(EngineSettings.SHUANGPIN_PROFILE, Scheme, EngineSettings.XIAOHE)
    private val pageSize = Option(EngineSettings.PAGE_SIZE, Number(EngineSettings.PAGE_SIZES), EngineSettings.DEFAULT_PAGE_SIZE.toString())
    private val prediction = Option(EngineSettings.PREDICTION, Flag, TRUE)
    private val spacePicks = Option(EngineSettings.SPACE_PICKS_PREDICTION, Flag, FALSE)
    private val emoji = Option(EngineSettings.EMOJI, Flag, TRUE)
    private val symbols = Option(EngineSettings.SYMBOLS, Flag, FALSE)
    private val chaizi = Option(EngineSettings.CHAIZI, Flag, TRUE)
    private val builtInPhrases = Option(EngineSettings.BUILT_IN_PHRASES, Flag, TRUE)
    private val modelLevel = Option(EngineSettings.MODEL_LEVEL, Names(ModelChoice.entries.map { it.key }), ModelChoice.AUTO.key)
    private val latinWords = Option(EngineSettings.LATIN_WORDS, Flag, TRUE)
    private val abbreviations = Option(EngineSettings.ABBREVIATIONS, Flag, TRUE)
    private val englishSuggest = Option(EngineSettings.ENGLISH_SUGGEST, Flag, TRUE)
    private val englishAutoSpace = Option(EngineSettings.ENGLISH_AUTO_SPACE, Flag, TRUE)
    private val candidateReading = Option(EngineSettings.CANDIDATE_READING, Names(ReadingStyle.entries.map { it.key }), ReadingStyle.OFF.key)
    private val strokeSingles = Option(EngineSettings.STROKE_SINGLES, Number(EngineSettings.STROKE_SINGLES_RANGE), EngineSettings.DEFAULT_STROKE_SINGLES.toString())
    private val filterWays = Names(listOf(EngineSettings.STROKE_HEAD, EngineSettings.STROKE_PER_CHAR, EngineSettings.STROKE_ANY))
    private val strokeMode = Option(EngineSettings.STROKE_MODE, filterWays, EngineSettings.STROKE_HEAD)
    private val auxCode = Option(EngineSettings.AUX_CODE, Names(EngineSettings.AUX_CODES), EngineSettings.AUX_OFF)
    private val auxMode = Option(EngineSettings.AUX_MODE, filterWays, EngineSettings.STROKE_HEAD)
    private val auxButton = Option(EngineSettings.AUX_BUTTON, Flag, TRUE)
    private val auxDirect = Option(EngineSettings.AUX_DIRECT, Flag, FALSE)
    private val toneMode = Option(EngineSettings.TONE_MODE, filterWays, EngineSettings.STROKE_PER_CHAR)
    private val shuangpinKeysShown = Option(EngineSettings.SHUANGPIN_KEYS_SHOWN, Flag, FALSE)
    private val unpairedSlips = Option(EngineSettings.SHUANGPIN_UNPAIRED_SLIPS, Flag, FALSE)
    private val wubiVersion = Option(EngineSettings.WUBI_VERSION, Names(listOf(EngineSettings.WUBI_86, EngineSettings.WUBI_98)), EngineSettings.WUBI_86)
    private val fuzzy = Group(
        EngineSettings.FUZZY,
        listOf(Option(EngineSettings.TYPOS, Flag, TRUE)) +
            (listOf(EngineSettings.KEY_TWICE, EngineSettings.KEY_MISSED, EngineSettings.KEYS_SWAPPED) + FUZZY_KEYS).map { Option(it, Flag, FALSE) },
    )

    private val fuzzyEven = Option(EngineSettings.FUZZY_EVEN, Flag, FALSE)

    // libime table's keys; the engine orders by use alike for Freq and Fast
    private val autoSelect = Option(TableSettings.AUTO_SELECT, Flag, TRUE)
    private val topOnNext = Option(TableSettings.TOP_ON_NEXT, Flag, TRUE)
    private val sentence = Option(TableSettings.SENTENCE, Flag, FALSE)
    private val hint = Option(TableSettings.HINT, Flag, TRUE)
    // 0.7.3's 调频, on no page now: kept for the engine to move its old firsts by, and to tell whom it was off
    private val orderPolicy = Option(TableSettings.ORDER_POLICY, Names(listOf(NO_ORDER, "Freq", "Fast")), NO_ORDER)
    private val tableOptions = listOf(autoSelect, topOnNext, hint, orderPolicy)

    // the app's own (仓颉, 五笔): what keys show of roots; the preset's by default even in a fresh group
    private fun keyLabels(default: KeyLabels) = Option(TableSettings.KEY_LABELS, Names(KeyLabels.entries.map { it.key }), default.key)

    // each table's group, named as androidengine.cpp lists them; 笔画's too, 调频 on at first
    private val tables: Map<String, Group> = InputMethodCatalog.TABLES.mapValues { (im, method) ->
        val labels = listOfNotNull(method.keyLabels?.let(::keyLabels))
        val options = tableOptions + labels + if (im in listOf(InputMethodCatalog.WUBI, InputMethodCatalog.WUBI_PINYIN)) listOf(sentence) else emptyList()
        Group(method.group, options, mapOf(TableSettings.HINT to flag(method.hint)))
    } + (InputMethodCatalog.STROKE to Group(EngineSettings.STROKE_GROUP, listOf(orderPolicy), mapOf(TableSettings.ORDER_POLICY to TableSettings.ORDER_BY_USE)))

    /** In order; the two `ExternalOption`s are never saved. Internal: the schema's test reads what is declared. */
    internal val entries: List<Any> = listOf(
        shuangpin, pageSize, prediction, spacePicks, emoji, chaizi, builtInPhrases, modelLevel, latinWords, fuzzy, englishSuggest, englishAutoSpace,
        candidateReading,
        strokeSingles, shuangpinKeysShown, abbreviations, wubiVersion, unpairedSlips, strokeMode, symbols, auxCode, auxMode, auxButton, auxDirect, toneMode, fuzzyEven,
    ) + tables.values

    private val values = HashMap<String, String>()

    init {
        reset()
    }

    private fun reset() {
        values.clear()
        for (entry in entries) {
            when (entry) {
                is Option -> values[entry.key] = entry.default
                is Group -> entry.options.forEach { values[path(entry, it)] = entry.default(it) }
            }
        }
    }

    /** At a path (`PageSize`, `Fuzzy/L_N`, `Wubi/Hint`); null where the table has none. */
    operator fun get(path: String): String? = values[path]

    val pageSizeValue: Int get() = values.getValue(pageSize.key).toInt()

    /** `AndroidEngine::suggestsEnglish`. */
    val suggestsEnglish: Boolean get() = values.getValue(englishSuggest.key) == TRUE

    /** Non-null: the config is to be written. */
    var schemeMigrated: String? = null
        private set

    /** As the addon does at start (not partial): what it does not say is the default. [upgrade]: from before 0.5, not yet settled. */
    fun load(text: String, upgrade: Boolean = false) {
        reset()
        val tree = IniFile.read(text)
        load(tree, partial = false)
        schemeMigrated = SchemeMigration.settle(tree.find(shuangpin.key)?.value, upgrade)
        schemeMigrated?.let { values[shuangpin.key] = it }
    }

    // Configuration::load over entries
    private fun load(tree: ConfigTree, partial: Boolean) {
        for (entry in entries) {
            when (entry) {
                is Option -> tree.find(entry.key)?.let { node ->
                    values[entry.key] = entry.kind.read(node.value) ?: entry.default
                }
                is Group -> tree.find(entry.key)?.let { node ->
                    // not partial, Option::unmarshall starts from a fresh sub-configuration
                    if (!partial) freshGroup(entry)
                    loadGroup(entry, node)
                    if (!partial) toppedAsBefore(entry, node)
                }
            }
        }
    }

    // AutoSelect once held 顶字 too: a config from before TopOnNext keeps what it did
    private fun toppedAsBefore(group: Group, node: ConfigTree) {
        if (node.find(autoSelect.key) == null || node.find(topOnNext.key) != null || topOnNext !in group.options) return
        values[path(group, topOnNext)] = values.getValue(path(group, autoSelect))
    }

    private fun freshGroup(group: Group) = group.options.forEach { values[path(group, it)] = it.default }

    // an item missing keeps what is there, a bad one resets to the fresh default
    private fun loadGroup(group: Group, node: ConfigTree) {
        for (option in group.options) {
            val item = node.find(option.key) ?: continue
            values[path(group, option)] = option.kind.read(item.value) ?: option.default
        }
    }

    /** `Configuration::save`, each item implicit at its default. */
    fun save(): ConfigTree = ConfigTree().also { tree ->
        for (entry in entries) {
            when (entry) {
                is Option -> tree[entry.key].also {
                    it.value = values.getValue(entry.key)
                    it.implicit = it.value == entry.default
                }
                is Group -> {
                    val node = tree[entry.key]
                    for (option in entry.options) {
                        node[option.key].also {
                            it.value = values.getValue(path(entry, option))
                            it.implicit = it.value == option.default && !topKeptApart(entry, option)
                        }
                    }
                    node.implicit = entry.options.all { values.getValue(path(entry, it)) == entry.default(it) }
                }
            }
        }
    }

    // written beside an AutoSelect off, so the next load does not take it for a config from before TopOnNext
    private fun topKeptApart(group: Group, option: Option) = option === topOnNext && values[path(group, autoSelect)] != TRUE

    /** As `safeSaveAsIni` writes it but for the description comments. */
    fun text(): String = IniFile.write(save())

    /** Every value, defaults too, [ModelChoice.AUTO] as [auto]; the nine keys' letters are the app's to merge in. */
    fun toSettings(auto: ModelLevel): EngineSettings {
        fun flag(path: String) = values.getValue(path) == TRUE
        return EngineSettings(
            shuangpin = values.getValue(shuangpin.key),
            shuangpinKeysShown = flag(shuangpinKeysShown.key),
            shuangpinUnpairedSlips = flag(unpairedSlips.key),
            fuzzy = Fuzzy.entries.filterTo(HashSet()) { values["${fuzzy.key}/${it.name}"] == TRUE },
            fuzzyEven = flag(fuzzyEven.key),
            typos = flag("${fuzzy.key}/${EngineSettings.TYPOS}"),
            keyTwice = flag("${fuzzy.key}/${EngineSettings.KEY_TWICE}"),
            keyMissed = flag("${fuzzy.key}/${EngineSettings.KEY_MISSED}"),
            keysSwapped = flag("${fuzzy.key}/${EngineSettings.KEYS_SWAPPED}"),
            prediction = flag(prediction.key),
            spacePicksPrediction = flag(spacePicks.key),
            emoji = flag(emoji.key),
            symbols = flag(symbols.key),
            chaizi = flag(chaizi.key),
            builtInPhrases = flag(builtInPhrases.key),
            pageSize = pageSizeValue,
            modelLevel = ModelChoice.of(values.getValue(modelLevel.key)).level ?: auto,
            latinWords = flag(latinWords.key),
            abbreviations = flag(abbreviations.key),
            tables = tables.values.associate { group ->
                group.key to TableSettings(
                    autoSelect = values["${group.key}/${autoSelect.key}"]?.let { it == TRUE },
                    topOnNext = values["${group.key}/${topOnNext.key}"]?.let { it == TRUE },
                    sentence = values["${group.key}/${sentence.key}"]?.let { it == TRUE },
                    hint = values["${group.key}/${hint.key}"]?.let { it == TRUE },
                    orderByUse = values.getValue(path(group, orderPolicy)) != NO_ORDER,
                    keyLabels = values["${group.key}/${TableSettings.KEY_LABELS}"]?.let(KeyLabels::of),
                )
            },
            englishSuggest = suggestsEnglish,
            englishAutoSpace = values.getValue(englishAutoSpace.key) == TRUE,
            candidateReading = ReadingStyle.of(values.getValue(candidateReading.key)),
            strokeSingles = values.getValue(strokeSingles.key).toInt(),
            strokeMode = values.getValue(strokeMode.key),
            auxCode = values.getValue(auxCode.key),
            auxMode = values.getValue(auxMode.key),
            auxButton = flag(auxButton.key),
            auxDirect = flag(auxDirect.key),
            toneMode = values.getValue(toneMode.key),
            wubi98 = values.getValue(wubiVersion.key) == EngineSettings.WUBI_98,
        )
    }

    /** `getConfigForInputMethod`: a table's own at the top beside the shared ones; null without a page. */
    fun page(im: String): ConfigTree? {
        val tree = ConfigTree()
        val table = tables[im]
        val shown = pageOf(im) ?: return null
        for (entry in shown) {
            when (entry) {
                is Option -> tree[entry.key].also {
                    it.value = values.getValue(entry.key)
                    it.implicit = it.value == entry.default
                }
                is Group -> {
                    val node = tree[entry.key]
                    entry.options.forEach { option ->
                        node[option.key].also {
                            it.value = values.getValue(path(entry, option))
                            it.implicit = it.value == option.default
                        }
                    }
                    node.implicit = entry.options.all { node[it.key].implicit }
                }
            }
        }
        // implicit against a fresh table config's defaults
        table?.options?.forEach { option ->
            tree[option.key].also {
                it.value = values.getValue(path(table, option))
                it.implicit = it.value == option.default
            }
        }
        return tree
    }

    /** One option by its path; a value it does not take is left out. */
    fun set(path: String, value: String) {
        val kind = entries.firstNotNullOfOrNull { entry ->
            when (entry) {
                is Option -> entry.kind.takeIf { entry.key == path }
                is Group -> entry.options.firstOrNull { path(entry, it) == path }?.kind
                else -> null
            }
        }
        kind?.read(value)?.let { values[path] = it }
    }

    /** `setConfigForInputMethod`, partial: a table's keys into its group, a bad value resets; false without a page. */
    fun setPage(im: String, page: ConfigTree): Boolean {
        if (pageOf(im) == null) return false
        tables[im]?.let { loadGroup(it, page) }
        load(page, partial = true)
        return true
    }

    // EnginePinyinPage and the others
    private fun pageOf(im: String): List<Any>? = when (im) {
        InputMethodCatalog.PINYIN -> listOf(pageSize, prediction, spacePicks, emoji, symbols, chaizi, builtInPhrases, modelLevel, latinWords, abbreviations, candidateReading, strokeSingles, strokeMode, auxCode, auxMode, auxButton, auxDirect, toneMode, fuzzyEven, fuzzy)
        // 简拼 read, not shown: it greys out unpaired slips
        InputMethodCatalog.SHUANGPIN -> listOf(shuangpin, pageSize, prediction, spacePicks, emoji, symbols, modelLevel, shuangpinKeysShown, abbreviations, unpairedSlips, fuzzy)
        InputMethodCatalog.ENGLISH -> listOf(englishSuggest, englishAutoSpace)
        // one version for both: 五笔拼音 98 is 五笔 98's table with pinyin
        InputMethodCatalog.WUBI, InputMethodCatalog.WUBI_PINYIN -> listOf(pageSize, prediction, spacePicks, emoji, symbols, modelLevel, wubiVersion)
        in tables -> listOf(pageSize, prediction, spacePicks, emoji, symbols, modelLevel)
        else -> null
    }

    private fun path(group: Group, option: Option) = "${group.key}/${option.key}"

    companion object {
        const val PATH = "conf/androidengine.conf"
        /** A flag's two values in a page's map (HostApi.imOptions). */
        const val TRUE = "True"
        const val FALSE = "False"
        private const val NO_ORDER = "No"

        // EngineFuzzyConfig's order after 纠错's
        private val FUZZY_KEYS = listOf(
            "V_U", "AN_ANG", "EN_ENG", "IAN_IANG", "IN_ING", "U_OU", "UAN_UANG", "C_CH", "F_H", "L_N", "L_R", "S_SH", "Z_ZH",
        )

        private fun flag(on: Boolean) = if (on) TRUE else FALSE
    }
}

/** 性能档位 as the config and the settings page have it; [AUTO], the device's, never reaches the engine ([EngineOptions.toSettings]). */
enum class ModelChoice(val key: String, val level: ModelLevel?) {
    AUTO("Auto", null),
    LOW("Low", ModelLevel.LOW),
    MEDIUM("Medium", ModelLevel.MEDIUM),
    HIGH("High", ModelLevel.HIGH),
    ;

    companion object {
        fun of(key: String): ModelChoice = entries.firstOrNull { it.key == key } ?: AUTO
    }
}
