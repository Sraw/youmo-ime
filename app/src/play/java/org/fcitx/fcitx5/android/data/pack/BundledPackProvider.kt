/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.net.Uri
import android.os.SystemClock
import android.os.UserManager
import org.fcitx.fcitx5.android.FcitxApplication
import timber.log.Timber
import kotlin.concurrent.thread

/** Starts [PlayTextPack] with the process: the keyboard may be the first to run after the install. */
class BundledPackProvider : ContentProvider() {

    override fun onCreate(): Boolean {
        // a provider is made before Application.onCreate, which PackStore needs
        thread(name = "play-text-pack", priority = Thread.MIN_PRIORITY) {
            val until = SystemClock.uptimeMillis() + APP_WAIT_MS
            while (runCatching { FcitxApplication.getInstance() }.isFailure) {
                if (SystemClock.uptimeMillis() > until) return@thread Timber.w("text pack: the app was not created in %d ms", APP_WAIT_MS)
                Thread.sleep(POLL_MS)
            }
            // before the first unlock Play's files cannot be read: the next start after it goes on
            if (PackStore.unloaded || context?.getSystemService(UserManager::class.java)?.isUserUnlocked != true) return@thread
            try {
                PlayTextPack.start(FcitxApplication.getInstance())
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.e(e, "text pack: Play's delivery not started")
            }
        }
        return true
    }

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, selectionArgs: Array<out String>?, sortOrder: String?): Cursor? = null

    override fun getType(uri: Uri): String? = null

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = 0

    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?) = 0

    private companion object {
        const val APP_WAIT_MS = 30_000L
        const val POLL_MS = 50L
    }
}
