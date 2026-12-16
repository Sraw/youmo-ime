/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.content.BroadcastReceiver
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.database.Cursor
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.UserManager
import org.fcitx.fcitx5.android.FcitxApplication
import timber.log.Timber
import kotlin.concurrent.thread

/** Starts [PlayTextPack] with the process: the keyboard may be the first to run after the install. */
class BundledPackProvider : ContentProvider() {

    override fun onCreate(): Boolean {
        PlayTextPack.hook()
        // a provider is made before Application.onCreate: the main thread's next message runs after it
        Handler(Looper.getMainLooper()).post(::begin)
        return true
    }

    private fun begin() {
        val app = FcitxApplication.getInstance()
        if (app.getSystemService(UserManager::class.java)?.isUserUnlocked == true) return go()
        // before the first unlock Play's files cannot be read; a keyboard started then may live for days
        app.registerReceiver(object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                app.unregisterReceiver(this)
                go()
            }
        }, IntentFilter(Intent.ACTION_USER_UNLOCKED))
    }

    private fun go() {
        thread(name = "play-text-pack", priority = Thread.MIN_PRIORITY) {
            if (PackStore.unloaded) return@thread
            try {
                PlayTextPack.start(FcitxApplication.getInstance())
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.e(e, "text pack: Play's delivery not started")
            }
        }
    }

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, selectionArgs: Array<out String>?, sortOrder: String?): Cursor? = null

    override fun getType(uri: Uri): String? = null

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = 0

    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?) = 0
}
