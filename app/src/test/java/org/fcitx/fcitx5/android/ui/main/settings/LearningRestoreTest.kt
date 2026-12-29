/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Intent
import android.net.Uri
import androidx.fragment.app.Fragment
import androidx.fragment.app.FragmentActivity
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlinx.coroutines.MainScope
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostConnection
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.until
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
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
        val restore = LearningRestore(fragment, PageDialogs(fragment), { fcitx }) { ran++ }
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

    // the guide's 以前用过 picks it here; its own page asks and restores it
    @Test
    @Uat("GD-23")
    fun aWholeBackupGoesToTheBackupPage() {
        val activity = Robolectric.buildActivity(FragmentActivity::class.java).setup().get()
        val fragment = Fragment()
        activity.supportFragmentManager.beginTransaction().add(fragment, null).commitNow()
        val zip = ByteArrayOutputStream().also { out -> ZipOutputStream(out).use { it.putNextEntry(ZipEntry("youmo-backup.json")) } }.toByteArray()
        val uri = Uri.parse("content://files/youmo.zip")
        shadowOf(RuntimeEnvironment.getApplication().contentResolver).registerInputStreamSupplier(uri) { zip.inputStream() }
        val fcitx = FakeHostConnection(MainScope())
        LearningRestore(fragment, PageDialogs(fragment), { fcitx }).from(uri)
        var opened: Intent? = null
        until("the settings", step = ShadowLooper::idleMainLooper) { shadowOf(activity).nextStartedActivity?.also { opened = it } != null }
        assertEquals(Intent.ACTION_VIEW to uri, opened!!.action to opened!!.data)
        assertEquals(MainActivity::class.java.name, opened!!.component?.className)
        assertEquals(emptyList<String>(), fcitx.api.calls)
    }
}
