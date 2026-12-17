/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.picker

import android.view.inputmethod.EditorInfo
import androidx.core.content.ContextCompat
import androidx.core.view.isVisible
import androidx.recyclerview.widget.RecyclerView
import androidx.transition.Transition
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CapabilityFlag
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.core.KeyState
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.punctuation.PunctuationStartKeys
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustSearchQuery
import org.fcitx.fcitx5.android.engine.rs.RustSymbolPanel
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.broadcast.PunctuationComponent
import org.fcitx.fcitx5.android.input.broadcast.ReturnKeyDrawableComponent
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.PanelLayouts
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.popup.PopupActionListener
import org.fcitx.fcitx5.android.input.popup.PopupComponent
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.wm.EssentialWindow
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.scene.keys.ScrollLists
import org.mechdancer.dependency.manager.must

class PickerWindow(
    override val key: Key,
    // asked for as the picker first opens: the emoji are read from their data
    private val data: () -> List<Pair<PickerData.Category, Array<String>>>,
    private val density: PickerGridView.Density,
    private val popupPreview: Boolean = true,
    private val followKeyBorder: Boolean = true,
    private val policy: PickerPolicy = DefaultPickerPolicy(),
    /** By the pinyin of their words. */
    private val search: Boolean = false,
) : InputWindow.ExtendedInputWindow<PickerWindow>(), EssentialWindow, InputBroadcastReceiver {

    override fun onPunctuationUpdate(mapping: Map<String, String>) {
        if (::pickerLayout.isInitialized) pickerLayout.embeddedKeyboard.onPunctuationUpdate(mapping)
    }

    enum class Key : EssentialWindow.Key {
        Symbol,
        Emoji,
        Emoticon
    }

    /** Sogou's way; told by the density, not a flag that must agree with it */
    private val panel = density == PickerGridView.Density.Panel

    private val theme by manager.theme()
    private val service by manager.inputMethodService()
    private val windowManager: InputWindowManager by manager.must()
    private val commonKeyActionListener: CommonKeyActionListener by manager.must()
    private val popup: PopupComponent by manager.must()
    private val returnKeyDrawable: ReturnKeyDrawableComponent by manager.must()
    private val punctuation: PunctuationComponent by manager.must()

    private var locked by AppPrefs.getInstance().internal.symbolPanelLocked

    // by its id, not its place or its label, which change between versions
    private var pickedCategory by AppPrefs.getInstance().internal.symbolPanelCategory

    private val sidePanel by lazy { RustSymbolPanel(adapter.categories.size, FirstCategory, categoryOf(adapter.categories, pickedCategory)) }

    private lateinit var pickerLayout: PickerLayout

    // felt once while the panel's punctuation keys are held back
    private var heldBackFelt = false
    private lateinit var adapter: PickerGridAdapter

    /** shown as picked, though a short last section cannot scroll to the top */
    private var tabPicked = false

    // a password, or a field that asks not to be learned from
    private var keepsNoRecent = false

    // read at each opening, not pushed at the field's start: ⋯ switches it mid-field
    private val habits = AppPrefs.getInstance().internal.useHabits

    private val query = RustSearchQuery()

    override fun onStartInput(info: EditorInfo, capFlags: CapabilityFlags) {
        keepsNoRecent = capFlags.hasAny(CapabilityFlag.PasswordOrSensitive)
        // the space's badge asks what the hold to talk asks (CommonKeyActionListener), a shown password too
        if (::pickerLayout.isInitialized) pickerLayout.embeddedKeyboard.inPasswordField = service.inPasswordField
    }

    override fun enterAnimation(lastWindow: InputWindow): Transition? = null

    override fun exitAnimation(nextWindow: InputWindow): Transition? = null

    // an ASCII mark's none while what it types is not known, as its tap is dropped then: `,` shown would be `，` typed
    private val heldBackPopups: PopupActionListener by lazy {
        val shown = popup.listener
        PopupActionListener { a ->
            if (a is PopupAction.PreviewAction && a.content.singleOrNull()?.code?.let(ScrollLists::isAsciiMark) == true) {
                if (!punctuation.known) punctuation.update(PunctuationStartKeys.known)
                if (!punctuation.known) return@PopupActionListener
            }
            shown.onPopupAction(a)
        }
    }

    private val keyActionListener = KeyActionListener { it, source ->
        when (it) {
            is KeyAction.LayoutSwitchAction -> {
                // Switch to NumberKeyboard before attaching KeyboardWindow
                (windowManager.getEssentialWindow(KeyboardWindow) as KeyboardWindow)
                    .switchLayout(it.act)
                // The real switchLayout (detachCurrentLayout and attachLayout) in KeyboardWindow is postponed,
                // so we have to postpone attachWindow as well
                ContextCompat.getMainExecutor(context).execute {
                    windowManager.attachWindow(KeyboardWindow)
                }
            }

            is KeyAction.HostKeyAction -> {
                // we want the behavior of CommitAction (commit the character, not through the engine),
                // but don't want to include it in recently used list; as punctuation maps it, as its face
                // shows it. Before what it types is known (a first install, the host not up) dropped
                if (!punctuation.known) punctuation.update(PunctuationStartKeys.known)
                if (!punctuation.known) {
                    if (!heldBackFelt && ::pickerLayout.isInitialized) {
                        heldBackFelt = true
                        InputFeedbacks.hapticFeedback(pickerLayout)
                    }
                    return@KeyActionListener
                }
                commonKeyActionListener.listener.onKeyAction(KeyAction.CommitAction(punctuation.mapping[it.act] ?: it.act), source)
            }

            KeyAction.PanelBackAction -> backToKeyboard()

            is KeyAction.EmojiSearchAction -> search(it.on)

            KeyAction.PanelLockAction -> {
                locked = !locked
                pickerLayout.embeddedKeyboard.showLocked(locked)
            }

            is KeyAction.CommitAction -> {
                if (!keepsNoRecent) {
                    adapter.insertRecent(it.text)
                    // locked, the panel stays: the recently used are there to go to now
                    updateRecentTab()
                }
                commonKeyActionListener.listener.onKeyAction(it, source)
                // the keys below it send no CommitAction
                if (panel && !locked) backToKeyboard()
            }

            else -> commonKeyActionListener.listener.onKeyAction(it, source)
        }
    }

    private val searchKeyActionListener = KeyActionListener { it, source ->
        val outcome = when {
            it is KeyAction.HostKeyAction -> query.type(it.act)
            it is KeyAction.SymAction && it.sym == EmojiSearchUi.BACKSPACE -> query.backspace(it.states.has(KeyState.Repeat))
            it is KeyAction.ShortcutAction -> queryCommand(it.shortcut)
            else -> EmojiSearchQuery.Outcome.PASSED
        }
        when (outcome) {
            EmojiSearchQuery.Outcome.CHANGED -> searchFor(query.text)
            EmojiSearchQuery.Outcome.PASSED -> keyActionListener.onKeyAction(it, source)
            EmojiSearchQuery.Outcome.SWALLOWED -> Unit
        }
    }

    // ⌫'s slots' 清空 and 恢复 on the query, not the field
    private fun queryCommand(shortcut: KeyShortcut): EmojiSearchQuery.Outcome = when ((shortcut as? KeyShortcut.Command)?.command) {
        KeyCommand.Clear -> query.clearAll()
        KeyCommand.Restore -> query.restore()
        else -> EmojiSearchQuery.Outcome.PASSED
    }

    private fun search(on: Boolean) {
        // made the first time it opens, not with the panel
        val ui = (if (on) pickerLayout.openSearch(::setUpSearch) else pickerLayout.search) ?: return
        query.clear()
        if (on) searchFor(query.text)
        ui.isVisible = on
    }

    private fun setUpSearch(ui: EmojiSearchUi) {
        ui.keyboard.popupActionListener = popup.listener
        ui.keyboard.keyActionListener = searchKeyActionListener
        ui.onPick = { keyActionListener.onKeyAction(KeyAction.CommitAction(it), KeyActionListener.Source.Keyboard) }
    }

    private fun searchFor(typed: String) {
        // in the skin tone a tap puts in
        val found = PickerData.EmojiWords.search(typed).filter(policy::filter).map(policy::transform)
        pickerLayout.search?.show(typed, found)
    }

    /** The emoji have no side. */
    private fun updateRecentTab() {
        pickerLayout.side?.setShown(RECENT, sidePanel.shows(RECENT, adapter.recentEmpty))
    }

    private val popupActionListener: PopupActionListener by lazy {
        PopupActionListener {
            when (it) {
                is PopupAction.PreviewAction -> {
                    if (!popupPreview) return@PopupActionListener
                }
                is PopupAction.ShowKeyboardAction -> {
                    // the finger moving over the popup keyboard is not the list scrolling
                    pickerLayout.grid.requestDisallowInterceptTouchEvent(true)
                }
                else -> {}
            }
            popup.listener.onPopupAction(it)
        }
    }

    private fun backToKeyboard() {
        // not while the view it was pressed on is taken away
        ContextCompat.getMainExecutor(context).execute {
            // gone already (two quick picks, or the bar's back arrow): not the keyboard again
            if (windowManager.isAttached(this)) windowManager.attachWindow(KeyboardWindow)
        }
    }

    // one stat; asked each time it opens, so a choice changed or a file replaced is drawn the next time
    private fun customBoard(): String? =
        if (panel) AppPrefs.getInstance().keyboard.drawnPanelLayout(PanelLayouts.Panel.SYMBOLS)?.let { "${it.id}@${it.stamp}" } else null

    override fun onCreateView() = PickerLayout(context, theme, density, panel, search, customBoard()).apply {
        pickerLayout = this
        val bordered = followKeyBorder && ThemeManager.shownLook(theme).keys.blocks
        adapter = PickerGridAdapter(grid, keyActionListener, popupActionListener, data(), key.name, bordered, policy)
        grid.adapter = adapter
        side?.apply {
            setCategories(adapter.categories.map { context.getString(if (it.short != 0) it.short else it.name) })
            onPick = ::select
        }
        if (panel) return@apply
        tabsUi.apply {
            setTabs(adapter.categories)
            setOnTabClickListener { i ->
                search(false)
                show(i)
            }
        }
        grid.addOnScrollListener(object : RecyclerView.OnScrollListener() {
            override fun onScrollStateChanged(recyclerView: RecyclerView, newState: Int) {
                if (newState == RecyclerView.SCROLL_STATE_DRAGGING) tabPicked = false
            }

            override fun onScrolled(recyclerView: RecyclerView, dx: Int, dy: Int) {
                if (tabPicked) return
                tabsUi.activateTab(adapter.categoryAt(grid.gridLayoutManager.findFirstVisibleItemPosition()))
            }
        })
    }

    private fun show(category: Int) {
        // no finger is in the list while a tab is tapped
        if (category == 0) adapter.rebuild()
        tabPicked = true
        // nothing used yet: the tab of what is shown, not one that looks empty
        pickerLayout.tabsUi.activateTab(adapter.categoryAt(adapter.startOf(category)))
        pickerLayout.grid.stopScroll()
        pickerLayout.grid.gridLayoutManager.scrollToPositionWithOffset(adapter.startOf(category), 0)
    }

    private fun select(category: Int) {
        sidePanel.select(category)
        adapter.categories[category].id.takeIf { it.isNotEmpty() }?.let { pickedCategory = it }
        showOnly(category)
    }

    private fun showOnly(category: Int) {
        adapter.only = category
        adapter.rebuild()
        pickerLayout.side?.activate(category)
        pickerLayout.grid.stopScroll()
        pickerLayout.grid.scrollToPosition(0)
    }

    // the panel: the title bar, its back arrow and "符号"; the emoji: their tabs
    override fun onCreateBarExtension() = if (panel) null else pickerLayout.tabsUi.root

    override val title: String get() = if (panel) context.getString(R.string.picker_title) else ""

    override fun onAttached() {
        // first, so what follows is told to the board shown
        pickerLayout.drawKeys(customBoard())
        // changed while another window was shown, not told here
        pickerLayout.embeddedKeyboard.onPunctuationUpdate(punctuation.mapping)
        adapter.habits = habits.getValue()
        // a view made anew mid-field (a dark-mode switch) is told of no start: the field is asked
        service.currentInputEditorInfo?.let {
            keepsNoRecent = CapabilityFlags.forField(it, service.packageName).hasAny(CapabilityFlag.PasswordOrSensitive)
        }
        if (panel) {
            sidePanel.open(adapter.recentEmpty)
            updateRecentTab()
            showOnly(sidePanel.selected)
            pickerLayout.embeddedKeyboard.showLocked(locked)
        } else {
            search(false)
            // opens on the common symbols, not on what was recently used
            adapter.rebuild()
            show(firstShown(adapter.categories.size))
        }
        pickerLayout.embeddedKeyboard.also {
            it.onReturnDrawableUpdate(returnKeyDrawable.appearance)
            it.keyActionListener = keyActionListener
            it.popupActionListener = heldBackPopups
            it.inPasswordField = service.inPasswordField
        }
        pickerLayout.search?.keyboard?.keyActionListener = searchKeyActionListener
    }

    override fun onDetached() {
        popup.dismissAll()
        pickerLayout.embeddedKeyboard.keyActionListener = null
        pickerLayout.search?.keyboard?.keyActionListener = null
    }

    override val showTitle get() = panel

    companion object {
        private const val RECENT = 0
        private const val FirstCategory = 1

        /** No emoji (the app without their data): the only one there is. */
        internal fun firstShown(count: Int) = minOf(FirstCategory, count - 1)

        /** Null for an id no longer listed. */
        internal fun categoryOf(categories: List<PickerData.Category>, id: String): Int? =
            categories.indexOfFirst { it.id.isNotEmpty() && it.id == id }.takeIf { it >= 0 }
    }
}