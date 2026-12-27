/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodSettings.Choice
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodSettings.Flags
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodSettings.Item
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodSettings.Section
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodSettings.Toggle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

internal val appInputMethods = InputMethodSettings.BUILT_IN

internal fun List<Item>.flat(): List<Item> = flatMap { if (it is Section) it.items.flat() else listOf(it) }

/** Whatever its kind: a kind added later is not skipped. */
internal fun keys(page: String): List<String> = InputMethodSettings.of(page)!!.flat().map {
    when (it) {
        is Toggle -> it.key
        is Flags -> it.key
        is InputMethodSettings.Titled -> it.key
        is Section -> error("$it")
    }
}

internal fun item(page: String, key: String) = InputMethodSettings.of(page)!!.flat().first {
    (it is Choice && it.key == key) || (it is Toggle && it.key == key)
}

class InputMethodSettingsTest {

    @Test
    fun everyInputMethodOfTheAppHasAPageAndOthersNone() {
        appInputMethods.forEach { assertNotNull(it, InputMethodSettings.of(it)) }
        assertNull(InputMethodSettings.of("keyboard-de"))
        assertNull(InputMethodSettings.of(InputMethodCatalog.HANDWRITING_RETIRED))
        // a route saved before opens 通用输入, where 停笔时间 went
        assertEquals(SettingsRoute.SharedInput, SettingsRoute.now(SettingsRoute.InputMethodConfig("手写", InputMethodCatalog.HANDWRITING_RETIRED)))
        val pinyin = SettingsRoute.InputMethodConfig("拼音", InputMethodCatalog.PINYIN)
        assertEquals(pinyin, SettingsRoute.now(pinyin))
        // a route 0.4 saved to 九键拼音 opens pinyin's page, not the tables' its engine- name would give
        assertSame(InputMethodSettings.of(InputMethodCatalog.PINYIN), InputMethodSettings.of(InputMethodCatalog.T9))
    }

    // held by hand to the names androidengine.cpp registers, so one BUILT_IN omits is not skipped everywhere
    @Test
    fun builtInIsEveryInputMethodTheEngineRegisters() {
        val registered = setOf(
            "engine-pinyin", "engine-shuangpin", "engine-wubi", "engine-cangjie",
            "engine-ziranma", "engine-erbi", "engine-wubipinyin", "engine-stroke", "keyboard-us"
        )
        assertEquals(registered, InputMethodSettings.BUILT_IN.toSet())
        assertEquals(registered.size, InputMethodSettings.BUILT_IN.size)
    }

    // a ListPreference shows nothing for a value not its own
    @Test
    fun anyValueStoredShowsAsOneOfTheChoices() {
        val stored = listOf("", "x", "-5", "-1", "0", "1", "4", "7", "100", "Fast", "Ziranma", "Alt")
        appInputMethods.forEach { page ->
            (InputMethodSettings.of(page)!! + InputMethodSettings.SHARED + InputMethodSettings.HARDWARE_KEYBOARD).flat().filterIsInstance<Choice>().forEach { choice ->
                stored.forEach { v ->
                    assertTrue("$page ${choice.key} $v", choice.nearest(v) in choice.values)
                }
                choice.values.forEach { assertEquals("$page ${choice.key}", it, choice.nearest(it)) }
            }
        }
    }

    @Test
    fun aTableHasNoAutoPhraseSettings() {
        // 自动造词 is gone: an older config's two keys are left, read by nothing
        for (im in InputMethodCatalog.TABLES.keys) {
            assertEquals(im, emptyList<String>(), keys(im).filter { it == "AutoPhraseLength" || it == "SaveAutoPhraseAfter" })
        }
    }

    private fun sharedKeys(): List<String> = InputMethodSettings.SHARED.flat().map {
        when (it) {
            is Toggle -> it.key
            is Flags -> it.key
            is InputMethodSettings.Titled -> it.key
            is Section -> error("$it")
        }
    }

    @Test
    @Uat("ST-353")
    fun theSharedOptionsAreOnTheSharedPageAlone() {
        val shared = listOf(
            AppPrefs.KEY_DRAWING, AppPrefs.STROKE_LIFT, AppPrefs.STROKE_PLAIN_KEYS, EngineSettings.STROKE_SINGLES, EngineSettings.STROKE_MODE, EngineSettings.TONE_MODE, AppPrefs.AUTO_PAIRS, AppPrefs.ENTER_SENDS, InputMethodSettings.ADDRESSES, AppPrefs.HANDWRITING_PAUSE,
            EngineSettings.PREDICTION, EngineSettings.SPACE_PICKS_PREDICTION, AppPrefs.DOUBLE_SPACE, EngineSettings.EMOJI, EngineSettings.SYMBOLS, EngineSettings.BUILT_IN_PHRASES, EngineSettings.MODEL_LEVEL, EngineSettings.CANDIDATE_READING,
            InputMethodSettings.CORRECTIONS, EngineSettings.LATIN_WORDS, EngineSettings.CHAIZI, EngineSettings.ABBREVIATIONS, EngineSettings.AUX_CODE, EngineSettings.AUX_BUTTON, EngineSettings.AUX_MODE, EngineSettings.AUX_DIRECT, AUX_CODE_IMPORT,
            EngineSettings.FUZZY, EngineSettings.FUZZY_EVEN,
        )
        assertEquals(shared, sharedKeys())
        appInputMethods.forEach { page ->
            assertEquals(page, emptySet<String>(), keys(page).toSet() intersect shared.toSet())
            assertFalse(page, EngineSettings.PAGE_SIZE in keys(page))
        }
        assertEquals(listOf(EngineSettings.PAGE_SIZE), InputMethodSettings.HARDWARE_KEYBOARD.flat().map { (it as Choice).key })
    }

    private val nineKeys = listOf(AppPrefs.T9_MULTI_TAP, InputMethodSettings.T9_LETTERS)

    @Test
    fun eachPageHasItsOwnOptionsAfterTheWayToTheSharedOnes() {
        val own = mapOf(
            InputMethodCatalog.PINYIN to listOf(AppPrefs.PINYIN_KEYBOARD) + nineKeys,
            InputMethodCatalog.SHUANGPIN to listOf(EngineSettings.SHUANGPIN_PROFILE, InputMethodSettings.SHUANGPIN_SCHEMES, AppPrefs.SHUANGPIN_KEYBOARD, EngineSettings.SHUANGPIN_KEYS_SHOWN, EngineSettings.SHUANGPIN_UNPAIRED_SLIPS),
            InputMethodCatalog.ENGLISH to listOf(
                AppPrefs.ENGLISH_KEYBOARD, AppPrefs.T9_ENGLISH_TYPING, *nineKeys.toTypedArray(),
                EngineSettings.ENGLISH_SUGGEST, EngineSettings.ENGLISH_AUTO_SPACE, AppPrefs.ENGLISH_AUTO_CAPS, InputMethodSettings.ENGLISH_WORDS,
            ),
            InputMethodCatalog.STROKE to emptyList(),
        ) + InputMethodCatalog.TABLES.mapValues { (_, method) ->
            TableSettings.KEYS.toList() + AppPrefs.TABLE_KEYBOARD_LAYOUT + InputMethodSettings.T9_LETTERS + listOfNotNull(TableSettings.KEY_LABELS.takeIf { method.keyLabels != null })
        }.mapValues { (im, keys) -> if (im == InputMethodCatalog.WUBI || im == InputMethodCatalog.WUBI_PINYIN) keys + EngineSettings.WUBI_VERSION else keys }
            .mapValues { (im, keys) -> if (im == InputMethodCatalog.WUBI || im == InputMethodCatalog.WUBI_PINYIN) keys + TableSettings.SENTENCE else keys }
        assertEquals(appInputMethods.toSet(), own.keys)
        appInputMethods.forEach { page ->
            val keys = keys(page)
            assertEquals(page, InputMethodSettings.SHARED_LINK, keys.first())
            assertEquals(page, own.getValue(page).sorted(), keys.drop(1).sorted())
            val link = InputMethodSettings.of(page)!!.first() as InputMethodSettings.Page
            assertEquals(SettingsRoute.SharedInput, link.route)
        }
    }

    @Test
    fun eachSharedOptionSaysWhichInputMethodsItIsNoUseTo() {
        val rows = InputMethodSettings.SHARED.flat()
        fun notFor(key: String): List<String> = when (val row = rows.single { (it is Toggle && it.key == key) || (it is InputMethodSettings.Titled && it.key == key) || (it is Flags && it.path == key) }) {
            is Toggle -> row.notFor
            is InputMethodSettings.Titled -> row.notFor
            else -> error("$row")
        }
        // one list whose choices reach different input methods: said in the docs, not under it
        // 笔画's keys are strokes: nothing is drawn over them, though 展开候选's bar filters there as elsewhere
        listOf(AppPrefs.KEY_DRAWING, AppPrefs.STROKE_LIFT, AppPrefs.STROKE_PLAIN_KEYS).forEach { assertEquals(it, listOf(InputMethodCatalog.STROKE), notFor(it)) }
        assertEquals(emptyList<String>(), notFor(EngineSettings.STROKE_SINGLES))
        assertEquals(emptyList<String>(), notFor(AppPrefs.AUTO_PAIRS))
        // the section says English for all of it: under a row, only an exception
        assertEquals(emptyList<String>(), notFor(EngineSettings.PREDICTION))
        assertEquals(emptyList<String>(), notFor(EngineSettings.EMOJI))
        assertEquals(emptyList<String>(), notFor(EngineSettings.SYMBOLS))
        assertEquals(emptyList<String>(), notFor(EngineSettings.BUILT_IN_PHRASES))
        assertEquals(emptyList<String>(), notFor(EngineSettings.MODEL_LEVEL))
        // 注音's keys have no letters to type a code by
        val zhuyin = listOf(InputMethodCatalog.ZHUYIN_NINE, InputMethodCatalog.ZHUYIN)
        assertEquals(zhuyin, notFor(EngineSettings.AUX_CODE))
        assertEquals(zhuyin, notFor(EngineSettings.AUX_MODE))
        assertEquals(zhuyin, notFor(EngineSettings.AUX_BUTTON))
        // its summary says the one keyboard it is for
        assertEquals(emptyList<String>(), notFor(EngineSettings.AUX_DIRECT))
        // u and v are both on 8: only that pair is no use to the nine keys
        val (corrections, fuzzy) = rows.filterIsInstance<Flags>()
        assertEquals(emptyMap<String, List<String>>(), corrections.notFor)
        assertEquals(mapOf(Fuzzy.V_U.name to listOf(InputMethodCatalog.T9, InputMethodCatalog.SHUANGPIN_NINE)), fuzzy.notFor)
        // an unknown one would be said by its id
        val named = appInputMethods.toSet() + InputMethodCatalog.T9 + InputMethodCatalog.PINYIN_KEYS18 + InputMethodCatalog.PINYIN_KEYS +
            InputMethodCatalog.SHUANGPIN_KEYS18 + InputMethodCatalog.SHUANGPIN_KEYS14 + InputMethodCatalog.SHUANGPIN_NINE +
            InputMethodCatalog.ZHUYIN_NINE + InputMethodCatalog.ZHUYIN
        rows.forEach { row ->
            val all = when (row) {
                is Toggle -> row.notFor
                is InputMethodSettings.Titled -> row.notFor
                is Flags -> row.notFor.values.flatten()
                else -> emptyList()
            }
            assertTrue("$all", named.containsAll(all))
        }
    }

    // one the engine adds gets a row
    @Test
    fun everyFuzzyPairAndTableOptionOfTheEngineHasARow() {
        val (corrections, fuzzy) = InputMethodSettings.SHARED.flat().filterIsInstance<Flags>()
        assertEquals(EngineSettings.FUZZY, fuzzy.path)
        assertEquals(EngineSettings.FUZZY, corrections.path)
        assertEquals(
            listOf(EngineSettings.TYPOS, EngineSettings.KEY_TWICE, EngineSettings.KEY_MISSED, EngineSettings.KEYS_SWAPPED),
            corrections.flags.map { it.name },
        )
        assertEquals(Fuzzy.entries.map { it.name }.sorted(), fuzzy.flags.map { it.name }.sorted())
        assertEquals((TableSettings.KEYS + TableSettings.KEY_LABELS + EngineSettings.WUBI_VERSION + TableSettings.SENTENCE).sorted(), keys("engine-wubi").filter { it !in listOf(InputMethodSettings.SHARED_LINK, AppPrefs.TABLE_KEYBOARD_LAYOUT, InputMethodSettings.T9_LETTERS) }.sorted())
    }

    // the text pack's tables are refused while it lacks them; 自然码's and the user's own never are
    @Test
    @Uat("PY-431")
    fun anAuxCodeOfTheTextPacksNeedsItsTable() {
        val aux = InputMethodSettings.SHARED.flat().filterIsInstance<Choice>().single { it.key == EngineSettings.AUX_CODE }
        val packed = EngineSettings.AUX_CODES - listOf(EngineSettings.AUX_OFF, EngineSettings.AUX_ZIRANMA, EngineSettings.AUX_IMPORTED)
        val was = auxCodesLacking
        try {
            auxCodesLacking = { packed }
            assertEquals(packed, aux.values.filter { aux.refused(it) != null })
            auxCodesLacking = { emptyList() }
            assertTrue(aux.values.none { aux.refused(it) != null })
        } finally {
            auxCodesLacking = was
        }
        assertEquals("a later version's", EngineSettings.AUX_OFF, aux.nearest("NewerThanThis"))
    }

    // one choice on both 五笔 pages; 98 refused while the text pack lacks its tables
    @Test
    fun wubisVersionIsOneChoiceAnd98NeedsTheTextPacksTables() {
        val version = item(InputMethodCatalog.WUBI, EngineSettings.WUBI_VERSION) as Choice
        assertSame(version, item(InputMethodCatalog.WUBI_PINYIN, EngineSettings.WUBI_VERSION))
        assertEquals(listOf("86", "98"), version.values)
        assertEquals("86", version.nearest(""))
        val was = InputMethodSettings.wubi98Here
        try {
            InputMethodSettings.wubi98Here = { false }
            assertNotNull(version.refused("98"))
            assertNull(version.refused("86"))
            InputMethodSettings.wubi98Here = { true }
            assertNull(version.refused("98"))
        } finally {
            InputMethodSettings.wubi98Here = was
        }
        assertFalse(EngineSettings.WUBI_VERSION in keys(InputMethodCatalog.CANGJIE))
    }

    @Test
    fun pinyinsKeyboardIsItsFirstOwnRow() {
        assertEquals(AppPrefs.PINYIN_KEYBOARD, keys(InputMethodCatalog.PINYIN)[1])
    }

    // one switch for full pinyin's and 双拼's every keyboard: 注音 has no U to start it
    @Test
    @Uat("ST-253")
    fun chaiziIsOneSharedSwitchNoUseToZhuyinAlone() {
        val shared = InputMethodSettings.SHARED.flat().filterIsInstance<Toggle>().associateBy { it.key }
        assertEquals(listOf(InputMethodCatalog.ZHUYIN_NINE, InputMethodCatalog.ZHUYIN), shared.getValue(EngineSettings.CHAIZI).notFor)
        for (im in listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN)) assertFalse(im, EngineSettings.CHAIZI in keys(im))
        // beside 中英混输
        val pinyin = InputMethodSettings.SHARED.flat().map { (it as? Toggle)?.key }
        assertEquals(pinyin.indexOf(EngineSettings.LATIN_WORDS) + 1, pinyin.indexOf(EngineSettings.CHAIZI))
    }

    // one value for full pinyin and 双拼, kept where the pinyin page had it: on the shared page, on neither's own
    @Test
    fun latinWordsAreSharedByPinyinAndShuangpinAndNoUseToZhuyin() {
        val shared = InputMethodSettings.SHARED.flat().filterIsInstance<Toggle>().associateBy { it.key }
        // Latin words go on every keyboard's keys, 双拼's nine too: 注音 has no letters to spell them
        assertEquals(listOf(InputMethodCatalog.ZHUYIN_NINE, InputMethodCatalog.ZHUYIN), shared.getValue(EngineSettings.LATIN_WORDS).notFor)
        for (im in listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN)) assertFalse(im, EngineSettings.LATIN_WORDS in keys(im))
    }
}
