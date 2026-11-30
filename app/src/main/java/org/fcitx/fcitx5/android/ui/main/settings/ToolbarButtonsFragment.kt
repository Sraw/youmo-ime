/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.os.Bundle
import android.text.style.RelativeSizeSpan
import android.view.LayoutInflater
import android.view.Menu
import android.view.MenuInflater
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import androidx.annotation.VisibleForTesting
import androidx.core.text.buildSpannedString
import androidx.core.text.inSpans
import androidx.core.view.MenuProvider
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Item
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.ui.common.DynamicListUi
import org.fcitx.fcitx5.android.ui.common.OnItemChangedListener
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage

/** Dragged to order, checked to show; the divider parts the toolbar's from those always at the bar's right. */
class ToolbarButtonsFragment : Fragment(), OnItemChangedListener<Item> {

    private val pref get() = AppPrefs.getInstance().internal.toolbarButtons

    private lateinit var ui: BaseDynamicListUi<Item>

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        ui = ctx.DynamicListUi(
            mode = BaseDynamicListUi.Mode.Immutable(),
            initialEntries = ToolbarConfig.parse(pref.getValue()).items,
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
            // its name alone does not say it is English's
            describeRow = { item ->
                if ((item as? Item.Button)?.button != ToolbarButton.WordHint) null
                else buildSpannedString {
                    append(getString(ToolbarButtonLooks.of(ToolbarButton.WordHint).label))
                    append("\n")
                    inSpans(RelativeSizeSpan(SUMMARY_SIZE)) { append(getString(R.string.toolbar_word_hint_summary)) }
                }
            },
            show = {
                when (it) {
                    Item.Divider -> getString(R.string.toolbar_divider)
                    is Item.Button -> getString(ToolbarButtonLooks.of(it.button).label)
                }
            }
        )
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
        return ui.root
    }

    @VisibleForTesting
    internal fun reset() {
        pref.setValue("")
        ui.removeItems(0, ui.entries.size)
        ui.addItems(ToolbarConfig.DEFAULT.items)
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

    private fun save() {
        pref.setValue(ToolbarConfig(ui.entries).serialize())
    }

    override fun onItemSwapped(fromIdx: Int, toIdx: Int, item: Item) = save()

    override fun onItemUpdated(idx: Int, old: Item, new: Item) = save()

    companion object : SearchablePage {
        private const val SUMMARY_SIZE = 0.8f

        // ⋮'s items: no View to point at, said where they are
        override fun searchEntries(context: Context) = listOf(
            PageEntry(context.getString(R.string.toolbar_reset), "view:toolbar/reset", where = R.string.search_where_menu),
        )
    }
}
