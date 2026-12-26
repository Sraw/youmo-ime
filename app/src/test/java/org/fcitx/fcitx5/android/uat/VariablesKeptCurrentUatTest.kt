/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.SystemClock
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmClock
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.KeyClock
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.keyboard.NumberKeyboard
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupSceneView
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.KeyState
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.util.Calendar
import java.util.SimpleTimeZone

/** What the keyboard shows of variables goes on with the clock while it is seen, and a timer runs for nothing else. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VariablesKeptCurrentUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var made: KeyboardHarness? = null
    private val h: KeyboardHarness get() = made ?: KeyboardHarness(TestThemes.PixelLight).also { made = it }

    // the wall clock goes on with the main looper's
    @Before
    fun setClock() {
        val from = Calendar.getInstance(SimpleTimeZone(OFFSET, "t")).apply { clear(); set(2026, Calendar.NOVEMBER, 14, 9, 4, 30) }.timeInMillis - SystemClock.uptimeMillis()
        KeyClock.clock = object : LearnClock {
            override fun now() = from + SystemClock.uptimeMillis()
            override fun offset(at: Long) = OFFSET
        }
    }

    @After
    fun close() {
        made?.close()
        KeyClock.clock = JvmClock
    }

    private fun up(name: String, text: String, variables: Boolean = true) {
        val pref = AppPrefs.getInstance().internal.keySwipes
        val stored = pref.getValue().let { if (it.isEmpty()) SwipeSlots.Default else SwipeSlots.parse(it) }
        prefs.set(pref, stored.with(name, up = true, SwipeSlot.Text(text, variables)).serialize())
        prefs.setWays(up = true, down = true)
    }

    private val live get() = h.inputView.live

    private fun texts(key: String) = (h.key(key) as SceneShownKey).drawnTexts

    @Test
    @Uat("KB-540")
    fun noTimerWithoutAVariableInSight() {
        up("full/w", "\$minute", variables = false)
        up("full/e", "\$\$5")
        h.start()
        h.after(10 * MINUTE)
        assertFalse(live.waits)
        assertEquals(0, live.wakeups)
    }

    @Test
    @Uat("KB-540")
    fun oneOfMinutesWakesOnceAMinuteWhileSeen() {
        up("full/w", "\$minute")
        h.start()
        assertTrue(live.waits)
        h.after(10 * MINUTE)
        assertEquals(10, live.wakeups)
        val window = h.inputView.windowManager.currentWindow as KeyboardWindow
        window.switchLayout(NumberKeyboard.Name)
        h.idle()
        assertFalse("a board without it", live.waits)
        window.switchLayout(TextKeyboard.Name)
        h.idle()
        assertTrue(live.waits)
        live.seen(false)
        assertFalse(live.waits)
        h.after(10 * MINUTE)
        assertEquals(10, live.wakeups)
        live.seen(true)
        h.idle()
        assertTrue(texts("w").toString(), "24" in texts("w"))
    }

    @Test
    @Uat("KB-541")
    fun theCornerGoesOnWithTheSecond() {
        up("full/w", "\$second")
        up("full/e", "晚安", variables = false)
        h.start()
        val shown = (0 until 3).map { h.after(1_000); texts("w").single { t -> t.length == 2 && t.all(Char::isDigit) }.toInt() }
        assertEquals(listOf(shown[0], shown[0] + 1, shown[0] + 2), shown)
    }

    @Test
    @Uat("KB-542")
    fun aPopupsItemTurnsUnderTheFinger() {
        val second = "\$minute:\$second"
        prefs.setList("full/q", listOf(second, "1"), marks = mapOf(second to ItemMark.Variables))
        h.start()
        val f = h.finger(h.key("q"), h.at(h.key("q")))
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
        val first = h.popupChoices()
        h.after(1_000)
        val later = h.popupChoices()
        assertEquals(first.map { it.box }, later.map { it.box })
        assertEquals(first[1].text, later[1].text)
        assertTrue("${first[0].text} then ${later[0].text}", later[0].text > first[0].text)
        h.after(1_000)
        f.up(h.at(h.key("q")))
        h.idle()
        assertTrue(h.field.text.toString(), h.field.text.toString() > later[0].text)
    }

    // the time goes on under a finger on the pencil and one off the key, and picks nothing for them
    @Test
    @Uat("KB-542", "KB-550", "KB-551")
    fun aListOfVariablesTurnsUnderItsPencil() {
        val second = "\$minute:\$second"
        prefs.setList("full/q", listOf(second, "1"), marks = mapOf(second to ItemMark.Variables))
        h.start()
        val q = h.key("q")
        val f = h.finger(q, h.at(q))
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
        val pencil = { KeyboardHarness.all(h.inputView).filterIsInstance<PopupSceneView>().filter { h.shown(it) }
            .flatMap { it.scene?.keys.orEmpty() }.single { it.id == KeyboardHarness.PENCIL }.let { KeyState.Selected in it.states } }
        f.move(h.at(q))
        assertFalse(pencil())
        val opened = h.popupChoices()
        val dp = h.service.resources.displayMetrics.density
        fun turns(where: String, at: KeyboardHarness.Touch, onPencil: Boolean) {
            f.move(at)
            val before = h.popupChoices()
            h.after(1_000)
            val later = h.popupChoices()
            assertTrue("$where: ${before[0].text} then ${later[0].text}", later[0].text > before[0].text)
            assertEquals(where, opened.map { it.box }, later.map { it.box })
            assertTrue(where, later.none { it.focused })
            assertEquals(where, onPencil, pencil())
        }
        turns("on the pencil", h.at(q).copy(y = opened.minOf { it.box.top } - q.bounds.top - 15 * dp), onPencil = true)
        turns("off the key", h.at(q).copy(y = q.height + 60 * dp), onPencil = false)
        f.move(h.at(q))
        val said = h.popupChoices().single { it.focused }.text
        h.after(1_000)
        f.up(h.at(q))
        h.idle()
        assertTrue("$said then ${h.field.text}", h.field.text.toString() > said)
    }

    // the finger on it as it turns picks it still
    @Test
    @Uat("KB-542")
    fun aColumnsItemTurnsUnderTheFinger() {
        prefs.set(AppPrefs.getInstance().internal.scrollLists, "@2\nnine\tv|\$minute:\$second\tt|.\tt|!\tt|?\tt|a\tt|b")
        made = KeyboardHarness(TestThemes.PixelLight, keyboards = KeyboardHarness.NINE_KEYS)
        h.start()
        fun item(): TextView = KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().first { h.shown(it) && TIME.matches(it.text) }
        val v = item()
        val box = h.box(v)
        val first = v.text.toString()
        h.after(1_000)
        assertSame(v, item())
        assertTrue("$first then ${v.text}", v.text.toString() > first)
        h.press(v)
        h.after(200)
        h.release()
        assertEquals(box, h.box(v))
        assertTrue(h.field.text.toString(), TIME.matches(h.field.text))
    }

    // its cell alone, in the room it has; a tap names it as it was listed
    @Test
    @Uat("QU-340", "QU-341")
    fun aCandidateTurnsInItsPlace() {
        h.start()
        val listed = CandidateWord("", "09:04", "", now = CandidateWord.Now("09:04", "\$fullhour:\$minute"))
        h.api.candidates = arrayOf(CandidateWord("", "时间", ""), listed, CandidateWord("", "世间", ""))
        h.api.candidateSays = { i -> if (i == 1) "11:11" else null }
        h.emit(HostEvent.Candidates(3, h.api.candidates.toList()))
        h.relayout()
        // what it says is asked as it comes in sight
        fun shown(text: String): View = KeyboardHarness.all(h.bar).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == text }
        val v = shown("11:11")
        val beside = h.box(shown("世间"))
        assertTrue(live.waits)
        h.api.candidateSays = { i -> if (i == 1) "12:34:56" else null }
        h.after(MINUTE)
        h.relayout()
        assertSame(v, shown("12:34:56"))
        assertEquals("nothing beside it moves", beside, h.box(shown("世间")))
        h.tap(generateSequence(v) { it.parent as? View }.first { it.hasOnClickListeners() })
        assertTrue(h.api.calls.toString(), "select(1, 09:04)" in h.api.calls)
        h.api.candidates = arrayOf(CandidateWord("", "你", ""))
        h.emit(HostEvent.Candidates(1, h.api.candidates.toList()))
        h.relayout()
        assertFalse(live.waits)
    }

    // each opening makes another list; what drew it is let go of with it, its timer too
    @Test
    @Uat("KB-540")
    fun aListClosedLeavesNothingBehind() {
        h.start()
        EngineState.filterState.value = EngineState.FilterState(typing = true)
        fun listed(at: Int) = Array(60) { i ->
            if (i == at) CandidateWord("", "09:04:30", "", now = CandidateWord.Now("09:04:30", "\$fullhour:\$minute:\$second")) else CandidateWord("", "字$i", "")
        }
        fun candidates(at: Int) {
            h.api.candidates = listed(at)
            h.emit(HostEvent.Candidates(60, h.api.candidates.toList()))
            h.relayout()
        }
        candidates(at = -1)
        val held = live.held
        opensAndCloses(held, waits = false, { h.tap(h.described(h.service.getString(R.string.hide_candidates_list))) }) { h.tap(h.described(h.service.getString(R.string.expand_candidates_list))) }
        // past those the bar has room for
        candidates(at = 20)
        assertFalse("not in the bar", live.waits)
        opensAndCloses(held, waits = true, { h.tap(h.described(h.service.getString(R.string.hide_candidates_list))) }) { h.tap(h.described(h.service.getString(R.string.expand_candidates_list))) }
    }

    @Test
    @Uat("KB-540")
    fun quickInputsListClosedLeavesNothingBehind() {
        prefs.set(AppPrefs.getInstance().internal.quickPhraseList, true)
        h.start()
        val held = live.held
        for (variables in listOf(false, true)) {
            opensAndCloses(held, variables, ::quickInputEnds) {
                val now = CandidateWord.Now("09:04:30", "\$fullhour:\$minute:\$second").takeIf { variables }
                h.api.candidates = arrayOf(CandidateWord("", "09:04:30", "时间", now = now))
                h.emit(HostEvent.InputPanel(FormattedText.Empty, FormattedText(arrayOf("快速输入: "), intArrayOf(0), -1), FormattedText.Empty, quickPhrase = true))
                h.emit(HostEvent.Candidates(1, h.api.candidates.toList()))
                h.waitFor("the list") { KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && "时间" in it.text } }
            }
        }
    }

    private fun quickInputEnds() {
        h.api.candidates = emptyArray()
        h.emit(HostEvent.InputPanel(FormattedText.Empty, FormattedText.Empty, FormattedText.Empty))
        h.emit(HostEvent.Candidates(0, emptyList()))
        h.waitFor("the keys") { KeyboardHarness.all(h.inputView).none { h.shown(it) && it is TextView && "时间" in it.text } }
    }

    private fun opensAndCloses(held: Int, waits: Boolean, close: () -> Unit, open: () -> Unit) {
        repeat(3) {
            open()
            h.relayout()
            assertEquals(waits, live.waits)
            close()
            h.relayout()
            assertEquals(held, live.held)
            assertFalse("closed", live.waits)
            val from = live.wakeups
            h.after(5_000)
            assertEquals(from, live.wakeups)
        }
    }

    private companion object {
        const val OFFSET = 8 * 3_600_000
        const val MINUTE = 60_000L
        val TIME = Regex("\\d\\d:\\d\\d")
    }
}
