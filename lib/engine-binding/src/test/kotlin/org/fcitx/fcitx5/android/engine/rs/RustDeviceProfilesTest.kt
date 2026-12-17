/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.device.CoreFacts
import org.fcitx.fcitx5.android.device.CpuFacts
import org.fcitx.fcitx5.android.device.DeviceProfile
import org.fcitx.fcitx5.android.device.ProfileStore
import org.fcitx.fcitx5.android.device.SdotChecks
import org.fcitx.fcitx5.android.device.SdotResult
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** The app's [RustDeviceProfiles] held to the golden files the settings crate's tests hold it to. */
class RustDeviceProfilesTest {
    private val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "settings")

    private class Died : RuntimeException()

    @Test
    fun decidesTheDevicesAsTheGoldenFileSays() {
        val made = File(dir, "device-in.txt").readLines().map { line ->
            RustDeviceProfiles(Disk(sortedMapOf(), true), "k", { facts(line) }, null).get().written().replace('\n', ' ')
        }
        assertEquals(File(dir, "device.tsv").readLines(), made)
    }

    @Test
    fun loadsAndTriesAsTheGoldenFileSays() {
        assertEquals(File(dir, "device-load.tsv").readLines(), File(dir, "device-load-in.txt").readLines().map(::loaded))
    }

    @Test
    fun theProfileIsDecidedOnce() {
        var asked = 0
        val profiles = RustDeviceProfiles(Disk(sortedMapOf(), true), "k", { asked++; facts("true 0 0 0:::") }, null)
        assertEquals(profiles.get(), profiles.get())
        assertEquals(1, asked)
    }

    private class Disk(val map: MutableMap<String, String>, val writable: Boolean) : ProfileStore {
        override fun read() = map.toMap()
        override fun write(values: Map<String, String?>): Boolean {
            if (!writable) return false
            values.forEach { (k, v) -> if (v == null) map.remove(k) else map[k] = v }
            return true
        }
    }

    // as the files write one
    private fun DeviceProfile.written(): String = listOf(
        "version" to 1, "auto" to autoLevel, "kernel" to kernel, "dotprod" to dotprod, "big" to bigMask, "complete" to complete, "reason" to reason,
        "midr" to midrs.joinToString(",") { (cpu, midr) -> "$cpu:${midr ?: ""}" }, "trial" to trial, "untested" to untested,
    ).joinToString("\n") { (k, v) -> "$k=$v" }

    // a line's steps, as lib/engine-rs/settings/tests read them
    @Suppress("DestructuringDeclarationWithTooManyEntries")
    private fun loaded(line: String): String {
        val (cpu, steps) = line.split('\t')
        val disk = sortedMapOf<String, String>()
        return steps.split(' ').joinToString("\t") { step ->
            when (step) {
                "!bad" -> disk["profile"] = "version=1"
                "!nokey" -> disk.remove("key")
            }
            if (step.startsWith("!")) return@joinToString dump(disk)
            val (key, trialKey, writable, checks) = step.split(':')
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
            @Suppress("TooGenericExceptionCaught") // the death comes back as the binding's panic, not as Died
            val profile = try {
                RustDeviceProfiles(Disk(disk, writable == "w"), key, { facts(cpu) }, sdot, trialKey = trialKey).get().written().replace('\n', ' ')
            } catch (_: Exception) {
                return@joinToString "died||${dump(disk)}"
            }
            "$profile|${masks.joinToString(",")}|${dump(disk)}"
        }
    }

    private fun dump(disk: Map<String, String>) = disk.entries.joinToString(";") { (k, v) -> "$k=${v.replace('\n', ' ')}" }

    @Suppress("DestructuringDeclarationWithTooManyEntries")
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
}
