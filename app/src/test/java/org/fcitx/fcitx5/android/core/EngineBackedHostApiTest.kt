/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import kotlinx.coroutines.test.runTest
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.debug.TestRustDoors
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.EngineTestData
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.debug.Blobs
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.ui.main.settings.editUserWord
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.io.FileNotFoundException
import java.nio.ByteBuffer

class EngineBackedHostApiTest {

    private val pinyin = EngineTestData.bytes(EngineTestData.WORDS)

    @get:Rule
    val folder = TemporaryFolder()

    private fun engines(user: File? = null) = TestRustDoors.engines(
        Blobs { path -> if (path == InputMethodCatalog.PINYIN_DATA) ByteBuffer.wrap(pinyin) else throw FileNotFoundException(path) },
        user,
    )

    @Test
    fun `readings and the user's words are the engine's`() = runTest {
        val api = EngineBackedHostApi(engines())
        assertEquals("ni hao", api.pinyinOf("你好"))
        assertTrue(api.addUserWord("你好", "ni hao"))
        val words = api.userWords()
        assertEquals(listOf("你好"), words.map { it.text })
        assertEquals(1, api.userWordCounts()[UserWord.Kind.ADDED])
        api.removeUserWords(words)
        assertTrue(api.userWords().isEmpty())
    }

    @Test
    fun `a context is told the engine and recorded`() = runTest {
        val api = EngineBackedHostApi(engines())
        api.engineContext("你", started = true)
        assertEquals(listOf("engineContext(你, true, started)"), api.fake.calls)
        val shot = api.engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.CHAR, 'n'.code)
        assertTrue(shot.handled)
        api.reloadEngine()
        assertEquals("reloadEngine()", api.fake.calls.last())
    }

    @Test
    fun `a learning op reaches the engines`() = runTest {
        val api = EngineBackedHostApi(engines())
        assertEquals(LearningResult.Done(), api.learning(LearningOp.UseHabits(false)))
        assertFalse(api.engines.useHabits)
    }

    @Test
    @Uat("WD-126")
    fun `words deleted come back as they were, what was learned since kept`() = runTest {
        val api = EngineBackedHostApi(engines(folder.newFolder()))
        fun type(letters: String) {
            letters.forEach { api.engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.CHAR, it.code) }
            api.engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.PICK, 0)
        }
        listOf("你好" to "ni hao", "尼好" to "ni hao").forEach { (text, pinyin) -> assertTrue(api.addUserWord(text, pinyin)) }
        type("nihao")
        val before = api.userWords(UserWord.Kind.ADDED)
        assertTrue("$before", before.any { it.lastUsed != UserWord.NEVER })
        val done = api.learning(LearningOp.RemoveWords(before)) as LearningResult.Done
        assertTrue(api.userWords(UserWord.Kind.ADDED).isEmpty())
        api.learn("尼号")
        assertEquals(LearningResult.Done(), api.learning(LearningOp.Undo(done.undo)))
        assertEquals(before, api.userWords(UserWord.Kind.ADDED))
        assertEquals(listOf("尼号"), api.userWords(UserWord.Kind.LEARNED).map { it.text })
        // once cleared there is nothing to go back to
        val again = api.learning(LearningOp.RemoveWords(before)) as LearningResult.Done
        api.learning(LearningOp.ClearLearned(true))
        assertEquals(LearningResult.Unavailable, api.learning(LearningOp.Undo(again.undo)))
    }

    @Test
    @Uat("WD-133")
    fun `English words forgotten come back as they were`() = runTest {
        val api = EngineBackedHostApi(engines(folder.newFolder()))
        listOf("zork", "youmo").forEach { assertTrue(api.addEnglishWord(it)) }
        val before = api.englishWords()
        val done = api.learning(LearningOp.ForgetEnglish(before.map { it.text })) as LearningResult.Done
        assertEquals(emptyList<UserWord>(), api.englishWords())
        assertTrue(api.addEnglishWord("later"))
        assertEquals(LearningResult.Done(), api.learning(LearningOp.Undo(done.undo)))
        assertEquals(before.toSet(), api.englishWords().filter { it.text != "later" }.toSet())
        assertEquals(before.size + 1, api.englishWords().size)
    }

    @Test
    @Uat("WD-127")
    fun `a learned word edited to another reading stays, with those added by hand`() = runTest {
        val api = EngineBackedHostApi(engines(folder.newFolder()))
        suspend fun readings() = api.userWords(UserWord.Kind.ADDED).map { "${it.text} ${it.pinyin}" }
        api.learn("尼号")
        assertTrue(api.addUserWord("尼号", "ni ni"))
        assertTrue(api.editUserWord(api.userWords(UserWord.Kind.LEARNED).single(), "尼号", "hao hao"))
        assertEquals(emptyList<UserWord>(), api.userWords(UserWord.Kind.LEARNED))
        assertEquals(listOf("尼号 ni ni", "尼号 hao hao"), readings())
        assertFalse(api.editUserWord(api.userWords(UserWord.Kind.ADDED).first(), "尼号", "ni"))
        assertEquals(listOf("尼号 ni ni", "尼号 hao hao"), readings())
    }

    // its characters picked apart, twice: the user's own word from then on
    private fun EngineBackedHostApi.learn(text: String) = repeat(2) {
        "nihao".forEach { engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.CHAR, it.code) }
        text.forEach { c ->
            val at = engines.candidates(InputMethodCatalog.PINYIN, 0, 500).indexOfFirst { it.text == "$c" }
            assertTrue("$c", at >= 0)
            engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.PICK, at)
        }
    }
}
