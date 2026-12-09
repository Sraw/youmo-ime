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
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.junit.After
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

    @After
    fun tearDown() {
        EngineNotices.sayer = null
    }

    @Test
    @Uat("WD-46")
    fun aPagesRefusedChangeIsToldOnceEachTimeAndNoOtherIs() {
        val said = ArrayList<String>()
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
        var refused = 3
        val api = FakeHostApi()
        // what was refused before the change is not the change's
        api.learned = { LearningResult.Saving(saving = true, whole = false, refused = refused) }
        fun told(@StringRes id: Int = R.string.learning_unkept, change: () -> Unit): List<String> {
            said.clear()
            runBlocking { api.sayIfNotKept(id) { change() } }
            ShadowLooper.idleMainLooper()
            return said.toList()
        }
        fun text(@StringRes id: Int) = RuntimeEnvironment.getApplication().getString(id)
        assertEquals(emptyList<String>(), told { })
        // the engine's own notice would be the second
        repeat(2) {
            assertEquals(listOf(text(R.string.learning_unkept)), told {
                refused++
                EngineNotices.failedOnce(R.string.learning_unkept)
            })
        }
        assertEquals(listOf(text(R.string.learning_change_refused)), told(R.string.learning_change_refused) { refused++ })
        api.learned = { LearningResult.Unavailable }
        assertEquals(emptyList<String>(), told { })
        // freed storage does not help a record that takes neither writes nor a rewrite; one kept in memory says so still
        api.learned = { LearningResult.Saving(saving = false, rewrites = false, whole = false, refused = refused) }
        assertEquals(listOf(text(R.string.learning_change_refused_not_saving)), told(R.string.learning_change_refused) { refused++ })
        assertEquals(listOf(text(R.string.learning_unkept)), told { refused++ })
        api.learned = { LearningResult.Saving(saving = false, rewrites = true, whole = false, refused = refused) }
        assertEquals(listOf(text(R.string.learning_change_refused)), told(R.string.learning_change_refused) { refused++ })
    }

    // an edit the disk would make one more word is not made, and said; the new one taken back where the disk lets it
    @Test
    @Uat("WD-46")
    fun anEditTheDiskRefusesIsNotLeftAsOneMoreWord() {
        val said = ArrayList<String>()
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
        fun text(@StringRes id: Int) = RuntimeEnvironment.getApplication().getString(id)
        val old = UserWord("某某", "mou mou", UserWord.Kind.ADDED)
        // how many removals the disk refuses, the first ones
        for ((refusing, left, told) in listOf(
            Triple(0, listOf("mo mo"), emptyList()),
            Triple(1, listOf("mou mou"), listOf(text(R.string.learning_change_refused))),
            Triple(2, listOf("mou mou", "mo mo"), listOf(text(R.string.learning_edit_refused))),
        )) {
            said.clear()
            var refused = 0
            var refuse = refusing
            val api = FakeHostApi()
            api.userWords += old
            api.learned = { LearningResult.Saving(saving = true, whole = refused == 0, refused = refused) }
            val disk = object : HostApi by api {
                override suspend fun removeUserWords(words: List<UserWord>) {
                    if (refuse-- > 0) refused++ else api.removeUserWords(words)
                }
            }
            assertTrue(runBlocking { disk.editUserWord(old, "某某", "mo mo") })
            ShadowLooper.idleMainLooper()
            assertEquals("refusing $refusing", left, api.userWords.map { it.pinyin })
            assertEquals("refusing $refusing", told, said.toList())
        }
    }
}
