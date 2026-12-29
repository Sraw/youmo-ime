/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import android.util.Size
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InlineSuggestion
import android.view.inputmethod.InlineSuggestionInfo
import android.view.inputmethod.InlineSuggestionsResponse
import android.widget.HorizontalScrollView
import android.widget.TextView
import android.widget.inline.InlinePresentationSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.core.keyboardOn
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.candidates.horizontal.CandidateBarCount
import org.fcitx.fcitx5.android.until as waitUntil
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.input.picker.PickerGridView
import org.fcitx.fcitx5.android.input.picker.PickerSideUi
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper
import splitties.dimensions.dp
import java.io.File
import java.util.concurrent.TimeUnit

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class BarUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null

    private fun harness() = KeyboardHarness().also { harness = it }

    private var fcitx: KotlinHost? = null
    private var home: File? = null

    @After
    fun close() {
        harness?.close()
        fcitx?.stop()
        home?.deleteRecursively()
        EngineState.reset()
    }

    // the host answers on its thread, the bar is drawn on the main one
    private fun KeyboardHarness.until(what: String, done: () -> Boolean) = waitUntil(
        what,
        { texts(inputView) },
        step = {
            idle()
            relayout()
        },
        done = done,
    )

    private fun onTheHost(): KeyboardHarness {
        val dir = File(appContext.filesDir, "kotlin-host").apply { deleteRecursively() }
        home = dir
        val host = startedHost(TinyEngine(dir)).also { fcitx = it }
        return keyboardOn(host).also { harness = it }.start()
    }

    private fun KeyboardHarness.shownText(text: String) =
        KeyboardHarness.all(inputView).any { shown(it) && it is TextView && it.text.toString() == text }

    @Test
    @Uat("KB-01")
    fun lettersTypedPutTheCandidatesOnTheBar() {
        val h = onTheHost()
        assertTrue(h.has(R.string.expand_toolbar))
        h.tap(h.key("n"))
        h.tap(h.key("i"))
        h.until("ni and its candidates") { h.shownText("ni") && h.shownText("你") }
        assertFalse(h.has(R.string.expand_toolbar))
        assertEquals("", h.field.text.toString())
        val ni = KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text.toString() == "ni" }
        val first = KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text.toString() == "你" }
        assertTrue("ni above the candidates", h.box(ni).bottom <= h.box(first).top + 1)
    }

    @Test
    @Uat("QU-01")
    fun holdingTheSymbolsKeyOpensQuickInput() {
        val h = onTheHost()
        h.longPress(h.key("符"))
        val prompt = h.service.getString(R.string.host_quick_phrase_aux)
        h.until("the prompt $prompt") { h.texts(h.inputView).any { it.startsWith(prompt.trim()) } }
        assertEquals("", h.field.text.toString())
    }

    private fun KeyboardHarness.statusPanel(): List<String> {
        if (has(R.string.back_to_keyboard)) {
            tap(described(service.getString(R.string.back_to_keyboard)))
            after(1000)
            relayout()
        }
        if (!has(R.string.hide_toolbar)) tap(described(service.getString(R.string.expand_toolbar)))
        tap(described(service.getString(R.string.status_area)))
        // the entries (主题 and the host's toggles) come together later, with the host's status
        until("the panel") { has(R.string.open_input_method_settings) && service.getString(R.string.theme) in texts(inputView) }
        return texts(inputView)
    }

    private fun KeyboardHarness.statusTap(label: Int) {
        val t = KeyboardHarness.all(inputView).first { shown(it) && it is TextView && it.text.toString() == service.getString(label) }
        tap(generateSequence(t) { it.parent as? View }.first { it.hasOnClickListeners() })
    }

    // punctuation's entry is active while Chinese punctuation is on, so its "on" is the entry not active;
    // read on the test's thread (the cache is empty till the host's first event)
    private fun on(name: String) =
        fcitx!!.statusAreaCached.ifEmpty { runBlocking { fcitx!!.statusArea() } }
            .first { it.name == name }.active != (name == "punctuation")

    // the panel's cell, lit and said on or off under the same name
    private fun KeyboardHarness.cellOn(label: Int): Boolean {
        val text = KeyboardHarness.all(inputView).first { shown(it) && it is TextView && it.text.toString() == service.getString(label) }
        val node = AccessibilityNodeInfo.obtain()
        generateSequence(text) { it.parent as? View }.first { it.hasOnClickListeners() }.onInitializeAccessibilityNodeInfo(node)
        assertTrue(service.getString(label), node.isCheckable)
        return node.isChecked
    }

    private fun KeyboardHarness.toggled(name: String, label: Int) {
        statusPanel()
        // the toggles may come after 主题 on a loaded machine
        until("${service.getString(label)} in the panel") { shownText(service.getString(label)) }
        assertFalse(on(name))
        val was = cellOn(label)
        statusTap(label)
        until("$name toggled") { on(name) }
        until("${service.getString(label)} turned over") { shownText(service.getString(label)) && cellOn(label) != was }
        tap(described(service.getString(R.string.back_to_keyboard)))
    }

    @Test
    @Uat("TB-15")
    fun theStatusPanelTurnsTraditionalOn() = onTheHost().toggled("chttrans", R.string.status_traditional)

    @Test
    @Uat("TB-16")
    fun theStatusPanelTurnsEnglishPunctuationOn() =
        onTheHost().toggled("punctuation", R.string.status_punctuation_chinese)

    @Test
    @Uat("TB-17")
    fun theStatusPanelTurnsFullWidthOn() = onTheHost().toggled("fullwidth", R.string.status_full_width)

    // Chinese punctuation and full width on: an address's pieces go in half width all the same, past the engine
    @Test
    @Uat("PAN-61")
    fun anAddressPieceIsHalfWidthWhateverTheModes() {
        val h = onTheHost()
        h.toggled("fullwidth", R.string.status_full_width)
        for (piece in listOf("www.", ".com", "/")) {
            val before = h.field.text.toString()
            h.tap(h.key("符"))
            val side = KeyboardHarness.find<PickerSideUi>(h.inputView)!!
            h.tap(KeyboardHarness.all(side).first { it is TextView && it.text.toString() == h.service.getString(R.string.picker_url) })
            h.relayout()
            val grid = KeyboardHarness.find<PickerGridView>(h.inputView)!!
            h.until("$piece in the grid") {
                KeyboardHarness.cells(grid).any { KeyboardHarness.cellText(it) == piece } || false.also { grid.scrollBy(0, grid.height / 3) }
            }
            h.tap(KeyboardHarness.cells(grid).first { KeyboardHarness.cellText(it) == piece })
            h.until("$piece typed") { h.field.text.toString() == before + piece }
        }
        assertTrue(on("fullwidth"))
        assertTrue("still Chinese punctuation", !on("punctuation"))
    }

    // a status the host sends before the panel's own read of it stays: shown last, the read's older one took the toggles off
    @Test
    fun aStatusSentAsThePanelOpensIsNotTakenBackByItsOwnOlderRead() {
        val h = harness().start()
        val simplified = listOf(StatusEntry(7, "chttrans", "fcitx-chttrans-inactive", "", false))
        // load-bearing: StatusAreaWindow.onAttached reads statusArea() before learning(Saving); swapped, this would pass
        // without the race
        h.api.statusAreaCached = emptyList()
        h.api.whileLearning = { op ->
            if (op == LearningOp.Saving) {
                h.api.statusAreaCached = simplified
                check(h.api.events.tryEmit(HostEvent.StatusArea(simplified, KeyboardHarness.PINYIN)))
                // off the main thread and back, as the host's own: the status reaches the panel meanwhile
                withContext(Dispatchers.Default) {}
            }
        }
        h.statusPanel()
        h.idle()
        h.relayout()
        assertTrue(h.texts(h.inputView).toString(), h.shownText(h.service.getString(R.string.status_traditional)))
    }

    @Test
    @Uat("TB-19")
    fun englishsStatusPanelHasNoChineseToggles() {
        val h = onTheHost()
        val chinese = listOf(R.string.status_traditional, R.string.status_punctuation_chinese, R.string.status_full_width).map(h.service::getString)
        assertTrue(chinese.all { it in h.statusPanel() })
        h.tap(h.described(h.service.getString(R.string.back_to_keyboard)))
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH))
            activateIme(InputMethodCatalog.ENGLISH)
        }
        h.until("English") { fcitx!!.inputMethodEntryCached.uniqueName == InputMethodCatalog.ENGLISH }
        val panel = h.statusPanel()
        assertTrue(panel.toString(), chinese.none { it in panel })
        assertTrue(panel.toString(), h.service.getString(R.string.theme) in panel)
    }

    private fun KeyboardHarness.candidates(vararg words: String) {
        api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        emit(HostEvent.Candidates(words.size, api.candidates.toList()))
    }

    private fun KeyboardHarness.has(description: Int) =
        KeyboardHarness.all(inputView).any { shown(it) && it.contentDescription == service.getString(description) }

    private fun KeyboardHarness.text(text: String): View =
        KeyboardHarness.all(inputView).first { shown(it) && it is TextView && it.text.toString() == text }

    @Test
    @Uat("TB-01")
    fun toolbarWhenIdleCandidatesWhileTyping() {
        val h = harness().start()
        assertTrue(h.has(R.string.expand_toolbar) && h.has(R.string.a11y_key_emoji) && h.has(R.string.hide_keyboard))
        h.candidates("你", "呢", "那")
        assertTrue(h.texts().toString(), h.texts().take(3) == listOf("你", "呢", "那"))
        assertFalse(h.has(R.string.expand_toolbar))
        h.capture("BarUatTest/candidates")
        h.candidates()
        assertTrue(h.has(R.string.expand_toolbar))
        assertFalse(h.texts().toString(), "你" in h.texts())
    }

    private fun KeyboardHarness.predictions(vararg words: String) {
        api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        emit(HostEvent.Candidates(words.size, api.candidates.toList(), predicting = true, lead = -1))
    }

    // 联想's ×: left of the ⌄ with 联想's words alone; tapped, the host asked to drop them, the setting as it was
    @Test
    @Uat("PY-134")
    fun theCrossWithThePredictionsDropsThem() {
        val h = harness().start()
        val cross = h.service.getString(R.string.drop_predictions)
        assertRows(
            "联想's words: the ⌄ at the far right, the × before it" to {
                h.predictions(*Array(30) { "词$it" })
                assertTrue(h.has(R.string.drop_predictions))
                val x = h.box(h.described(cross))
                val expand = h.box(h.described(h.service.getString(R.string.expand_candidates_list)))
                assertEquals("⌄ at the far right", h.described(cross).rootView.width, expand.right)
                assertTrue("the × before it: $x $expand", x.right <= expand.left)
                h.capture("BarUatTest/predictions")
            },
            "tapped: the host asked to drop them and nothing else (联想下一个词, an engine option, not set)" to {
                h.api.calls.clear()
                h.tap(h.described(cross))
                assertEquals(listOf("dropPredictions()"), h.api.calls)
            },
            "dropped (the host's list still 联想's): the engine kept its context, none told again (review 061-small M1: " +
                "a context told after it had English offer the word a correction replaced)" to {
                h.api.candidatesCached = h.api.candidatesCached.copy(predicting = true)
                h.api.calls.clear()
                h.tap(h.described(cross))
                h.idle()
                assertEquals(listOf("dropPredictions()"), h.api.calls)
            },
            "the list emptied: no ×" to {
                h.candidates()
                assertFalse(h.has(R.string.drop_predictions))
            },
            "what is typed: no ×" to {
                h.candidates("你", "呢")
                assertFalse(h.has(R.string.drop_predictions))
            },
        )
    }

    // a button moving under the thumb is tapped wrongly: ⌄ stays put as 联想 follows the typed words, its × left of it
    @Test
    @Uat("TB-86")
    fun theExpandButtonStaysAtTheFarRight() {
        val h = harness().start()
        val expand = { h.box(h.described(h.service.getString(R.string.expand_candidates_list))) }
        h.candidates(*Array(30) { "字$it" })
        h.relayout()
        val typing = expand()
        val bar = h.described(h.service.getString(R.string.expand_candidates_list)).rootView.width
        assertFalse(h.has(R.string.drop_predictions))
        assertEquals("typing: ⌄ at the far right", bar, typing.right)
        h.predictions(*Array(30) { "词$it" })
        h.relayout()
        assertTrue(h.has(R.string.drop_predictions))
        assertEquals("联想: ⌄ where it was", typing, expand())
        val cross = h.box(h.described(h.service.getString(R.string.drop_predictions)))
        assertTrue("联想: the × left of ⌄, $cross $typing", cross.right <= typing.left)
        h.candidates(*Array(30) { "字$it" })
        h.relayout()
        assertFalse(h.has(R.string.drop_predictions))
        assertEquals("typing again: ⌄ where it was", typing, expand())
    }

    // a password manager's logins (Android 11+): the right's buttons give the strip their room, the end one (⌄) stays put
    @Test
    @Uat("TB-90")
    @Config(sdk = [35])
    fun loginsTakeTheRightsButtonsRoomAndTheEndOneStays() {
        val toolbarButtons = AppPrefs.getInstance().internal.toolbarButtons
        // both sides' make way
        prefs.set(toolbarButtons, "undo,redo,|,emoji,handwriting,voice,hide,|,globe,theme,+")
        val h = harness().start()
        h.relayout()
        fun buttons() = KeyboardHarness.all(h.bar).filter { it is ToolButton && h.shown(it) }
            .map { it.contentDescription.toString() to h.box(it) }.sortedBy { it.second.left }.toList()
        val before = buttons()
        assertTrue("the menu key, the right's and its end one: $before", before.size >= 4)
        fun login(pinned: Boolean): InlineSuggestion {
            val spec = InlinePresentationSpec.Builder(Size(0, 0), Size(Int.MAX_VALUE, Int.MAX_VALUE)).build()
            val info = InlineSuggestionInfo::class.java.getMethod(
                "newInlineSuggestionInfo", InlinePresentationSpec::class.java, String::class.java,
                Array<String>::class.java, String::class.java, Boolean::class.javaPrimitiveType,
            ).invoke(null, spec, InlineSuggestionInfo.SOURCE_AUTOFILL, null, InlineSuggestionInfo.TYPE_SUGGESTION, pinned)
            // no content provider: inflated as no view, as a suggestion whose service went away
            return InlineSuggestion::class.java.declaredConstructors.first { it.parameterCount == 2 }
                .apply { isAccessible = true }.newInstance(info, null) as InlineSuggestion
        }
        fun respond(vararg logins: InlineSuggestion) {
            val response = InlineSuggestionsResponse::class.java.getMethod("newInlineSuggestionsResponse", List::class.java)
                .invoke(null, logins.toList()) as InlineSuggestionsResponse
            assertTrue(h.service.onInlineSuggestionsResponse(response))
            h.idle()
            h.relayout()
        }
        respond(login(false), login(false), login(true))
        assertEquals("only the menu key and the end one", listOf(before.first(), before.last()), buttons())
        val strip = KeyboardHarness.all(h.bar).first { it is HorizontalScrollView && h.shown(it) }
        assertEquals("both sides' room", before[1].second.left to before.last().second.left, h.box(strip).let { it.left to it.right })
        respond()
        assertEquals("all back where they were", before, buttons())
        fun strips() = KeyboardHarness.all(h.bar).count { it is HorizontalScrollView && h.shown(it) }
        // the arrow puts them away for the field, however often the password manager answers again
        respond(login(false))
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        assertEquals("the toolbar", 0, strips())
        h.tap(h.key("123"))
        h.relayout()
        h.tap(h.key(h.service.getString(R.string.picker_back)))
        h.relayout()
        h.tap(h.described(h.service.getString(R.string.hide_toolbar)))
        h.after(500)
        h.relayout()
        assertEquals("folded again", 0, strips())
        assertEquals(before, buttons())
        respond(login(false))
        assertEquals("another answer as the user types", 0, strips())
        h.service.onStartInput(h.info, true)
        h.service.onStartInputView(h.info, true)
        respond(login(false))
        assertEquals("the field restarted in place", 0, strips())
        h.start()
        h.relayout()
        respond(login(false))
        assertEquals("a new field", 1, strips())
        // moved from the right to the toolbar while it made way: shown there once the logins go
        toolbarButtons.setValue("emoji,|,handwriting,voice,hide")
        h.idle()
        respond()
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        val emoji = h.described(h.service.getString(R.string.a11y_key_emoji))
        assertTrue("表情 on the toolbar", h.shown(emoji))
        // two inputs of one web page: one view, told apart by nothing but the empty text each starts with
        val web = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_WEB_EDIT_TEXT
        h.start(web, fieldId = 0x7f0a0001)
        h.relayout()
        respond(login(false))
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        assertEquals(0, strips())
        val next = EditorInfo().apply {
            packageName = h.info.packageName
            fieldId = h.info.fieldId
            inputType = h.info.inputType
            imeOptions = h.info.imeOptions
            initialSelStart = 0
            initialSelEnd = 0
        }
        h.service.onStartInput(next, true)
        h.service.onStartInputView(next, true)
        respond(login(false))
        assertEquals("the page's next input", 1, strips())
    }

    @Test
    @Uat("TB-05")
    fun expandedCandidatesGridSelects() {
        val h = harness().start()
        // typing, as the engine would say: the bar's keys drawn
        EngineState.filterState.value = EngineState.FilterState(typing = true)
        h.candidates(*Array(60) { "字$it" })
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
        val grid = h.texts(h.inputView)
        assertTrue(grid.toString(), "字20" in grid)
        h.captureBoard("BarUatTest/expanded")
        h.tap(h.text("字20").let { (it.parent as? View)?.takeIf { p -> p.hasOnClickListeners() } ?: it })
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("select(20") })
        h.candidates()
        assertFalse(h.texts(h.inputView).toString(), "字20" in h.texts(h.inputView))
    }

    // expanded by hand over a copy's suggestion, it stays expanded when the bar is next evaluated
    @Test
    @Uat("TB-52")
    fun theToolbarExpandedOverAClipStaysExpanded() {
        val h = harness().start()
        h.copied("公园")
        fun has(d: Int) = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription?.toString() == h.service.getString(d) }
        h.waitFor("公园 offered") { KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text == "公园" } }
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.relayout()
        assertTrue("expanded", has(R.string.clipboard))
        h.restart()
        assertTrue("still expanded: ${h.texts()}", has(R.string.clipboard))
    }

    @Test
    @Uat("TB-08")
    fun clipboardEntryPastes() {
        val h = harness().start()
        h.copied("公园")
        // waited for as shown, not as stored, or the offer lands after the tap below and puts the toolbar away
        fun shown() = KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text == "公园" }
        h.waitFor("公园 offered") { shown() }
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.tap(h.described(h.service.getString(R.string.clipboard)))
        h.waitFor("公园 listed") { h.relayout(); shown() }
        h.capture("BarUatTest/clipboard")
        val entry = h.text("公园")
        h.tap(generateSequence(entry) { it.parent as? View }.first { it.hasOnClickListeners() })
        assertEquals("公园", h.field.text.toString())
        assertTrue(h.texts().toString(), "q" in h.texts())
    }

    @Test
    @Uat("MN-01")
    fun noticeAboveKeysTapAndTimeout() {
        val h = harness().start()
        h.service.say(R.string.text_copied)
        h.idle()
        val popup = Shadows.shadowOf(RuntimeEnvironment.getApplication()).latestPopupWindow
        assertNotNull(popup)
        assertTrue(popup!!.isShowing)
        val said = KeyboardHarness.all(popup.contentView).filterIsInstance<TextView>().map { it.text.toString() }.toList()
        assertTrue(said.toString(), h.service.getString(R.string.text_copied) in said)
        popup.contentView.performClick()
        ShadowLooper.idleMainLooper(1, TimeUnit.SECONDS)
        assertFalse(popup.isShowing)
        h.service.say(R.string.text_copied)
        h.idle()
        val again = Shadows.shadowOf(RuntimeEnvironment.getApplication()).latestPopupWindow!!
        assertTrue(again.isShowing)
        ShadowLooper.idleMainLooper(500, TimeUnit.MILLISECONDS)
        assertTrue("still up at half a second", again.isShowing)
        ShadowLooper.idleMainLooper(1, TimeUnit.SECONDS)
        assertFalse(again.isShowing)
    }

    // each as wide as the menu key, never under 28 dp, ⋯ last; [least] the narrowest the slots may be here
    private fun toolbarInSlots(h: KeyboardHarness, sp: Int, least: Int = h.service.dp(28)) {
        val menu = h.described(h.service.getString(R.string.hide_toolbar)).width
        val row = h.described(h.service.getString(R.string.status_area)).parent as ViewGroup
        assertEquals("⋯ last", h.service.getString(R.string.status_area), row.getChildAt(row.childCount - 1).contentDescription)
        for (i in 0 until row.childCount) {
            val b = row.getChildAt(i)
            assertEquals("${b.contentDescription} at $sp sp", menu, b.width)
            assertTrue("${b.contentDescription} ${b.width} at $sp sp", b.width >= least)
        }
    }

    @Test
    @Uat("MN-20")
    @Config(qualifiers = "w480dp-h851dp-port-440dpi")
    fun aRoomyBarsToolbarIsNotSqueezed() {
        val size = ThemeManager.prefs.candidateTextSize
        try {
            size.setValue(14)
            val h = KeyboardHarness().also { harness = it }.start()
            h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
            toolbarInSlots(h, 14, h.service.dp(40))
        } finally {
            size.setValue(size.defaultValue)
        }
    }

    private fun sizes(sp: Int, name: String): Pair<Int, Int> {
        ThemeManager.prefs.candidateTextSize.setValue(sp)
        val h = KeyboardHarness().also { harness = it }.start()
        val bar = h.described(h.service.getString(R.string.expand_toolbar)).parent as View
        // about a button's own (a tenth of 393 dp at 14 sp), never under 28 dp
        for (d in listOf(R.string.expand_toolbar, R.string.a11y_key_emoji, R.string.hide_keyboard)) {
            val w = h.described(h.service.getString(d)).width
            assertTrue("$d $w at $sp sp", w >= minOf(h.service.dp(40), bar.width / 10) && w >= h.service.dp(28))
        }
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        toolbarInSlots(h, sp)
        h.capture("BarUatTest/toolbar_${name}")
        // the panels' own bar keys are as high as the bar
        fun has(d: Int) = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription?.toString() == h.service.getString(d) }
        h.copied("公园")
        h.waitFor("公园 offered") { KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text == "公园" } }
        for ((open, d) in listOf(
            R.string.clipboard to R.string.delete_all_recent_description,
            R.string.status_area to R.string.open_input_method_settings,
            R.string.text_editing to R.string.clipboard,
        )) {
            if (!has(R.string.hide_toolbar)) h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
            // on the bar where it has a slot, else from ⋯'s panel
            ToolbarSpacingUatTest.openFromToolbar(h, open)
            h.waitFor("${h.service.getString(d)} shown") { h.relayout(); has(d) }
            val b = h.described(h.service.getString(d))
            assertEquals("$d at $sp sp", bar.height, b.height)
            if (sp <= 14) assertTrue("$d ${b.width} at $sp sp", b.width >= h.service.dp(40))
            h.tap(h.described(h.service.getString(R.string.back_to_keyboard)))
        }
        if (!has(R.string.hide_toolbar)) h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.tap(h.described(h.service.getString(R.string.hide_toolbar)))
        h.candidates("你好", "拟好", "你", "呢", "泥")
        // a fallback to another view could compare one view's height with another's
        val barHeight = bar.height.also { assertTrue("the bar not laid out at $sp sp", it > 0) }
        h.capture("BarUatTest/candidates_${name}")
        val keys = h.key("q").height
        h.close()
        harness = null
        return barHeight to keys
    }

    @Test
    @Uat("MN-20")
    fun candidateTextSizeChangesBarNotKeys() {
        val size = ThemeManager.prefs.candidateTextSize
        try {
            val (big, keysBig) = sizes(28, "28sp")
            val (small, keysSmall) = sizes(14, "14sp")
            assertTrue("bar $big at 28 sp, $small at 14 sp", big > small)
            assertEquals(keysBig, keysSmall)
        } finally {
            // the prefs object outlives the test (Robolectric keeps the sandbox)
            size.setValue(size.defaultValue)
        }
    }

    @Test
    @Uat("MN-23")
    fun candidateSpacingFollowsTextSize() {
        val size = ThemeManager.prefs.candidateTextSize
        try {
            for ((sp, pad) in listOf(14 to 6, 20 to 9, 28 to 10)) {
                size.setValue(sp)
                val h = harness().start()
                h.candidates("你好", "拟好", "你", "呢", "泥")
                h.relayout()
                val item = (h.inputView.findViewById<ViewGroup>(R.id.candidate_view)).getChildAt(0)
                assertEquals("left padding at $sp sp", h.service.dp(pad), item.paddingLeft)
                assertEquals("right padding at $sp sp", h.service.dp(pad), item.paddingRight)
                val bar = h.inputView.findViewById<ViewGroup>(R.id.candidate_view)
                for (i in 2 until bar.childCount) {
                    val w = bar.getChildAt(i).width
                    // at least the touch floor wide, and the whole list fits, so nothing is stretched
                    assertTrue("single character $i is $w px at $sp sp", w >= h.service.dp(32))
                    assertTrue("single character $i is $w px at $sp sp", w <= h.service.dp(maxOf(32, sp + 2 * pad) + 1))
                }
                h.close()
                harness = null
            }
        } finally {
            size.setValue(size.defaultValue)
        }
    }

    @Test
    @Uat("MN-80")
    fun aCapShowsAtMostSoManyWiderCandidates() {
        val most = ThemeManager.prefs.candidateBarCount
        val words = arrayOf("你好", "拟好", "你", "呢", "泥", "腻", "逆", "匿", "妮", "尼", "拟", "倪")
        fun shown(count: CandidateBarCount): Pair<Int, List<Int>> {
            most.setValue(count)
            val h = harness().start()
            h.candidates(*words)
            h.relayout()
            val bar = h.inputView.findViewById<ViewGroup>(R.id.candidate_view)
            h.capture("BarUatTest/most_${count.name}")
            val widths = (0 until bar.childCount).map { bar.getChildAt(it).width }
            h.close()
            harness = null
            return bar.width to widths
        }
        try {
            val (_, auto) = shown(CandidateBarCount.Auto)
            assertTrue("自动 shows as many as fit: $auto", auto.size > 4)
            val (width, four) = shown(CandidateBarCount.Four)
            assertEquals("at most four: $four", 4, four.size)
            // a quarter of the words' room each, a divider and the theme's gap after each
            four.forEach { assertTrue("$it of $width", it >= width / 4 - appContext.dp(2)) }
            assertTrue("wider than at their own width: $four, $auto", four.last() > auto.last())
        } finally {
            most.setValue(most.defaultValue)
        }
    }
}
