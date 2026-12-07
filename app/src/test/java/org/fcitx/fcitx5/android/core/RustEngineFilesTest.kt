/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.pack.PackUnavailableException
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.engine.rs.Opened
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** The files the Rust engine maps, as the app opens them: a pack's that is not there says why, and only while it is not. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class RustEngineFilesTest {

    @After
    fun packs() {
        TestShelves.use()
    }

    @Test
    fun aPackNotInstalledIsUnavailableWithItsReasonTillItIs() {
        TestShelves.use(text = false)
        val unavailable = RustEngineFiles.open(PATH)
        assertTrue("$unavailable", unavailable is Opened.Unavailable)
        unavailable as Opened.Unavailable
        assertEquals("text", unavailable.kind)
        // the keyboard names the missing pack from this cause
        assertTrue(RustEngineFiles.unavailable(unavailable.kind, unavailable.status).cause is PackUnavailableException)

        TestShelves.use()
        // Robolectric cannot detach a descriptor (Android's FileDescriptor owner calls): past the pack, to the detach, is a region
        val region = runCatching { RustEngineFiles.open(PATH) }
        assertTrue(
            "$region",
            region.getOrNull() is Opened.Region || region.exceptionOrNull()?.stackTrace?.any { it.methodName == "detachFd" } == true,
        )
        assertNull("imported since: an old reason would name the wrong fault", RustEngineFiles.unavailable("text", "Ready").cause)
    }

    @Test
    fun anAbsolutePathThatIsNoFileIsMissing() {
        assertTrue(RustEngineFiles.open(File("/no/such/file").path) is Opened.Missing)
    }

    private companion object {
        // TestShelves' text pack holds this one file
        const val PATH = "handwriting/test.txt"
    }
}
