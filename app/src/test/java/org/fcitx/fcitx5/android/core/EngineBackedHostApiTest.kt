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
    fun `words deleted come back as they were`() = runTest {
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
        assertEquals(LearningResult.Done(), api.learning(LearningOp.Undo(done.undo)))
        assertEquals(before, api.userWords(UserWord.Kind.ADDED))
    }
}
