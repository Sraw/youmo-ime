/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.SystemClock
import android.text.InputType
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A terminal as Termux tells it, in either of its ways: no input class, IME_FLAG_NO_FULLSCREEN, a connection with no menu. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class TerminalUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var h = KeyboardHarness()

    @After
    fun close() = h.close()

    private fun s(id: Int) = h.service.getString(id)

    private fun termux() = h.start(imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN, terminal = true)

    // a keyboard of its own each: what the first said or opened is not the second's
    private fun inBothModes(check: () -> Unit) {
        fun with(type: Int) {
            h.close()
            h = KeyboardHarness()
            termux()
            h.info.inputType = type
            h.service.onStartInput(h.info, true)
            h.service.onStartInputView(h.info, true)
            h.idle()
            h.relayout()
            check()
        }
        assertRows(
            "Termux as installed: TYPE_NULL" to { with(InputType.TYPE_NULL) },
            "enforce-char-based-input: a variation with no class" to {
                with(InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS)
            },
        )
    }

    private fun shown() = h.field.text.toString().let { t -> t.substring(0, h.field.selectionStart) + "|" + t.substring(h.field.selectionStart) }

    private fun expand() {
        if (KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == s(R.string.hide_toolbar) }) return
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
    }

    private fun button(text: String): View {
        val t = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text.toString() == text }
            ?: error("no $text in ${h.texts(h.inputView)}")
        return generateSequence(t) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    // the terminal draws what it is sent and moves no cursor of the keyboard's: a closing half would stay after it
    @Test
    @Uat("TM-01")
    fun anOpeningBracketGoesInAlone() {
        prefs.set(AppPrefs.getInstance().internal.keySwipes, SwipeSlots.Default.with("full/w", up = false, SwipeSlot.Text("《")).serialize())
        inBothModes {
            val k = h.key("w")
            h.swipe(k, 0f, k.height * 1.3f)
            h.idle()
            assertEquals("《|", shown())
        }
    }

    @Test
    @Uat("TM-02")
    fun undoAndRedoSendNoCtrlZ() {
        inBothModes {
            expand()
            h.sentKeys.clear()
            h.tap(h.described(s(R.string.undo)))
            val said = h.noticeTexts()
            assertTrue("$said", s(R.string.cannot_undo_here) in said)
            h.tap(h.described(s(R.string.redo)))
            assertEquals(emptyList<Int>(), h.sentKeys.map(KeyEvent::getKeyCode))
        }
    }

    // a terminal's connection has no menu: the swipe would say 已复制 with nothing copied
    @Test
    @Uat("TM-02")
    fun aCopySwipeSaysNothingCanBeSelected() {
        termux()
        h.field.setText("ls")
        val k = h.key("c")
        h.swipe(k, 0f, k.height * 1.3f)
        h.idle()
        val said = h.noticeTexts()
        assertTrue("$said", s(R.string.cannot_select_here) in said)
        assertTrue("$said", s(R.string.text_copied) !in said)
    }

    @Test
    @Uat("TM-03")
    fun pasteTypesTheClipIn() {
        inBothModes {
            val clip = "ls -la | grep \"a b\" && echo ~/x`y`"
            h.copied(clip)
            expand()
            h.tap(h.described(s(R.string.text_editing)))
            h.tap(button(h.service.getString(android.R.string.paste)))
            h.waitFor("pasted") { h.field.text.toString() == clip }
        }
    }

    // a terminal runs each line it is sent: a pasted script would run as it went in
    @Test
    @Uat("TM-10")
    fun linesAreNotPastedIn() {
        inBothModes {
            h.copied("cd /\nrm -rf x\n")
            expand()
            h.tap(h.described(s(R.string.text_editing)))
            h.tap(button(h.service.getString(android.R.string.paste)))
            h.idle()
            val said = h.noticeTexts()
            assertTrue("$said", s(R.string.paste_lines_in_terminal) in said)
            assertEquals("", h.field.text.toString())
        }
    }

    @Test
    @Uat("TM-10")
    fun theBarsClipOfLinesIsNotPastedIn() {
        termux()
        h.copied("cd /\nls\n")
        h.waitFor("the clip on the bar") { clipOnBar() != null }
        h.tap(clipOnBar()!!)
        h.idle()
        val said = h.noticeTexts()
        assertTrue("$said", s(R.string.paste_lines_in_terminal) in said)
        assertEquals("", h.field.text.toString())
        assertTrue("kept on the bar", clipOnBar() != null)
    }

    private fun clipOnBar(): View? = KeyboardHarness.all(h.inputView)
        .firstOrNull { h.shown(it) && it is TextView && it.text.toString().startsWith("cd /") }
        ?.let { t -> generateSequence(t) { it.parent as? View }.firstOrNull { it.hasOnClickListeners() } }

    // Termux keeps composing text unseen till a commit: voice's words go in whole
    @Test
    @Uat("TM-11")
    fun voiceComposesNothingInATerminal() {
        termux()
        assertTrue(!h.service.voiceComposes)
        h.start()
        assertTrue(h.service.voiceComposes)
    }

    // a terminal's commands and blind passwords: learned from no more than a password field
    @Test
    @Uat("TM-04")
    fun aTerminalIsKeptFromLearning() {
        inBothModes {
            assertTrue(h.service.inSensitiveField)
        }
        h.start()
        assertTrue(!h.service.inSensitiveField)
    }

    // a terminal tells of no cursor: any key sent it may have moved what is before it, so nothing is taken back past one
    @Test
    @Uat("TM-13")
    fun aLetterIsNotTakenBackPastAKeySent() {
        fun engine(sym: Int) = h.emit(HostEvent.Key(sym, KeyStates.Virtual.states.toInt(), 0, false, 0))
        fun after(sent: String, left: String, send: () -> Unit) = sent to {
            termux()
            h.field.setText("ab")
            h.field.setSelection(2)
            h.selectionLags = true
            h.service.commitOverEngine("j")
            h.idle()
            send()
            h.idle()
            h.service.commitOverEngine("k", replacing = "j")
            h.idle()
            assertEquals(left, shown())
            h.selectionLags = false
        }
        assertRows(
            after("nothing", "abk|") {},
            after("the toolbar's ←", "abk|j") { h.service.sendCombinationKeyEvents(KeyEvent.KEYCODE_DPAD_LEFT) },
            after("a layout's Esc", "abjk|") { engine(FcitxKeyMapping.FcitxKey_Escape) },
            after("space's slide left", "abk|j") { engine(FcitxKeyMapping.FcitxKey_Left) },
            after("a new line", "abj\nk|") { h.service.newLineOverEngine() },
            after("⌫", "abk|") { engine(FcitxKeyMapping.FcitxKey_BackSpace) },
            after("a hardware ←", "abk|j") { hardwareKey(KeyEvent.KEYCODE_DPAD_LEFT, handedBack = FcitxKeyMapping.FcitxKey_Left) },
            after("a hardware key the engine has no name for", "abjk|") { hardwareKey(KeyEvent.KEYCODE_MEDIA_PLAY) },
        )
    }

    private fun hardwareKey(code: Int, handedBack: Int? = null) {
        h.api.keyTimestamps.clear()
        val now = SystemClock.uptimeMillis()
        val key = KeyEvent(now, now, KeyEvent.ACTION_DOWN, code, 0, 0, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, 0, InputDevice.SOURCE_KEYBOARD)
        // not taken: the system gives it to the app itself
        if (!h.service.onKeyDown(code, key)) h.field.dispatchKeyEvent(key)
        h.idle()
        if (handedBack != null) h.emit(HostEvent.Key(handedBack, 0, 0, false, h.api.keyTimestamps.single()))
    }
}
