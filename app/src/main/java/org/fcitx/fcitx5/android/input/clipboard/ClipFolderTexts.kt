/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.content.Context
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager.Favorited

/** What is said of an entry put into 收藏's [folder], "" for none. */
internal fun Context.saidOf(came: Favorited, folder: String): String = when (came) {
    Favorited.Added -> if (folder.isEmpty()) getString(R.string.clipboard_favorited) else getString(R.string.clipboard_favorited_to, folder)
    Favorited.AddedSensitive ->
        if (folder.isEmpty()) getString(R.string.clipboard_favorited_sensitive) else getString(R.string.clipboard_favorited_to_sensitive, folder)
    Favorited.Already -> getString(R.string.clipboard_already_favorite)
    Favorited.Moved -> getString(R.string.clipboard_moved_to, folder)
    Favorited.Out -> getString(R.string.clipboard_moved_out)
    Favorited.Gone -> getString(R.string.clipboard_entry_gone)
    Favorited.NoFolder -> getString(R.string.clip_folder_gone)
}
