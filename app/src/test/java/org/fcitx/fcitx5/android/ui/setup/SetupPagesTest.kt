/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.content.Context
import android.os.Looper
import android.provider.Settings
import android.view.View
import android.widget.Button
import android.widget.RadioButton
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import androidx.viewpager2.widget.ViewPager2
import io.mockk.every
import io.mockk.mockkObject
import io.mockk.unmockkObject
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.FakeHostConnection
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.ImPicks
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Shelf
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.utils.InputMethodUtil
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import org.robolectric.annotation.Config

/** What the guide's enable, select and text-pack pages show; their steps and order are SetupActivityTest's. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SetupPagesTest {

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val api = FakeHostApi()
    private val before = HostDaemon.testConnection
    private val controllers = mutableListOf<ActivityController<SetupActivity>>()
    private val internal get() = AppPrefs.getInstance().internal

    private fun entry(name: String) = InputMethodEntry(name, name, "", name, "zh_CN")

    @Before
    fun setUp() {
        api.availableIme = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        api.enabledIme = api.availableIme
        HostDaemon.testConnection = { FakeHostConnection(scope, api) }
        GuideModel.configWritable = { true }
        internal.guidePending.setValue(true)
        internal.introSeen.setValue(IntroPages.newest)
        internal.guideStep.setValue("")
    }

    // the shelf, the results and the flags are the process's: a later test must not find them set
    @After
    fun tearDown() {
        controllers.forEach { runCatching { it.pause().stop().destroy() } }
        HostDaemon.testConnection = before
        PackImports.reset()
        TestShelves.use()
        SetupActivity.skipped = false
        internal.guidePending.setValue(false)
        internal.guideStep.setValue("")
        scope.cancel()
    }

    private fun open(page: String): SetupActivity {
        val c = Robolectric.buildActivity(SetupActivity::class.java, SetupActivity.guide(context, page)).setup()
        controllers += c
        settle(c.get())
        return c.get()
    }

    // the pager makes its pages as a drawn frame would
    private fun settle(a: SetupActivity) {
        shadowOf(Looper.getMainLooper()).idle()
        a.window.decorView.run {
            measure(View.MeasureSpec.makeMeasureSpec(WIDTH, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(HEIGHT, View.MeasureSpec.EXACTLY))
            layout(0, 0, WIDTH, HEIGHT)
        }
        shadowOf(Looper.getMainLooper()).idle()
    }

    private fun SetupActivity.texts(): List<TextView> =
        KeyboardHarness.all(window.decorView).filter { it.isShown }.filterIsInstance<TextView>().toList()

    private fun SetupActivity.shows(text: String) = texts().any { it.text.toString() == text }

    /** Laid out as the welcome and text-pack pages: a heading from the top, the app's icon small beside it. */
    @Test
    @Uat("GD-01")
    fun theSystemStepsReadAsTheOtherPages() {
        val a = open(GuidePolicy.ENABLE)
        val title = a.findViewById<TextView>(R.id.title_text)
        assertEquals(a.getString(R.string.enable_ime), title.text.toString())
        assertTrue(title.isAccessibilityHeading)
        val icon = a.findViewById<View>(R.id.app_icon)
        assertEquals(title.parent, icon.parent)
        assertTrue(icon.height <= a.resources.displayMetrics.density * 40)
        assertTrue(title.top < a.findViewById<View>(R.id.action_button).top)
        assertEquals(a.getString(R.string.guide_enable_go), a.findViewById<Button>(R.id.action_button).text.toString())
        assertTrue(a.shows(a.getString(R.string.learning_restore_onboarding)))
        val select = open(GuidePolicy.SELECT)
        assertTrue(select.texts().any { it.id == R.id.title_text && it.text.toString() == select.getString(R.string.guide_select_title) })
    }

    /** Where the system's picker does not come up or lacks this keyboard: its settings, from the select page alone. */
    @Test
    @Uat("GD-20")
    fun theSelectPageOpensTheSystemsKeyboardSettings() {
        val enable = open(GuidePolicy.ENABLE)
        assertFalse(enable.shows(enable.getString(R.string.guide_ime_settings)))
        val a = open(GuidePolicy.SELECT)
        val line = a.texts().single { it.text.toString() == a.getString(R.string.guide_ime_settings) }
        assertTrue(line.performClick())
        assertEquals(Settings.ACTION_INPUT_METHOD_SETTINGS, shadowOf(a).nextStartedActivity?.action)
    }

    /** One heading on every page: the app's icon small, the title beside it. */
    @Test
    @Uat("GD-01")
    fun everyPagesHeadingIsTheIconAndTheTitle() {
        TestShelves.use(text = true, voice = false)
        val ids = listOf(GuidePolicy.WELCOME, GuidePolicy.ENABLE, GuidePolicy.SELECT, GuidePolicy.PACK, GuidePolicy.IMS) +
            (GuidePolicy.FEATURE + IntroPages.GUIDE.first())
        for (id in ids) {
            val a = open(id)
            val title = a.texts().firstOrNull { it.id == R.id.title_text && it.text.toString() == a.titleOf(id) }
            requireNotNull(title) { "no heading on $id" }
            val icon = (title.parent as View).findViewById<View>(R.id.app_icon)
            assertTrue(id, icon.isShown && icon.height <= a.resources.displayMetrics.density * 40)
            assertTrue(id, title.isAccessibilityHeading)
        }
    }

    /** What the status line says (已导入文字包 v1) is not said again, nor the note for one without it. */
    @Test
    @Uat("GD-09")
    fun theTextPackImportedIsSaidOnce() {
        val manifest = (TestShelves.use(text = true, voice = false).status(PackKind.TEXT) as PackStatus.Ready).manifest
        PackImports.finished(listOf(PackImports.Outcome("youmo-text-v1.youmopack", ImportResult.Imported(manifest, null))))
        val a = open(GuidePolicy.PACK)
        assertTrue(a.shows(a.getString(R.string.guide_pack_ready, manifest.version)))
        val saying = a.texts().map { it.text.toString() }.filter { "v${manifest.version}" in it }
        assertEquals(saying.toString(), 1, saying.size)
        assertFalse(a.shows(a.getString(R.string.guide_pack_skip_note)))
    }

    @Test
    fun withoutTheTextPackTheNoteSaysWhy() {
        TestShelves.use(text = false, voice = false)
        val a = open(GuidePolicy.PACK)
        assertTrue(a.shows(a.getString(R.string.guide_pack_skip_note)))
    }

    /** Each row's second line tells it from the others: no two input methods share a description. */
    @Test
    fun eachInputMethodSaysWhatItIs() {
        assertEquals(ImPicks.LISTED.toSet(), ImPicksFragment.DESCRIPTIONS.keys)
        val lines = ImPicksFragment.DESCRIPTIONS.values.map(context::getString)
        assertEquals(lines.toString(), lines.size, lines.toSet().size)
    }

    @Test
    fun xiaoheIsTheFirstOfTheSchemes() {
        val a = open(GuidePolicy.IMS)
        val schemes = ShuangpinNames.offered(context, "").mapNotNull { ShuangpinNames.of(context, it) }
        val shown = KeyboardHarness.all(a.window.decorView).filterIsInstance<RadioButton>().map { it.text.toString() }.filter(schemes::contains).toList()
        assertEquals(schemes.toSet(), shown.toSet())
        assertEquals(context.getString(R.string.shuangpin_xiaohe), shown.first())
    }

    private companion object {
        const val WIDTH = 1080
        const val HEIGHT = 2400
    }

    // enabled and selected, the keys still type no Chinese without it
    @Test
    @Uat("GD-22")
    fun theLastPageSaysNoTextPackIsIn() {
        TestShelves.use(text = false, voice = false)
        mockkObject(InputMethodUtil)
        try {
            every { InputMethodUtil.isEnabled() } returns true
            every { InputMethodUtil.isSelected() } returns true
            val a = open(GuidePolicy.PACK)
            a.findViewById<ViewPager2>(R.id.viewpager).setCurrentItem(a.pages.lastIndex, false)
            settle(a)
            assertTrue(a.shows(a.getString(R.string.guide_no_text_pack)))
        } finally {
            unmockkObject(InputMethodUtil)
        }
    }

    // a pack that is there and not usable is not one never imported
    @Test
    @Uat("GD-22")
    fun theLastPageSaysWhatIsWrongWithTheTextPack() {
        val whole = TestShelves.shelf(PackKind.TEXT)
        val manifest = (whole.status(PackKind.TEXT) as PackStatus.Ready).manifest
        PackStore.useShelf(object : Shelf by whole {
            override fun status(kind: PackKind) = PackStatus.Damaged(manifest)
        })
        mockkObject(InputMethodUtil)
        try {
            every { InputMethodUtil.isEnabled() } returns true
            every { InputMethodUtil.isSelected() } returns true
            val a = open(GuidePolicy.PACK)
            a.findViewById<ViewPager2>(R.id.viewpager).setCurrentItem(a.pages.lastIndex, false)
            settle(a)
            assertTrue(a.shows(a.getString(R.string.pack_text_status, a.getString(R.string.pack_status_damaged, manifest.version))))
        } finally {
            unmockkObject(InputMethodUtil)
            TestShelves.use()
        }
    }
}
