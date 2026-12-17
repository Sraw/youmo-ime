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
