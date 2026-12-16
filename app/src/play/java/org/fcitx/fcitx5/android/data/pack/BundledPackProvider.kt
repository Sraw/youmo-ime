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
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.pack.BundledPack
import timber.log.Timber
import java.io.FileNotFoundException
import kotlin.concurrent.thread

/** The text pack of the install-time asset pack (:textpack) onto the shelf, through the import a picked file takes. */
class BundledPackProvider : ContentProvider() {

    override fun onCreate(): Boolean {
        val assets = requireNotNull(context).assets
        // a provider is made before Application.onCreate, which PackStore needs
        thread(name = "bundled-pack", priority = Thread.MIN_PRIORITY) {
            val until = SystemClock.uptimeMillis() + APP_WAIT_MS
            while (runCatching { FcitxApplication.getInstance() }.isFailure) {
                if (SystemClock.uptimeMillis() > until) return@thread Timber.w("bundled pack: the app was not created in %d ms", APP_WAIT_MS)
                Thread.sleep(POLL_MS)
            }
            if (PackStore.unloaded) return@thread
            val started = SystemClock.uptimeMillis()
            try {
                val result = BundledPack.install(
                    open = {
                        try {
                            assets.open(ASSET)
                        } catch (_: FileNotFoundException) {
                            null
                        }
                    },
                    status = PackStore::status,
                    import = { runBlocking { PackStore.import(it) } },
                )
                Timber.i("bundled pack: %s in %d ms", result ?: "nothing to do", SystemClock.uptimeMillis() - started)
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.e(e, "bundled pack not installed")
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
        const val ASSET = "youmo-text.youmopack"
        const val APP_WAIT_MS = 30_000L
        const val POLL_MS = 50L
    }
}
