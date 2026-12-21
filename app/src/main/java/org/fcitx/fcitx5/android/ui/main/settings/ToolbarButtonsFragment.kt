/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.os.Bundle
import android.text.style.RelativeSizeSpan
import android.text.style.StyleSpan
import android.view.LayoutInflater
import android.view.Menu
import android.view.MenuInflater
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.annotation.VisibleForTesting
import androidx.core.text.buildSpannedString
import androidx.core.text.inSpans
import androidx.core.view.MenuProvider
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import com.google.android.material.materialswitch.MaterialSwitch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Item
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Place
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.ui.common.DynamicListUi
import org.fcitx.fcitx5.android.ui.common.OnItemChangedListener
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchAnchors
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent
import splitties.views.padding

/**
 * The bar's three places under their headings: dragged between them and in order, ticked to show (an unticked one at
 * a side goes back to the expanded toolbar's unticked); the preview at the top is the bar at this width.
 */
class ToolbarButtonsFragment : Fragment(), OnItemChangedListener<Item>, SearchAnchors {

    private val prefs get() = AppPrefs.getInstance().internal

    private val pref get() = prefs.toolbarButtons

    private fun stored() = RustBarRules.toolbarConfig(pref.getValue()).items

    private lateinit var ui: BaseDynamicListUi<Item>

    private lateinit var preview: LinearLayout

    private lateinit var narrow: TextView

    private lateinit var expand: MaterialSwitch

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        ui = ctx.DynamicListUi(
            mode = BaseDynamicListUi.Mode.Immutable(),
            initialEntries = stored(),
            enableOrder = true,
            initCheckBox = { item ->
                setOnCheckedChangeListener(null)
                if (item is Item.Button) {
                    visibility = View.VISIBLE
                    isChecked = item.shown
                    setOnCheckedChangeListener { _, checked ->
                        ui.updateItem(ui.indexItem(item), item.copy(shown = checked))
                    }
                } else {
                    visibility = View.INVISIBLE
                }
            },
            describeRow = { item ->
                when {
                    item is Item.Section -> buildSpannedString {
                        inSpans(StyleSpan(Typeface.BOLD)) { append(getString(heading(item.place))) }
                    }
                    // its name alone does not say it is English's
                    (item as? Item.Button)?.button == ToolbarButton.WordHint -> buildSpannedString {
                        append(getString(ToolbarButtonLooks.of(ToolbarButton.WordHint).label))
                        append("\n")
                        inSpans(RelativeSizeSpan(SUMMARY_SIZE)) { append(getString(R.string.toolbar_word_hint_summary)) }
                    }
                    else -> null
                }
            },
            show = {
                when (it) {
                    is Item.Section -> getString(heading(it.place))
                    is Item.Button -> getString(ToolbarButtonLooks.of(it.button).label)
                }
            }
        )
        ui.removable = { it is Item.Button }
        ui.enableUndo = false
        ui.addOnItemChangedListener(this)
        requireActivity().addMenuProvider(object : MenuProvider {
            override fun onCreateMenu(menu: Menu, menuInflater: MenuInflater) {
                menu.add(R.string.toolbar_reset).setOnMenuItemClickListener {
                    reset()
                    true
                }
            }

            override fun onMenuItemSelected(menuItem: MenuItem) = false
        }, viewLifecycleOwner, Lifecycle.State.STARTED)
        ui.setHeader(header(ctx))
        showPreview()
        return ui.root
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        SearchHighlight.ready(this)
    }

    private fun header(ctx: Context) = ctx.verticalLayout {
        padding = dp(16)
        add(textView {
            setText(R.string.toolbar_preview)
            setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
        }, lParams(matchParent, wrapContent))
        preview = verticalLayout()
        add(preview, lParams(matchParent, wrapContent) { topMargin = dp(4) })
        narrow = textView {
            setText(R.string.toolbar_too_narrow)
            setTextColor(ctx.styledColor(android.R.attr.colorError))
            visibility = View.GONE
        }
        add(narrow, lParams(matchParent, wrapContent))
        expand = MaterialSwitch(ctx).apply {
            setText(R.string.toolbar_expand_button)
            isChecked = prefs.toolbarExpandButton.getValue()
            setOnCheckedChangeListener { _, on ->
                prefs.toolbarExpandButton.setValue(on)
                showPreview()
            }
        }
        add(expand, lParams(matchParent, wrapContent) { topMargin = dp(8) })
        add(textView {
            setText(R.string.toolbar_expand_button_summary)
            setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
        }, lParams(matchParent, wrapContent))
        add(textView {
            setText(R.string.toolbar_hint)
            setTextColor(ctx.styledColor(android.R.attr.textColorSecondary))
        }, lParams(matchParent, wrapContent) { topMargin = dp(8) })
    }

    // the bar folded, then open, at the screen's width: ⋯ where the toolbar has more than its slots
    private fun showPreview() {
        val ctx = context ?: return
        val stored = pref.getValue()
        val menu = prefs.toolbarExpandButton.getValue()
        val layout = RustBarRules.toolbar(stored, ToolbarConfig.Situation(true, true, true, true, fullWidth = true, punctuation = true, menuHidden = !menu))
        val row = resources.displayMetrics.widthPixels
        val slots = RustBarRules.slots(layout, row, ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx)))
        val cell = (row - ctx.dp(32)) / slots.count.coerceAtLeast(1)
        val folded = layout.left to layout.pinned
        val open = slots.toolbar
        preview.removeAllViews()
        listOf(emptyList(), open).forEach { middle ->
            preview.addView(ctx.horizontalLayout {
                // the bar's ⌄ turned, as its menu key draws it
                if (layout.menu) {
                    add(icon(ctx, BarIcons.menu(middle.isNotEmpty())).apply { rotation = if (middle.isEmpty()) -90f else 90f }, lParams(cell, ctx.dp(PREVIEW_DP)))
                }
                folded.first.forEach { add(icon(ctx, BarIcons.of(it)), lParams(cell, ctx.dp(PREVIEW_DP))) }
                middle.forEach { add(icon(ctx, BarIcons.of(it)), lParams(cell, ctx.dp(PREVIEW_DP))) }
                add(View(ctx), lParams(0, ctx.dp(PREVIEW_DP)) { weight = 1f })
                folded.second.forEach { add(icon(ctx, BarIcons.of(it)), lParams(cell, ctx.dp(PREVIEW_DP))) }
            }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        }
        narrow.visibility = if (RustBarRules.toolbarFits(stored, row, ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx)), layout.menu)) View.GONE else View.VISIBLE
    }

    private fun icon(ctx: Context, icon: BarIcons.Icon) = ImageView(ctx).apply {
        setImageResource(ToolbarButtonLooks.drawable(icon.fallback))
        imageTintList = ColorStateList.valueOf(ctx.styledColor(android.R.attr.textColorPrimary))
        scaleType = ImageView.ScaleType.CENTER_INSIDE
        padding = ctx.dp(PREVIEW_PAD_DP)
    }

    override fun reveal(id: String, found: (View) -> Unit) {
        if (id == EXPAND) found(expand)
    }

    private fun heading(place: Place) = when (place) {
        Place.Left -> R.string.toolbar_section_left
        Place.Toolbar -> R.string.toolbar_section_toolbar
        Place.Right -> R.string.toolbar_section_right
    }

    @VisibleForTesting
    internal fun reset() {
        pref.setValue("")
        ui.showAll(RustBarRules.toolbarConfig("").items)
        showPreview()
    }

    // a button may have been pinned on the keyboard meanwhile
    override fun onStart() {
        super.onStart()
        val now = stored()
        if (now == ui.entries) return
        ui.showAll(now)
        showPreview()
    }

    // shown before the first unlock too: copied there as the page is left
    override fun onStop() {
        AppPrefs.getInstance().syncToDeviceEncryptedStorage()
        super.onStop()
    }

    override fun onDestroyView() {
        ui.removeItemChangedListener()
        super.onDestroyView()
    }

    // [changed] is the stored list with the one change, never the page's own: in a split screen the keyboard pins beside
    // it. An unticked one at a side is moved down to the toolbar's: the list as saved
    private fun save(changed: List<Item>) {
        pref.setValue(RustBarRules.toolbarStored(ToolbarConfig(changed), pref.getValue()))
        showPreview()
        val now = stored()
        if (now != ui.entries) ui.showAll(now)
    }

    override fun onItemSwapped(fromIdx: Int, toIdx: Int, item: Item) = save(dropped(stored(), ui.entries, toIdx))

    override fun onItemUpdated(idx: Int, old: Item, new: Item) =
        save(stored().map { if (it is Item.Button && new is Item.Button && isSame(it, new)) it.copy(shown = new.shown) else it })

    companion object : SearchablePage {
        private const val SUMMARY_SIZE = 0.8f
        private const val PREVIEW_DP = 40
        private const val PREVIEW_PAD_DP = 8
        private const val EXPAND = "view:toolbar/expand"

        private fun isSame(a: Item, b: Item) = a == b || a is Item.Button && b is Item.Button && a.button == b.button

        private fun headingOf(items: List<Item>, item: Item) = items.takeWhile { !isSame(it, item) }.lastOrNull { it is Item.Section }

        /** [stored] with the row let go at [to] of [shown] under the nearest row above it there that is still in that place. */
        private fun dropped(stored: List<Item>, shown: List<Item>, to: Int): List<Item> {
            val row = stored.firstOrNull { isSame(it, shown[to]) } ?: return stored
            val rest = stored - row
            val heading = headingOf(shown, shown[to])
            val above = shown.take(to).lastOrNull { it == heading || headingOf(rest, it) == heading }
            val at = if (above == null) 0 else rest.indexOfFirst { isSame(it, above) } + 1
            return rest.take(at) + row + rest.drop(at)
        }

        // ⋮'s items: no View to point at, said where they are
        override fun searchEntries(context: Context) = listOf(
            PageEntry(context.getString(R.string.toolbar_reset), "view:toolbar/reset", where = R.string.search_where_menu),
            PageEntry(context.getString(R.string.toolbar_expand_button), EXPAND),
        )
    }
}
