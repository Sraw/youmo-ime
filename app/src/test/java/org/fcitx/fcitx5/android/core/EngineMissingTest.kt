/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.IOException

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class EngineMissingTest {

    // what the user can do first: unlock, then reinstall, then import; nothing said with all three fine
    @Test
    fun theLockComesFirstThenTheEngineThenThePack() {
        assertEquals(R.string.learning_not_now, engineMissing(unlocked = false, engineDown = true, textPack = false))
        assertEquals(R.string.engine_unavailable_here, engineMissing(unlocked = true, engineDown = true, textPack = false))
        assertEquals(R.string.engine_pack_first, engineMissing(unlocked = true, engineDown = false, textPack = false))
        assertEquals(null, engineMissing(unlocked = true, engineDown = false, textPack = true))
    }

    @Test
    fun aLibraryThatDidNotLoadIsAFileThatCannotBeRead() {
        val why = appContext.getString(R.string.engine_unavailable_here)
        for (e in listOf(UnsatisfiedLinkError("no libyoumo_engine_ffi.so"), NoClassDefFoundError("UniffiLib"))) {
            assertEquals(why, assertThrows(IOException::class.java) { withEngineLibrary { throw e } }.message)
        }
        assertEquals(1, withEngineLibrary { 1 })
    }
}
