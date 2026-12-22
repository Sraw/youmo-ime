/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.theme

import android.app.Activity
import android.content.Intent
import android.net.Uri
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
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayOutputStream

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

    @Test
    fun goneMeanwhileItIsSaid() {
        val written = exportedAcross { ThemeManager.Packs.first { it.file == "mint" }.let(ThemeManager::deleteTheme) }
        assertEquals(0, written.size)
        assertEquals(st.s(R.string.theme_export_gone), ShadowToast.getTextOfLatestToast())
    }
}
