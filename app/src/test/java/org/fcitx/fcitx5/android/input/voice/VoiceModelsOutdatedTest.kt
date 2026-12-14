/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.ComponentCallbacks2
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.manifest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** When VoiceEngine.acquire reads the models anew (a voice pack imported since). */
class VoiceModelsOutdatedTest {

    private val old = File("/packs/voice-1")
    private val new = File("/packs/voice-2")

    @Test
    fun theModelsAreReadAnewOnlyWhenAnotherPackIsInAndNoTalkHoldsThem() {
        fun row(why: String, users: Int, loadedDir: File?, loaded: Boolean, dir: File?, want: Boolean) =
            why to { assertEquals(why, want, modelsOutdated(users, loadedDir, loaded, dir)) }
        assertRows(
            row("another pack imported, nobody talking: read anew", 0, old, true, new, true),
            row("a talk holds the old models: kept until it ends", 1, old, true, new, false),
            row("the same pack: kept", 0, old, true, old, false),
            row("nothing read yet: nothing to let go", 0, null, false, new, false),
            row("the pack removed: the old models not used again", 0, old, true, null, true),
        )
    }

    // an import between the two reads once gave the basic pack's directory with the enhanced pack's engine
    @Test
    fun aPacksDirectoryAndStatusAreOfOneImport() {
        val basic = PackStatus.Ready(PackManifest(PackKind.VOICE, 1, 1, emptyList()))
        val enhanced = PackStatus.Ready(PackManifest(PackKind.VOICE, 1, 2, emptyList(), engine = VoiceEngine.FUN))
        val missing = PackStatus.Missing
        fun row(why: String, first: Pair<File?, PackStatus>, then: Pair<File?, PackStatus>, want: Pair<File?, PackStatus>) =
            why to {
                var (dir, status) = first
                var reads = 0
                val got = onePack({ status }) {
                    val read = dir
                    // the import lands right after the first directory read
                    if (++reads == 1) {
                        dir = then.first
                        status = then.second
                    }
                    read
                }
                assertEquals(why, want, got)
            }
        assertRows(
            row("an import between the reads: the new one's directory and status", old to basic, new to enhanced, new to enhanced),
            row(
                "Missing before and after, imported and removed between: not that directory",
                new to missing, null to missing, null to missing,
            ),
        )
    }

    // the Rust shelf makes a new status object each read: taken for an import between the reads, the loop never ended
    @Test
    fun aNewStatusOfTheSamePackEachReadIsOneMoment() {
        var reads = 0
        val got = onePack({
            check(++reads < 10) { "still reading" }
            PackStatus.Ready(PackManifest(PackKind.VOICE, 4, 1, listOf(PackManifest.Entry("asr/model.ort", 1, "ab"))))
        }) { old }
        assertEquals(old, got.first)
        assertEquals(4, got.second.manifest?.version)
        assertEquals(2, reads)
    }

    // VoiceEngine.acquire's reads, on the app's own shelf: 0.7.2's first talk hung here on `===`, the Kotlin shelf in the tests
    // giving one object till the next load
    @Test
    fun theVoicePackOnTheAppsShelfIsOneMoment() {
        val shelf = TestShelves.shelf(PackKind.VOICE)
        assertNotSame("a status per read, or this case proves nothing", shelf.status(PackKind.VOICE), shelf.status(PackKind.VOICE))
        val (dir, status) = onePack({ shelf.status(PackKind.VOICE) }) { shelf.dir(PackKind.VOICE) }
        assertNotNull(dir)
        assertEquals(shelf.dir(PackKind.VOICE), dir)
        assertTrue("$status", status is PackStatus.Ready)
    }

    // each read a new object, as the Rust shelf's; the import lands right after the first directory read
    @Test
    fun aShelfMakingANewStatusEachReadStillTellsAnImportBetweenTheReads() {
        fun manifest(version: Int) = PackManifest(PackKind.VOICE, version, 1, listOf(PackManifest.Entry("asr/model.ort", 1, "ab")))
        fun row(why: String, before: () -> PackStatus, after: () -> PackStatus, dirAfter: File?, want: Pair<File?, Int?>) =
            why to {
                var reads = 0
                var dirReads = 0
                val got = onePack({
                    check(++reads < 10) { "still reading" }
                    if (dirReads == 0) before() else after()
                }) { if (++dirReads == 1) old else dirAfter }
                assertEquals(why, want, got.first to got.second.manifest?.version)
                assertEquals(why, after()::class, got.second::class)
            }
        assertRows(
            row("the same pack imported again into a new directory: the new directory", { PackStatus.Ready(manifest(4)) }, { PackStatus.Ready(manifest(4)) }, new, new to 4),
            row("another version of the same kind: its directory and status", { PackStatus.Ready(manifest(3)) }, { PackStatus.Ready(manifest(4)) }, new, new to 4),
        )
        // outdated or broken: no directory, as both shelves keep none but a ready pack's
        for (fresh in listOf({ PackStatus.NeedsUpdate(manifest(2), PackRequirement(3..3, emptyMap())) }, { PackStatus.Damaged(manifest(4)) })) {
            var reads = 0
            val got = onePack({ reads++; fresh() }) { null }
            assertEquals(null, got.first)
            assertEquals(fresh()::class, got.second::class)
            assertEquals("read once", 2, reads)
        }
    }

    // a shelf that never gives the same status twice: no voice, as without a pack, not a keyboard hung on the lock
    @Test
    fun aStatusThatNeverSettlesEndsAsNoPackWithinTheCap() {
        var reads = 0
        val got = onePack({ PackStatus.Ready(PackManifest(PackKind.VOICE, ++reads, 1, emptyList())) }) { old }
        assertEquals(null, got.first)
        assertEquals(PackStatus.Missing, got.second)
        assertEquals(2 * ONE_PACK_TRIES, reads)
    }

    @Test
    fun theEnhancedModelsGoWhenMemoryIsShortOrTheAppInTheBackgroundNotWhenTheKeyboardHides() {
        fun row(why: String, level: Int, want: Boolean) = why to { assertEquals(why, want, trimLetsGo(level)) }
        assertRows(
            row("the keyboard hidden: the keep holds", ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN, false),
            row("memory short while in use", ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW, true),
            row("memory critical while in use", ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL, true),
            row("only moderately short: kept", ComponentCallbacks2.TRIM_MEMORY_RUNNING_MODERATE, false),
            row("in the background", ComponentCallbacks2.TRIM_MEMORY_BACKGROUND, true),
            row("about to be killed", ComponentCallbacks2.TRIM_MEMORY_COMPLETE, true),
        )
    }
}
