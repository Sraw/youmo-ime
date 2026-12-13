/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A key's text that is a whole pair (`“”`, `（）`) goes in as the symbol panel's bracket does: the cursor between. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class TypedPairsUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private val h = KeyboardHarness()

    @After
    fun close() = h.close()

    private fun shown() = h.field.text.toString().let { t -> t.substring(0, h.field.selectionStart) + "|" + t.substring(h.field.selectionStart) }

    private fun swipe(label: String, up: Boolean) {
        val k = h.key(label)
        h.swipe(k, 0f, k.height * if (up) -1.3f else 1.3f)
        h.idle()
    }

    // the fake engine hands the key back as fcitx does with nothing typed
    private fun backspace() {
        h.tap(h.keyWithId(R.id.button_backspace)!!)
        h.emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_BackSpace, KeyStates.Virtual.states.toInt(), 0, false, 0))
    }

    @Test
    @Uat("KB-348")
    fun aSwipesPairLeavesTheCursorBetween() {
        prefs.set(
            AppPrefs.getInstance().internal.keySwipes,
            SwipeSlots.Default.with("full/q", up = false, SwipeSlot.Text("“”")).with("full/w", up = false, SwipeSlot.Text("《")).serialize(),
        )
        h.start()
        swipe("q", up = false)
        assertEquals("“|”", shown())
        // remembered as a pair: Backspace in it takes both
        backspace()
        assertEquals("|", shown())
        // an opening one alone pairs as the panel's
        swipe("w", up = false)
        assertEquals("《|》", shown())
        // where nothing pairs, what the slot says, the cursor after it
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        swipe("q", up = false)
        assertEquals("“”|", shown())
        // a dialler formats the number as it goes, and a field of no type takes keys only
        // the field's own dialler filter would drop the quotes: a phone field to the keyboard, a text one to the test
        h.start(InputType.TYPE_CLASS_PHONE) {
            it.inputType = InputType.TYPE_CLASS_TEXT
            it.setRawInputType(InputType.TYPE_CLASS_PHONE)
        }
        h.tap(h.keyNamed("back"))
        swipe("q", up = false)
        assertEquals("“”|", shown())
        // raw keys are TYPE_NULL with IME_NULL, as Termux's view tells once input starts again
        h.start(terminal = true)
        h.info.imeOptions = EditorInfo.IME_NULL
        h.service.onStartInput(h.info, true)
        swipe("q", up = false)
        assertEquals("“”|", shown())
        prefs.set(AppPrefs.getInstance().keyboard.autoPairs, false)
        h.start()
        swipe("q", up = false)
        assertEquals("“”|", shown())
    }

    @Test
    @Uat("KB-349")
    fun aLongPressListsPairLeavesTheCursorBetween() {
        prefs.setList("full/k", listOf("（）", "1"), first = "（）")
        prefs.setList("full/l", listOf("1", "【】"))
        h.start()
        // the list's first, swiped to
        swipe("k", up = true)
        assertEquals("（|）", shown())
        h.longPress(h.key("l"), "【】")
        assertEquals("（【|】）", shown())
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        swipe("k", up = true)
        assertEquals("（）|", shown())
    }

    // a paste goes in as it is: a whole pair leaves the cursor after it, an opening one alone gets no closer
    @Test
    @Uat("TB-351")
    fun aPasteGoesInAsItIs() {
        h.start()
        for ((clip, want) in listOf("（）" to "（）|", "（" to "（）（|")) {
            h.copied(clip)
            h.clipboard(clip)
            h.tap(h.entry(clip)!!)
            h.waitFor("$clip pasted") { h.field.text.length == want.length - 1 }
            assertEquals(want, shown())
        }
    }

    // a candidate or a phrase of both, as fcitx commits it; one fcitx paired itself says where its cursor goes
    @Test
    fun anEnginesCommitOfAWholePairLeavesTheCursorBetween() {
        h.start()
        h.emit(HostEvent.Commit("“”", -1))
        assertEquals("“|”", shown())
        h.start()
        h.emit(HostEvent.Commit("“”", 1))
        assertEquals("“|”", shown())
        backspace()
        assertEquals("|", shown())
    }
}
