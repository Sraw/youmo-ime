/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Looper
import android.view.View
import android.view.inputmethod.InputMethodInfo
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.CheckBox
import android.widget.RadioButton
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.test.core.app.ApplicationProvider
import androidx.viewpager2.widget.ViewPager2
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.FakeHostConnection
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.utils.InputMethodUtil
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import org.robolectric.annotation.Config

/** The guide, the intros and the two system steps, on a [FakeHostApi]; which opens when is GuidePolicyTest's. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SetupActivityTest {

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val api = FakeHostApi()

    /** A host that answers the read and then, set, no more. */
    private var unreached = false

    /** Set, the host answers once it completes. */
    private var held: kotlinx.coroutines.CompletableDeferred<Unit>? = null

    private val connection = object : HostConnection {
        private val fake = FakeHostConnection(scope, api)
        override val lifecycleScope get() = fake.lifecycleScope
        override fun <T> runImmediately(block: suspend HostApi.() -> T): T = fake.runImmediately(block)
        override suspend fun <T> runOnReady(block: suspend HostApi.() -> T): T {
            check(!unreached) { "host gone" }
            held?.await()
            return fake.runOnReady(block)
        }
        override fun runIfReady(block: suspend HostApi.() -> Unit) = fake.runIfReady(block)
    }

    private val internal get() = AppPrefs.getInstance().internal
    private val pinyinKeyboard get() = AppPrefs.getInstance().keyboard.pinyinKeyboard
    private val before = HostDaemon.testConnection
    private val controllers = mutableListOf<ActivityController<SetupActivity>>()

    private fun entry(name: String) = InputMethodEntry(name, name, "", name, "zh_CN")

    @Before
    fun setUp() {
        api.availableIme = (ALL_LISTED + InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        api.enabledIme = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        HostDaemon.testConnection = { connection }
        GuideModel.configWritable = { true }
        SetupActivity.skipped = false
        pinyinKeyboard.setValue(PinyinKeyboard.Full)
        internal.guidePending.setValue(true)
        internal.introSeen.setValue(IntroPages.newest)
        internal.introNever.setValue(false)
        internal.guideStep.setValue("")
    }

    // the flag and the seams are the process's: a later test must not find them set
    @After
    fun tearDown() {
        controllers.forEach { runCatching { it.pause().stop().destroy() } }
        HostDaemon.testConnection = before
        GuideModel.configWritable = { true }
        SetupActivity.skipped = false
        held = null
        pinyinKeyboard.setValue(PinyinKeyboard.Full)
        internal.guidePending.setValue(false)
        internal.introSeen.setValue(IntroPages.newest)
        internal.introNever.setValue(false)
        internal.guideStep.setValue("")
        enable(false)
        scope.cancel()
    }

    private fun idle() = shadowOf(Looper.getMainLooper()).idle()

    private fun launch(intent: Intent, saved: Bundle? = null): ActivityController<SetupActivity> {
        val c = Robolectric.buildActivity(SetupActivity::class.java, intent)
        if (saved == null) c.setup() else c.setup(saved)
        controllers += c
        settle(c.get())
        return c
    }

    // the pager makes its pages as a drawn frame would
    private fun settle(activity: SetupActivity) {
        idle()
        activity.window.decorView.let {
            it.measure(View.MeasureSpec.makeMeasureSpec(WIDTH, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(HEIGHT, View.MeasureSpec.EXACTLY))
            it.layout(0, 0, WIDTH, HEIGHT)
        }
        idle()
    }

    /** Waited for, as a write first asks the storage off the main thread. */
    private fun until(activity: SetupActivity, what: String, done: () -> Boolean) {
        repeat(WAITS) {
            settle(activity)
            if (done()) return
            Thread.sleep(WAIT_MS)
        }
        error("never $what")
    }

    private fun SetupActivity.pager() = findViewById<ViewPager2>(R.id.viewpager)
    private fun SetupActivity.at() = pages[pager().currentItem]

    private fun SetupActivity.go(id: String) {
        pager().setCurrentItem(pages.indexOf(id), false)
        settle(this)
    }

    private fun SetupActivity.click(id: Int) {
        findViewById<Button>(id).performClick()
        settle(this)
    }

    private fun SetupActivity.views(): List<View> = KeyboardHarness.all(window.decorView).filter { it.isShown }.toList()

    private fun SetupActivity.box(im: String): CheckBox =
        views().filterIsInstance<CheckBox>().first { it.text.startsWith(InputMethodNames.of(this, im, im)) }

    private fun SetupActivity.radio(text: String): RadioButton = views().filterIsInstance<RadioButton>().first { it.text == text }

    private fun SetupActivity.shows(text: String) = views().filterIsInstance<TextView>().any { it.text.toString() == text }

    private fun guide(start: String = GuidePolicy.WELCOME) = launch(SetupActivity.guide(context, start))

    private fun onIms(): SetupActivity = guide().get().apply {
        go(GuidePolicy.IMS)
        until(this, "read") { views().any { it is CheckBox } }
    }

    private fun enable(on: Boolean) {
        val ours = InputMethodInfo(context.packageName, InputMethodUtil.serviceName, "幽默输入法", null)
        shadowOf(context.getSystemService(InputMethodManager::class.java)).setEnabledInputMethodInfoList(if (on) listOf(ours) else emptyList())
    }

    private fun writes() = api.calls.filter { it.startsWith("setEnabledIme") || it.startsWith("setImOptions") }

    @Test
    @Uat("GD-01")
    fun theGuidesPagesInOrder() {
        val a = guide().get()
        assertEquals(
            listOf(GuidePolicy.WELCOME, GuidePolicy.ENABLE, GuidePolicy.SELECT, GuidePolicy.PACK, GuidePolicy.IMS) + IntroPages.GUIDE.map { GuidePolicy.FEATURE + it },
            a.pages,
        )
        assertEquals(GuidePolicy.WELCOME, a.at())
        assertEquals(View.INVISIBLE, a.findViewById<View>(R.id.prev_button).visibility)
        assertEquals(a.getString(R.string.guide_skip_guide), a.findViewById<Button>(R.id.skip_button).text)
        assertEquals(a.getString(R.string.guide_start), a.findViewById<Button>(R.id.next_button).text)
    }

    @Test
    @Uat("GD-01")
    fun backIsThePreviousPageAndOnTheFirstItLeaves() {
        val a = guide().get()
        a.click(R.id.next_button)
        a.click(R.id.next_button)
        assertEquals(GuidePolicy.SELECT, a.at())
        assertEquals(GuidePolicy.SELECT, internal.guideStep.getValue())
        a.onBackPressedDispatcher.onBackPressed()
        settle(a)
        assertEquals(GuidePolicy.ENABLE, a.at())
        a.click(R.id.prev_button)
        assertEquals(GuidePolicy.WELCOME, a.at())
        a.onBackPressedDispatcher.onBackPressed()
        assertTrue(a.isFinishing)
        assertTrue(SetupActivity.skipped)
        // left, not ended: the guide resumes in the next process
        assertTrue(internal.guidePending.getValue())
    }

    @Test
    fun aStepDoneSaysSoAndIsNotSkipped() {
        enable(true)
        val a = guide(GuidePolicy.ENABLE).get()
        assertEquals(GuidePolicy.ENABLE, a.at())
        assertTrue(a.shows(a.getString(R.string.guide_enabled)))
        assertEquals(View.INVISIBLE, a.findViewById<View>(R.id.skip_button).visibility)
    }

    @Test
    fun selectBeforeEnableSaysToEnableFirst() {
        val a = guide(GuidePolicy.SELECT).get()
        assertEquals(GuidePolicy.SELECT, a.at())
        val button = a.findViewById<Button>(R.id.action_button)
        assertFalse(button.isEnabled)
        assertEquals(a.getString(R.string.guide_enable_first, a.getString(R.string.app_name)), button.text)
    }

    @Test
    @Uat("GD-02")
    fun theInputMethodPageWritesWhatIsTickedInTheirOrder() {
        val a = onIms()
        assertTrue(a.box(InputMethodCatalog.PINYIN).isChecked)
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        a.radio(ShuangpinNames.of(a, EngineSettings.SHOUDAO) ?: EngineSettings.SHOUDAO).performClick()
        a.box(InputMethodCatalog.PINYIN).performClick()
        a.box(InputMethodCatalog.WUBI).performClick()
        settle(a)
        a.click(R.id.next_button)
        until(a, "written") { a.at() != GuidePolicy.IMS }
        assertEquals(listOf(InputMethodCatalog.SHUANGPIN, InputMethodCatalog.WUBI, InputMethodCatalog.ENGLISH), api.enabledIme.map { it.uniqueName })
        assertEquals(mapOf(EngineSettings.SHUANGPIN_PROFILE to EngineSettings.SHOUDAO), kotlinx.coroutines.runBlocking { api.imOptions(InputMethodCatalog.SHUANGPIN) })
        // pinyin not ticked: its keyboard is not written
        assertEquals(PinyinKeyboard.Full, pinyinKeyboard.getValue())
    }

    @Test
    @Uat("GD-02", "GD-19")
    fun theSchemeAndTheKeyboardTappedStayChecked() {
        val a = onIms()
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        val shoudao = a.radio(ShuangpinNames.of(a, EngineSettings.SHOUDAO) ?: EngineSettings.SHOUDAO)
        shoudao.performClick()
        settle(a)
        assertTrue(shoudao.isChecked)
        assertEquals(shoudao.id, (shoudao.parent as android.widget.RadioGroup).checkedRadioButtonId)
        val nine = a.radio(a.getString(PinyinKeyboard.NineKeys.stringRes))
        nine.performClick()
        settle(a)
        assertTrue(nine.isChecked)
        assertEquals(nine.id, (nine.parent as android.widget.RadioGroup).checkedRadioButtonId)
    }

    /** Enabled in the system's settings, back on the guide: the page made beside it before says so when it is turned to. */
    @Test
    fun selectMadeBeforeEnablingFollowsItWhenTurnedTo() {
        val a = guide(GuidePolicy.ENABLE).get()
        a.go(GuidePolicy.SELECT)
        a.go(GuidePolicy.ENABLE)
        enable(true)
        a.go(GuidePolicy.SELECT)
        val button = a.views().filterIsInstance<Button>().first { it.id == R.id.action_button }
        assertTrue(button.isEnabled)
        assertEquals(a.getString(R.string.select_ime), button.text)
    }

    /** A restore or the system's settings changed the list meanwhile: picks not touched follow it, touched ones stay. */
    @Test
    @Uat("GD-07", "GD-08")
    fun theListChangedMeanwhileIsReadAgainWhenUntouched() {
        val a = onIms()
        a.go(GuidePolicy.PACK)
        api.enabledIme = listOf(InputMethodCatalog.WUBI, InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        a.go(GuidePolicy.IMS)
        until(a, "read again") { a.box(InputMethodCatalog.WUBI).isChecked }
        assertFalse(a.box(InputMethodCatalog.PINYIN).isChecked)
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        a.go(GuidePolicy.PACK)
        api.enabledIme = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        a.go(GuidePolicy.IMS)
        settle(a)
        assertTrue(a.box(InputMethodCatalog.WUBI).isChecked)
        assertTrue(a.box(InputMethodCatalog.SHUANGPIN).isChecked)
        assertFalse(a.box(InputMethodCatalog.PINYIN).isChecked)
    }

    @Test
    @Uat("GD-18")
    fun theReaderHearsThePageItsCountAndEachTicksPlace() {
        val a = onIms()
        val at = a.pages.indexOf(GuidePolicy.IMS)
        assertEquals(
            a.getString(R.string.guide_page_of, at + 1, a.pages.size, a.getString(R.string.guide_ims_title)),
            ViewCompat.getAccessibilityPaneTitle(a.pager()),
        )
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        assertEquals(a.getString(R.string.guide_ims_ticked, 1), ViewCompat.getStateDescription(a.box(InputMethodCatalog.PINYIN)))
        assertEquals(a.getString(R.string.guide_ims_ticked, 2), ViewCompat.getStateDescription(a.box(InputMethodCatalog.SHUANGPIN)))
        val wubi = ViewCompat.getStateDescription(a.box(InputMethodCatalog.WUBI))
        assertTrue((1..9).none { wubi == a.getString(R.string.guide_ims_ticked, it) })
        a.go(GuidePolicy.FEATURE + IntroPages.GUIDE.first())
        val page = IntroPages.page(IntroPages.GUIDE.first())!!
        val image = a.views().filterIsInstance<android.widget.ImageView>().first { it.id == R.id.page_image }
        assertEquals(a.getString(page.alt), image.contentDescription)
        assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO, a.findViewById<View>(R.id.page_dots).importantForAccessibility)
    }

    @Test
    @Uat("GD-03")
    fun pinyinsKeyboardIsWrittenAndThePageAgainUnchangedWritesNothing() {
        val a = onIms()
        a.radio(a.getString(R.string.keyboard_nine)).performClick()
        settle(a)
        a.click(R.id.next_button)
        until(a, "written") { a.at() != GuidePolicy.IMS }
        assertEquals(PinyinKeyboard.NineKeys, pinyinKeyboard.getValue())
        assertEquals(emptyList<String>(), writes())
        // the guide opened anew reads what is now the user's
        val again = onIms()
        assertTrue(again.radio(again.getString(R.string.keyboard_nine)).isChecked)
        again.click(R.id.next_button)
        until(again, "on") { again.at() != GuidePolicy.IMS }
        assertEquals(emptyList<String>(), writes())
        assertEquals(PinyinKeyboard.NineKeys, pinyinKeyboard.getValue())
    }

    @Test
    @Uat("GD-04")
    fun noneTickedWritesNothingAndSaysSo() {
        val a = onIms()
        a.box(InputMethodCatalog.PINYIN).performClick()
        settle(a)
        assertTrue(a.shows(a.getString(R.string.guide_ims_none)))
        a.click(R.id.next_button)
        until(a, "on") { a.at() != GuidePolicy.IMS }
        assertEquals(emptyList<String>(), writes())
        assertEquals(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH), api.enabledIme.map { it.uniqueName })
    }

    @Test
    fun anUnwritableConfigKeepsThePage() {
        GuideModel.configWritable = { false }
        val a = onIms()
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        a.click(R.id.next_button)
        until(a, "refused") { a.shows(a.getString(R.string.guide_ims_unwritable)) }
        assertEquals(GuidePolicy.IMS, a.at())
        assertEquals(emptyList<String>(), writes())
    }

    @Test
    fun anEngineNotReachedKeepsThePage() {
        val a = onIms()
        unreached = true
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        a.click(R.id.next_button)
        until(a, "refused") { a.shows(a.getString(R.string.guide_ims_unwritten)) }
        assertEquals(GuidePolicy.IMS, a.at())
        assertEquals(emptyList<String>(), writes())
    }

    @Test
    fun anEngineNotReadSaysSoAndRetries() {
        unreached = true
        val a = guide().get()
        a.go(GuidePolicy.IMS)
        until(a, "unread") { a.shows(a.getString(R.string.guide_ims_unread)) }
        unreached = false
        a.views().filterIsInstance<Button>().first { it.text == a.getString(R.string.guide_retry) }.performClick()
        until(a, "read") { a.views().any { it is CheckBox } }
    }

    @Test
    @Uat("GD-06")
    fun aRotationAndAProcessDeathKeepThePageAndTheTicks() {
        val c = guide()
        val a = c.get()
        a.go(GuidePolicy.IMS)
        until(a, "read") { a.views().any { it is CheckBox } }
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        c.recreate()
        val turned = c.get()
        until(turned, "read") { turned.views().any { it is CheckBox } }
        assertEquals(GuidePolicy.IMS, turned.at())
        assertTrue(turned.box(InputMethodCatalog.SHUANGPIN).isChecked)
        // the process killed: only the saved state comes back
        val saved = Bundle()
        c.saveInstanceState(saved)
        val back = launch(SetupActivity.guide(context, GuidePolicy.WELCOME), saved).get()
        until(back, "read") { back.views().any { it is CheckBox } }
        assertEquals(GuidePolicy.IMS, back.at())
        assertTrue(back.box(InputMethodCatalog.SHUANGPIN).isChecked)
        assertTrue(back.box(InputMethodCatalog.PINYIN).isChecked)
    }

    @Test
    @Uat("GD-01")
    fun theGuidesEndSeesTheIntroAndGoesHome() {
        internal.introSeen.setValue("")
        val c = guide(GuidePolicy.FEATURE + IntroPages.GUIDE.last())
        val a = c.get()
        assertEquals(a.getString(R.string.done), a.findViewById<Button>(R.id.next_button).text)
        // not usable yet: the last page says so
        assertTrue(a.shows(a.getString(R.string.guide_not_enabled)))
        a.click(R.id.next_button)
        assertTrue(a.isFinishing)
        assertFalse(internal.guidePending.getValue())
        assertEquals(IntroPages.newest, internal.introSeen.getValue())
        val home = shadowOf(a).nextStartedActivity
        assertEquals(MainActivity::class.java.name, home.component?.className)
        assertTrue(home.getBooleanExtra(MainActivity.EXTRA_HOME, false))
        assertTrue(SetupActivity.skipped)
    }

    @Test
    fun skippingTheGuideEndsIt() {
        val a = guide().get()
        a.click(R.id.skip_button)
        assertTrue(a.isFinishing)
        assertFalse(internal.guidePending.getValue())
    }

    @Test
    @Uat("GD-13")
    fun anIntroAfterTheStepsIsSeenOnItsFirstPageAndNeverAtOnce() {
        internal.guidePending.setValue(false)
        internal.introSeen.setValue("")
        val pages = IntroPages.INTROS.last().second.map { GuidePolicy.Shown(it) }
        val a = launch(SetupActivity.intro(context, GuidePolicy.Decision.Intro(pages, system = true, newest = IntroPages.newest))).get()
        assertEquals(listOf(GuidePolicy.ENABLE, GuidePolicy.SELECT) + pages.map { GuidePolicy.FEATURE + it.id }, a.pages)
        val never = a.findViewById<CheckBox>(R.id.never_check)
        assertFalse(never.isShown)
        a.click(R.id.skip_button)
        a.click(R.id.skip_button)
        assertEquals(GuidePolicy.FEATURE + pages.first().id, a.at())
        assertEquals(IntroPages.newest, internal.introSeen.getValue())
        assertTrue(never.isShown)
        // one version: no version label
        assertFalse(a.findViewById<View>(R.id.version_label).isShown)
        never.performClick()
        assertTrue(internal.introNever.getValue())
        assertEquals(a.getString(R.string.guide_skip_intro), a.findViewById<Button>(R.id.skip_button).text)
    }

    @Test
    @Uat("GD-13")
    fun anIntroWithTheStepsAndEnabledStartsOnSelect() {
        enable(true)
        val pages = IntroPages.INTROS.last().second.map { GuidePolicy.Shown(it) }
        val a = launch(SetupActivity.intro(context, GuidePolicy.Decision.Intro(pages, system = true, newest = IntroPages.newest))).get()
        assertEquals(GuidePolicy.SELECT, a.at())
    }

    /** A shuangpin-only user resumes on shuangpin's 拆字, which the pages made before the engine is read lack. */
    @Test
    @Uat("GD-06")
    fun aFeaturePageResumedOnIsLandedOnOnceTheInputMethodsAreRead() {
        api.enabledIme = listOf(InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        val step = GuidePolicy.FEATURE + "chaizi_sp"
        internal.guideStep.setValue(step)
        val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
        held = gate
        val a = guide(step).get()
        assertEquals(step, internal.guideStep.getValue())
        gate.complete(Unit)
        until(a, "landed") { a.at() == step }
        assertEquals(step, internal.guideStep.getValue())
    }

    @Test
    fun aPageTheUserWentToBeforeTheReadIsKept() {
        api.enabledIme = listOf(InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        val step = GuidePolicy.FEATURE + "chaizi_sp"
        internal.guideStep.setValue(step)
        val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
        held = gate
        val a = guide(step).get()
        while (a.at() != GuidePolicy.IMS) a.click(R.id.prev_button)
        gate.complete(Unit)
        until(a, "read") { a.pages.contains(step) }
        assertEquals(GuidePolicy.IMS, a.at())
    }

    @Test
    fun nextOnTheInputMethodPageWaitsForTheWrite() {
        val a = onIms()
        a.box(InputMethodCatalog.WUBI).performClick()
        settle(a)
        val next = a.findViewById<Button>(R.id.next_button)
        next.performClick()
        assertFalse(next.isEnabled)
        until(a, "written") { a.at() != GuidePolicy.IMS }
        assertTrue(writes().isNotEmpty())
    }

    @Test
    fun aWriteWhileReadingIsNoFailureAndAReadAnsweredClearsTheUnreached() {
        val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
        held = gate
        val model = GuideModel(androidx.lifecycle.SavedStateHandle())
        model.read()
        idle()
        assertFalse(kotlinx.coroutines.runBlocking { model.write() })
        assertNull(model.failure.value)
        gate.complete(Unit)
        held = null
        idle()
        assertTrue(model.read.value is GuideModel.Read.Done)
        val lost = GuideModel(androidx.lifecycle.SavedStateHandle())
        unreached = true
        lost.read()
        idle()
        assertFalse(kotlinx.coroutines.runBlocking { lost.write() })
        assertEquals(GuideModel.Failure.UNREACHED, lost.failure.value)
        unreached = false
        lost.read()
        idle()
        assertNull(lost.failure.value)
    }

    @Test
    fun severalVersionsSayWhoseEachPageIs() {
        val pages = listOf(GuidePolicy.Shown("long_phrase", "0.8.0"), GuidePolicy.Shown("voice_fun", "0.7.0"))
        val a = launch(SetupActivity.intro(context, GuidePolicy.Decision.Intro(pages, system = false, newest = "0.8.0"))).get()
        assertEquals(a.getString(R.string.intro_version_new, "0.8.0"), a.findViewById<TextView>(R.id.version_label).text)
        a.click(R.id.next_button)
        assertEquals(a.getString(R.string.intro_version_new, "0.7.0"), a.findViewById<TextView>(R.id.version_label).text)
    }

    @Test
    @Uat("GD-13")
    fun aVersionFromAboutShowsEveryPageAndMarksNothing() {
        internal.guidePending.setValue(false)
        internal.introSeen.setValue("")
        val a = launch(SetupActivity.view(context, IntroPages.newest)).get()
        assertEquals(IntroPages.INTROS.last().second.map { GuidePolicy.FEATURE + it }, a.pages)
        assertFalse(a.findViewById<View>(R.id.never_check).isShown)
        assertEquals(View.INVISIBLE, a.findViewById<View>(R.id.skip_button).visibility)
        a.onBackPressedDispatcher.onBackPressed()
        assertTrue(a.isFinishing)
        assertEquals("", internal.introSeen.getValue())
        assertFalse(SetupActivity.skipped)
    }

    @Test
    fun theTwoStepsAloneSkippedLeave() {
        val a = launch(SetupActivity.system(context)).get()
        assertEquals(listOf(GuidePolicy.ENABLE, GuidePolicy.SELECT), a.pages)
        a.click(R.id.skip_button)
        assertTrue(a.isFinishing)
        assertTrue(SetupActivity.skipped)
    }

    /** From the keyboard's 需要导入文字包, left at once: the launcher's next resume this process opens nothing. */
    @Test
    @Uat("GD-10")
    fun thePackGateLeftByBackDoesNotComeBack() {
        SetupActivity.skipped = true
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.Packs).putExtra(MainActivity.EXTRA_PACK_GATE, true)
        SettingsHarness(api, intent).use { st ->
            val opened = shadowOf(st.activity).nextStartedActivity
            assertEquals(SetupActivity::class.java.name, opened.component?.className)
            val a = launch(opened).get()
            assertEquals(GuidePolicy.PACK, a.at())
            while (!a.isFinishing) {
                a.onBackPressedDispatcher.onBackPressed()
                settle(a)
            }
            st.leaveAndReturn()
            assertNull(shadowOf(st.activity).nextStartedActivity)
        }
    }

    @Test
    @Uat("GD-11")
    fun aKeyboardsPageOpensNothingAndTheLauncherAfterDoes() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            st.activity
            assertNull(shadowOf(st.activity).nextStartedActivity)
            // a file picker the page opened, back from it: still the page, not the guide over it
            st.activity.startActivity(Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*"))
            assertEquals(Intent.ACTION_OPEN_DOCUMENT, shadowOf(st.activity).nextStartedActivity?.action)
            st.leaveAndReturn()
            assertNull(shadowOf(st.activity).nextStartedActivity)
            // a permission's dialog: paused, not stopped
            st.dialogOver()
            assertNull(shadowOf(st.activity).nextStartedActivity)
            st.leaveAndReturn()
            assertEquals(SetupActivity::class.java.name, shadowOf(st.activity).nextStartedActivity?.component?.className)
        }
    }

    @Test
    fun aDialogBeforeAPickerPutsNothingOverThePage() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            assertNull(shadowOf(st.activity).nextStartedActivity)
            st.dialogOver()
            st.activity.startActivity(Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*"))
            assertEquals(Intent.ACTION_OPEN_DOCUMENT, shadowOf(st.activity).nextStartedActivity?.action)
            st.leaveAndReturn()
            assertNull(shadowOf(st.activity).nextStartedActivity)
        }
    }

    @Test
    fun aPageThatCouldNotOpenIsNoPageOpened() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            assertNull(shadowOf(st.activity).nextStartedActivity)
            shadowOf(st.activity.application).checkActivities(true)
            runCatching { st.activity.startActivity(Intent("org.fcitx.fcitx5.android.test.NOWHERE")) }
            shadowOf(st.activity.application).checkActivities(false)
            st.leaveAndReturn()
            assertEquals(SetupActivity::class.java.name, shadowOf(st.activity).nextStartedActivity?.component?.className)
        }
    }

    @Test
    fun aRotationPutsNothingOverThePageInUse() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            assertNull(shadowOf(st.activity).nextStartedActivity)
            st.recreate()
            assertNull(shadowOf(st.activity).nextStartedActivity)
        }
    }

    private fun slowHost(gate: kotlinx.coroutines.CompletableDeferred<Unit>) = object : HostApi by api {
        override suspend fun enabledIme() = gate.await().let { api.enabledIme() }
    }

    private fun upgraded() {
        internal.guidePending.setValue(false)
        internal.introSeen.setValue("")
    }

    private fun SettingsHarness.started() = shadowOf(activity).nextStartedActivity?.component?.className

    @Test
    @Uat("GD-13")
    fun aSlowEngineStillShowsTheIntrosOnTheHomePage() {
        upgraded()
        val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
        SettingsHarness(api, host = slowHost(gate)).use { st ->
            st.activity
            shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofSeconds(SLOW_S))
            assertNull(st.started())
            gate.complete(Unit)
            st.idle()
            assertEquals(SetupActivity::class.java.name, st.started())
        }
    }

    @Test
    fun aRotationWhileTheEngineIsReadAsksAgain() {
        upgraded()
        val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
        SettingsHarness(api, host = slowHost(gate)).use { st ->
            st.activity
            st.recreate()
            gate.complete(Unit)
            st.idle()
            assertEquals(SetupActivity::class.java.name, st.started())
        }
    }

    @Test
    fun aPageOpenedWhileTheEngineIsReadDropsTheIntros() {
        upgraded()
        val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
        SettingsHarness(api, host = slowHost(gate)).use { st ->
            st.activity
            st.open(SettingsRoute.InputMethodList)
            gate.complete(Unit)
            st.idle()
            assertNull(st.started())
            st.recreate()
            assertNull(st.started())
            assertEquals("", internal.introSeen.getValue())
            st.leaveAndReturn()
            assertEquals(SetupActivity::class.java.name, st.started())
        }
    }

    private companion object {
        const val SLOW_S = 11L
        val ALL_LISTED = listOf(
            InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.WUBI,
        )
        const val WIDTH = 1080
        const val HEIGHT = 2400
        const val WAITS = 200
        const val WAIT_MS = 10L
    }
}
