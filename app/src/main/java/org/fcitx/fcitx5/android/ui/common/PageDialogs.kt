/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import androidx.appcompat.app.AlertDialog
import androidx.fragment.app.Fragment

/**
 * The dialogs [page] shows, taken down with its view: a plain one outlives it, and answered then crashes or stays over the
 * next page.
 */
class PageDialogs(private val page: Fragment) {
    private val shown = mutableListOf<AlertDialog>()

    fun own(dialog: AlertDialog) {
        shown.removeAll { !it.isShowing }
        // shown by what was still loading as the page went
        if (page.view == null) dialog.dismiss() else shown += dialog
    }

    /** In `onDestroyView`. */
    fun dismiss() {
        shown.toList().forEach { it.dismiss() }
        shown.clear()
    }
}
