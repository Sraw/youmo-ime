/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.pack.BundledPack
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.TestPacks
import org.fcitx.fcitx5.android.pack.TestPacks.Companion.TEXT_FILES
import org.fcitx.fcitx5.android.pack.packRequirement
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.File

/** The Play build's own pack put on the app's shelf ([BundledPack.install]). */
class BundledPackShelfTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val packs = TestPacks()
    private val needs = mapOf(PackKind.TEXT to packRequirement(PackKind.TEXT, 2, 3), PackKind.VOICE to packRequirement(PackKind.VOICE, 1, 1))
    private val root by lazy { tmp.newFolder("packs") }
    private val shelf by lazy { shelf(root, needs).apply { load() } }

    // the app types with any version from 1 on
    private val takesOld = needs + (PackKind.TEXT to packRequirement(PackKind.TEXT, 2, 1))

    private fun shelf(root: File, requirements: Map<PackKind, PackRequirement>) = RustPackShelf(root, listOf(packs.publicKey), requirements, margin = 0)

    private fun text(version: Int = 3, files: Map<String, ByteArray> = TEXT_FILES) = packs.pack(PackKind.TEXT, files, version, 2)

    private var opened = 0

    // the app's wiring: the asset opened for the head, then again for the import
    private fun install(bundled: ByteArray?): ImportResult? = BundledPack.install(
        open = { bundled?.let { opened++; ByteArrayInputStream(it) } },
        manifestOf = shelf::manifestOf,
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
        val old = shelf(root, needs + (PackKind.TEXT to packRequirement(PackKind.TEXT, 2, 1)))
        old.load()
        old.import(ByteArrayInputStream(text(version = 2)))
        assertTrue(shelf.status(PackKind.TEXT) is PackStatus.NeedsUpdate)
        assertTrue(install(text()) is ImportResult.Imported)
    }

    @Test
    fun `a bundled pack badly signed is not imported, the shelf left empty`() {
        val manifest = packs.manifest(PackKind.TEXT, TEXT_FILES, 3, 2)
        assertNull(install(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, manifest, signature = TestPacks().sign(manifest))))
        assertEquals(PackStatus.Missing, shelf.status(PackKind.TEXT))
    }

    @Test
    fun `one of a newer format is refused by the import, which says why`() {
        val result = install(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 3))
        assertTrue("$result", (result as? ImportResult.Refused)?.why is Refusal.Incompatible)
        assertEquals(PackStatus.Missing, shelf.status(PackKind.TEXT))
    }

    @Test
    fun `no bundled pack, or a file that is none, does nothing`() {
        assertNull(install(null))
        assertNull(install("not a zip".toByteArray()))
        assertNull(install(text().copyOfRange(0, 10)))
        assertEquals(PackStatus.Missing, shelf.status(PackKind.TEXT))
    }

    @Test
    fun `v1 and v2 become v3, the replaced pack's files gone after the sweep or the next start's tidy`() {
        for (old in 1..2) {
            val root = tmp.newFolder("from-v$old")
            fun open() = shelf(root, takesOld).apply { load(tidy = false) }
            fun generations() = File(root, PackKind.TEXT.id).listFiles().orEmpty().filter { it.isDirectory }
            val used = open()
            used.import(ByteArrayInputStream(text(old)))
            val result = BundledPack.install({ ByteArrayInputStream(text(3)) }, used::manifestOf, used::status) { used.import(it) }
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
            manifestOf = shelf::manifestOf,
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
    fun `the shelf's replaced packs are told from the one in use and an import's staging`() {
        shelf.import(ByteArrayInputStream(text(version = 3)))
        val old = shelf.dir(PackKind.TEXT)!!
        shelf.import(ByteArrayInputStream(text(version = 4)))
        val used = shelf.dir(PackKind.TEXT)!!
        val names = used.parentFile.list()!!.toList()
        assertEquals(setOf(old.name), BundledPack.replaced(names, used.name))
        assertEquals(emptySet<String>(), BundledPack.replaced(listOf("current", "current.tmp", ".staging-17", used.name), used.name))
    }
}
