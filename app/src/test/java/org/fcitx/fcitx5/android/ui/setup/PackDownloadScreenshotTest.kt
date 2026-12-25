/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import androidx.core.view.descendants
import androidx.core.view.isVisible
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.comparesScreenshots
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** The guide's page and the resource packs' with no pack in: where one comes from. As LooksScreenshotTest's, `-PthemeShots=<dir>` for the eye. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class PackDownloadScreenshotTest : SetupActivityFixture() {

    @get:Rule
    val prefs = PrefsRule()

    @Before
    fun noPack() {
        TestShelves.use(text = false, voice = false)
    }

    @After
    fun packs() {
        TestShelves.use()
    }

    private fun shoot(name: String, v: View) {
        v.jumpDrawablesToCurrentState()
        val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
        v.draw(Canvas(b))
        System.getProperty("themeShots.dir")?.takeIf { it.isNotEmpty() }?.let { dir ->
            File(dir).mkdirs()
            File(dir, "$name.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
        if (comparesScreenshots) {
            b.captureRoboImage("src/test/screenshots/PackDownloadScreenshotTest/$name.png", RoborazziOptions(recordOptions = RoborazziOptions.RecordOptions(resizeScale = 0.5)))
        }
    }

    private fun thePage(name: String) {
        val a = guide(GuidePolicy.PACK).get()
        a.window.decorView.run {
            val m = resources.displayMetrics
            measure(View.MeasureSpec.makeMeasureSpec(m.widthPixels, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(m.heightPixels, View.MeasureSpec.EXACTLY))
            layout(0, 0, m.widthPixels, m.heightPixels)
        }
        idle()
        shoot(name, a.window.decorView)
    }

    @Test
    fun theGuidesPage() = thePage("guide_light")

    @Test
    @Config(qualifiers = "zh-rCN-w393dp-h851dp-port-night-440dpi")
    fun theGuidesPageDark() = thePage("guide_dark")

    @Test
    fun thePacksPage() = SettingsHarness().use { st ->
        st.activity
        st.open(SettingsRoute.Packs)
        shoot("packs_light", st.activity.window.decorView)
    }

    @Test
    @Config(qualifiers = "zh-rCN-w393dp-h851dp-port-night-440dpi")
    fun thePacksPageDark() = SettingsHarness().use { st ->
        st.activity
        st.open(SettingsRoute.Packs)
        shoot("packs_dark", st.activity.window.decorView)
    }

    private val pages = listOf(
        "GitHub 下载" to "https://github.com/Sraw/youmo-ime/releases",
        "123 云盘下载" to "https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB#",
    )

    private fun assertOpens(a: Activity, url: String) {
        val opened = shadowOf(a).nextStartedActivity
        assertEquals(Intent.ACTION_VIEW, opened.action)
        assertEquals(url, opened.dataString)
    }

    @Test
    fun theGuidesButtonsOpenTheDownloads() {
        val a = guide(GuidePolicy.PACK).get()
        for ((name, url) in pages) {
            (a.window.decorView as ViewGroup).descendants.filterIsInstance<Button>().first { it.isVisible && it.text.toString() == name }.performClick()
            assertOpens(a, url)
        }
    }

    @Test
    fun thePacksRowsOpenTheDownloads() = SettingsHarness().use { st ->
        st.activity
        st.open(SettingsRoute.Packs)
        for ((name, url) in pages) {
            st.preferences().first { it.title.toString() == name }.performClick()
            assertOpens(st.activity, url)
        }
    }
}
