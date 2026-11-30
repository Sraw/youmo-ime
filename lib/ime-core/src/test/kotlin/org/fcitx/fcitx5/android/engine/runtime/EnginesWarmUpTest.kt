/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.FileNotFoundException
import java.io.IOException
import java.nio.ByteBuffer
import java.util.concurrent.Executor

/** What [Engines] reads ahead of the first keys: pinyin's data as a field starts, English's as its session is made. */
class EnginesWarmUpTest : EnginesFixture() {

    // run when a test says, as a thread would run them some time later
    private val later = ArrayList<Runnable>()
    private val warmUps = Executor { later += it }

    // the steps' names of each warm-up handed so far (each counted for the idle signal: BackgroundWork)
    private fun handed() = later.map { handed ->
        val work = (handed as? BackgroundCount.Counted)?.work ?: handed
        (work as? WarmUp)?.names ?: throw AssertionError("not a warm-up's steps: $handed")
    }

    @Test
    fun pinyinsDataIsReadOffTheFcitxThreadOnceAsTheFirstFieldStarts() {
        val engines = Engines(::load, null, warmUps = warmUps)
        engines.context(InputMethodCatalog.T9, "")
        assertEquals(emptyList<String>(), loaded)
        assertEquals(1, later.size)
        // the nine keys' emoji and the parts' characters are read once a field starts, not at the first key
        engines.context(InputMethodCatalog.PINYIN, "你")
        assertEquals(2, later.size)
        engines.context(InputMethodCatalog.PINYIN, "")
        assertEquals(2, later.size)
        later.forEach { it.run() }
        assertEquals(listOf(InputMethodCatalog.PINYIN_DATA, InputMethodCatalog.EMOJI_DATA, InputMethodCatalog.CHAIZI_DATA), loaded)
        assertEquals(listOf("你", "拟"), engines.type(InputMethodCatalog.PINYIN, "ni").candidates)
    }

    /** The platform is handed a field's warm-ups as steps in order, on one thread: each reads what the one before it read. */
    @Test
    fun aFieldStartHandsThePlatformItsWarmUpAsStepsInOrder() {
        val engines = Engines(::load, null, warmUps = warmUps)
        engines.context(InputMethodCatalog.T9, "")
        engines.context(InputMethodCatalog.PINYIN, "")
        engines.context(InputMethodCatalog.WUBI, "")
        assertEquals(
            listOf(
                listOf(WarmUp.PINYIN_WORDS, WarmUp.LATIN_KEYS, WarmUp.CHAR_SYLLABLES, WarmUp.EMOJI),
                listOf(WarmUp.PINYIN_WORDS, WarmUp.LATIN_KEYS, WarmUp.CHAR_SYLLABLES, WarmUp.CHAIZI, WarmUp.CHAIZI_KEYS, WarmUp.CHAR_READINGS),
            ),
            handed(),
        )
        engines.type(InputMethodCatalog.ENGLISH, "y")
        assertEquals(listOf(WarmUp.ENGLISH), handed().last())
    }

    /** 中英混输's keys found before the first key: the nine keys' as a nine-key field starts, full pinyin's keyed keyboards' with it; once each. */
    @Test
    fun latinWordsKeysAreWarmedUpForTheKeyboardsAFieldMayType() {
        val engines = Engines(::load, null, warmUps = warmUps)
        engines.context(InputMethodCatalog.T9, "")
        engines.context(InputMethodCatalog.T9, "")
        engines.context(InputMethodCatalog.PINYIN, "")
        assertEquals(listOf(listOf(WarmUp.LATIN_KEYS)), handed().map { names -> names.filter { it == WarmUp.LATIN_KEYS } }.distinct())
        assertEquals(2, later.size)
        later.forEach { it.run() }
        val latin = engines.assets.latinWords
        for (keys in listOf(NineKeyLetters.STANDARD, NineKeyLetters.G14, NineKeyLetters.G18)) assertTrue(keys.tag(), latin.keyTrieBuilt(keys))
        // turned off: none
        later.clear()
        val off = Engines(::load, null, warmUps = warmUps).apply { settings = EngineSettings(latinWords = false) }
        off.context(InputMethodCatalog.T9, "")
        assertFalse(WarmUp.LATIN_KEYS in handed().single())
    }

    /** 拆字's tables of every grouped keyboard the input method types, before the first U: the nine keys by the user's letters; 乱序17 none. */
    @Test
    fun chaizisKeyedTablesAreBuiltForTheKeyboardsAFieldMayType() {
        val own = listOf("abcd", "efgh", "ijkl", "mnop", "qrst", "uvwx", "yz")
        val nine = NineKeyLetters.of(listOf("abc", "def", "ghi", "jkl", "mno", "pqrs", "tuvz", "wxy"))
        val engines = Engines(::load, null, warmUps = warmUps).apply { settings = EngineSettings(nineKeys = nine, ownKeys = own) }
        engines.context(InputMethodCatalog.PINYIN, "")
        assertTrue(WarmUp.CHAIZI_KEYS in handed().single())
        later.forEach { it.run() }
        val assets = engines.assets
        for (keys in listOf(nine, NineKeyLetters.G14, NineKeyLetters.G18, checkNotNull(NineKeyLetters.ownOf(own)))) assertTrue(keys.tag(), assets.keyedPartsBuilt(keys, null))
        assertFalse(assets.keyedPartsBuilt(NineKeyLetters.STANDARD, null))
        // the nine keys' Latin words by the user's letters too, in a full pinyin field
        assertTrue(assets.latinWords.keyTrieBuilt(nine))
        later.clear()
        val sp = Engines(::load, null, warmUps = warmUps)
        sp.context(InputMethodCatalog.SHUANGPIN, "")
        later.forEach { it.run() }
        val scheme = sp.settings.scheme
        for (keys in listOf(NineKeyLetters.G18, NineKeyLetters.G14, NineKeyLetters.NINE_SP)) assertTrue(keys.tag(), sp.assets.keyedPartsBuilt(keys, scheme))
        later.clear()
        val luan = Engines(::load, null, warmUps = warmUps).apply { settings = EngineSettings(shuangpin = EngineSettings.LUAN17) }
        luan.context(InputMethodCatalog.SHUANGPIN, "")
        assertFalse(WarmUp.CHAIZI_KEYS in handed().single())
        // off: none
        later.clear()
        val off = Engines(::load, null, warmUps = warmUps).apply { settings = EngineSettings(chaizi = false) }
        off.context(InputMethodCatalog.PINYIN, "")
        assertFalse(WarmUp.CHAIZI_KEYS in handed().single())
    }

    /** A table other schemes' pushed out is built again as the next field starts, not at the first U; one walk of the weights a warm-up. */
    @Test
    fun aChaiziTablePushedOutByOtherSchemesIsWarmedUpAgain() {
        val engines = Engines(::load, null, warmUps = warmUps)
        fun runAll() {
            later.forEach { it.run() }
            later.clear()
        }
        engines.context(InputMethodCatalog.PINYIN, "")
        runAll()
        assertEquals(1, engines.assets.weightWalks.get())
        // three tables each: nine past the eight kept
        for (scheme in listOf(EngineSettings.ZIRANMA, EngineSettings.XIAOHE)) {
            engines.settings = EngineSettings(shuangpin = scheme)
            engines.context(InputMethodCatalog.SHUANGPIN, "")
            runAll()
        }
        assertFalse(engines.assets.keyedPartsBuilt(NineKeyLetters.STANDARD, null))
        engines.settings = EngineSettings()
        engines.context(InputMethodCatalog.PINYIN, "")
        assertTrue(WarmUp.CHAIZI_KEYS in handed().single())
        runAll()
        assertTrue(engines.assets.keyedPartsBuilt(NineKeyLetters.STANDARD, null))
    }

    /** A table leaves the queue as its warm-up ends, not once seen built: else one built and pushed out, or never reached, is not handed again. */
    @Test
    fun aChaiziTableIsHandedAgainOnceItsWarmUpHasEndedHoweverItEnded() {
        fun runAll() {
            later.forEach { it.run() }
            later.clear()
        }
        // the next full pinyin field start, with the default table not built
        fun pinyinHandsItAgain(engines: Engines) {
            assertFalse(engines.assets.keyedPartsBuilt(NineKeyLetters.STANDARD, null))
            engines.settings = EngineSettings()
            engines.context(InputMethodCatalog.PINYIN, "")
            assertTrue(handed().toString(), handed().singleOrNull().orEmpty().contains(WarmUp.CHAIZI_KEYS))
            runAll()
            assertTrue(engines.assets.keyedPartsBuilt(NineKeyLetters.STANDARD, null))
        }
        assertRows(
            "two schemes' warm-ups queued behind it pushed it out before any field started again" to {
                later.clear()
                val engines = Engines(::load, null, warmUps = warmUps)
                engines.context(InputMethodCatalog.PINYIN, "")
                for (scheme in listOf(EngineSettings.ZIRANMA, EngineSettings.XIAOHE)) {
                    engines.settings = EngineSettings(shuangpin = scheme)
                    engines.context(InputMethodCatalog.SHUANGPIN, "")
                }
                runAll()
                pinyinHandsItAgain(engines)
            },
            "a step before it threw, so it never ran" to {
                later.clear()
                var fail = true
                val engines = Engines({ path ->
                    if (fail && path == InputMethodCatalog.PINYIN_DATA) {
                        fail = false
                        throw IOException(path)
                    }
                    load(path)
                }, null, warmUps = warmUps)
                engines.context(InputMethodCatalog.PINYIN, "")
                runAll()
                assertFalse(fail)
                pinyinHandsItAgain(engines)
            },
        )
    }

    /** 双拼's 18, 14 and nine keys' tries found before the first key. */
    @Test
    fun shuangpinWarmsUpItsGroupedKeysLatinWords() {
        val engines = Engines(::load, null, warmUps = warmUps)
        engines.context(InputMethodCatalog.SHUANGPIN, "")
        assertTrue(WarmUp.LATIN_KEYS in handed().single())
        later.forEach { it.run() }
        val latin = engines.assets.latinWords
        for (keys in listOf(NineKeyLetters.G14, NineKeyLetters.G18, NineKeyLetters.NINE_SP)) assertTrue(keys.tag(), latin.keyTrieBuilt(keys))
        // 乱序17's own keyboard types letters, never a keyed one's keys: none
        later.clear()
        val luan = Engines(::load, null, warmUps = warmUps).apply { settings = EngineSettings(shuangpin = EngineSettings.LUAN17) }
        luan.context(InputMethodCatalog.SHUANGPIN, "")
        assertFalse(WarmUp.LATIN_KEYS in handed().single())
    }

    /** One who types only English neither waits for pinyin's data nor holds its word index; a table reads by them. */
    @Test
    fun aFieldStartedInEnglishReadsNoPinyinATableDoes() {
        val engines = Engines(::load, null, warmUps = warmUps)
        engines.context(InputMethodCatalog.ENGLISH, "")
        assertEquals(emptyList<Runnable>(), later)
        assertEquals(emptyList<String>(), loaded)
        // a table ranks and learns by pinyin's words too (TableLanguage)
        engines.context(InputMethodCatalog.WUBI, "")
        assertEquals(1, later.size)
        // 双拼 adds its keys' Latin words, which a table has not
        engines.context(InputMethodCatalog.SHUANGPIN, "")
        assertEquals(2, later.size)
        assertTrue(WarmUp.LATIN_KEYS in handed().last())
    }

    /** What the settings turned off is not shown, so not read either. */
    @Test
    fun emojiAndCharactersByTheirPartsTurnedOffAreNotWarmedUp() {
        val engines = Engines(::load, null, warmUps = warmUps).apply { settings = EngineSettings(emoji = false, chaizi = false) }
        engines.context(InputMethodCatalog.PINYIN, "")
        later.single().run()
        assertEquals(listOf(InputMethodCatalog.PINYIN_DATA), loaded)
    }

    @Test
    fun englishIsWarmedUpOnceHoweverOftenItsSessionIsMade() {
        val engines = Engines(::load, null, warmUps = warmUps)
        engines.type(InputMethodCatalog.ENGLISH, "th")
        assertEquals(1, later.size)
        // a setting changed: the session made again, over English's data as read the first time
        engines.settings = EngineSettings(pageSize = 5)
        engines.type(InputMethodCatalog.ENGLISH, "th")
        assertEquals(1, later.size)
        later.single().run()
    }

    @Test
    fun aFieldStartedInFullPinyinWarmsEnglishUpOnlyForAWordLearned() {
        val none = Engines(::load, null, warmUps = warmUps)
        none.context(InputMethodCatalog.PINYIN, "", started = true)
        assertFalse(InputMethodCatalog.ENGLISH_DATA in loaded)
        val off = Engines(::load, null, warmUps = warmUps)
        assertTrue(off.addEnglishWord("youmo"))
        off.useHabits = false
        off.context(InputMethodCatalog.PINYIN, "", started = true)
        assertFalse(InputMethodCatalog.ENGLISH_DATA in loaded)
        later.clear()
        val learned = Engines(::load, null, warmUps = warmUps)
        assertTrue(learned.addEnglishWord("youmo"))
        learned.context(InputMethodCatalog.PINYIN, "", started = true)
        assertTrue(InputMethodCatalog.ENGLISH_DATA in loaded)
        // its index made off the fcitx thread, with pinyin's: however many tasks that takes
        assertTrue(later.isNotEmpty())
        later.forEach { it.run() }
        // English typed after reads nothing more: its index was made there
        val read = loaded.toList()
        assertTrue(learned.type(InputMethodCatalog.ENGLISH, "you").candidates.isNotEmpty())
        assertEquals(read, loaded)
    }

    /** Pinyin data that is not there, or that this build cannot read (a stale VERSION, say): a field starts all the same. */
    @Test
    fun pinyinDataThatCannotBeReadIsForPinyinsSessionToReport() {
        val missing = fieldStarted { if (it == InputMethodCatalog.PINYIN_DATA) throw FileNotFoundException(it) else load(it) }
        assertThrows(IOException::class.java) { missing.type(InputMethodCatalog.PINYIN, "n") }
        val stale = fieldStarted { if (it == InputMethodCatalog.PINYIN_DATA) ByteBuffer.wrap(byteArrayOf(1, 2, 3)) else load(it) }
        assertThrows(DataFormatException::class.java) { stale.type(InputMethodCatalog.PINYIN, "n") }
    }

    /** Whatever else reading it throws, a bug say: on the fcitx thread, as pinyin's session is made, it goes to the addon to log. */
    @Test
    fun whateverReadingPinyinsDataThrowsIsForPinyinsSessionToThrow() {
        val broken = fieldStarted { if (it == InputMethodCatalog.PINYIN_DATA) throw IllegalStateException(it) else load(it) }
        assertThrows(IllegalStateException::class.java) { broken.type(InputMethodCatalog.PINYIN, "n") }
    }

    // what the warm-up cannot read must not escape its thread, which on Android ends the app
    private fun fieldStarted(assets: (String) -> ByteBuffer): Engines {
        val engines = Engines(assets, null, warmUps = inPlace)
        engines.context(InputMethodCatalog.PINYIN, "")
        engines.type(InputMethodCatalog.ENGLISH, "youmo")
        assertEquals("youmo ", engines.onEvent(InputMethodCatalog.ENGLISH, EngineEvent.CHAR, ' '.code).commit)
        return engines
    }
}
