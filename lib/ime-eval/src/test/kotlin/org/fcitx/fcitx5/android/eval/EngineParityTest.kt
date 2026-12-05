/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.Zhuyin
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.table.CodedIndex
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.fcitx.fcitx5.android.engine.user.DictionaryCompiler
import org.fcitx.fcitx5.android.engine.user.DictionaryFile
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.util.Locale
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden files for the engine behind its doors (lib/engine-rs/parity/engine): [EngineDump] scripts
 * over the made-up `fixture.data` with made-up emoji and 拆字 files (`engine/files`), learning into an in-memory
 * record under a made-up clock, and the table goldens' tables (`engine/table`). Keys go to pinyin's and 双拼's pairs
 * as the keyboards send them (letters, grouped codes, nine-key digits, zhuyin), to the tables, 笔画 and 笔画筛选,
 * glides and the handwriting pad's readings; settings change between, fields start, and the management door acts
 * on what is shown. `-Pparity.record=true` writes them anew.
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
            // a merged dictionary as the app compiles one, for `@dictionary`
            val wubiTable = TableDictionary(CodeTable.load(ByteBuffer.wrap(File(parity, "table/wubi.data").readBytes())))
            val merged = MERGED + tableWords(wubiTable).map { "$it ${List(it.length) { "a" }.joinToString("'")} -0.5" }
            DictionaryCompiler.compile(listOf(merged.asSequence()), File(files, "merged.ymd"), stamp = "s1", names = listOf("made-up"))
            // its 五笔 index as Kotlin builds it: the Rust build must equal it byte for byte
            val wubi = File(parity, "table/wubi.data").readBytes()
            val file = DictionaryFile.open(JvmFile(File(files, "merged.ymd")))
            val key = "${CRC32().apply { update(wubi) }.value}/${file.size}/${file.stamp}"
            CodedIndex.build(wubiTable, file, JvmFiles(dir), "merged.wubi.ymc", key)
            // OpenCC's tables as the app ships them, for `@simplifier opencc`
            val learn = File(parity.canonicalFile.parentFile.parentFile.parentFile, "app/src/main/assets/learn")
            for (name in listOf("TSCharacters.txt", "STCharacters.txt")) File(learn, name).copyTo(File(files, "learn/$name"), overwrite = true)
            // 五笔拼音 over the 五笔 fixture: its own options and lookup are what differ
            // 五笔 98's as its 86's: which table a word was learned in is what differs
            val tables = listOf("wubi" to "wbx", "wubi" to "wbpy", "wubi" to "wbx98", "wubi" to "wbpy98", "cangjie" to "cj", "zrm" to "zrm", "erbi" to "erbi")
            for ((from, to) in tables) {
                File(parity, "table/$from.data").copyTo(File(files, "${InputMethodCatalog.TABLE_DIR}/$to.data"), overwrite = true)
            }
            for (n in CASES.indices) {
                val script = Script(Random(SEED + n), parity).also { CASES[n](it) }.lines
                val out = StringBuilder()
                val offers = Offers(Random(SEED + n))
                val shown = Shown(Random(SEED + n))
                EngineDump.run(data, files, script.asSequence().flatMap { offers.acted(out) + shown.named(it, out) }, out)
                File(dir, "case-$n.tsv").writeText(out.toString())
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

    /**
     * At recording, a table's word offer acted on now and then as soon as one is shown, as its keyboard tells it: shown,
     * one of its words remembered (the field ending with it, as the session wrote it), the word remembered undone.
     */
    private class Offers(private val random: Random) {
        fun acted(out: CharSequence): List<String> {
            val at = out.lastIndexOf("\n=\t")
            if (at < 0) return emptyList()
            val action = out.substring(out.lastIndexOf("\n", at - 1) + 1, at).split('\t')
            if (action[0] != "e" && action[0] != "i") return emptyList()
            val shown = out.substring(at + 1).lines()
            val offer = shown.firstOrNull { it.startsWith("wo\t") }?.split('\t')
            val remembered = shown.firstOrNull { it.startsWith("rm\t") }?.substring(3)
            fun e(payload: String) = "e\t${action[1]}\t${EngineEvent.CHAR}\t${Keyboard.REMEMBER}\t1\t$payload"
            return when {
                remembered != null && random.nextInt(3) == 0 -> listOf(e("unremember\t$remembered"))
                offer != null && random.nextInt(3) != 0 -> {
                    val i = random.nextInt((offer.size - 2) / 2)
                    listOfNotNull(e("shown\t${offer[1]}").takeIf { random.nextInt(4) != 0 }, e("remember\t${offer[1]}\t$i\t${offer[2 + 2 * i]}"))
                }
                else -> emptyList()
            }
        }
    }

    /**
     * At recording, a [Script.SHOWN] line made a key the host sends with the text it showed ([Action.Shown]): the last
     * candidates' text at the index, the one beside it (moved since), or one no longer shown.
     */
    private class Shown(private val random: Random) {
        fun named(line: String, out: CharSequence): String {
            if (!line.startsWith(Script.SHOWN)) return line
            val (im, event, index) = line.split('\t').drop(1)
            val at = out.lastIndexOf("\n=\t")
            val shown = if (at < 0) emptyList() else out.substring(at + 1).lines().firstOrNull { it.startsWith("c\t") }?.split('\t')?.drop(1).orEmpty()
            val i = index.toInt().coerceAtMost(maxOf(0, shown.size - 1))
            val (arg, text) = when {
                shown.isEmpty() || random.nextInt(6) == 0 -> i to "不"
                random.nextInt(3) == 0 && shown.size > 1 -> (if (i == 0) 1 else i - 1) to shown[i]
                else -> i to shown[i]
            }
            return "e\t$im\t$event\t$arg\t1\tshowntext\t$text"
        }
    }

    /** A user on one input method's keyboards: syllables typed as each keyboard sends them, picked, long-pressed. */
    private class Script(private val random: Random, private val parity: File) {
        companion object {
            /** A key with the text shown at its index, made by [Shown] at recording: `#shown im event index`. */
            const val SHOWN = "#shown"
        }

        val lines = ArrayList<String>()
        private var uptime = 1_000L
        private var at = 1_765_000_000_000L
        var im = InputMethodCatalog.PINYIN

        /** Each syllable's keys as event codes, empty where the keyboard cannot type it. */
        var keys: (String) -> List<Int> = { s -> s.map { it.code } }
        var event = EngineEvent.CHAR

        /** What a key carries ([SessionDump.action]'s fields), if anything. */
        var payload: (Int) -> String? = { null }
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

        fun e(event: Int, arg: Int = 0, learning: Boolean = true, carried: String? = null) {
            tick()
            lines += "e\t$im\t$event\t$arg\t${if (learning) 1 else 0}" + carried?.let { "\t$it" }.orEmpty()
        }

        private fun type(sentence: List<String>) {
            val learning = r(15) != 0
            for (s in sentence) {
                for (k in keys(s)) {
                    e(event, k, learning, payload(k))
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

        /** [steps] sentences typed and ended, [between] before each (last, for a trailing lambda), [typed] once each is typed. */
        fun typing(steps: Int, typed: () -> Unit = {}, between: () -> Unit = {}) {
            repeat(steps) {
                between()
                type(if (r(10) < 7) pool.random(random) else sentence())
                typed()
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

        /** A glide through [word]'s keys on QWERTY or the nine keys, wobbling; none under two keys. */
        fun glide(word: String, nine: Boolean = false) {
            val at = word.mapNotNull { (if (nine) NINE_AT else QWERTY_AT)[it.lowercaseChar()] }
            if (at.size < 2) return
            val points = ArrayList<Pair<Double, Double>>()
            for ((i, p) in at.withIndex()) {
                if (i == 0) {
                    points += p
                    continue
                }
                val (px, py) = at[i - 1]
                for (s in 1..4) points += (px + (p.first - px) * s / 4) to (py + (p.second - py) * s / 4)
            }
            fun wobble() = random.nextDouble(-0.15, 0.15)
            val path = points.joinToString(",") { (x, y) -> String.format(Locale.ROOT, "%.2f,%.2f", x + wobble(), y + wobble()) }
            tick()
            lines += "g\t$im\t$path\t${if (nine) "#" else "@"}\t${if (r(6) == 0) 1 else 0}\t0"
        }

        private var piece = 0

        /** The handwriting pad's reading of [chars], best first, shown or not; a new stroke group now and then. */
        fun ink(chars: List<String>, shown: Boolean = r(8) != 0) {
            if (r(3) == 0) piece++
            val scores = chars.map { -r(17) / 4.0 }.sortedDescending()
            tick()
            lines += "i\t$im\t${if (shown) 1 else 0}\t$piece" + chars.zip(scores).joinToString("") { (c, s) -> "\t${SessionDump.esc(c)}\t$s" }
        }

        /** Pinyin typed into a table's lookup after [key] (its 拼 key or [Keyboard.LOOKUP]), then a pick. */
        fun lookUp(key: Int) {
            e(EngineEvent.CHAR, key)
            for (c in List(1 + r(2)) { SYLLABLES[r(SYLLABLES.size)] }.joinToString("")) e(EngineEvent.CHAR, c.code)
            e(EngineEvent.PICK, r(3))
        }

        /** A held candidate's card, as typed or turned to a page, and a word card's row tapped. */
        fun cards() {
            val text = listOf("*", "*", "+", "不").random(random)
            lines += "?card\t$im\t${r(5)}\t$text\t${if (r(3) == 0) 1 else 0}"
            if (r(3) == 0) lines += "?charcard\t" + listOf("东", "東", "一", "个", "不").random(random) + listOf("", "\tdong1", "\tyi2", "\tge?").random(random)
        }

        /** 往后排 by the keyboard's long press or the door, or a key sent with the text it was shown ([SHOWN]). */
        fun demoting() {
            val i = r(5)
            when (r(8)) {
                0, 1 -> e(EngineEvent.DEMOTE, i)
                2 -> e(EngineEvent.UNDEMOTE, i)
                3 -> lines += "!demote\t$im\t$i\t*"
                4 -> lines += "!undemote\t$im\t$i\t*"
                5 -> lines += "?offers\t$im\t$i"
                else -> {
                    val event = listOf(EngineEvent.PICK, EngineEvent.DEMOTE, EngineEvent.UNDEMOTE, EngineEvent.PIN).random(random)
                    tick()
                    lines += "$SHOWN\t$im\t$event\t${r(8)}"
                }
            }
        }

        /** Up to four characters of the fixture's, as the pad reads them. */
        fun inkChars() = List(r(5)) { Character.toString(0x4e00 + r(180)) }

        /** Table [name] of lib/engine-rs/parity/table. */
        fun table(name: String) = TableDictionary(CodeTable.load(ByteBuffer.wrap(File(parity, "table/$name.data").readBytes())))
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

        const val EMOJI ="一\t😀 😁\n丁\t👍\n七\t🔥\n"
        const val CHAIZI = "yiyi\t一 丁 七\ndade\t三 上\nshi\t丄 丅\n"

        val OWN = listOf("qwe", "rty", "uio", "p", "asd", "fgh", "jkl", "zxc", "vbn", "m")

        // key centres in key widths, rows 1.4 high, as GlideLayout's QWERTY and nineKeys() place them
        const val ROW = 1.4
        val QWERTY_AT: Map<Char, Pair<Double, Double>> = listOf("qwertyuiop", "asdfghjkl", "zxcvbnm").flatMapIndexed { r, row ->
            row.mapIndexed { i, c -> c to (listOf(0.0, 0.5, 1.5)[r] + i + 0.5 to ROW * (r + 0.5)) }
        }.toMap()
        val NINE_AT: Map<Char, Pair<Double, Double>> = ('2'..'9').flatMap { d ->
            val k = d - '1'
            NineKeyLetters.STANDARD.letters(d).map { it to (k % 3 + 0.5 to ROW * (k / 3 + 0.5)) }
        }.toMap()

        // 笔画's patterns as typed: strokes (h s p n z), `*` any stroke, `'` the next character's
        val STROKE_PATTERNS = listOf("h", "s", "p", "n", "z", "hs", "hh", "sp", "pn", "hz", "hsp", "hhs", "spn", "h*", "*s", "hs'h", "h'p", "hspnz")

        fun strokeKey(c: Char): Int = when (c) {
            StrokeKeys.WILDCARD -> StrokeKeys.ANY
            StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
            else -> StrokeKeys.CHARS[Strokes.KEYS.indexOf(c)]
        }.code

        // each table and its file among the goldens'
        val TABLES = listOf(
            InputMethodCatalog.WUBI to "wubi", InputMethodCatalog.CANGJIE to "cangjie", InputMethodCatalog.ZIRANMA to "zrm",
            InputMethodCatalog.ERBI to "erbi", InputMethodCatalog.WUBI_PINYIN to "wubi",
        )

        val ADDS = listOf("佛系" to "fo'xi", "躺平" to "tang'ping", "打工人" to "da'gong'ren", "一丁" to "yi'ding", "上下" to "shang'xia")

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
            // 笔画 on its keyboard with offers, its own order and offers off, habits off; then 笔画筛选 while composing
            { s ->
                s.set("settings")
                s.im = InputMethodCatalog.STROKE
                s.keys = { w -> w.map(::strokeKey) }
                s.words(STROKE_PATTERNS)
                // a field started on 笔画 makes its word buckets in place; else a thread of their own races the keys
                s.lines += "@context\t${s.im}\ton\t\ts\t-"
                s.typing(50)
                s.set("table\t${EngineSettings.STROKE_GROUP}:order=0,offer=0", "settings")
                s.typing(25)
                s.lines += "!habits\toff"
                s.typing(20)
                s.lines += "!habits\ton"
                s.set("table\t-", "page\t4", "settings")
                s.typing(15)
                s.lines += "!list\tTABLE_BLOCKS"
                fun filtered(keys: (String) -> List<Int>): (String) -> List<Int> =
                    { w -> keys(w) + if (s.r(3) == 0) List(1 + s.r(3)) { Keyboard.STROKES.first + s.r(Strokes.KEYS.length) } else emptyList() }
                s.letters(InputMethodCatalog.PINYIN)
                s.words(SYLLABLES)
                s.keys = filtered(s.keys)
                s.typing(40)
                s.grouped(InputMethodCatalog.T9) { c -> NineKeyLetters.STANDARD.key(c).code }
                s.keys = filtered(s.keys)
                s.typing(30)
                val wubi = s.table("wubi")
                s.letters(InputMethodCatalog.WUBI)
                s.words((0 until wubi.size).map(wubi::code).filter { it.isNotEmpty() && it[0] in wubi.keys }.distinct())
                s.keys = filtered(s.keys)
                s.typing(25)
            },
            // the tables: their codes, cut short, glided and looked up, offers, settings, habits off; their doors
            { s ->
                s.set("settings")
                val texts = ArrayList<String>()
                for ((im, name) in TABLES) {
                    val t = s.table(name)
                    val codes = (0 until t.size).map(t::code).filter { it.isNotEmpty() && it[0] in t.keys }.distinct()
                    texts += (0 until t.size).map(t::text)
                    s.letters(im)
                    s.words(codes.map { c -> if (s.r(4) == 0) c.take(1 + s.r(c.length)) else c })
                    s.lines += "?tablekeyboard\t$im"
                    s.typing(22) {
                        when (s.r(8)) {
                            0, 1 -> s.glide(codes[s.r(codes.size)] + codes[s.r(codes.size)])
                            2 -> s.lookUp(if (im == InputMethodCatalog.WUBI) 'z'.code else Keyboard.LOOKUP)
                            else -> Unit
                        }
                    }
                    s.lines += "?tablekeys\t$im"
                    s.lines += "?tablekeyboard\t$im"
                }
                val ims = TABLES.map { it.first }
                // a table cuts short words of three or four of its characters more than of two
                val chars = texts.filter { it.codePointCount(0, it.length) == 1 }.distinct()
                fun sameCodes() {
                    val asked = List(30) { if (s.r(8) == 0) ADDS[s.r(ADDS.size)].first else List(2 + s.r(3)) { chars[s.r(chars.size)] }.joinToString("") }
                    val among = ims.shuffled(Random(s.r(1000))).take(1 + s.r(ims.size))
                    s.lines += "?samecodes\t${among.joinToString(",")}\t" + asked.joinToString("\t") { SessionDump.esc(it) }
                }
                repeat(6) { sameCodes() }
                for ((w, py) in ADDS) s.lines += "@addword\t$w\t$py"
                repeat(6) { sameCodes() }
                s.set(
                    "table\tWubi:auto=0,hint=0,order=1,labels=Roots,offer=1", "table\tCangjie:labels=Names,order=1",
                    "table\tErbi:offer=0,hint=1", "table\tZiranma:auto=1,order=0", "settings",
                )
                for ((im, name) in TABLES.take(4)) {
                    val t = s.table(name)
                    s.letters(im)
                    s.words((0 until t.size).map(t::code).filter { it.isNotEmpty() && it[0] in t.keys }.distinct())
                    s.lines += "?tablekeyboard\t$im"
                    s.typing(12)
                }
                s.lines += "!habits\toff"
                repeat(3) { sameCodes() }
                s.letters(InputMethodCatalog.WUBI)
                s.typing(10)
                s.lines += "!habits\ton"
                s.lines += "!list\tTABLE_BLOCKS"
                s.lines += "!resettableorder\t${InputMethodCatalog.WUBI}"
                s.set("table\t-", "settings")
                for ((im, _) in TABLES) s.lines += "@make\t$im"
                repeat(3) { sameCodes() }
                s.typing(10)
            },
            // glides on pinyin, the nine keys, 双拼, English and a table; the handwriting pad's readings over them and 笔画
            { s ->
                s.set("settings")
                fun syllables() = List(1 + s.r(3)) { SYLLABLES[s.r(SYLLABLES.size)] }.joinToString("")
                fun pad() {
                    if (s.r(5) == 0) s.lines += "?inkended" else s.ink(s.inkChars())
                }
                s.letters(InputMethodCatalog.PINYIN)
                s.words(SYLLABLES)
                s.typing(40) {
                    when (s.r(4)) {
                        0, 1 -> s.glide(syllables())
                        2 -> pad()
                        else -> Unit
                    }
                }
                s.grouped(InputMethodCatalog.T9) { c -> NineKeyLetters.STANDARD.key(c).code }
                s.typing(25) { if (s.r(2) == 0) s.glide(syllables(), nine = true) else if (s.r(3) == 0) pad() }
                val scheme = EngineSettings.SCHEMES.getValue("Ziranma")
                s.set("shuangpin\tZiranma", "settings")
                s.im = InputMethodCatalog.SHUANGPIN
                s.keys = { syl -> scheme.encode(Syllables.id(syl))?.map { it.code }.orEmpty() }
                s.typing(20) {
                    if (s.r(2) == 0) s.glide(List(1 + s.r(2)) { scheme.encode(Syllables.id(SYLLABLES[s.r(SYLLABLES.size)])).orEmpty() }.joinToString(""))
                }
                s.letters(InputMethodCatalog.ENGLISH)
                s.words(ENGLISH.map { "$it " })
                s.typing(30) { if (s.r(2) == 0) s.glide(ENGLISH[s.r(ENGLISH.size)]) else if (s.r(4) == 0) pad() }
                val wubi = s.table("wubi")
                val codes = (0 until wubi.size).map(wubi::code).filter { it.isNotEmpty() && it[0] in wubi.keys }.distinct()
                s.letters(InputMethodCatalog.WUBI)
                s.words(codes)
                s.typing(20) { if (s.r(3) == 0) s.glide(codes[s.r(codes.size)]) else if (s.r(2) == 0) pad() }
                s.im = InputMethodCatalog.STROKE
                s.keys = { w -> w.map(::strokeKey) }
                s.words(STROKE_PATTERNS)
                // a field started on 笔画 makes its word buckets in place; else a thread of their own races the keys
                s.lines += "@context\t${s.im}\ton\t\ts\t-"
                s.typing(20) { if (s.r(2) == 0) pad() }
                s.letters(InputMethodCatalog.PINYIN)
                s.words(SYLLABLES)
                s.lines += "!habits\toff"
                s.typing(15) { if (s.r(2) == 0) pad() else s.glide(syllables()) }
                s.lines += "!habits\ton"
                s.lines += "?inkended"
            },
            // 往后排 and keys sent with the text shown: pinyin, the nine keys, 双拼 with taps placed (简拼 off and its
            // unpaired slips, then each switch back), the tables with 五笔 98 on and off again, and 笔画
            { s ->
                s.set("page\t4", "settings")
                s.letters(InputMethodCatalog.PINYIN)
                s.typing(90, typed = s::demoting)
                s.lines += "!list\tDEMOTED"
                s.lines += "!overview"
                s.grouped(InputMethodCatalog.T9) { c -> NineKeyLetters.STANDARD.key(c).code }
                s.typing(30, typed = s::demoting)
                val scheme = EngineSettings.SCHEMES.getValue("Xiaohe")
                s.im = InputMethodCatalog.SHUANGPIN
                // now and then a key beside the one meant, each tapped mid-key or off its middle
                s.keys = { syl ->
                    scheme.encode(Syllables.id(syl))?.map { c ->
                        val near = TouchBoxes.QWERTY.touch(c, 0f, 0f)?.near.orEmpty()
                        (if (near.isNotEmpty() && s.r(4) == 0) near[s.r(near.size)].char else c).code
                    }.orEmpty()
                }
                s.payload = { k ->
                    val dx = listOf(0f, 0.2f, -0.2f, 0.45f, -0.45f)[s.r(5)]
                    TouchBoxes.QWERTY.touch(k.toChar(), 0f, 0f)?.copy(dx = dx)?.let { "key\t${k.toChar()}\t0\t-\t${it.text()}" }
                }
                s.set("shuangpin\tXiaohe", "abbrev\toff", "unpairedslips\ton", "settings")
                s.typing(50, typed = s::demoting)
                s.set("abbrev\ton", "settings")
                s.typing(20)
                s.set("abbrev\toff", "unpairedslips\toff", "settings")
                s.typing(20)
                s.payload = { null }
                s.set("abbrev\ton", "settings")
                val wubi = s.table("wubi")
                val codes = (0 until wubi.size).map(wubi::code).filter { it.isNotEmpty() && it[0] in wubi.keys }.distinct()
                s.words(codes)
                for (im in listOf(InputMethodCatalog.WUBI, InputMethodCatalog.CANGJIE)) {
                    s.letters(im)
                    if (im == InputMethodCatalog.CANGJIE) {
                        val t = s.table("cangjie")
                        s.words((0 until t.size).map(t::code).filter { it.isNotEmpty() && it[0] in t.keys }.distinct())
                    }
                    s.typing(35, typed = s::demoting)
                }
                s.letters(InputMethodCatalog.WUBI)
                s.words(codes)
                s.set("wubi98\ton", "settings")
                s.typing(35, typed = s::demoting)
                s.letters(InputMethodCatalog.WUBI_PINYIN)
                s.typing(15, typed = s::demoting)
                s.lines += "!list\tDEMOTED"
                s.set("wubi98\toff", "settings")
                s.letters(InputMethodCatalog.WUBI)
                s.typing(15, typed = s::demoting)
                s.im = InputMethodCatalog.STROKE
                s.keys = { w -> w.map(::strokeKey) }
                s.words(STROKE_PATTERNS)
                s.lines += "@context\t${s.im}\ton\t\ts\t-"
                s.typing(40, typed = s::demoting)
                s.lines += "!list\tDEMOTED"
                s.lines += "!removeitems\tDEMOTED"
                s.lines += "!overview"
                s.typing(10, typed = s::demoting)
            },
            // learning read through OpenCC's tables: traditional text before what is typed; then without them again
            { s ->
                s.set("simplifier\topencc", "userdir\t11", "settings")
                s.letters(InputMethodCatalog.PINYIN)
                for (before in listOf("東亞", "個業", "書與樂", "親臨", "兩個")) {
                    s.lines += "@context\t${s.im}\ton\t$before\ts\t-"
                    s.typing(12)
                }
                s.lines += "?charsyl\t東\t亞\t個\t萬\t万"
                s.lines += "!overview"
                s.set("simplifier\t-", "reopen")
                s.lines += "?charsyl\t東\t亞"
                for (before in listOf("東亞", "書與樂")) {
                    s.lines += "@context\t${s.im}\ton\t$before\ts\t-"
                    s.typing(8)
                }
            },
            // held candidates' cards: pinyin with 候选词注音 off, pinyin and zhuyin, its stroke lookups; zhuyin's keyboard; 双拼
            { s ->
                s.set("settings")
                s.letters(InputMethodCatalog.PINYIN)
                s.typing(20, typed = s::cards)
                for (w in listOf("uyiyi", "udade")) {
                    w.forEach { s.e(EngineEvent.CHAR, it.code) }
                    repeat(3) { s.cards() }
                    s.e(EngineEvent.PICK, 0)
                }
                s.set("reading\tPINYIN", "settings")
                s.typing(20, typed = s::cards)
                s.set("reading\tZHUYIN", "settings")
                s.typing(20, typed = s::cards)
                s.set("reading\tOFF", "settings")
                s.im = InputMethodCatalog.ZHUYIN_NINE
                s.keys = { syl -> zhuyinNine(syl).orEmpty() }
                s.typing(15, typed = s::cards)
                val scheme = EngineSettings.SCHEMES.getValue("Ziranma")
                s.set("shuangpin\tZiranma", "settings")
                s.im = InputMethodCatalog.SHUANGPIN
                s.keys = { syl -> scheme.encode(Syllables.id(syl))?.map { it.code }.orEmpty() }
                s.typing(15, typed = s::cards)
            },
            // a merged dictionary: typed, its words added and removed (no learning forgotten), habits off; in 五笔 its
            // words under longer codes, habits on and off; then gone again
            { s ->
                // remade: only an engine made with the additions reads them again
                s.set("dictionary\tmerged.ymd", "dictionaries\tmade-up", "indexes\ton", "reopen", "settings")
                s.letters(InputMethodCatalog.PINYIN)
                s.words(MERGED.map { it.split(' ')[1].replace('\'', ' ') }.flatMap { it.split(' ') }.distinct())
                s.typing(40)
                s.lines += "@addword\t打架\tda jia"
                s.lines += "@addword\t中间\tzhong jian"
                s.lines += "?words\tADDED"
                s.lines += "@removewords\tADDED\tall"
                s.lines += "?counts"
                s.lines += "?words\tLEARNED"
                s.lines += "!habits\toff"
                s.typing(15)
                s.lines += "!habits\ton"
                val wubi = s.table("wubi")
                s.letters(InputMethodCatalog.WUBI)
                s.words(tableWords(wubi).mapNotNull(wubi::encode).flatMap { c -> (1..c.length).map(c::take) }.distinct())
                s.typing(25)
                s.lines += "!habits\toff"
                s.typing(10)
                s.lines += "!habits\ton"
                s.set("dictionary\t-", "dictionaries\t", "reload")
                s.typing(10)
                s.letters(InputMethodCatalog.PINYIN)
                s.typing(10)
                s.lines += "?counts"
            },
        )

        // words of the 五笔 fixture's characters, none its own: under longer codes once indexed
        fun tableWords(wubi: TableDictionary): List<String> {
            val chars = (0 until wubi.size).map(wubi::text).filter { it.length == 1 }.distinct().take(12)
            return chars.windowed(2).map { it.joinToString("") } + chars.chunked(3).map { it.joinToString("") }
        }

        // the merged dictionary's lines (text, syllables, score)
        val MERGED = listOf(
            "打架 da'jia 0.0", "大哥 da'ge -0.5", "中国人 zhong'guo'ren 0.0", "世界 shi'jie -1.0", "你们 ni'men 0.0",
            "来了 lai'le -0.2", "中间 zhong'jian 0.0", "西安 xi'an -0.3", "长江 chang'jiang 0.0", "他说 ta'shuo -0.1",
        )

        /** A case's script back from its dump: the lines it echoed. */
        fun scriptOf(dump: String) = dump.lineSequence().filter { it.isNotEmpty() && (it[0] in "@?!" || it.length > 1 && it[0] in "egi" && it[1] == '\t') }
    }
}
