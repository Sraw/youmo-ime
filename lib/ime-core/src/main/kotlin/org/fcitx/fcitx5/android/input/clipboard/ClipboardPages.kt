/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

/** The clipboard panel's two pages: what was copied, and the copies the user keeps. */
enum class ClipboardPage { Recent, Favorites }

enum class ClipboardShows {
    List,

    /** Nothing to list: [FavoritesEmpty] says why on the favourites' page. */
    Empty,

    /** History off: the recent page asks for it on. */
    EnableListening
}

enum class FavoritesEmpty { LongPressARecent, TurnOnHistory, LimitIsZero }

enum class ClipboardAction { Favorite, Unfavorite, MoveFirst, Split, Edit, SaveQuickPhrase, Share, Delete }

/** What is said of a favourite no longer one. */
enum class Unfavorited { Dropped, Moved, Merged }

object ClipboardPages {

    /** In TalkBack's actions menu without the long press. */
    val A11Y_ACTIONS = setOf(ClipboardAction.Favorite, ClipboardAction.Unfavorite, ClipboardAction.MoveFirst)

    /**
     * [remembered] unless something was copied since the panel was left ([copiesAtLeave] counts copies taken; both
     * restart at 0 with the process), when the copy is wanted under the finger. Back from 切词: the page it left.
     */
    fun opening(remembered: ClipboardPage, copiesAtLeave: Long, copies: Long, listening: Boolean, backFrom: ClipboardPage? = null): ClipboardPage = when {
        backFrom != null -> backFrom
        listening && copies > copiesAtLeave -> ClipboardPage.Recent
        else -> remembered
    }

    // the favourites stay usable with history off: they are not history
    fun shows(page: ClipboardPage, listening: Boolean, empty: Boolean): ClipboardShows = when {
        page == ClipboardPage.Recent && !listening -> ClipboardShows.EnableListening
        empty -> ClipboardShows.Empty
        else -> ClipboardShows.List
    }

    // the way to a favourite is a long press in 最近: say how when that page cannot hold one
    fun favoritesEmpty(listening: Boolean, limit: Int): FavoritesEmpty = when {
        !listening -> FavoritesEmpty.TurnOnHistory
        limit == 0 -> FavoritesEmpty.LimitIsZero
        else -> FavoritesEmpty.LongPressARecent
    }

    /** Locked, a paste leaves the panel open for the next; else [returnAfterPaste] says. */
    fun returnsAfterPaste(locked: Boolean, returnAfterPaste: Boolean): Boolean = returnAfterPaste && !locked

    /** With 粘贴后回到键盘 off a paste stays anyway: no lock to offer. */
    fun showsLock(returnAfterPaste: Boolean): Boolean = returnAfterPaste

    /**
     * What a search looks through: the page it was opened on first; 最近 only while the history is on, as its page shows;
     * each [text] once. None [masked]: dots found by letters would give away what they hide.
     */
    fun <T> searched(page: ClipboardPage, listening: Boolean, recent: List<T>, favorites: List<T>, masked: (T) -> Boolean, text: (T) -> String): List<T> {
        val shownRecent = if (listening) recent else emptyList()
        val all = if (page == ClipboardPage.Favorites) favorites + shownRecent else shownRecent + favorites
        return all.filterNot(masked).distinctBy(text)
    }

    /** [moved] to 最近, or there already; [dropped] where 最近 would hide it: the history off or its limit 0. */
    fun unfavorited(dropped: Boolean, moved: Boolean): Unfavorited = when {
        dropped -> Unfavorited.Dropped
        moved -> Unfavorited.Moved
        else -> Unfavorited.Merged
    }

    /**
     * An entry's long-press menu. [masked]: shown as dots, its pieces would show it; [sensitive]: never quick input,
     * offered on every keyboard. A favourite goes by 取消收藏, not 删除.
     */
    fun actions(page: ClipboardPage, sensitive: Boolean, masked: Boolean, first: Boolean): List<ClipboardAction> = buildList {
        when (page) {
            ClipboardPage.Recent -> add(ClipboardAction.Favorite)
            ClipboardPage.Favorites -> {
                add(ClipboardAction.Unfavorite)
                if (!first) add(ClipboardAction.MoveFirst)
            }
        }
        if (!masked) add(ClipboardAction.Split)
        add(ClipboardAction.Edit)
        if (!sensitive) add(ClipboardAction.SaveQuickPhrase)
        add(ClipboardAction.Share)
        if (page == ClipboardPage.Recent) add(ClipboardAction.Delete)
    }
}
