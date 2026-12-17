/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.BundledPack.Host
import org.fcitx.fcitx5.android.pack.BundledPack.Standing
import org.fcitx.fcitx5.android.pack.BundledPack.Tidy
import org.fcitx.fcitx5.android.pack.TestPacks.Companion.TEXT_FILES
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.File

class BundledPackTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val packs = TestPacks()
    private val needs = mapOf(PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 2, 3), PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1))
    private val root by lazy { tmp.newFolder("packs") }
    private val shelf by lazy { PackShelf(root, listOf(packs.publicKey), needs, 0).apply { load() } }

    // the app types with any version from 1 on
    private val takesOld = needs + (PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 2, 1))

    private fun text(version: Int = 3, files: Map<String, ByteArray> = TEXT_FILES) = packs.pack(PackKind.TEXT, files, version, 2)

    private var opened = 0

    // the app's wiring: the asset opened for the head, then again for the import
    private fun install(bundled: ByteArray?): ImportResult? = BundledPack.install(
        open = { bundled?.let { opened++; ByteArrayInputStream(it) } },
        status = shelf::status,
        import = { shelf.import(it) },
    )

    private fun installed() = (shelf.status(PackKind.TEXT) as PackStatus.Ready).manifest.version

    @Test
    fun `nothing installed, the bundled pack is imported and verified as a picked one`() {
        val result = install(text())
        assertTrue("$result", result is ImportResult.Imported)
        assertEquals(3, installed())
        assertEquals("pinyin.data's bytes", TEXT_FILES.getValue("engine/pinyin.data").toList(), File(shelf.dir(PackKind.TEXT), "engine/pinyin.data").readBytes().toList())
    }

    @Test
    fun `the same version installed, nothing copied, the head alone read`() {
        install(text())
        opened = 0
        assertNull(install(text()))
        assertEquals(1, opened)
    }

    @Test
    fun `an older one installed is replaced, a newer one the user imported is kept`() {
        shelf.import(ByteArrayInputStream(text(version = 3)))
        assertTrue(install(text(version = 4)) is ImportResult.Imported)
        assertEquals(4, installed())
        assertNull(install(text(version = 3)))
        assertEquals(4, installed())
    }

    @Test
    fun `one damaged is imported again`() {
        install(text())
        val file = File(shelf.dir(PackKind.TEXT), "engine/pinyin.data")
        file.writeBytes(file.readBytes().also { it[0] = (it[0].toInt() xor 1).toByte() })
        assertTrue(shelf.verify(PackKind.TEXT))
        assertTrue(shelf.status(PackKind.TEXT) is PackStatus.Damaged)
        assertTrue(install(text()) is ImportResult.Imported)
        assertEquals(3, installed())
    }

    @Test
    fun `one below this app's oldest is replaced`() {
        val old = PackShelf(root, listOf(packs.publicKey), needs + (PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 2, 1)), 0)
        old.load()
        old.import(ByteArrayInputStream(text(version = 2)))
        assertTrue(shelf.status(PackKind.TEXT) is PackStatus.NeedsUpdate)
        assertTrue(install(text()) is ImportResult.Imported)
    }

    @Test
    fun `a bundled pack badly signed is refused by the import, the shelf left empty`() {
        val manifest = packs.manifest(PackKind.TEXT, TEXT_FILES, 3, 2)
        val forged = packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, manifest, signature = TestPacks().sign(manifest))
        val result = install(forged)
        assertTrue("$result", result is ImportResult.Refused)
        assertEquals(PackStatus.Missing, shelf.status(PackKind.TEXT))
    }

    @Test
    fun `no bundled pack, or a file that is none, does nothing`() {
        assertNull(install(null))
        assertNull(install("not a zip".toByteArray()))
        assertNull(BundledPack.manifestOf(ByteArrayInputStream(packs.pack(PackKind.TEXT, TEXT_FILES, entries = TEXT_FILES).copyOfRange(0, 10))))
        assertEquals(PackStatus.Missing, shelf.status(PackKind.TEXT))
    }

    @Test
    fun `a ready pack of another engine in the slot is replaced`() {
        val voice = packs.manifest(PackKind.VOICE, TestPacks.VOICE_FILES, engine = "fun")
        val ready = PackStatus.Ready(PackManifest.parse(packs.manifest(PackKind.VOICE, TestPacks.VOICE_FILES, version = 9)))
        assertTrue(BundledPack.installs(ready, PackManifest.parse(voice)))
        assertTrue(BundledPack.installs(PackStatus.NeedsNewerApp(PackManifest.parse(voice), needs.getValue(PackKind.VOICE)), PackManifest.parse(voice)))
    }

    @Test
    fun `a pack stands as none, older or current beside the version the app ships`() {
        val shelf = PackShelf(root, listOf(packs.publicKey), takesOld, 0).apply { load() }
        assertEquals(Standing.NONE, BundledPack.standing(PackStatus.Missing, 3))
        for (old in 1..2) {
            shelf.import(ByteArrayInputStream(text(old)))
            assertEquals("v$old", Standing.OLDER, BundledPack.standing(shelf.status(PackKind.TEXT), 3))
        }
        shelf.import(ByteArrayInputStream(text(3)))
        assertEquals(Standing.CURRENT, BundledPack.standing(shelf.status(PackKind.TEXT), 3))
        assertEquals("the user's newer one", Standing.CURRENT, BundledPack.standing(shelf.status(PackKind.TEXT), 2))
        val file = File(shelf.dir(PackKind.TEXT), "engine/pinyin.data")
        file.writeBytes(file.readBytes().also { it[0] = (it[0].toInt() xor 1).toByte() })
        shelf.verify(PackKind.TEXT)
        assertEquals(Standing.NONE, BundledPack.standing(shelf.status(PackKind.TEXT), 3))
    }

    @Test
    fun `v1 and v2 become v3, the replaced pack's files gone after the sweep or the next start's tidy`() {
        for (old in 1..2) {
            val root = tmp.newFolder("from-v$old")
            fun open() = PackShelf(root, listOf(packs.publicKey), takesOld, 0).apply { load(tidy = false) }
            fun generations() = File(root, PackKind.TEXT.id).listFiles().orEmpty().filter { it.isDirectory }
            val used = open()
            used.import(ByteArrayInputStream(text(old)))
            val result = BundledPack.install({ ByteArrayInputStream(text(3)) }, used::status) { used.import(it) }
            assertTrue("$result", result is ImportResult.Imported)
            assertEquals("the host may still read the old one", 2, generations().size)
            if (old == 1) used.sweep() else open().tidy()
            assertEquals(listOf(used.dir(PackKind.TEXT)), generations())
            assertEquals(3, (open().status(PackKind.TEXT) as PackStatus.Ready).manifest.version)
        }
    }

    @Test
    fun `a newer pack the user imported while the bundled one was read is kept`() {
        val bundled = text(version = 3)
        val result = BundledPack.install(
            open = { ByteArrayInputStream(bundled) },
            status = shelf::status,
            import = { input ->
                // the user's import lands between the head read and the bundled pack's import, which reads under the same lock
                shelf.import(ByteArrayInputStream(text(version = 4)))
                shelf.import(input)
            },
        )
        assertNull(result)
        assertEquals(4, installed())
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

    @Test
    fun `the shelf's replaced packs are told from the one in use and an import's staging`() {
        shelf.import(ByteArrayInputStream(text(version = 3)))
        val old = shelf.dir(PackKind.TEXT)!!
        shelf.import(ByteArrayInputStream(text(version = 4)))
        val used = shelf.dir(PackKind.TEXT)!!
        val names = used.parentFile.list()!!.toList()
        assertEquals(setOf(old.name), BundledPack.replaced(names, used.name))
        assertEquals(emptySet<String>(), BundledPack.replaced(listOf("current", "current.tmp", ".staging-17", used.name), used.name))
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
