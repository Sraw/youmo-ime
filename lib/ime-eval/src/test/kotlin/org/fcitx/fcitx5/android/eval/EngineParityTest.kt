/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.Zhuyin
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * The Rust engine's golden files for the engine behind its doors (lib/engine-rs/parity/engine): [EngineDump] scripts
 * over the made-up `fixture.data` with made-up emoji and 拆字 files (`engine/files`), learning into an in-memory
 * record under a made-up clock. Keys go to pinyin's and 双拼's pairs as the keyboards send them (letters, grouped
 * codes, nine-key digits, zhuyin), settings change between, fields start, and the management door acts on what is
 * shown. `-Pparity.record=true` writes them anew.
 */
class EngineParityTest {

    @Test
    fun kotlinEnginesAnswerAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "engine")
        val data = File(parity, "fixture.data")
        val files = File(dir, "files")
        if (System.getProperty("parity.record") == "true") {
            File(files, "engine").mkdirs()
            File(files, InputMethodCatalog.EMOJI_DATA).writeText(EMOJI)
            File(files, InputMethodCatalog.CHAIZI_DATA).writeText(CHAIZI)
            File(parity, "english/fixture.data").copyTo(File(files, InputMethodCatalog.ENGLISH_DATA), overwrite = true)
            File(parity, "stroke/stroke.data").copyTo(File(files, InputMethodCatalog.STROKE_DATA), overwrite = true)
            for (n in CASES.indices) {
                val script = Script(Random(SEED + n)).also { CASES[n](it) }.lines
                File(dir, "case-$n.tsv").bufferedWriter().use { EngineDump.run(data, files, script.asSequence(), it) }
            }
        }
        for (n in CASES.indices) {
            val expected = File(dir, "case-$n.tsv").readText()
            val actual = StringBuilder().also { EngineDump.run(data, files, scriptOf(expected), it) }.toString()
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("case-$n line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    /** A user on one input method's keyboards: syllables typed as each keyboard sends them, picked, long-pressed. */
    private class Script(private val random: Random) {
        val lines = ArrayList<String>()
        private var uptime = 1_000L
        private var at = 1_765_000_000_000L
        var im = InputMethodCatalog.PINYIN

        /** Each syllable's keys as event codes, empty where the keyboard cannot type it. */
        var keys: (String) -> List<Int> = { s -> s.map { it.code } }
        var event = EngineEvent.CHAR
        private var vocabulary = SYLLABLES
        private var pool = List(10) { sentence() }

        private fun sentence() = List(1 + random.nextInt(4)) { vocabulary.random(random) }

        /** Typing words of [list] from now on. */
        fun words(list: List<String>) {
            vocabulary = list
            pool = List(10) { sentence() }
        }

        fun r(n: Int) = random.nextInt(n)

        fun set(vararg settings: String) {
            for (s in settings) lines += "@" + s
        }

        private fun tick() {
            if (r(2) == 0) {
                uptime += 20 + r(900)
                lines += "@uptime\t$uptime"
            }
        }

        fun e(event: Int, arg: Int = 0, learning: Boolean = true) {
            tick()
            lines += "e\t$im\t$event\t$arg\t${if (learning) 1 else 0}"
        }

        private fun type(sentence: List<String>) {
            val learning = r(15) != 0
            for (s in sentence) {
                for (k in keys(s)) {
                    e(event, k, learning)
                    if (r(30) == 0) {
                        e(EngineEvent.BACKSPACE)
                        e(event, k, learning)
                    }
                }
            }
        }

        private fun ask() {
            when (r(4)) {
                0 -> lines += "?cand\t$im\t${r(3)}\t${3 + r(8)}"
                1 -> lines += "?offers\t$im\t${r(6)}"
                2 -> lines += "?counts"
                else -> lines += "?words\t${listOf("ADDED", "LEARNED", "BLOCKED").random(random)}"
            }
        }

        // the management door on what is shown: `*` is the engine's own text at that index
        private fun door() {
            val i = r(5)
            when (r(14)) {
                in 0..2 -> lines += "!menu\t$im\t$i\t*"
                3 -> lines += "!pin\t$im\t$i\t*"
                4 -> lines += "!unpin\t$im\t$i\t*"
                5 -> lines += "!delete\t$im\t$i\t*"
                6 -> lines += "!block\t$im\t$i\t*"
                7 -> lines += "!nopredict\t$im\t$i\t*"
                8 -> lines += "!report\t$im\t$i\t*"
                9 -> lines += "!page\t${listOf("menu", "pin").random(random)}\t$im\t$i\t*"
                10 -> lines += "!undo\t$im"
                11 -> lines += "!overview"
                12 -> lines += "!list\t${listOf("PINS", "NO_PREDICT").random(random)}"
                // a text no longer shown: nothing done
                else -> lines += "!pin\t$im\t$i\t不"
            }
        }

        private fun end() {
            when (r(30)) {
                in 0..9 -> e(EngineEvent.PICK, 0)
                in 10..13 -> e(EngineEvent.PICK, r(6))
                in 14..16 -> {
                    e(EngineEvent.PAGE_DOWN)
                    if (r(2) == 0) e(EngineEvent.PAGE_UP)
                    e(EngineEvent.PICK, r(5))
                }
                17 -> e(EngineEvent.ENTER)
                18 -> e(EngineEvent.ESCAPE)
                19 -> e(EngineEvent.RESET, r(2))
                in 20..23 -> {
                    door()
                    e(EngineEvent.PICK, 0)
                }
                24 -> e(EngineEvent.CHAR, ' '.code)
                25 -> e(EngineEvent.CURSOR, r(3) - 1)
                26 -> repeat(8) { e(EngineEvent.BACKSPACE) }
                27 -> {
                    e(listOf(EngineEvent.PIN, EngineEvent.UNPIN, EngineEvent.FORGET, EngineEvent.BLOCK).random(random), r(4))
                    e(EngineEvent.PICK, 0)
                }
                else -> e(EngineEvent.CHAR, "，。1".random(random).code)
            }
        }

        private fun after() {
            when (r(20)) {
                in 0..3 -> e(EngineEvent.PICK, r(3))
                4, 5 -> e(EngineEvent.DROP_PREDICTIONS)
                6 -> door()
                7 -> lines += "@context\t$im\t${if (r(8) == 0) "off" else "on"}\t${text()}\t${"csxy".filter { r(3) == 0 }.ifEmpty { "-" }}\t-"
                8 -> {
                    at += listOf(60_000L, 3_600_000L, 86_400_000L).random(random)
                    lines += "@at\t$at"
                }
                9 -> ask()
                else -> Unit
            }
        }

        private fun text() = SessionDump.esc(List(r(5)) { Character.toString(0x4e00 + r(180)) }.joinToString(""))

        fun typing(steps: Int) {
            repeat(steps) {
                type(if (r(10) < 7) pool.random(random) else sentence())
                if (r(4) == 0) ask()
                end()
                after()
            }
        }

        /** Letters as the full keyboard sends them. */
        fun letters(im: String) {
            this.im = im
            keys = { s -> s.map { it.code } }
            event = EngineEvent.CHAR
        }

        /** A grouped keyboard's codes ([code] of each letter's key), on [im]'s pair. */
        fun grouped(im: String, code: (Char) -> Int?) {
            this.im = im
            keys = { s -> s.map(code).takeIf { null !in it }?.filterNotNull().orEmpty() }
            event = EngineEvent.CHAR
        }
    }

    private companion object {
        const val SEED = 20261203

        // the fixture's syllables (SessionParityTest's)
        // 笔画查字's key and strokes (h s p n z), looked up where nothing is typed
        val STROKED = listOf("uh", "us", "up", "un", "uz", "uhs", "uhh", "ush", "uhsp", "upn", "uzh", "uhspn")

        val SYLLABLES = listOf(
            "a", "ai", "an", "ang", "ba", "bu", "chang", "chu", "da", "de", "er", "ge", "guo", "hao", "he", "jia", "jian",
            "jiang", "jie", "ju", "jue", "lai", "le", "lve", "ma", "men", "ni", "nv", "o", "ou", "qu",
            "ren", "shang", "shi", "shuo", "ta", "wo", "xi", "xian", "xiang", "yi", "you", "zai", "zhang", "zhong", "zi",
        )

        // words of the English fixture (lib/engine-rs/parity/english), some slipped
        val ENGLISH = listOf("the", "they're", "their", "im", "ill", "hello", "in", "good", "a", "teh", "dont", "te", "ob")

        val EMOJI ="一\t😀 😁\n丁\t👍\n七\t🔥\n"
        val CHAIZI = "yiyi\t一 丁 七\ndade\t三 上\nshi\t丄 丅\n"

        val OWN = listOf("qwe", "rty", "uio", "p", "asd", "fgh", "jkl", "zxc", "vbn", "m")

        // each symbol's key on 注音九键 as the keyboard sends it
        fun zhuyinNine(s: String): List<Int>? {
            val symbols = Zhuyin.of(s) ?: return null
            return symbols.map { c ->
                val key = ZhuyinKeys.NINE.keysOf(c).firstOrNull() ?: return null
                val n = (0 until 64).firstOrNull { ZhuyinKeys.nineChar(it) == key } ?: return null
                Keyboard.ZHUYIN_NINE.first + n
            }
        }

        val CASES: List<(Script) -> Unit> = listOf(
            // full pinyin, then 候选词注音, fuzzy and other settings, habits off and on, clears
            { s ->
                s.set("settings")
                s.letters(InputMethodCatalog.PINYIN)
                s.lines += "@context\t${s.im}\ton\t\ts\t-"
                s.typing(160)
                for (w in listOf("uyiyi", "udade", "ushi")) {
                    w.forEach { s.e(EngineEvent.CHAR, it.code) }
                    s.lines += "?cand\t${s.im}\t0\t5"
                    s.e(EngineEvent.PICK, 0)
                }
                s.lines += "@addword\t上下\tshang'xia"
                s.lines += "@blockword\t一\tyi"
                s.set("reading\tPINYIN", "settings")
                s.typing(60)
                s.set("reading\tZHUYIN", "fuzzy\tZ_ZH,AN_ANG", "page\t5", "settings")
                s.typing(60)
                s.lines += "!habits\toff"
                s.typing(40)
                s.lines += "!habits\ton"
                s.set("reading\tOFF", "emoji\toff", "prediction\toff", "settings")
                s.typing(40)
                s.lines += "!removeitems\tPINS"
                s.lines += "!clearrecent\tHOUR"
                s.typing(30)
                s.lines += "!clearlearned\t0"
                s.lines += "!overview"
                s.typing(20)
            },
            // pinyin's grouped keyboards through the pair: 14 and 18 keys, the nine keys, a layout's own, zhuyin
            { s ->
                s.set("settings")
                s.grouped(InputMethodCatalog.PINYIN) { c -> NineKeyLetters.G14.key(c).code }
                s.typing(70)
                s.grouped(InputMethodCatalog.PINYIN) { c -> Keyboard.pinyin18Key(NineKeyLetters.G18.key(c)) }
                s.typing(60)
                s.grouped(InputMethodCatalog.PINYIN) { c -> Keyboard.pinyinNineKey(NineKeyLetters.STANDARD.key(c)) }
                s.typing(60)
                s.set("own\t" + OWN.joinToString(","), "settings")
                val own = NineKeyLetters.custom(OWN)
                s.grouped(InputMethodCatalog.PINYIN) { c -> own.key(c).code }
                s.typing(50)
                s.set("own\t-", "settings")
                s.typing(10)
                s.im = InputMethodCatalog.PINYIN
                s.keys = { syl -> zhuyinNine(syl).orEmpty() }
                s.typing(50)
                s.letters(InputMethodCatalog.PINYIN)
                s.typing(30)
            },
            // 双拼: each scheme's letters as hardware keys, its grouped keyboards, keys shown
            { s ->
                for (name in listOf("Ziranma", "MS", "Xiaohe")) {
                    val scheme = EngineSettings.SCHEMES.getValue(name)
                    s.set("shuangpin\t$name", "keysshown\t" + if (name == "Xiaohe") "on" else "off", "settings")
                    s.im = InputMethodCatalog.SHUANGPIN
                    s.keys = { syl -> scheme.encode(Syllables.id(syl))?.map { it.code }.orEmpty() }
                    s.event = EngineEvent.HARD_CHAR
                    s.typing(50)
                    s.event = EngineEvent.CHAR
                    s.typing(20)
                    s.grouped(InputMethodCatalog.SHUANGPIN) { c -> NineKeyLetters.G18.key(c).code }
                    val g18 = s.keys
                    s.keys = { syl -> scheme.encode(Syllables.id(syl))?.let { e -> g18(e) }.orEmpty() }
                    s.typing(30)
                }
            },
            // the nine keys alone, and 注音 on its own keyboard
            { s ->
                s.set("chaizi\toff", "settings")
                s.grouped(InputMethodCatalog.T9) { c -> NineKeyLetters.STANDARD.key(c).code }
                s.typing(80)
                s.im = InputMethodCatalog.ZHUYIN_NINE
                s.keys = { syl -> zhuyinNine(syl).orEmpty() }
                s.typing(60)
            },
            // English on the fixture's words, a space after each, then pinyin and back
            { s ->
                s.set("settings")
                s.letters(InputMethodCatalog.ENGLISH)
                s.words(ENGLISH.map { "$it " })
                s.lines += "@context\t${s.im}\ton\t\ts\t-"
                s.typing(80)
                s.letters(InputMethodCatalog.PINYIN)
                s.words(SYLLABLES)
                s.typing(20)
                s.letters(InputMethodCatalog.ENGLISH)
                s.words(ENGLISH)
                s.set("prediction\toff", "page\t4", "settings")
                s.typing(40)
            },
            // 笔画查字 by full pinyin's u and full 双拼's capital U, between syllables
            { s ->
                s.set("settings")
                s.letters(InputMethodCatalog.PINYIN)
                s.words(SYLLABLES + STROKED)
                s.typing(80)
                val scheme = EngineSettings.SCHEMES.getValue("Ziranma")
                s.set("shuangpin\tZiranma", "settings")
                s.im = InputMethodCatalog.SHUANGPIN
                s.keys = { w ->
                    if (w in STROKED) ("U" + w.drop(1)).map { it.code } else scheme.encode(Syllables.id(w))?.map { it.code }.orEmpty()
                }
                s.typing(50)
            },
        )

        /** A case's script back from its dump: the lines it echoed. */
        fun scriptOf(dump: String) = dump.lineSequence().filter { it.isNotEmpty() && (it[0] in "@?!" || it.startsWith("e\t")) }
    }
}
