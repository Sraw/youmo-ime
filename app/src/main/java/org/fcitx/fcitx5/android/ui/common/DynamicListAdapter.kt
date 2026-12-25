/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import android.annotation.SuppressLint
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.ImageButton
import androidx.activity.OnBackPressedCallback
import androidx.activity.OnBackPressedDispatcher
import androidx.annotation.CallSuper
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.MainViewModel.ButtonMode

private val moves = listOf(Triple(R.id.move_row_up, -1, R.string.long_press_move_up), Triple(R.id.move_row_down, 1, R.string.long_press_move_down))

abstract class DynamicListAdapter<T>(
    initialEntries: List<T>,
    val enableAddAndDelete: Boolean = true,
    val enableOrder: Boolean = false,
    val initCheckBox: (CheckBox.(T) -> Unit) = { visibility = View.GONE },
    var initEditButton: (ImageButton.(T) -> Unit) = { visibility = View.GONE },
    var initSettingsButton: (ImageButton.(T) -> Unit) = { visibility = View.GONE }
) :
    RecyclerView.Adapter<DynamicListAdapter<T>.ViewHolder>() {

    private val _entries = initialEntries.toMutableList()

    val entries: List<T>
        get() = _entries

    var multiselect = false
        private set

    private val selected = mutableListOf<T>()

    private var listener: OnItemChangedListener<T>? = null

    // the drag under way: where its row was, and where it is
    private var dragged: Pair<Int, Int>? = null

    fun removeItemChangedListener() {
        listener = null
    }

    fun addOnItemChangedListener(x: OnItemChangedListener<T>) {
        listener = listener?.let { OnItemChangedListener.merge(it, x) } ?: x
    }

    protected var itemTouchHelper: ItemTouchHelper? = null

    private var onBackPressedCallback: OnBackPressedCallback? = null

    abstract fun showEntry(x: T): String

    private var mainViewModel: MainViewModel? = null

    fun setViewModel(model: MainViewModel) {
        mainViewModel = model
    }

    inner class ViewHolder(entryUi: DynamicListEntryUi) : RecyclerView.ViewHolder(entryUi.root) {
        val multiselectCheckBox = entryUi.multiselectCheckBox
        val handleImage = entryUi.handleImage
        val checkBox = entryUi.checkBox
        val nameText = entryUi.nameText
        val editButton = entryUi.editButton
        val settingsButton = entryUi.settingsButton

        init {
            // the handle is for a finger: a screen reader moves the row by its actions
            ViewCompat.setAccessibilityDelegate(nameText, object : AccessibilityDelegateCompat() {
                override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
                    super.onInitializeAccessibilityNodeInfo(host, info)
                    for ((action, by, label) in moves) {
                        if (place(by) != null) info.addAction(AccessibilityNodeInfoCompat.AccessibilityActionCompat(action, host.context.getString(label)))
                    }
                }

                override fun performAccessibilityAction(host: View, action: Int, args: Bundle?): Boolean {
                    val by = moves.firstOrNull { it.first == action }?.second ?: return super.performAccessibilityAction(host, action, args)
                    moveItem(bindingAdapterPosition, place(by) ?: return false)
                    dropped()
                    return true
                }
            })
        }

        // where [by] rows on is, null where the row cannot go there
        private fun place(by: Int): Int? = (bindingAdapterPosition + by).takeIf {
            enableOrder && !multiselect && bindingAdapterPosition != RecyclerView.NO_POSITION && it in entries.indices
        }
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): ViewHolder =
        ViewHolder(DynamicListEntryUi(parent.context))

    override fun onBindViewHolder(holder: ViewHolder, position: Int) {
        val item = entries[position]
        with(holder) {
            handleImage.setOnLongClickListener {
                if (!multiselect)
                    itemTouchHelper
                        ?.startDrag(this)
                        ?.run { true }
                        ?: false
                else false
            }
            val shown = showEntry(item)
            nameText.text = shown
            // several rows' boxes and buttons sound alike without their row's name
            checkBox.contentDescription = shown
            multiselectCheckBox.contentDescription = shown
            editButton.contentDescription = editButton.context.getString(R.string.a11y_edit_x, shown)
            settingsButton.contentDescription = settingsButton.context.getString(R.string.a11y_settings_of_x, shown)

            if (multiselect) {
                handleImage.visibility = View.GONE
                multiselectCheckBox.visibility = View.VISIBLE
                checkBox.visibility = View.GONE
                settingsButton.visibility = View.GONE
                editButton.visibility = View.GONE
            } else {
                handleImage.visibility = if (enableOrder) View.VISIBLE else View.GONE
                multiselectCheckBox.visibility = View.GONE
                checkBox.visibility = View.VISIBLE
                settingsButton.visibility = View.VISIBLE
                editButton.visibility = View.VISIBLE
                initCheckBox(checkBox, item)
                initSettingsButton(settingsButton, item)
                initEditButton(editButton, item)
            }

            multiselectCheckBox.isChecked = item in selected

            if (enableAddAndDelete) {
                multiselectCheckBox.setOnCheckedChangeListener { _, isChecked ->
                    select(item, isChecked)
                }
                nameText.setOnLongClickListener {
                    itemTouchHelper?.startDrag(holder)
                    true
                }
                nameText.setOnClickListener {
                    multiselectCheckBox.toggle()
                }
            } else {
                multiselectCheckBox.isEnabled = false
                multiselectCheckBox.setOnCheckedChangeListener(null)
                nameText.setOnClickListener(null)
            }
        }
    }

    override fun onViewRecycled(holder: DynamicListAdapter<T>.ViewHolder) {
        // reset view state and remove listeners once recycled
        holder.apply {
            multiselectCheckBox.setOnCheckedChangeListener(null)
            multiselectCheckBox.isEnabled = true
            multiselectCheckBox.isChecked = false
            checkBox.setOnCheckedChangeListener(null)
            checkBox.isEnabled = true
            checkBox.isChecked = false
            nameText.setOnClickListener(null)
            settingsButton.setOnClickListener(null)
            editButton.setOnClickListener(null)
        }
    }

    private fun select(item: T, shouldSelect: Boolean) {
        if (!enableAddAndDelete || !multiselect)
            return
        if (shouldSelect) {
            if (selected.indexOf(item) == -1) selected.add(item)
        } else {
            selected.remove(item)
        }
    }

    @SuppressLint("NotifyDataSetChanged")
    @CallSuper
    open fun enterMultiSelect(onBackPressedDispatcher: OnBackPressedDispatcher) {
        mainViewModel?.let {
            if (multiselect)
                return
            onBackPressedCallback = object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    exitMultiSelect()
                }
            }
            onBackPressedDispatcher.addCallback(onBackPressedCallback!!)
            it.toolbarButton.value = ButtonMode.DELETE
            multiselect = true
            notifyDataSetChanged()
        }
    }


    internal fun deleteSelected() {
        if (!multiselect || selected.isEmpty())
            return
        val indexed = selected.mapNotNull { entry ->
            indexItem(entry).takeIf { it != -1 }?.let { it to entry }
        }.sortedByDescending { it.first }
        indexed.forEach { (index, _) ->
            _entries.removeAt(index)
            notifyItemRemoved(index)
        }
        listener?.onItemRemovedBatch(indexed)
    }

    @SuppressLint("NotifyDataSetChanged")
    @CallSuper
    open fun exitMultiSelect() {
        mainViewModel?.let {
            if (!multiselect)
                return
            onBackPressedCallback?.remove()
            multiselect = false
            selected.clear()
            notifyDataSetChanged()
            it.toolbarButton.value = if (entries.isNotEmpty()) ButtonMode.EDIT else ButtonMode.NONE
        }
    }

    override fun getItemCount(): Int = entries.size

    @CallSuper
    open fun addItem(idx: Int = _entries.size, item: T) {
        _entries.add(idx, item)
        notifyItemInserted(idx)
        listener?.onItemAdded(idx, item)
        mainViewModel?.toolbarButton?.value = ButtonMode.EDIT
    }

    /** One insertion: thousands one by one hold the main thread. Undoable as a batch; a page showing its file uses [showAll]. */
    fun addItems(items: List<T>) {
        if (items.isEmpty()) return
        val start = _entries.size
        _entries.addAll(items)
        notifyItemRangeInserted(start, items.size)
        listener?.onItemAddedBatch(items.mapIndexed { i, item -> start + i to item })
        mainViewModel?.toolbarButton?.value = ButtonMode.EDIT
    }

    /** Not the user's change, so the listener is not told (nothing to save or undo). */
    open fun showAll(items: List<T>) {
        dragged = null
        _entries.clear()
        _entries.addAll(items)
        // a list read anew: any row may have changed
        notifyDataSetChanged()
        mainViewModel?.toolbarButton?.value = if (entries.isEmpty()) ButtonMode.NONE else ButtonMode.EDIT
    }

    /** The undo of [addItems]. */
    fun removeItems(start: Int, count: Int) {
        if (count == 0) return
        val range = _entries.subList(start, start + count)
        // highest index first, as deleteSelected passes them
        val indexed = range.mapIndexed { i, item -> start + i to item }.asReversed()
        range.clear()
        notifyItemRangeRemoved(start, count)
        listener?.onItemRemovedBatch(indexed)
        if (entries.isEmpty())
            mainViewModel?.toolbarButton?.value = ButtonMode.NONE
    }

    @CallSuper
    open fun removeItem(idx: Int): T {
        val item = _entries.removeAt(idx)
        notifyItemRemoved(idx)
        listener?.onItemRemoved(idx, item)
        if (entries.isEmpty())
            mainViewModel?.toolbarButton?.value = ButtonMode.NONE
        return item
    }

    /** A drag's step, the rows between closing up; the listener is told once, as the row is let go ([dropped]). */
    @CallSuper
    open fun moveItem(fromIdx: Int, toIdx: Int) {
        if (fromIdx == toIdx) return
        _entries.add(toIdx, _entries.removeAt(fromIdx))
        notifyItemMoved(fromIdx, toIdx)
        dragged = (dragged?.first ?: fromIdx) to toIdx
    }

    fun dropped() {
        val (from, to) = dragged ?: return
        dragged = null
        if (from != to && to in _entries.indices) listener?.onItemSwapped(from, to, _entries[to])
    }

    @CallSuper
    open fun updateItem(idx: Int, item: T) {
        val old = _entries[idx]
        _entries[idx] = item
        notifyItemChanged(idx)
        listener?.onItemUpdated(idx, old, item)
    }

    fun indexItem(item: T): Int = _entries.indexOf(item)
}
