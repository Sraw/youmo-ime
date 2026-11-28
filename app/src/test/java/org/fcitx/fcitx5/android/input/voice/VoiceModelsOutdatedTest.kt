/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.ComponentCallbacks2
import org.fcitx.fcitx5.android.assertRows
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

    @Test
    fun theEnhancedModelsGoWhenMemoryIsShortOrTheAppInTheBackgroundNotWhenTheKeyboardHides() {
        fun row(why: String, level: Int, want: Boolean) = why to { assertEquals(why, want, trimLetsGo(level)) }
        assertRows(
            row("the keyboard hidden: the 1 min keep holds", ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN, false),
            row("memory short while in use", ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW, true),
            row("memory critical while in use", ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL, true),
            row("only moderately short: kept", ComponentCallbacks2.TRIM_MEMORY_RUNNING_MODERATE, false),
            row("in the background", ComponentCallbacks2.TRIM_MEMORY_BACKGROUND, true),
            row("about to be killed", ComponentCallbacks2.TRIM_MEMORY_COMPLETE, true),
        )
    }
}
