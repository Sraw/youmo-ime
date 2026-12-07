/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Assume.assumeFalse
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * The Rust host's golden files (lib/engine-rs/parity/host, held line for line by `cargo test`'s tests/host_dump.rs):
 * [HostDump] scripts through the Kotlin [org.fcitx.fcitx5.android.host.HostCore] on the Rust engine. `-Pparity.record=true`
 * writes them anew; otherwise the Kotlin core is held to them too.
 */
class HostDumpTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val dump = HostDump(parity, parity.canonicalFile.parentFile.parentFile.parentFile)
    private val dir = File(parity, "host")

    @Test
    fun kotlinHostCoreTellsAsTheGoldenFilesSay() {
        val cases = HAND + List(RANDOM) { randomScript(Random(SEED + it)) }
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            dir.listFiles { f -> f.name.startsWith("case-") }?.forEach { it.delete() }
            cases.forEachIndexed { n, script -> File(dir, "case-$n.tsv").writeText(dump.run(script.lines().map { it.trim() }.filter { it.isNotEmpty() }.joinToString("\n"))) }
        }
        for (n in cases.indices) {
            val expected = File(dir, "case-$n.tsv").readText()
            val script = expected.lines().filter { it.startsWith("@") || it.startsWith("> ") || it.startsWith("? ") || it.startsWith("tick ") }
            assertEquals("case-$n", expected, dump.run(script.joinToString("\n")))
        }
    }

    // the host door (UniFFI's RustHost), as the app is to call it: the same files hold it
    @Test
    fun rustHostTellsAsTheGoldenFilesSay() {
        // the files are being written by the other test, in an order JUnit does not promise
        assumeFalse(System.getProperty("parity.record") == "true")
        val rust = RustHostDump(parity, parity.canonicalFile.parentFile.parentFile.parentFile)
        val files = dir.listFiles { f -> f.name.startsWith("case-") }.orEmpty()
        assertEquals("the host cases", HAND.size + RANDOM, files.size)
        for (n in files.indices) {
            val expected = File(dir, "case-$n.tsv").readText()
            val script = expected.lines().filter { it.startsWith("@") || it.startsWith("> ") || it.startsWith("? ") || it.startsWith("tick ") }
            assertEquals("case-$n", expected, rust.run(script.joinToString("\n")))
        }
    }

    private companion object {
        const val SEED = 20261207
        const val RANDOM = 12

        const val OPEN = "> activate 1\n> caps 34\n> focus 1\ntick 2000"

        val HAND = listOf(
            // pinyin: typed, picked, punctuation, 中英 toggled, a field left with what is typed
            """
            $OPEN
            > type ni
            ? candidates 0 5
            > select 1
            > type nihao
            > key 65288 0
            > key 32 0
            > key 44 0
            > key 46 0
            > type hao
            > key 65293 0
            > toggle
            ? im
            > type ab
            > toggle
            > type ni
            > focus 0
            > focus 1
            ? empty
            """,
            // switching: the group set, enumerate, the name shown then gone, another field
            """
            $OPEN
            > ims engine-pinyin,keyboard-us,engine-wubi,engine-stroke
            ? profile
            > enumerate 1
            tick 10
            tick 3000
            > enumerate 0
            > im engine-wubi
            > switch engine-stroke
            ? im
            > activate 2
            > focus 1
            ? im
            > deactivate 2
            > activate 1
            > focus 1
            ? im
            """,
            // a password field: no preedit, English, back to pinyin after
            """
            > activate 1
            > caps 8
            > focus 1
            ? im
            > type abc1
            > focus 0
            > caps 34
            > focus 1
            ? im
            > type ni
            > focusoutin
            """,
            // the status area: 简繁 on, then 全角 and 中文标点 off
            """
            @chttrans engine-pinyin
            $OPEN
            ? status
            > type nihao
            > action 3
            > select 0
            > action 3
            > action 2
            > type ab12
            > action 2
            > action 1
            > key 44 0
            > key 46 0
            > action 1
            > key 70 5
            > key 46 4
            > key 44 0
            ? punc
            ? startpunc
            """,
            // half width after a letter or number
            """
            @halfwidth 1
            $OPEN
            > key 49 0
            > key 44 0
            > key 46 0
            > type ni
            > key 44 0
            > key 32 0
            > key 44 0
            """,
            // quick input: code shown above, filtered, picked; its long press's actions
            """
            $OPEN
            > quick
            > type a
            > select 0
            > quick
            > type wzz
            > key 65288 0
            ? candidates 0 4
            ? actions 0
            ? actions 1
            > select 1
            > quick
            > select 2
            > quick
            > type sm
            > select 0
            > quick
            > type m
            > key 65307 0
            ? empty
            > caps 8
            > quick
            > type wz
            > select 0
            """,
            // Unicode: by name, picked
            """
            $OPEN
            > unicode
            > type smile
            ? candidates 0 3
            > select 0
            > unicode
            > type U+4e00
            > select 0
            """,
            // the hardware keyboard's window: paged, moved, Unicode's vertical
            """
            $OPEN
            > paging 1
            > type ni
            > page 1
            > page -1
            > key 65364 0
            > key 32 0
            > unicode
            > type cat
            > paging 0
            > type a
            """,
            // 五笔: codes, a word offer after a pause, space
            """
            @options [Wubi]\nAutoSelect=False
            $OPEN
            > im engine-wubi
            > type wqiy
            > key 32 0
            > type vbg
            tick 1500
            > key 32 0
            > type kkkk
            ? candidates 0 5
            > select 1
            > type jjad
            > key 65293 0
            """,
            // the options: page size, 双拼's scheme changed, 候选词注音
            """
            $OPEN
            > options PageSize=3
            > type ni
            > options PageSize=5\nCandidateReading=Tone
            > reset
            > im engine-shuangpin
            > options ShuangpinProfile=Ziranma
            > type ni
            > key 32 0
            """,
            // the cursor, 清除 keys, commit the code, predictions dropped
            """
            $OPEN
            > type nihaoni
            > cursor 2
            > key 65361 0
            > key 65363 0
            > commitcode
            > type ni
            > select 0
            > droppred
            > type hao
            > reset drop
            ? empty
            > key 65307 0
            """,
            // English and 笔画
            """
            $OPEN
            > im keyboard-us
            > type the yo
            > key 32 0
            > select 0
            > im engine-stroke
            > type hspn
            ? candidates 0 3
            > key 32 0
            """,
            // keys unfocused, released, virtual, timed
            """
            > activate 1
            > caps 2
            > type n
            > focus 1
            > key 110 0 virtual ts=5
            > key 110 0 up ts=6
            > key 65505 1
            > key 65505 1 up
            > key 97 1
            > key 65293 1
            > deactivate 1
            > type n
            """,
            // uat/'s host cases (HostReplayUatTest), on the fixture: a mark after a sentence, after a digit, a field left
            // with pinyin and with English composing, a page, a password field, a traditional pick, quick input first
            """
            @chttrans engine-pinyin
            $OPEN
            > type nihao
            > key 44 0
            > key 46 0
            > type 3
            > key 46 0
            > type nihao
            > focus 0
            > focus 1
            > im keyboard-us
            > type wor
            > focus 0
            > focus 1
            > key 32 0
            > im engine-pinyin
            > type shi
            > key 65366 0
            > key 65365 0
            > key 61 0
            > key 45 0
            > select 0
            > type ta
            > quick
            > type sm
            > select 0
            > caps 8
            > type abc
            > key 65293 0
            """,
            // KeyPipelineContractTest: quotes reset, a temp mode takes every key and leaves on focus out, reset and
            // switch; full width's space; Ctrl+. only on a Chinese input method; a release back with its timestamp
            """
            $OPEN
            > key 34 0
            > key 34 0
            > key 34 0
            > reset
            > key 34 0
            > quick
            > key 110 0
            > key 65288 0
            > focus 0
            > focus 1
            > quick
            > type a
            > reset
            > quick
            > im keyboard-us
            > im engine-pinyin
            > action 2
            > key 32 0
            > key 65 1
            > type ni
            > key 32 0
            > action 2
            > im keyboard-us
            > key 46 4
            > key 46 0
            > im engine-pinyin
            > key 46 4
            > key 46 0
            > key 97 0 up ts=42
            > key 65507 4 ts=43
            > key 65507 4 up ts=44
            """,
            // commit filters in order: punctuation, full width, traditional; the output filter over a segmented preedit
            """
            @chttrans engine-pinyin
            $OPEN
            > action 2
            > type shi
            > key 44 0
            > type ta
            > select 0
            > type shide
            ? shown 亚产临
            > cursor 1
            > key 65288 0
            > key 65293 0
            > action 3
            ? shown 亚产临
            > type shi
            > key 32 0
            > action 2
            > caps 2
            > type taxi
            > focusoutin
            """,
            // the group's name shown for a moment on a switch, and a 30 ms one on a new group; English's own field
            """
            $OPEN
            > ims keyboard-us,engine-pinyin,engine-wubi
            tick 10
            tick 40
            > toggle
            tick 990
            tick 20
            > key 32 0
            tick 2000
            > ims engine-pinyin
            tick 30
            > enumerate 1
            > activate 3
            > caps 2
            > focus 1
            > type n
            > deactivate 3
            > activate 1
            > focus 1
            ? profile
            """,
            // English's space after a word moved behind the mark typed next (DeleteSurrounding)
            """
            $OPEN
            > ims engine-pinyin,keyboard-us,engine-wubi
            > im keyboard-us
            > type hello
            > key 32 0 virtual
            > type ,
            > type the
            > key 32 0 virtual
            > type .
            > key 65288 0 virtual
            > type ab
            > key 32 0 virtual
            > key 32 0
            > type ab
            > key 32 0 virtual
            > focus 0
            > focus 1
            > type ?
            """,
            // 五笔's offer of what was typed a character at a time, as the platform drives it: the field's text told
            // to the engines, the strip shown, a word tapped and taken back, the next offer after the field's text
            """
            $OPEN
            > ims engine-pinyin,keyboard-us,engine-wubi
            > im engine-wubi
            > context lS
            > type ig ih je
            > key 32 0
            > offershown 1
            > remember 1 0 丳丨
            > unremember 丳丨 jvnc
            > type ig ih je
            > key 32 0
            > context l 丳丨
            > remember 2 0 丳丨丳丨
            > remember 9 0 丳丨
            > type jvnc
            ? candidates 0 3
            > key 32 0
            > context - 
            > type ig ih
            > key 32 0
            """,
            // a candidate's long press: acted on through the engine (past the first page, never shown) and through the
            // panel (置顶); quick input refreshed; the layout's own keys told, typed through
            // (its abc key in quick input, mno ghi in pinyin) and taken back; the module files read anew (半角 after a digit on, 繁體
            // off, the user's own entries gone from the open list) and back; the modules' files; the timers
            """
            @chttrans engine-pinyin
            $OPEN
            ? due
            > type ni
            ? actions 0
            > act 0 $PAST
            ? candidates 0 3
            > act 7 $NEVER
            ? candidates 0 3
            > candaction 5 $PIN 乭
            > candaction 0 $PIN 不是它
            > act 9 $PIN
            > key 65307 0
            > type ni
            ? candidates 0 3
            > key 65307 0
            > quick
            > requick
            > type sm
            > requick
            > key 65307 0
            > ownkeys abc,def,ghi,jkl,mno,pq rs,tuv,wxyz
            > quick
            > type sm
            > key 16840768 0
            > key 65307 0
            > key 16840772 0
            > key 16840770 0
            ? candidates 0 3
            > key 65307 0
            > ownkeys abc,def,ghi,jkl,mno,pq rs,tuv,wxyz
            > ownkeys -
            > quick
            > key 16840768 0
            > key 65307 0
            > key 16840772 0
            > key 16840770 0
            ? candidates 0 3
            > key 65307 0
            > quick
            > type wz
            > reload 1 - 0
            ? shown 国
            > key 65307 0
            > type 3
            > key 44 0
            > reload 0 engine-pinyin 1
            ? shown 国
            > quick
            > type wz
            > key 65307 0
            > type ni
            > key 32 0
            > action 2
            > action 3
            ? conf conf/punctuation.conf
            ? conf conf/chttrans.conf [Enabled]\nIM=engine-wubi\n# kept
            ? conf conf/none.conf
            > ims engine-pinyin,keyboard-us
            ? due
            tick 10
            ? due
            > toggle
            ? due
            tick 3000
            ? due
            """,
        )

        // the engine's candidate actions: 置顶, never shown, past the first page
        private const val PIN = 11
        private const val NEVER = 13
        private const val PAST = 19

        // the keys the random scripts type: letters weighted, then the editing keys and marks
        private const val LETTERS = "nihaozwgsdeuv"
        private val KEYS = listOf("32 0", "65288 0", "65293 0", "65307 0", "44 0", "46 0", "49 0", "65361 0", "65363 0", "65364 0", "70 5", "46 4")
        private val IMS = listOf("engine-pinyin", "keyboard-us", "engine-wubi", "engine-shuangpin", "engine-stroke", "engine-pinyin#keys")

        @Suppress("CyclomaticComplexMethod")
        fun randomScript(r: Random): String {
            val lines = mutableListOf("@halfwidth ${r.nextInt(2)}", "@chttrans engine-pinyin", "> activate 1", "> caps ${listOf(2, 34, 8, 0).random(r)}", "> focus 1")
            repeat(120) {
                lines += when (r.nextInt(100)) {
                    in 0..49 -> "> type " + String(CharArray(1 + r.nextInt(3)) { LETTERS[r.nextInt(LETTERS.length)] })
                    in 50..64 -> "> key ${KEYS.random(r)}"
                    in 65..72 -> "> select ${r.nextInt(6)}"
                    73 -> "> toggle"
                    74, 75 -> "> im ${IMS.random(r)}"
                    76 -> "> enumerate ${r.nextInt(2)}"
                    77 -> "> action ${1 + r.nextInt(3)}"
                    78 -> "> quick"
                    79 -> "> unicode"
                    80 -> "> focus ${r.nextInt(2)}"
                    81 -> "> reset"
                    82 -> "> paging ${r.nextInt(2)}"
                    83 -> "> page ${if (r.nextBoolean()) 1 else -1}"
                    84 -> "> cursor ${r.nextInt(4)}"
                    85 -> "> commitcode"
                    86 -> "> droppred"
                    87 -> "> activate ${1 + r.nextInt(3)}"
                    88 -> "? candidates ${r.nextInt(3)} 4"
                    89 -> "? empty"
                    90 -> "> focusoutin"
                    91 -> "> caps ${listOf(2, 34, 8).random(r)}"
                    92 -> "> act ${r.nextInt(3)} ${listOf(PIN, NEVER, PAST).random(r)}"
                    else -> "tick ${listOf(10, 300, 1500, 3000).random(r)}"
                }
            }
            return lines.joinToString("\n")
        }
    }
}
