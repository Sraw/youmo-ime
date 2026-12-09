/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import androidx.fragment.app.Fragment
import androidx.fragment.app.FragmentActivity
import kotlinx.coroutines.MainScope
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.FakeHostConnection
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper
import org.robolectric.shadows.ShadowToast

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class LearningRestoreTest {

    // the engine's pending is what its next try goes by: the page says 没全存下, not done
    @Test
    fun aRestoreOrRevertNotAllSavedIsSaidSoAndNotDone() {
        val activity = Robolectric.buildActivity(FragmentActivity::class.java).setup().get()
        val fragment = Fragment()
        activity.supportFragmentManager.beginTransaction().add(fragment, null).commitNow()
        val fcitx = FakeHostConnection(MainScope())
        var ran = 0
        val restore = LearningRestore(fragment, { fcitx }) { ran++ }
        for (pending in listOf(true, false)) {
            ShadowToast.reset()
            fcitx.api.learned = { BackupResult(pending = pending) }
            var done = 0
            restore.run(BackupOp.Revert) { done++ }
            ShadowLooper.idleMainLooper()
            val said = if (pending) RuntimeEnvironment.getApplication().getString(R.string.learning_not_all_saved) else null
            assertEquals("pending $pending", said to (if (pending) 0 else 1), ShadowToast.getTextOfLatestToast() to done)
        }
        assertEquals(2, ran)
    }
}
