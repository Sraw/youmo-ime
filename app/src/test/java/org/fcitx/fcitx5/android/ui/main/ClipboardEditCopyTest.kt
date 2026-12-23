/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.content.ClipData
import android.content.Intent
import android.os.Looper
import android.os.PersistableBundle
import android.view.View
import androidx.paging.PagingSource
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.clipboardManager
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

/** 复制 in the clipboard entry's editor: a password edited is a password still. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ClipboardEditCopyTest {

    private val main = shadowOf(Looper.getMainLooper())

    @Before
    fun fresh() = runBlocking {
        settle()
        ClipboardManager.resetDuplicateCheck()
        ClipboardManager.nukeTable()
        Unit
    }

    private suspend fun settle() = ClipboardManager.coroutineContext.job.children.forEach { it.join() }

    private fun recent() = runBlocking {
        settle()
        (ClipboardManager.recentEntries().load(PagingSource.LoadParams.Refresh(null, 50, false)) as PagingSource.LoadResult.Page).data
    }

    private fun copyFromTheEditor(sensitive: Boolean): List<Pair<String, Boolean>> {
        val clip = ClipData.newPlainText(null, "mima1234")
        if (sensitive) clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
        main.idleFor(Duration.ofSeconds(1))
        appContext.clipboardManager.setPrimaryClip(clip)
        val id = recent().single().id
        val page = Robolectric.buildActivity(ClipboardEditActivity::class.java, Intent().putExtra(ClipboardEditActivity.ENTRY_ID, id)).setup()
        until("the entry shown", step = main::idle) { page.get().findViewById<android.widget.EditText>(R.id.clipboard_edit_text).text.toString() == "mima1234" }
        main.idleFor(Duration.ofSeconds(1))
        page.get().findViewById<View>(R.id.clipboard_edit_copy).performClick()
        until("copied", step = main::idle) { appContext.clipboardManager.primaryClip?.description?.label == "" }
        main.idle()
        page.destroy()
        assertEquals(sensitive, appContext.clipboardManager.primaryClip!!.description.extras?.getBoolean(SENSITIVE) ?: false)
        return recent().map { it.text to it.sensitive }
    }

    @Test
    @Uat("TB-401")
    fun aPasswordCopiedFromItsEditorIsStillMarkedOne() = assertEquals(listOf("mima1234" to true), copyFromTheEditor(sensitive = true))

    @Test
    fun otherTextIsNotMarked() = assertEquals(listOf("mima1234" to false), copyFromTheEditor(sensitive = false))

    private companion object {
        const val SENSITIVE = "android.content.extra.IS_SENSITIVE"
    }
}
