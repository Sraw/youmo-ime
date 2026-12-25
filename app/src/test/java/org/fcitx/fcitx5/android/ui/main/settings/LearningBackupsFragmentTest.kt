/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import io.mockk.every
import io.mockk.mockk
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.learn.LearningFiles
import org.fcitx.fcitx5.android.utils.formatDateTime
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class LearningBackupsFragmentTest {

    // a copy left by a restore long ago is not taken for the latest one's
    @Test
    fun goingBackSaysWhenTheCopyIsFrom() {
        val ctx = RuntimeEnvironment.getApplication()
        val made = 1_765_000_000_000L
        assertEquals(ctx.getString(R.string.learning_revert_confirm_dated, formatDateTime(made)), LearningBackupsFragment.revertQuestion(ctx, made))
        assertTrue(LearningBackupsFragment.revertQuestion(ctx, made).contains(formatDateTime(made)))
        // its head unread, or none
        for (unknown in listOf(0L, null)) assertEquals(ctx.getString(R.string.learning_revert_confirm), LearningBackupsFragment.revertQuestion(ctx, unknown))
    }

    // the words' export is the learning's copy, saved only once the warning is accepted
    @Test
    fun aCopyIsSavedOnlyAfterTheWarningIsAccepted() {
        val saved = ArrayList<String>()
        var asked: Int? = null
        var accept: () -> Unit = {}
        val restore = mockk<LearningRestore>()
        every { restore.confirm(R.string.export_words, any<Int>(), any()) } answers {
            asked = secondArg()
            accept = thirdArg()
        }
        LearningBackupsFragment.askSaveCopy(restore, R.string.export_words, "youmo-words", saved::add)
        assertEquals(R.string.learning_save_copy_warning, asked)
        assertTrue(saved.isEmpty())
        accept()
        assertTrue(saved.single().let { it.startsWith("youmo-words-") && it.endsWith(LearningFiles.BACKUP_EXTENSION) })
    }
}
