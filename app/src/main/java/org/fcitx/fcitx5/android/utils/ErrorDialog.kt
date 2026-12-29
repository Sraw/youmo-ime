/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2024 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.utils

import android.content.Context
import androidx.annotation.StringRes
import androidx.appcompat.app.AlertDialog
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R

/** Given back for the page that shows it to dismiss as it goes. */
suspend fun Context.importErrorDialog(message: String): AlertDialog =
    withContext(Dispatchers.Main.immediate) {
        AlertDialog.Builder(this@importErrorDialog)
            .setTitle(R.string.import_error)
            .setMessage(message)
            .setPositiveButton(android.R.string.ok, null)
            .setIconAttribute(android.R.attr.alertDialogIcon)
            .show()
    }

suspend fun Context.importErrorDialog(t: Throwable): AlertDialog =
    importErrorDialog(t.localizedMessage ?: t.stackTraceToString())

suspend fun Context.importErrorDialog(@StringRes resId: Int, vararg formatArgs: Any?): AlertDialog =
    importErrorDialog(getString(resId, *formatArgs))
