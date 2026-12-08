/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.data.CharLevels.Level
import org.fcitx.fcitx5.android.engine.data.CharLevelsBuilder
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.ReadingSource
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.user.RareChoice
import org.fcitx.fcitx5.android.engine.user.RareChoice.Change
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.ui.rare.RareEdits
import org.fcitx.fcitx5.android.ui.rare.RareEdits.Found
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden files for 生僻字屏蔽 (lib/engine-rs/parity/user/rare-*): a made-up `pinyin.data` whose
 * readings reach every group, a `charlevels.data` of 8,105 ranked characters and their traditional forms, and over
 * them [RareDump]'s lines: levels, grids, choices parsed, changed and written, their gates, and the page's [RareEdits].
 * `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/user/rare-*, read by lib/engine-rs/core/tests/user_rare_parity.rs; mutation cannot see it.
 */
class UserRareParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinHoldsRareCharactersAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "user")
        if (System.getProperty("parity.record") == "true") {
            val made = RareMade(Random(SEED))
            dir.mkdirs()
            File(dir, PINYIN).writeBytes(made.data())
            File(dir, LEVELS).writeBytes(made.levels())
            File(dir, INPUT).writeText(made.script().joinToString("\n", postfix = "\n"))
            File(dir, OUTPUT).writeText(dump(dir))
        }
        // the made-up data and script as the generator and builders make them now: either changed and not recorded fails here
        val made = RareMade(Random(SEED))
        golden.checkBytes(PINYIN, File(dir, PINYIN).readBytes(), made.data())
        golden.checkBytes(LEVELS, File(dir, LEVELS).readBytes(), made.levels())
        golden.check(INPUT, File(dir, INPUT).readLines(), made.script())
        golden.check(OUTPUT, File(dir, OUTPUT).readText().lines(), dump(dir).lines())
    }

    private fun dump(dir: File): String = RareDump.run(
        PinyinData.load(ByteBuffer.wrap(File(dir, PINYIN).readBytes())),
        CharLevels.load(ByteBuffer.wrap(File(dir, LEVELS).readBytes())),
        File(dir, INPUT).readLines(),
    )

    companion object {
        const val SEED = 20261202
        const val PINYIN = "rare-pinyin.data"
        const val LEVELS = "rare-levels.data"
        const val INPUT = "rare-in.txt"
        const val OUTPUT = "rare.tsv"
    }
}

/**
 * Input lines, a kind and a tab first, code points in hex: `O` cps, each one's level; `G` a modulus and cps, the grid
 * whose 扩展 characters count as typed unless a multiple of it, with the cps as others, then its order and searches;
 * `C` a choice's text (`¶` for line breaks, `→` for tabs), changes (`on1`, `gL3+`, `o5201-`, `reset`) and cps it is asked about;
 * `E` a modulus as `G`'s, a choice's text, the page's steps over it (`C`'s changes, `t3` a cell toggled, `s3 5+` cells set,
 * `u2` a step undone, `v2:text` two changes saved into that file) and its searches.
 */
internal object RareDump {

    fun run(data: PinyinData, levels: CharLevels, lines: List<String>): String = buildString {
        for (line in lines) {
            val f = line.split('\t')
            when (f[0]) {
                "O" -> for (cp in cps(f[1])) append("o\t").append(hex(cp)).append('\t').append(levels.of(cp)?.name ?: "-").append('\n')
                "G" -> grid(data, levels, f[1].toInt(), cps(f[2]), f.drop(3), this)
                "C" -> choice(levels, f[1].replace('¶', '\n').replace('→', '\t'), f[2], cps(f[3]), this)
                "E" -> edits(data, levels, f, this)
            }
        }
    }

    private fun cps(s: String) = s.split(' ').filter { it.isNotEmpty() }.map { it.toInt(16) }

    private fun hex(cp: Int) = Integer.toHexString(cp)

    private fun grid(data: PinyinData, levels: CharLevels, mod: Int, others: List<Int>, finds: List<String>, out: StringBuilder) {
        val grid = RareGrid.copy(levels, data.charReadings, others.asSequence()) { it % mod != 0 }
        out.append("G\t").append(grid.size).append('\t').append(grid.unread.joinToString(" ")).append('\t')
            .append(Level.entries.joinToString(" ") { grid.count(it).toString() }).append('\n')
        for (i in 0 until grid.size) {
            out.append("g\t").append(hex(grid.chars[i])).append('\t').append(grid.level(i).name).append('\t').append(grid.spelling(i)).append('\t')
                .append(grid.readings(i).joinToString(" ") { "${Syllables.spelling(it.syllable)}${it.tone}" }).append('\n')
        }
        val sorted = grid.sorted()
        for ((level, cells) in sorted) out.append("s\t").append(level.name).append('\t').append(cells.joinToString(" ")).append('\n')
        for (s in finds) out.append("f\t").append(s).append('\t').append(grid.find(s, sorted).joinToString(" ")).append('\n')
        for (cp in others.take(8)) out.append("i\t").append(hex(cp)).append('\t').append(grid.indexOf(cp)).append('\n')
    }

    private fun change(s: String): Change = when {
        s == "reset" -> Change.Reset
        s.startsWith("on") -> Change.On(s == "on1")
        s.startsWith("g") -> Change.Group(Level.valueOf(s.substring(1, s.length - 1)), s.endsWith("+"))
        else -> Change.One(s.substring(1, s.length - 1).toInt(16), s.endsWith("+"))
    }

    private fun choice(levels: CharLevels, text: String, changes: String, probes: List<Int>, out: StringBuilder) {
        val read = RareChoice.parse(text)
        out.append("C\t").append(read.toString().replace('\n', '¶').replace('\t', '→')).append('\t').append(read == RareChoice.parse(read.format())).append('\n')
        holds(read, levels, probes, out)
        val list = changes.split(',').filter { it.isNotEmpty() }.map(::change)
        val next = try {
            read.with(list, levels)
        } catch (e: IllegalStateException) {
            out.append("w\t!").append(e.message).append('\n')
            return
        }
        out.append("w\t").append(next.format().replace('\n', '¶').replace('\t', '→')).append('\t').append(next == read).append('\n')
        holds(next, levels, probes, out)
    }

    private fun sign(held: Boolean) = if (held) "+" else "-"

    private fun changed(c: Change): String = when (c) {
        is Change.On -> if (c.on) "on1" else "on0"
        is Change.Group -> "g" + c.level.name + sign(c.held)
        is Change.One -> "o" + hex(c.codePoint) + sign(c.held)
        Change.Reset -> "reset"
    }

    private fun found(f: Found): String = when (f) {
        is Found.Cells -> "cells " + f.cells.joinToString(" ")
        is Found.Common -> "common " + hex(f.codePoint)
        is Found.NotOurs -> "notOurs " + hex(f.codePoint)
        is Found.NoCell -> "noCell " + hex(f.codePoint) + " " + f.level.name
    }

    private fun edits(data: PinyinData, levels: CharLevels, f: List<String>, out: StringBuilder) {
        val mod = f[1].toInt()
        val grid = RareGrid.copy(levels, data.charReadings, emptySequence()) { it % mod != 0 }
        fun parsed(s: String) = RareChoice.parse(s.replace('¶', '\n').replace('→', '\t'))
        val e = RareEdits(grid, levels, parsed(f[2]))
        val undos = ArrayList<RareEdits.Undo>()
        for (step in f[3].split(',')) {
            var did = "-"
            try {
                when (step[0]) {
                    'u' -> if (undos.isNotEmpty()) did = e.undo(undos[step.drop(1).toInt() % undos.size]).toString()
                    'v' -> e.saved(parsed(step.substringAfter(':')), minOf(step.drop(1).substringBefore(':').toInt(), e.changes.size))
                    't' -> undos += e.toggle(step.drop(1).toInt() % grid.size)
                    's' -> undos += e.set(step.drop(1).dropLast(1).split(' ').map { it.toInt() % grid.size }, step.endsWith("+"))
                    else -> when (val c = change(step)) {
                        is Change.Group -> undos += e.setGroup(c.level, c.held)
                        Change.Reset -> undos += e.reset()
                        else -> e.setOn(step == "on1")
                    }
                }
            } catch (_: IllegalStateException) {
                did = "!"
            }
            val held = Level.entries.map { e.heldIn(it) }
            out.append("e\t").append(step).append('\t').append(did).append('\t')
                .append(if (e.choice.newer) "newer" else e.choice.format().replace('\n', '¶').replace('\t', '→')).append('\t')
                .append(e.changes.joinToString(",", transform = ::changed)).append('\t').append(held.joinToString(" ")).append('\t')
                .append(e.heldCount()).append('\n')
        }
        val sorted = grid.sorted()
        for (q in f.drop(4)) out.append("q\t").append(q).append('\t').append(found(RareEdits.search(q, grid, levels, sorted))).append('\n')
    }

    private fun holds(choice: RareChoice, levels: CharLevels, probes: List<Int>, out: StringBuilder) {
        out.append("h\t").append(probes.joinToString("") { if (choice.holds(it, levels.of(it))) "1" else "0" }).append('\t')
            .append(Level.entries.joinToString("") { if (choice.holdsGroup(it)) "1" else "0" }).append('\n')
        val gate = choice.gate(levels)
        val bits = ByteArray(0x10000 / 8)
        var held = 0
        for (cp in 0 until 0x10000) {
            if (gate.holds(cp)) {
                held++
                bits[cp / 8] = (bits[cp / 8].toInt() or (1 shl (cp % 8))).toByte()
            }
        }
        val crc = CRC32().apply { update(bits) }.value
        out.append("x\t").append(gate.none).append('\t').append(held).append('\t').append(java.lang.Long.toHexString(crc)).append('\t')
            .append(probes.joinToString("") { if (gate.holds(it)) "1" else "0" }).append('\n')
    }
}

/** A `pinyin.data` whose readings reach every group, a `charlevels.data` listing some of them, and a script over them. */
internal class RareMade(private val random: Random) {
    private val basic = List(160) { 0x5200 + it }
    private val extA = List(30) { 0x3400 + 7 * it }
    private val ext = List(30) { 0x20000 + 13 * it } + List(10) { 0x2A700 + 5 * it }
    private val compat = List(10) { 0xF900 + 3 * it }
    private val other = listOf(0x3007, 0x2E80, 0xE000, 0x41)
    private val all = basic + extA + ext + compat + other
    private val syllables = listOf("a", "zhong", "hang", "xing", "lv", "nve", "yi", "er", "shi", "de", "zi", "jiang", "ma", "lu")
    private val listed = ArrayList<Int>()
    private val traditional = ArrayList<Pair<Int, Int>>()

    init {
        // some of each block ranked, the rest of the 8,105 filler; a few unranked ones traditional forms of ranked
        val ranked = basic.filter { random.nextInt(3) > 0 } + extA.filter { random.nextInt(3) == 0 } + ext.filter { random.nextInt(3) == 0 } +
            compat.filter { random.nextInt(4) == 0 }
        listed += ranked
        var filler = 0x6000
        while (listed.size < CharLevelsBuilder.TABLE) listed += filler++
        for (cp in all - ranked.toSet()) if (cp != 0x41 && random.nextInt(4) == 0) traditional += cp to ranked.random(random)
    }

    fun levels(): ByteArray {
        val ranks = (1..CharLevelsBuilder.TABLE).shuffled(random)
        val tgh = listed.mapIndexed { i, cp -> "U+${Integer.toHexString(cp).uppercase()}\tkTGH\t2013:${ranks[i]}" }
        val ts = traditional.map { (t, s) -> "${Character.toString(t)}\t${Character.toString(s)} ${Character.toString(0x6000)}" } + "# comment"
        return CharLevelsBuilder().tgh(tgh.asSequence(), "tgh").traditional(ts.asSequence()).build().toByteArray()
    }

    fun data(): ByteArray {
        val b = PinyinDataBuilder().unigram(PinyinDataBuilder.UNKNOWN, -7f, 0f)
        for (cp in all) {
            // one in eight read by no source
            if (random.nextInt(8) == 0) continue
            val readings = List(1 + random.nextInt(3)) { Syllables.id(syllables.random(random)) to 1 + random.nextInt(4) }.distinct()
            for ((s, t) in readings) for (source in ReadingSource.entries.filter { random.nextInt(3) == 0 }.ifEmpty { listOf(ReadingSource.TGHZ) }) {
                b.charReading(source, cp, s, t)
            }
            // a neutral tone beside the full ones: only the card's, unless kMandarin has it
            if (random.nextInt(4) == 0) b.charReading(if (random.nextBoolean()) ReadingSource.TGHZ else ReadingSource.MANDARIN, cp, readings[0].first, 5)
            if (random.nextBoolean()) b.entry(Character.toString(cp), intArrayOf(readings[0].first))
        }
        return b.build().toByteArray()
    }

    private fun hexes(cps: List<Int>) = cps.joinToString(" ") { Integer.toHexString(it) }

    private fun probes(): List<Int> {
        val pool = all + listed.take(40) + listed.takeLast(20) + traditional.map { it.first } +
            listOf(0x33FF, 0x3400, 0x4DBF, 0x4DC0, 0x4DFF, 0x4E00, 0x9FFF, 0xA000, 0xF8FF, 0xF900, 0xFAFF, 0xFB00, 0x1FFFF, 0x20000, 0x3FFFF, 0x40000, 0x10FFFF)
        return List(48) { pool.random(random) }
    }

    private val texts = listOf(
        "", "  \n ", "# youmo-rare-chars 1\non\t1\ngroups\tEXT\nallow\t\nblock\t",
        "# youmo-rare-chars 2\non\t1", "# youmo-rare-chars x\non\t1", "# youmo-rare-chars\non\t1", "# youmo-rare-chars ١\non\t1",
        "on\t1\r\ngroups\tL3  TRAD SOON L1\r\nlater\tyes\n\nblock\t𠀀犇", "on\t0\ngroups\t", "on 1\ngroups\tOUT",
        "# youmo-rare-chars +1\non\t1\ngroups\tOUT EXT\ncolour\tred\n# note",
    )

    private fun text(): String {
        if (random.nextInt(3) == 0) return texts.random(random)
        val lines = ArrayList<String>()
        if (random.nextInt(4) > 0) lines += "# youmo-rare-chars 1"
        lines += "on\t" + listOf("1", "0", " 1 ", "yes").random(random)
        if (random.nextInt(4) > 0) lines += "groups\t" + (Level.entries.map { it.name } + "LATER").filter { random.nextInt(3) == 0 }.joinToString(" ")
        lines += "allow\t" + List(random.nextInt(5)) { Character.toString(all.random(random)) }.joinToString("")
        lines += "block\t" + List(random.nextInt(5)) { Character.toString(all.random(random)) }.joinToString("")
        if (random.nextInt(4) == 0) lines += "extra\tline"
        return lines.shuffled(random).joinToString("\n")
    }

    private fun changes(): String = List(random.nextInt(6)) {
        when (random.nextInt(6)) {
            0 -> if (random.nextBoolean()) "on1" else "on0"
            1, 2 -> "g" + Level.entries.random(random).name + if (random.nextBoolean()) "+" else "-"
            3 -> if (random.nextInt(4) == 0) "reset" else "on1"
            else -> "o" + Integer.toHexString(all.random(random)) + if (random.nextBoolean()) "+" else "-"
        }
    }.joinToString(",")

    fun script(): List<String> {
        val out = ArrayList<String>()
        out += "O\t" + hexes(all + listed.take(30) + traditional.map { it.first } + probes())
        for (mod in listOf(1, 2, 3, 7)) {
            val others = List(20) { (all + listed).random(random) } + listOf(0x6000, 0x20001, 0x3007, 0xE000)
            out += "G\t$mod\t" + hexes(others) + "\t" + listOf("zhong", "LV", "lü", "Hang", "x", "").joinToString("\t")
        }
        repeat(60) { out += "C\t" + text().replace('\n', '¶').replace('\t', '→') + "\t" + changes() + "\t" + hexes(probes()) }
        repeat(24) {
            val mod = listOf(1, 2, 3, 7).random(random)
            out += "E\t$mod\t" + text().replace('\n', '¶').replace('\t', '→') + "\t" + List(12) { step() }.joinToString(",") + "\t" + searches()
        }
        return out
    }

    private fun step(): String = when (random.nextInt(8)) {
        0, 1 -> "t" + random.nextInt(1000)
        2 -> "s" + List(1 + random.nextInt(4)) { random.nextInt(1000) }.joinToString(" ") + if (random.nextBoolean()) "+" else "-"
        3 -> "g" + Level.entries.random(random).name + if (random.nextBoolean()) "+" else "-"
        4 -> listOf("on1", "on1", "on0", "reset").random(random)
        5, 6 -> "u" + random.nextInt(12)
        else -> "v" + random.nextInt(4) + ":on→1¶groups→" + listOf("EXT", "L3 LATER", "").random(random) + "¶block→" + Character.toString(basic.random(random))
    }

    private fun searches(): String {
        val pasted = (all + listed.take(8) + traditional.map { it.first }).filter { it > 0x7F }
        return (List(6) { Character.toString(pasted.random(random)) } + listOf(" zhong ", "LV", "lü", "ü", "a", "", "犇犇", "é", "\u3000")).joinToString("\t")
    }
}
