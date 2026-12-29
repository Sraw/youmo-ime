/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.Manifest
import android.net.Uri
import android.os.LocaleList
import android.os.Looper
import android.widget.Button
import android.widget.RadioButton
import android.widget.TextView
import androidx.navigation.fragment.NavHostFragment
import androidx.navigation.fragment.findNavController
import androidx.preference.Preference
import androidx.preference.TwoStatePreference
import kotlinx.coroutines.CompletableDeferred
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.SpaceLongPressBehavior
import org.fcitx.fcitx5.android.input.keyboard.VoiceSensitivity
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.input.voice.VoiceProbeMic
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.packRequirement
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.VoiceWritingFragment
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog
import timber.log.Timber
import java.io.File
import java.time.Duration
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/** 语音输入: its rows and groups, greyed with a card saying why while the voice pack cannot run, as the pack changes. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class VoiceSettingsFragmentTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @Before
    fun bothPacks() {
        TestShelves.use()
    }

    @After
    fun close() {
        st.close()
        PackImports.reset()
        TestShelves.use()
    }

    private val rows = listOf(
        R.string.voice_engine,
        R.string.section_voice_talk, R.string.voice_how_to_talk, R.string.voice_pause_playback, R.string.voice_sensitivity, R.string.voice_sensitivity_test, R.string.voice_board,
        R.string.section_voice_text, R.string.voice_end_mark, R.string.voice_marks_as_spaces, R.string.voice_writing, R.string.learning_voice_ask,
    )

    // the settings greyed while voice cannot run; the two rows that go elsewhere never
    private val settings = listOf(
        R.string.voice_pause_playback, R.string.voice_sensitivity, R.string.voice_sensitivity_test, R.string.voice_board,
        R.string.voice_end_mark, R.string.voice_marks_as_spaces, R.string.voice_writing, R.string.learning_voice_ask,
    )
    private val links = listOf(R.string.voice_engine, R.string.voice_how_to_talk)

    private fun theRowsInOrder() {
        st.open(SettingsRoute.Voice)
        assertEquals(rows.map { st.s(it) }, st.titles())
    }

    @Test
    fun inChineseTheRowsAndGroupsInOrder() = theRowsInOrder()

    @Test
    @Config(qualifiers = "en-w393dp-h851dp-port-440dpi")
    fun inEnglishTheSame() = theRowsInOrder()

    @Test
    fun punctuationAsSpacesGreysTheEndMarkAndSaysWhy() {
        st.open(SettingsRoute.Voice)
        val end = st.pref(R.string.voice_end_mark)
        assertTrue(end.isEnabled)
        assertEquals(st.s(R.string.voice_end_mark_auto), end.summary)
        (st.pref(R.string.voice_marks_as_spaces) as TwoStatePreference).performClick()
        st.idle()
        assertTrue(AppPrefs.getInstance().keyboard.voiceMarksAsSpaces.getValue())
        assertFalse(end.isEnabled)
        assertEquals(st.s(R.string.voice_end_mark_by_spaces), end.summary)
        (st.pref(R.string.voice_marks_as_spaces) as TwoStatePreference).performClick()
        st.idle()
        assertTrue(end.isEnabled)
        assertEquals(st.s(R.string.voice_end_mark_auto), end.summary)
    }

    @Test
    fun theSensitivityIsStandardAtFirstAndEachLevelSaysWhenItHeard() {
        st.open(SettingsRoute.Voice)
        assertEquals(st.s(R.string.voice_sensitivity_normal), st.pref(R.string.voice_sensitivity).summary)
        assertEquals(VoiceSensitivity.Normal, AppPrefs.getInstance().keyboard.voiceSensitivity.getValue())
        assertEquals(st.s(R.string.voice_sensitivity_high), VoiceSettingsFragment.probeLine(st.activity, VoiceSensitivity.High, heard = false))
        assertEquals(st.s(R.string.voice_probe_heard, st.s(R.string.voice_sensitivity_high)), VoiceSettingsFragment.probeLine(st.activity, VoiceSensitivity.High, heard = true))
    }

    // odds of 0.3: over 高's 0.25 and 很高's 0.15, under 标准's 0.35
    @Test
    fun theTestSaysWhichLevelsHeardPicksOneAndLetsTheMicrophoneGoWithThePage() {
        val opened = AtomicInteger()
        val closed = AtomicInteger()
        val was = VoiceSettingsFragment.probeMic
        VoiceSettingsFragment.probeMic = { shown, ended ->
            VoiceProbeMic(shown, ended, odds = { VoiceProbeMic.Odds({ 0.3f }, {}) }, source = {
                opened.incrementAndGet()
                object : VoiceProbeMic.Samples {
                    override fun read(into: FloatArray): Int {
                        Thread.sleep(2)
                        return into.size
                    }

                    override fun close() {
                        closed.incrementAndGet()
                    }
                }
            })
        }
        try {
            shadowOf(st.activity.application).grantPermissions(Manifest.permission.RECORD_AUDIO)
            st.open(SettingsRoute.Voice)
            st.pref(R.string.voice_sensitivity_test).performClick()
            fun line(s: VoiceSensitivity, heard: Boolean) = VoiceSettingsFragment.probeLine(st.activity, s, heard)
            fun radios() = KeyboardHarness.all(ShadowDialog.getLatestDialog().window!!.decorView).filterIsInstance<RadioButton>().toList()
            fun lines() = radios().map { it.text.toString() }
            val want = listOf(line(VoiceSensitivity.Normal, false), line(VoiceSensitivity.High, true), line(VoiceSensitivity.Higher, true))
            until("高 and 很高 heard", { lines() }, step = st::idle) { lines() == want }
            radios()[2].performClick()
            assertEquals(VoiceSensitivity.Higher, AppPrefs.getInstance().keyboard.voiceSensitivity.getValue())
            // rotated or sent home with the dialog up: no dismiss is called, the page's stop lets the microphone go
            st.leaveAndReturn()
            until("the microphone let go", { closed.get() }, step = st::idle) { closed.get() == opened.get() }
            assertFalse(ShadowDialog.getLatestDialog().isShowing)
        } finally {
            VoiceSettingsFragment.probeMic = was
        }
    }

    @Test
    fun aMicrophoneThatStopsBySelfIsSaid() {
        val was = VoiceSettingsFragment.probeMic
        VoiceSettingsFragment.probeMic = { shown, ended ->
            VoiceProbeMic(shown, ended, odds = { null }, source = {
                object : VoiceProbeMic.Samples {
                    override fun read(into: FloatArray) = -1
                    override fun close() = Unit
                }
            })
        }
        try {
            shadowOf(st.activity.application).grantPermissions(Manifest.permission.RECORD_AUDIO)
            st.open(SettingsRoute.Voice)
            st.pref(R.string.voice_sensitivity_test).performClick()
            fun texts() = KeyboardHarness.all(ShadowDialog.getLatestDialog().window!!.decorView).filterIsInstance<TextView>().map { it.text.toString() }
            until("the stop said", { texts() }, step = st::idle) { st.s(R.string.voice_probe_ended) in texts() }
        } finally {
            VoiceSettingsFragment.probeMic = was
        }
    }

    private fun packSaid() = st.pref(R.string.voice_engine).summary?.toString()

    private fun card(): Preference? = (st.page as VoiceSettingsFragment).findPreference<Preference>(VoiceSettingsFragment.CARD_KEY)?.takeIf { it.isVisible }

    private fun button(): Button? = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<Button>().firstOrNull { it.id == R.id.voice_card_button }

    private fun enabled() = (settings + links).associate { st.s(it) to st.pref(it).isEnabled }

    private fun greyed(grey: Boolean) = settings.associate { st.s(it) to !grey } + links.associate { st.s(it) to true }

    @Test
    fun thePackRowSaysThePackInAndAnotherOnceBack() {
        st.open(SettingsRoute.Voice)
        val line = VoiceFeature.engineLine(st.activity)
        assertNotEquals(st.s(R.string.voice_engine_none), line)
        until("the pack's line", { packSaid() }, step = st::idle) { packSaid() == line }
        st.leaveAndReturn { TestShelves.use(voice = false) }
        until("no voice pack said", { packSaid() }, step = st::idle) { packSaid() == st.s(R.string.voice_engine_none) }
    }

    // the page up and resumed, the main thread's next task not run: the read's line, posted from IO, not in yet
    private fun openedBeforeTheRead(): VoiceSettingsFragment {
        (st.activity.supportFragmentManager.findFragmentById(R.id.nav_host_fragment) as NavHostFragment).navController.navigate(SettingsRoute.Voice)
        val looper = shadowOf(Looper.getMainLooper())
        fun page() = (runCatching { st.page }.getOrNull() as? VoiceSettingsFragment)?.takeIf { it.isResumed }
        repeat(MAX_TASKS) { if (page() == null) looper.runOneTask() }
        return checkNotNull(page()) { "语音输入 not opened" }
    }

    private fun VoiceSettingsFragment.said(key: String) = findPreference<Preference>(key)?.summary?.toString()

    // the read's line, posted from IO, may land in any task once the row is made: every line shown on the way is kept
    private fun engineSaidWhileOpening(): List<String?> {
        (st.activity.supportFragmentManager.findFragmentById(R.id.nav_host_fragment) as NavHostFragment).navController.navigate(SettingsRoute.Voice)
        val looper = shadowOf(Looper.getMainLooper())
        val said = mutableListOf<String?>()
        repeat(MAX_TASKS) {
            val page = runCatching { st.page }.getOrNull() as? VoiceSettingsFragment
            page?.said(VoiceSettingsFragment.ENGINE_KEY)?.let { said += it }
            if (page?.isResumed == true) return said
            looper.runOneTask()
        }
        error("语音输入 not opened")
    }

    // the enhanced pack in, whether its runtime loads not read yet: drawn as if it does, not greyed then lit, nor said missing
    @Test
    fun thePackRowHasALineBeforeTheLibraryIsRead() {
        VoiceFeature.funLoadsForTest = { true }
        useEnhanced()
        VoiceSettingsFragment.lastEngineLine = null
        VoiceFeature.lastFunLoads = null
        val first = openedBeforeTheRead()
        val said = first.said(VoiceSettingsFragment.ENGINE_KEY)
        assertFalse(said.isNullOrEmpty())
        assertNotEquals(st.s(R.string.voice_engine_none), said)
        assertEquals(greyed(false), enabled())
        assertEquals(null, card())
        val line = VoiceFeature.engineLine(st.activity)
        until("the pack's line", { packSaid() }, step = st::idle) { packSaid() == line }
        st.page.findNavController().popBackStack()
        st.idle()
        assertEquals(line, openedBeforeTheRead().said(VoiceSettingsFragment.ENGINE_KEY))
    }

    // a line kept from before a change of language: a blank one till the read, not the other language's
    @Test
    fun aLineKeptInAnotherLanguageIsNotShown() {
        VoiceSettingsFragment.lastEngineLine = LocaleList.forLanguageTags("en") to "Basic voice"
        val said = engineSaidWhileOpening()
        assertTrue(said.toString(), said.isNotEmpty() && "Basic voice" !in said)
        val line = VoiceFeature.engineLine(st.activity)
        until("the pack's line", { packSaid() }, step = st::idle) { packSaid() == line }
    }

    @Test
    fun theRowsOpenTheirPages() {
        st.open(SettingsRoute.Voice)
        st.pref(R.string.voice_writing).performClick()
        st.idle()
        assertTrue(st.page.toString(), st.page is VoiceWritingFragment)
        st.page.findNavController().popBackStack()
        st.idle()
        st.pref(R.string.voice_engine).performClick()
        st.idle()
        assertTrue(st.page.toString(), st.page is PacksFragment)
        st.page.findNavController().popBackStack()
        st.idle()
        val logged = mutableListOf<String>()
        val tree = object : Timber.Tree() {
            override fun log(priority: Int, tag: String?, message: String, t: Throwable?) {
                logged += message
            }
        }
        Timber.plant(tree)
        try {
            st.pref(R.string.voice_how_to_talk).performClick()
            st.idle()
            assertTrue(st.page.toString(), st.page is KeysSettingsFragment)
            val flashed = "search: flashed pref:${AppPrefs.getInstance().keyboard.spaceKeyLongPressBehavior.key}"
            until("长按空格 flashed", { logged }, step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(STEP_MS)) }) { flashed in logged }
        } finally {
            Timber.uproot(tree)
        }
    }

    @Test
    fun withoutTheVoicePackTheCardSaysSoAndTheSettingsAreGreyed() {
        TestShelves.use(voice = false)
        st.open(SettingsRoute.Voice)
        assertEquals(st.s(R.string.voice_card_missing), card()?.title?.toString())
        assertEquals(st.s(R.string.voice_card_missing_detail), card()?.summary?.toString())
        // above the pack's row
        assertEquals(st.s(R.string.voice_card_missing), st.titles().first())
        assertEquals(greyed(true), enabled())
        assertEquals(st.s(R.string.voice_card_import), button()?.text?.toString())
        button()!!.performClick()
        st.idle()
        assertTrue(st.page.toString(), st.page is PacksFragment)
    }

    @Test
    fun aPackImportedWhileThePageIsOpenLightsItAtOnce() {
        TestShelves.use(voice = false)
        st.open(SettingsRoute.Voice)
        assertEquals(greyed(true), enabled())
        TestShelves.use()
        until("lit", { enabled() }, step = st::idle) { enabled() == greyed(false) }
        assertEquals(null, card())
        until("the pack's line", { packSaid() }, step = st::idle) { packSaid() == VoiceFeature.engineLine(st.activity) }
    }

    private fun useEnhanced() = PackStore.useShelf(VoiceShelves.enhanced())

    private fun cardFor(shelf: () -> Unit): String? {
        shelf()
        st.open(SettingsRoute.Voice)
        until("checked", { card()?.title }, step = st::idle) { VoiceFeature.lastFunLoads != null || !VoiceAvailability.runsEnhanced(PackStore.status(PackKind.VOICE)) }
        st.idle()
        assertEquals(greyed(card() != null), enabled())
        if (card() != null) assertEquals(st.s(R.string.voice_card_packs), button()?.text?.toString())
        return card()?.title?.toString().also { st.page.findNavController().popBackStack(); st.idle() }
    }

    /** A voice pack as [shelf] puts it, the runtime loading as [loads]: the card's sentence and the home row's, none and 增强 where voice runs. */
    private class Case(val why: String, val loads: Boolean, val shelf: () -> Unit, val card: String?, val home: String)

    @Test
    fun eachReasonVoiceCannotRunIsItsOwnSentence() {
        val damaged = {
            val shelf = VoiceShelves.shelfWith(VoiceShelves.voicePack())
            val file = File(shelf.dir(PackKind.VOICE)!!, "voice/test.txt")
            file.writeBytes(file.readBytes().also { it[0] = (it[0].toInt() xor 1).toByte() })
            check(shelf.verify(PackKind.VOICE))
            PackStore.useShelf(shelf)
        }
        val old = {
            PackStore.useShelf(VoiceShelves.shelfWith(VoiceShelves.voicePack(version = 1), PackRequirement(1..2, mapOf(PackKind.VOICE.engine to 3, EngineSupport.FUN to 1))))
        }
        val newer = {
            PackStore.useShelf(VoiceShelves.shelfWith(VoiceShelves.voicePack(version = 5, format = 2), packRequirement(PackKind.VOICE, format = 1, minVersion = 1)))
        }
        val cases = listOf(
            Case("damaged", true, damaged, st.s(R.string.voice_card_damaged), st.s(R.string.home_voice_damaged)),
            Case("needs update", true, old, st.s(R.string.voice_card_needs_update, 3), st.s(R.string.home_voice_needs_update, 3)),
            Case("needs a newer app", true, newer, st.s(R.string.voice_card_needs_app, 5), st.s(R.string.home_voice_needs_app, 5)),
            Case("enhanced, its runtime not loading", false, ::useEnhanced, st.s(R.string.voice_card_fun_unloadable), st.s(R.string.home_voice_fun_unloadable)),
            Case("enhanced, its runtime loading", true, ::useEnhanced, null, st.s(R.string.home_voice_enhanced)),
        )
        assertRows(cases, Case::why) { case ->
            VoiceFeature.funLoadsForTest = { case.loads }
            VoiceFeature.lastFunLoads = null
            assertEquals(case.card, cardFor(case.shelf))
            val availability = VoiceAvailability.of(PackStore.status(PackKind.VOICE), VoiceFeature.lastFunLoads)
            assertEquals(case.home, VoiceFeature.homeLine(st.activity, availability))
        }
    }

    private fun importing(): CompletableDeferred<Unit> {
        val gate = CompletableDeferred<Unit>()
        val importer = PackImports.importer
        PackImports.importer = { _, _, _, _ ->
            gate.await()
            ImportResult.Refused(Refusal.Unreadable("test"))
        }
        gate.invokeOnCompletion { PackImports.importer = importer }
        assertTrue(PackImports.start(st.activity, listOf(Uri.parse("file:///sdcard/test.youmopack"))))
        return gate
    }

    // any pack's import: the page cannot tell which, nor greys by it
    @Test
    fun anImportGoingOnIsSaidOnlyWhereVoiceCannotRun() {
        TestShelves.use(voice = false)
        st.open(SettingsRoute.Voice)
        val gate = importing()
        until("importing said", { card()?.title to button()?.text }, step = st::idle) {
            card()?.title == st.s(R.string.voice_card_importing) && button()?.text?.toString() == st.s(R.string.voice_card_packs)
        }
        assertEquals(null, card()?.summary)
        assertEquals(greyed(true), enabled())
        gate.complete(Unit)
        until("done", { card()?.title to button()?.text }, step = st::idle) {
            PackImports.running.value == null && card()?.title == st.s(R.string.voice_card_missing) && button()?.text?.toString() == st.s(R.string.voice_card_import)
        }
        st.page.findNavController().popBackStack()
        st.idle()
        TestShelves.use()
        st.open(SettingsRoute.Voice)
        val again = importing()
        until("running", { PackImports.running.value }, step = st::idle) { PackImports.running.value != null }
        st.idle()
        assertEquals(null, card())
        assertEquals(greyed(false), enabled())
        again.complete(Unit)
        until("done", { PackImports.running.value }, step = st::idle) { PackImports.running.value == null }
    }

    private fun settle() = repeat(SETTLE_TRIES) {
        Thread.sleep(SETTLE_MS)
        st.idle()
    }

    // each percent of an import is not a read of the pack anew: the card says only that one goes on
    @Test
    fun anImportsProgressDoesNotReadThePackAgain() {
        val reads = AtomicInteger()
        VoiceFeature.funLoadsForTest = { reads.incrementAndGet() > 0 }
        useEnhanced()
        st.open(SettingsRoute.Voice)
        val progress = AtomicReference<(Long, Long) -> Unit>()
        val gate = CompletableDeferred<Unit>()
        val importer = PackImports.importer
        PackImports.importer = { _, _, step, _ ->
            progress.set(step)
            gate.await()
            ImportResult.Refused(Refusal.Unreadable("test"))
        }
        try {
            assertTrue(PackImports.start(st.activity, listOf(Uri.parse("file:///sdcard/test.youmopack"))))
            until("importing", { progress.get() }, step = st::idle) { progress.get() != null }
            settle()
            // from here a read of the pack asks the library again, as the first one does
            VoiceFeature.lastFunLoads = null
            reads.set(0)
            for (copied in 1L..TOTAL) {
                progress.get()(copied, TOTAL)
                st.idle()
            }
            settle()
            assertEquals(0, reads.get())
            gate.complete(Unit)
            until("done", { PackImports.running.value }, step = st::idle) { PackImports.running.value == null }
            // the import's end does read it: the zero above was the page listening, not a page that never reads
            until("read at the end", { reads.get() }, step = st::idle) { reads.get() > 0 }
            settle()
            assertEquals(1, reads.get())
        } finally {
            gate.complete(Unit)
            PackImports.importer = importer
        }
        until("done", { PackImports.running.value }, step = st::idle) { PackImports.running.value == null }
    }

    @Test
    fun theAskSwitchWritesItsSettingAndShowsItOnReturn() {
        val ask = AppPrefs.getInstance().internal.voiceAskRemember
        prefs.set(ask, true)
        st.open(SettingsRoute.Voice)
        fun switch() = st.pref(R.string.learning_voice_ask) as TwoStatePreference
        assertTrue(switch().isChecked)
        switch().performClick()
        assertFalse(ask.getValue())
        st.leaveAndReturn { ask.setValue(true) }
        assertTrue(switch().isChecked)
    }

    @Test
    fun howToStartTalkingFollowsTheLongPressAndTheBar() {
        val keyboard = AppPrefs.getInstance().keyboard
        val bar = AppPrefs.getInstance().internal.toolbarButtons
        prefs.set(keyboard.spaceKeyLongPressBehavior, SpaceLongPressBehavior.Voice)
        prefs.set(bar, "voice,undo,|,hide")
        st.open(SettingsRoute.Voice)
        fun said() = st.pref(R.string.voice_how_to_talk).summary?.toString()
        assertEquals(st.s(R.string.voice_start_hold_or_mic), said())
        for ((hold, mic, line) in listOf(
            Triple(SpaceLongPressBehavior.Voice, "undo,|,hide", R.string.voice_start_hold),
            Triple(SpaceLongPressBehavior.None, "voice,undo,|,hide", R.string.voice_start_mic),
            Triple(SpaceLongPressBehavior.None, "undo,|,emoji,-voice,hide", R.string.voice_start_neither),
        )) {
            st.leaveAndReturn {
                keyboard.spaceKeyLongPressBehavior.setValue(hold)
                bar.setValue(mic)
            }
            assertEquals("$hold $mic", st.s(line), said())
        }
    }

    private companion object {
        const val MAX_TASKS = 200
        const val STEP_MS = 100L
        const val SETTLE_TRIES = 5
        const val SETTLE_MS = 20L
        const val TOTAL = 20L
    }
}
