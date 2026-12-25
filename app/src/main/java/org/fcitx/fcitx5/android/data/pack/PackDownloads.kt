/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import androidx.annotation.StringRes
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.utils.Const

/** Where the browser gets a resource pack, for the guide and the packs' page. None in Google Play's build. */
enum class PackDownloads(@param:StringRes val label: Int, val url: String) {
    GitHub(R.string.pack_download_github, Const.releasesUrl),
    Share123(R.string.pack_download_123, Const.packsShareUrl),
    ;

    companion object {
        fun offered(): List<PackDownloads> = if (BuildConfig.PLAY) emptyList() else entries
    }
}
