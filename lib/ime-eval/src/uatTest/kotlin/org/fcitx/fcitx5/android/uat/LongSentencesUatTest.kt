/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/06-pinyin.md's cases of a sentence added by hand: offered whole from its first syllables. */
class LongSentencesUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun replay(settings: EngineSettings = UatEngines.BASELINE) = EngineReplay(settings(settings)).apply {
        assertTrue(engines.addWord(SENTENCE, "cang mang de tian ya shi wo de ai"))
    }

    private fun EngineReplay.typed(keys: String): List<String> {
        focus("")
        type(keys)
        return candidates
    }

    private fun EngineReplay.expectSecond(keys: String) = assertEquals("$keys ${typed(keys).take(5)}", 1, candidates.indexOf(SENTENCE))

    private fun EngineReplay.expectNone(keys: String) = assertTrue(keys, SENTENCE !in typed(keys))

    @Test
    @Uat("PY-170")
    fun itIsSecondFromItsThirdSyllable() = with(replay()) {
        expectNone("cangmang")
        expectSecond("cangmangde")
        expectSecond("cangmangdeti")
        assertEquals(1, typed("cangmangdetianyashiwodeai").count { it == SENTENCE })
        // four characters are a word, not a sentence
        assertTrue(engines.addWord("鲸落万物", "jing luo wan wu"))
        assertTrue("鲸落万物" !in typed("jingluowan").take(2))
    }

    @Test
    @Uat("PY-171")
    fun byInitialsAloneItTakesFourAndFuzzyPairsReadIt() = with(replay()) {
        expectNone("cmd")
        expectSecond("cmdt")
        expectSecond("cangmangd")
        engines.settings = engines.settings.copy(fuzzy = engines.settings.fuzzy + Fuzzy.AN_ANG)
        assertTrue(SENTENCE in typed("canmande"))
    }

    @Test
    @Uat("PY-172")
    fun notWhereNothingIsLearnedNorBlockedNorDeleted() {
        with(replay()) {
            focus("", EngineReplay.Field.NO_LEARNING)
            type("cangmangdeti")
            expectNotAmong(SENTENCE)
        }
        with(replay()) {
            engines.learning(im, LearningOp.UseHabits(false))
            expectNone("cangmangdeti")
        }
        with(replay()) {
            expectSecond("cangmangdeti")
            assertTrue(learn(LearningOp.Block(1, SENTENCE)) is LearningResult.Done)
            expectNone("cangmangdeti")
        }
        with(replay()) {
            engines.removeWords(engines.userWords().filter { it.text == SENTENCE })
            expectNone("cangmangdeti")
        }
    }

    @Test
    @Uat("PY-174")
    fun pickedItGoesInWholeAndTwiceGoesFirstAsPinnedAtOnce() {
        with(replay()) {
            repeat(2) {
                expectSecond("cangmangdeti")
                val menu = learn(LearningOp.Menu(1, SENTENCE)) as LearningResult.Menu
                assertTrue("$menu", menu.why?.long == true && MenuItem.PIN in menu.items && MenuItem.BLOCK in menu.items)
                pickAt(1)
                expectText(SENTENCE)
            }
            assertEquals(SENTENCE, typed("cangmangdeti").first())
        }
        with(replay()) {
            expectSecond("cangmangdeti")
            learn(LearningOp.Pin(1, SENTENCE))
            assertEquals(SENTENCE, typed("cangmangdeti").first())
        }
        // a piece taken first: the rest completes
        with(replay()) {
            type("wojuedecangmangde")
            pick("我")
            pick("觉得")
            assertEquals("${candidates.take(5)}", 1, candidates.indexOf(SENTENCE))
        }
    }

    private companion object {
        const val SENTENCE = "苍茫的天涯是我的爱"
    }
}
