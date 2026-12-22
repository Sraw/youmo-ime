/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import android.view.View
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.TextView
import androidx.recyclerview.widget.ConcatAdapter
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.keyboard.BaseKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.ui.common.DynamicListAdapter
import org.fcitx.fcitx5.android.ui.common.drag
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.junit.After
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
import org.robolectric.shadows.ShadowPopupMenu

/** Where a toolbar button goes from its long press, the bar without its menu key, 🌐 on the bar, the 工具栏 command. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ToolbarPinUatTest {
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

    private fun barButtons(): List<String> {
        val names = ToolbarButton.entries.map { s(ToolbarButtonLooks.of(it).label) }.toSet()
        return KeyboardHarness.all(h.bar).filter { h.shown(it) && it.contentDescription?.toString() in names }
            .sortedBy { h.box(it).left }.map { it.contentDescription.toString() }.toList()
    }

    private val toolbarButtons get() = AppPrefs.getInstance().internal.toolbarButtons

    private val everywhere = ToolbarConfig.Situation(voice = true, tradSimp = false, oneHanded = true, keyboards = true)

    private fun menuTitles(): List<String> {
        val menu = ShadowPopupMenu.getLatestPopupMenu().menu
        return (0 until menu.size()).map { menu.getItem(it).title.toString() }
    }

    // held as the view's long click is: CustomGestureView's own timing is the harness's concern elsewhere
    private fun hold(description: Int): List<String> {
        assertTrue(h.described(s(description)).performLongClick())
        h.idle()
        return menuTitles()
    }

    @Test
    @Uat("TB-372")
    fun aLongPressPinsTheClipboardLeftWhereItStaysFoldedAndAnUndoPutsItBack() {
        prefs.set(toolbarButtons, "")
        h.start()
        expand()
        val choices = listOf(R.string.toolbar_pin_left, R.string.toolbar_pin_right, R.string.toolbar_remove, R.string.toolbar_settings).map(::s)
        assertEquals(choices, hold(R.string.clipboard))
        h.menuPick(s(R.string.toolbar_pin_left))
        assertEquals(listOf(ToolbarButton.Clipboard), RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).left)
        assertTrue(h.noticeTexts().toString(), s(R.string.toolbar_pinned_left) in h.noticeTexts())
        // folded: right after the menu key, the right's as they were
        h.tap(h.described(s(R.string.hide_toolbar)))
        h.after(500)
        h.relayout()
        val right = listOf(R.string.a11y_key_emoji, R.string.handwriting, R.string.voice_input, R.string.hide_keyboard).map(::s)
        assertEquals(listOf(s(R.string.clipboard)) + right, barButtons())
        assertTrue(h.box(h.described(s(R.string.expand_toolbar))).right <= h.box(h.described(s(R.string.clipboard))).left)
        val pinned = toolbarButtons.getValue()
        h.tap(KeyboardHarness.all(h.notice()!!.contentView).first { it is TextView && it.text.toString() == s(R.string.learning_undo) })
        h.relayout()
        assertEquals("", RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).left.joinToString())
        assertEquals(right, barButtons())
        toolbarButtons.setValue(pinned)
        h.relayout()
        assertEquals("pinned: across, unpin, remove, settings",
            listOf(R.string.toolbar_pin_right, R.string.toolbar_unpin, R.string.toolbar_remove, R.string.toolbar_settings).map(::s), hold(R.string.clipboard))
    }

    @Test
    @Uat("TB-372")
    fun aPinTheBarHasNoRoomForIsRefused() {
        prefs.set(toolbarButtons, "undo,redo,cursor_move,clipboard,globe,|,emoji,handwriting,voice,hide,|,theme,input_method_settings,key_sound")
        h.start()
        expand()
        hold(R.string.undo)
        h.menuPick(s(R.string.toolbar_pin_left))
        val said = h.noticeTexts()
        assertTrue(said.toString(), s(R.string.toolbar_too_narrow) in said)
        assertEquals(listOf(ToolbarButton.Theme, ToolbarButton.InputMethodSettings, ToolbarButton.KeySound),
            RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).left)
    }

    private fun cell(label: Int): View {
        val name = KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text.toString() == s(label) }
        return generateSequence(name) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    private fun holdCell(label: Int): List<String> {
        assertTrue("${s(label)} takes a long press", cell(label).performLongClick())
        h.idle()
        return menuTitles()
    }

    private fun panel() = ToolbarSpacingUatTest.panelEntries(h)

    // read once: the notice is up a second and a half
    private fun said(words: String) = h.noticeTexts().let { assertTrue(it.toString(), words in it) }

    private fun undo() {
        h.tap(KeyboardHarness.all(h.notice()!!.contentView).first { it is TextView && it.text.toString() == s(R.string.learning_undo) })
        h.relayout()
    }

    // ten slots: 🌐 is the toolbar's fifth and has none; the panel stays open over each choice
    @Test
    @Uat("TB-381")
    fun aLongPressInThePanelIsTheBarsMenu() {
        prefs.set(toolbarButtons, "")
        h.start()
        expand()
        val more = ToolbarSpacingUatTest.openMore(h)
        assertEquals(s(R.string.toolbar_globe), more.first())
        val onIt = listOf(R.string.toolbar_pin_left, R.string.toolbar_pin_right, R.string.toolbar_remove, R.string.toolbar_settings).map(::s)
        val offIt = listOf(R.string.toolbar_pin_left, R.string.toolbar_pin_right, R.string.toolbar_show, R.string.toolbar_settings).map(::s)
        assertEquals("not its list of input methods", onIt, holdCell(R.string.toolbar_globe))
        for (own in listOf(R.string.input_method_options, R.string.one_handed, R.string.floating_keyboard, R.string.learning_habits_off, R.string.learning_clear_recent)) {
            assertEquals(s(own), offIt, holdCell(own))
        }
        assertEquals("no button of the bar's", listOf(s(R.string.toolbar_settings)), holdCell(R.string.virtual_keyboard))
        assertEquals(offIt, holdCell(R.string.theme))

        h.menuPick(s(R.string.toolbar_show))
        val instead = h.service.getString(R.string.toolbar_shown_instead, s(R.string.clipboard))
        said(instead)
        h.relayout()
        assertEquals("the panel open still, the one it took the slot of in it", listOf(s(R.string.clipboard), s(R.string.toolbar_globe)), panel().take(2))
        undo()
        assertEquals(more, panel())

        holdCell(R.string.toolbar_globe)
        h.menuPick(s(R.string.toolbar_remove))
        said(s(R.string.toolbar_removed))
        h.relayout()
        assertFalse(panel().toString(), s(R.string.toolbar_globe) in panel())
        undo()
        assertEquals(more, panel())

        holdCell(R.string.theme)
        h.menuPick(s(R.string.toolbar_pin_left))
        said(s(R.string.toolbar_pinned_left))
        assertEquals(listOf(ToolbarButton.Theme), RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).left)
        h.relayout()
        assertEquals("pinned, still in its own place here", s(R.string.toolbar_unpin), holdCell(R.string.theme)[1])
    }

    @Test
    @Uat("TB-381")
    fun aPinFromThePanelTheBarHasNoRoomForIsRefused() {
        val stored = "undo,redo,cursor_move,clipboard,globe,|,emoji,handwriting,voice,hide,|,floating,input_method_settings,key_sound"
        prefs.set(toolbarButtons, stored)
        h.start()
        expand()
        ToolbarSpacingUatTest.openMore(h)
        holdCell(R.string.theme)
        h.menuPick(s(R.string.toolbar_pin_right))
        said(s(R.string.toolbar_too_narrow))
        assertEquals(stored, toolbarButtons.getValue())
    }

    @Test
    @Uat("TB-381")
    fun aScreenReaderNamesThePanelsLongPress() {
        prefs.set(toolbarButtons, "")
        h.start()
        expand()
        ToolbarSpacingUatTest.openMore(h)
        fun named(label: Int) = cell(label).createAccessibilityNodeInfo().actionList
            .single { it.id == AccessibilityNodeInfo.ACTION_LONG_CLICK }.label?.toString()
        assertEquals(s(R.string.toolbar_move), named(R.string.theme))
        assertEquals(s(R.string.toolbar_settings), named(R.string.virtual_keyboard))
    }

    @Test
    @Uat("TB-373")
    fun withTheExpandButtonOffASwipeAcrossTheBarOpensTheToolbar() {
        prefs.set(toolbarButtons, "")
        prefs.set(AppPrefs.getInstance().internal.toolbarExpandButton, false)
        h.start()
        assertFalse("no menu key", has(R.string.expand_toolbar) || has(R.string.hide_toolbar))
        val right = listOf(R.string.a11y_key_emoji, R.string.handwriting, R.string.voice_input, R.string.hide_keyboard).map(::s)
        assertEquals(right, barButtons())
        val bar = h.box(h.bar)
        h.drag(Rect(bar.left + bar.width() / 3, bar.top, bar.left + bar.width() / 3 + 1, bar.bottom), bar.left + bar.width() * 2f / 3, bar.exactCenterY())
        val open = listOf(R.string.undo, R.string.redo, R.string.text_editing, R.string.clipboard).map(::s)
        assertTrue(barButtons().toString(), barButtons().containsAll(open))
        // across the open toolbar, from a button it began on: no tap, folded again
        h.drag(h.described(s(R.string.redo)), bar.left + bar.width() * 0.9f, bar.exactCenterY())
        assertEquals(right, barButtons())
        // down the bar is not across
        h.drag(Rect(bar.left + bar.width() / 3, bar.top, bar.left + bar.width() / 3 + 1, bar.bottom), bar.left + bar.width() / 3 + 10f, bar.bottom + 200f)
        assertEquals(right, barButtons())
    }

    // a copy under a sum's result, its time begun anew as the toolbar is folded by a swipe too
    @Test
    fun aClipUnderASumsResultOutlivesTheToolbarSwipedShut() {
        harness = KeyboardHarness(im = KeyboardHarness.ENGLISH)
        h.start()
        h.copied("公园")
        fun offered() = KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text == "公园" }
        h.waitFor("公园 offered") { offered() }
        h.field.setText("12*3")
        h.field.setSelection(4)
        h.idle()
        h.emit(HostEvent.Commit("=", -1))
        assertFalse("under the result", offered())
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.relayout()
        h.after(28_000)
        val bar = h.box(h.bar)
        h.drag(h.described(s(R.string.redo)), bar.left + bar.width() * 0.9f, bar.exactCenterY())
        assertTrue("folded", has(R.string.expand_toolbar))
        h.after(5_000)
        h.field.setSelection(0)
        h.idle()
        h.relayout()
        assertTrue("offered again: ${h.texts()}", offered())
    }

    @Test
    @Uat("TB-373")
    fun aScreenReaderAlwaysHasTheMenuKey() {
        prefs.set(AppPrefs.getInstance().internal.toolbarExpandButton, false)
        shadowOf(RuntimeEnvironment.getApplication().getSystemService(AccessibilityManager::class.java)).setTouchExplorationEnabled(true)
        try {
            h.start()
            assertTrue(has(R.string.expand_toolbar))
        } finally {
            shadowOf(RuntimeEnvironment.getApplication().getSystemService(AccessibilityManager::class.java)).setTouchExplorationEnabled(false)
        }
    }

    @Test
    @Uat("TB-374")
    fun theGlobeOnTheBarSwitchesTheInputMethod() {
        prefs.set(toolbarButtons, "globe,|,hide")
        h.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH)
        h.api.enabledIme = h.api.availableIme
        h.start()
        expand()
        h.tap(h.described(s(R.string.toolbar_globe)))
        h.emit(HostEvent.InputMethodChanged(h.api.inputMethodEntryCached))
        assertEquals(KeyboardHarness.ENGLISH.uniqueName, h.api.inputMethodEntryCached.uniqueName)
        assertEquals("on the toolbar its long press is the menu", s(R.string.toolbar_pin_left), hold(R.string.toolbar_globe).first())
    }

    @Test
    @Uat("TB-375")
    fun theToolbarCommandOpensAndFoldsIt() {
        prefs.set(toolbarButtons, "")
        h.start()
        val board = KeyboardHarness.all(h.keyboard).filterIsInstance<BaseKeyboard>().first { h.shown(it) }
        fun command() {
            board.keyActionListener!!.onKeyAction(KeyAction.ShortcutAction(KeyShortcut.Command(KeyCommand.Toolbar)), KeyActionListener.Source.Keyboard)
            h.after(500)
            h.relayout()
        }
        command()
        assertTrue(has(R.string.hide_toolbar))
        command()
        assertTrue(has(R.string.expand_toolbar))
    }

    private fun DynamicListAdapter<ToolbarConfig.Item>.indexOf(button: ToolbarButton) =
        entries.indexOfFirst { it is ToolbarConfig.Item.Button && it.button == button }

    private fun page(st: SettingsHarness): DynamicListAdapter<ToolbarConfig.Item> {
        st.open(SettingsRoute.ToolbarButtons)
        val rows = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<RecyclerView>().first().adapter as ConcatAdapter
        @Suppress("UNCHECKED_CAST")
        return rows.adapters.single { it is DynamicListAdapter<*> } as DynamicListAdapter<ToolbarConfig.Item>
    }

    // an unticked one is the expanded toolbar's, wherever it was let go: shown where it is stored
    @Test
    @Uat("TB-42")
    fun anUntickedButtonAtASideGoesBack() {
        fun shownAsStored(button: ToolbarButton, change: DynamicListAdapter<ToolbarConfig.Item>.(Int) -> Unit) {
            prefs.set(toolbarButtons, "")
            SettingsHarness().use { st ->
                val adapter = page(st)
                adapter.change(adapter.indexOf(button))
                st.idle()
                assertEquals(RustBarRules.toolbarConfig(toolbarButtons.getValue()).items, adapter.entries)
                val at = adapter.indexOf(button)
                assertFalse("unticked", (adapter.entries[at] as ToolbarConfig.Item.Button).shown)
                fun heading(place: ToolbarConfig.Place) = adapter.entries.indexOf(ToolbarConfig.Item.Section(place))
                assertTrue("$at", at > heading(ToolbarConfig.Place.Toolbar) && at < heading(ToolbarConfig.Place.Right))
            }
        }
        assertRows(
            "unticked, dropped at the left" to {
                shownAsStored(ToolbarButton.Theme) { drag(it, entries.indexOf(ToolbarConfig.Item.Section(ToolbarConfig.Place.Left)) + 1) }
            },
            "unticked, dropped at the right" to {
                shownAsStored(ToolbarButton.Theme) { drag(it, entries.indexOf(ToolbarConfig.Item.Section(ToolbarConfig.Place.Right))) }
            },
            "pinned at the right, then unticked" to {
                shownAsStored(ToolbarButton.Emoji) { updateItem(it, (entries[it] as ToolbarConfig.Item.Button).copy(shown = false)) }
            },
        )
    }

    // another app's keyboard, the page open behind it or beside it in a split screen
    @Test
    @Uat("TB-42")
    fun aPinMadeOnTheKeyboardWithThePageOpenIsKept() {
        fun kept(act: DynamicListAdapter<ToolbarConfig.Item>.(SettingsHarness, pin: () -> Unit) -> Unit) {
            prefs.set(toolbarButtons, "")
            SettingsHarness().use { st ->
                val adapter = page(st)
                adapter.act(st) {
                    toolbarButtons.setValue(RustBarRules.toolbarEdited(toolbarButtons.getValue(), ToolbarButton.Clipboard, ToolbarConfig.Choice.PinLeft, 1080, 110, true)!!)
                }
                st.idle()
                assertEquals(listOf(ToolbarButton.Clipboard), RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).left)
                assertEquals(RustBarRules.toolbarConfig(toolbarButtons.getValue()).items, adapter.entries)
            }
        }
        assertRows(
            "the page come back to" to { kept { st, pin -> st.leaveAndReturn(pin) } },
            "another button moved" to {
                kept { _, pin ->
                    pin()
                    drag(indexOf(ToolbarButton.Undo), indexOf(ToolbarButton.Redo))
                    assertEquals(indexOf(ToolbarButton.Redo) + 1, indexOf(ToolbarButton.Undo))
                }
            },
            "another moved under where the pinned one was" to {
                kept { _, pin ->
                    pin()
                    drag(indexOf(ToolbarButton.Undo), indexOf(ToolbarButton.Clipboard))
                    assertEquals(indexOf(ToolbarButton.CursorMove) + 1, indexOf(ToolbarButton.Undo))
                }
            },
            "another unticked" to {
                kept { _, pin ->
                    pin()
                    val undo = indexOf(ToolbarButton.Undo)
                    updateItem(undo, (entries[undo] as ToolbarConfig.Item.Button).copy(shown = false))
                    assertFalse((entries[indexOf(ToolbarButton.Undo)] as ToolbarConfig.Item.Button).shown)
                }
            },
        )
    }

    @Test
    @Uat("TB-42")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun inLandscapeTheToolbarButtonsPageScrollsToItsButtons() {
        SettingsHarness().use { st ->
            st.open(SettingsRoute.ToolbarButtons)
            val list = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<RecyclerView>().first()
            val buttons = (list.adapter as ConcatAdapter).adapters.single { it is DynamicListAdapter<*> }
            list.scrollToPosition(buttons.itemCount)
            st.idle()
            assertTrue((0 until list.childCount).count { list.getChildViewHolder(list.getChildAt(it)).bindingAdapter === buttons } > 2)
        }
    }
}
