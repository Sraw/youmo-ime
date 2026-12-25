/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.text.InputType
import android.widget.TextView
import kotlinx.coroutines.CompletableDeferred
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.keyboard.NumberKeyboard
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.scene.SceneMarks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.status.StatusAreaWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** 0.8.0's commands, each a swipe of q, through a real KotlinHost on a scripted engine as [InputMethodCommandsHostTest]'s. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class ToolbarCommandsHostTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule("toolbar-commands-host")
    private val h get() = host.h

    private fun start(command: KeyCommand, im: String = InputMethodCatalog.PINYIN, inputType: Int = InputType.TYPE_CLASS_TEXT) {
        prefs.set(AppPrefs.getInstance().internal.keySwipes, SwipeSlots.Default.with("full/q", up = true, SwipeSlot.Command(command)).serialize())
        host.up()
        h.start(inputType)
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(im))
            activateIme(im)
        }
        host.synced()
    }

    private fun swipeQ() {
        swipeQAtOnce()
        host.synced()
        h.idle()
    }

    // nothing waited for after it
    private fun swipeQAtOnce() {
        val q = h.key("q")
        val finger = h.finger(q, h.at(q))
        for (i in 1..6) finger.move(h.at(q, dy = -10f * i, ms = 16))
        finger.up(h.at(q, dy = -60f))
    }

    private fun ni() {
        "ni".forEach { h.tap(h.key(it.toString())) }
        host.until("ni typed") { host.preedit == "ni" }
    }

    private fun said(): String = shadowOf(RuntimeEnvironment.getApplication()).latestPopupWindow
        ?.contentView?.let { v -> KeyboardHarness.all(v).filterIsInstance<TextView>().joinToString(" ") { it.text } }.orEmpty()

    private val windows: InputWindowManager
        get() = InputView::class.java.getDeclaredField("windowManager").apply { isAccessible = true }.get(h.inputView) as InputWindowManager

    private fun s(id: Int) = h.service.getString(id)

    @Test
    @Uat("KB-390")
    fun aCommandOfTheToolbarsHasItsButtonsNameAndIcon() {
        host.up()
        val buttons = mapOf(
            KeyCommand.FullWidth to ToolbarButton.FullWidth, KeyCommand.Punctuation to ToolbarButton.Punctuation,
            KeyCommand.Handwriting to ToolbarButton.Handwriting, KeyCommand.Floating to ToolbarButton.Floating,
            KeyCommand.OneHanded to ToolbarButton.OneHanded, KeyCommand.KeySound to ToolbarButton.KeySound,
            KeyCommand.KeyVibration to ToolbarButton.Vibration,
        )
        for ((command, button) in buttons) {
            val looks = KeyShortcutLooks.of(command)
            assertEquals("$command", ToolbarButtonLooks.of(button).label, looks.label)
            assertEquals("$command", BarIcons.of(button).name, SceneMarks.icon(command))
            assertEquals("$command", ToolbarButtonLooks.drawable(BarIcons.of(button).fallback), looks.icon)
            assertEquals("$command", button.key, command.key)
        }
    }

    // what is typed in first, as any command's
    @Test
    @Uat("KB-390")
    fun theSymbolPanelAndTheNumberPadOpen() {
        start(KeyCommand.Symbols)
        ni()
        swipeQ()
        assertEquals("", host.preedit)
        assertTrue(h.field.text.isNotEmpty())
        assertTrue(windows.isAttached(windows.getEssentialWindow(PickerWindow.Key.Symbol)))
    }

    // as ⋯ itself: what is typed is neither committed nor lost
    @Test
    @Uat("KB-474")
    fun thePanelOpensOverWhatIsTyped() {
        start(KeyCommand.Panel)
        ni()
        swipeQ()
        assertTrue(windows.currentWindow is StatusAreaWindow)
        assertEquals("ni", host.preedit)
        assertEquals("", h.field.text.toString())
    }

    // as 符's: the symbols are what was last opened, not the number pad before them
    @Test
    @Uat("KB-390")
    fun theSymbolPanelIsRememberedAsItsKeysIs() {
        val last = AppPrefs.getInstance().internal.lastSymbolLayout
        prefs.set(last, NumberKeyboard.Name)
        start(KeyCommand.Symbols)
        swipeQ()
        assertEquals(PickerWindow.Key.Symbol.name, last.getValue())
        assertTrue(windows.isAttached(windows.getEssentialWindow(PickerWindow.Key.Symbol)))
    }

    @Test
    @Uat("KB-390")
    fun theNumberPadOpens() {
        start(KeyCommand.NumberPad)
        swipeQ()
        h.key("7")
        assertTrue(h.keys().none { it.label == "a" })
        assertTrue(windows.isAttached(windows.getEssentialWindow(KeyboardWindow)))
    }

    @Test
    @Uat("KB-391")
    fun chaiziTypesUOnFullPinyinWhatIsTypedInFirst() {
        start(KeyCommand.Chaizi)
        ni()
        swipeQ()
        host.until("u typed") { host.preedit == "u" }
        assertTrue(h.field.text.isNotEmpty())
    }

    @Test
    @Uat("KB-391")
    fun aKeyPressedStraightAfterChaiziComesAfterItsLetter() {
        start(KeyCommand.Chaizi)
        ni()
        val n = h.key("n")
        swipeQAtOnce()
        h.tap(n)
        host.synced()
        assertEquals("un", host.preedit)
    }

    // the switch still waits in the host's queue as the command is given: 五笔 has no 拆字
    @Test
    @Uat("KB-391")
    fun chaiziRightAfterASwitchIsTheNewInputMethods() {
        start(KeyCommand.Chaizi)
        val gate = CompletableDeferred<Unit>()
        h.service.postFcitxJob {
            gate.await()
            setEnabledIme(arrayOf(InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI))
            activateIme(InputMethodCatalog.WUBI)
        }
        swipeQAtOnce()
        gate.complete(Unit)
        host.synced()
        h.idle()
        assertTrue(said(), s(R.string.chaizi_not_here) in said())
        assertEquals("", host.preedit)
        assertEquals("", h.field.text.toString())
    }

    // letters are the input method's in an address's field, as everywhere: u opens the look-up there too
    @Test
    @Uat("KB-391")
    fun chaiziWorksInAnEmailField() {
        start(KeyCommand.Chaizi, inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS)
        swipeQ()
        host.until("u typed") { host.preedit == "u" }
        assertEquals("", h.field.text.toString())
    }

    @Test
    @Uat("KB-391")
    fun chaiziSaysWhereNothingOpensIt() {
        start(KeyCommand.Chaizi, InputMethodCatalog.WUBI)
        swipeQ()
        assertTrue(said(), s(R.string.chaizi_not_here) in said())
        assertEquals("", host.preedit)
        assertEquals("", h.field.text.toString())
    }

    @Test
    @Uat("KB-391")
    fun chaiziOffInTheSettingsIsSaid() {
        start(KeyCommand.Chaizi)
        h.service.postFcitxJob { setImOptions(InputMethodCatalog.PINYIN, mapOf(EngineSettings.CHAIZI to "False")) }
        host.synced()
        ni()
        swipeQ()
        assertTrue(said(), s(R.string.chaizi_not_here) in said())
        assertEquals("nothing done, nothing committed", "ni", host.preedit)
        assertEquals("", h.field.text.toString())
    }

    private fun reading(): String? {
        var read: String? = null
        h.service.postFcitxJob { read = imOptions(InputMethodCatalog.PINYIN)?.get(EngineSettings.CANDIDATE_READING) }
        host.synced()
        return read
    }

    // the command is launched beside the queue [host] waits for; it says so last, the style to go back to kept by then
    private fun reads(style: String, notice: Int) {
        host.until("candidate reading $style, said", { "${reading()} ${said()}" }) { reading() == style && s(notice) in said() }
    }

    @Test
    @Uat("KB-392")
    fun candidateReadingGoesOffAndBackToItsStyle() {
        start(KeyCommand.CandidateReading)
        swipeQ()
        reads("Pinyin", R.string.candidate_reading_pinyin_said)
        h.service.postFcitxJob { setImOptions(InputMethodCatalog.PINYIN, mapOf(EngineSettings.CANDIDATE_READING to "Zhuyin")) }
        host.synced()
        h.idle()
        swipeQ()
        reads("Off", R.string.candidate_reading_off_said)
        swipeQ()
        reads("Zhuyin", R.string.candidate_reading_zhuyin_said)
    }

    @Test
    @Uat("KB-392")
    fun handwritingFlipsAndIsSaidWhereItDoesNotWrite() {
        start(KeyCommand.Handwriting)
        val open = AppPrefs.getInstance().internal.handwritingOpen
        prefs.set(open, false)
        // the scripted engine has no models: it is turned off again as they do not load
        val turned = mutableListOf<Boolean>()
        val listener = ManagedPreference.OnChangeListener<Boolean> { _, on -> turned += on }
        open.registerOnChangeListener(listener)
        swipeQ()
        open.unregisterOnChangeListener(listener)
        // anywhere in it: given up already, the keys' listener turns it off within the change, told here before or after it by chance
        assertTrue("turned on: $turned", true in turned)
        open.setValue(false)
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(InputMethodCatalog.ENGLISH))
            activateIme(InputMethodCatalog.ENGLISH)
        }
        host.synced()
        swipeQ()
        assertTrue(said(), s(R.string.handwriting_not_here) in said())
        assertFalse(open.getValue())
    }

    @Test
    @Uat("KB-392")
    fun floatingFloats() {
        start(KeyCommand.Floating)
        swipeQ()
        assertEquals(KeyboardStyle.FLOATING, KeyboardStyles.shown(h.service, landscape = false))
        KeyboardStyles.set(h.service, landscape = false, KeyboardStyle.NORMAL)
    }

    @Test
    @Uat("KB-392")
    fun fullWidthAndPunctuationFlipTheEnginesToggles() {
        for ((command, action) in listOf(KeyCommand.FullWidth to "fullwidth", KeyCommand.Punctuation to "punctuation")) {
            start(command)
            fun on() = host.fcitx.statusAreaCached.single { it.name == action }.active
            val was = on()
            swipeQ()
            host.until("$command flipped") { on() != was }
        }
    }

    // its way does what it did before any was set, and the line stays as another key's is saved
    @Test
    @Uat("KB-393")
    fun aCommandOfALaterVersionIsThePresetAndKept() {
        val swipes = AppPrefs.getInstance().internal.keySwipes
        prefs.set(swipes, "@1\tfirst-up\nfull/q.up\tnext_thing")
        host.up()
        h.start()
        swipeQ()
        assertEquals("1", h.field.text.toString())
        swipes.setValue(SwipeSlots.parse(swipes.getValue()).with("full/w", up = true, SwipeSlot.Empty).serialize())
        assertTrue(swipes.getValue(), "full/q.up\tnext_thing" in swipes.getValue())
    }
}
