/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Commit
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the sessions made between two [Engines.invalidate]s share, made anew once what they were made of changes. */
class EnginesSessionFactoryTest : EnginesFixture() {

    private fun Engines.resetEach(vararg ims: String) = ims.forEach { onEvent(it, EngineEvent.RESET, 0) }

    @Test
    fun everyTableSharesOneLanguageAndEverySessionOneListOfCoarseWords() {
        Engines(::load, null, warmUps = inPlace).use { engines ->
            engines.resetEach(InputMethodCatalog.PINYIN, InputMethodCatalog.T9, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.WUBI)
            assertEquals(1, engines.factory.languagesMade)
            assertEquals(1, engines.factory.coarseMade)
            val language = engines.factory.language()
            assertSame(language, engines.factory.language())
            assertEquals(1, engines.factory.languagesMade)
        }
    }

    @Test
    fun invalidateHasEverySessionMadeAnewAndWhatTheyShare() {
        Engines(::load, null, warmUps = inPlace).use { engines ->
            assertEquals("ni", engines.type(InputMethodCatalog.PINYIN, "ni").preedit)
            engines.resetEach(InputMethodCatalog.WUBI)
            val language = engines.factory.language()
            engines.invalidate()
            assertTrue(engines.candidates(InputMethodCatalog.PINYIN, 0, 5).isEmpty())
            assertEquals("h", engines.type(InputMethodCatalog.PINYIN, "h").preedit)
            engines.resetEach(InputMethodCatalog.WUBI)
            assertNotSame(language, engines.factory.language())
            assertEquals(2, engines.factory.languagesMade)
            assertEquals(2, engines.factory.coarseMade)
        }
    }

    @Test
    fun aWordAddedMakesTheCoarseWordsAnew() {
        Engines(::load, null, warmUps = inPlace).use { engines ->
            engines.resetEach(InputMethodCatalog.PINYIN)
            assertEquals(1, engines.factory.coarseMade)
            assertTrue(engines.addWord("你好", "ni hao"))
            engines.resetEach(InputMethodCatalog.PINYIN, InputMethodCatalog.T9)
            assertEquals(2, engines.factory.coarseMade)
        }
    }

    @Test
    fun aWordAddedByHandDeletedLeavesTheSharedListAndANewPinyinSessionMakesItsOwn() {
        Engines(::load, MemoryFiles(), warmUps = inPlace).use { engines ->
            assertTrue(engines.addWord("拟好", "ni hao"))
            assertEquals("拟好", engines.type(InputMethodCatalog.PINYIN, "nihao").candidates.first())
            engines.resetEach(InputMethodCatalog.WUBI)
            val language = engines.factory.language()
            assertSame(language.coarse, engines.factory.lastCoarse)
            val at = engines.candidates(InputMethodCatalog.PINYIN, 0, 10).map { it.text }.indexOf("拟好")
            assertTrue(engines.learning(InputMethodCatalog.PINYIN, LearningOp.Delete(at, "拟好")) is LearningResult.Done)
            assertTrue(engines.userWords(UserWord.Kind.ADDED).isEmpty())
            // no session made anew: the tables' language and its list as they were
            engines.resetEach(InputMethodCatalog.T9)
            assertSame(language, engines.factory.language())
            assertEquals(2, engines.factory.coarseMade)
            assertNotSame(language.coarse, engines.factory.lastCoarse)
            engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.RESET, 0)
            assertEquals("你好", engines.type(InputMethodCatalog.PINYIN, "nihao").candidates.first())
        }
    }

    // habits off, the sessions read a fresh user model, and their language is another; on again, another still
    @Test
    fun turningTheHabitsOffOrOnMakesTheLanguageAnew() {
        Engines(::load, MemoryFiles(), warmUps = inPlace).use { engines ->
            engines.resetEach(InputMethodCatalog.WUBI)
            val on = engines.factory.language()
            engines.useHabits = false
            engines.resetEach(InputMethodCatalog.WUBI)
            val off = engines.factory.language()
            assertNotSame(on, off)
            assertNotSame(on.user, off.user)
            engines.useHabits = true
            engines.resetEach(InputMethodCatalog.WUBI)
            assertNotSame(off, engines.factory.language())
            assertEquals(3, engines.factory.languagesMade)
        }
    }

    // the host's flags, kept for the engines it makes anew in the same field
    @Test
    fun theFieldsFlagsAreTheHostsOneCopy() {
        val flags = FieldFlags()
        Engines(::load, null, warmUps = inPlace, fieldFlags = flags).use { it.context(InputMethodCatalog.PINYIN, "", learnFlags = 3) }
        assertEquals(3, flags.value)
        Engines(::load, null, warmUps = inPlace, fieldFlags = flags).use { it.context(InputMethodCatalog.PINYIN, "", learnFlags = 0) }
        assertEquals(0, flags.value)
    }

    // and read by them: an engines made anew in a search field, told no context of its own, learns no pair there
    @Test
    fun anEnginesMadeAnewInTheFieldKeepsItsFlags() {
        val dir = MemoryFiles()
        val flags = FieldFlags()
        fun Engines.afterThe(): List<String> {
            onEvent(InputMethodCatalog.ENGLISH, EngineEvent.RESET, 0)
            type(InputMethodCatalog.ENGLISH, "the")
            return onEvent(InputMethodCatalog.ENGLISH, EngineEvent.CHAR, ' '.code).candidates
        }
        fun Engines.youmoAfterThe() = repeat(3) {
            afterThe()
            type(InputMethodCatalog.ENGLISH, "youmo")
            onEvent(InputMethodCatalog.ENGLISH, EngineEvent.CHAR, ' '.code)
        }
        Engines(::load, dir, warmUps = inPlace, fieldFlags = flags).use { it.context(InputMethodCatalog.ENGLISH, "", learnFlags = Commit.NO_PREDICT) }
        Engines(::load, dir, warmUps = inPlace, fieldFlags = flags).use { it.youmoAfterThe() }
        // in a field of its own flags: nothing followed, then the same typed there follows
        Engines(::load, dir, warmUps = inPlace, fieldFlags = FieldFlags()).use { engines ->
            assertFalse("youmo" in engines.afterThe())
            engines.youmoAfterThe()
            assertTrue("youmo" in engines.afterThe())
        }
    }
}
