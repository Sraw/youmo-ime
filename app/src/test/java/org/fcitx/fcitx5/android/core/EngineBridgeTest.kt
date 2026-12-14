/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.Looper
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.pinyin.CommonWordsManager
import org.fcitx.fcitx5.android.data.pinyin.CustomPhraseManager
import org.fcitx.fcitx5.android.data.pinyin.ImportedDictionaries
import org.fcitx.fcitx5.android.data.pinyin.MergedDictionary
import org.fcitx.fcitx5.android.data.pinyin.customphrase.PinyinCustomPhrase
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.replaceDirectory
import org.fcitx.fcitx5.android.debug.TestRustDoors
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.store.RecordStore
import org.fcitx.fcitx5.android.engine.store.Unsaved
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class EngineBridgeTest {

    private val bridge = EngineBridge()

    @get:Rule
    val folder = TemporaryFolder()

    private val email = PinyinCustomPhrase("yx", 1, "邮箱")
    private val phone = PinyinCustomPhrase("dh", 1, "电话")

    private fun phraseFile() = File(folder.root, "customphrase").also { CustomPhraseManager.save(listOf(email, phone), it) }

    @Test
    fun aPhrasePinnedFromTheKeyboardIsSavedAsTheEngineHasIt() {
        val file = phraseFile()
        val read = CustomPhrases.parse(file.readText())
        EngineBridge.savePhrases(read, read.pinned("yx", "信箱"), file)
        assertEquals(listOf(phone, PinyinCustomPhrase("yx", 1, "信箱"), email), CustomPhraseManager.load(file))
    }

    @Test
    fun whatTheEditorSavedSinceTheEngineReadTheFileIsKept() {
        val file = phraseFile()
        val read = CustomPhrases.parse(file.readText())
        // the editor adds a phrase and leaves before the engine is reloaded
        val mobile = PinyinCustomPhrase("sj", 1, "手机")
        CustomPhraseManager.saveOver(CustomPhraseManager.load(file), listOf(phone, email, mobile), file)
        val once = read.without("yx", "邮箱")
        EngineBridge.savePhrases(read, once, file)
        assertEquals(listOf(phone, mobile), CustomPhraseManager.load(file))
        EngineBridge.savePhrases(once, once.without("dh", "电话"), file)
        assertEquals(listOf(mobile), CustomPhraseManager.load(file))
    }

    @Test
    fun whatTheEditorDeletedSinceAKeyboardSaveStaysDeleted() {
        val file = phraseFile()
        val queued = ArrayList<Runnable>()
        val saves = EngineBridge.PhraseFile(file, file.readText(), true) { queued += it }
        val pinned = CustomPhrases.parse(file.readText()).pinned("yx", "信箱")
        saves.save(pinned)
        // on the executor, not the thread that takes the keys
        assertEquals(listOf(phone, email), CustomPhraseManager.load(file))
        queued.removeAt(0).run()
        assertEquals(listOf(phone, PinyinCustomPhrase("yx", 1, "信箱"), email), CustomPhraseManager.load(file))
        // the editor deletes the pinned phrase before the engine is reloaded
        CustomPhraseManager.saveOver(CustomPhraseManager.load(file), listOf(phone, email), file)
        saves.save(pinned.without("dh", "电话"))
        queued.removeAt(0).run()
        assertEquals(listOf(email), CustomPhraseManager.load(file))
    }

    @Test
    @Uat("WD-48")
    fun aKeyboardChangeNotSavedIsSavedWithTheNext() {
        val file = phraseFile()
        var told = 0
        val saves = EngineBridge.PhraseFile(file, file.readText(), true, unsaved = { told++ }) { it.run() }
        val pinned = CustomPhrases.parse(file.readText()).pinned("yx", "信箱")
        // where the new file is written first: the save fails
        val blocker = File(file.path + ".new").apply { mkdir() }
        saves.save(pinned)
        assertEquals(listOf(phone, email), CustomPhraseManager.load(file))
        assertEquals(1, told)
        // removed here, not by the failed save: the next save depends on the base alone
        blocker.delete()
        saves.save(pinned.without("dh", "电话"))
        assertEquals(listOf(PinyinCustomPhrase("yx", 1, "信箱"), email), CustomPhraseManager.load(file))
    }

    // the page may have added a word meanwhile; refused where data is not settled
    @Test
    fun theCommonWordsAreReadAndTheKeyboardsDeleteSavedOverTheFile() {
        val file = File(folder.root, "commonwords.txt")
        CommonWordsManager.write(CommonWords.parse("米字旁[mi'zi'pang] 米 糸\n").words, file)
        val added = bridge.additions(folder.root)
        val read = CommonWords.parse(added.commonWords).words
        assertEquals(listOf("米字旁[mi'zi'pang] 米 糸"), read.words.map { it.toString() })
        CommonWordsManager.write(CommonWords.parse("米字旁[mi'zi'pang] 米 糸\n中国[zhong'guo] 华\n").words, file)
        added.saveCommonWords(read.without("米字旁", "米"))
        until("common words saved") { CommonWordsManager.load(file).words.firstOrNull()?.replacements == listOf("糸") }
        assertEquals(listOf("米字旁[mi'zi'pang] 糸", "中国[zhong'guo] 华"), CommonWordsManager.load(file).words.map { it.toString() })
        val unsettled = bridge.additions(folder.root, writable = false)
        assertThrows(IOException::class.java) { unsettled.saveCommonWords(CommonWords.EMPTY) }
        assertEquals(2, CommonWordsManager.load(file).words.size)
    }

    @Test
    fun aCommonWordsSaveThatFailsIsTold() {
        // a directory where the file is: neither read nor replaced
        val file = folder.newFolder("commonwords.txt")
        var told = 0
        val saves = EngineBridge.WordsFile(file, "", true, unsaved = { told++ }) { it.run() }
        saves.save(CommonWords.parse("米字旁[mi'zi'pang] 米\n").words)
        assertEquals(1, told)
    }

    // an unsaved delete is saved with the next; the base counts as saved only once it is, else the next save would
    // keep the file's 米 糸 and undo the first delete
    @Test
    @Uat("WD-48")
    fun aCommonWordsChangeNotSavedIsSavedWithTheNext() {
        val file = File(folder.root, "commonwords.txt")
        CommonWordsManager.write(CommonWords.parse("米字旁[mi'zi'pang] 米 糸\n中华人民共和国[zhong'hua'ren'min'gong'he'guo] 中国\n").words, file)
        val before = CommonWordsManager.load(file).words.map { it.toString() }
        var told = 0
        val saves = EngineBridge.WordsFile(file, file.readText(), true, unsaved = { told++ }) { it.run() }
        val read = CommonWords.parse(file.readText()).words
        // where the new file is written first: the save fails
        val blocker = File(file.path + ".new").apply { mkdir() }
        saves.save(read.without("米字旁", "糸"))
        assertEquals(before, CommonWordsManager.load(file).words.map { it.toString() })
        assertEquals(1, told)
        // removed here, not by the failed save: the next save depends on the base alone
        blocker.delete()
        saves.save(read.without("米字旁", "糸").without("中华人民共和国", "中国"))
        assertEquals(listOf("米字旁[mi'zi'pang] 米"), CommonWordsManager.load(file).words.map { it.toString() })
        assertEquals(1, told)
    }

    @Test
    fun anInputMethodThatCannotLoadIsNotCalledAgainTillReloaded() {
        val latched = ArrayList<String>()
        val unloadable = EngineBridge.Unloadable { im, _ -> latched += im }
        val broken = { throw FileNotFoundException(InputMethodCatalog.PINYIN_DATA) }
        assertThrows(FileNotFoundException::class.java) { unloadable.call("engine-pinyin", broken) }
        assertTrue("engine-pinyin" in unloadable)
        assertThrows(FileNotFoundException::class.java) { unloadable.call("engine-pinyin", broken) }
        assertEquals(listOf("engine-pinyin"), latched)
        // one that answered once fails for that event alone
        assertEquals(1, unloadable.call("engine-t9") { 1 })
        assertThrows(FileNotFoundException::class.java) { unloadable.call("engine-t9", broken) }
        assertFalse("engine-t9" in unloadable)
        unloadable.clear()
        assertFalse("engine-pinyin" in unloadable)
        assertThrows(FileNotFoundException::class.java) { unloadable.call("engine-pinyin", broken) }
        assertEquals(listOf("engine-pinyin", "engine-pinyin"), latched)
    }

    private fun EngineBridge.Unloadable.callThrowing(im: String, t: Throwable) {
        call(im) { throw t }
    }

    @Test
    fun aBugOrMemoryRunOutBeforeTheFirstAnswerIsThatEventsAlone() {
        val latched = ArrayList<String>()
        val unloadable = EngineBridge.Unloadable { im, _ -> latched += im }
        assertThrows(IllegalStateException::class.java) { unloadable.callThrowing(InputMethodCatalog.PINYIN, IllegalStateException("a bug")) }
        assertThrows(IllegalArgumentException::class.java) { unloadable.callThrowing(InputMethodCatalog.PINYIN, IllegalArgumentException("a bug")) }
        assertThrows(OutOfMemoryError::class.java) { unloadable.callThrowing(InputMethodCatalog.PINYIN, OutOfMemoryError()) }
        // the data mapped with no memory left to map it in
        assertThrows(IOException::class.java) { unloadable.callThrowing(InputMethodCatalog.PINYIN, IOException("Map failed", OutOfMemoryError())) }
        assertFalse(InputMethodCatalog.PINYIN in unloadable)
        assertEquals(emptyList<String>(), latched)
        assertEquals(1, unloadable.call(InputMethodCatalog.PINYIN) { 1 })
    }

    // a walk that does not end would hang the test, not fail it
    @Test(timeout = 5_000)
    fun anIOExceptionWhoseCausesLoopBackStillLatches() {
        val latched = ArrayList<String>()
        val unloadable = EngineBridge.Unloadable { im, _ -> latched += im }
        val first = IOException("cannot read")
        first.initCause(IOException("cannot read", first))
        assertThrows(IOException::class.java) { unloadable.callThrowing(InputMethodCatalog.PINYIN, first) }
        assertEquals(listOf(InputMethodCatalog.PINYIN), latched)
    }

    @Test
    fun whatTheEngineThrowsForDataItCannotReadLatchesIt() {
        val latched = ArrayList<String>()
        val unloadable = EngineBridge.Unloadable { im, _ -> latched += im }
        // the first event, as the addon sends it on activate
        fun EngineDoors.reset(im: String) = unloadable.call(im) { onEvent(im, EngineEvent.RESET, 0) }
        fun rust(open: (String) -> Opened) = RustEngines(RustEngines.Parts(open = open, background = false))
        rust { Opened.Missing("no $it") }.use { engines ->
            assertThrows(IOException::class.java) { engines.reset(InputMethodCatalog.PINYIN) }
        }
        val empty = folder.newFile()
        rust { TestRustDoors.region(empty) }.use { engines ->
            assertThrows(DataFormatException::class.java) { engines.reset(InputMethodCatalog.SHUANGPIN) }
        }
        assertEquals(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN), latched)
    }

    @Test
    fun whatAnImportKilledBetweenItsRenamesLeftAsideIsPutBack() {
        val dir = File(folder.root, "engine")
        val aside = File(dir.path + ".old")
        File(aside.apply { mkdirs() }, "log").writeText("learned")
        assertEquals(dir, bridge.restored(dir))
        assertEquals("learned", File(dir, "log").readText())
        assertFalse(aside.exists())
    }

    @Test
    fun whatCannotBePutBackIsLeftAsideAndTheNextImportDoesNotDeleteIt() {
        val dir = File(folder.root, "engine")
        val aside = File(dir.path + ".old")
        File(aside.apply { mkdirs() }, "log").writeText("learned")
        // a directory is not renamed over a file: a link to nothing, so engine/ is not there
        assumeTrue(runCatching { Files.createSymbolicLink(dir.toPath(), File(folder.root, "none").toPath()) }.isSuccess)
        assertNull(bridge.restored(dir))
        assertThrows(IOException::class.java) { replaceDirectory(dir, File(dir.path + ".import")) {} }
        assertEquals("learned", File(aside, "log").readText())
    }

    // a phrase file not read: the pin is refused with why, the file left as it was
    @Test
    @Uat("PR-42")
    fun theKeyboardsPinIsRefusedWhereTheFileWouldBeLost() {
        // as root every file reads: a skip, not a pass that checked nothing
        val probe = File(folder.root, "probe").apply { writeText("") }
        assumeTrue("an unreadable file (not as root)", probe.setReadable(false) && !probe.canRead())
        probe.delete()
        val file = phraseFile()
        file.setReadable(false)
        var told = 0
        val added = bridge.additions(folder.root, unreadable = { told++ })
        file.setReadable(true)
        assertEquals(1, told)
        assertEquals("", added.phrases)
        val refused = assertThrows(IOException::class.java) { added.savePhrases(CustomPhrases.parse("").pinned("yx", "信箱")) }
        assertEquals("custom phrases were not read", refused.message)
        assertEquals(listOf(phone, email), CustomPhraseManager.load(file))
    }

    // the pin refused and nothing written that the next settle would not look for. Changes no permission bits: runs as root too
    @Test
    @Uat("PR-42")
    fun theKeyboardsPinIsRefusedWhereDataIsNotSettled() {
        val file = phraseFile()
        val before = file.readText()
        val dictionaries = File(folder.root, "dictionaries").apply { mkdirs() }
        File(dictionaries, "mine.txt").writeText("你好 ni'hao 0.0\n")
        val list = File(dictionaries, ImportedDictionaries.INTO_NEW).apply { writeText("mine\n") }
        MergedDictionary.reset()
        var made = 0
        MergedDictionary.made = { made++ }
        MergedDictionary.base = { null }
        try {
            val added = bridge.additions(folder.root, writable = false)
            assertEquals(before, added.phrases)
            val refused = assertThrows(IOException::class.java) { added.savePhrases(CustomPhrases.parse(added.phrases).pinned("yx", "信箱")) }
            assertEquals("where fcitx's data is, is not settled", refused.message)
            assertEquals(before, file.readText())
            // the text still owes its words, so it stays pending for the start that settles the data
            assertTrue(list.exists())
            assertTrue(File(dictionaries, "mine.txt").exists())
            assertFalse(File(dictionaries, "mine.txt.gz").exists())
            assertFalse(File(dictionaries, MergedDictionary.FILE).exists())
            assertEquals(0, made)
        } finally {
            MergedDictionary.reset()
            MergedDictionary.made = {}
        }
    }

    // the old texts are never read on the fcitx thread: converted and compiled once off it, the engine told then
    @Test
    fun theDictionariesAreCompiledOffTheEnginesThreadNotReadByIt() {
        val dictionaries = File(folder.root, "dictionaries").apply { mkdirs() }
        File(dictionaries, "mine.txt").writeText("你好 ni'hao 0.0\n")
        File(dictionaries, "theirs.txt").writeText("搭子 da'zi 0.0\n")
        val list = File(dictionaries, ImportedDictionaries.INTO_NEW).apply { writeText("mine\n") }
        MergedDictionary.reset()
        var made = 0
        MergedDictionary.made = { made++ }
        MergedDictionary.base = { null }
        try {
            val added = bridge.additions(folder.root)
            assertFalse(list.exists())
            assertNull(added.dictionary())
            MergedDictionary.refreshNow(dictionaries)
            val merged = MergedDictionary.current(dictionaries).file!!
            assertEquals(2, merged.size)
            assertTrue(merged.hasText("搭子"))
            assertTrue(made > 0)
            assertEquals(mapOf("mine" to 1, "theirs" to 1), MergedDictionary.sourceWords(dictionaries))
            assertNotEquals(added.dictionaries, bridge.additions(folder.root).dictionaries)
            assertEquals(listOf("mine.txt.gz", "theirs.txt.gz"), dictionaries.list()!!.filter { it.endsWith(".gz") }.sorted())
            assertFalse(File(dictionaries, "mine.txt").exists())
            // a text of the same name (an old backup restored) wins and is compiled again
            File(dictionaries, "theirs.txt").writeText("搭子 da'zi 0.0\n妮 ni 0.0\n")
            MergedDictionary.refreshNow(dictionaries)
            assertEquals(3, MergedDictionary.current(dictionaries).file!!.size)
            File(dictionaries, "mine.txt.gz").delete()
            File(dictionaries, "theirs.txt.gz").delete()
            MergedDictionary.refreshNow(dictionaries)
            assertNull(MergedDictionary.current(dictionaries).file)
            assertFalse(File(dictionaries, MergedDictionary.FILE).exists())
        } finally {
            MergedDictionary.refreshNow(dictionaries)
            MergedDictionary.reset()
            MergedDictionary.made = {}
        }
    }

    @Test
    fun aFailureIsThrownOnForItsRouterAndItsSyllablesGo() {
        EngineState.syllablesState.value = EngineState.SyllableState(InputMethodCatalog.PINYIN, true, listOf("ni"), 1)
        assertThrows(IllegalStateException::class.java) {
            bridge.answer(InputMethodCatalog.PINYIN) { error("a bug") }
        }
        // a tap would send an id the engine drops
        assertEquals(EngineState.SyllableState(InputMethodCatalog.PINYIN), EngineState.syllables.value)
        EngineState.syllablesState.value = EngineState.SyllableState()
    }

    // a remembered word's 撤销 sent to its table after a switch: pinyin's bar, shown, stays as it was
    @Test
    fun anEventAsideLeavesTheShownSyllables() {
        val shown = EngineState.SyllableState(InputMethodCatalog.PINYIN, true, listOf("ni", "mi"), 1)
        EngineState.syllablesState.value = shown
        try {
            var called = false
            bridge.aside(InputMethodCatalog.WUBI) {
                called = true
                Snapshot("", "", emptyList(), 0, false, false, handled = true, predicting = false)
            }
            assertTrue(called)
            assertEquals(shown, EngineState.syllables.value)
            // nor a failure there
            assertThrows(IllegalStateException::class.java) { bridge.aside(InputMethodCatalog.WUBI) { error("a bug") } }
            assertEquals(shown, EngineState.syllables.value)
        } finally {
            EngineState.syllablesState.value = EngineState.SyllableState()
        }
    }

    @Test
    fun eachInputMethodsAnswerTellsItsSyllablesAndAHandBackClearsThem() {
        fun typed(preedit: String, syllables: List<String>, id: Int = 0, handled: Boolean = true) = Snapshot(
            commit = "", preedit = preedit, candidates = emptyList(), page = 0, hasPreviousPage = false,
            hasNextPage = false, handled = handled, predicting = false, syllables = syllables, syllablesId = id,
        )
        try {
            bridge.answer(InputMethodCatalog.SHUANGPIN) { typed("ni", listOf("ni", "mi"), 1) }
            assertEquals(EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, true, listOf("ni", "mi"), 1), EngineState.syllables.value)
            // the 14 or nine keys answer as pinyin: no gate on which keys typed
            bridge.answer(InputMethodCatalog.PINYIN) { typed("bn", listOf("bu", "nu"), 2) }
            assertEquals(EngineState.SyllableState(InputMethodCatalog.PINYIN, true, listOf("bu", "nu"), 2), EngineState.syllables.value)
            // handed back to 全拼, which offers none: cleared
            bridge.answer(InputMethodCatalog.PINYIN) { typed("n", emptyList()) }
            assertEquals(EngineState.SyllableState(InputMethodCatalog.PINYIN, true), EngineState.syllables.value)
            bridge.answer(InputMethodCatalog.WUBI) { typed("", emptyList()) }
            assertEquals(EngineState.SyllableState(InputMethodCatalog.WUBI), EngineState.syllables.value)
        } finally {
            EngineState.syllablesState.value = EngineState.SyllableState()
        }
    }

    @RunWith(RobolectricTestRunner::class)
    @Config(application = FcitxApplication::class)
    class Made {

        private val bridge = EngineBridge()

        // nothing made files/engine, so the learning record could not open (ENOENT) and learning died with the host
        @Test
        fun aFreshInstallsLearningIsKeptWhenTheHostIsMadeAnew() {
            val dir = checkNotNull(bridge.userDir())
            dir.deleteRecursively()
            try {
                assertTrue(bridge.engines.addEnglishWord("youmoword"))
                bridge.close()
                assertTrue(File(dir, LearnLog.FILE).isFile)
                assertTrue(bridge.engines.englishWords().any { it.text == "youmoword" })
            } finally {
                bridge.close()
                dir.deleteRecursively()
            }
        }

        // words typed with no files/engine, the host remade as after the process was killed: all kept, nothing said
        @Test
        fun aFreshInstallsTypedWordsAreThereWhenTheHostIsMadeAnew() {
            val dir = checkNotNull(bridge.userDir())
            dir.deleteRecursively()
            val said = sayer()
            try {
                typeEnglish("youmo")
                bridge.close()
                assertEquals(listOf("youmo"), LearnLog.replay(File(dir, LearnLog.FILE).readBytes()).enWords.keys.toList())
                assertTrue(bridge.engines.englishWords().any { it.text == "youmo" && it.kind == UserWord.Kind.LEARNED })
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals(emptyList<String>(), said)
            } finally {
                EngineNotices.sayer = null
                bridge.close()
                dir.deleteRecursively()
            }
        }

        // here files/engine cannot be made (a file in its place); said once a process, not per word nor per host
        @Test
        fun whatIsLearnedInMemoryAloneIsSaidOnTheKeyboardOnce() {
            val dir = checkNotNull(bridge.userDir())
            dir.deleteRecursively()
            dir.writeText("")
            val said = sayer()
            try {
                typeEnglish("youmo")
                typeEnglish("youmo")
                bridge.close()
                typeEnglish("youmo")
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals(listOf("${appContext.getString(R.string.learning_unkept)} steady=true"), said)
                // learned for the run all the same
                assertTrue(bridge.engines.englishWords().any { it.text == "youmo" })
            } finally {
                EngineNotices.sayer = null
                EngineNotices.forgetToldOnce()
                bridge.close()
                dir.delete()
            }
        }

        // in direct boot, learning in memory is as meant: news, once, not a failure
        @Test
        fun whatIsLearnedNotKeptBeforeTheUnlockIsNewsOnce() {
            val said = sayer()
            try {
                bridge.sayUnkept(directBoot = true)
                bridge.sayUnkept(directBoot = true)
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals(listOf("${appContext.getString(R.string.learning_unkept_locked)} steady=false"), said)
            } finally {
                EngineNotices.sayer = null
                EngineNotices.forgetToldOnce()
            }
        }

        @Test
        @Uat("WD-47", "WD-48", "PR-76")
        fun whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords() {
            fun saidOf(e: IOException): List<String> {
                val said = sayer()
                bridge.userDataFailed(e)
                // the same again: once a process
                bridge.userDataFailed(e)
                shadowOf(Looper.getMainLooper()).idle()
                return said.toList()
            }
            try {
                class Row(val why: String, val failure: IOException, val said: Int)
                assertRows(
                    listOf(
                        Row("the record did not read and was kept aside (decode-1): what read is used, said so", RecordStore.KeptAside("kept"), R.string.learning_kept_aside),
                        Row("a word added or blocked by hand not written (decode-2): in memory alone, as what is learned and not kept", Unsaved("not written"), R.string.learning_unkept),
                        Row("a restored backup's learning did not read and was set aside: not merged, said so", RestoreStash.Unreadable("set aside"), R.string.learning_restore_unreadable),
                    ),
                    { it.why },
                ) { row -> assertEquals(listOf("${appContext.getString(row.said)} steady=true"), saidOf(row.failure)) }
                // any other failure is logged, nothing said
                assertEquals(emptyList<String>(), saidOf(IOException("a file not closed")))
            } finally {
                EngineNotices.sayer = null
                EngineNotices.forgetToldOnce()
            }
        }

        @Test
        @Uat("WD-47")
        fun aLearningRecordThatDoesNotReadIsSaidKeptAside() {
            val dir = checkNotNull(bridge.userDir())
            dir.deleteRecursively()
            dir.mkdirs()
            // no record header: not a log this reads
            File(dir, LearnLog.FILE).writeText("x".repeat(64))
            val said = sayer()
            try {
                typeEnglish("youmo")
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals(listOf("${appContext.getString(R.string.learning_kept_aside)} steady=true"), said)
                // learned over it all the same, the file kept beside it
                assertTrue(bridge.engines.englishWords().any { it.text == "youmo" })
                assertTrue(dir.list().orEmpty().toList().toString(), dir.list().orEmpty().any { RecordStore.isAside(LearnLog.FILE, it) })
            } finally {
                EngineNotices.sayer = null
                EngineNotices.forgetToldOnce()
                bridge.close()
                dir.deleteRecursively()
            }
        }

        // in words of their own: 学到的词暂时无法保存 is not what failed, and would spend that notice's once
        @Test
        @Uat("WD-48")
        fun aPhraseOrCommonWordNotSavedIsSaidOnceInItsOwnWordsNotAsLearning() {
            val dir = File(appContext.cacheDir, "unsaved").apply { deleteRecursively(); mkdirs() }
            val said = sayer()
            try {
                // a directory where the file is: neither read nor replaced
                val words = EngineBridge.WordsFile(File(dir, "commonwords.txt").apply { mkdir() }, "", true) { it.run() }
                words.save(CommonWords.parse("米字旁[mi'zi'pang] 米\n").words)
                words.save(CommonWords.parse("米字旁[mi'zi'pang] 糸\n").words)
                val file = File(dir, "customphrase").also { CustomPhraseManager.save(listOf(PinyinCustomPhrase("dh", 1, "电话")), it) }
                // where the new file is written first: the save fails
                File(file.path + ".new").mkdir()
                EngineBridge.PhraseFile(file, file.readText(), true) { it.run() }.save(CustomPhrases.parse(file.readText()).pinned("dh", "店话"))
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals(listOf("${appContext.getString(R.string.user_lists_unkept)} steady=true"), said)
                // the learning's own failure after it is still said
                bridge.sayUnkept(directBoot = false)
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals(appContext.getString(R.string.learning_unkept) + " steady=true", said.last())
            } finally {
                EngineNotices.sayer = null
                EngineNotices.forgetToldOnce()
                dir.deleteRecursively()
            }
        }

        private fun sayer(): MutableList<String> {
            EngineNotices.forgetToldOnce()
            val said = ArrayList<String>()
            EngineNotices.sayer = EngineNotices.Sayer { message, steady -> said += "$message steady=$steady"; true }
            return said
        }

        private fun typeEnglish(word: String) {
            val engines = bridge.engines
            word.forEach { engines.onEvent(InputMethodCatalog.ENGLISH, EngineEvent.CHAR, it.code) }
            assertEquals("$word ", engines.onEvent(InputMethodCatalog.ENGLISH, EngineEvent.CHAR, ' '.code).commit)
        }
        @Test
        fun handwritingThatLoadsTakesTheInk() {
            bridge.unloadable.clear()
            var calls = 0
            try {
                assertTrue(bridge.handwriting { calls++ })
                assertEquals(1, calls)
                assertFalse("handwriting" in bridge.unloadable)
            } finally {
                bridge.unloadable.clear()
            }
        }

        /** Under English: nothing asked of the engine and no Ink key. */
        @Test
        fun inkWrittenUnderEnglishIsNotSent() {
            bridge.unloadable.clear()
            var sent = 0
            try {
                assertFalse(bridge.sendInk(Action.Ink(1), InputMethodCatalog.ENGLISH) { sent++ })
                assertEquals(0, sent)
            } finally {
                bridge.unloadable.clear()
            }
        }

        @Test
        fun inkOnTheKeysOfAnInputMethodThatCannotLoadIsNotHandwritingsFailure() {
            bridge.unloadable.clear()
            var sent = 0
            try {
                assertThrows(FileNotFoundException::class.java) {
                    bridge.unloadable.call(InputMethodCatalog.PINYIN) { throw FileNotFoundException("pinyin") }
                }
                assertFalse(bridge.sendInk(Action.Ink(1), InputMethodCatalog.PINYIN) { sent++ })
                assertEquals(0, sent)
                assertFalse("handwriting" in bridge.unloadable)
            } finally {
                bridge.unloadable.clear()
            }
        }

        private fun emptySnapshot() = Snapshot(
            commit = "", preedit = "", candidates = emptyList(), page = 0, hasPreviousPage = false,
            hasNextPage = false, handled = true, predicting = false, syllables = emptyList(), syllablesId = 0,
        )

        // Robolectric: a latch is said on the keyboard (EngineNotices)
        @Test
        fun anInputMethodThatCannotLoadAnswersNothingAndItsSyllablesGo() {
            bridge.unloadable.clear()
            try {
                assertThrows(FileNotFoundException::class.java) { bridge.unloadable.call("mine") { throw FileNotFoundException("mine") } }
                EngineState.syllablesState.value = EngineState.SyllableState("mine", true, listOf("ni", "mi"), 4)
                assertEquals(null, bridge.answer("mine") { error("not called") })
                assertEquals(EngineState.SyllableState("mine"), EngineState.syllables.value)
            } finally {
                bridge.unloadable.clear()
                EngineState.syllablesState.value = EngineState.SyllableState()
            }
        }

        /** The Rust host calls the engine itself: what its answer says failed latches and is said as Kotlin's host's own call. */
        @Test
        fun theRustHostsInputMethodThatCannotLoadIsSaidOnceAndOneThatAnsweredBeforeIsNot() {
            val said = ArrayList<String>()
            bridge.unloadable.clear()
            try {
                EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
                fun answered(im: String, failure: Exception?) =
                    org.fcitx.fcitx5.android.engine.rs.HostAnswered(im, failure != null, false, false, emptyList(), 0, emptyList(), failure = failure)
                val missing = org.fcitx.fcitx5.android.data.pack.PackUnavailableException(PackKind.TEXT, PackStatus.Missing)
                bridge.followed(answered("mine", null))
                bridge.followed(answered("mine", missing))
                repeat(2) { bridge.followed(answered(InputMethodCatalog.PINYIN, missing)) }
                org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idle()
                assertEquals(listOf(appContext.getString(org.fcitx.fcitx5.android.R.string.pack_text_needed_short)), said)
                assertEquals(listOf(true, false), listOf(InputMethodCatalog.PINYIN in bridge.unloadable, "mine" in bridge.unloadable))
            } finally {
                EngineNotices.sayer = null
                bridge.unloadable.clear()
                EngineState.syllablesState.value = EngineState.SyllableState()
            }
        }

        /** A pack damaged since it was read through (same size): the engine's failure reads it through, says 已损坏 rather than 引擎无法加载, and marks it. */
        @Test
        fun anEngineThatCannotLoadADamagedTextPackSaysItIsDamaged() {
            val shelf = TestShelves.shelf(PackKind.TEXT)
            val said = ArrayList<String>()
            val restart = PackStore.restartHost
            val restarted = CountDownLatch(1)
            PackStore.restartHost = { restarted.countDown(); true }
            bridge.unloadable.clear()
            try {
                PackStore.useShelf(shelf)
                EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
                val file = File(shelf.dir(PackKind.TEXT)!!, "handwriting/test.txt")
                file.writeBytes(file.readBytes().also { it[0] = (it[0].toInt() xor 1).toByte() })
                assertThrows(DataFormatException::class.java) {
                    bridge.unloadable.call(InputMethodCatalog.PINYIN) { throw DataFormatException("not pinyin data") }
                }
                org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idle()
                assertEquals(listOf(appContext.getString(org.fcitx.fcitx5.android.R.string.pack_text_damaged)), said)
                assertTrue(PackStore.status(PackKind.TEXT) is PackStatus.Damaged)
                // restarted off this thread: its engines no longer on the damaged files
                assertTrue(restarted.await(5, TimeUnit.SECONDS))
            } finally {
                PackStore.restartHost = restart
                EngineNotices.sayer = null
                bridge.unloadable.clear()
                TestShelves.use()
            }
        }

        @Test
        fun handwritingWhosePinyinDataCannotLoadIsTriedOnceThenSkippedThrowingNothing() {
            bridge.unloadable.clear()
            var calls = 0
            try {
                // none taken, so no Ink key is sent
                repeat(3) {
                    assertFalse(
                        bridge.handwriting {
                            calls++
                            throw FileNotFoundException("pinyin")
                        }
                    )
                }
                assertEquals(1, calls)
                assertTrue("handwriting" in bridge.unloadable)
            } finally {
                bridge.unloadable.clear()
            }
        }

        @Test
        fun whatAnImportKilledBetweenItsRenamesLeftAsideIsPutBackBeforeTheEngineOpensIt() {
            val dir = File(appContext.filesDir, "engine")
            val aside = File(dir.path + ".old")
            File(aside.apply { mkdirs() }, "log").writeText("learned")
            assertNotNull(bridge.engines)
            assertEquals("learned", File(dir, "log").readText())
            assertFalse(aside.exists())
            bridge.close()
        }

        // the config's (the scheme, suggesting) stays, read again at the next start
        @Test
        fun closeLeavesNoSessionStateButKeepsTheConfigs() {
            val scheme = EngineState.shuangpinScheme
            val suggests = EngineState.englishSuggests.value
            try {
                EngineState.syllablesState.value = EngineState.SyllableState(im = "pinyin", composing = true, syllables = listOf("ni"), id = 3)
                EngineState.englishTypingState.value = true
                EngineState.inkEnded.value = 7
                EngineState.shuangpinScheme = if (scheme === ShuangpinScheme.XIAOHE) ShuangpinScheme.ZIRANMA else ShuangpinScheme.XIAOHE
                EngineState.englishSuggestsState.value = !suggests
                bridge.close()
                assertEquals(EngineState.SyllableState(), EngineState.syllables.value)
                assertFalse(EngineState.englishTyping.value)
                assertEquals(HandwritingSession.NO_PIECE, EngineState.handwritingEnded.value)
                assertNotEquals(scheme, EngineState.shuangpinScheme)
                assertEquals(!suggests, EngineState.englishSuggests.value)
            } finally {
                EngineState.shuangpinScheme = scheme
                EngineState.englishSuggestsState.value = suggests
            }
        }

        @Test
        fun aClosedEngineIsMadeAnewAtItsNextUse() {
            val closed = bridge.engines
            bridge.close()
            assertNotSame(closed, bridge.engines)
            bridge.close()
        }

        @Test
        fun anInputMethodThatCouldNotLoadIsTriedAgainOnTheEngineMadeAnew() {
            val broken = { throw FileNotFoundException("mine") }
            assertThrows(FileNotFoundException::class.java) { bridge.unloadable.call("mine", broken) }
            assertTrue("mine" in bridge.unloadable)
            bridge.close()
            assertFalse("mine" in bridge.unloadable)
        }

        // the bridge's half of a first run: EngineOptions().toSettings() with AppPrefs at defaults reaches the engine unchanged
        @Test
        fun aNewInstallsEngineSettingsAreTheHostOptionsDefaults() {
            val defaults = EngineOptions().toSettings(ModelLevel.HIGH)
            try {
                bridge.configure(defaults)
                assertEquals(defaults, bridge.engines.settings)
            } finally {
                bridge.close()
            }
        }

        // 98 chosen reaches the engine only with a text pack that has its tables (a v1 pack: 86's are typed)
        @Test
        fun wubi98ReachesTheEngineOnlyWithItsTables() {
            try {
                bridge.hasWubi98 = { false }
                bridge.configure(EngineSettings(wubi98 = true))
                assertFalse(bridge.engines.settings.wubi98)
                bridge.hasWubi98 = { true }
                bridge.configure(EngineSettings(wubi98 = true))
                assertTrue(bridge.engines.settings.wubi98)
                bridge.configure(EngineSettings(wubi98 = false))
                assertFalse(bridge.engines.settings.wubi98)
            } finally {
                bridge.close()
            }
        }

        // the keyboard draws the user's letters: the engine must read the keys by them
        @Test
        fun theEngineTakesTheNineKeysLettersOnConfigureAndAgainOnReload() {
            val pref = AppPrefs.getInstance().keyboard.t9Letters
            val moved = NineKeyLetters.of(listOf("abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyzl"))
            val again = NineKeyLetters.of(listOf("abc", "def", "gi", "jkl", "mnoh", "pqrs", "tuv", "wxyz"))
            try {
                pref.setValue(moved.serialize())
                bridge.configure(EngineSettings())
                assertEquals(moved, bridge.engines.settings.nineKeys)
                pref.setValue(again.serialize())
                bridge.reload()
                assertEquals(again, bridge.engines.settings.nineKeys)
            } finally {
                pref.setValue("")
                bridge.close()
            }
        }

        // they stay over a config reread and a reload; the same ones again make nothing anew
        @Test
        fun aLayoutsOwnGroupsShownReachTheEngineBeforeTheNextKey() {
            val own = listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m", "pq rs", "abc", "xyz")
            val letters = NineKeyLetters.custom(own)
            try {
                bridge.configure(EngineSettings())
                assertNull(bridge.engines.settings.ownKeys)
                bridge.syncOwnKeys()
                assertNull(bridge.engines.settings.ownKeys)
                EngineState.ownKeys = own
                bridge.syncOwnKeys()
                assertEquals(own, bridge.engines.settings.ownKeys)
                assertEquals(letters, bridge.engines.settings.ownKeyboard)
                // what a temporary mode reads of a tap
                assertEquals('r', Keyboard.typedLetter(Keyboard.tapKey(letters.codes[own.indexOf("pq rs")], 0f, 1f)))
                val told = bridge.engines.settings
                bridge.syncOwnKeys()
                assertSame(told, bridge.engines.settings)
                bridge.configure(EngineSettings(prediction = false))
                assertEquals(own, bridge.engines.settings.ownKeys)
                bridge.reload()
                assertEquals(own, bridge.engines.settings.ownKeys)
                // made again after a close, its config not yet read: told before the next key
                bridge.close()
                assertNull(bridge.engines.settings.ownKeys)
                bridge.syncOwnKeys()
                assertEquals(own, bridge.engines.settings.ownKeys)
            } finally {
                EngineState.ownKeys = null
                NineKeyLetters.clearInUse()
                bridge.close()
            }
        }

        // a config reread must not remake the session still typing on the old groups; they arrive with the first code
        @Test
        fun theConfigReadAgainKeepsTheGroupsTypedOnTillTheOthersFirstCode() {
            val own = listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m", "pq rs", "abc", "xyz")
            val other = own.reversed()
            try {
                bridge.configure(EngineSettings())
                EngineState.ownKeys = own
                bridge.syncOwnKeys()
                EngineState.ownKeys = other
                bridge.configure(EngineSettings(prediction = false))
                assertEquals(own, bridge.engines.settings.ownKeys)
                assertEquals(false, bridge.engines.settings.prediction)
                bridge.syncOwnKeys()
                assertEquals(other, bridge.engines.settings.ownKeys)
                bridge.configure(EngineSettings())
                assertEquals(other, bridge.engines.settings.ownKeys)
            } finally {
                EngineState.ownKeys = null
                NineKeyLetters.clearInUse()
                bridge.close()
            }
        }

        // guarded though no keyboard tells them: the codes' keyboard is cleared, the engine names none
        @Test
        fun theBuiltInGroupsToldAreNoKeyboardOfTheirOwn() {
            val g18 = NineKeyLetters.G18.tag().split(',').reversed()
            try {
                bridge.configure(EngineSettings())
                EngineState.ownKeys = g18
                bridge.syncOwnKeys()
                assertNull(bridge.engines.settings.ownKeyboard)
                assertNull(NineKeyLetters.ofCode(NineKeyLetters.CUSTOM_BLOCK.first))
            } finally {
                EngineState.ownKeys = null
                NineKeyLetters.clearInUse()
                bridge.close()
            }
        }

        // the keyboard reads it to tell 微软双拼's ; from text (CommonKeyActionListener.typedAsIs)
        @Test
        fun theShuangpinSchemeIsTheOneConfigured() {
            try {
                bridge.configure(EngineSettings(shuangpin = "MS"))
                assertEquals(ShuangpinScheme.MICROSOFT, EngineState.shuangpinScheme)
                // the default again once the config names none, not the last set
                bridge.configure(EngineSettings())
                assertEquals(ShuangpinScheme.ZIRANMA, EngineState.shuangpinScheme)
            } finally {
                bridge.close()
            }
        }

        // the bar's 单词提示 and the nine keys read it: a switch flipped in settings with the keyboard up shows at once
        @Test
        fun englishSuggestsIsTheOneConfigured() {
            try {
                bridge.configure(EngineSettings(englishSuggest = false))
                assertFalse(EngineState.englishSuggests.value)
                bridge.configure(EngineSettings())
                assertTrue(EngineState.englishSuggests.value)
            } finally {
                EngineState.englishSuggestsState.value = true
                bridge.close()
            }
        }

        // the keyboard waits on it (CommonKeyActionListener.typeAsIsOrSend)
        @Test
        fun noTableHasKeysWhileTheEngineIsNotMade() {
            bridge.close()
            val dir = File(appContext.filesDir, "engine").apply { deleteRecursively() }
            val aside = File(dir.path + ".old")
            File(aside.apply { mkdirs() }, "log").writeText("learned")
            try {
                assertEquals(emptySet<Char>(), bridge.tableKeys("engine-erbi"))
                // made, it would have put engine.old back
                assertTrue(aside.exists())
                assertFalse(dir.exists())
            } finally {
                // made after all: not left to the tests after
                bridge.close()
                dir.deleteRecursively()
                aside.deleteRecursively()
            }
        }
    }

    @Test
    fun whatAnActOnLearningShowsAnew() {
        val pinyin = "engine-pinyin"
        val done = LearningResult.Done()
        for (op in listOf(LearningOp.Undo(1), LearningOp.UseHabits(false), LearningOp.ClearLearned(true),
            LearningOp.NoPredict(0, "你"), LearningOp.OnPage(LearningOp.NoPredict(0, "你")), LearningOp.RemoveWords(emptyList()),
            BackupOp.Restore(ByteArray(0)), BackupOp.RestoreKept("a"), BackupOp.Revert)) {
            assertTrue(op.toString(), bridge.shownAnew(op, pinyin, done))
        }
        // what only reads, or the addon shows itself
        for (op in listOf(LearningOp.Overview, LearningOp.Menu(0, "你"), LearningOp.Delete(0, "你"), LearningOp.ResetTableOrder("wbx"),
            BackupOp.Kept, BackupOp.Copy, BackupOp.Peek(ByteArray(0)), BackupOp.Delete("a"), BackupOp.SetAuto(true))) {
            assertFalse(op.toString(), bridge.shownAnew(op, pinyin, done))
        }
        // nothing done, or an input method not the engine's
        assertFalse(bridge.shownAnew(LearningOp.Undo(1), pinyin, LearningResult.Unavailable))
        assertFalse(bridge.shownAnew(LearningOp.Undo(1), "rime", done))
        assertTrue(bridge.shownAnew(LearningOp.Undo(1), InputMethodCatalog.ENGLISH, done))
    }

    @Test
    fun recentsAreClearedFromTheMinuteLearningWas() {
        assertEquals(0L, bridge.recentsSince(LearningResult.ALL))
        assertEquals(30_000_000L * 60_000L, bridge.recentsSince(30_000_000))
    }

    // not any name that looks like one
    @Test
    fun theEnginesInputMethodsAreTheListedOnes() {
        assertTrue(InputMethodCatalog.LISTED.all { EngineBridge.isEngines(it.name) })
        assertFalse(EngineBridge.isEngines("engine-unknown"))
        assertFalse(EngineBridge.isEngines("keyboard-de"))
        assertFalse(EngineBridge.isEngines(""))
    }
}
