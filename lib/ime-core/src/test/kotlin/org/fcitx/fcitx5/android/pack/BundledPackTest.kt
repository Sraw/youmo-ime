/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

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

    private fun text(version: Int = 3, files: Map<String, ByteArray> = TEXT_FILES) = packs.pack(PackKind.TEXT, files, version, 2)

    private var opened = 0

    // the app's wiring: the asset opened for the head, then again for the import
    private fun install(bundled: ByteArray?): ImportResult? = BundledPack.install(
        open = { bundled?.let { opened++; ByteArrayInputStream(it) } },
        status = shelf::status,
        import = { input, still -> if (still()) shelf.import(input) else null },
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
    fun `Play is asked for the pack only while none usable is there`() {
        assertTrue(BundledPack.fetches(PackStatus.Missing))
        install(text())
        assertTrue(!BundledPack.fetches(shelf.status(PackKind.TEXT)))
        val file = File(shelf.dir(PackKind.TEXT), "engine/pinyin.data")
        file.writeBytes(file.readBytes().also { it[0] = (it[0].toInt() xor 1).toByte() })
        shelf.verify(PackKind.TEXT)
        assertTrue(BundledPack.fetches(shelf.status(PackKind.TEXT)))
    }

    @Test
    fun `a newer pack the user imported while the bundled one was read is kept`() {
        val bundled = text(version = 3)
        val result = BundledPack.install(
            open = { ByteArrayInputStream(bundled) },
            status = shelf::status,
            import = { input, still ->
                // the user's import lands between the head read and the bundled pack's import
                shelf.import(ByteArrayInputStream(text(version = 4)))
                if (still()) shelf.import(input) else null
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
}
