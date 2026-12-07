/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.TestPacks
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** What the real binding throws when Rust panics (a callback that threw): caught as RustPackShelf says, the shelf usable after. */
class RustPackShelfPanicTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val packs = TestPacks()

    @Test
    fun aProgressCallbackThatThrowsIsUnreadableAndTheShelfStillWorks() {
        val requirements = mapOf(
            PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 1, 2),
            PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1),
        )
        val shelf = RustPackShelf(tmp.newFolder(), listOf(packs.publicKey), requirements, margin = 0)
        shelf.load()
        val pack = packs.pack(PackKind.TEXT, TestPacks.TEXT_FILES, 2)
        val r = shelf.import(pack.inputStream()) { _, _ -> throw IllegalStateException("the progress bar is gone") }
        assertTrue("$r", r is ImportResult.Refused && r.why is Refusal.Unreadable)
        // the panic left no lock poisoned: the next import and reads go through
        assertTrue(shelf.import(pack.inputStream()) is ImportResult.Imported)
        assertTrue(shelf.status(PackKind.TEXT) is PackStatus.Ready)
    }
}
