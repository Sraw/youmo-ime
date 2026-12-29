/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.os.Bundle
import android.view.View
import android.widget.Button
import android.widget.CheckBox
import android.widget.ImageView
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.lifecycle.SavedStateHandle
import java.time.Duration
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.ImPicks
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.ui.main.IntroListFragment
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The guide, the intros and the two system steps, on a [FakeHostApi]; which opens when is GuidePolicyTest's. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SetupActivityTest : SetupActivityFixture() {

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
    fun eachPageHasAnItemIdOfItsOwn() {
        val all = GuidePolicy.SETUP + IntroPages.PAGES.map { GuidePolicy.FEATURE + it.id }
        val ids = all.map { SetupActivity.itemIdOf(it) }
        assertTrue(ids.toString(), ids.all { it >= 0 })
        assertEquals(all.size, ids.toSet().size)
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

    // back from a process's death the system makes this page first, not MainActivity, whose guard skips the guide
    @Test
    fun theGuideLeavesWhereTheEngineDidNotLoadOrFailed() {
        SetupActivity.shownTo = { _, _ -> throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        assertTrue(guide().get().isFinishing)
        // a panic is uniffi's InternalException, a kotlin.Exception
        SetupActivity.shownTo = { _, _ -> throw IllegalStateException("a guide's code panicked: a test's") }
        assertTrue(guide().get().isFinishing)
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
        assertEquals(mapOf(EngineSettings.SHUANGPIN_PROFILE to EngineSettings.SHOUDAO), runBlocking { api.imOptions(InputMethodCatalog.SHUANGPIN) })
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
        assertEquals(shoudao.id, (shoudao.parent as RadioGroup).checkedRadioButtonId)
        val nine = a.radio(a.getString(PinyinKeyboard.NineKeys.stringRes))
        nine.performClick()
        settle(a)
        assertTrue(nine.isChecked)
        assertEquals(nine.id, (nine.parent as RadioGroup).checkedRadioButtonId)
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

    /** A restore changed the list meanwhile: it takes the picks' place, touched or not, and 下一步 leaves it. */
    @Test
    @Uat("GD-07", "GD-08")
    fun theListChangedMeanwhileTakesThePicksPlace() {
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
        until(a, "read again") { a.box(InputMethodCatalog.PINYIN).isChecked }
        assertFalse(a.box(InputMethodCatalog.WUBI).isChecked)
        assertFalse(a.box(InputMethodCatalog.SHUANGPIN).isChecked)
        a.box(InputMethodCatalog.WUBI).performClick()
        a.go(GuidePolicy.PACK)
        a.go(GuidePolicy.IMS)
        settle(a)
        assertTrue("nothing changed meanwhile: the tick stays", a.box(InputMethodCatalog.WUBI).isChecked)
    }

    /** Pinyin's keyboard become a layout of the user's while the page was kept: read again, that one is shown, kept. */
    @Test
    fun aKeyboardChangedMeanwhileIsShownOnTheKeptPage() {
        val a = onIms()
        a.go(GuidePolicy.PACK)
        pinyinKeyboard.setValue(PinyinKeyboard.Custom)
        a.go(GuidePolicy.IMS)
        val kept = a.getString(R.string.guide_custom_kept)
        until(a, "read again") { a.views().filterIsInstance<RadioButton>().any { it.text == kept } }
        assertTrue(a.radio(kept).isChecked)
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
        val image = a.views().filterIsInstance<ImageView>().first { it.id == R.id.page_image }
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
        // the system steps see nothing
        assertEquals("", internal.introSeen.getValue())
        a.click(R.id.skip_button)
        assertEquals("", internal.introSeen.getValue())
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

    /** Back on its first step: left for this process, nothing seen. */
    @Test
    fun anIntroLeftOnItsStepsIsNotSeen() {
        upgraded()
        val pages = IntroPages.INTROS.last().second.map { GuidePolicy.Shown(it) }
        val a = launch(SetupActivity.intro(context, GuidePolicy.Decision.Intro(pages, system = true, newest = IntroPages.newest))).get()
        assertEquals(GuidePolicy.ENABLE, a.at())
        a.onBackPressedDispatcher.onBackPressed()
        assertTrue(a.isFinishing)
        assertTrue(SetupActivity.skipped)
        assertEquals("", internal.introSeen.getValue())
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
        val gate = CompletableDeferred<Unit>()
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
        val gate = CompletableDeferred<Unit>()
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
        // held: the storage check off the main thread can end before the click returns, and the write with it
        val gate = CompletableDeferred<Unit>()
        held = gate
        next.performClick()
        assertFalse(next.isEnabled)
        settle(a)
        assertFalse(next.isEnabled)
        assertEquals(GuidePolicy.IMS, a.at())
        gate.complete(Unit)
        held = null
        until(a, "written") { a.at() != GuidePolicy.IMS }
        assertTrue(writes().isNotEmpty())
    }

    @Test
    fun aWriteWhileReadingIsNoFailureAndAReadAnsweredClearsTheUnreached() {
        val gate = CompletableDeferred<Unit>()
        held = gate
        val model = GuideModel(SavedStateHandle())
        model.read()
        idle()
        assertFalse(runBlocking { model.write() })
        assertNull(model.failure.value)
        gate.complete(Unit)
        held = null
        idle()
        assertTrue(model.read.value is GuideModel.Read.Done)
        val lost = GuideModel(SavedStateHandle())
        unreached = true
        lost.read()
        idle()
        assertFalse(runBlocking { lost.write() })
        assertEquals(GuideModel.Failure.UNREACHED, lost.failure.value)
        unreached = false
        lost.read()
        idle()
        assertNull(lost.failure.value)
    }

    /** The engine slower than the wait: said not written, but what it was handed is finished once it answers. */
    @Test
    fun aWriteTheEngineAnswersLateIsFinished() {
        val model = GuideModel(SavedStateHandle())
        val gate = timedOut(model, ImPicks(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN), ImKeyboard.NINE_KEYS, EngineSettings.XIAOHE))
        gate.complete(Unit)
        held = null
        waitFor("landed") { (model.read.value as? GuideModel.Read.Done)?.now?.enabled?.contains(InputMethodCatalog.SHUANGPIN) == true }
        assertEquals(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH), api.enabledIme.map { it.uniqueName })
        assertEquals(PinyinKeyboard.NineKeys, pinyinKeyboard.getValue())
        assertNull(model.failure.value)
    }

    /** 下一步 again while the late write lands: waited for, not sent again, and no read meanwhile puts back what it replaces. */
    @Test
    fun aSecondNextWhileALateWriteLandsWaitsForIt() {
        val model = GuideModel(SavedStateHandle())
        val gate = timedOut(model, ImPicks(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN), ImKeyboard.NINE_KEYS, EngineSettings.XIAOHE))
        val before = asked
        model.read()
        assertEquals(before, asked)
        val again = scope.async { model.write() }
        assertFalse(again.isCompleted)
        gate.complete(Unit)
        held = null
        waitFor("landed") { again.isCompleted }
        assertTrue(runBlocking { again.await() })
        assertEquals(1, writes().count { it.startsWith("setEnabledIme") })
        assertEquals(PinyinKeyboard.NineKeys, pinyinKeyboard.getValue())
        assertNull(model.failure.value)
    }

    /** Picks changed after the wait's end: written once the late write lands, not taken as written by it. */
    @Test
    fun picksChangedAfterALateWriteAreWrittenOnceItLands() {
        val model = GuideModel(SavedStateHandle())
        val gate = timedOut(model, ImPicks(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN), ImKeyboard.NINE_KEYS, EngineSettings.XIAOHE))
        model.pick(ImPicks(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI), ImKeyboard.FULL, EngineSettings.XIAOHE))
        val again = scope.async { model.write() }
        gate.complete(Unit)
        held = null
        waitFor("written") { again.isCompleted }
        assertTrue(runBlocking { again.await() })
        assertEquals(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI, InputMethodCatalog.ENGLISH), api.enabledIme.map { it.uniqueName })
        assertEquals(PinyinKeyboard.Full, pinyinKeyboard.getValue())
    }

    // a write of [picks] the held engine has not answered by the wait's end; complete the gate to let it land
    private fun timedOut(model: GuideModel, picks: ImPicks): CompletableDeferred<Unit> {
        model.read()
        idle()
        model.pick(picks)
        val gate = CompletableDeferred<Unit>()
        held = gate
        val written = scope.async { model.write() }
        waitFor("the wait's end", Duration.ofSeconds(1)) { written.isCompleted }
        assertFalse(runBlocking { written.await() })
        assertEquals(GuideModel.Failure.UNREACHED, model.failure.value)
        return gate
    }

    /** What the engine kept, not what was asked: one it does not have is not taken as written. */
    @Test
    fun theListWrittenIsTheEnginesOwn() {
        val model = GuideModel(SavedStateHandle())
        model.read()
        idle()
        model.pick(ImPicks(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.CANGJIE), ImKeyboard.FULL, EngineSettings.XIAOHE))
        val written = scope.async { model.write() }
        waitFor("written") { written.isCompleted }
        assertTrue(runBlocking { written.await() })
        assertEquals(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH), (model.read.value as GuideModel.Read.Done).now.enabled)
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
        val own = IntroPages.INTROS.last().second.map { GuidePolicy.FEATURE + it }
        assertEquals(own, a.pages.filter { it in own })
        assertFalse(a.findViewById<View>(R.id.never_check).isShown)
        assertEquals(View.INVISIBLE, a.findViewById<View>(R.id.skip_button).visibility)
        a.onBackPressedDispatcher.onBackPressed()
        assertTrue(a.isFinishing)
        assertEquals("", internal.introSeen.getValue())
        assertFalse(SetupActivity.skipped)
    }

    /** 0.7.0 from 关于: the 拆字 page of each keyboard, as a user who saw theirs at the upgrade opens it again. */
    @Test
    @Uat("GD-13")
    fun aVersionFromAboutHasEachKeyboardsPage() {
        val a = launch(SetupActivity.view(context, "0.7.0")).get()
        assertEquals(listOf("long_phrase", "voice_fun", "sp_chaizi", "keys_chaizi").map { GuidePolicy.FEATURE + it }, a.pages)
    }

    /** 关于's row for a version: named by every page it opens, the stand-ins with their own words too. */
    @Test
    @Uat("GD-13")
    fun anIntrosRowNamesEachPageItOpens() {
        val row = IntroListFragment.searchEntries(context).first { it.title == "0.7.0" }
        val titles = listOf("long_phrase", "voice_fun", "sp_chaizi", "keys_chaizi").map { context.getString(requireNotNull(IntroPages.page(it)).title) }
        assertEquals(titles.joinToString("、"), row.summary)
    }

    /** An import's results from the resource packs page: seen only where the guide's pack page was on screen with them. */
    @Test
    @Uat("GD-09")
    fun importResultsLeftBeforeThePackPageStay() {
        PackImports.finished(listOf(PackImports.Outcome("words.txt", ImportResult.Refused(Refusal.NotAPack("words.txt")))))
        val skipped = guide()
        skipped.get().click(R.id.skip_button)
        skipped.pause().stop().destroy()
        assertNotNull(PackImports.results.value)
        val said = guide(GuidePolicy.PACK)
        assertEquals(GuidePolicy.PACK, said.get().at())
        said.get().finish()
        said.pause().stop().destroy()
        assertNull(PackImports.results.value)
    }

    @Test
    fun theTwoStepsAloneSkippedLeave() {
        val a = launch(SetupActivity.system(context)).get()
        assertEquals(listOf(GuidePolicy.ENABLE, GuidePolicy.SELECT), a.pages)
        a.click(R.id.skip_button)
        assertTrue(a.isFinishing)
        assertTrue(SetupActivity.skipped)
    }

    // a finger's swipe, which no button sees
    @Test
    @Uat("GD-21")
    fun theInputMethodPageSwipedPastIsWrittenToo() {
        val a = onIms()
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        a.pager().setCurrentItem(a.pager().currentItem + 1, false)
        until(a, "written") { writes().isNotEmpty() }
        assertEquals(listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH), api.enabledIme.map { it.uniqueName })
        assertTrue(a.at().startsWith(GuidePolicy.FEATURE))
    }

    @Test
    @Uat("GD-21")
    fun oneSwipedPastAndNotWrittenComesBackAndSaysWhy() {
        GuideModel.configWritable = { false }
        val a = onIms()
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        a.pager().setCurrentItem(a.pager().currentItem + 1, false)
        until(a, "back from ${a.at()}") { a.at() == GuidePolicy.IMS }
        until(a, "said") { a.shows(a.getString(R.string.guide_ims_unwritable)) }
        assertEquals(emptyList<String>(), writes())
    }

    @Test
    @Uat("GD-21")
    fun oneSkippedIsNotWritten() {
        val a = onIms()
        a.box(InputMethodCatalog.SHUANGPIN).performClick()
        settle(a)
        a.click(R.id.skip_button)
        settle(a)
        assertTrue(a.at().startsWith(GuidePolicy.FEATURE))
        assertFalse(a.findViewById<Button>(R.id.prev_button).let { !it.isEnabled })
        assertEquals(emptyList<String>(), writes())
    }

    // it came back at once, with nothing said
    @Test
    @Uat("GD-21")
    fun oneSwipedPastWhileItsListIsReadWaitsForIt() {
        val gate = CompletableDeferred<Unit>()
        held = gate
        val a = guide(GuidePolicy.IMS).get()
        a.pager().setCurrentItem(a.pager().currentItem + 1, false)
        settle(a)
        assertTrue(a.at().startsWith(GuidePolicy.FEATURE))
        gate.complete(Unit)
        held = null
        settle(a)
        assertTrue(a.at().startsWith(GuidePolicy.FEATURE))
    }
}
