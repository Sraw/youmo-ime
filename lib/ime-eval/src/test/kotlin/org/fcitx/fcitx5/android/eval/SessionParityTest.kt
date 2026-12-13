/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.Zhuyin
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's golden files for the pinyin session (lib/engine-rs/parity/session): scripts of [SessionDump]'s
 * actions over the made-up `fixture.data` ([RustParityTest]'s), learning into an in-memory record under a made-up
 * clock, each case on other keyboards and settings, and every snapshot and answer after each step. A case's file
 * holds its script too (the `@`, `?` and `>` lines). `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/session, read by lib/engine-rs/core/tests/session_parity.rs; mutation cannot see it.
 */
class SessionParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinSessionsAnswerAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "session")
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, "fixture.data").readBytes()))
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            for (n in CASES.indices) {
                val script = Script(Random(SEED + n)).also { CASES[n](it) }.lines
                File(dir, "case-$n.tsv").bufferedWriter().use { SessionDump.run(data, script.asSequence(), it, parity) }
            }
        }
        for (n in CASES.indices) {
            val expected = File(dir, "case-$n.tsv").readText()
            val actual = StringBuilder().also { SessionDump.run(data, scriptOf(expected), it, parity) }.toString()
            golden.check("case-$n", expected.lines(), actual.lines())
        }
    }

    /** What a user does on one keyboard: sentences typed key by key and picked every way, with the long-press acts. */
    private class Script(private val random: Random) {
        val lines = ArrayList<String>()
        private var uptime = 1_000L
        private var at = 1_765_000_000_000L
        private var keys: (String) -> List<String> = { s -> s.map { "key\t$it" } }
        private var separator: String? = "'"
        private var nine = false
        private var grouped = false
        private var tones = false
        private var touches = false
        private var full = false
        private val pool = List(10) { sentence() }
        private var batch = 0

        private fun sentence() = List(1 + random.nextInt(4)) { SYLLABLES.random(random) }

        private fun r(n: Int) = random.nextInt(n)

        fun set(vararg settings: String) {
            for (s in settings) lines += "@" + s
        }

        fun full() {
            keys = { s ->
                s.map { c ->
                    // a slip now and then: the key beside, its touch near the one meant
                    val t = if (touches && r(12) == 0) NEIGHBOURS[c]?.randomOrNull(random) ?: c else c
                    if (touches && r(3) > 0) "key\t$t\t0\t-\t${touch(t)}" else "key\t$t"
                }
            }
            separator = "'"
            full = true
        }

        fun shuangpin(scheme: ShuangpinScheme) {
            keys = { s -> scheme.encode(Syllables.id(s))?.map { "key\t${SessionDump.esc(it.toString())}" }.orEmpty() }
            separator = null
            full = false
        }

        fun keyed(letters: NineKeyLetters, scheme: ShuangpinScheme? = null) {
            grouped = letters !== NineKeyLetters.STANDARD
            nine = !grouped
            keys = { s ->
                val spelt = scheme?.let { it.encode(Syllables.id(s)) } ?: s
                spelt.map { c ->
                    val k = SessionDump.esc(letters.key(c).toString())
                    if (grouped && r(3) == 0) "key\t$k\t0\t${listOf("0.1", "0.5", "0.9", "0.25").random(random)}" else "key\t$k"
                }
            }
            separator = if (nine) "1" else null
            full = false
        }

        fun zhuyin(letters: NineKeyLetters) {
            nine = false
            grouped = true
            keys = { s ->
                val symbols = Zhuyin.of(s).orEmpty()
                val k = symbols.map { letters.keysOf(it).firstOrNull() }
                if (symbols.isEmpty() || null in k) {
                    emptyList()
                } else {
                    k.map { "key\t${SessionDump.esc(it.toString())}" } +
                        if (tones && r(5) < 2) listOf("key\t${SessionDump.esc(ZhuyinKeys.toneCode(1 + r(5)).toString())}") else emptyList()
                }
            }
            separator = null
            full = false
        }

        fun tones(on: Boolean) {
            tones = on
            set("tones\t" + if (on) "on" else "off")
        }

        fun touches(on: Boolean) {
            touches = on
        }

        private fun touch(c: Char): String {
            fun place() = (r(101) - 50) / 100f
            val near = NEIGHBOURS[c].orEmpty().take(2 + r(2)).joinToString("") { "|$it,${r(3) - 1}.0,${r(3) - 1}.0,1.0,1.0" }
            return "${place()},${place()},36.0,48.0$near"
        }

        private fun act(line: String) {
            if (r(2) == 0) {
                uptime += 20 + r(900)
                lines += "@uptime\t$uptime"
            }
            lines += line
        }

        private fun type(sentence: List<String>) {
            sentence.forEachIndexed { i, s ->
                if (i > 0 && separator != null && r(6) == 0) act("key\t$separator")
                for (k in keys(s)) {
                    act(k)
                    if (r(25) == 0) {
                        act("bs")
                        act(k)
                    }
                }
                if (nine && r(8) == 0) act("syllable\t${r(3)}\t${if (r(2) == 0) -1 else r(4)}")
            }
        }

        fun fixed(vararg steps: String) {
            for (step in steps) if (step == "new") set("new") else lines += step
        }

        private fun ask() {
            when (r(10)) {
                0 -> act("?cand\t${r(3)}\t${3 + r(8)}")
                1 -> act("?why\t${r(6)}")
                2 -> act("?reading\t${r(6)}")
                3 -> act("?lookedup\t${r(3)}")
                4 -> act("?scope\t${r(3)}")
                5 -> act("?reads\t${SessionDump.esc(PROBES.random(random).toString())}")
                6 -> act("?ends\t${SessionDump.esc(PROBES.random(random).toString())}")
                7 -> act("?props")
                8 -> act("?offers\t${r(6)}")
                else -> act("?last")
            }
        }

        private fun longPress() {
            val i = r(5)
            act("?offers\t$i")
            act("?why\t$i")
            act(listOf("pin", "unpin", "forget", "block", "pin").random(random) + "\t$i")
            act("?reread")
            if (r(2) == 0) act("unpin\t$i")
            act("?cand\t0\t8")
        }

        private fun end() {
            when (r(40)) {
                in 0..9 -> act("select\t0")
                in 10..15 -> act("select\t${r(6)}")
                in 16..19 -> act("pick\t${r(12)}")
                in 20..23 -> {
                    act("next")
                    if (r(2) == 0) act("next")
                    if (r(2) == 0) act("prev")
                    act("select\t${r(5)}")
                }
                in 24..26 -> {
                    act("step\t-${1 + r(3)}")
                    if (r(2) == 0) act("step\tmin") else act("cursor\t${r(4)}")
                    keys(SYLLABLES.random(random)).take(2).forEach(::act)
                    act("step\tmax")
                    act("select\t0")
                }
                27 -> repeat(12) { act("bs") }
                28, 29 -> act("raw")
                in 30..34 -> {
                    longPress()
                    act("select\t0")
                }
                35, 36 -> {
                    act("select\t1")
                    act("select\t0")
                    act("select\t0")
                }
                37 -> act("?handback")
                38 -> act("reset")
                else -> act("key\t ")
            }
        }

        private fun after() {
            when (r(20)) {
                in 0..4 -> act("select\t${r(3)}")
                5 -> act("pick\t${r(6)}")
                6, 7 -> act("drop")
                8, 9 -> act("key\t ")
                10 -> {
                    act("?offers\t0")
                    act(if (r(2) == 0) "forget\t0" else "block\t0")
                }
                11 -> act("?last")
                12 -> act("context\t${text()}\t${flags()}\t${if (r(3) == 0) text() else "-"}")
                13 -> act("?follow\t${text()}")
                14 -> act("?typeall\t${keys(SYLLABLES.random(random)).joinToString("") { it.split('\t')[1] }}")
                15 -> act("?passedon")
                16 -> {
                    at += listOf(60_000L, 3_600_000L, 86_400_000L, 7 * 86_400_000L).random(random)
                    lines += "@at\t$at"
                }
                else -> Unit
            }
        }

        private fun flags() = "chsxny".filter { r(3) == 0 }.ifEmpty { "-" }

        // fixture characters, Latin and punctuation, as a field's text before the cursor
        private fun text() = SessionDump.esc(
            List(r(6)) { if (r(5) == 0) "a。b ,!".random(random).toString() else Character.toString(0x4e00 + r(180)) }.joinToString(""),
        )

        private fun others() {
            when (r(8)) {
                0 -> act("ink\t0")
                1 -> act("glide\t0.1,0.2,0.5,0.6\ta:0.1,0.2;b:0.5,0.6\t0\t0\tab|${Character.toString(0x4e00 + r(50))}|-1.5|a")
                2 -> act("glide\t-\t-\t0\t0\t-")
                3 -> act("stroke\t${"hspnz".random(random)}")
                4 -> act("lookup")
                5 -> act("remember\t1\t0\tx")
                6 -> act("unremember\tx\ty")
                else -> act("shown\t1")
            }
        }

        // a pin taken back, a forget and a block, then (full pinyin) phrases, 拆字, common words and built-ins typed
        private fun specials() {
            val s = pool[0]
            type(s)
            act("pin\t2")
            act("select\t0")
            act("drop")
            type(s)
            listOf("?why\t0", "?offers\t0", "?reading\t0", "unpin\t0", "?why\t0", "?cand\t0\t5", "select\t0", "drop").forEach(::act)
            type(s)
            listOf("forget\t0", "?reread", "block\t1", "?reread", "?cand\t0\t5", "select\t0").forEach(::act)
            if (!full) return
            typed(listOf("dade", "uyiyi", "aba", "rq", "xq", "shide", "ai", "ta", "zz", "ushi", "yi"))
        }

        /** [words] typed key by key, each asked about then picked. */
        fun typed(words: List<String>) {
            for (w in words) {
                w.forEach { act("key\t$it") }
                listOf("?cand\t0\t10", "?offers\t0", "?lookedup\t0", "?why\t1").forEach(::act)
                act(if (r(2) == 0) "select\t0" else "pick\t1")
            }
        }

        /** Commits in runs, then what writes several records in one call: deletions taken back at the next act, a pin over a pin, the host's other text; each read after. */
        fun learning(steps: Int) {
            repeat(steps) {
                repeat(1 + r(3)) {
                    type(pool.random(random))
                    act(if (r(4) == 0) "select\t1" else "select\t0")
                    repeat(2) { act("select\t0") }
                }
                when (r(8)) {
                    0, 1 -> {
                        repeat(1 + r(8)) { act("bs") }
                        act("?why\t0")
                        type(pool.random(random))
                        listOf("?cand\t0\t8", "?reread", "?why\t0", "select\t0").forEach(::act)
                    }
                    2 -> {
                        type(pool.random(random))
                        listOf("pin\t1", "?why\t0", "?reread", "pin\t2", "?why\t0", "?cand\t0\t6", "?reread", "?offers\t0", "select\t0").forEach(::act)
                    }
                    3 -> {
                        act("context\t${text()}\th\t-")
                        listOf("?last", "?handback").forEach(::act)
                        type(pool.random(random))
                        listOf("?cand\t0\t5", "select\t0").forEach(::act)
                    }
                    4 -> {
                        type(pool.random(random))
                        listOf("forget\t0", "?reread", "?why\t0", "?cand\t0\t5", "select\t0").forEach(::act)
                    }
                    5 -> {
                        act("bs")
                        act("context\t${text()}\th${if (r(2) == 0) "c" else ""}\t-")
                        type(pool.random(random))
                        end()
                    }
                    6 -> {
                        at += listOf(3_600_000L, 86_400_000L, 3 * 86_400_000L).random(random)
                        lines += "@at\t$at"
                        type(pool.random(random))
                        listOf("?why\t0", "?cand\t0\t5").forEach(::act)
                        end()
                    }
                    else -> {
                        type(pool.random(random))
                        end()
                    }
                }
                after()
            }
        }

        /** Words imported from a candidate's reading: one blocked or pinned before it was a word, one forgotten, a batch undone. */
        fun imports(steps: Int) {
            repeat(steps) {
                val p = pool.random(random)
                type(p)
                when (r(6)) {
                    0, 1 -> {
                        lines += "@mark\t0"
                        listOf("pin\t0", "block\t0", "?cand\t0\t6", "raw").forEach(::act)
                        lines += "@import\t${++batch}"
                        type(p)
                        listOf("?cand\t0\t8", "?why\t0", "?offers\t0").forEach(::act)
                        end()
                    }
                    2 -> {
                        lines += "@mark\t0"
                        lines += "@mark\t1"
                        act("raw")
                        lines += "@import\t${++batch}"
                        type(p)
                        listOf("?cand\t0\t8", "block\t0", "?reread", "?cand\t0\t8", "select\t0").forEach(::act)
                    }
                    3 -> {
                        lines += "@unimport\t${1 + r(maxOf(1, batch))}"
                        listOf("?reread", "?cand\t0\t8").forEach(::act)
                        end()
                    }
                    4 -> {
                        lines += "@mark\t${r(3)}"
                        act("select\t0")
                        lines += "@import\t${++batch}"
                        type(p)
                        listOf("?cand\t0\t8", "forget\t0", "?reread", "?why\t0").forEach(::act)
                        end()
                    }
                    else -> end()
                }
                after()
            }
        }

        fun typing(steps: Int) {
            repeat(steps) { step ->
                if (step == 0 || step == steps / 2) specials()
                val s = if (r(10) < 7) pool.random(random) else sentence()
                type(s)
                if (r(3) == 0) ask()
                if (nine && r(6) == 0) act("letter\t${('a' + r(26))}\t${r(2)}\t0")
                if (nine && r(10) == 0) act("ninekey\t${2 + r(8)}\t${r(2)}\t-")
                end()
                after()
                if (r(25) == 0) others()
            }
        }
    }

    private companion object {
        const val SEED = 20261202

        // the fixture's syllables, those [RustParityTest] made its words of
        val SYLLABLES = listOf(
            "a", "ai", "an", "ang", "ba", "bu", "chang", "chu", "da", "de", "er", "ge", "guo", "hao", "he", "jia", "jian",
            "jiang", "jie", "ju", "jue", "lai", "le", "lve", "ma", "men", "ni", "nv", "o", "ou", "qu",
            "ren", "shang", "shi", "shuo", "ta", "wo", "xi", "xian", "xiang", "yi", "you", "zai", "zhang", "zhong", "zi",
        )

        const val PROBES = "a1;' .Uu,9"

        private val ROWS = listOf("qwertyuiop", "asdfghjkl", "zxcvbnm")

        val NEIGHBOURS: Map<Char, List<Char>> = ROWS.flatMapIndexed { y, row ->
            row.mapIndexed { x, c ->
                val near = listOfNotNull(row.getOrNull(x - 1), row.getOrNull(x + 1), ROWS.getOrNull(y - 1)?.getOrNull(x), ROWS.getOrNull(y + 1)?.getOrNull(x))
                c to near
            }
        }.toMap()

        private const val PHRASES = "ai,1=一个\nai,2=#\$year年\$month月\ndade,1=你好呀\nxq,1=周\$weekday\nta,3=他们\nzz,1=\"a\\nb\"\n"
        private const val COMMON = "# youmo-common-words 1\n一丁[a'ba] 乙 二\n七丄[shi'de] 丅\n万[wo] 丈 三\n"
        private const val CHAIZI = "yiyi\t一 丁 七\ndade\t三 上\nshi\t丄 丅\n"

        fun fixtures(s: Script) {
            s.set(
                "phrases\t" + SessionDump.esc(PHRASES),
                "common\t" + SessionDump.esc(COMMON),
                "chaizi\t" + SessionDump.esc(CHAIZI),
                "emoji\t一=😀,😁;丁=👍;七=🔥",
                "now\t2026,12,2,9,30,15",
            )
        }

        val CASES: List<(Script) -> Unit> = listOf(
            // full pinyin as it comes, then with every phrase source
            { s ->
                s.full()
                s.set("new")
                s.typing(260)
                fixtures(s)
                s.set("spell\ton", "page\t7", "new")
                s.typing(140)
                // 分词 shown as typed: last, a second beside it, one with nothing before, two a backspace leaves together
                s.fixed("new", "key\tx", "key\ti", "key\t'", "key\t'", "bs", "key\t'", "key\ta", "cursor\t0", "key\t'", "cursor\t2",
                    "key\t'", "step\tmax", "raw", "key\tx", "key\t'", "key\ti", "key\t'", "key\ta", "cursor\t3", "bs", "step\tmax", "bs", "bs")
            },
            // 空格上屏联想词, typos and touches, fuzzy, Latin words, coarse and added words; learning off, then no user
            { s ->
                fixtures(s)
                s.full()
                s.touches(true)
                s.set("spacepicks\ton", "neighbours\ton", "fuzzy\tZ_ZH,AN_ANG,L_N", "latin\ton", "coarse\t一,丁,七,万,丈,三,上,下", "added\t丁,三", "new")
                s.typing(200)
                s.set("learning\toff")
                s.typing(40)
                s.set("learning\ton", "long\toff", "builtins\toff", "prediction\toff", "new")
                s.typing(60)
                s.set("user\toff", "block\toff", "prediction\ton", "new")
                s.typing(60)
            },
            // each 双拼 scheme, the keys shown on one
            { s ->
                fixtures(s)
                for ((name, scheme) in SCHEMES) {
                    s.shuangpin(scheme)
                    s.set("shuangpin\t$name", "keysshown\t" + if (name == "XIAOHE") "on" else "off", "new")
                    s.typing(70)
                }
                // 乱序17's phrase keys by the initials on its keys: NR Q for rq, WZ D for zd and wd
                s.set("phrases\t" + SessionDump.esc("rq,1=我的日期\nkf,1=咖啡\nzd,1=字典\nwd,2=文档\nsm,1=什么\n"), "new")
                s.typed(listOf("nq", "jf", "wd", "mm", "sm", "dz"))
                s.set("phrases\t" + SessionDump.esc(PHRASES), "new")
            },
            // the nine keys, standard then regrouped
            { s ->
                fixtures(s)
                s.keyed(NineKeyLetters.STANDARD)
                s.set("keys\tnine", "spell\ton", "new")
                s.typing(200)
                // 1 last shows its 分词, once; a syllable taken shows none of its own
                s.fixed("new", "key\t6", "key\t4", "key\t1", "key\t1", "bs", "bs", "syllable\t0\t-1", "key\t4", "key\t2", "bs", "bs", "bs")
                // 1 right after a syllable taken shows the separator it put after itself, kept when the syllable is given back
                s.fixed("new", "key\t6", "key\t4", "syllable\t0\t-1", "key\t1", "key\t1", "bs", "bs", "bs")
                s.set("keys\tnine:abc,def,ghi,jkl,mno,pqrs,tuv,wxyz", "abbreviations\toff", "new")
                s.typing(60)
            },
            // grouped keyboards: the 14 and 18 keys, a custom one, and 双拼 on grouped keys
            { s ->
                fixtures(s)
                s.keyed(NineKeyLetters.G14)
                s.set("keys\tg14", "spell\ton", "new")
                s.typing(90)
                s.keyed(NineKeyLetters.G18)
                s.set("keys\tg18", "neighbours\ton", "new")
                s.typing(70)
                val custom = NineKeyLetters.custom(listOf("qwe", "rty", "uio", "p", "asd", "fgh", "jkl", "zxc", "vbn", "m"))
                s.keyed(custom)
                s.set("keys\tcustom:qwe,rty,uio,p,asd,fgh,jkl,zxc,vbn,m", "neighbours\toff", "new")
                s.typing(50)
                s.keyed(NineKeyLetters.G18, ShuangpinScheme.ZIRANMA)
                s.set("keys\tg18", "shuangpin\tZIRANMA", "new")
                s.typing(60)
                s.keyed(NineKeyLetters.NINE_SP, ShuangpinScheme.XIAOHE)
                s.set("keys\tninesp", "shuangpin\tXIAOHE", "keysshown\ton", "new")
                s.typing(60)
            },
            // zhuyin's nine keys and 大千, tones typed
            { s ->
                fixtures(s)
                s.zhuyin(ZhuyinKeys.NINE)
                s.tones(true)
                s.set("keys\tzhuyin", "spell\ton", "abbreviations\toff", "new")
                s.typing(110)
                s.zhuyin(ZhuyinKeys.DACHEN)
                s.set("keys\tdachen", "new")
                s.typing(110)
            },
            // the layer prior, the sentence models (the small alone, then gated) and 候选词注音 on each keyboard
            { s ->
                fixtures(s)
                s.full()
                s.set("prior\tnew=0.8,pop=-0.6", "rerank\trerank/model-a.safetensors", "readings\tpinyin", "new")
                s.typing(60)
                s.set("prior\tbase=-0.3,new=1.5", "rerank\trerank/model-a.safetensors\trerank/model-b.safetensors", "readings\tzhuyin", "new")
                s.typing(40)
                s.set("user\toff", "prior\tpop=0.4", "readings\toff", "new")
                s.typing(20)
                s.keyed(NineKeyLetters.STANDARD)
                s.set("user\ton", "keys\tnine", "spell\ton", "rerank\trerank/model-b.safetensors\trerank/model-a.safetensors", "readings\tpinyin", "new")
                s.typing(40)
                s.keyed(NineKeyLetters.G18, ShuangpinScheme.ZIRANMA)
                s.set("keys\tg18", "shuangpin\tZIRANMA", "rerank\t-", "prior\t-", "readings\tzhuyin", "new")
                s.typing(20)
            },
            // learning that writes several records in one call, read right after
            { s ->
                fixtures(s)
                s.full()
                s.set("new")
                s.learning(70)
                s.keyed(NineKeyLetters.STANDARD)
                s.set("keys\tnine", "new")
                s.learning(30)
            },
            // imported words, blocked or pinned before they were words
            { s ->
                fixtures(s)
                s.full()
                s.set("new")
                s.imports(80)
                s.keyed(NineKeyLetters.G14)
                s.set("keys\tg14", "new")
                s.imports(40)
            },
        )

        val SCHEMES = listOf(
            "ZIRANMA" to ShuangpinScheme.ZIRANMA, "MICROSOFT" to ShuangpinScheme.MICROSOFT, "XIAOHE" to ShuangpinScheme.XIAOHE,
            "SHOUDAO" to ShuangpinScheme.SHOUDAO, "LUAN17" to ShuangpinScheme.LUAN17,
        )

        /** A case's script back from its dump: the settings, questions and actions it echoed. */
        fun scriptOf(dump: String) = dump.lineSequence().filter { it.isNotEmpty() && it[0] in "@?>" }.map { if (it[0] == '>') it.substring(1) else it }
    }
}
