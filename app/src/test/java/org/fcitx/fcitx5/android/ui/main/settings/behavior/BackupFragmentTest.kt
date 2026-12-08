/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import timber.log.Timber
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

@OptIn(ExperimentalCoroutinesApi::class)
class BackupFragmentTest {

    // a reopen that still throws (SQLiteFullException, a stub off the device)
    @Test
    fun fcitxStartsAgainThoughTheClipboardCannotReopen() = runTest {
        val done = mutableListOf<String>()
        restartAfterFailedImport({
            done += "clipboard"
            throw IllegalStateException("database or disk is full")
        }) { done += "fcitx" }
        assertEquals(listOf("clipboard", "fcitx"), done)
    }

    @Test
    fun anErrorReopeningTheClipboardGoesOnAfterFcitxStarts() = runTest {
        val done = mutableListOf<String>()
        val thrown = runCatching { restartAfterFailedImport({ throw AssertionError("a bug") }) { done += "fcitx" } }.exceptionOrNull()
        // rethrown, not made a log line
        assertTrue(thrown.toString(), thrown is Error)
        // no one may await the Error: the keyboard is not left without fcitx for it
        assertEquals(listOf("fcitx"), done)
    }

    @Test
    fun aCancellationWhileTheClipboardReopensGoesOnUnloggedAfterFcitxStarts() = runTest {
        val done = mutableListOf<String>()
        val logged = mutableListOf<String>()
        val tree = object : Timber.Tree() {
            override fun log(priority: Int, tag: String?, message: String, t: Throwable?) {
                logged += message
            }
        }
        Timber.plant(tree)
        try {
            val job = launch {
                restartAfterFailedImport({ awaitCancellation() }) { done += "fcitx" }
                done += "after"
            }
            runCurrent()
            job.cancel()
            job.join()
        } finally {
            Timber.uproot(tree)
        }
        assertEquals(listOf("fcitx"), done)
        assertEquals(emptyList<String>(), logged)
    }

    // the page left, or the phone turned, while fcitx is stopped
    @OptIn(ExperimentalCoroutinesApi::class)
    @Test
    fun fcitxStartsAgainThoughThePageIsGone() = runTest {
        Dispatchers.setMain(StandardTestDispatcher(testScheduler))
        try {
            val done = mutableListOf<String>()
            val page = launch {
                outliving(backgroundScope, { done += "fcitx" }) {
                    done += "stopped"
                    delay(100)
                    throw IllegalStateException("not recovered")
                }
            }
            runCurrent()
            page.cancel()
            advanceTimeBy(200)
            assertEquals(listOf("stopped", "fcitx"), done)
        } finally {
            Dispatchers.resetMain()
        }
    }

    // the one way on from a restore not done: the page's row, by the name it then has
    @Test
    fun aRestoreNotDoneSaysWhichRowTriesAgain() {
        for (values in listOf("values", "values-zh-rCN", "values-zh-rTW")) {
            val strings = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/$values/strings.xml")).getElementsByTagName("string")
            val texts = (0 until strings.length).map { strings.item(it) as Element }.associate { it.getAttribute("name") to it.textContent }
            val row = texts.getValue("restore_again")
            for (busy in listOf("restore_busy", "restore_busy_unavailable", "restore_busy_no_room", "restore_abandon_busy", "restore_abandon_busy_no_room")) {
                assertTrue("$values: $busy", row in texts.getValue(busy))
            }
        }
    }
}
