/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.ClipData
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.text.TextPaint
import android.text.TextUtils
import android.util.TypedValue
import android.view.DragEvent
import android.view.Gravity
import android.view.Menu
import android.view.MenuInflater
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.core.content.ContextCompat
import androidx.core.view.MenuProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.CollectionInfoCompat
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import androidx.core.widget.doAfterTextChanged
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.navigation.NavController
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.fragment.findNavController
import androidx.navigation.toRoute
import com.google.android.flexbox.FlexWrap
import com.google.android.flexbox.FlexboxLayout
import com.google.android.material.R as MaterialR
import com.google.android.material.button.MaterialButton
import com.google.android.material.checkbox.MaterialCheckBox
import com.google.android.material.snackbar.Snackbar
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.input.keyboard.swipeWays
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyEdit
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyListsCache
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.input.popup.PopupOverrides
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPages
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPreset
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcuts
import org.fcitx.fcitx5.android.input.shortcut.PageRowPlaces
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.keys.DefaultList
import org.fcitx.fcitx5.android.scene.keys.KeyDefaults
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.ui.cards.CardColumns
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.settings.BoardPlaces.Companion.centredRow
import org.fcitx.fcitx5.android.ui.main.settings.BoardPlaces.Companion.placedRow
import org.fcitx.fcitx5.android.ui.main.settings.cards.AccordionLayout
import org.fcitx.fcitx5.android.ui.main.settings.cards.CardGrid
import org.fcitx.fcitx5.android.ui.main.settings.cards.ChoiceCard
import org.fcitx.fcitx5.android.ui.main.settings.cards.FoldCard
import org.fcitx.fcitx5.android.ui.main.settings.cards.KeyboardGlyphView
import org.fcitx.fcitx5.android.ui.main.settings.cards.settingsCard
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchAnchors
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.styledColor
import kotlin.math.roundToInt
import org.fcitx.fcitx5.android.engine.rs.RustCommandGroups
import org.fcitx.fcitx5.android.engine.rs.RustListEditor
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.rs.RustKeyRules
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import timber.log.Timber

/** Long presses are keyed by the key's one name ([KeyLists]), starting from what it pops up on its page's keyboard. */
class PopupOverridesFragment : KeyCapsPageFragment(), SearchAnchors {

    private val viewModel: MainViewModel by activityViewModels()

    private val prefs get() = AppPrefs.getInstance()

    /** Nothing is written then: the keys' lists read empty, and 0.5's settings may wait for a start that can migrate them. */
    private val unloaded: Boolean get() = !RustKeySettings.loaded

    private val listsReadOnly: Boolean get() = listsNewer || unloaded

    /** Never written where [listsReadOnly]: a later version's lists are not overwritten, whoever writes. */
    private var lists: KeyLists
        get() = KeyListsCache.user.current
        set(value) {
            if (!listsReadOnly) prefs.internal.keyLists.setValue(value.serialize())
        }

    private var newerOf: Pair<String, Boolean>? = null

    /** A later version's key_lists (`@4`): read as none, never written over; long presses read-only here. */
    private val listsNewer: Boolean
        get() {
            val stored = prefs.internal.keyLists.getValue()
            newerOf?.takeIf { it.first == stored }?.let { return it.second }
            return (KeyLists.parse(stored) == null && !KeyLists.needsMigration(stored)).also { newerOf = stored to it }
        }

    private val punctuationKeys: Set<String> by lazy { PopupItemMarks.convertible(requireContext()) }

    // one instance while the text is unchanged, so resolvers keyed by it are made once
    private var slotsOf: Pair<String, SwipeSlots>? = null

    private var slots: SwipeSlots
        get() {
            val stored = prefs.internal.keySwipes.getValue()
            slotsOf?.takeIf { it.first == stored }?.let { return it.second }
            return (if (stored.isEmpty()) SwipeSlots.Default else SwipeSlots.parse(stored)).also { slotsOf = stored to it }
        }
        set(value) {
            if (!unloaded && !swipesNewer) prefs.internal.keySwipes.setValue(value.serialize())
        }

    /** A later version's: read as the preset, never written over. */
    private val swipesNewer: Boolean get() = SwipeSlots.isLater(prefs.internal.keySwipes.getValue())

    // kept by its form: a layout's tab is made anew each rebuild
    private var page = KeyShortcutPages.Full

    private var layoutTabs: List<KeyShortcutPages.Page>? = null

    @VisibleForTesting
    internal val boardPlaces = BoardPlaces()

    // a restored tab not there yet (笔画's while fcitx starts): taken once a rebuild has it, unless another is picked first
    private var restoredForm: String? = null

    // whether the tabs were made from what fcitx told is on: a restored tab missing then is gone, not late
    private var tabsKnown = false

    // the key the keyboard's pencil was on, until its editor is open or the tabs are known not to have it
    private var asked: SettingsRoute.KeyList? = null

    private var selecting = false
    private val selected = LinkedHashSet<String>()

    internal data class Snapshot(
        // null where not yet migrated (an old backup imported, migrated at the next start)
        val swipes: String, val lists: String?,
        val up: Boolean, val down: Boolean, val upAt: KeyMarkPosition, val downAt: KeyMarkPosition,
        val left: Boolean, val right: Boolean, val leftAt: KeyMarkPosition, val rightAt: KeyMarkPosition,
        // only a step that reset them holds the scroll lists and the pet's gestures: an edit of one takes no undo step
        val scroll: String? = null,
        val pet: String? = null,
    )

    internal data class Step(val before: Snapshot, val after: Snapshot)

    // plain AlertDialogs outlive the view: one tapped after the page was left wrote over newer edits, then crashed in rebuild
    private val dialogs = mutableListOf<AlertDialog>()

    private fun AlertDialog.Builder.owned(): AlertDialog = show().also { dialogs.removeAll { d -> !d.isShowing }; dialogs += it }

    private fun scrollCard() = ScrollListsCard(punctuationKeys, { if (isAdded && view != null) rebuild() }) { it.owned() }

    private fun petCard() = PetActionsCard({ if (isAdded && view != null) rebuild() }) { it.owned() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) asked = askedKey(findNavController())
        savedInstanceState ?: return
        val form = savedInstanceState.getString(STATE_PAGE)
        // made first: making the tabs is what sets tabsKnown
        val made = choices
        page = made.firstOrNull { it.form == form } ?: page.also { if (!tabsKnown) restoredForm = form }
        selecting = savedInstanceState.getBoolean(STATE_SELECTING)
        savedInstanceState.getStringArrayList(STATE_SELECTED)?.let(selected::addAll)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(STATE_PAGE, restoredForm ?: page.form)
        outState.putBoolean(STATE_SELECTING, selecting)
        outState.putStringArrayList(STATE_SELECTED, ArrayList(selected))
    }

    /** [cards]: the keyless cards' too ([Snapshot.scroll], [Snapshot.pet]), as a reset of everything takes them. */
    private fun snapshot(cards: Boolean = false) = with(prefs) {
        Snapshot(
            internal.keySwipes.getValue(), storedKeyLists(),
            keyboard.swipeUp.getValue(), keyboard.swipeDown.getValue(), keyboard.swipeUpPosition.getValue(), keyboard.swipeDownPosition.getValue(),
            keyboard.swipeLeft.getValue(), keyboard.swipeRight.getValue(), keyboard.swipeLeftPosition.getValue(), keyboard.swipeRightPosition.getValue(),
            internal.scrollLists.getValue().takeIf { cards },
            internal.petActions.getValue().takeIf { cards },
        )
    }

    private fun snapshotAs(s: Snapshot) = snapshot(cards = s.scroll != null)

    private fun restore(s: Snapshot) = with(prefs) {
        // no step changed them then, and a default stored would be taken for the user's over 0.5's
        if (!unloaded) {
            internal.keySwipes.setValue(s.swipes)
            keyboard.swipeUp.setValue(s.up)
            keyboard.swipeDown.setValue(s.down)
            keyboard.swipeUpPosition.setValue(s.upAt)
            keyboard.swipeDownPosition.setValue(s.downAt)
            keyboard.swipeLeft.setValue(s.left)
            keyboard.swipeRight.setValue(s.right)
            keyboard.swipeLeftPosition.setValue(s.leftAt)
            keyboard.swipeRightPosition.setValue(s.rightAt)
        }
        setStoredKeyLists(s.lists)
        s.scroll?.let(internal.scrollLists::setValue)
        s.pet?.let(internal.petActions::setValue)
    }

    /** False where it was refused: as before then, as iOS's and HarmonyOS's shared page, the batch buttons too. */
    private fun change(cards: Boolean = false, block: () -> Unit): Boolean {
        val before = snapshot(cards)
        block()
        val after = snapshot(cards)
        val long = tooLong(before.swipes, after.swipes) || tooLong(before.lists.orEmpty(), after.lists.orEmpty())
        if (long) return false.also { restore(before); sayTooLong() }
        if (after != before) {
            undo = Step(before, after)
            view?.let { v -> Snackbar.make(v, R.string.swipe_changed, Snackbar.LENGTH_LONG).setAction(R.string.undo) { undoLast() }.show() }
        }
        rebuild()
        return true
    }

    private fun sayTooLong() = context?.let { AlertDialog.Builder(it).setMessage(R.string.swipes_too_long).setPositiveButton(android.R.string.ok, null).owned() }

    internal fun undoLast() {
        val step = undo ?: return
        undo = null
        // changed since elsewhere: nothing put back over that
        if (snapshotAs(step.after) == step.after) restore(step.before)
        // 撤销 after the page was left: onStop is past, so the device-protected copy is synced here
        if (isAdded && view != null) rebuild() else AppPrefs.getInstance().syncToDeviceEncryptedStorage()
    }

    private val pages get() = KeyShortcutPages.all(
        layoutTabs ?: layoutPages().let { (tabs, known) ->
            tabsKnown = known
            if (!known) retabWhenUp()
            tabs.also { layoutTabs = it }
        }
    )

    private val choices get() = placed(pages)

    private fun presses(slotKey: String) = RustKeyRules.offersPress(slotKey, letters = pages.any { it.letters && slotKey in it.names })

    // the tabs, and whether fcitx has told what is on (else 乱序17's tab is a guess, 笔画's none)
    private fun layoutPages(): Pair<List<KeyShortcutPages.Page>, Boolean> {
        val ctx = context ?: return emptyList<KeyShortcutPages.Page>() to true
        val scheme = EngineState.shuangpinScheme
        // 乱序17's board is the app's but its keys its own (luan17/h): a tab while 双拼 is on with it; none known yet (fcitx starting) is no 双拼 off
        val own = RustImKeyboards.ownKeyboard(scheme)
        val on = viewModel.fcitx.cached { enabledImeCached }.map { it.uniqueName }
        val luan17 = (TextKeyboard.LUAN17 to getString(R.string.shuangpin_luan17))
            .takeIf { own && (on.isEmpty() || InputMethodCatalog.SHUANGPIN in on) }
        // 笔画's keys are its own too (stroke/1), a tab only while it is added
        val stroke = (KeyNames.STROKE to getString(R.string.im_stroke)).takeIf { InputMethodCatalog.STROKE in on }
        val tabs = (listOfNotNull(luan17, stroke) + RustImKeyboards.inUse(prefs.keyboard.imKeyboards(), scheme).map { it.id to it.name }).mapNotNull { (id, name) ->
            SceneLayouts.board(ctx, id)?.let { KeyShortcutPages.of(id, name, it.layout, it.fragments) }?.takeIf { it.rows.isNotEmpty() }
        }
        return tabs to on.isNotEmpty()
    }

    // once per view: a host up with nothing on would otherwise rebuild for ever
    private var retabAsked = false

    private fun retabWhenUp() {
        if (retabAsked || view == null) return
        retabAsked = true
        // dispatched, not immediate: the pages are read inside rebuild
        viewLifecycleOwner.lifecycleScope.launch(Dispatchers.Main) {
            viewModel.fcitx.runOnReady { }
            rebuild()
        }
    }

    private fun titleOf(page: KeyShortcutPages.Page): String = page.title ?: getString(pageTitle(page))

    private fun boardOf(page: KeyShortcutPages.Page, name: String = page.names.first()): String = page.layout ?: KeyCaps.defaultBoard(name)

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        val opened = ScrollListsCard.opened(findNavController()).takeIf { savedInstanceState == null }?.also { page = ScrollListsCard.PAGE }
        super.onViewCreated(view, savedInstanceState)
        opened?.let { scrollCard().edit(requireContext(), it) }
        requireActivity().addMenuProvider(object : MenuProvider {
            override fun onCreateMenu(menu: Menu, menuInflater: MenuInflater) {
                val ctx = context ?: return
                val back = undo != null
                menu.add(R.string.undo).apply {
                    icon = ContextCompat.getDrawable(ctx, R.drawable.ic_baseline_undo_24)?.mutate()?.apply {
                        setTint(ctx.styledColor(MaterialR.attr.colorOnSurface))
                        alpha = if (back) OPAQUE else DIMMED
                    }
                    setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS)
                    isEnabled = back
                }.setOnMenuItemClickListener { undoLast(); true }
                menu.add(R.string.reset_all).apply {
                    isEnabled = !listsReadOnly && lists.lists.isNotEmpty() || KEYLESS.any { it.edited() > 0 }
                }.setOnMenuItemClickListener { confirmResetAll(); true }
            }

            override fun onMenuItemSelected(menuItem: MenuItem) = false
        }, viewLifecycleOwner, Lifecycle.State.STARTED)
        SearchHighlight.ready(this)
    }

    override fun reveal(id: String, found: (View) -> Unit) {
        val form = KEYLESS.firstOrNull { id.startsWith(it.row) }?.page?.form ?: id.removePrefix(BOARD)
        if (form != id) choices.firstOrNull { it.form == form }?.takeIf { it !== page }?.let { page = it; restoredForm = null; rebuild() }
        view?.findViewWithTag<View>(id)?.let(found)
    }

    override fun rebuild() {
        val ctx = requireContext()
        // another page changed what the step would put back: undoing would silently undo that too
        if (undo?.after?.let { it != snapshotAs(it) } == true) undo = null
        layoutTabs = null
        page = listOfNotNull(restoredForm, page.form).firstNotNullOfOrNull { f -> choices.firstOrNull { it.form == f } } ?: KeyShortcutPages.Full
        if (tabsKnown) restoredForm = null
        val opening = asked?.let { KeyShortcutPages.placeOf(choices, it.name, it.layout) }?.also { page = it.first }
        if (opening != null || tabsKnown) asked = null
        val stored = slots
        val user = lists
        wide.apply {
            removeAllViews()
            isVisible = true
            add(selector(ctx, stored, user), lParams(matchParent))
        }
        content.apply {
            removeAllViews()
            add(keyless(page)?.view(this@PopupOverridesFragment, ctx) ?: keyCard(ctx, stored, user), lParams(matchParent))
            add(if (selecting) selectionBar(ctx) else actionBar(ctx), lParams(matchParent) { topMargin = ctx.dp(8) })
        }
        activity?.invalidateMenu()
        opening?.let { (page, key) -> open(page, key) }
    }

    private fun keyCard(ctx: Context, stored: SwipeSlots, user: KeyLists): View {
        val box = ctx.verticalLayout {
            val pad = ctx.dp(KEY_CARD_PAD_DP)
            setPadding(pad, pad, pad, pad)
            add(TextView(ctx).apply {
                text = titleOf(page)
                textSize = 14f
                setTextColor(ctx.styledColor(android.R.attr.colorPrimary))
            }, lParams(matchParent))
            val named = shownWays(page.names.first()).joinToString(getString(R.string.list_separator)) { wayName(requireContext(), it) }
            val hint = when {
                page === KeyShortcutPages.Full -> getString(R.string.swipe_slots_hint, named)
                page.form == KeyShortcuts.FUNCTION -> getString(R.string.swipe_slots_hint_function)
                else -> getString(R.string.swipe_slots_hint_page, named)
            }
            add(text(ctx, hint, body = true), lParams(matchParent) { topMargin = ctx.dp(4) })
            val readOnly = if (unloaded) R.string.engine_unavailable_here else R.string.long_press_newer
            if (listsReadOnly) add(text(ctx, getString(readOnly), body = true), lParams(matchParent) { topMargin = ctx.dp(8) })
            if (swipesNewer) add(text(ctx, getString(R.string.swipes_newer), body = true), lParams(matchParent) { topMargin = ctx.dp(8) })
        }
        if (page.form == KeyShortcuts.FUNCTION) functionPage(ctx, box, page, stored, user) else slotPage(ctx, box, page, stored, user)
        pageNotes(ctx, box, page, stored)
        with(box) {
            add(text(ctx, getString(R.string.long_press_legend), body = false), lParams(matchParent) { topMargin = ctx.dp(12) })
            // greyed as a faded key is, though their long press is on
            page.rows.flatten().filter(page::elsewhere).map { it.label }.distinct().forEach {
                add(text(ctx, getString(R.string.long_press_legend_elsewhere, it), body = false), lParams(matchParent) { topMargin = ctx.dp(4) })
            }
        }
        return settingsCard(ctx).apply { addView(box) }
    }

    private fun button(ctx: Context, @StringRes title: Int, enabled: Boolean = true, anchor: String? = null, onClick: () -> Unit) =
        MaterialButton(ctx, null, MaterialR.attr.materialButtonOutlinedStyle).apply {
            setText(title)
            isEnabled = enabled
            tag = anchor
            setOnClickListener { onClick() }
        }

    private fun actionBar(ctx: Context) = bar(
        ctx,
        listOf(
            button(ctx, R.string.swipe_presets, anchor = PRESETS) { choosePreset() },
            button(ctx, R.string.swipe_flip_all, anchor = FLIP) { change { flipAll() } },
            button(ctx, R.string.swipe_multi_select, anchor = MULTI) { selecting = true; rebuild() },
        ),
    )

    private fun selectionBar(ctx: Context): View {
        val any = selected.isNotEmpty()
        val keys = selected.toList()
        return ctx.verticalLayout {
            add(text(ctx, if (any) getString(R.string.swipe_selected, keys.size) else getString(R.string.swipe_none_selected), body = true), lParams(matchParent))
            add(bar(ctx, listOf(
                button(ctx, R.string.select_all) { selected.addAll(slotKeys(page)); rebuild() },
                button(ctx, R.string.swipe_flip, any) { change { slots = slots.flipped(keys) } },
                button(ctx, R.string.swipe_set_first, any) { askWay(all = false) { way -> change { slots = slots.withAll(keys, way, SwipeSlot.First) } } },
                button(ctx, R.string.swipe_set_empty, any) { askWay(all = true) { way -> change { slots = slots.withAll(keys, way, SwipeSlot.Empty) } } },
                button(ctx, R.string.swipe_reset, any) { change { slots = slots.without(keys) } },
                button(ctx, R.string.done) { selecting = false; selected.clear(); rebuild() },
            )), lParams(matchParent))
        }
    }

    /** [all]: also 全部, null, the four ways (a function key's two); 长按首选 is up's or down's alone. */
    private fun askWay(all: Boolean, then: (SwipeWay?) -> Unit) {
        val ways: List<SwipeWay?> = if (all) listOf(SwipeWay.Up, SwipeWay.Down, null) else listOf(SwipeWay.Up, SwipeWay.Down)
        val names = ways.map { it?.let { w -> wayName(requireContext(), w) } ?: getString(R.string.swipe_all_ways) }
        AlertDialog.Builder(requireContext())
            .setTitle(R.string.swipe_which_way)
            .setItems(names.toTypedArray()) { _, i -> then(ways[i]) }
            .setNegativeButton(android.R.string.cancel, null)
            .owned()
    }

    private fun choosePreset() {
        val presets = listOf(SwipeOrientation.FirstUp, SwipeOrientation.FirstDown)
        val names = listOf(R.string.swipe_preset_first_up, R.string.swipe_preset_first_down).map(::getString)
        AlertDialog.Builder(requireContext())
            .setTitle(R.string.swipe_presets)
            .setItems(names.toTypedArray()) { _, i -> confirmPreset(names[i]) { change { applyPreset(presets[i]) } } }
            .setNegativeButton(android.R.string.cancel, null)
            .owned()
    }

    private fun confirmPreset(name: String, apply: () -> Unit) {
        AlertDialog.Builder(requireContext())
            .setTitle(name)
            .setMessage(R.string.swipe_preset_confirm)
            .setPositiveButton(android.R.string.ok) { _, _ -> apply() }
            .setNegativeButton(android.R.string.cancel, null)
            .owned()
    }

    private fun applyPreset(orientation: SwipeOrientation) {
        if (unloaded || swipesNewer) return
        val now = slots
        slots = now.applied(orientation)
        if (orientation != now.orientation) swapPositions()
    }

    // the ways' switches and places swap too, so marks stay put
    private fun flipAll() {
        if (unloaded || swipesNewer) return
        slots = slots.flippedAll(KeyShortcutPages.FUNCTION_KEYS.map(SwipeSlots::functionKey))
        swapPositions()
        with(prefs.keyboard) {
            val up = swipeUp.getValue()
            swipeUp.setValue(swipeDown.getValue())
            swipeDown.setValue(up)
        }
    }

    private fun swapPositions() = with(prefs.keyboard) {
        val up = swipeUpPosition.getValue()
        swipeUpPosition.setValue(swipeDownPosition.getValue())
        swipeDownPosition.setValue(up)
    }

    private fun slotKeys(page: KeyShortcutPages.Page): List<String> =
        if (page.form == KeyShortcuts.FUNCTION) page.rows.map { SwipeSlots.functionKey(it.first().label) } else page.names

    private fun tapped(slotKey: String, edit: () -> Unit) {
        if (!selecting) return edit()
        if (!selected.remove(slotKey)) selected.add(slotKey)
        rebuild()
    }

    /** Columns of 8, 4, 3 or 2 as the width takes, never a row to swipe. */
    private fun selector(ctx: Context, stored: SwipeSlots, user: KeyLists): View {
        val config = resources.configuration
        val width = config.screenWidthDp.toFloat()
        val columns = CardColumns.columns(width, config.fontScale, CardColumns.CHOICE_MIN_DP, CardColumns.CHOICE)
        val nameSp = CardColumns.nameSp(CardColumns.cardWidth(width, columns), config.fontScale)
        val names = choices.map(::titleOf)
        // one name breaking makes every name two lines high, so a row's cards line up
        val paint = TextPaint().apply { textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, nameSp.toFloat(), resources.displayMetrics) }
        val room = ctx.dp(CardColumns.cardWidth(width, columns)) - 2 * ctx.dp(ChoiceCard.NAME_EDGE_DP)
        val lines = if (names.any { paint.measureText(it) > room }) 2 else 1
        // the badges hang over the cards' corners, past their cells
        val grid = CardGrid(ctx, columns, CollectionInfoCompat.SELECTION_MODE_SINGLE).apply { clipChildren = false }
        choices.forEachIndexed { i, p ->
            val keyless = keyless(p)
            val rows = keyless?.let { k -> List(k.glyphRows) { 1 } } ?: p.rows.map { it.size }
            val bars = p.form == KeyShortcuts.FUNCTION
            val placed = if (keyless != null || bars) null else PageRowPlaces.of(p, boardPlaces.of(ctx, boardOf(p), p.names.first())).rows
            val glyph = KeyboardGlyphView(ctx, rows, bars = bars, places = placed)
            val card = ChoiceCard(ctx, names[i], glyph).apply {
                cell.tag = BOARD + p.form
                this.nameSp = nameSp
                nameLines = lines
                selected = p.form == page.form
                if (keyless != null) keyless.badge(this) else edited = KeyShortcutPages.edited(p, stored, user)
                onPick = { page = p; restoredForm = null; rebuild() }
            }
            // 多选 picks keys, and this card has none
            if (selecting && keyless == null) strip(card, names[i], slotKeys(p))
            grid.addView(card.cell)
        }
        return grid
    }

    private fun strip(card: ChoiceCard, name: String, keys: List<String>) {
        val n = keys.count { it in selected }
        card.showStrip = true
        card.strip.apply {
            state = when (n) {
                0 -> MaterialCheckBox.STATE_UNCHECKED
                keys.size -> MaterialCheckBox.STATE_CHECKED
                else -> MaterialCheckBox.STATE_INDETERMINATE
            }
            count.text = getString(R.string.shortcut_card_count, n, keys.size)
            contentDescription = getString(R.string.shortcut_card_strip, name, n, keys.size)
            onCheck = {
                if (n == keys.size) selected.removeAll(keys.toSet()) else selected.addAll(keys)
                rebuild()
            }
        }
    }

    // a side 滑行输入 takes is left unsaid, as the key draws no mark for it
    private fun said(slotKey: String, s: SwipeSlots): String? = shownWays(slotKey).filter { it.vertical || swipeWays().on(it) }.mapNotNull { way ->
        SwipeSlotSection.shortLabel(requireContext(), s.resolve(slotKey, way))?.let { getString(R.string.swipe_way_said, wayName(requireContext(), way), it) }
    }.reduceOrNull { a, b -> getString(R.string.swipe_ways_said, a, b) }

    // an unnamed function key shows its raw name, not a crash
    private fun functionLabel(name: String) = FunctionLabels[name]?.let(::getString) ?: name

    /** Each key in its place on the board, a column the row lacks (笔画's fifth) a gap; a row that can't be placed centred by width. */
    private fun slotPage(ctx: Context, box: LinearLayout, page: KeyShortcutPages.Page, stored: SwipeSlots, user: KeyLists) {
        val places = boardPlaces.of(ctx, boardOf(page), page.names.first())
        val placed = PageRowPlaces.of(page, places)
        val minWidth = page.rows.flatten().mapNotNull { places[KeyId.of(it.name).name] }.minOfOrNull { it.endInclusive - it.start } ?: 1.0
        fun width(name: String) = (places[KeyId.of(name).name]?.let { it.endInclusive - it.start } ?: minWidth).toFloat()
        // a centred row in the placed rows' units, never wider than the card
        val centredSum = maxOf(placed.span, page.rows.maxOf { r -> r.sumOf { width(it.name).toDouble() } }).toFloat()
        fun slot(key: KeyShortcutPages.Key): View {
            // the gap inside each slot, so a row's slots add up to the board's columns; as wide a part of a wide key,
            // so every cap keeps its key's shape (注音九键's faces one height)
            val inset = (ctx.dp(2) * width(key.name) / minWidth).roundToInt()
            return FrameLayout(ctx).apply {
                setPaddingRelative(inset, 0, inset, 0)
                add(keyView(ctx, page, key, stored, user), lParams(matchParent, wrapContent))
            }
        }
        page.rows.forEachIndexed { r, row ->
            val at = placed.rows[r]
            with(box) { add(ctx.horizontalLayout {
                // the board's columns read left to right in any language
                layoutDirection = View.LAYOUT_DIRECTION_LTR
                gravity = if (page.leftAligned) Gravity.START else Gravity.CENTER_HORIZONTAL
                if (at != null) placedRow(ctx, row, at, ::slot) else centredRow(row, centredSum, ::width, ::slot)
            }, lParams(matchParent) { topMargin = ctx.dp(6) }) }
        }
    }

    /** The engine draws a function key's face (space blank), so a name under each cap says which key it is. */
    private fun functionPage(ctx: Context, box: LinearLayout, page: KeyShortcutPages.Page, stored: SwipeSlots, user: KeyLists) {
        val config = resources.configuration
        val width = minOf(config.screenWidthDp, MAX_WIDTH_DP) - 2f * KEY_CARD_PAD_DP
        val grid = CardGrid(ctx, CardColumns.columns(width, config.fontScale, FUNCTION_MIN_DP, FUNCTION_COLUMNS))
        page.rows.forEach { row ->
            val key = row.first()
            grid.addView(ctx.verticalLayout {
                add(keyView(ctx, page, key, stored, user), lParams(matchParent, wrapContent))
                add(text(ctx, functionLabel(key.label), body = false).apply {
                    gravity = Gravity.CENTER_HORIZONTAL
                    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }, lParams(matchParent) { topMargin = ctx.dp(2) })
            })
        }
        with(box) { add(grid, lParams(matchParent) { topMargin = ctx.dp(8) }) }
    }

    private fun keyView(ctx: Context, page: KeyShortcutPages.Page, key: KeyShortcutPages.Key, stored: SwipeSlots, user: KeyLists): View {
        // in its place on another board: not faded (that means long press off); a tap says where it is changed
        if (page.elsewhere(key)) {
            val note = getString(R.string.shortcut_key_elsewhere, key.label)
            // fitted as its neighbours, not a lone key filling the cell
            return KeyCaps.key(ctx, key.label, "", marked = false, dimmed = false, state = note,
                shortcut = KeyCaps.Shortcut(key.name, stored, layout = boardOf(page))).apply {
                setOnClickListener { v -> Snackbar.make(v, note, Snackbar.LENGTH_SHORT).show() }
            }
        }
        val (name, slotKey, label) = pageKey(page, key)
        // a layout key whose name another tab has too: marked, its editor saying which
        val sharedTab = page.layout?.let { KeyShortcutPages.sharedWith(page, key.name, pages) }
        val longPress = longPressOf(page, key, name, sharedTab)
        val shortcut = KeyCaps.Shortcut(name, stored, layout = page.layout)
        val shared = sharedTab?.let(::titleOf)
        val first = longPress?.let { resolverOf(ctx, it)?.edit(it.id)?.first }
        val hint = first?.takeIf { it != label }.orEmpty()
        val set = longPress?.let { user[it.id] }
        val marked = stored.isSet(slotKey) || stored.holdsLater(slotKey) || set != null
        val state = listOfNotNull(
            getString(R.string.edited_x, label).takeIf { marked },
            getString(R.string.long_press_none).takeIf { set?.off == true },
        ).joinToString(" ").ifEmpty { null }
        return KeyCaps.key(
            ctx, label, hint, marked = marked, dimmed = set?.off == true, selected = slotKey in selected, state = state, said = said(slotKey, stored), shortcut = shortcut,
            tag = shared?.let { getString(R.string.shortcut_shared_tag) },
        ).apply {
            setOnClickListener { tapped(slotKey) { open(page, key) } }
        }
    }

    private fun open(page: KeyShortcutPages.Page, key: KeyShortcutPages.Key) {
        val (name, slotKey, label) = pageKey(page, key)
        val shared = page.layout?.let { KeyShortcutPages.sharedWith(page, key.name, pages) }
        edit(label, slotKey, longPressOf(page, key, name, shared), shared?.let { getString(R.string.shortcut_shared_with, titleOf(it)) }, Placed(name, boardOf(page, name), titleOf(page)))
    }

    // the full keyboard's letters as drawn, lower-case
    private fun pageKey(page: KeyShortcutPages.Page, key: KeyShortcutPages.Key): PageKey = when {
        page.form == KeyShortcuts.FUNCTION -> PageKey(key.label, SwipeSlots.functionKey(key.label), functionLabel(key.label))
        page === KeyShortcutPages.Full -> PageKey(key.name, key.name, key.label.lowercase())
        else -> PageKey(key.name, key.name, key.label)
    }

    // e.g. 「j 下滑：画不下，键上显示为图标」; made off the main thread, dropped if the page was rebuilt since
    private fun pageNotes(ctx: Context, card: LinearLayout, page: KeyShortcutPages.Page, stored: SwipeSlots) {
        val function = page.form == KeyShortcuts.FUNCTION
        val ways = page.rows.flatMap { if (function) it.take(1) else it }.filterNot(page::elsewhere).flatMap { key ->
            val k = pageKey(page, key)
            listOf(true, false).filter { stored.isSet(k.slotKey, it) }.map { k to it }
        }
        if (ways.isEmpty()) return
        val box = ctx.verticalLayout()
        with(card) { add(box, lParams(matchParent)) }
        val made = ++pagesMade
        fates.request(ASK_PAGE, stored, { made == pagesMade }) { seen ->
            ways.forEach { (k, up) ->
                SwipeFates.note(ctx, seen, k.name, up)?.let { note ->
                    val way = getString(if (up) R.string.swipe_up else R.string.swipe_down)
                    with(box) { add(text(ctx, getString(R.string.swipe_fate_key, k.label, way, note), body = false), lParams(matchParent) { topMargin = ctx.dp(6) }) }
                }
            }
        }
    }

    // a page's notes come in only while it is the last
    private var pagesMade = 0

    private val fates = SwipeFatesLoader(this) {
        viewModel.fcitx.runOnReady {
            val on = enabledIme().toList()
            on to on.filter { it.uniqueName in InputMethodCatalog.TABLES }.associate { im ->
                im.uniqueName to imOptions(im.uniqueName)?.entries?.firstOrNull { it.key.substringAfterLast('/') == TableSettings.KEY_LABELS }?.value
            }
        }
    }

    private val mainHandler = Handler(Looper.getMainLooper())

    /** Tests: the notes then come with the main looper's next idle. */
    @VisibleForTesting
    internal fun awaitFates() = fates.await()

    override fun onDestroyView() {
        fates.releaseView()
        retabAsked = false
        boardPlaces.clear()
        mainHandler.removeCallbacksAndMessages(null)
        dialogs.forEach(AlertDialog::dismiss)
        dialogs.clear()
        pagesMade++
        super.onDestroyView()
    }

    override fun onDestroy() {
        fates.shutdown()
        mainHandler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    // none once [open] says the dialog is gone
    private fun notes(slotKey: String, ways: List<SwipeWay>, sections: List<SwipeSlotSection>, open: () -> Boolean): Runnable {
        var asked = 0
        val compute = Runnable {
            var s = slots
            sections.forEachIndexed { i, section -> section.peek()?.let { s = s.with(slotKey, ways[i], it) } }
            val n = ++asked
            fates.request(ASK_EDITOR, s, { open() && n == asked }) { seen ->
                val ctx = context ?: return@request
                sections.forEachIndexed { i, section ->
                    val way = ways[i]
                    // the engine gives a fate to set ways only, and none to a side's mark
                    val fate = SwipeFates.note(ctx, seen, slotKey, way == SwipeWay.Up).takeIf { way.vertical && s.isSet(slotKey, way) }
                    section.note(plainNoted(ctx, fate, startsNoStroke(way, s.resolve(slotKey, way))))
                }
            }
        }
        sections.forEach { section ->
            val also = section.onChange
            section.onChange = {
                also?.invoke()
                mainHandler.removeCallbacks(compute)
                mainHandler.postDelayed(compute, NOTE_DELAY_MS)
            }
        }
        compute.run()
        return compute
    }

    private fun resetButton(builder: AlertDialog.Builder, slotKey: String, longPress: LongPress?, stored: SwipeSlots) {
        val edited = !listsReadOnly && longPress?.let { lists[it.id] } != null
        if (!edited && !stored.isSet(slotKey) && !stored.holdsLater(slotKey)) return
        builder.setNeutralButton(R.string.reset_this_key) { _, _ ->
            change {
                longPress?.let { lists = lists.without(listOf(it.id)) }
                slots = stored.without(listOf(slotKey))
            }
        }
    }

    private fun longPressViews(
        ctx: Context,
        start: KeyEdit?,
        editor: RustListEditor?,
        placed: Placed,
        field: EditText,
        onChange: () -> Unit,
        adder: (() -> Boolean) -> Unit,
    ): List<Pair<View, Int>> = when {
        listsNewer -> listOf(text(ctx, getString(R.string.long_press_newer), body = true) to 0)
        start == null || editor == null -> emptyList()
        else -> listOfNotNull(
            if (start.user?.off == true) text(ctx, getString(R.string.long_press_off), body = true) to 0 else null,
        ) + chars(ctx, editor, field, R.string.long_press_none, punctuationKeys, onChange, adder, presses = presses(placed.name), menu = { tag, refused, changed ->
            MenuStage(ctx, editor, placed.name, placed.board, slots, tag, refused, changed)
        })
    }

    /** [title] is the key alone as its cap shows it: the dialog edits slots too, so no 长按 prefix. */
    private fun edit(title: String, slotKey: String, longPress: LongPress?, shared: String?, placed: Placed) {
        if (unloaded) return
        val ctx = requireContext()
        val resolver = longPress?.let { resolverOf(ctx, it) }
        val start = longPress?.takeIf { !listsReadOnly }?.let { resolver?.edit(it.id) }
        val default = longPress?.let { resolver?.defaultOf(it.id) }
        val editor = start?.let { RustListEditor.menu(it, default) }
        val field = EditText(ctx).apply {
            hint = getString(PopupItemMarks.addHint(ctx))
            inputType = InputType.TYPE_CLASS_TEXT
            imeOptions = EditorInfo.IME_ACTION_DONE
            isSingleLine = true
        }
        val ways = shownWays(slotKey)
        val sections = ways.map { section(ctx, slots, slotKey, it, presses(slotKey)) }
        var open = true
        var addTyped: () -> Boolean = { true }
        val cards = EditorCards(
            ctx,
            press = longPress != null,
            hint = getString(R.string.long_press_editor_hint).takeIf { editor != null },
            ways = ways.map { wayTitle(ctx, it) },
            sections = sections,
            first = { editor?.first },
            pressSummary = { longPressSummary(ctx, editor.takeIf { !listsReadOnly }) },
        )
        if (longPress != null) cards.fill(longPressViews(ctx, start, editor, placed, field, cards::changed) { addTyped = it })
        cards.changed()
        val compute = notes(slotKey, ways, sections) { open }
        val builder = AlertDialog.Builder(ctx)
            .setTitle(title)
            .setMessage(shared?.let { if (editor == null) it else "$it\n${getString(R.string.shortcut_shared_placed, placed.title)}" })
            .setView(cards.layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
        val stored = slots
        resetButton(builder, slotKey, longPress, stored)
        builder.setOnDismissListener { open = false; mainHandler.removeCallbacks(compute) }
        builder.owned().apply { setCanceledOnTouchOutside(false); window?.let(::aboveTheKeyboard) }
            // a word left typed counts as added; an error keeps the dialog open on its card
            .onPositiveButtonClick onClick@{
                val chosen = sections.mapIndexed { i, section -> section.chosen() ?: return@onClick false.also { cards.showError(way = i) } }
                if (editor != null && !addTyped()) return@onClick false.also { cards.showError(way = null) }
                // the ways changed alone: a later version's command shows as the preset
                val next = ways.zip(chosen).fold(stored) { s, (way, slot) -> if (slot == stored.resolve(slotKey, way)) s else s.with(slotKey, way, slot) }
                change {
                    if (longPress != null && start != null) editor?.let { save(longPress, it, start, default) }
                    slots = next
                }
            }
    }

    /** Untouched while unchanged; none where it equals [default]. First stored as `*` (the list's first) or `!` (none). */
    private fun save(longPress: LongPress, editor: RustListEditor, start: KeyEdit, default: DefaultList?) {
        if (editor.items == start.items && editor.first == start.first && editor.marks == start.user?.marks.orEmpty().filterKeys { it in start.items }) return
        val list = UserList(off = false, items = editor.items, first = KeyEdit.firstToStore(editor.first, editor.items), marks = editor.marks.toMap())
        lists = lists.with(longPress.id, list, default)
    }

    private fun confirmResetAll() {
        AlertDialog.Builder(requireContext())
            .setTitle(R.string.reset_all)
            .setMessage(
                when {
                    // a later version's are left as they are: said is only what is put back
                    listsReadOnly -> R.string.reset_all_scroll_lists_message
                    ScrollListsCard.load().newer -> R.string.reset_all_long_presses_only_message
                    else -> R.string.reset_all_long_press_message
                },
            )
            .setPositiveButton(android.R.string.ok) { _, _ ->
                change(cards = true) {
                    lists = lists.cleared()
                    KEYLESS.forEach { it.resetAll() }
                }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .owned()
    }

    companion object : SearchablePage {
        // kept past the page: the user leaves to try the keys and comes back to undo
        private var undo: Step? = null

        private object Scroll : KeylessCard(ScrollListsCard.PAGE, ScrollListsCard.ROW, R.string.scroll_lists, ScrollListsCard.GLYPH_ROWS) {
            override fun badge(card: ChoiceCard) = ScrollListsCard.badge(card)
            override fun entries(ctx: Context) = ScrollListsCard.entries(ctx)
            override fun edited() = ScrollListsCard.edited()
            override fun resetAll() = ScrollListsCard.resetAll()
            override fun view(f: PopupOverridesFragment, ctx: Context) = f.scrollCard().view(ctx)
        }

        private object Pet : KeylessCard(PetActionsCard.PAGE, PetActionsCard.ROW, R.string.pet_actions, PetActionsCard.GLYPH_ROWS) {
            override fun badge(card: ChoiceCard) = PetActionsCard.badge(card)
            override fun entries(ctx: Context) = PetActionsCard.entries(ctx)
            override fun edited() = PetActionsCard.edited()
            override fun resetAll() = PetActionsCard.resetAll()
            override fun view(f: PopupOverridesFragment, ctx: Context) = f.petCard().view(ctx)
        }

        private val KEYLESS = listOf(Scroll, Pet)

        // the scroll lists' card always just before the function keys', the pet's last
        private fun placed(pages: List<KeyShortcutPages.Page>) = pages.dropLast(1) + Scroll.page + pages.last() + Pet.page

        private fun keyless(page: KeyShortcutPages.Page): KeylessCard? = KEYLESS.firstOrNull { it.page === page }

        // ↶ and ⋮'s 全部恢复默认 have no View
        private const val BOARD = "view:keys/board/"
        private const val PRESETS = "view:keys/presets"
        private const val FLIP = "view:keys/flip"
        private const val MULTI = "view:keys/multi"

        override fun searchEntries(context: Context): List<PageEntry> =
            placed(KeyShortcutPages.all).map { PageEntry(context.getString(pageTitle(it)), BOARD + it.form) } +
                // its tab only while it is added: the result says so where it is not
                PageEntry(context.getString(R.string.im_stroke), BOARD + KeyShortcutPages.LAYOUT + KeyNames.STROKE, im = InputMethodCatalog.STROKE) +
                KEYLESS.flatMap { it.entries(context) } + listOf(
                PageEntry(context.getString(R.string.swipe_presets), PRESETS),
                PageEntry(context.getString(R.string.swipe_flip_all), FLIP),
                PageEntry(context.getString(R.string.swipe_multi_select), MULTI),
                PageEntry(context.getString(R.string.undo), "view:keys/undo", where = R.string.search_where_undo),
                PageEntry(context.getString(R.string.reset_all), "view:keys/reset_all", where = R.string.search_where_menu),
            )

        // 多选's bar exists only while keys are being chosen
        override val notSearched = setOf(
            R.string.select_all, R.string.swipe_flip, R.string.swipe_set_first, R.string.swipe_set_empty, R.string.swipe_reset, R.string.done,
        )

        private const val STATE_PAGE = "page"
        private const val STATE_SELECTING = "selecting"
        private const val STATE_SELECTED = "selected"

        @VisibleForTesting
        internal fun forgetUndo() {
            undo = null
        }

        internal const val OtherKeyWidth = 44

        internal fun pageTitle(page: KeyShortcutPages.Page) = when (page.form) {
            KeyShortcutPreset.FULL -> R.string.shortcut_page_full
            KeyShortcutPreset.NINE -> R.string.shortcut_page_nine
            KeyShortcutPreset.GROUPED14 -> R.string.shortcut_page_g14
            KeyShortcutPreset.GROUPED18 -> R.string.shortcut_page_g18
            KeyShortcutPreset.ZHUYIN_NINE -> R.string.shortcut_page_zy9
            KeyShortcutPreset.ZHUYIN_FULL -> R.string.shortcut_page_zyfull
            KeyShortcutPreset.NUMBER -> R.string.shortcut_page_number
            KeyShortcuts.FUNCTION -> R.string.shortcut_page_function
            else -> KEYLESS.firstOrNull { it.page.form == page.form }?.title ?: error("no title for the shortcut page ${page.form}")
        }

        internal const val KEY_CARD_PAD_DP = 12
        private const val FUNCTION_MIN_DP = 64

        private val FUNCTION_COLUMNS = listOf(4, 3)

        private const val OPAQUE = 255
        private const val DIMMED = 97

        // a later ask with this key supersedes earlier ones
        private const val ASK_PAGE = "page"
        private const val ASK_EDITOR = "editor"

        private const val NOTE_DELAY_MS = 300L

        internal val FunctionLabels = mapOf(
            "space" to R.string.fn_key_space, "backspace" to R.string.fn_key_backspace, "return" to R.string.fn_key_return,
            "shift" to R.string.fn_key_shift, "comma" to R.string.fn_key_comma, "period" to R.string.fn_key_period,
            "symbols" to R.string.fn_key_symbols, "numbers" to R.string.fn_key_numbers, "lang" to R.string.fn_key_lang,
            "retype" to R.string.fn_key_retype, "zero" to R.string.fn_key_zero, "separator" to R.string.fn_key_separator,
        )
    }
}

private fun wayName(ctx: Context, way: SwipeWay): String = ctx.getString(
    when (way) {
        SwipeWay.Up -> R.string.swipe_up
        SwipeWay.Down -> R.string.swipe_down
        SwipeWay.Left -> R.string.swipe_left
        SwipeWay.Right -> R.string.swipe_right
    },
)

/** The ways a key's dialog has cards for: a character key's left and right while switched on, though 滑行输入 takes them. */
private fun shownWays(slotKey: String): List<SwipeWay> = with(AppPrefs.getInstance().keyboard) {
    listOf(SwipeWay.Up, SwipeWay.Down) + if (!sideways(slotKey)) emptyList() else
        listOfNotNull(SwipeWay.Left.takeIf { swipeLeft.getValue() }, SwipeWay.Right.takeIf { swipeRight.getValue() })
}

private fun wayTitle(ctx: Context, way: SwipeWay): String =
    wayName(ctx, way).let { if (swipeWays().on(way)) it else ctx.getString(R.string.slot_card_off, it) }

private fun section(ctx: Context, slots: SwipeSlots, slotKey: String, way: SwipeWay, presses: Boolean): SwipeSlotSection {
    // a side switched on yet off: 滑行输入 takes it
    val offNote = if (way.vertical) R.string.slot_card_off_note else R.string.swipe_sides_glide
    return SwipeSlotSection(ctx, !swipeWays().on(way), slots.resolve(slotKey, way), offNote, presses)
}

// 只从没有下滑命令的键起笔: a command or text on a key's swipe down, left or right keeps strokes off it (Rust has_stroke_command)
private fun startsNoStroke(way: SwipeWay, slot: SwipeSlot): Boolean {
    val keyboard = AppPrefs.getInstance().keyboard
    return way != SwipeWay.Up && keyboard.strokePlainKeys.getValue() && keyboard.keyDrawing.getValue() == KeyDrawing.StrokeFilter &&
        swipeWays().on(way) && slot != SwipeSlot.First && slot != SwipeSlot.Empty
}

// a key typing a character, no function key (nor the comma or stop): Rust swipe_editor::sideways
private fun sideways(slotKey: String) = SwipeSlots.typesAChar(slotKey) && !SwipeSlots.isFunction(slotKey)

private fun plainNoted(ctx: Context, fate: String?, plain: Boolean) =
    listOfNotNull(fate, ctx.getString(R.string.stroke_plain_keys_note).takeIf { plain }).joinToString("\n").ifEmpty { null }

/** A card of no keys: its own view, glyph, badge and search rows, no 多选; each new one a row of the fragment's KEYLESS. */
private abstract class KeylessCard(val page: KeyShortcutPages.Page, val row: String, @StringRes val title: Int, val glyphRows: Int) {
    abstract fun badge(card: ChoiceCard)
    abstract fun entries(ctx: Context): List<PageEntry>
    abstract fun edited(): Int
    abstract fun resetAll()
    abstract fun view(f: PopupOverridesFragment, ctx: Context): View
}

/** 按键字符和快捷键's 滑动列 card, a row a category, and each one's editor; [changed] redraws the page. */
private class ScrollListsCard(
    private val convertible: Set<String>,
    private val changed: () -> Unit,
    private val show: (AlertDialog.Builder) -> AlertDialog,
) {

    fun view(ctx: Context): View {
        val lists = load()
        val box = ctx.verticalLayout {
            val pad = ctx.dp(PopupOverridesFragment.KEY_CARD_PAD_DP)
            setPadding(pad, pad, pad, pad)
            add(TextView(ctx).apply {
                setText(R.string.scroll_lists)
                textSize = 14f
                setTextColor(ctx.styledColor(android.R.attr.colorPrimary))
            }, lParams(matchParent))
            add(text(ctx, ctx.getString(R.string.scroll_lists_hint), body = true), lParams(matchParent) { topMargin = ctx.dp(4) })
            if (lists.newer) add(text(ctx, ctx.getString(R.string.scroll_list_newer), body = true), lParams(matchParent) { topMargin = ctx.dp(8) })
            ScrollDefaults.IDS.forEach { id -> add(scrollRow(ctx, lists, id), lParams(matchParent) { topMargin = ctx.dp(6) }) }
        }
        return settingsCard(ctx).apply { addView(box) }
    }

    /** 「数字键盘　+ - * / % ,」: its name and first few, outlined where changed. */
    private fun scrollRow(ctx: Context, store: ScrollListStore, id: String): View {
        val name = ctx.getString(nameOf(id))
        val items = store[id]
        return ctx.horizontalLayout {
            tag = ROW + id
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = ctx.dp(ROW_DP)
            setPadding(ctx.dp(8), 0, ctx.dp(8), 0)
            if (store.isSet(id)) {
                background = GradientDrawable().apply {
                    cornerRadius = ctx.dp(8).toFloat()
                    setStroke(ctx.dp(1), ctx.styledColor(android.R.attr.colorPrimary))
                }
            }
            foreground = ctx.obtainStyledAttributes(intArrayOf(android.R.attr.selectableItemBackground)).run { getDrawable(0).also { recycle() } }
            add(text(ctx, name, body = true).apply {
                setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurface))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, lParams(ctx.dp(ROW_NAME_DP), wrapContent))
            items.take(ROW_ITEMS).forEach { item ->
                val width = if (item is ScrollItem.Text) wrapContent else ctx.dp(ROW_ITEM_DP)
                add(scrollItemView(ctx, item), lParams(width, ctx.dp(ROW_ITEM_DP)) { marginEnd = ctx.dp(4) })
            }
            contentDescription = (listOf(name) + items.take(ROW_ITEMS).map { said(ctx, it) }).joinToString(", ")
            ViewCompat.setStateDescription(this, ctx.getString(R.string.edited_x, name).takeIf { store.isSet(id) })
            setOnClickListener { edit(ctx, id) }
        }
    }

    private fun said(ctx: Context, item: ScrollItem): String = when (item) {
        is ScrollItem.Text -> item.text
        is ScrollItem.Variables -> "${item.text} · ${ctx.getString(R.string.text_mark_variables)}"
        is ScrollItem.Command -> KeyCommand.ofKey(item.key)?.let { ctx.getString(KeyShortcutLooks.of(it).label) } ?: item.key
    }

    private fun scrollItemView(ctx: Context, item: ScrollItem): View {
        val command = (item as? ScrollItem.Command)?.let { KeyCommand.ofKey(it.key) }
        return if (command != null) {
            commandIcon(ctx, command)
        } else {
            text(ctx, said(ctx, item), body = true).apply {
                gravity = Gravity.CENTER
                // a fixed cell broke `.com` inside the word, the line after cut off: as wide as it is, `…` only at the row's end
                minWidth = ctx.dp(ROW_ITEM_DP)
                setSingleLine()
                ellipsize = TextUtils.TruncateAt.END
                setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurface))
            }
        }.apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
    }

    /** One category's items: added, deleted, dragged, 不转中文标点 on the nine keys' two; none left is no list (恢复默认 is). */
    fun edit(ctx: Context, id: String) {
        val lists = load()
        val name = ctx.getString(nameOf(id))
        if (lists.newer) {
            show(AlertDialog.Builder(ctx).setTitle(name).setMessage(R.string.scroll_list_newer).setPositiveButton(android.R.string.ok, null))
            return
        }
        val (items, marks) = ScrollListStore.editing(lists[id])
        val editor = RustListEditor.scroll(items, marks, ScrollListStore.MAX_ITEMS)
        val field = EditText(ctx).apply {
            hint = ctx.getString(PopupItemMarks.addHint(ctx))
            inputType = InputType.TYPE_CLASS_TEXT
            imeOptions = EditorInfo.IME_ACTION_DONE
            isSingleLine = true
        }
        var dialog: AlertDialog? = null
        // what is typed is added at OK, so it alone makes a list to keep
        fun okEnabled() = editor.items.isNotEmpty() || field.text.isNotBlank()
        field.doAfterTextChanged { dialog?.getButton(AlertDialog.BUTTON_POSITIVE)?.isEnabled = okEnabled() }
        var addTyped: () -> Boolean = { true }
        val cards = EditorCards(
            ctx, press = true, hint = ctx.getString(R.string.scroll_list_editor_hint), ways = emptyList(), sections = emptyList(),
            first = { null }, pressSummary = { ctx.getString(R.string.scroll_list_summary, editor.items.size) }, pressTitle = ctx.getString(R.string.scroll_lists),
        )
        val list = ScrollEditing(ScrollListStore.keepsAsIs(id)) { add -> chooseCommand(ctx, add) }
        cards.fill(chars(ctx, editor, field, R.string.scroll_list_keep_one, convertible, {
            cards.changed()
            dialog?.getButton(AlertDialog.BUTTON_POSITIVE)?.isEnabled = okEnabled()
        }, { addTyped = it }, list))
        cards.changed()
        val builder = AlertDialog.Builder(ctx)
            .setTitle(name)
            .setView(cards.layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
        if (lists.isSet(id)) builder.setNeutralButton(R.string.scroll_list_reset) { _, _ -> save(load().without(listOf(id))); changed() }
        val shown = show(builder).apply { setCanceledOnTouchOutside(false); window?.let(::aboveTheKeyboard) }
        dialog = shown
        shown.getButton(AlertDialog.BUTTON_POSITIVE).isEnabled = okEnabled()
        shown.onPositiveButtonClick onClick@{
            if (!addTyped()) return@onClick false.also { cards.showError(way = null) }
            if (editor.items.isEmpty()) return@onClick false
            save(load().with(id, ScrollListStore.edited(editor.items, editor.marks)))
            changed()
            true
        }
    }

    private fun chooseCommand(ctx: Context, add: (KeyCommand) -> Unit) {
        CommandPicker(RustCommandGroups.of(scroll = true), chosen = null, choice = false, pick = add)
            .show(AlertDialog.Builder(ctx).setTitle(R.string.scroll_list_add_command), show)
    }

    companion object {
        fun load(): ScrollListStore = ScrollListStore.parse(AppPrefs.getInstance().internal.scrollLists.getValue())

        /** Nothing written where [value] is a later version's: [ScrollListStore.with] and the rest leave it as it is. */
        fun save(value: ScrollListStore) {
            if (!value.newer) AppPrefs.getInstance().internal.scrollLists.setValue(value.serialize())
        }

        /** The categories set. */
        fun edited(): Int = load().let { s -> ScrollDefaults.IDS.count(s::isSet) }

        fun badge(card: ChoiceCard) {
            card.edited = edited()
            card.editedSaid = R.string.scroll_lists_card_edited
        }

        fun resetAll() {
            save(load().without(ScrollDefaults.IDS))
        }

        /** SettingsRoute.ScrollList's category: opened from the keyboard's long press menu. */
        fun opened(nav: NavController): String? {
            val entry = nav.currentBackStackEntry?.takeIf { it.destination.hasRoute<SettingsRoute.ScrollList>() } ?: return null
            return entry.toRoute<SettingsRoute.ScrollList>().id.takeIf { ScrollDefaults.of(it) != null }
        }

        /** 「滑动列 · 网址」 and the rest, for the settings' search. */
        fun entries(ctx: Context): List<PageEntry> =
            // two names, not one format: the index tells titles apart by their strings
            ScrollDefaults.IDS.map { PageEntry(listOf(R.string.scroll_lists, nameOf(it)).joinToString(" · ", transform = ctx::getString), ROW + it) }

        const val FORM = "scroll"

        /** The card has no keys, so it is no page of KeyShortcutPages. */
        val PAGE = KeyShortcutPages.Page(FORM, emptyList())

        const val ROW = "view:keys/scroll/"
        const val GLYPH_ROWS = 4
        private const val ROW_DP = 48
        private const val ROW_NAME_DP = 88
        private const val ROW_ITEM_DP = 28
        private const val ROW_ITEMS = 6

        fun nameOf(id: String) = when (id) {
            ScrollDefaults.NINE -> R.string.scroll_list_nine
            ScrollDefaults.NINE_ENGLISH -> R.string.scroll_list_nine_english
            ScrollDefaults.NUMBER -> R.string.scroll_list_number
            ScrollDefaults.URL -> R.string.scroll_list_url
            ScrollDefaults.EMAIL -> R.string.scroll_list_email
            else -> error("no name for the scroll list $id")
        }
    }
}

/** A key code within longer text is text, kept. */
internal fun keyCodeIn(text: String): String? = PopupOverrides.tokens(text).firstOrNull(PopupOverrides::rejects)

/** The first item longer than one may be; with 使用变量 the whole field is one, shown cut to its own most. */
internal fun tooLongIn(text: String, mark: ItemMark?): String? =
    if (mark == ItemMark.Variables) null else PopupOverrides.tokens(text).firstOrNull { KeyLists.clip(it) != it }

/** Private-use code points (双拼's 18 keys) are shown as U+F8C1: most fonts draw them blank. */
internal fun shownCode(code: String): String = code.codePointAt(0).let {
    if (Character.getType(it) == Character.PRIVATE_USE.toInt()) "U+%04X".format(it) else code
}

private fun text(ctx: Context, s: String, body: Boolean) = TextView(ctx).apply {
    text = s
    textSize = if (body) 14f else 12f
    setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurfaceVariant))
}

private fun otherParams(ctx: Context) = FlexboxLayout.LayoutParams(ctx.dp(PopupOverridesFragment.OtherKeyWidth), ctx.dp(KeyCaps.HEIGHT_DP)).apply {
    setMargins(0, 0, ctx.dp(6), ctx.dp(6))
}

private class Action(@StringRes val text: Int, val enabled: () -> Boolean, val run: () -> Unit)

/** A scroll list's editor: no first, items dragged, commands drawn and added; 使用变量, and 不转中文标点 only where [asIs]. */
private class ScrollEditing(asIs: Boolean, private val chooseCommand: ((KeyCommand) -> Unit) -> Unit) {
    val offered = listOfNotNull(ItemMark.Variables, ItemMark.AsIs.takeIf { asIs })
    val full = R.string.scroll_list_full

    fun addCommandButton(ctx: Context, actions: FlexboxLayout, editor: RustListEditor, field: EditText, render: () -> Unit) {
        val button = PopupItemMarks.textButton(ctx, R.string.scroll_list_add_command).apply {
            setOnClickListener {
                chooseCommand { command ->
                    if (!editor.add(ScrollListStore.editorItem(ScrollItem.Command(command.key)))) field.error = ctx.getString(full, editor.max)
                    render()
                }
            }
        }
        with(actions) { add(button, FlexboxLayout.LayoutParams(wrapContent, wrapContent)) }
    }

    /** A command drawn as its icon; held, any item is dragged. */
    fun key(ctx: Context, editor: RustListEditor, i: Int, tag: String?, moved: () -> Unit): View {
        val item = editor.items[i]
        val command = ScrollListStore.commandIn(item)?.let(KeyCommand::ofKey)
        val key = KeyCaps.key(ctx, if (command != null) "" else item, "", marked = false, dimmed = false, selected = i == editor.selected, tag = tag)
        if (command != null) {
            key.addView(commandIcon(ctx, command).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO },
                FrameLayout.LayoutParams(ctx.dp(ICON_DP), ctx.dp(ICON_DP), Gravity.CENTER))
            key.contentDescription = ctx.getString(KeyShortcutLooks.of(command).label)
        }
        draggable(key, i, editor, moved)
        return key
    }
}

/** The command's icon in the settings' colour, its name said. */
private fun commandIcon(ctx: Context, command: KeyCommand) = ImageView(ctx).apply {
    val look = KeyShortcutLooks.of(command)
    setImageDrawable(ContextCompat.getDrawable(ctx, look.icon)?.mutate()?.apply { setTint(ctx.styledColor(MaterialR.attr.colorOnSurface)) })
    scaleType = ImageView.ScaleType.FIT_CENTER
    contentDescription = ctx.getString(look.label)
}

/**
 * A tap only selects; buttons act on it (a moving tap or a × beside it surprised). Buttons always there, so nothing moves.
 * [menu]: a long press's items as they pop up (the item's mark in words, a drag refused, a change); a [scroll] list's, and a
 * long press's with no key to draw it over, in their own order.
 */
@Suppress("LongParameterList")
private fun chars(
    ctx: Context,
    editor: RustListEditor,
    field: EditText,
    @StringRes emptyText: Int,
    punctuationKeys: Set<String>,
    onChange: () -> Unit,
    adder: (() -> Boolean) -> Unit,
    scroll: ScrollEditing? = null,
    presses: Boolean = false,
    menu: ((tag: (String) -> String?, refused: () -> Unit, changed: () -> Unit) -> MenuStage)? = null,
): List<Pair<View, Int>> {
    val keys = FlexboxLayout(ctx).apply { flexWrap = FlexWrap.WRAP }
    val empty = text(ctx, ctx.getString(emptyText), body = true)
    val actions = FlexboxLayout(ctx).apply { flexWrap = FlexWrap.WRAP }
    lateinit var render: () -> Unit
    // one read from elsewhere can still be taken off
    val offered = scroll?.offered ?: ItemMark.entries.filter { it != ItemMark.Press || presses || ItemMark.Press in editor.marks.values }
    lateinit var marks: PopupItemMarks
    val stage = menu?.invoke({ marks.tag(it) }, { marks.refused() }) { render() }?.takeIf { it.drawn }
    marks = PopupItemMarks(ctx, editor, field, punctuationKeys, offered, menu = stage != null) { render() }
    val full = scroll?.full ?: R.string.long_press_full
    val buttons = listOfNotNull(
        Action(R.string.long_press_make_first, { editor.canMakeFirst }, editor::makeFirst).takeIf { scroll == null },
        Action(R.string.long_press_move_left, { editor.canMoveLeft }, editor::moveLeft),
        Action(R.string.long_press_move_right, { editor.canMoveRight }, editor::moveRight),
        Action(R.string.delete, { editor.canDelete }, editor::delete),
    ).map { action ->
        val button = PopupItemMarks.textButton(ctx, action.text).apply {
            setOnClickListener { action.run(); render() }
        }
        with(actions) { add(button, FlexboxLayout.LayoutParams(wrapContent, wrapContent)) }
        button to action.enabled
    }
    marks.addTo(actions)
    scroll?.addCommandButton(ctx, actions, editor, field) { render() }
    render = {
        stage?.render()
        keys.removeAllViews()
        if (stage == null) editor.items.forEachIndexed { i, item ->
            val moved = { keys.post { render() }; Unit }
            val key = scroll?.key(ctx, editor, i, marks.tag(item), moved) ?: plainKey(ctx, editor, i, marks.tag(item), moved)
            key.setOnClickListener { editor.tap(i); render() }
            keys.add(key, otherParams(ctx))
        }
        empty.isVisible = editor.items.isEmpty()
        buttons.forEach { (button, enabled) -> button.isEnabled = enabled() }
        marks.render()
        onChange()
    }
    // false where the field holds a key code or what was typed did not all fit
    fun addTyped(): Boolean {
        if (rejected(ctx, field, marks.adding)) return false
        val fit = editor.add(field.text.toString(), marks.adding, punctuationKeys)
        field.text = null
        if (!fit) {
            field.error = ctx.getString(full, editor.max)
            field.requestFocus()
        }
        render()
        return fit
    }
    adder(::addTyped)
    // on error the keyboard stays up
    field.setOnEditorActionListener { v, _, _ ->
        if (addTyped()) {
            v.clearFocus()
            ctx.getSystemService(InputMethodManager::class.java)?.hideSoftInputFromWindow(v.windowToken, 0)
        }
        true
    }
    val addRow = ctx.horizontalLayout {
        gravity = Gravity.CENTER_VERTICAL
        add(field, lParams(0, wrapContent) { weight = 1f })
        add(MaterialButton(ctx, null, androidx.appcompat.R.attr.borderlessButtonStyle).apply {
            setText(R.string.add)
            setOnClickListener { addTyped() }
        }, lParams())
    }
    render()
    val rule = View(ctx).apply {
        setBackgroundColor(ctx.styledColor(MaterialR.attr.colorOutlineVariant))
        layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ctx.dp(1))
    }
    return listOf((stage ?: keys) to 4, empty to 0, marks.line to 4, actions to 0, rule to 4, addRow to 4) + marks.underField()
}

/** An item in its list's own order, the first framed. */
private fun plainKey(ctx: Context, editor: RustListEditor, i: Int, tag: String?, moved: () -> Unit): View = editor.items[i].let { item ->
    KeyCaps.key(ctx, item, "", marked = item == editor.first, dimmed = false, selected = i == editor.selected, tag = tag).also { draggable(it, i, editor, moved) }
}

/** Held, it is carried to the item it is let go on (left and right stay for a screen reader). */
private fun draggable(key: View, i: Int, editor: RustListEditor, moved: () -> Unit) {
    key.setOnLongClickListener { v -> v.startDragAndDrop(ClipData.newPlainText("", ""), View.DragShadowBuilder(v), i, 0) }
    key.setOnDragListener { _, e ->
        if (e.action == DragEvent.ACTION_DROP) {
            (e.localState as? Int)?.let { from -> editor.dropOn(from, i) }
            // not while the drag is still being dispatched to these views
            moved()
        }
        true
    }
}

private const val ICON_DP = 24

/** A key code is never kept (a key typing it would read as that key), nor an item over [KeyLists.MAX_ITEM]: said, not silently dropped or cut. */
private fun rejected(ctx: Context, field: EditText, mark: ItemMark?): Boolean {
    val text = field.text.toString()
    val code = keyCodeIn(text)
    field.error = when {
        code != null -> ctx.getString(R.string.popup_overrides_code_rejected, shownCode(code))
        tooLongIn(text, mark) != null -> ctx.getString(R.string.popup_overrides_too_long, KeyLists.MAX_ITEM)
        else -> return false
    }
    field.requestFocus()
    return true
}

/** From API 30 a floating window is not resized for the IME, so it takes the screen height and fits content above it. */
private fun aboveTheKeyboard(window: Window) {
    @Suppress("DEPRECATION")
    window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
    val content = window.findViewById<View>(android.R.id.content)
    var up: Boolean? = null
    ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { v, insets ->
        val ime = insets.isVisible(WindowInsetsCompat.Type.ime())
        val below = if (ime) insets.getInsets(WindowInsetsCompat.Type.ime()).bottom else 0
        content.updatePadding(bottom = below)
        if (ime != up) {
            up = ime
            window.setLayout(window.attributes.width, if (ime) ViewGroup.LayoutParams.MATCH_PARENT else ViewGroup.LayoutParams.WRAP_CONTENT)
        }
        ViewCompat.onApplyWindowInsets(v, insets)
    }
}

private class EditorCards(
    ctx: Context,
    press: Boolean,
    hint: String?,
    ways: List<String>,
    private val sections: List<SwipeSlotSection>,
    private val first: () -> String?,
    private val pressSummary: () -> String,
    pressTitle: String = ctx.getString(R.string.long_press_card),
) {
    private val pressCard = if (press) FoldCard(ctx, pressTitle, hint) else null
    private val wayCards = ways.map { FoldCard(ctx, it) }
    private val cards = listOfNotNull(pressCard) + wayCards

    val layout = AccordionLayout(ctx, cards).apply {
        val pad = ctx.dp(16)
        setPadding(pad, ctx.dp(8), pad, ctx.dp(8))
        clipToPadding = false
    }

    init {
        sections.forEachIndexed { i, section ->
            section.onChange = { wayCards[i].summarize(section) }
            wayCards[i].content.addView(section.view)
        }
    }

    fun fill(views: List<Pair<View, Int>>) {
        val content = pressCard?.content ?: return
        views.forEach { (view, top) ->
            content.addView(view, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, view.layoutParams?.height ?: LinearLayout.LayoutParams.WRAP_CONTENT).apply {
                topMargin = content.context.dp(top)
            })
        }
    }

    fun changed() {
        pressCard?.summary(pressSummary())
        sections.forEachIndexed { i, section ->
            section.firstChar = first()
            wayCards[i].summarize(section)
        }
    }

    /** [way] 0 is 上滑; null is the long press card. */
    fun showError(way: Int?) = layout.showError(if (way == null) 0 else cards.indexOf(wayCards[way]))

    fun FoldCard.summarize(section: SwipeSlotSection) =
        summary(section.summary(), section.summaryIcon?.let { ContextCompat.getDrawable(view.context, it)?.mutate() })
}

/** What a backup restores of `key_swipes` and `key_lists` (the settings schema's LONG_TEXT_MAX, in bytes), as the shared page's `too_long`. */
internal const val KEY_TEXT_MAX = 131_072

/** Grown past [KEY_TEXT_MAX]: a key's 确定 is refused, the dialog left open. */
internal fun tooLong(was: String, next: String): Boolean {
    val size = next.toByteArray().size
    return size > KEY_TEXT_MAX && size > was.toByteArray().size
}

private fun askedKey(nav: NavController): SettingsRoute.KeyList? =
    nav.currentBackStackEntry?.takeIf { it.destination.hasRoute<SettingsRoute.KeyList>() }?.toRoute()

private fun bar(ctx: Context, buttons: List<View>) = FlexboxLayout(ctx).apply {
    flexWrap = FlexWrap.WRAP
    buttons.forEach { add(it, FlexboxLayout.LayoutParams(wrapContent, wrapContent).apply { marginEnd = ctx.dp(8) }) }
}

private data class PageKey(val name: String, val slotKey: String, val label: String)

private data class LongPress(val id: KeyId, val board: String)

// an app-tab name edits the app's key on the app's board; a name only layouts share uses its layout's board
private fun longPressOf(page: KeyShortcutPages.Page, key: KeyShortcutPages.Key, name: String, sharedTab: KeyShortcutPages.Page?): LongPress? = when {
    page.form != KeyShortcuts.FUNCTION ->
        LongPress(KeyId.of(name), page.layout?.takeIf { sharedTab == null || sharedTab.layout != null } ?: KeyCaps.defaultBoard(name))
    KeyDefaults.function(key.label) != null -> LongPress(KeyId.function(key.label), KeyCaps.defaultBoard(key.label))
    else -> null
}

private fun resolverOf(ctx: Context, longPress: LongPress) =
    KeyCaps.resolver(ctx, longPress.board) ?: null.also { Timber.w("no layout %s for the long press editor", longPress.board) }

/** The key on the card tapped: a shared one's list may be another board's, its place is this one's. */
private data class Placed(val name: String, val board: String, val title: String)

// e.g. 首选 @ · 共 12 个, 长按不弹出字符, 只读
private fun longPressSummary(ctx: Context, editor: RustListEditor?): String = when {
    editor == null -> ctx.getString(R.string.long_press_card_read_only)
    editor.items.isEmpty() -> ctx.getString(R.string.long_press_card_summary_none)
    // the count is what large text or a narrow screen has no room for
    editor.first != null && PopupItemMarks.cramped(ctx) -> ctx.getString(R.string.long_press_card_summary_short, editor.first)
    editor.first != null -> ctx.getString(R.string.long_press_card_summary, editor.first, editor.items.size)
    // a long press let go at once types it all the same; 长按首选 does nothing
    PopupItemMarks.cramped(ctx) -> ctx.getString(R.string.long_press_no_first, editor.under.orEmpty())
    else -> ctx.getString(R.string.long_press_card_summary_no_first, editor.under.orEmpty(), editor.items.size)
}
