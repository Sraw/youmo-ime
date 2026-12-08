/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.junit.Rule
import org.junit.Test
import java.io.File

/**
 * The Rust engine's golden files for the engine's management beyond typing (lib/engine-rs/parity/engine-ops):
 * [EngineDump] scripts written by hand over the made-up `fixture.data`, with [EngineDumpMore]'s lines: the user's words
 * removed and exported, word lists imported, dropped and restored, backups made, kept, peeked, restored and reverted
 * over a user directory, a restore's stash taken in, 生僻字屏蔽 over a made-up `charlevels.data`, the sentence models
 * (the rerank goldens' made-up ones) at each level, English's list, and the dictionary's readings.
 * `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/engine-ops, read by lib/engine-rs/core/tests/engine_ops_parity.rs; mutation cannot see it.
 */
class EngineOpsParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinEnginesManageAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "engine-ops")
        val data = File(parity, "fixture.data")
        val files = File(dir, "files")
        if (System.getProperty("parity.record") == "true") {
            File(files, "engine").mkdirs()
            val engine = File(parity, "engine/files")
            for (name in listOf(InputMethodCatalog.EMOJI_DATA, InputMethodCatalog.CHAIZI_DATA, InputMethodCatalog.ENGLISH_DATA)) {
                File(engine, name).copyTo(File(files, name), overwrite = true)
            }
            File(parity, "rerank/model-a.safetensors").copyTo(File(files, InputMethodCatalog.SENTENCE_MODEL), overwrite = true)
            File(parity, "rerank/model-b.safetensors").copyTo(File(files, InputMethodCatalog.LARGE_MODEL), overwrite = true)
            File(parity, "user/rare-levels.data").copyTo(File(files, InputMethodCatalog.CHAR_LEVELS_DATA), overwrite = true)
            for (n in CASES.indices) {
                val script = Script().also { CASES[n](it) }.lines
                File(dir, "ops-$n.tsv").bufferedWriter().use { EngineDump.run(data, files, script.asSequence(), it) }
            }
        }
        for (n in CASES.indices) {
            val expected = File(dir, "ops-$n.tsv").readText()
            val script = expected.lineSequence().filter { it.isNotEmpty() && (it[0] in "@?!" || it.startsWith("e\t")) }
            val actual = StringBuilder().also { EngineDump.run(data, files, script, it) }.toString()
            golden.check("ops-$n", expected.lines(), actual.lines())
        }
    }

    private class Script {
        val lines = ArrayList<String>()
        private var at = 1_765_000_000_000L

        operator fun String.unaryPlus() {
            lines += this
        }

        fun line(vararg fields: String) {
            lines += fields.joinToString("\t")
        }

        /** [im]'s keys for [letters], then the candidate at [pick] (none: left composing). */
        fun type(im: String, letters: String, pick: Int? = 0) {
            for (c in letters) line("e", im, "${EngineEvent.CHAR}", "${c.code}", "1")
            pick?.let { line("e", im, "${EngineEvent.PICK}", "$it", "1") }
        }

        fun pinyin(vararg words: String) = words.forEach { type(InputMethodCatalog.PINYIN, it) }

        fun english(vararg words: String) = words.forEach { type(InputMethodCatalog.ENGLISH, "$it ", null) }

        fun wordList(file: String, vararg list: String) = line("@import", file, *list.map(SessionDump::esc).toTypedArray())

        fun days(n: Int) {
            at += n * 86_400_000L
            line("@at", "$at")
        }
    }

    private companion object {
        val ALL_WORDS = arrayOf("?words\tADDED", "?words\tLEARNED", "?words\tBLOCKED", "?counts")

        val TEXTS = listOf("上下", "中国", "你好", "大家", "一", "上", "中", "了", "a", "上下文", "")

        // 生僻字屏蔽 on with every group held, 刂 allowed, 一 blocked
        val RARE_ON = SessionDump.esc("# youmo-rare-chars 1\non\t1\ngroups\tL3 TRAD OUT EXT\nallow\t刂\nblock\t一\n")
        val RARE_SOME = SessionDump.esc("on\t1\ngroups\tEXT\n")

        val CASES: List<(Script) -> Unit> = listOf(
            // in memory: the dictionary's readings, the user's words removed and the removal undone, English's list
            { s ->
                s.apply {
                    line("@settings")
                    line("?pinyinof", *TEXTS.map(SessionDump::esc).toTypedArray())
                    line("?bounds", *TEXTS.map(SessionDump::esc).toTypedArray())
                    line("?logprobs", *TEXTS.map(SessionDump::esc).toTypedArray())
                    line("?charsyl", "一", "上", "中", "了", "行", "a", "𠀀")
                    line("?charreading", "一", "上", "中", "了", "行", "a")
                    line("@addword", "上下", "shang'xia")
                    line("@addword", "中国", "zhong'guo")
                    line("@addword", "大家", "da'jia")
                    line("@blockword", "一", "yi")
                    pinyin("shangxia", "zhongguo", "nihao", "dajia", "shi", "ta", "women", "shangxia")
                    ALL_WORDS.forEach { +it }
                    line("!removewords", "ADDED", "0,2")
                    ALL_WORDS.forEach { +it }
                    line("!undo", "-")
                    ALL_WORDS.forEach { +it }
                    line("!removewords", "LEARNED", "all")
                    line("!removewords", "BLOCKED", "all")
                    ALL_WORDS.forEach { +it }
                    line("!undo", "-")
                    ALL_WORDS.forEach { +it }
                    line("?export")
                    english("the", "teh", "hello", "dont", "good", "hello", "good", "zebra", "zebra")
                    line("?english")
                    line("@addenglish", "Youmo")
                    line("@addenglish", "the")
                    line("@addenglish", "two words")
                    line("?english")
                    line("@forgetenglish", "Youmo", "zebra")
                    line("!restorecorrection", "teh", "dont")
                    line("?english")
                    line("?export")
                    line("!resettableorder", InputMethodCatalog.WUBI)
                    line("!resettableorder", InputMethodCatalog.PINYIN)
                }
            },
            // over a user directory: imports, backups and a restore's stash
            { s ->
                s.apply {
                    line("@userdir", "4242")
                    line("@settings")
                    line("@addword", "上下", "shang'xia")
                    pinyin("shangxia", "nihao", "dajia")
                    line("!backup", "KEPT")
                    line("!backup", "COPY")
                    line("!backup", "PEEK", "0")
                    line("@addword", "中国", "zhong'guo")
                    pinyin("zhongguo", "women")
                    line("!backup", "RESTORE", "0")
                    ALL_WORDS.forEach { +it }
                    line("!backup", "REVERT")
                    ALL_WORDS.forEach { +it }
                    wordList(
                        "词库.txt", "# 我的词库", "上下 shang xia", "你好 ni'hao", "!一 yi", "大家", "a b c", "",
                        "!@en teh", "~ 大家 da'jia 3.0", "中国\tzhong guo 12", "ABC abc",
                    )
                    wordList("export.txt", "# youmo-words 1", "你们 ni men", "~ 大家 da'jia 3.0", "~ 好的 hao'de 1.5", "!@en dont")
                    line("?batches")
                    line("?imported", "-")
                    line("?imported", "1")
                    ALL_WORDS.forEach { +it }
                    line("?english")
                    line("@dropimport", "1")
                    line("@dropimport", "9")
                    line("?batches")
                    ALL_WORDS.forEach { +it }
                    line("@restoreimport", "1")
                    line("@restoreimport", "9")
                    line("?batches")
                    line("?imported", "-")
                    line("!backup", "AUTO", "on")
                    // a typing day each: an automatic backup each week's, the oldest dropped
                    for (d in 0 until 24) {
                        days(1 + d % 3)
                        pinyin(listOf("shangxia", "dajia", "nihao", "women")[d % 4])
                        if (d % 6 == 5) line("!backup", "KEPT")
                    }
                    line("!backup", "KEPT")
                    line("!backup", "RESTORE_KEPT", "0")
                    ALL_WORDS.forEach { +it }
                    line("!backup", "DELETE", "0")
                    line("!backup", "KEPT")
                    line("!backup", "AUTO", "off")
                    line("@slotexport")
                    line("!backup", "PEEK", "1")
                    line("!backup", "RESTORE", "1")
                    ALL_WORDS.forEach { +it }
                    line("!backup", "COPY")
                    line("@addword", "你们", "ni'men")
                    line("@stash", "1765000000000")
                    line("@reopen")
                    ALL_WORDS.forEach { +it }
                    line("?batches")
                    line("!backup", "KEPT")
                    line("!backup", "PEEK", "2")
                    line("!clearlearned", "1")
                    ALL_WORDS.forEach { +it }
                    line("@reopen")
                    ALL_WORDS.forEach { +it }
                    line("?export")
                }
            },
            // 生僻字屏蔽 and the sentence models
            { s ->
                s.apply {
                    val held = arrayOf("一", "刀", "刁", "刂", "㐀", "𠀀", "上下", "刀刁", "a", "豈")
                    line("@settings")
                    line("?raregrid")
                    line("?rareheld", *held)
                    line("@rare", RARE_ON)
                    line("?raregrid")
                    line("?rareheld", *held)
                    pinyin("dao", "yi", "shangxia")
                    line("?cand", InputMethodCatalog.PINYIN, "0", "8")
                    line("@rare", RARE_SOME)
                    line("?raregrid")
                    line("?rareheld", *held)
                    line("@rare", "-")
                    line("?rareheld", *held)
                    for (level in listOf("MEDIUM", "HIGH", "LOW", "HIGH")) {
                        line("@model", level)
                        line("@settings")
                        for (w in listOf("shangxia", "nihaoma", "dajiahao", "zhongguoren", "womenshi")) {
                            type(InputMethodCatalog.PINYIN, w, null)
                            line("?cand", InputMethodCatalog.PINYIN, "0", "6")
                            line("e", InputMethodCatalog.PINYIN, "${EngineEvent.PICK}", "0", "1")
                        }
                        for (w in listOf("94264", "742")) {
                            type(InputMethodCatalog.T9, w, null)
                            line("?cand", InputMethodCatalog.T9, "0", "6")
                            line("e", InputMethodCatalog.T9, "${EngineEvent.PICK}", "0", "1")
                        }
                    }
                }
            },
            // English's learned words typed among pinyin (中英混输), with it and the habits off and on again
            { s ->
                s.apply {
                    line("@settings")
                    english("youmo", "zzyzx", "github", "GitHub", "github", "Youmo", "hello", "qwerty")
                    line("@addenglish", "QWErty")
                    line("?english")
                    val typed = listOf("youmo", "zzyzxde", "githubshang", "qwerty", "nihaoyoumo")
                    fun round() {
                        for (w in typed) {
                            type(InputMethodCatalog.PINYIN, w, null)
                            line("?cand", InputMethodCatalog.PINYIN, "0", "6")
                            line("e", InputMethodCatalog.PINYIN, "${EngineEvent.PICK}", "0", "1")
                        }
                        type(InputMethodCatalog.SHUANGPIN, "zzyzx", null)
                        line("?cand", InputMethodCatalog.SHUANGPIN, "0", "6")
                        line("e", InputMethodCatalog.SHUANGPIN, "${EngineEvent.PICK}", "0", "1")
                    }
                    round()
                    english("zzyzx", "newword", "newword")
                    round()
                    line("@forgetenglish", "youmo", "Youmo")
                    round()
                    line("@latin", "off")
                    line("@settings")
                    round()
                    line("@latin", "on")
                    line("@settings")
                    line("!habits", "off")
                    round()
                    line("!habits", "on")
                    round()
                    ALL_WORDS.forEach { +it }
                }
            },
            // the user's own export under blank lines, with words twice, both added and blocked, and blocked in two
            // readings while pinned
            { s ->
                s.apply {
                    line("@settings")
                    for (w in listOf("shangxia", "dajia")) {
                        type(InputMethodCatalog.PINYIN, w, null)
                        line("?cand", InputMethodCatalog.PINYIN, "0", "4")
                        line("!pin", InputMethodCatalog.PINYIN, "0", "*")
                        line("e", InputMethodCatalog.PINYIN, "${EngineEvent.PICK}", "0", "1")
                    }
                    line("!list", "PINS")
                    wordList(
                        "export.txt", "\uFEFF", "", "# youmo-words 1", "你们 ni men", "好的 hao de", "你们 ni'men",
                        "中国 zhong guo", "!中国 zhong guo", "~ 好了 hao'le 3.0", "~ 我们 wo'men 2.0", "~ 好了 hao'le 5.0",
                        "!丅亸 shang xia", "!一 yi", "!丅亸 shang xiang", "!丅亸 shang xia",
                    )
                    ALL_WORDS.forEach { +it }
                    line("?export")
                    line("!list", "PINS")
                }
            },
        )
    }
}
