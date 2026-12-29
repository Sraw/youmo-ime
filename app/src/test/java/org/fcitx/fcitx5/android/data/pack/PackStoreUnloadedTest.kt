/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.ffi.InternalException
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.Shelf
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The engine library not loading (the shelf reads packs through it): no packs and imports refused, never a throw. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PackStoreUnloadedTest {

    @After
    fun back() {
        TestShelves.use()
    }

    @Test
    fun aLibraryThatDoesNotLoadGivesAShelfWithNoPacks() {
        for (thrown in listOf(UnsatisfiedLinkError("no libyoumo_engine_ffi.so"), InternalException("panicked"))) {
            val shelf = PackStore.openShelf { throw thrown }
            PackStore.useShelf(shelf)
            assertTrue(PackStore.unloaded)
            PackKind.entries.forEach {
                assertEquals(PackStatus.Missing, PackStore.status(it))
                assertNull(PackStore.dir(it))
            }
            // one may be there, unread: not said to be missing
            val app = RuntimeEnvironment.getApplication()
            val said = app.getString(R.string.engine_unavailable_here)
            assertEquals(listOf(said, said), listOf(PackImports.textNeeded(app), PackImports.describe(app, PackStatus.Missing)))
            val r = shelf.import(ByteArray(0).inputStream())
            assertTrue("$r", r is ImportResult.Refused && r.why is Refusal.Unreadable)
        }
    }

    @Test
    fun oneThatThrowsOnItsFirstLoadToo() {
        val packs: Shelf = TestShelves.use()
        val shelf = PackStore.openShelf {
            object : Shelf by packs {
                // a panic in the load, as uniffi throws it
                override fun load(tidy: Boolean) = throw InternalException("late")
            }
        }
        assertTrue(shelf is UnloadedShelf)
    }
}
