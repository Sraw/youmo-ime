/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.BundledPack.Host
import org.fcitx.fcitx5.android.pack.BundledPack.Standing
import org.fcitx.fcitx5.android.pack.BundledPack.Tidy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BundledPackTest {

    private fun manifest(kind: PackKind, version: Int, engine: String = kind.engine) = PackManifest(kind, version, 2, emptyList(), engine = engine)

    @Test
    fun `a ready pack of another engine in the slot is replaced`() {
        val bundled = manifest(PackKind.VOICE, 1, "fun")
        assertTrue(BundledPack.installs(PackStatus.Ready(manifest(PackKind.VOICE, 9)), bundled))
        assertTrue(BundledPack.installs(PackStatus.NeedsNewerApp(bundled, packRequirement(PackKind.VOICE, 1, 1)), bundled))
    }

    @Test
    fun `a pack stands as none, older or current beside the version the app ships`() {
        val ready = { version: Int -> PackStatus.Ready(manifest(PackKind.TEXT, version)) }
        assertEquals(Standing.NONE, BundledPack.standing(PackStatus.Missing, 3))
        for (old in 1..2) assertEquals("v$old", Standing.OLDER, BundledPack.standing(ready(old), 3))
        assertEquals(Standing.CURRENT, BundledPack.standing(ready(3), 3))
        assertEquals("the user's newer one", Standing.CURRENT, BundledPack.standing(ready(3), 2))
        assertEquals("damaged", Standing.NONE, BundledPack.standing(PackStatus.Damaged(manifest(PackKind.TEXT, 3)), 3))
    }

    @Test
    fun `the percent is null till the size is known and stays within 0 to 100`() {
        assertNull(BundledPack.percent(5, 0))
        assertEquals(0, BundledPack.percent(0, 330))
        assertEquals(50, BundledPack.percent(165, 330))
        assertEquals(100, BundledPack.percent(400, 330))
    }

    @Test
    fun `the room needed is the shipped pack's twice, the older one's size nothing to it`() {
        val v3 = 330_241_865L
        val margin = 32L shl 20
        val needed = 2 * v3 + margin
        assertEquals(0, BundledPack.roomShort(v3, copied = false, done = 0, free = needed))
        // enough for twice v1's 311 MB, not for v3: 253 MB downloaded for nothing
        assertEquals(needed - 670_000_000, BundledPack.roomShort(v3, copied = false, done = 0, free = 670_000_000))
        assertEquals("what is downloaded counts", 0, BundledPack.roomShort(v3, copied = false, done = needed - 670_000_000, free = 670_000_000))
        assertEquals("the import's alone", 0, BundledPack.roomShort(v3, copied = true, done = 0, free = v3 + margin))
        assertEquals(1, BundledPack.roomShort(v3, copied = true, done = v3, free = v3 + margin - 1))
    }

    private val left = listOf("current", "g2-0", "g3-0")

    private fun BundledPack.Tidying.at(
        names: List<String> = left,
        used: String = "g3-0",
        restarts: Int = 0,
        host: Host = Host.READY,
        composing: Boolean = false,
    ) = look(names, used, restarts, host, composing)

    private fun tidying() = BundledPack.Tidying("g3-0", 0)

    @Test
    fun `a replaced pack is deleted once it stayed for a look, the host restarted before if one runs`() {
        fun second(look: BundledPack.Tidying.() -> Tidy) = tidying().let {
            assertEquals("its own import may still delete it", Tidy.WAIT, it.at())
            it.look()
        }
        assertEquals(Tidy.RESTART, second { at() })
        assertEquals(Tidy.DELETE, second { at(host = Host.NONE) })
        assertEquals("a word being typed", Tidy.WAIT, second { at(composing = true) })
        assertEquals("another import writes", Tidy.WAIT, second { at(left + ".staging-17") })
        assertEquals("gone meanwhile, another just replaced", Tidy.WAIT, second { at(listOf("current", "g3-0", "g4-0"), used = "g4-0") })
        assertEquals("gone", Tidy.DONE, second { at(listOf("current", "g3-0")) })
        assertEquals("restarted by something else", Tidy.DELETE, second { at(restarts = 1) })
    }

    @Test
    fun `a host slow to start is restarted once, and the replaced pack deleted when it is up`() {
        val tidying = tidying()
        // the daemon's: counted as it restarts, up two looks later
        var restarts = 0
        val seen = List(9) { i ->
            val host = if (restarts > 0 && i < 4) Host.STARTING else Host.READY
            tidying.at(restarts = restarts, host = host).also { if (it == Tidy.RESTART) restarts++ }
        }
        assertEquals(listOf(Tidy.WAIT, Tidy.RESTART, Tidy.WAIT, Tidy.WAIT, Tidy.DELETE), seen.take(5))
        assertEquals(1, restarts)
        assertEquals("the host restarted may read the one replaced since", Tidy.DONE, tidying.at(left + "g4-0", used = "g4-0", restarts = 1))
    }
}
