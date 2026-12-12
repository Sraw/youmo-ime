/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.ComponentCallbacks2
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.manifest
import org.junit.Assert.assertEquals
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
