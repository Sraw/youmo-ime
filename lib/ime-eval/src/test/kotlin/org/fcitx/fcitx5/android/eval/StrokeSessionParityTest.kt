/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer

/**
 * The Rust engine's golden files for the 笔画 sessions (lib/engine-rs/parity/stroke-session): scripts typed into
 * [StrokeSessionDump] over parity/stroke's made-up data, and each step's answers, which `cargo test` holds the Rust
 * port to. This test holds the Kotlin sessions to them. `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/stroke-session, read by lib/engine-rs/core/tests/stroke_session_parity.rs; mutation cannot see it.
 */
class StrokeSessionParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinSessionsAsTheGoldenFilesSay() {
        val root = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val data = File(root, "stroke")
        val dir = File(root, "stroke-session")
        if (System.getProperty("parity.record") == "true") record(data, dir)
        // the scripts as StrokeSessionScript makes them now: one changed and not recorded fails here, not silently
        val made = StrokeSessionScript.scripts({ dump(data) }, pinyin(data), SEED)
        for (name in DUMPS) {
            val expected = File(dir, name).readText()
            // the script back: settings, questions and actions
            val script = expected.lineSequence().filter { it.startsWith('@') || it.startsWith('?') || it.startsWith('>') }.map { it.removePrefix(">") }.toList()
            golden.check("$name script", script, made.getValue(name))
            val actual = StringBuilder().also { dump(data).run(script.asSequence(), it) }.toString()
            golden.check(name, expected.lines(), actual.lines())
        }
    }

    private fun pinyin(data: File) = PinyinData.load(ByteBuffer.wrap(File(data, "pinyin.data").readBytes()))

    private fun dump(data: File) = StrokeSessionDump(
        pinyin(data),
        CodeTable.load(ByteBuffer.wrap(File(data, "stroke.data").readBytes())),
        CharInfo.load(ByteBuffer.wrap(File(data, "charinfo.data").readBytes())),
    )

    private fun record(data: File, dir: File) {
        dir.mkdirs()
        val scripts = StrokeSessionScript.scripts({ dump(data) }, pinyin(data), SEED)
        for (name in DUMPS) File(dir, name).bufferedWriter().use { dump(data).run(scripts.getValue(name).asSequence(), it) }
    }

    private companion object {
        const val SEED = 20261203
        val DUMPS = listOf("session.tsv", "filter.tsv", "lookup.tsv")
    }
}
