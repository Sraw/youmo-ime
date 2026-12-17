/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.widget.TextView
import androidx.preference.PreferenceScreen
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Shelf

/**
 * What Google Play's build (src/play) adds where the text pack is asked for: its download told on the gate, the voice
 * packs' page on the 资源包 page. Read only behind `BuildConfig.PLAY`, so other builds compile the calls away.
 */
object PlayHooks {
    /** The gate's title and hint, for the text pack in [PackStatus]. */
    @Volatile
    var gate: ((PackStatus, TextView, TextView) -> Unit)? = null

    @Volatile
    var packsPage: ((PreferenceScreen) -> Unit)? = null

    /** [PackStore]'s: reads the head of Play's copy; its replaced packs Play's build deletes itself when the import could not. */
    @Volatile
    var shelf: Shelf? = null
}
