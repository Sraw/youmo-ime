/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import androidx.annotation.StringRes
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.junit.After
import org.junit.Before
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class KeptWordsTest {

    private val said = ArrayList<String>()

    @Before
    fun setUp() {
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
    }

    @After
    fun tearDown() {
        EngineNotices.sayer = null
    }

    private fun text(@StringRes id: Int) = RuntimeEnvironment.getApplication().getString(id)

    /** A record answering [state] of the writes it refused so far: 3 before any change, which are not the change's. */
    private class Record(state: (refused: Int) -> LearningResult) {
        var refused = 3
        val api = FakeHostApi().also { it.learned = { state(refused) } }
    }

    private fun Record.told(@StringRes id: Int = R.string.learning_unkept, change: Record.() -> Unit = {}): List<String> {
        said.clear()
        runBlocking { api.sayIfNotKept(id) { change() } }
        ShadowLooper.idleMainLooper()
        return said.toList()
    }

    private fun saving() = Record { LearningResult.Saving(saving = true, whole = false, refused = it) }

    // freed storage does not help a record that takes neither writes nor a rewrite
    private fun stopped() = Record { LearningResult.Saving(saving = false, rewrites = false, whole = false, refused = it) }

    @Test
    @Uat("WD-46")
    fun aPagesRefusedChangeIsToldOnceEachTimeAndNoOtherIs() {
        assertRows(
            "nothing refused: nothing said" to { assertEquals(emptyList<String>(), saving().told()) },
            // the engine's own notice would be the second
            "refused twice, the engine telling too: once each time" to {
                val record = saving()
                repeat(2) {
                    assertEquals(listOf(text(R.string.learning_unkept)), record.told { refused++; EngineNotices.failedOnce(R.string.learning_unkept) })
                }
            },
            "a change refused says its own" to {
                assertEquals(listOf(text(R.string.learning_change_refused)), saving().told(R.string.learning_change_refused) { refused++ })
            },
            "no engine to answer: nothing said" to { assertEquals(emptyList<String>(), Record { LearningResult.Unavailable }.told()) },
            "a change refused, the record stopped: restart first" to {
                assertEquals(listOf(text(R.string.learning_change_refused_not_saving)), stopped().told(R.string.learning_change_refused) { refused++ })
            },
            // kept in memory, it says so as it is
            "unkept, the record stopped: unkept" to { assertEquals(listOf(text(R.string.learning_unkept)), stopped().told { refused++ }) },
            "a change refused, not saving but rewriting: its own" to {
                val full = Record { LearningResult.Saving(saving = false, rewrites = true, whole = false, refused = it) }
                assertEquals(listOf(text(R.string.learning_change_refused)), full.told(R.string.learning_change_refused) { refused++ })
            },
        )
    }

    @Test
    @Uat("WD-46")
    fun anEditSaysWhatTheEngineAnswers() {
        val old = UserWord("某某", "mou mou", UserWord.Kind.LEARNED)
        fun edited(answer: LearningResult, read: Boolean, told: List<String>) {
            said.clear()
            val api = FakeHostApi()
            api.learned = { op -> if (op == LearningOp.EditWord(old, "某某", "mo mo")) answer else LearningResult.Saving(true, whole = true, refused = 0) }
            assertEquals("read", read, runBlocking { api.editUserWord(old, "某某", "mo mo") })
            ShadowLooper.idleMainLooper()
            assertEquals("told", told, said.toList())
        }
        assertRows(
            "edited: nothing said" to { edited(LearningResult.Done(), true, emptyList()) },
            "refused by the disk: said" to { edited(LearningResult.Failed, true, listOf(text(R.string.learning_change_refused))) },
            "does not read: the dialog's to say" to { edited(LearningResult.Unavailable, false, emptyList()) },
        )
    }
}
