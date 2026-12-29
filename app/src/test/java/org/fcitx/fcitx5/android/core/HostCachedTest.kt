/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** What the keyboard reads of the host on its own thread ([HostCached]): plain fields the host's writes. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class HostCachedTest {

    private val home = File(appContext.filesDir, "host-cached").apply { deleteRecursively() }
    private val fcitx = run {
        AppPrefs.getInstance().internal.firstRun.setValue(true)
        startedHost(TinyEngine(home), firstRun = false)
    }

    @After
    fun tearDown() {
        fcitx.stop()
        home.deleteRecursively()
        EngineState.traditionalIms = null
        EngineState.ownKeys = null
        EngineNotices.sayer = null
        EngineNotices.forgetToldOnce()
    }

    // read with nothing waited for: what a call set is there by the time it returns
    @Test
    fun whatWasJustSetIsWhatIsKept() = runBlocking {
        val kept: HostCached = fcitx
        fcitx.activate(1, "org.example")
        fcitx.focus(true)
        val all = fcitx.availableIme().map { it.uniqueName }
        for (ims in listOf(all.take(3), all.take(2).reversed(), all.takeLast(2))) {
            fcitx.setEnabledIme(ims.toTypedArray())
            assertEquals(fcitx.enabledIme().toList(), kept.enabledImeCached)
            for (im in ims) {
                fcitx.activateIme(im)
                assertEquals(im, kept.inputMethodEntryCached.uniqueName)
                assertEquals(fcitx.currentIme(), kept.inputMethodEntryCached)
            }
        }
    }
}
