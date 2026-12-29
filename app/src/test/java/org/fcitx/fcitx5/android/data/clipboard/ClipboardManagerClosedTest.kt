/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.clipboard

import androidx.paging.PagingSource
import androidx.room.Room
import kotlinx.coroutines.job
import kotlinx.coroutines.test.runTest
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.UserDataManager
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardDatabase
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

// under the app, whose start opens the clipboard database
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ClipboardManagerClosedTest {

    // this object outlives each test's app
    @Before
    fun forgetTheLastTestsClip() {
        ClipboardManager.resetDuplicateCheck()
    }

    // between an import's close and the reopen, Room throws (IllegalStateException, or its closed scope's cancellation):
    // the IME's launches would crash, and the reopen kept the closed database, which then reads as open
    @Test
    fun callsOnTheDatabaseAnImportClosedGetNothingAndTheReopenStillOpensTheNewFile() = runTest {
        val context = RuntimeEnvironment.getApplication()
        ClipboardManager.coroutineContext.job.children.forEach { it.join() }
        ClipboardManager.closeDatabase()
        assertNull(ClipboardManager.get(1))
        assertEquals(emptyList<ClipboardEntry>(), ClipboardManager.entries(favorite = true))
        // the panel's filter, whose launch has no handler either
        val load = PagingSource.LoadParams.Refresh<Int>(key = null, loadSize = 16, placeholdersEnabled = true)
        assertTrue(ClipboardManager.entriesOf(listOf(1)).load(load) is PagingSource.LoadResult.Error)
        assertEquals(emptyList<Pair<Int, Int>>(), ClipboardManager.kinds(favorite = false, masked = true))
        assertEquals(0, ClipboardManager.outdatedBy(0))
        assertNull(ClipboardManager.favorite(1))
        assertNull(ClipboardManager.favoritesToBackUp())
        ClipboardManager.delete(1)
        val imported = context.getDatabasePath("imported")
        imported.delete()
        val id = Room.databaseBuilder(context, ClipboardDatabase::class.java, imported.name).build().run {
            val rowId = clipboardDao().insert(ClipboardEntry(text = "imported", timestamp = 1000L))
            close()
            rowId.toInt()
        }
        val clbdb = context.getDatabasePath("clbdb")
        listOf("", "-wal", "-shm").forEach {
            val from = File(imported.path + it)
            val to = File(clbdb.path + it)
            if (from.exists()) from.copyTo(to, overwrite = true) else to.delete()
        }
        importedClipboardMarker(UserDataManager.appDirs.dataBases).createNewFile()
        ClipboardManager.reopenDatabase()
        assertEquals("imported", ClipboardManager.get(id)?.text)
    }
}
