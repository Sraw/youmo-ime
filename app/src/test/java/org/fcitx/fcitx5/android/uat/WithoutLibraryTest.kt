/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.quickphrase.QuickPhraseManager
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.input.InputView
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.address.AddressStore
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunksWindow
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPage
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.picker.PickerWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.IOException

/** Where the board crate's library did not load, the keyboard opens, each panel is left, and nothing kept is written over. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class WithoutLibraryTest {

    private val h = KeyboardHarness()

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val dir = TemporaryFolder()

    @After
    fun close() = h.close()

    private val windows: InputWindowManager
        get() = InputView::class.java.getDeclaredField("windowManager").apply { isAccessible = true }.get(h.inputView) as InputWindowManager

    @Test
    fun thePanelsAreLeft() = withoutLibrary {
        h.start()
        fun shown(panel: () -> Unit) {
            panel()
            h.idle()
            h.relayout()
        }
        fun back(label: Int) = KeyboardHarness.all(h.inputView).single { it.contentDescription == h.service.getString(label) && h.shown(it) }
        shown { windows.attachWindow(ClipboardChunksWindow("你好 world", 1, ClipboardPage.Recent, sensitive = false)) }
        shown { h.tap(back(R.string.back_to_clipboard)) }
        shown { h.tap(back(R.string.back_to_keyboard)) }
        // these two's way back is a key of their own, drawn by the library as the keyboard's are: the bar that opened them stays
        shown { windows.attachWindow(PickerWindow.Key.Emoji) }
        shown { windows.attachWindow(PickerWindow.Key.Symbol) }
        shown { windows.attachWindow(KeyboardWindow) }
    }

    @Test
    fun theSettingsKeepWhatTheyHold() = withoutLibrary {
        val (keyboard, internal) = AppPrefs.getInstance().run { keyboard to internal }
        prefs.set(keyboard.emailSuffixes, "qq.com\nmine.org")
        prefs.set(internal.rememberedAddresses, "2\tme@qq.com")
        assertEquals(listOf("qq.com", "mine.org"), AddressStore.lists().email)
        AddressStore.update { it.forgetAddresses() }
        assertEquals("2\tme@qq.com", internal.rememberedAddresses.getValue())
        val mine = File(dir.root, "mine.mb").apply { writeText("k 内容\n") }
        val before = mine.readBytes()
        assertThrows(IOException::class.java) { QuickPhraseManager.put(null, QuickPhraseEntry("a", "b"), dir = dir.root) }
        assertArrayEquals(before, mine.readBytes())
        assertTrue(dir.root.list()!!.contentEquals(arrayOf("mine.mb")))
    }
}
