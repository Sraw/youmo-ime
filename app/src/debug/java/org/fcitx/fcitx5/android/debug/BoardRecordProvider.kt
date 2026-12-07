/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.debug

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.input.BoardLog
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The touch recorder for the shell, debug builds only (DUMP, shell or root): what is typed while it runs is written
 * down, so never left on.
 *
 *     adb shell content call --uri content://<package>.board --method start
 *     adb shell content call --uri content://<package>.board --method stop --arg <name>
 *
 * `stop` writes `files/board/<name>.board` (a BoardDump) and answers its `path` and `bytes`.
 */
class BoardRecordProvider : ContentProvider() {

    override fun onCreate(): Boolean = true

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
        val uid = Binder.getCallingUid() % PER_USER
        if (uid != SHELL_UID && uid != ROOT_UID) throw SecurityException("the shell's only, not uid $uid")
        val context = requireNotNull(context)
        val out = Bundle()
        when (method) {
            "start" -> {
                stopped()
                val recorder = BoardRecorder(PreferenceManager.getDefaultSharedPreferences(context), context.resources.configuration)
                // on the main thread, the field already open first: no touch can come before it
                val told = CountDownLatch(1)
                Handler(Looper.getMainLooper()).post {
                    BoardLog.sink = recorder
                    BoardLog.opened?.invoke(recorder)
                    told.countDown()
                }
                check(told.await(OPENED_WAIT_MS, TimeUnit.MILLISECONDS)) { "the main thread did not answer" }
                // a release-like build keeps its sink null: say so rather than record nothing quietly
                check(BoardLog.sink === recorder) { "this build does not record" }
            }
            "stop" -> {
                val name = requireNotNull(arg?.takeIf { NAME.matches(it) }) { "--arg <name> of [A-Za-z0-9_-], not $arg" }
                val text = requireNotNull(stopped()) { "not recording" }
                val file = File(context.filesDir, "board/$name.board").apply { parentFile!!.mkdirs() }
                file.writeText(text)
                out.putString("path", file.path)
                out.putLong("bytes", file.length())
            }
            "cancel" -> stopped()
            else -> throw IllegalArgumentException("method: start, stop or cancel, not $method")
        }
        return out
    }

    private fun stopped(): String? {
        val recorder = BoardLog.sink as? BoardRecorder ?: return null
        BoardLog.sink = null
        return recorder.stop()
    }

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, selectionArgs: Array<out String>?, sortOrder: String?): Cursor? = null
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?) = 0

    private companion object {
        const val PER_USER = 100_000
        const val SHELL_UID = 2000
        const val ROOT_UID = 0
        const val OPENED_WAIT_MS = 2_000L
        val NAME = Regex("[A-Za-z0-9_-]{1,64}")
    }
}
