/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.theme

import android.app.Activity
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.database.Cursor
import android.net.Uri
import android.os.Bundle
import android.os.Looper
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import androidx.recyclerview.widget.RecyclerView
import kotlinx.coroutines.job
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemePackFixture
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayOutputStream
import java.util.concurrent.CopyOnWriteArrayList

/** 导出 a theme, the page made anew (the screen turned) while the system's file saver is over it. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ThemeExportRecreatedTest : ThemePackFixture() {

    private val st = SettingsHarness()

    @After
    fun close() = st.close()

    // the page made anew holds the one restored, which the result comes to, beside its new one
    private val lists: List<ThemeListFragment>
        get() {
            fun Fragment.all(): List<Fragment> = listOf(this) + childFragmentManager.fragments.flatMap { it.all() }
            return st.activity.supportFragmentManager.fragments.flatMap { it.all() }.filterIsInstance<ThemeListFragment>()
        }

    private val out = ByteArrayOutputStream()

    /** What the saver made is written to [out]. */
    private fun exportedAcross(meanwhile: () -> Unit = {}): ByteArray {
        val theme = placed(zip("theme.xml" to xml("mint"))).first()
        st.open(SettingsRoute.Theme)
        ((lists.single().view as RecyclerView).adapter as ThemeListAdapter).onExportTheme(theme)
        val asked = shadowOf(st.activity).nextStartedActivityForResult
        assertEquals(Intent.ACTION_CREATE_DOCUMENT, asked.intent.action)
        st.recreate()
        meanwhile()
        val uri = Uri.parse("content://saver/mint")
        shadowOf(appContext.contentResolver).registerOutputStream(uri, out)
        st.activity.activityResultRegistry.dispatchResult(asked.requestCode, Activity.RESULT_OK, Intent().setData(uri))
        st.idle()
        val work = lists.map { it.lifecycleScope.coroutineContext.job }
        until("written", step = st::idle) { work.all { job -> job.children.none { it.isActive } } }
        return out.toByteArray()
    }

    @Test
    fun theThemeIsWrittenAllTheSame() {
        val written = exportedAcross()
        assertTrue("${written.size} bytes", written.isNotEmpty())
        assertEquals("mint", opened(written).staged.name)
    }

    /** The files app: another process, a cloud's maybe, so slow. */
    class Saver : ContentProvider() {
        override fun onCreate() = true
        override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
            if (method == "android:deleteDocument") deletedOnMain += Looper.myLooper() == Looper.getMainLooper()
            return Bundle()
        }

        override fun query(uri: Uri, projection: Array<out String>?, selection: String?, args: Array<out String>?, order: String?): Cursor? = null
        override fun getType(uri: Uri): String? = null
        override fun insert(uri: Uri, values: ContentValues?): Uri? = null
        override fun delete(uri: Uri, selection: String?, args: Array<out String>?) = 0
        override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?) = 0

        companion object {
            val deletedOnMain = CopyOnWriteArrayList<Boolean>()
        }
    }

    @Test
    fun goneMeanwhileItIsSaid() {
        Saver.deletedOnMain.clear()
        Robolectric.setupContentProvider(Saver::class.java, "saver")
        val written = exportedAcross { ThemeManager.Packs.first { it.file == "mint" }.let(ThemeManager::deleteTheme) }
        assertEquals(0, written.size)
        assertEquals("the saver's empty file, off the main thread", listOf(false), Saver.deletedOnMain)
        assertEquals(st.s(R.string.theme_export_gone), ShadowToast.getTextOfLatestToast())
    }

    @Test
    fun thePageMadeAnewHasEachTabOnceAndTakesAThemeItDoesNotListYet() {
        val theme = placed(zip("theme.xml" to xml("mint"))).first()
        st.open(SettingsRoute.Theme)
        st.recreate()
        val list = (lists.single().view as RecyclerView).adapter as ThemeListAdapter
        val entries = list.itemCount
        list.setThemes(emptyList())
        list.replaceTheme(theme)
        assertTrue("$entries", list.itemCount < entries)
    }
}
