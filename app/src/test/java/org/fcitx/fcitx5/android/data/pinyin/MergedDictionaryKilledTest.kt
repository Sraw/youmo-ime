/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pinyin

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.pinyin.dict.SourceNames
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.util.concurrent.Future
import java.util.zip.GZIPOutputStream

class MergedDictionaryKilledTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val dictionaries by lazy { folder.newFolder("dictionaries") }

    private fun source(name: String, text: String) =
        File(dictionaries, SourceNames.fileName(name, true)).apply { GZIPOutputStream(outputStream()).use { it.write(text.toByteArray()) } }

    @Before
    fun fresh() {
        MergedDictionary.reset()
        MergedDictionary.made = {}
        MergedDictionary.base = { null }
    }

    @After
    fun done() {
        MergedDictionary.told = {}
        MergedDictionary.reset()
    }

    private val failedMark get() = File(dictionaries, ".merged.failed")

    // a compile of the next start ended by a kill, which leaves what was there as it ran
    private fun killed() {
        File(dictionaries, MergedDictionary.FILE).delete()
        MergedDictionary.reset()
        var during: String? = null
        MergedDictionary.told = { if (it.stage == MergedDictionary.Step.MERGE) during = failedMark.readText() }
        MergedDictionary.refresh(dictionaries)!!.get()
        MergedDictionary.told = {}
        MergedDictionary.reset()
        File(dictionaries, MergedDictionary.FILE).delete()
        failedMark.writeText(during!!)
    }

    @Test
    @Uat("WD-14x3")
    fun aCompileAKillEndedIsMadeOnceMoreByItself() {
        source("mine", "你好 ni'hao 0.0\n")
        killed()
        // what 0.7.3 holds it to: not the stamp, so it compiles
        val stamp = failedMark.readText().trim()
        MergedDictionary.refresh(dictionaries)!!.get()
        val file = MergedDictionary.current(dictionaries).file!!
        assertEquals(1, file.words)
        assertFalse(stamp == file.stamp)
        assertFalse(failedMark.exists())
        // the tries of a compile that ended are not counted on
        killed()
        MergedDictionary.refresh(dictionaries)!!.get()
        assertEquals(1, MergedDictionary.current(dictionaries).file!!.words)
    }

    @Test
    fun aKillAfterTheFileIsInPlaceIsNoFailure() {
        source("mine", "你好 ni'hao 0.0\n")
        MergedDictionary.refreshNow(dictionaries)
        failedMark.writeText(MergedDictionary.current(dictionaries).file!!.stamp)
        MergedDictionary.reset()
        MergedDictionary.refresh(dictionaries)!!.get()
        assertFalse(failedMark.exists())
    }

    @Test
    @Uat("WD-14x3")
    fun aCompileTwoKillsEndedHasFailedTillRetried() {
        source("mine", "你好 ni'hao 0.0\n")
        repeat(2) { killed() }
        val mark = failedMark
        val twice = mark.readText()
        MergedDictionary.refresh(dictionaries)!!.get()
        // queuing none: one still waiting would leave the refresh below null
        assertNull(MergedDictionary.current(dictionaries, compiles = false).file)
        assertTrue(MergedDictionary.pending(dictionaries))
        // other sources are no longer what failed
        val other = source("other", "搭子 da'zi 0.0\n")
        MergedDictionary.refresh(dictionaries)!!.get()
        assertEquals(2, MergedDictionary.current(dictionaries).file!!.words)
        other.delete()
        File(dictionaries, MergedDictionary.FILE).delete()
        mark.writeText(twice)
        MergedDictionary.reset()
        MergedDictionary.retry(dictionaries)!!.get()
        assertEquals(1, MergedDictionary.current(dictionaries).file!!.words)
        assertFalse(mark.exists())
    }

    // 词库 opened while the compile runs: a kill ending it then must still count
    @Test
    fun aRetryLeavesTheMarkOfTheCompileUnderWay() {
        source("mine", "你好 ni'hao 0.0\n")
        var before: String? = null
        var after: String? = null
        var retried: Future<*>? = null
        MergedDictionary.told = {
            if (it.stage == MergedDictionary.Step.MERGE && retried == null) {
                before = failedMark.readText()
                retried = MergedDictionary.retry(dictionaries)
                after = failedMark.takeIf(File::exists)?.readText()
            }
        }
        MergedDictionary.refresh(dictionaries)!!.get()
        retried!!.get()
        assertTrue("$before", before!!.endsWith("once"))
        assertEquals(before, after)
        assertEquals(1, MergedDictionary.current(dictionaries).file!!.words)
        assertFalse(failedMark.exists())
    }
}
