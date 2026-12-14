/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Platform
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.pack.PackUnavailableException
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.pack.PackKind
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
        val region = RustEngineFiles.open(PATH)
        assertTrue("$region", region is Opened.Region)
        region as Opened.Region
        // the descriptor the engine would own: the pack's file itself, closed here as the engine would (through /dev/fd:
        // Robolectric's adoptFd cannot reach the JVM's descriptor internals)
        assertEquals("${PackKind.TEXT} v1", File("/dev/fd/${region.fd}").readText())
        libc.close(region.fd)
        assertNull("imported since: an old reason would name the wrong fault", RustEngineFiles.unavailable("text", "Ready").cause)
    }

    @Test
    fun anAbsolutePathThatIsNoFileIsMissing() {
        assertTrue(RustEngineFiles.open(File("/no/such/file").path) is Opened.Missing)
    }

    private interface LibC : Library {
        fun close(fd: Int): Int
    }

    private companion object {
        val libc: LibC = Native.load(Platform.C_LIBRARY_NAME, LibC::class.java)

        // TestShelves' text pack holds this one file
        const val PATH = "handwriting/test.txt"
    }
}
