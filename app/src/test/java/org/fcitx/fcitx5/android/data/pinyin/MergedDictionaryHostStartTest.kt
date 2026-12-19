/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pinyin

import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.WAIT_MS
import org.fcitx.fcitx5.android.core.EngineBridge
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.pinyin.dict.SourceNames
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailable
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.zip.GZIPOutputStream

/** A restore's first start: the engine reads its dictionaries before they are compiled, and the compile ends before the host is ready. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class MergedDictionaryHostStartTest {

    private val maker = EngineBridge.engineMaker
    private val firstRun = AppPrefs.getInstance().internal.firstRun
    private val wasFirstRun = firstRun.getValue()

    // the words of the compiled file at each of the engine's reads, the first as it is made
    private val read = CopyOnWriteArrayList<Int>()
    private val firstRead = CountDownLatch(1)
    private val goOn = CountDownLatch(1)

    private inner class Engine(private val bridge: EngineBridge) : EngineDoors by EngineUnavailable(IllegalStateException("a test's")) {
        init {
            reload()
            firstRead.countDown()
            check(goOn.await(WAIT_MS, TimeUnit.MILLISECONDS)) { "the host's start not gone on with" }
        }

        override fun reload() {
            read += bridge.additionsIn().first.dictionary()?.words ?: 0
        }
    }

    @Before
    fun setUp() {
        assertNull("the real daemon", HostDaemon.testConnection)
        phoneStorage()
        TestShelves.use()
        MergedDictionary.reset()
        MergedDictionary.made = MergedDictionary::tellHost
        MergedDictionary.base = { null }
        EngineBridge.engineMaker = { Engine(it) }
    }

    @After
    fun tearDown() {
        goOn.countDown()
        HostDaemon.disconnect(CLIENT)
        // a host started is no first run any more, which other tests' storage hangs on
        firstRun.setValue(wasFirstRun)
        EngineBridge.engineMaker = maker
        PinyinDictManager.pinyinDicDir.deleteRecursively()
        MergedDictionary.made = {}
        MergedDictionary.reset()
    }

    @Test(timeout = 4 * WAIT_MS)
    @Uat("PR-10")
    fun dictionariesCompiledWhileTheHostStartsAreReadOnceItIsReady() {
        val dir: File = PinyinDictManager.pinyinDicDir
        GZIPOutputStream(File(dir, SourceNames.fileName("mine", true)).outputStream()).use { it.write("你好 ni'hao 0.0\n".toByteArray()) }
        val host = HostDaemon.connect(CLIENT)
        check(firstRead.await(WAIT_MS, TimeUnit.MILLISECONDS)) { "no engine made" }
        // its read queued the compile: done, and the host told, once the step behind it is
        MergedDictionary.retry(dir)!!.get()
        assertEquals(1, MergedDictionary.current(dir).file!!.words)
        assertEquals(listOf(0), read.toList())
        goOn.countDown()
        runBlocking { host.runOnReady {} }
        until("the compiled dictionaries read", { read }) { read.size > 1 }
        assertEquals(listOf(0, 1), read.toList())
    }

    private companion object {
        const val CLIENT = "MergedDictionaryHostStartTest"
    }
}
