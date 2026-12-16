/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The Rust host's golden files (lib/engine-rs/parity/host, youmo-replay's) through the host door, as the app calls it. */
class HostDumpTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")

    @Test
    fun theHostTellsAsTheGoldenFilesSay() {
        val rust = RustHostDump(parity, parity.canonicalFile.parentFile.parentFile.parentFile)
        val files = File(parity, "host").listFiles { f -> f.name.startsWith("case-") }.orEmpty()
        assertTrue("no host cases", files.isNotEmpty())
        for (file in files.sorted()) {
            val expected = file.readText()
            val script = expected.lines().filter { it.startsWith("@") || it.startsWith("> ") || it.startsWith("? ") || it.startsWith("tick ") }
            assertEquals(file.name, expected, rust.run(script.joinToString("\n")))
        }
    }
}
