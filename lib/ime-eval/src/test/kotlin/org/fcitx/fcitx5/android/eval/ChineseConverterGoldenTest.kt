/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.host.ChineseConverter
import org.fcitx.fcitx5.android.host.OpenCCData
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.security.MessageDigest

/** contract: the s2tw data the build writes, as lib/engine-rs/host/tests/chinese_converter_golden.rs reads it. */
class ChineseConverterGoldenTest {

    private val written = OpenCCData.write(ChineseConverter.S2TW.map { OpenCCData.parse(File("../ime-dict-tool/opencc/$it.txt").readText()) })

    // the Rust reader's test holds its writer to the same digest, so it reads the bytes the app ships
    @Test
    fun theWrittenFileIsTheOneTheRustTestReads() {
        val digest = MessageDigest.getInstance("SHA-256").digest(written).joinToString("") { "%02x".format(it) }
        assertEquals(javaClass.getResource("/opencc/s2tw-data.sha256")!!.readText().trim(), digest)
    }
}
