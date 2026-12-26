/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** As the host reads it at start. */
private fun settingsOf(text: String) = EngineOptions().apply { load(text) }.toSettings(ModelLevel.HIGH)

/** What the golden files don't say outright: the settings the engine reads, the default rule, pages. */
class EngineOptionsTest {

    @Test
    fun `the settings are what the engine reads`() {
        val options = EngineOptions().apply {
            load("PageSize=5\nModelLevel=Low\nSpacePicksPrediction=True\n[Fuzzy]\nL_N=True\nNG_GN=False\n[Wubi]\nOrderPolicy=Freq\nHint=False\nOfferWords=False\n")
        }
        val settings = options.toSettings(ModelLevel.HIGH)
        assertEquals(5, settings.pageSize)
        assertEquals(ModelLevel.LOW, settings.modelLevel)
        assertEquals(setOf(Fuzzy.L_N), settings.fuzzy)
        assertFalse(settings.typos)
        assertTrue(settings.spacePicksPrediction)
        assertFalse(settingsOf("").spacePicksPrediction)
        assertEquals(TableSettings(autoSelect = true, hint = false, orderByUse = true, keyLabels = KeyLabels.NONE, topOnNext = true, sentence = false), settings.tables["Wubi"])
        // every table's settings are pushed, defaults too, and 笔画's
        assertEquals(InputMethodCatalog.TABLES.values.map { it.group }.toSet() + EngineSettings.STROKE_GROUP, settings.tables.keys)
        assertEquals(TableSettings(orderByUse = true), settings.tables[EngineSettings.STROKE_GROUP])
        assertEquals(TableSettings(true, false, false, KeyLabels.NAMES, topOnNext = true), settings.tables["Cangjie"])
        // a table with no roots has nothing of them to set
        assertNull(settings.tables["Erbi"]?.keyLabels)
        assertEquals(true, settingsOf("[Wubi]\nOrderPolicy=Fast\n").tables["Wubi"]?.orderByUse)
        assertEquals(false, settingsOf("[Wubi]\nOrderPolicy=Sometimes\n").tables["Wubi"]?.orderByUse)
    }

    @Test
    fun `each correction is read by its own key`() {
        fun corrections(s: EngineSettings) = listOf(s.typos, s.keyTwice, s.keyMissed, s.keysSwapped)
        assertEquals(listOf(true, false, false, false), corrections(settingsOf("")))
        listOf("KEY_TWICE", "KEY_MISSED", "KEYS_SWAPPED").forEachIndexed { i, key ->
            assertEquals(key, listOf(false, i == 0, i == 1, i == 2), corrections(settingsOf("[Fuzzy]\nNG_GN=False\n$key=True\n")))
        }
    }

    @Test
    fun `a config from before TopOnNext keeps 顶字 as AutoSelect had it, a page sets the two apart`() {
        val old = settingsOf("[Wubi]\nAutoSelect=False\n[Erbi]\nAutoSelect=True\n").tables
        assertEquals(false to false, old.getValue("Wubi").let { it.autoSelect to it.topOnNext })
        assertEquals(true to true, old.getValue("Erbi").let { it.autoSelect to it.topOnNext })
        assertEquals(false to true, settingsOf("[Wubi]\nAutoSelect=False\nTopOnNext=True\n").tables.getValue("Wubi").let { it.autoSelect to it.topOnNext })
        val options = EngineOptions().apply { setPage(InputMethodCatalog.WUBI, IniFile.read("AutoSelect=False\n")) }
        assertEquals(false to true, options.toSettings(ModelLevel.HIGH).tables.getValue("Wubi").let { it.autoSelect to it.topOnNext })
        assertEquals("False", EngineOptions().apply { load(options.text()) }["Wubi/AutoSelect"])
        assertEquals("True", EngineOptions().apply { load(options.text()) }["Wubi/TopOnNext"])
    }

    @Test
    fun `settings missing or unreadable are the defaults`() {
        val defaults = settingsOf("")
        // 双拼's the app's default, 小鹤, not the engine's own (SchemeMigration)
        assertEquals(EngineSettings().copy(tables = defaults.tables, shuangpin = EngineSettings.XIAOHE), defaults)
        assertEquals(defaults, settingsOf("ShuangpinProfile=Custom\nPageSize=99\nPrediction=1\n=x\n[Fuzzy]\nL_N=yes\n"))
        assertEquals(EngineSettings.MS, settingsOf("ShuangpinProfile=MS\n").shuangpin)
        for (level in ModelLevel.entries) assertEquals(defaults.copy(modelLevel = level), settingsOf("ModelLevel=${level.key}\n"))
        assertEquals(ModelChoice.AUTO.key, EngineOptions().apply { load("ModelLevel=Max\n") }[EngineSettings.MODEL_LEVEL])
        // the switch before the levels is not carried over: no one used it but us
        assertEquals(ModelChoice.AUTO.key, EngineOptions().apply { load("SentenceModel=False\n") }[EngineSettings.MODEL_LEVEL])
        // read for the keyboard: 九键英文 spells a letter at a time where English suggests nothing
        assertFalse(settingsOf("EnglishSuggest=False\n").englishSuggest)
        assertTrue(settingsOf("EnglishSuggest=maybe\n").englishSuggest)
        assertFalse(settingsOf("Chaizi=False\n").chaizi)
        assertFalse(settingsOf("BuiltInPhrases=False\n").builtInPhrases)
        assertFalse(settingsOf("Emoji=False\n").emoji)
    }

    @Test
    fun `a default not written follows a change of default`() {
        // a default is written commented, so the file says nothing of it
        val text = EngineOptions().apply { load("ModelLevel=Medium\n") }.text()
        assertTrue("# PageSize=7" in text.lines())
        assertEquals(listOf("ModelLevel=Medium"), text.lines().filter { it.isNotEmpty() && !it.startsWith("#") })
        assertTrue(IniFile.read(text).find("PageSize") == null)
    }

    // the old default, high, was written commented: untouched and chosen high alike go to 自动; low and medium stay
    @Test
    fun `the level is the device's unless one was chosen`() {
        fun read(text: String) = EngineOptions().apply { load(text) }.toSettings(ModelLevel.MEDIUM).modelLevel
        assertRows(
            listOf(
                "" to ModelLevel.MEDIUM,
                "# ModelLevel=High\n" to ModelLevel.MEDIUM,
                "ModelLevel=Medium\n" to ModelLevel.MEDIUM,
                "ModelLevel=Low\n" to ModelLevel.LOW,
                "ModelLevel=High\n" to ModelLevel.HIGH,
                "ModelLevel=Foo\n" to ModelLevel.MEDIUM,
                "ModelLevel=Auto\n" to ModelLevel.MEDIUM,
            ),
            { it.first },
        ) { (text, level) -> assertEquals(level, read(text)) }
        assertEquals(ModelLevel.LOW, EngineOptions().toSettings(ModelLevel.LOW).modelLevel)
        assertEquals(ModelLevel.HIGH, EngineOptions().apply { load("ModelLevel=High\n") }.toSettings(ModelLevel.LOW).modelLevel)
        assertEquals(ModelChoice.AUTO.key, EngineOptions().apply { load("# ModelLevel=High\n") }[EngineSettings.MODEL_LEVEL])
    }

    // so 0.6.2 reads its own default, high, after a downgrade
    @Test
    fun `auto is saved commented, a chosen level written`() {
        val auto = EngineOptions().apply { load("ModelLevel=Auto\n") }.text().lines()
        assertTrue(auto.toString(), "# ModelLevel=Auto" in auto)
        assertFalse(auto.toString(), auto.any { it.startsWith("ModelLevel=") })
        assertTrue("ModelLevel=High" in EngineOptions().apply { load("ModelLevel=High\n") }.text().lines())
        assertEquals(ModelChoice.HIGH, ModelChoice.of("High"))
        assertEquals(ModelChoice.AUTO, ModelChoice.of("high"))
        assertEquals(ModelChoice.AUTO, ModelChoice.entries.first())
    }

    @Test
    fun `a bad value falls back to the default, not to the nearest`() {
        // Configuration: an unmarshall failure resets
        val options = EngineOptions().apply { load("PageSize=11\n") }
        assertEquals("7", options["PageSize"])
    }

    @Test
    fun `a table's group missing takes the table's defaults, one there a fresh group's`() {
        // a full load starts a sub-configuration fresh; reset() is engineTable(hint)
        assertEquals("False", EngineOptions().apply { load("") }["Cangjie/Hint"])
        assertEquals("True", EngineOptions().apply { load("[Cangjie]\nAutoSelect=False\n") }["Cangjie/Hint"])
    }

    @Test
    fun `what a table's keys show defaults to its preset's, in an older config's group too`() {
        // v0.4's config: a 仓颉 group of its own (its AutoSelect changed), no KeyLabels in it
        for (text in listOf("", "[Cangjie]\nAutoSelect=False\n", "[Wubi]\nHint=False\n")) {
            val settings = settingsOf(text)
            assertEquals(text, KeyLabels.NAMES, settings.tables["Cangjie"]?.keyLabels)
            assertEquals(text, KeyLabels.NONE, settings.tables["Wubi"]?.keyLabels)
        }
        assertEquals(KeyLabels.ROOTS, settingsOf("[Wubi]\nKeyLabels=Roots\n").tables["Wubi"]?.keyLabels)
        assertEquals(KeyLabels.NONE, settingsOf("[Cangjie]\nKeyLabels=None\n").tables["Cangjie"]?.keyLabels)
        // a table's page sets it in its group
        val options = EngineOptions()
        assertTrue(options.setPage("engine-wubi", IniFile.read("KeyLabels=Names\n")))
        assertEquals("Names", options["Wubi/KeyLabels"])
        assertEquals("None", options["WubiPinyin/KeyLabels"])
        assertNull(options["Erbi/KeyLabels"])
    }

    @Test
    fun `a page saves only what it has, a table's own keys into its group`() {
        val options = EngineOptions()
        val page = IniFile.read("Hint=False\nPageSize=4\n")
        assertTrue(options.setPage("engine-wubi", page))
        assertEquals("False", options["Wubi/Hint"])
        assertEquals("4", options["PageSize"])
        assertEquals("True", options["Prediction"])
        assertFalse(options.setPage("not-an-im", page))
        assertNull(options.page("not-an-im"))
    }

    // one version for 五笔 and 五笔拼音, on both pages; 86 till set, an unknown value 86
    @Test
    fun `wubi's version is 86 till set and one for both wubi pages`() {
        assertFalse(EngineOptions().toSettings(ModelLevel.HIGH).wubi98)
        assertTrue(settingsOf("WubiVersion=98\n").wubi98)
        assertFalse(settingsOf("WubiVersion=99\n").wubi98)
        val options = EngineOptions()
        assertTrue(options.setPage("engine-wubipinyin", IniFile.read("WubiVersion=98\n")))
        assertEquals("98", options.page("engine-wubi")?.find("WubiVersion")?.value)
        assertNull(options.page("engine-cangjie")?.find("WubiVersion"))
        assertTrue("WubiVersion=98" in options.text())
        // the default is not written: an 86 user's file stays as it was
        assertFalse("WubiVersion" in EngineOptions().text().lines().filterNot { it.startsWith("#") })
    }

    @Test
    fun `an unknown key is gone at the next save`() {
        val text = EngineOptions().apply { load("Unknown=1\n[Wubi]\nAutoPhraseLength=4\n") }.text()
        assertFalse("Unknown" in text)
        assertFalse("AutoPhraseLength" in text)
    }

    @Test
    fun candidateReadingIsOffTillSetAndAnUnknownStyleIsOff() {
        assertEquals(ReadingStyle.OFF, EngineOptions().toSettings(ModelLevel.HIGH).candidateReading)
        assertEquals(ReadingStyle.ZHUYIN, EngineOptions().apply { load("CandidateReading=Zhuyin\n") }.toSettings(ModelLevel.HIGH).candidateReading)
        assertEquals("Off", EngineOptions().apply { load("CandidateReading=Ruby\n") }["CandidateReading"])
    }

    // 笔画筛选方式: 首字 till set, an unknown value 首字
    @Test
    fun strokeModeIsHeadTillSetAndAnUnknownValueIsHead() {
        assertEquals(EngineSettings.STROKE_HEAD, EngineOptions().toSettings(ModelLevel.HIGH).strokeMode)
        assertEquals(EngineSettings.STROKE_PER_CHAR, EngineOptions().apply { load("StrokeMode=PerChar\n") }.toSettings(ModelLevel.HIGH).strokeMode)
        assertEquals(EngineSettings.STROKE_HEAD, EngineOptions().apply { load("StrokeMode=Tail\n") }.toSettings(ModelLevel.HIGH).strokeMode)
        assertEquals(EngineSettings.STROKE_PER_CHAR, EngineOptions().apply { load("ToneMode=Tail\n") }.toSettings(ModelLevel.HIGH).toneMode)
        assertEquals(EngineSettings.STROKE_ANY, EngineOptions().apply { load("ToneMode=Any\n") }.toSettings(ModelLevel.HIGH).toneMode)
        assertEquals(EngineSettings.STROKE_ANY, EngineOptions().apply { load("AuxCodeMode=Any\n") }.toSettings(ModelLevel.HIGH).auxMode)
    }

    // a file of before 0.8.1 has neither line: 形 as it was, 双拼's last keys pinyin alone
    @Test
    fun theTwoWaysIntoTheAuxCodeAreSwitchedApart() {
        fun ways(text: String) = EngineOptions().apply { load(text) }.toSettings(ModelLevel.HIGH).run { auxButton to auxDirect }
        assertEquals(true to false, ways("AuxCode=Ziranma\n"))
        assertEquals(true to true, ways("AuxCodeDirect=True\n"))
        assertEquals(false to true, ways("AuxCodeButton=False\nAuxCodeDirect=True\n"))
        assertEquals(false to false, ways("AuxCodeButton=False\nAuxCodeDirect=Maybe\n"))
    }

    // 首页至少几个单字: 2 till set (a 0.6.0 file has no line), 0 to 5 as stored, anything else 2
    @Test
    fun strokeSinglesAreTwoTillSetAndAValueOutOfRangeIsTwo() {
        assertEquals(2, EngineOptions().toSettings(ModelLevel.HIGH).strokeSingles)
        assertEquals(0, EngineOptions().apply { load("StrokeSingles=0\n") }.toSettings(ModelLevel.HIGH).strokeSingles)
        assertEquals(5, EngineOptions().apply { load("StrokeSingles=5\n") }.toSettings(ModelLevel.HIGH).strokeSingles)
        val bad = listOf("9" to "above 5", "x" to "not a number", "-1" to "below 0", "" to "empty")
        assertRows(bad, { (value, why) -> "StrokeSingles=$value, $why: 2" }) { (value, _) ->
            assertEquals(2, EngineOptions().apply { load("StrokeSingles=$value\n") }.toSettings(ModelLevel.HIGH).strokeSingles)
        }
    }

    // an older config has no key: the code stays pinyin
    @Test
    fun shuangpinKeysShownIsOffTillSetAndOnTheShuangpinPage() {
        assertEquals(false, EngineOptions().toSettings(ModelLevel.HIGH).shuangpinKeysShown)
        assertEquals(true, EngineOptions().apply { load("ShuangpinKeysShown=True\n") }.toSettings(ModelLevel.HIGH).shuangpinKeysShown)
        assertEquals(false, EngineOptions().apply { load("ShuangpinKeysShown=x\n") }.toSettings(ModelLevel.HIGH).shuangpinKeysShown)
        val options = EngineOptions()
        assertTrue(options.setPage(InputMethodCatalog.SHUANGPIN, ConfigTree.of(mapOf(EngineSettings.SHUANGPIN_KEYS_SHOWN to "True"))))
        assertEquals(true, options.toSettings(ModelLevel.HIGH).shuangpinKeysShown)
        assertEquals("True", options.page(InputMethodCatalog.SHUANGPIN)!!.leaves()[EngineSettings.SHUANGPIN_KEYS_SHOWN])
    }

    // 简拼: on till set (an older file, a backup made before it, has no line), off as saved, on the pinyin page
    @Test
    fun abbreviationsAreOnTillSetAndSavedOff() {
        assertEquals(true, EngineOptions().toSettings(ModelLevel.HIGH).abbreviations)
        assertEquals(true, EngineOptions().apply { load("LatinWords=False\n") }.toSettings(ModelLevel.HIGH).abbreviations)
        val off = EngineOptions().apply { load("Abbreviations=False\n") }
        assertEquals(false, off.toSettings(ModelLevel.HIGH).abbreviations)
        assertTrue(off.text(), "Abbreviations=False" in off.text())
        assertEquals(false, EngineOptions().apply { load(off.text()) }.toSettings(ModelLevel.HIGH).abbreviations)
        val options = EngineOptions()
        assertTrue(options.setPage(InputMethodCatalog.PINYIN, ConfigTree.of(mapOf(EngineSettings.ABBREVIATIONS to "False"))))
        assertEquals(false, options.toSettings(ModelLevel.HIGH).abbreviations)
    }

    // 拆字 is one switch for full pinyin and 双拼: the old 双拼 拆字 key is not read, and goes at the next save
    @Test
    fun chaiziIsOneSwitchAndTheOldShuangpinOneIsDropped() {
        val old = EngineOptions().apply { load("ShuangpinChaizi=False\n") }
        assertEquals(true, old.toSettings(ModelLevel.HIGH).chaizi)
        assertFalse(old.text(), "ShuangpinChaizi" in old.text())
        val off = EngineOptions().apply { load("Chaizi=False\n") }.toSettings(ModelLevel.HIGH)
        assertEquals(false, off.chaizi)
        assertFalse("ShuangpinChaizi" in EngineOptions().page(InputMethodCatalog.SHUANGPIN)!!.leaves())
        assertEquals("True", EngineOptions().page(InputMethodCatalog.PINYIN)!!.leaves()[EngineSettings.CHAIZI])
    }

}
