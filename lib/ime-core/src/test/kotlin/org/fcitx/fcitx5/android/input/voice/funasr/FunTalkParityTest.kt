/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * youmo-voice's FunTalk golden files (lib/engine-rs/parity/voice/funtalk*): made-up talks through [FunSim], each call
 * it made, what showed and closed, the notices, the timing line and what was learnt. Here, not in ime-eval, as the
 * sim's step is the module's own. A line's fields are apart by tabs, none of them holds one.
 * contract: read by lib/engine-rs/voice/tests/funtalk.rs.
 */
class FunTalkParityTest {

    private val random = Random(731)

    @Test
    fun talksAsRustHasThem() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity/voice")
        val input = File(dir, "funtalk-in.txt")
        val output = File(dir, "funtalk.tsv")
        val made = List(CASES) { case().joinToString("\t") }
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(made.joinToString("") { run(it.split('\t')).joinToString("\t") + "\n" })
        }
        assertEquals("funtalk-in.txt is this test's cases: -Pparity.record=true", input.readLines(), made)
        val expected = output.readLines()
        made.forEachIndexed { i, line -> assertEquals("funtalk.tsv line ${i + 1}", expected[i], run(line.split('\t')).joinToString("\t")) }
    }

    private fun <T> pick(vararg from: T): T = from[random.nextInt(from.size)]

    private fun case(): List<String> {
        val script = (0 until 1 + random.nextInt(9)).joinToString(" ") {
            when (random.nextInt(10)) {
                in 0..4 -> "s${pick("0.3", "1.0", "2.5", "4.0", "7.5", "12.0", "21.0", "40.0")}"
                in 5..7 -> "q${pick("0.2", "0.5", "0.8", "1.5", "3.0")}"
                8 -> "n${pick("0.4", "1.2")}"
                else -> "o" + (0 until 1 + random.nextInt(30)).joinToString(",") { pick("0.95", "0.6", "0.45", "0.3", "0.05") }
            }
        }
        return listOf(
            script,
            "${pick(0, 0, 500, 1200)},${pick(true, false)}",
            pick("1", "1", "3", "0.4", "12", "60", "200"),
            pick("25", "75", "300", "900"),
            pick("-1", "-1", "2000", "9000"),
            pick("none", "none", "0,50,50,3", "10,30,30,4", "42,66,75,1"),
            pick("", "", "整", "片", "0-"),
            pick("", "on"),
            "${pick(true, false)},${pick(true, false, false)},${pick(true, false, false, false)}",
        )
    }

    private fun run(f: List<String>): List<String> {
        val (seam, wholeAtPartEnd) = f[1].split(',')
        val k = f[2].toDouble()
        val perS = f[3].toDouble()
        val calibration = if (f[5] == "none") FunCalibration.State.NONE else f[5].split(',').let {
            FunCalibration.State(it[0].toDouble(), it[1].toDouble(), it[2].toDouble(), it[3].toInt())
        }
        val blocked = f[6]
        val (adpf, watch, hot) = f[8].split(',').map { it.toBoolean() }
        val sim = FunSim(
            config = FunConfig(seamPauseMs = seam.toLong(), wholeAtPartEnd = wholeAtPartEnd.toBoolean()),
            calibration = calibration,
            blocked = { text -> if (blocked.isNotEmpty() && blocked in text) Fix.Redecode(listOf(blocked), text) else Fix.Clean(text) },
            tickCost = { s, _ -> (FunSim.mac(s) * k).toLong() },
            wholeCost = { (perS * it).toLong() },
            hotwords = if (f[7] == "on") { text -> listOfNotNull("片词".takeIf { "片" in text }, "整词".takeIf { "整" in text }) } else { _ -> emptyList() },
        )
        val han = mapOf('t' to "听", 'P' to "片", 'W' to "整", 'S' to "缝")
        sim.say = { kind, from, n, banned -> "${han.getValue(kind)}${sim.tenths(from)}-${sim.tenths(from + n)}|${if (banned.isEmpty()) "" else "复"}" }
        sim.adpf = adpf
        sim.watchGiveUp = watch
        if (hot) sim.talk.heat(Tier.PART_BY_PART)
        for (token in f[0].split(' ')) {
            val arg = token.drop(1)
            when (token[0]) {
                's' -> sim.speech(arg.toDouble())
                'q' -> sim.silence(arg.toDouble())
                'n' -> sim.noise(arg.toDouble())
                else -> sim.odds(*arg.split(',').map { it.toFloat() }.toFloatArray())
            }
        }
        sim.releaseAt = f[4].toLong()
        sim.run()
        val calls = sim.calls.joinToString(" ") { c ->
            "${c.kind}@${c.at}:${c.from}+${c.n}=${c.ms},${c.done},${c.prefixTo},${c.draft},${c.banned.joinToString("/")}," +
                "${c.hotwords.joinToString("/")},${c.prefix},${c.pace?.let { "${it.first}:${it.second}" }}"
        }
        val after = sim.talk.calibrationAfter
        return listOf(
            calls, sim.lives.joinToString("/"), sim.closed.joinToString("/"), sim.notices.joinToString(","), sim.timing?.line() ?: "null",
            "${hex(after.tickMs0)} ${hex(after.tickMsPerS)} ${hex(after.wholeMsPerS)} ${after.samples}", "${sim.aborts} ${sim.now}",
        )
    }

    private fun hex(d: Double) = java.lang.Long.toHexString(java.lang.Double.doubleToLongBits(d))

    private companion object {
        const val CASES = 400
    }
}
