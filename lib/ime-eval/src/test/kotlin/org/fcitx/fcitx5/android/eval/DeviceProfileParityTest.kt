/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.device.CoreFacts
import org.fcitx.fcitx5.android.device.CpuFacts
import org.fcitx.fcitx5.android.device.DeviceProfile
import org.fcitx.fcitx5.android.device.DeviceProfiles
import org.fcitx.fcitx5.android.device.Midr
import org.fcitx.fcitx5.android.device.ProfileStore
import org.fcitx.fcitx5.android.device.SdotChecks
import org.fcitx.fcitx5.android.device.SdotResult
import org.fcitx.fcitx5.android.device.SdotTrial
import org.junit.Rule
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * The Rust settings crate's golden file for the device's performance level (lib/engine-rs/parity/settings/device-*):
 * made-up CPUs of real and unknown cores, each one's [DeviceProfile.of] as [DeviceProfile.encode] writes it; stored
 * profiles, some damaged, as [DeviceProfile.decode] reads them; and processes started in turn on one device, each one's
 * [DeviceProfiles.get] with its pinning and what it leaves on disk.
 * `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/settings/device-*, read by lib/engine-rs/settings/tests/device_parity.rs.
 */
@Suppress("DestructuringDeclarationWithTooManyEntries") // the golden lines' fields
class DeviceProfileParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinDecidesTheDevicesAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "settings")
        val made = cpus(Random(SEED))
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            File(dir, INPUT).writeText(made.joinToString("") { "$it\n" })
            File(dir, OUTPUT).writeText(made.joinToString("") { "${decided(it)}\n" })
        }
        golden.check(INPUT, File(dir, INPUT).readLines(), made)
        golden.check(OUTPUT, File(dir, OUTPUT).readLines(), File(dir, INPUT).readLines().map(::decided))
    }

    @Test
    fun kotlinReadsStoredProfilesAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "settings")
        val made = stored(Random(SEED + 1))
        if (System.getProperty("parity.record") == "true") {
            File(dir, DECODE_INPUT).writeText(made.joinToString("") { "$it\n" })
            File(dir, DECODE_OUTPUT).writeText(made.joinToString("") { "${read(it)}\n" })
        }
        golden.check(DECODE_INPUT, File(dir, DECODE_INPUT).readLines(), made)
        golden.check(DECODE_OUTPUT, File(dir, DECODE_OUTPUT).readLines(), File(dir, DECODE_INPUT).readLines().map(::read))
    }

    @Test
    fun kotlinLoadsAndTriesAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "settings")
        val made = runs(Random(SEED + 2))
        if (System.getProperty("parity.record") == "true") {
            File(dir, LOAD_INPUT).writeText(made.joinToString("") { "$it\n" })
            File(dir, LOAD_OUTPUT).writeText(made.joinToString("") { "${loaded(it)}\n" })
        }
        golden.check(LOAD_INPUT, File(dir, LOAD_INPUT).readLines(), made)
        golden.check(LOAD_OUTPUT, File(dir, LOAD_OUTPUT).readLines(), File(dir, LOAD_INPUT).readLines().map(::loaded))
    }

    /** Profiles as stored, lines joined by spaces: most whole, the rest with one line broken as a damaged file would be. */
    private fun stored(random: Random): List<String> = cpus(random).take(STORED).map { line ->
        val trial = SdotTrial.entries[random.nextInt(SdotTrial.entries.size)]
        val lines = DeviceProfile.of(facts(line)).copy(trial = trial, untested = random.nextInt(4)).encode().lines().toMutableList()
        val at = random.nextInt(lines.size)
        val (key, value) = lines[at].split('=', limit = 2)
        when (random.nextInt(16)) {
            0 -> lines.removeAt(at)
            1 -> lines[at] = "$key=${value.lowercase()}"
            2 -> lines[at] = "$key="
            3 -> lines.add("$key=${lines[random.nextInt(lines.size)].substringAfter('=')}")
            4 -> lines.add(random.nextInt(lines.size + 1), listOf("garbage", "x=y", "=", "version=2")[random.nextInt(4)])
            5 -> lines[at] = "$key=+$value"
            6, 7, 8, 9 -> lines[lines.indexOfFirst { it.startsWith("midr=") }] = "midr=" + listOf(
                "3", "0:-5", "-1:5", "0:9223372036854775808", "2147483648:5", "0:5:7", "0:5,,1:", "+1:5", "", "0:",
                "0:${Long.MAX_VALUE}", "${Int.MAX_VALUE}:1",
            )[random.nextInt(12)]
            10 -> lines[lines.indexOfFirst { it.startsWith("untested=") }] =
                "untested=" + listOf("-1", "2147483648", "${Int.MAX_VALUE}", "1.0", "")[random.nextInt(5)]
            11 -> lines[lines.indexOfFirst { it.startsWith("big=") }] = "big=" + listOf("-1", "${Long.MIN_VALUE}", "18446744073709551615", "0x1")[random.nextInt(4)]
            else -> {}
        }
        lines.joinToString(" ")
    }

    private fun read(line: String): String = DeviceProfile.decode(line.replace(' ', '\n'))?.encode()?.replace('\n', ' ') ?: "null"

    /**
     * A device's CPU (mostly one whose SDOT is known by MIDR alone, so trials run), then the processes started on it in
     * turn, each `key:trialKey:w|r:checks`: `r` a store that cannot write; checks `-` where the native library did not
     * load, else per core id (cycled) `P`/`E`/`F` what its self-test says, `X` pinning to it refused, `D` the process
     * dying in it. `!bad` damages the stored profile, `!nokey` loses its key.
     */
    private fun runs(random: Random): List<String> = List(RUNS) {
        val cpu = trialCpus(random)
        val steps = List(1 + random.nextInt(6)) {
            when (random.nextInt(20)) {
                0 -> "!bad"
                1 -> "!nokey"
                else -> {
                    val key = if (random.nextInt(5) == 0) "b" else "a"
                    val trialKey = if (random.nextInt(7) == 0) "t" else "s"
                    val writable = if (random.nextInt(10) == 0) "r" else "w"
                    val checks = if (random.nextInt(7) == 0) "-" else String(CharArray(1 + random.nextInt(3)) { "PPPPPEEEFFXXDD"[random.nextInt(14)] })
                    "$key:$trialKey:$writable:$checks"
                }
            }
        }
        "$cpu\t${steps.joinToString(" ")}"
    }

    private fun trialCpus(random: Random): String {
        val hwcap = if (random.nextInt(5) == 0) DeviceProfile.HWCAP_ASIMDDP else 0L
        val clean = random.nextInt(10) < 7
        val cores = ids(random).map { id ->
            val (implementer, part) = if (!clean && random.nextInt(4) == 0) PARTS[random.nextInt(PARTS.size)] else DOTPROD_PARTS[random.nextInt(DOTPROD_PARTS.size)]
            val midr = if (!clean && random.nextInt(4) == 0) "" else Midr.of(implementer, 1 + random.nextLong(3), part, random.nextLong(4)).toString()
            "$id:$midr:${listOf(400, 1024)[random.nextInt(2)]}:"
        }
        return "${random.nextInt(20) > 0} $hwcap 0 ${cores.joinToString(",").ifEmpty { "-" }}"
    }

    private class Died : RuntimeException()

    private fun loaded(line: String): String {
        val (cpu, steps) = line.split('\t')
        val disk = sortedMapOf<String, String>()
        return steps.split(' ').joinToString("\t") { step ->
            when (step) {
                "!bad" -> disk[DeviceProfiles.PROFILE] = "version=1"
                "!nokey" -> disk.remove(DeviceProfiles.KEY)
            }
            if (step.startsWith("!")) return@joinToString dump(disk)
            val (key, trialKey, writable, checks) = step.split(':')
            val store = object : ProfileStore {
                override fun read() = disk.toMap()
                override fun write(values: Map<String, String?>): Boolean {
                    if (writable == "r") return false
                    values.forEach { (k, v) -> if (v == null) disk.remove(k) else disk[k] = v }
                    return true
                }
            }
            val masks = mutableListOf<Long>()
            val sdot = if (checks == "-") null else object : SdotChecks {
                fun at(cpu: Int) = checks[cpu % checks.length]
                override fun set(mask: Long): Long {
                    masks += mask
                    return if (java.lang.Long.bitCount(mask) == 1 && at(mask.countTrailingZeroBits()) == 'X') -1 else 0
                }
                override fun sdotSelfTest(cpu: Int): SdotResult = when (at(cpu)) {
                    'P' -> SdotResult.PASSED
                    'E' -> SdotResult.ELSEWHERE
                    'D' -> throw Died()
                    else -> SdotResult.FAILED
                }
            }
            val profile = try {
                DeviceProfiles(store, key, { facts(cpu) }, sdot, trialKey = trialKey).get().encode().replace('\n', ' ')
            } catch (_: Died) {
                // a real death runs no `finally`: no release to compare
                return@joinToString "died||${dump(disk)}"
            }
            "$profile|${masks.joinToString(",")}|${dump(disk)}"
        }
    }

    private fun dump(disk: Map<String, String>) = disk.entries.joinToString(";") { (k, v) -> "$k=${v.replace('\n', ' ')}" }

    /** `arm64 hwcap hwcap2` then each core `id:midr:capacity:maxFreq`, an unknown one empty; `-` for no core. */
    private fun cpus(random: Random): List<String> = List(COUNT) {
        val arm64 = random.nextInt(10) > 0
        // bits other than the two looked at come and go with the kernel
        val hwcap = (if (random.nextBoolean()) DeviceProfile.HWCAP_ASIMDDP else 0L) or extraBits(random, DeviceProfile.HWCAP_ASIMDDP)
        val hwcap2 = (if (random.nextInt(4) == 0) DeviceProfile.HWCAP2_I8MM else 0L) or extraBits(random, DeviceProfile.HWCAP2_I8MM)
        val cores = ids(random).map { id ->
            val (implementer, part) = PARTS[random.nextInt(PARTS.size)]
            val midr = if (random.nextInt(8) == 0) "" else Midr.of(implementer, random.nextLong(4), part, random.nextLong(4)).toString()
            val capacity = if (random.nextInt(3) == 0) "" else listOf(400, 768, 1024)[random.nextInt(3)].toString()
            val freq = if (random.nextInt(3) == 0) "" else listOf(1_800_000, 2_400_000, 3_200_000)[random.nextInt(3)].toString()
            "$id:$midr:$capacity:$freq"
        }
        "$arm64 $hwcap $hwcap2 ${cores.joinToString(",").ifEmpty { "-" }}"
    }

    private fun extraBits(random: Random, looked: Long): Long =
        if (random.nextInt(3) == 0) random.nextLong(1L shl 48) and looked.inv() else 0L

    /**
     * None where `/sys` is unreadable; up to 12 (Helio X20/X30 have 10); ids out of order or with gaps where cores are
     * offline or hot-plugged, now and then one at or past the top of a 64-bit mask.
     */
    private fun ids(random: Random): List<Int> {
        if (random.nextInt(12) == 0) return emptyList()
        val count = 1 + random.nextInt(12)
        val ids = when (random.nextInt(3)) {
            0 -> (0 until 16).shuffled(random).take(count)
            1 -> (0 until 16).shuffled(random).take(count).sorted()
            else -> List(count) { it }
        }
        return if (random.nextInt(20) == 0) ids + (60 + random.nextInt(12)) else ids
    }

    private fun facts(line: String): CpuFacts {
        val (arm64, hwcap, hwcap2, cores) = line.split(' ')
        return CpuFacts(
            arm64.toBooleanStrict(), hwcap.toLong(), hwcap2.toLong(),
            cores.split(',').filter { cores != "-" }.map { c ->
                val (id, midr, capacity, freq) = c.split(':')
                CoreFacts(id.toInt(), midr.toLongOrNull(), capacity.toLongOrNull(), freq.toLongOrNull())
            },
        )
    }

    private fun decided(line: String): String = DeviceProfile.of(facts(line)).encode().replace('\n', ' ')

    companion object {
        const val SEED = 20261207
        const val COUNT = 400
        const val INPUT = "device-in.txt"
        const val OUTPUT = "device.tsv"
        const val STORED = 300
        const val DECODE_INPUT = "device-stored-in.txt"
        const val DECODE_OUTPUT = "device-stored.tsv"
        const val RUNS = 400
        const val LOAD_INPUT = "device-load-in.txt"
        const val LOAD_OUTPUT = "device-load.tsv"

        // ARM's A53, A55, A75, A76, A77, A78, X1, A510, A710, A520, X4; Qualcomm's Kryo 485 Gold and Silver, Oryon; an unknown
        private val PARTS = listOf(
            0x41L to 0xd03L, 0x41L to 0xd05L, 0x41L to 0xd0aL, 0x41L to 0xd0bL, 0x41L to 0xd0dL, 0x41L to 0xd41L, 0x41L to 0xd44L,
            0x41L to 0xd46L, 0x41L to 0xd47L, 0x41L to 0xd80L, 0x41L to 0xd82L, 0x51L to 0x804L, 0x51L to 0x805L, 0x51L to 0x001L,
            0x99L to 0x123L,
        )

        // A55, A75 (from r2), A76, A77, Kryo 485, HiSilicon's and Samsung's: SDOT on their MIDR alone, so that trials run
        private val DOTPROD_PARTS = listOf(
            0x41L to 0xd05L, 0x41L to 0xd0aL, 0x41L to 0xd0bL, 0x41L to 0xd0dL, 0x51L to 0x804L, 0x51L to 0x805L,
            0x48L to 0xd40L, 0x53L to 0x003L,
        )
    }
}
