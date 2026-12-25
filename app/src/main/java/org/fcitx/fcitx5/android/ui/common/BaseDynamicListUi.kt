/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import android.annotation.SuppressLint
import android.content.Context
import android.view.View
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.ImageButton
import androidx.activity.OnBackPressedDispatcher
import androidx.appcompat.app.AlertDialog
import androidx.coordinatorlayout.widget.CoordinatorLayout
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.doOnAttach
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import androidx.core.widget.addTextChangedListener
import androidx.recyclerview.widget.ConcatAdapter
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.behavior.HideViewOnScrollBehavior
import com.google.android.material.floatingactionbutton.FloatingActionButton
import com.google.android.material.snackbar.Snackbar
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.utils.onPositiveButtonClick
import org.fcitx.fcitx5.android.utils.str
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.resources.drawable
import splitties.views.backgroundColor
import splitties.views.bottomPadding
import splitties.views.dsl.constraintlayout.bottomOfParent
import splitties.views.dsl.constraintlayout.constraintLayout
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.leftOfParent
import splitties.views.dsl.constraintlayout.rightOfParent
import splitties.views.dsl.constraintlayout.topOfParent
import splitties.views.dsl.coordinatorlayout.coordinatorLayout
import splitties.views.dsl.coordinatorlayout.defaultLParams
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.editText
import splitties.views.dsl.core.margin
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.view
import splitties.views.dsl.core.wrapContent
import splitties.views.dsl.recyclerview.recyclerView
import splitties.views.gravityEndBottom
import splitties.views.imageDrawable
import splitties.views.recyclerview.verticalLayoutManager
import kotlin.math.min

abstract class BaseDynamicListUi<T>(
    override val ctx: Context,
    private val mode: Mode<T>,
    initialEntries: List<T>,
    enableOrder: Boolean = false,
    initCheckBox: (CheckBox.(T) -> Unit) = { visibility = View.GONE },
    initSettingsButton: (ImageButton.(T) -> Unit) = { visibility = View.GONE },
) : Ui,
    DynamicListAdapter<T>(
        initialEntries,
        enableAddAndDelete = mode !is Mode.Immutable,
        enableOrder,
        initCheckBox,
        initEditButton = {},
        initSettingsButton
    ) {

    protected var shouldShowFab = false

    protected val fab = view(::FloatingActionButton) {
        // no manual tint: the Material 3 FAB tints its icon with colorOnPrimaryContainer
        imageDrawable = drawable(R.drawable.ic_baseline_plus_24)
        // icon-only, so without this it is invisible to screen readers and to UI automation
        contentDescription = ctx.getString(R.string.a11y_add_item)
    }

    sealed class Mode<T> {
        /** [about]: a line under each candidate's name in the dialog, what it is. */
        data class ChooseOne<T>(
            val candidatesSource: BaseDynamicListUi<T>.() -> Array<T>,
            val about: (T) -> CharSequence? = { null },
        ) : Mode<T>()

        data class FreeAdd<T>(
            val hint: String,
            val converter: (String) -> T,
            val validator: (String) -> Boolean = { it.isNotBlank() }
        ) : Mode<T>()

        class Immutable<T> : Mode<T>()

        class Custom<T> : Mode<T>()
    }

    var enableUndo = true

    // to prevent undo undo
    private var suspendUndo = false

    private var snackbar: Snackbar? = null

    /** Replaces 已添加 N 个项目 on the bar while a batch [addItems] with a message adds. */
    private var addedMessage: String? = null

    init {
        initEditButton = when (mode) {
            is Mode.ChooseOne -> { _ -> visibility = View.GONE }
            is Mode.FreeAdd -> { entry ->
                visibility = View.VISIBLE
                setOnClickListener {
                    showEditDialog(ctx.getString(R.string.edit), entry) {
                        if (it != entry) updateItem(indexItem(entry), it)
                    }
                }
            }
            is Mode.Immutable -> { _ -> visibility = View.GONE }
            is Mode.Custom -> { _ -> visibility = View.GONE }
        }
        addOnItemChangedListener(object : OnItemChangedListener<T> {
            override fun onItemAdded(idx: Int, item: T) {
                updateFAB()
                showSnackbar(ctx.getString(R.string.added_x, showEntry(item))) {
                    removeItem(idx)
                }
            }

            override fun onItemRemoved(idx: Int, item: T) {
                updateFAB()
                showSnackbar(ctx.getString(R.string.removed_x, showEntry(item))) {
                    addItem(idx, item)
                }
            }

            override fun onItemUpdated(idx: Int, old: T, new: T) {
                updateFAB()
                if (mode is Mode.Immutable) return
                showSnackbar(ctx.getString(R.string.edited_x, showEntry(new))) {
                    updateItem(idx, old)
                }
            }

            override fun onItemRemovedBatch(indexed: List<Pair<Int, T>>) {
                updateFAB()
                showSnackbar(ctx.getString(R.string.removed_n_items, indexed.size)) {
                    val removed = indexed.sortedBy { it.first }
                    // a batch's undo is one insertion again, not thousands each drawn and told
                    val tail = removedTail(entries.size, removed)
                    if (tail != null) {
                        addItems(tail)
                    } else {
                        removed.forEach { addItem(it.first, it.second) }
                    }
                }
            }

            override fun onItemAddedBatch(indexed: List<Pair<Int, T>>) {
                updateFAB()
                val message = addedMessage
                showSnackbar(message ?: ctx.getString(R.string.added_n_items, indexed.size), long = message != null) {
                    removeItems(indexed.first().first, indexed.size)
                }
            }
        })
    }

    /** The undo bar says [message] (an import's count): a separate toast under the bar went unseen. */
    fun addItems(items: List<T>, message: String) {
        addedMessage = message
        try {
            addItems(items)
        } finally {
            addedMessage = null
        }
    }

    /** The user's change of the whole list, an import: [changed] told of it and of its undo, the bar says [message]. */
    fun changeAll(items: List<T>, message: String, changed: () -> Unit) {
        val before = entries.toList()
        showAll(items)
        changed()
        showSnackbar(message, long = true) {
            showAll(before)
            changed()
        }
    }

    // an undo of a list no longer shown would take away what came since
    override fun showAll(items: List<T>) {
        super.showAll(items)
        snackbar?.dismiss()
    }

    // its undo goes by where the rows were
    override fun moveItem(fromIdx: Int, toIdx: Int) {
        super.moveItem(fromIdx, toIdx)
        snackbar?.dismiss()
    }

    /** [long]: a sentence or two, given time and lines to be read. */
    private fun showSnackbar(text: String, long: Boolean = false, action: () -> Unit) {
        if (suspendUndo) return
        val snackbar = Snackbar.make(root, text, if (long) Snackbar.LENGTH_LONG else Snackbar.LENGTH_SHORT)
        if (long) snackbar.setTextMaxLines(LONG_TEXT_LINES)
        if (enableUndo) {
            snackbar.setAction(R.string.undo) {
                suspendUndo = true
                action.invoke()
                suspendUndo = false
            }
        }
        snackbar.show()
        this.snackbar = snackbar
    }

    open fun updateFAB() {
        when (mode) {
            is Mode.ChooseOne -> {
                val candidatesSource = mode.candidatesSource(this)
                if (candidatesSource.isEmpty()) {
                    shouldShowFab = false
                    fab.hide()
                } else {
                    shouldShowFab = true
                    fab.show()
                    fab.setOnClickListener {
                        val items = candidatesSource.map { TwoLineItem(showEntry(it), mode.about(it)) }
                        AlertDialog.Builder(ctx)
                            .setTitle(R.string.add)
                            .showTwoLineItems(items) { addItem(item = candidatesSource[it]) }
                    }
                }
            }
            is Mode.FreeAdd -> {
                shouldShowFab = true
                fab.show()
                fab.setOnClickListener {
                    showEditDialog(ctx.getString(R.string.add)) { addItem(item = it) }
                }
            }
            is Mode.Immutable -> {
                shouldShowFab = false
                fab.hide()
            }
            is Mode.Custom -> {
            }
        }
    }

    override fun enterMultiSelect(onBackPressedDispatcher: OnBackPressedDispatcher) {
        if (shouldShowFab) {
            fab.hide()
        }
        super.enterMultiSelect(onBackPressedDispatcher)
    }

    override fun exitMultiSelect() {
        if (shouldShowFab) {
            fab.show()
        }
        super.exitMultiSelect()
    }

    open fun showEditDialog(
        title: String,
        entry: T? = null,
        block: (T) -> Unit
    ) {
        if (mode !is Mode.FreeAdd) return
        val editText = editText {
            hint = mode.hint
            if (entry != null) {
                setText(showEntry(entry))
            }
            addTextChangedListener { error = null }
        }
        val layout = constraintLayout {
            add(editText, lParams {
                height = wrapContent
                width = matchParent
                topOfParent()
                bottomOfParent()
                leftOfParent(dp(20))
                rightOfParent(dp(20))
            })
        }
        AlertDialog.Builder(ctx)
            .setTitle(title)
            .setView(layout)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(android.R.string.cancel, null)
            .show()
            .onPositiveButtonClick {
                val str = editText.str
                if (mode.validator(str)) {
                    editText.error = null
                    block(mode.converter(str))
                    true
                } else {
                    editText.error = ctx.getString(R.string.invalid_value)
                    false
                }
            }
        editText.requestFocus()
    }

    protected val recyclerView = recyclerView {
        adapter = this@BaseDynamicListUi
        layoutManager = verticalLayoutManager()
        clipToPadding = false
    }

    /** [view] as the list's first row, so it scrolls away: fixed above, it left a landscape page no row at all. */
    fun setHeader(view: View) {
        view.layoutParams = RecyclerView.LayoutParams(view.matchParent, view.wrapContent)
        recyclerView.adapter = ConcatAdapter(HeaderAdapter(view), this)
    }

    fun addTouchCallback(
        touchCallback: DynamicListTouchCallback<T> = DynamicListTouchCallback(ctx, this)
    ) {
        itemTouchHelper = ItemTouchHelper(touchCallback).also {
            it.attachToRecyclerView(recyclerView)
        }
    }

    private fun updateViewMargin(insets: WindowInsetsCompat? = null) {
        val windowInsets = (insets ?: ViewCompat.getRootWindowInsets(root)) ?: return
        val navBars = windowInsets.getInsets(WindowInsetsCompat.Type.navigationBars())
        fab.updateLayoutParams<ViewGroup.MarginLayoutParams> {
            bottomMargin = navBars.bottom + ctx.dp(16)
        }
        recyclerView.bottomPadding = navBars.bottom
    }

    override val root = coordinatorLayout {
        backgroundColor = styledColor(android.R.attr.colorBackground)
        add(recyclerView, defaultLParams {
            height = matchParent
            width = matchParent
        })
        add(fab, defaultLParams {
            gravity = gravityEndBottom
            margin = dp(16)
            behavior = object : HideViewOnScrollBehavior<FloatingActionButton>(EDGE_BOTTOM) {
                /** The `translationY` FAB needs to be shown above the snackbar. */
                var scrollInOffset = 0f

                @SuppressLint("RestrictedApi")
                override fun layoutDependsOn(
                    parent: CoordinatorLayout,
                    child: FloatingActionButton,
                    dependency: View
                ): Boolean {
                    return dependency is Snackbar.SnackbarLayout
                }

                override fun onDependentViewChanged(
                    parent: CoordinatorLayout,
                    child: FloatingActionButton,
                    dependency: View
                ): Boolean {
                    // make sure FAB is above snackbar and doesn't go below bottom inset (eg. navbar)
                    scrollInOffset = min(0f, dependency.translationY - dependency.height)
                    // [^1]: snackbar is invisible when it attached to parent
                    // update FAB position only when snackbar is visible
                    if (isScrolledIn && dependency.isVisible) {
                        // cancel pending animation to prevent translationY got overridden
                        // eg. when a new snackbar cancels previous snackbar, the canceled one would start
                        // an animation (as onDependentViewRemoved below) to update translationY constantly
                        child.animate().cancel()
                        child.translationY = scrollInOffset
                        return true
                    }
                    return false
                }

                override fun onDependentViewRemoved(
                    parent: CoordinatorLayout,
                    child: FloatingActionButton,
                    dependency: View
                ) {
                    // if the user dismiss the snackbar manually while FAB is visible,
                    // move the FAB back to its normal position
                    if (isScrolledIn) {
                        child.animate().translationY(0f)
                    }
                }
            }.apply {
                addOnScrollStateChangedListener { view, _ ->
                    // overwrite FAB's position when scrolling in while snackbar is visible
                    if (isScrolledIn && scrollInOffset < 0f) {
                        // need to post because `HideViewOnScrollBehavior#slideIn` starts animation
                        // after notifying all onScrollStateChangedListeners
                        ContextCompat.getMainExecutor(ctx).execute {
                            view.clearAnimation()
                            view.animate().translationY(scrollInOffset)
                        }
                    }
                }
            }
        })
        doOnAttach { updateViewMargin() }
        ViewCompat.setOnApplyWindowInsetsListener(this) { _, windowInsets ->
            updateViewMargin(windowInsets)
            windowInsets
        }
        updateFAB()
    }

}

private class HeaderAdapter(private val view: View) : RecyclerView.Adapter<RecyclerView.ViewHolder>() {
    override fun getItemCount() = 1

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): RecyclerView.ViewHolder {
        // a second holder of the one view: the first may still have it
        (view.parent as? ViewGroup)?.removeView(view)
        return object : RecyclerView.ViewHolder(view) {}
    }

    override fun onBindViewHolder(holder: RecyclerView.ViewHolder, position: Int) = Unit
}

/** Non-null only when [removed] were the tail of a list now [size] long (a batch add's undo): one insertion back. */
internal fun <T> removedTail(size: Int, removed: List<Pair<Int, T>>): List<T>? =
    if (removed.firstOrNull()?.first == size && removed.last().first - size == removed.lastIndex) removed.map { it.second } else null

private const val LONG_TEXT_LINES = 4
