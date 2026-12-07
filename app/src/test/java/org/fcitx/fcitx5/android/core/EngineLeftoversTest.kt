/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class EngineLeftoversTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val kept = listOf("engine", "engine.old")

    private fun files() = folder.root.apply {
        (EngineLeftovers.NAMES + kept).forEach { File(this, it).apply { mkdirs() }.resolve("log").writeText(it) }
    }

    // what a build that could fall back left: words since deleted or blocked among them; the engine's own data untouched
    @Test
    fun theLeftoversGoAndTheEnginesDataStays() {
        val files = files()
        EngineLeftovers.drop(files, directBoot = false)
        assertEquals(kept.toSet(), files.list()!!.toSet())
        kept.forEach { assertEquals(it, File(files, "$it/log").readText()) }
        EngineLeftovers.drop(files, directBoot = false)
        assertEquals("again: nothing more", kept.toSet(), files.list()!!.toSet())
    }

    // credential storage is not open before the unlock: deleted at a later start
    @Test
    fun beforeTheUnlockNothingIsDeleted() {
        val files = files()
        EngineLeftovers.drop(files, directBoot = true)
        assertEquals((EngineLeftovers.NAMES + kept).toSet(), files.list()!!.toSet())
    }
}
