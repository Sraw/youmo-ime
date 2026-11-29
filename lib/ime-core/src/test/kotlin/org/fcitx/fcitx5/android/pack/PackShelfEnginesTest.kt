/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.TestPacks.Companion.VOICE_FILES
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.File

class PackShelfEnginesTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val packs = TestPacks()
    private val needs = mapOf(PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 2, 3))
    private val root by lazy { tmp.newFolder("packs") }

    private fun PackShelf.take(bytes: ByteArray) = import(ByteArrayInputStream(bytes))

    private inline fun <reified T : Refusal> ImportResult.refused(): T {
        assertTrue("refused, not $this", this is ImportResult.Refused)
        val why = (this as ImportResult.Refused).why
        assertTrue("$why", why is T)
        return why as T
    }

    private fun assertReady(shelf: PackShelf, kind: PackKind, version: Int, files: Map<String, ByteArray>) {
        val status = shelf.status(kind)
        assertTrue("$status", status is PackStatus.Ready)
        assertEquals(version, (status as PackStatus.Ready).manifest.version)
        val dir = shelf.dir(kind)!!
        files.forEach { (path, bytes) -> assertArrayEquals(path, bytes, File(dir, path).readBytes()) }
    }

    private fun leftovers(kind: PackKind) =
        File(root, kind.id).listFiles().orEmpty().map { it.name }.filter { it != PackShelf.CURRENT }

    private val twoEngines = PackRequirement(1..2, mapOf("xasr" to 2, "fun" to 1), mapOf("xasr" to 1..1, "fun" to 2..2))

    private fun twoEngineShelf(margin: Long = 0, support: EngineSupport = EngineSupport { null }) =
        PackShelf(root, listOf(packs.publicKey), needs + (PackKind.VOICE to twoEngines), margin, support = support).apply { load() }

    private val funFiles = mapOf("voice/encoder.gguf" to ByteArray(4000) { (it * 3).toByte() }, "voice/llm.gguf" to "llm".toByteArray())

    private fun funPack(version: Int = 1) =
        packs.pack(PackKind.VOICE, funFiles, version, 2, manifest = packs.manifest(PackKind.VOICE, funFiles, version, 2, engine = "fun"))

    private fun basicPack(version: Int = 2) = packs.pack(PackKind.VOICE, VOICE_FILES, version, 1)

    // the enhanced pack takes the basic one's slot: the basic one stays in use till the new generation is in, and on disk till swept
    @Test
    fun `an enhanced pack replaces the basic one, which stays till the new one is in`() {
        val shelf = twoEngineShelf()
        shelf.take(basicPack())
        val old = shelf.dir(PackKind.VOICE)!!
        val result = shelf.take(funPack()) as ImportResult.Imported
        assertEquals("xasr", result.replaced?.engine)
        assertEquals("fun", result.manifest.engine)
        assertReady(shelf, PackKind.VOICE, 1, funFiles)
        assertTrue(old.exists())
        shelf.sweep()
        assertFalse(old.exists())
        // and back again, versions not compared across engines
        assertEquals("fun", (shelf.take(basicPack()) as ImportResult.Imported).replaced?.engine)
        assertReady(twoEngineShelf(), PackKind.VOICE, 2, VOICE_FILES)
    }

    @Test
    fun `a phone that cannot run the engine is refused before anything is copied or replaced`() {
        twoEngineShelf().take(basicPack())
        // the basic pack installed, a newer one taken after each refusal
        var installed = 2
        for (reason in Refusal.Unsupported.Reason.entries) {
            val asked = ArrayList<String>()
            val shelf = twoEngineShelf(support = { engine -> asked += engine; reason.takeIf { engine == "fun" } })
            val why = shelf.take(funPack()).refused<Refusal.Unsupported>()
            assertEquals(reason, why.reason)
            assertEquals("fun", why.manifest.engine)
            assertEquals(listOf("fun"), asked)
            assertReady(shelf, PackKind.VOICE, installed, VOICE_FILES)
            assertEquals(1, leftovers(PackKind.VOICE).size)
            // nothing to ask the user about either: the import refuses it
            assertNull(shelf.replacing(shelf.manifestOf(ByteArrayInputStream(funPack()))!!))
            // the basic pack is taken all the same
            assertTrue(shelf.take(basicPack(++installed)) is ImportResult.Imported)
            shelf.sweep()
        }
    }

    @Test
    fun `no room for the enhanced pack is refused with the basic one kept`() {
        twoEngineShelf().take(basicPack())
        val shelf = twoEngineShelf(margin = Long.MAX_VALUE / 2)
        shelf.take(funPack()).refused<Refusal.NoSpace>()
        assertReady(shelf, PackKind.VOICE, 2, VOICE_FILES)
        assertEquals(1, leftovers(PackKind.VOICE).size)
    }

    @Test
    fun `a slot of two engines takes each from its own oldest version, and no engine it does not know`() {
        val two = PackRequirement(1..2, mapOf("xasr" to 2, "fun" to 1))
        val shelf = PackShelf(root, listOf(packs.publicKey), needs + (PackKind.VOICE to two), 0).apply { load() }
        fun voice(version: Int, format: Int, engine: String? = null) =
            packs.pack(PackKind.VOICE, VOICE_FILES, version, format, manifest = packs.manifest(PackKind.VOICE, VOICE_FILES, version, format, engine = engine))
        // a format 1 pack names no engine: the slot's first, held to its own oldest
        assertFalse(two.needsNewerApp(shelf.take(voice(1, 1)).refused<Refusal.Incompatible>().manifest))
        assertTrue(shelf.take(voice(2, 1)) is ImportResult.Imported)
        assertTrue(shelf.take(voice(1, 2, "fun")) is ImportResult.Imported)
        assertEquals("fun", (shelf.status(PackKind.VOICE) as PackStatus.Ready).manifest.engine)
        for (newer in listOf(voice(1, 2, "other"), voice(1, 3, "fun"))) {
            val why = shelf.take(newer).refused<Refusal.Incompatible>()
            assertTrue(why.manifest.engine, two.needsNewerApp(why.manifest))
        }
        // a build before engines: format 2 is a newer app's, whatever it runs
        val old = PackShelf(tmp.newFolder("old"), listOf(packs.publicKey), needs + (PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 2)), 0)
            .apply { load() }
        val refused = old.take(voice(1, 2, "fun")).refused<Refusal.Incompatible>()
        assertTrue(refused.needed.needsNewerApp(refused.manifest))
        assertTrue(old.take(voice(2, 1)) is ImportResult.Imported)
        assertEquals(2, refused.needed.oldest((old.status(PackKind.VOICE) as PackStatus.Ready).manifest))
    }

    // the slot's formats are the two engines' together: each engine is still held to its own
    @Test
    fun `each engine is held to its own format, not the slot's`() {
        val shelf = twoEngineShelf()
        val nextBasic = shelf.take(packs.pack(PackKind.VOICE, VOICE_FILES, 3, 2)).refused<Refusal.Incompatible>()
        assertTrue("the basic pack's next format wants a newer app", nextBasic.needed.needsNewerApp(nextBasic.manifest))
        val oldFun = shelf.take(packs.pack(PackKind.VOICE, funFiles, 1, 1, manifest = packs.manifest(PackKind.VOICE, funFiles, 1, 1, engine = "fun")))
            .refused<Refusal.Incompatible>()
        assertFalse("an enhanced pack of the basic one's format wants a newer pack", oldFun.needed.needsNewerApp(oldFun.manifest))
        assertEquals(2..2, oldFun.needed.formatsOf("fun"))
        assertEquals("a requirement naming no engine's formats", 1..2, PackRequirement(1..2, mapOf("fun" to 1)).formatsOf("fun"))
        assertSame(PackStatus.Missing, shelf.status(PackKind.VOICE))
    }

    @Test
    fun `what an import would replace is told before it, across engines without comparing versions`() {
        val shelf = twoEngineShelf()
        fun replacing(bytes: ByteArray) = shelf.replacing(shelf.manifestOf(ByteArrayInputStream(bytes))!!)
        assertNull("nothing installed", replacing(basicPack()))
        shelf.take(basicPack(3))
        assertNull("the same pack", replacing(basicPack(3)))
        replacing(basicPack(2))!!.let { assertTrue(it.older && !it.crossEngine && it.asks) }
        replacing(basicPack(4))!!.let { assertFalse(it.older || it.crossEngine || it.asks) }
        assertNull("one the import refuses", replacing(basicPack(1)))
        replacing(funPack(1))!!.let {
            assertEquals(3, it.installed.version)
            assertTrue(it.crossEngine && it.asks)
            assertFalse("a lower version of another engine is not older", it.older)
        }
        shelf.take(funPack(2))
        replacing(basicPack(4))!!.let { assertTrue(it.crossEngine && !it.older) }
        replacing(funPack(1))!!.let { assertTrue(it.older && !it.crossEngine) }
    }
}
