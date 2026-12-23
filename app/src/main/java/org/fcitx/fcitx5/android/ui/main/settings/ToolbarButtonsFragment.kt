/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.os.Bundle
import android.view.LayoutInflater
import android.view.Menu
import android.view.MenuInflater
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import androidx.annotation.VisibleForTesting
import androidx.core.view.MenuProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Place
import org.fcitx.fcitx5.android.input.bar.ToolbarPlaces
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.ui.main.settings.ToolbarEditor.Over
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchAnchors
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage

/** The bar's buttons, arranged on the bar itself: what a drag, the menu, the undo and the default do to the stored list. */
class ToolbarButtonsFragment : Fragment(), ToolbarEditor.Actions, SearchAnchors {

    private val prefs get() = AppPrefs.getInstance().internal

    // as this page last read or wrote it: another value is the keyboard's, or a restored backup's
    private var stored = ""

    private data class Switches(val expand: Boolean, val even: Boolean)

    /** [switches] null: they were not touched. */
    private class Before(val stored: String, val switches: Switches?)

    private val undos = ArrayDeque<Before>()

    private var hiddenOpen = false

    private lateinit var editor: ToolbarEditor

    private var menu: ToolbarPlaceMenu? = null

    /** What letting go now would do; [place] null: nowhere. */
    private data class Drop(val over: Over?, val place: Place?, val moved: ToolbarConfig.Moved?) {
        val refused get() = place != null && moved == null
    }

    private var dropping: Drop? = null

    // a button moved on the keyboard beside the page (a split screen, a pop-up): undoing here would put that back too
    private val onStored = ManagedPreference.OnChangeListener<String> { _, now -> if (now != stored) readAnew() }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        editor = ToolbarEditor(requireContext(), this)
        editor.hiddenTitle.tag = HIDDEN
        ViewCompat.setOnApplyWindowInsetsListener(editor) { v, insets ->
            v.setPadding(0, 0, 0, insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom)
            insets
        }
        stored = prefs.toolbarButtons.getValue()
        savedInstanceState?.let(::restore)
        requireActivity().addMenuProvider(object : MenuProvider {
            override fun onCreateMenu(menu: Menu, menuInflater: MenuInflater) {
                menu.add(R.string.toolbar_reset).setShowAsActionFlags(MenuItem.SHOW_AS_ACTION_ALWAYS).setOnMenuItemClickListener {
                    reset()
                    true
                }
            }

            override fun onMenuItemSelected(menuItem: MenuItem) = false
        }, viewLifecycleOwner, Lifecycle.State.STARTED)
        prefs.toolbarButtons.registerOnChangeListener(onStored)
        show()
        idle()
        return editor
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        SearchHighlight.ready(this)
    }

    private fun screens() = KeyboardArea.screens(requireContext())

    private fun room(s: KeyboardArea.Screen): ToolbarConfig.Room {
        val slot = maxOf(KeyboardArea.barDp(s), KawaiiBarComponent.MIN_TOUCH_DP)
        return ToolbarConfig.Room(KeyboardArea.keysWidth(s), s.dp(slot.toDouble()), KawaiiBarComponent.menuShown(requireContext()))
    }

    private fun room() = screens().let { (upright, turned) -> room(if (KeyboardArea.landscape(requireContext())) turned else upright) }

    private fun show(held: ToolbarButton? = null, goes: Place? = null, moved: ToolbarConfig.Moved? = null, twoFree: Boolean = false) {
        val now = moved?.stored ?: stored
        val room = room()
        editor.show(
            ToolbarEditor.Shown(
                RustBarRules.toolbarPage(now, room), room.menu, prefs.toolbarExpandButton.getValue(), prefs.toolbarEvenSpacing.getValue(), hiddenOpen,
                RustBarRules.toolbarPage(now, room(screens().second)).toolbar.toSet(),
                held, goes.takeIf { moved != null }, moved?.displaced.orEmpty(), goes.takeIf { moved == null }, twoFree,
            )
        )
    }

    private fun say(text: CharSequence, error: Boolean = false) =
        editor.say(text, strong = !error, error = error, canUndo = undos.isNotEmpty())

    private fun idle() = editor.say(getString(R.string.toolbar_drag_hint), canUndo = undos.isNotEmpty())

    private fun switches() = Switches(prefs.toolbarExpandButton.getValue(), prefs.toolbarEvenSpacing.getValue())

    private fun save(now: String, switches: Switches? = null) {
        val was = switches()
        if (now == stored && (switches == null || switches == was)) return
        undos.addLast(Before(stored, switches?.let { was }))
        put(now, switches)
    }

    private fun put(now: String, switches: Switches?) {
        stored = now
        prefs.toolbarButtons.setValue(now)
        switches?.let {
            prefs.toolbarExpandButton.setValue(it.expand)
            prefs.toolbarEvenSpacing.setValue(it.even)
        }
        show()
    }

    private fun readAnew() {
        stored = prefs.toolbarButtons.getValue()
        undos.clear()
        menu?.dismiss()
        editor.letGo()
        show()
        idle()
    }

    override fun tapped(button: ToolbarButton) {
        if (menu?.isShowing == true) return
        fun moved(m: ToolbarConfig.Moved?, said: (List<ToolbarButton>) -> String) {
            if (m == null) return say(getString(R.string.toolbar_drop_full), error = true)
            save(m.stored)
            say(said(m.displaced))
        }
        menu = ToolbarPlaceMenu(
            requireContext(), button, { editor.viewOf(button) }, { RustBarRules.toolbarMenu(stored, button, room()) },
            onPlace = { place ->
                moved(RustBarRules.toolbarMoved(stored, button, place, room())) { ToolbarPlaces.said(requireContext(), button, place, it, onPage = true) }
                focus(button)
            },
            onStep = { right ->
                moved(RustBarRules.toolbarStepped(stored, button, right, room())) { ToolbarPlaces.saidStepped(requireContext(), button, right, it) }
            },
        ).also { it.show() }
    }

    // a screen reader goes on from the button where it is now
    private fun focus(button: ToolbarButton) {
        if (requireContext().getSystemService(AccessibilityManager::class.java)?.isTouchExplorationEnabled != true) return
        editor.post { editor.viewOf(button)?.first?.performAccessibilityAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null) }
    }

    override fun fixedTapped() = say(getString(R.string.toolbar_fixed))

    override fun held(button: ToolbarButton, over: Over?) {
        if (dropping != null && dropping?.over == over) return
        val room = room()
        val at = when (over) {
            null -> null
            // ⋯ does not go in its own panel
            Over.Panel -> (Place.Panel to null).takeIf { button != ToolbarButton.More }
            Over.Hidden -> Place.Hidden to null
            is Over.Bar -> RustBarRules.toolbarHeld(stored, button, over.open, over.x, room, even = prefs.toolbarEvenSpacing.getValue() && !room.menu)
        }
        // let go in the panel it came out of, it was not moved
        val page = RustBarRules.toolbarPage(stored, room)
        val back = at?.first == Place.Panel && (button in page.overflow || button in page.panel) || at?.first == Place.Hidden && button in page.hidden
        if (at == null || back) return would(over, null, null, button)
        would(over, at.first, RustBarRules.toolbarMoved(stored, button, at.first, room, at.second), button)
    }

    private fun would(over: Over?, place: Place?, moved: ToolbarConfig.Moved?, button: ToolbarButton) {
        val was = dropping
        val drop = Drop(over, place, moved)
        dropping = drop
        if (drop.copy(over = was?.over) == was) return
        val refused = drop.refused
        val twoFree = refused && place == Place.Toolbar && RustBarRules.toolbarMenu(stored, button, room())?.twoFree == true
        show(button, place, moved, twoFree)
        val text = when {
            place == null -> getString(R.string.toolbar_drop_nowhere)
            moved == null -> getString(if (twoFree) R.string.toolbar_drop_two_free else R.string.toolbar_drop_full)
            place == Place.Panel -> getString(R.string.toolbar_drop_panel)
            place == Place.Hidden -> getString(R.string.toolbar_drop_hidden)
            moved.displaced.isEmpty() -> getString(R.string.toolbar_drop_here)
            else -> getString(R.string.toolbar_drop_displaces, ToolbarPlaces.names(requireContext(), moved.displaced))
        }
        editor.say(text, strong = !refused, error = refused)
    }

    override fun dropped(button: ToolbarButton, over: Over?): Boolean {
        if (over != null) held(button, over)
        val drop = dropping?.takeIf { over != null }
        dropping = null
        val (place, moved) = drop?.place to drop?.moved
        if (place == null || moved == null || moved.stored == stored) {
            show()
            idle()
            return false
        }
        save(moved.stored)
        say(ToolbarPlaces.said(requireContext(), button, place, moved.displaced, onPage = true))
        return true
    }

    override fun undo() {
        val last = undos.removeLastOrNull() ?: return
        put(last.stored, last.switches)
        say(getString(R.string.toolbar_said_undone))
    }

    override fun expandButton(shown: Boolean) {
        if (prefs.toolbarExpandButton.getValue() == shown) return
        prefs.toolbarExpandButton.setValue(shown)
        show()
    }

    override fun evenSpacing(on: Boolean) {
        if (prefs.toolbarEvenSpacing.getValue() == on) return
        prefs.toolbarEvenSpacing.setValue(on)
        show()
    }

    override fun fold(open: Boolean) {
        hiddenOpen = open
        show()
    }

    @VisibleForTesting
    internal fun reset() {
        save("", Switches(expand = true, even = false))
        say(getString(R.string.toolbar_said_reset))
    }

    override fun reveal(id: String, found: (View) -> Unit) {
        when (id) {
            EXPAND -> found(editor.expand)
            EVEN -> found(editor.even)
            HIDDEN -> {
                fold(true)
                found(editor.hiddenTitle)
            }
        }
    }

    // the keyboard's width may have changed meanwhile, or a screen reader come or gone
    override fun onStart() {
        super.onStart()
        if (prefs.toolbarButtons.getValue() != stored) readAnew() else show()
    }

    // shown before the first unlock too: copied there as the page is left
    override fun onStop() {
        editor.letGo()
        AppPrefs.getInstance().syncToDeviceEncryptedStorage()
        super.onStop()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(STORED, stored)
        outState.putBoolean(OPEN, hiddenOpen)
        outState.putStringArray(UNDOS, undos.map { it.stored }.toTypedArray())
        outState.putStringArray(SWITCHES, undos.map { b -> b.switches?.let { "${it.expand} ${it.even}" }.orEmpty() }.toTypedArray())
    }

    private fun restore(state: Bundle) {
        hiddenOpen = state.getBoolean(OPEN)
        undos.clear()
        if (state.getString(STORED) != stored) return
        val switches = state.getStringArray(SWITCHES).orEmpty()
        state.getStringArray(UNDOS).orEmpty().forEachIndexed { i, s ->
            val was = switches.getOrNull(i)?.split(' ')?.takeIf { it.size == 2 }
            undos.addLast(Before(s, was?.let { (expand, even) -> Switches(expand.toBoolean(), even.toBoolean()) }))
        }
    }

    override fun onDestroyView() {
        menu?.dismiss()
        prefs.toolbarButtons.unregisterOnChangeListener(onStored)
        super.onDestroyView()
    }

    companion object : SearchablePage {
        private const val EXPAND = "view:toolbar/expand"
        private const val EVEN = "view:toolbar/even"
        private const val HIDDEN = "view:toolbar/hidden"
        private const val STORED = "stored"
        private const val OPEN = "hiddenOpen"
        private const val UNDOS = "undos"
        private const val SWITCHES = "switches"

        override fun searchEntries(context: Context) = listOf(
            PageEntry(context.getString(R.string.toolbar_reset), "view:toolbar/reset", where = R.string.search_where_corner),
            PageEntry(context.getString(R.string.toolbar_expand_button), EXPAND),
            PageEntry(context.getString(R.string.toolbar_even_spacing), EVEN, summary = context.getString(R.string.toolbar_even_spacing_summary)),
            PageEntry(context.getString(R.string.toolbar_hidden), HIDDEN, summary = context.getString(R.string.toolbar_section_hidden_note)),
        )
    }
}
