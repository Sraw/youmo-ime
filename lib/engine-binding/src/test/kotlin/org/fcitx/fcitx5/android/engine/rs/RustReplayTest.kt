/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/**
 * youmo-replay's cases through this binding: the Rust core called by UniFFI on the JVM answers each layer's scripts
 * byte for byte as `cargo test` does; iOS and HarmonyOS run the same check through theirs.
 */
class RustReplayTest {
    private val repo = File(System.getProperty("parity.dir") ?: "../engine-rs/parity").absoluteFile.resolve("../../..")

    @Test
    fun everyCaseReplaysAsItsGoldenFile() {
        val report = replayCheck(repo.path)
        assertEquals(report, "replay 124 cases, 0 failed", report.lines().last())
    }

    @Test
    fun oneScriptReplaysThroughTheBinding() {
        val dump = File(repo, "lib/engine-rs/parity/host/case-0.tsv").readText()
        val script = dump.lines().filter { l -> listOf("@", ">", "?", "#", "tick ").any { l.startsWith(it) } }
        assertEquals(dump, replay("host", script.joinToString("\n"), repo.path))
    }
}
