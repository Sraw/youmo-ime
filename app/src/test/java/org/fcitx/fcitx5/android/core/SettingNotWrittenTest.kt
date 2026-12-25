/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.Looper
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File

/** A setting the host cannot write, as on a full disk: the page took it, and the next start would not have it. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SettingNotWrittenTest {
    private val home = File(appContext.filesDir, "not-written").apply { deleteRecursively() }
    private val fcitx = startedHost(TinyEngine(home), firstRun = false)

    @After
    fun tearDown() {
        fcitx.stop()
        home.deleteRecursively()
        EngineNotices.sayer = null
        EngineNotices.forgetToldOnce()
    }

    @Test
    fun aSettingNotWrittenIsSaid() = runBlocking {
        val said = mutableListOf<String>()
        // said once a process: a host of a test before may have said it
        EngineNotices.forgetToldOnce()
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
        val file = File(home, "config/${EngineOptions.PATH}")
        file.delete()
        // no file can be put in its place
        File(file, "held").mkdirs()
        fcitx.setImOptions(InputMethodCatalog.PINYIN, fcitx.imOptions(InputMethodCatalog.PINYIN)!! + ("PageSize" to "9"))
        fcitx.save()
        until("said", { said }) { shadowOf(Looper.getMainLooper()).idle(); appContext.getString(R.string.config_not_written) in said }
    }
}
