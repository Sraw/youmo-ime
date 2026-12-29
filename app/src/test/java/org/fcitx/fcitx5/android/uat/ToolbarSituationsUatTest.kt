/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import android.view.accessibility.AccessibilityNodeInfo
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.bar.ui.idle.NumberRow
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The bar's buttons that follow a state: the panel's toggles, the engine's, a password's toolbar. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ToolbarSituationsUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness ?: KeyboardHarness().also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        harness?.close()
    }

    private fun s(id: Int) = h.service.getString(id)

    private fun has(description: Int) = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == s(description) }

    private fun expand() {
        if (has(R.string.hide_toolbar)) return
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
    }

    // left to right, by what each is read as in any state
    private fun barButtons(): List<String> {
        val names = ToolbarButton.entries.flatMap { listOf(true, false).map { on -> s(ToolbarButtonLooks.said(it, on)) } }.toSet() +
            s(R.string.learning_habits_on)
        return KeyboardHarness.all(h.bar).filter { h.shown(it) && it.contentDescription?.toString() in names }
            .sortedBy { h.box(it).left }.map { it.contentDescription.toString() }.toList()
    }

    private fun lit(description: Int) = (h.described(s(description)) as ToolButton).iconTint == h.inputView.theme.accentKeyBackgroundColor

    // its name the same in either state: a screen reader is told which
    private fun saidOn(description: Int): Boolean {
        val node = AccessibilityNodeInfo.obtain()
        h.described(s(description)).onInitializeAccessibilityNodeInfo(node)
        assertTrue(s(description), node.isCheckable)
        return node.isChecked
    }

    @Test
    @Uat("TB-43")
    fun thePanelsTogglesOnTheBar() {
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "habits,one_handed,trad_simp,-globe,|,emoji,hide")
        prefs.setStyleDefault()
        prefs.set(AppPrefs.getInstance().internal.useHabits, true)
        h.start()
        expand()
        assertEquals(listOf(R.string.learning_habits_off, R.string.one_handed, R.string.status_area, R.string.a11y_key_emoji, R.string.hide_keyboard).map(::s), barButtons())
        val chttrans = listOf(StatusEntry(7, "chttrans", "fcitx-chttrans-inactive", "", false))
        h.api.statusAreaCached = chttrans
        h.emit(HostEvent.StatusArea(chttrans, KeyboardHarness.PINYIN))
        h.relayout()
        assertTrue(barButtons().toString(), s(R.string.status_traditional) in barButtons())
        assertFalse(lit(R.string.status_traditional))
        h.api.calls.clear()
        h.tap(h.described(s(R.string.status_traditional)))
        h.idle()
        assertTrue(h.api.calls.toString(), "activateAction(7)" in h.api.calls)
        val traditional = listOf(StatusEntry(7, "chttrans", "fcitx-chttrans-active", "", true))
        h.emit(HostEvent.StatusArea(traditional, KeyboardHarness.PINYIN))
        assertTrue(lit(R.string.status_traditional))
        assertFalse(lit(R.string.one_handed))
        h.tap(h.described(s(R.string.one_handed)))
        assertEquals(KeyboardStyle.ONE_HANDED, TestStyles.stored(landscape = false))
        assertTrue(lit(R.string.one_handed))
        TestStyles.clear()
        h.idle()
        assertFalse(lit(R.string.one_handed))
        h.tap(h.described(s(R.string.learning_habits_off)))
        assertFalse(AppPrefs.getInstance().internal.useHabits.getValue())
        assertTrue(lit(R.string.learning_habits_on))
    }

    @Test
    @Uat("TB-92")
    fun fullWidthAndPunctuationOnTheBarFollowTheEngine() {
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "full_width,punctuation,-globe,|,emoji,hide")
        h.start()
        // no such toggles where the engine has none: nothing of the toolbar's, the menu key is ⋯
        assertTrue(has(R.string.toolbar_more))
        fun entries(fullWidth: Boolean, chinese: Boolean) = listOf(
            StatusEntry(8, "punctuation", if (chinese) "fcitx-punc-active" else "fcitx-punc-inactive", "", chinese),
            StatusEntry(9, "fullwidth", if (fullWidth) "fcitx-fullwidth-active" else "fcitx-fullwidth-inactive", "", fullWidth),
        )
        h.api.statusAreaCached = entries(fullWidth = false, chinese = true)
        h.emit(HostEvent.StatusArea(entries(fullWidth = false, chinese = true), KeyboardHarness.PINYIN))
        h.relayout()
        expand()
        assertEquals(listOf(R.string.status_full_width, R.string.status_punctuation_chinese).map(::s), barButtons().take(2))
        assertFalse(lit(R.string.status_full_width))
        assertTrue(lit(R.string.status_punctuation_chinese))
        h.api.calls.clear()
        h.tap(h.described(s(R.string.status_full_width)))
        h.tap(h.described(s(R.string.status_punctuation_chinese)))
        h.idle()
        assertEquals(listOf("activateAction(9)", "activateAction(8)"), h.api.calls.filter { it.startsWith("activateAction") })
        h.emit(HostEvent.StatusArea(entries(fullWidth = true, chinese = false), KeyboardHarness.PINYIN))
        assertTrue(lit(R.string.status_full_width))
        assertTrue(saidOn(R.string.status_full_width))
        assertFalse(saidOn(R.string.status_punctuation_chinese))
        assertFalse(lit(R.string.status_punctuation_chinese))
    }

    @Test
    @Uat("PR-05")
    fun aPasswordsBarIsTheToolbarItsDigitsRowAButton() {
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        // androidengine switches a password to English
        h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
        h.relayout()
        val rowView = KeyboardHarness.find<NumberRow>(h.bar)!!
        fun row() = h.keys(rowView)
        // open, 数字行 its first, the toolbar's own after it
        assertTrue(has(R.string.hide_toolbar))
        assertFalse(h.shown(rowView))
        assertEquals(listOf(R.string.toolbar_number_row, R.string.undo).map(::s), barButtons().take(2))
        h.tap(h.described(s(R.string.toolbar_number_row)))
        h.after(500)
        h.relayout()
        assertTrue(h.shown(rowView))
        assertEquals(listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "0"), row().map { it.label })
        h.api.calls.clear()
        for (d in listOf("1", "2", "3")) h.tap(row().first { it.label == d })
        val sent = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }
            .map { Regex("sym=(\\d+)").find(it)?.groupValues?.get(1)?.toInt() }
        assertEquals(h.api.calls.toString(), listOf(49, 50, 51), sent)
        // swiped away, the toolbar is back
        rowView.onCollapseListener!!.invoke()
        h.after(500)
        h.relayout()
        assertFalse(h.shown(rowView))
        assertTrue(has(R.string.hide_toolbar))
        // ⌄ swiped sideways brings the row as before
        val hide = h.described(s(R.string.hide_keyboard))
        h.swipe(hide, -h.box(hide).height() * 2f, 0f)
        h.after(500)
        assertTrue(h.shown(rowView))
        rowView.onCollapseListener!!.invoke()
        h.after(500)
        h.relayout()
        // the number keyboard has the digits: no 数字行 there; back on the letters it is first again
        h.tap(h.key("123"))
        h.relayout()
        assertFalse(has(R.string.toolbar_number_row))
        h.tap(h.key(s(R.string.picker_back)))
        h.relayout()
        assertEquals(s(R.string.toolbar_number_row), barButtons().first())
        // folded by the menu key it stays folded; opened again it is back
        h.tap(h.described(s(R.string.hide_toolbar)))
        h.after(500)
        assertTrue(has(R.string.expand_toolbar))
        assertFalse(h.shown(rowView))
        expand()
        assertTrue(has(R.string.toolbar_number_row))
        // a field not a password: no 数字行, the toolbar as the user left it
        h.start()
        h.relayout()
        assertFalse(has(R.string.toolbar_number_row))
        assertTrue(has(R.string.hide_toolbar))
    }

    // no toolbar to open: the digits beside the left's where a slot is free (语音 leaves one), else first in ⋯'s panel
    @Test
    @Uat("PR-05")
    fun aFullBarHasAPasswordsDigitsInAFreeSlotOrInThePanel() {
        val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        val digits = s(R.string.toolbar_number_row)
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "undo,|,emoji,handwriting,voice,hide,|,theme,globe,redo,clipboard,cursor_move,+")
        h.start()
        h.relayout()
        val before = barButtons()
        assertFalse(digits in before)
        h.start(password)
        h.relayout()
        assertFalse("nothing to open", has(R.string.hide_toolbar) || has(R.string.expand_toolbar))
        // 手写 is there, greyed and named so
        assertEquals(before - s(R.string.voice_input) - s(R.string.handwriting), barButtons() - digits)
        assertEquals("after the left's", before.indexOf(s(R.string.text_editing)) + 1, barButtons().indexOf(digits))
        val row = KeyboardHarness.find<NumberRow>(h.bar)!!
        h.tap(h.described(digits))
        h.after(500)
        h.relayout()
        assertTrue(h.shown(row))
        row.onCollapseListener!!.invoke()
        h.after(500)
        h.start()
        h.relayout()
        assertEquals("gone with the field", before, barButtons())

        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "undo,|,emoji,handwriting,floating,hide,|,theme,globe,redo,clipboard,cursor_move,+")
        h.start(password)
        h.relayout()
        assertFalse(digits in barButtons())
        h.tap(h.described(s(R.string.toolbar_more)))
        h.waitFor("⋯'s panel") { h.relayout(); ToolbarSpacingUatTest.panelEntries(h).isNotEmpty() }
        assertEquals(digits, ToolbarSpacingUatTest.panelEntries(h).first())
    }

    // a password's toolbar folded: the one the user opened elsewhere is open again in the next field; one not opened
    // there stays folded, also when opened inside the password field and folded again
    @Test
    @Uat("PR-05")
    fun foldingAPasswordsToolbarLeavesTheUsersOwnOpen() {
        fun fold() {
            h.tap(h.described(s(R.string.hide_toolbar)))
            h.after(500)
            h.relayout()
        }
        // each row on a keyboard of its own: the flags under test outlive a field
        fun openAfterAPassword(openBefore: Boolean, foldTwice: Boolean): Boolean {
            harness?.close()
            harness = null
            h.start()
            h.relayout()
            if (openBefore) expand() else if (has(R.string.hide_toolbar)) fold()
            h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
            h.relayout()
            fold()
            if (foldTwice) {
                expand()
                fold()
            }
            assertTrue(has(R.string.expand_toolbar))
            h.start()
            h.relayout()
            return has(R.string.hide_toolbar)
        }
        assertRows(
            "opened elsewhere, folded: open again" to { assertTrue(openAfterAPassword(openBefore = true, foldTwice = false)) },
            "never opened, folded: stays folded" to { assertFalse(openAfterAPassword(openBefore = false, foldTwice = false)) },
            "never opened, folded, opened, folded: stays folded" to { assertFalse(openAfterAPassword(openBefore = false, foldTwice = true)) },
            "opened elsewhere, folded, opened, folded: open again" to { assertTrue(openAfterAPassword(openBefore = true, foldTwice = true)) },
        )
    }
}
