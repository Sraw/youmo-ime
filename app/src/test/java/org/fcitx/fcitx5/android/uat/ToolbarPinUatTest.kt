/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.app.AlertDialog
import android.graphics.Rect
import android.text.InputType
import android.view.View
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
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
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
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
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowPopupMenu

/** Where a toolbar button goes from its long press, the bar without its menu key, 🌐 on the bar, the 工具栏 command. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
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
        val choices = listOf(R.string.toolbar_pin_left, R.string.toolbar_pin_right, R.string.toolbar_remove, R.string.toolbar_hide, R.string.toolbar_settings).map(::s)
        assertEquals(choices, hold(R.string.clipboard))
        h.menuPick(s(R.string.toolbar_pin_left))
        assertEquals(listOf(ToolbarButton.Clipboard), RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).left)
        said("剪贴板在左边了")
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
        assertEquals("pinned: across, on the toolbar, off it, away, settings",
            listOf(R.string.toolbar_pin_right, R.string.toolbar_show, R.string.toolbar_remove, R.string.toolbar_hide, R.string.toolbar_settings).map(::s), hold(R.string.clipboard))
    }

    @Test
    @Uat("TB-372")
    fun aPinTheBarHasNoRoomForIsGreyAndSaysSo() {
        // two slots free take two more
        val eight = "undo,redo,|,emoji,handwriting,voice,hide,|,+,theme,input_method_settings,key_sound,globe"
        for (place in listOf(ToolbarConfig.Place.Left, ToolbarConfig.Place.Right)) {
            assertNotNull(RustBarRules.toolbarMoved(eight, ToolbarButton.Clipboard, place, ToolbarConfig.Room(100, 10, menu = true)))
        }
        prefs.set(toolbarButtons, "$eight,clipboard")
        h.start()
        h.tap(h.described(s(R.string.toolbar_more)))
        h.waitFor("⋯'s panel") { h.relayout(); panel().isNotEmpty() }
        assertEquals("all but ⋯'s slot is taken: none left to open", listOf(R.string.undo, R.string.redo).map(::s), panel().take(2))
        assertEquals(listOf("放到左边（满了）", "放到右边（满了）", "展开后显示（要空出两格）"), holdCell(R.string.undo).take(3))
        val menu = ShadowPopupMenu.getLatestPopupMenu().menu
        assertEquals(listOf(false, false, false, true, true, true), (0 until menu.size()).map { menu.getItem(it).isEnabled })
    }

    // 语音 has left the bar for the while, and wants its slot back in the next field
    @Test
    @Uat("TB-372")
    fun aPinAwayInAPasswordFieldKeepsItsSlot() {
        prefs.set(toolbarButtons, "undo,redo,|,emoji,handwriting,voice,hide,|,theme,input_method_settings,key_sound,globe,clipboard,+")
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        h.relayout()
        assertFalse(s(R.string.voice_input) in barButtons())
        assertEquals(listOf("放到左边（满了）", "放到右边（满了）", "展开后显示（要空出两格）"), holdInMore().take(3))
    }

    private fun holdInMore(): List<String> {
        h.tap(h.described(s(R.string.toolbar_more)))
        h.waitFor("⋯'s panel") { h.relayout(); panel().isNotEmpty() }
        return holdCell(R.string.undo)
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
    @Uat("TB-381", "TB-392")
    fun aLongPressInThePanelIsTheSameMenu() {
        prefs.set(toolbarButtons, "")
        h.start()
        expand()
        val more = ToolbarSpacingUatTest.openMore(h)
        assertEquals(s(R.string.toolbar_globe), more.first())
        val sides = listOf(R.string.toolbar_pin_left, R.string.toolbar_pin_right, R.string.toolbar_show)
        val inPanel = (sides + R.string.toolbar_hide + R.string.toolbar_settings).map(::s)
        assertEquals("the toolbar's, with no slot", (sides + R.string.toolbar_remove + R.string.toolbar_hide + R.string.toolbar_settings).map(::s), holdCell(R.string.toolbar_globe))
        for (own in listOf(R.string.input_method_options, R.string.virtual_keyboard, R.string.one_handed, R.string.floating_keyboard, R.string.learning_habits_off, R.string.learning_clear_recent, R.string.theme)) {
            assertEquals(s(own), inPanel, holdCell(own))
        }

        h.menuPick(s(R.string.toolbar_show))
        said("主题放进展开栏了，剪贴板挪到了面板")
        h.relayout()
        assertEquals("open still, whom it sent here first, itself gone", listOf(s(R.string.clipboard), s(R.string.toolbar_globe)), panel().take(2))
        assertFalse(s(R.string.theme) in panel())
        undo()
        assertEquals(more, panel())

        holdCell(R.string.theme)
        h.menuPick(s(R.string.toolbar_hide))
        said("主题藏起来了，在「工具栏按钮」设置里找回")
        h.relayout()
        assertEquals(more - s(R.string.theme), panel())
        undo()
        assertEquals(more, panel())
    }

    @Test
    @Uat("TB-392")
    fun takenOffTheToolbarItIsInThePanel() {
        prefs.set(toolbarButtons, "")
        h.start()
        expand()
        hold(R.string.undo)
        h.menuPick(s(R.string.toolbar_remove))
        said("撤销在「⋯」面板里了")
        h.relayout()
        assertFalse(has(R.string.undo))
        assertTrue(s(R.string.undo) in ToolbarSpacingUatTest.openMore(h))
    }

    @Test
    @Uat("TB-381")
    fun aScreenReaderNamesThePanelsLongPress() {
        prefs.set(toolbarButtons, "")
        h.start()
        expand()
        ToolbarSpacingUatTest.openMore(h)
        val named = cell(R.string.theme).createAccessibilityNodeInfo().actionList.single { it.id == AccessibilityNodeInfo.ACTION_LONG_CLICK }.label?.toString()
        assertEquals(s(R.string.toolbar_move), named)
    }

    // what the bar and the panel showed before there was a choice, for 0.7.3's strings: the panel's own there on the bar too
    @Test
    @Uat("TB-392")
    fun afterTheUpdateThePanelIsAsItWas() {
        val own = listOf(
            R.string.theme, R.string.input_method_options, R.string.virtual_keyboard, R.string.status_keyboard, R.string.one_handed,
            R.string.floating_keyboard, R.string.learning_habits_off, R.string.learning_clear_recent,
        ).map(::s)
        val lists = mapOf(
            "" to listOf(s(R.string.toolbar_globe)) + own,
            "undo,redo,-quick_input,-theme,-floating,-globe,|,emoji,-voice,hide" to own,
            "theme,undo,one_handed,habits,-globe,|,floating,emoji,-voice,hide" to own,
            "undo,redo,cursor_move,clipboard,theme,habits,quick_input,-globe,|,floating,input_method_settings,emoji,hide,|,clear_recent" to
                listOf(s(R.string.clipboard), s(R.string.quick_phrases)) + own,
        )
        for ((stored, panel) in lists) {
            prefs.set(toolbarButtons, stored)
            h.start()
            expand()
            assertEquals(stored, panel, ToolbarSpacingUatTest.openMore(h))
            harness?.close()
            harness = null
        }
    }

    @Test
    @Uat("TB-381", "TB-392")
    fun theFirstMoveGivesEachButtonOnePlace() {
        prefs.set(toolbarButtons, "undo,theme,-globe,|,floating,emoji,hide")
        h.start()
        expand()
        val was = ToolbarSpacingUatTest.openMore(h)
        assertTrue(was.toString(), was.containsAll(listOf(R.string.theme, R.string.floating_keyboard).map(::s)))
        holdCell(R.string.learning_clear_recent)
        h.menuPick(s(R.string.toolbar_hide))
        h.relayout()
        assertEquals(was - listOf(R.string.theme, R.string.floating_keyboard, R.string.learning_clear_recent).map(::s).toSet(), panel())
        undo()
        assertEquals(was, panel())
    }

    @Test
    @Uat("TB-381")
    fun theGearsLongPressOpensTheButtonsPage() {
        h.start()
        expand()
        ToolbarSpacingUatTest.openMore(h)
        val gear = KeyboardHarness.all(h.inputView).first { h.shown(it) && it.contentDescription?.toString() == s(R.string.open_input_method_settings) }
        val named = gear.createAccessibilityNodeInfo().actionList.single { it.id == AccessibilityNodeInfo.ACTION_LONG_CLICK }.label?.toString()
        assertEquals(s(R.string.toolbar_settings), named)
        assertTrue(gear.performLongClick())
        val route = shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity.getParcelableExtra<SettingsRoute>(MainActivity.EXTRA_SETTINGS_ROUTE)
        assertEquals(SettingsRoute.ToolbarButtons, route)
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
    @Uat("TB-394")
    fun aLongPressMovesMoreAsAnyOther() {
        prefs.set(toolbarButtons, "")
        h.start()
        expand()
        val all = listOf(R.string.toolbar_pin_left, R.string.toolbar_pin_right, R.string.toolbar_hide, R.string.toolbar_settings).map(::s)
        assertEquals("not its own panel", all, hold(R.string.status_area))
        h.menuPick(s(R.string.toolbar_hide))
        said("「更多」按钮藏起来了，在「工具栏按钮」设置里找回")
        h.relayout()
        assertFalse(has(R.string.status_area))
        assertTrue("its slot is another's", has(R.string.toolbar_globe))
        undo()
        assertEquals("", toolbarButtons.getValue())
        assertTrue(has(R.string.status_area))
        hold(R.string.status_area)
        h.menuPick(s(R.string.toolbar_pin_left))
        said("「更多」按钮在左边了")
        h.relayout()
        assertEquals(listOf(ToolbarButton.More), RustBarRules.toolbar(toolbarButtons.getValue(), everywhere).left)
        prefs.set(toolbarButtons, "-undo,-redo,-cursor_move,-clipboard,-globe,|,emoji,hide")
        h.relayout()
        assertEquals("where it is the menu key itself too", all, hold(R.string.toolbar_more))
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

    // whatever the bar shows: folded, its menu key off, and over candidates, what is typed left
    @Test
    @Uat("KB-474")
    fun thePanelCommandOpensThePanelWhateverTheBarShows() {
        prefs.set(toolbarButtons, "")
        prefs.set(AppPrefs.getInstance().internal.toolbarExpandButton, false)
        h.start()
        val board = KeyboardHarness.all(h.keyboard).filterIsInstance<BaseKeyboard>().first { h.shown(it) }
        fun command() {
            board.keyActionListener!!.onKeyAction(KeyAction.ShortcutAction(KeyShortcut.Command(KeyCommand.Panel)), KeyActionListener.Source.Keyboard)
            h.after(500)
            h.relayout()
        }
        val gear = R.string.open_input_method_settings
        for (typed in listOf(false, true)) {
            if (typed) {
                h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("ni"), intArrayOf(0), 2), FormattedText.Empty, FormattedText.Empty)
                h.emit(h.api.inputPanelCached)
            }
            h.api.calls.clear()
            command()
            assertTrue("typed $typed", has(gear))
            assertFalse(h.shown(board))
            h.tap(h.described(s(R.string.back_to_keyboard)))
            h.after(500)
            h.relayout()
            assertFalse("typed $typed", has(gear))
            assertTrue(h.shown(board))
            assertEquals(emptyList<String>(), h.api.calls.filter { it.startsWith("commitFirst") || it.startsWith("select(") || it.startsWith("sendKey") })
        }
    }

    // the clear makes the sessions anew: what is typed goes in before it, and nothing is left on the bar
    @Test
    @Uat("KB-474")
    fun clearingRecentPutsWhatIsTypedInFirst() {
        prefs.set(toolbarButtons, "clear_recent")
        h.start()
        expand()
        val clear = h.described(s(R.string.learning_clear_recent))
        h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("ni"), intArrayOf(0), 2), FormattedText.Empty, FormattedText.Empty)
        h.tap(clear)
        ShadowPopupMenu.getLatestPopupMenu().menu.run { performIdentifierAction(getItem(0).itemId, 0) }
        h.api.calls.clear()
        (ShadowDialog.getLatestDialog() as AlertDialog).getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        h.after(500)
        assertEquals(listOf("commitFirst", "reset", "learning"), h.api.calls.map { it.substringBefore('(') }.filter { it in setOf("commitFirst", "reset", "learning") })
    }
}
