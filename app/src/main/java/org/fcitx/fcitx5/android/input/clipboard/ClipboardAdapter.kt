/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.view.View
import android.view.ViewGroup
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.core.view.ViewCompat
import androidx.paging.PagingDataAdapter
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustClipboardPages
import org.fcitx.fcitx5.android.input.IconMenu
import org.fcitx.fcitx5.android.input.OpenMenu
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import kotlin.math.min

abstract class ClipboardAdapter(
    private val theme: Theme,
    private val look: PanelLooks.Clipboard,
    private val entryRadius: Float,
    private val maskSensitive: Boolean,
    val page: ClipboardPage = ClipboardPage.Recent,
) : PagingDataAdapter<ClipboardEntry, ClipboardAdapter.ViewHolder>(diffCallback) {

    companion object {
        private const val PLACE_CHANGED = "place"

        @StringRes
        fun label(action: ClipboardAction) = when (action) {
            ClipboardAction.Favorite -> R.string.clipboard_favorite
            ClipboardAction.Unfavorite -> R.string.clipboard_unfavorite
            ClipboardAction.MoveFirst -> R.string.clipboard_move_first
            ClipboardAction.Split -> R.string.clipboard_split
            ClipboardAction.Edit -> R.string.edit
            ClipboardAction.SaveQuickPhrase -> R.string.clipboard_save_quick_phrase
            ClipboardAction.Share -> R.string.share
            ClipboardAction.Delete -> R.string.delete
            ClipboardAction.FavoriteTo -> R.string.clipboard_favorite_to
            ClipboardAction.MoveTo -> R.string.clipboard_move_to
        }

        private fun opensMenu(action: ClipboardAction) = action == ClipboardAction.FavoriteTo || action == ClipboardAction.MoveTo

        @DrawableRes
        private fun icon(action: ClipboardAction) = when (action) {
            ClipboardAction.Favorite -> R.drawable.ic_baseline_star_24
            ClipboardAction.Unfavorite -> R.drawable.ic_outline_star_border_24
            ClipboardAction.MoveFirst -> R.drawable.ic_baseline_arrow_upward_24
            ClipboardAction.Split -> R.drawable.ic_baseline_content_cut_24
            ClipboardAction.Edit -> R.drawable.ic_baseline_edit_24
            ClipboardAction.SaveQuickPhrase -> R.drawable.ic_quick_phrase
            ClipboardAction.Share -> R.drawable.ic_baseline_share_24
            ClipboardAction.Delete -> R.drawable.ic_baseline_delete_24
            ClipboardAction.FavoriteTo, ClipboardAction.MoveTo -> R.drawable.ic_outline_folder_24
        }

        private val diffCallback = object : DiffUtil.ItemCallback<ClipboardEntry>() {
            override fun areItemsTheSame(
                oldItem: ClipboardEntry,
                newItem: ClipboardEntry
            ): Boolean {
                return oldItem.id == newItem.id
            }

            override fun areContentsTheSame(
                oldItem: ClipboardEntry,
                newItem: ClipboardEntry
            ): Boolean {
                return oldItem == newItem
            }
        }
    }

    internal val menu = OpenMenu()

    init {
        // 移到最前 is offered by place, and a card moved down by another's coming first keeps its contents: bound again
        if (page == ClipboardPage.Favorites) {
            addOnPagesUpdatedListener { notifyItemRangeChanged(0, min(2, itemCount), PLACE_CHANGED) }
        }
    }

    class ViewHolder(val entryUi: ClipboardEntryUi) : RecyclerView.ViewHolder(entryUi.root) {
        // a recycled card's, taken off before this entry's go on
        val a11yActions = mutableListOf<Int>()
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): ViewHolder =
        ViewHolder(ClipboardEntryUi(parent.context, theme, look, entryRadius))

    private fun act(view: View, action: ClipboardAction, entry: ClipboardEntry, starred: ClipboardEntry?) = when (action) {
        ClipboardAction.Favorite -> onFavorite(entry.id)
        ClipboardAction.Unfavorite -> onUnfavorite((starred ?: entry).id)
        ClipboardAction.MoveFirst -> onMoveFirst(entry.id)
        ClipboardAction.Split -> onSplit(entry)
        ClipboardAction.Edit -> onEdit(entry.id)
        ClipboardAction.SaveQuickPhrase -> onSaveQuickPhrase(entry)
        ClipboardAction.Share -> onShare(entry)
        ClipboardAction.Delete -> onDelete(entry.id)
        ClipboardAction.FavoriteTo -> onFavoriteTo(view, entry.id)
        ClipboardAction.MoveTo -> onMoveTo(view, (starred ?: entry).id)
    }

    override fun onBindViewHolder(holder: ViewHolder, position: Int) {
        val root = holder.entryUi.root
        holder.a11yActions.forEach { ViewCompat.removeAccessibilityAction(root, it) }
        holder.a11yActions.clear()
        // a placeholder (a page not loaded yet) bound over a recycled card: its text and actions would be the card's last entry's
        val entry = getItem(position) ?: return run {
            holder.entryUi.setEntry("", masked = false)
            root.setOnClickListener(null)
            root.setOnLongClickListener(null)
        }
        holder.entryUi.setEntry(RustClipboardPages.excerpt(entry.text, masked(entry)), masked(entry))
        root.setOnClickListener {
            onPaste(entry)
        }
        holder.a11yActions += offerMenu(root, entry, first = isFirst(entry, position))
    }

    /** Of its page, whatever the filter shows. */
    protected open fun isFirst(entry: ClipboardEntry, position: Int) = position == 0

    private fun masked(entry: ClipboardEntry) = entry.sensitive && maskSensitive

    /**
     * [entry]'s menu by a long press of [view], a card or a search's result, and its actions for a screen reader, their ids given.
     * [starred]: the favourite of its text, which 取消收藏 and 移到分类 are for: one of 最近 may be gone by then.
     */
    fun offerMenu(view: View, entry: ClipboardEntry, first: Boolean, starred: ClipboardEntry? = null): List<Int> {
        val ctx = view.context
        val (actions, readOut) = RustClipboardPages.actions(page, entry.sensitive, masked(entry), first, starred != null)
        view.setOnLongClickListener {
            val rows = actions.map { IconMenu.Row(ctx.getString(label(it)) + if (opensMenu(it)) " ▸" else "", icon(it)) }
            menu.show(IconMenu(view, rows) { act(view, actions[it], entry, starred) })
            true
        }
        return readOut.map { action ->
            ViewCompat.addAccessibilityAction(view, ctx.getString(label(action))) { _, _ ->
                act(view, action, entry, starred)
                true
            }
        }
    }

    fun getEntryAt(position: Int) = getItem(position)


    abstract fun onPaste(entry: ClipboardEntry)

    abstract fun onFavorite(id: Int)

    /** 收藏到…, its folders to be offered at [view]. */
    abstract fun onFavoriteTo(view: View, id: Int)

    abstract fun onUnfavorite(id: Int)

    /** 移到分类, the favourite's. */
    abstract fun onMoveTo(view: View, id: Int)

    abstract fun onMoveFirst(id: Int)

    abstract fun onEdit(id: Int)

    abstract fun onSplit(entry: ClipboardEntry)

    abstract fun onShare(entry: ClipboardEntry)

    abstract fun onSaveQuickPhrase(entry: ClipboardEntry)

    abstract fun onDelete(id: Int)

}