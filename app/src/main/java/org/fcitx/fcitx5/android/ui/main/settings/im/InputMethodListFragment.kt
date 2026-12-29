/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.view.View
import com.google.android.material.materialswitch.MaterialSwitch
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.daemon.launchOnReady
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.ui.common.DynamicListUi
import org.fcitx.fcitx5.android.ui.common.OnItemChangedListener
import org.fcitx.fcitx5.android.ui.main.MainViewModel.ButtonMode
import org.fcitx.fcitx5.android.ui.main.addEditDeleteMenu
import org.fcitx.fcitx5.android.ui.main.settings.ProgressFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchAnchors
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent

class InputMethodListFragment : ProgressFragment(), OnItemChangedListener<InputMethodEntry>, SearchAnchors {

    private fun updateIMState() {
        if (!isInitialized) return
        val asked = ui.entries.toList()
        fcitx.launchOnReady { f ->
            // an undo puts back beside those kept meanwhile
            f.setEnabledIme(asked.map { it.uniqueName }.distinct().toTypedArray())
            val kept = f.enabledIme().toList()
            // every one deleted: the host keeps 拼音 and English
            if (kept.map { it.uniqueName } != asked.map { it.uniqueName }) withContext(Dispatchers.Main) {
                if (ui.entries == asked) ui.showAll(kept)
            }
        }
    }

    private lateinit var ui: BaseDynamicListUi<InputMethodEntry>

    override suspend fun initialize(): View {
        val available = fcitx.runOnReady { availableIme().toSet() }
        val initialEnabled = fcitx.runOnReady { enabledIme().toList() }
        ui = requireContext().DynamicListUi(
            mode = BaseDynamicListUi.Mode.ChooseOne(
                { InputMethodCatalog.addOrder(available - entries.toSet()) { it.uniqueName }.toTypedArray() },
                { InputMethodNames.about(requireContext(), it.uniqueName) },
            ),
            initialEntries = initialEnabled,
            enableOrder = true,
            initSettingsButton = { entry ->
                setOnClickListener {
                    navigateWithAnim(
                        SettingsRoute.InputMethodConfig(InputMethodNames.of(requireContext(), entry), entry.uniqueName),
                    )
                }
            },
            show = { InputMethodNames.of(requireContext(), it) }
        )
        ui.addOnItemChangedListener(this@InputMethodListFragment)
        ui.setViewModel(viewModel)
        viewModel.toolbarButton.value =
            if (ui.entries.isNotEmpty()) ButtonMode.EDIT else ButtonMode.NONE
        addEditDeleteMenu(viewModel.toolbarButton, ui)
        return requireContext().verticalLayout {
            add(head(), lParams(matchParent, wrapContent))
            add(ui.root, lParams(matchParent, 0) { weight = 1f })
        }
    }

    /** The quick switch's row, then what the order is for. */
    private fun head(): View {
        val ctx = requireContext()
        val prefs = AppPrefs.getInstance().internal
        val pad = ctx.dp(16)
        // a reference to a colour list in the app's theme, which splitties' styledColor refuses
        val secondary = ctx.obtainStyledAttributes(intArrayOf(android.R.attr.textColorSecondary)).run { getColorStateList(0).also { recycle() } }
        return ctx.verticalLayout {
            setPadding(pad, ctx.dp(8), pad, ctx.dp(8))
            add(MaterialSwitch(ctx).apply {
                setText(R.string.quick_switch_input_methods)
                tag = QUICK_SWITCH
                isChecked = prefs.quickSwitchInputMethods.getValue()
                setOnCheckedChangeListener { _, on -> prefs.quickSwitchInputMethods.setValue(on) }
            }, lParams(matchParent, wrapContent))
            add(textView {
                setText(R.string.quick_switch_input_methods_summary)
                setTextAppearance(android.R.style.TextAppearance_Material_Body1)
                setTextColor(secondary)
            }, lParams(matchParent, wrapContent))
            add(textView {
                setText(R.string.input_methods_order)
                setTextAppearance(android.R.style.TextAppearance_Material_Body1)
                setTextColor(secondary)
                setPadding(0, ctx.dp(12), 0, 0)
            }, lParams(matchParent, wrapContent))
        }
    }

    override fun reveal(id: String, found: (View) -> Unit) {
        view?.findViewWithTag<View>(id)?.let(found)
    }

    companion object {
        /** The switch's tag, for tests and search. */
        const val QUICK_SWITCH = SearchHighlight.VIEW + "InputMethodList/quick_switch"
    }

    override fun onStop() {
        if (::ui.isInitialized) {
            ui.exitMultiSelect()
        }
        super.onStop()
    }

    override fun onDestroy() {
        if (::ui.isInitialized) {
            ui.removeItemChangedListener()
        }
        super.onDestroy()
    }

    override fun onItemSwapped(fromIdx: Int, toIdx: Int, item: InputMethodEntry) {
        updateIMState()
    }

    override fun onItemAdded(idx: Int, item: InputMethodEntry) {
        updateIMState()
    }

    override fun onItemRemoved(idx: Int, item: InputMethodEntry) {
        updateIMState()
    }

    override fun onItemRemovedBatch(indexed: List<Pair<Int, InputMethodEntry>>) {
        batchRemove(indexed)
    }

    override fun onItemUpdated(idx: Int, old: InputMethodEntry, new: InputMethodEntry) {
        updateIMState()
    }
}