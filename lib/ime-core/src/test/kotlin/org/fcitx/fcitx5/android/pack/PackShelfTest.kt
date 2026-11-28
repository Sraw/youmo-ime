/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.pack.TestPacks.Companion.TEXT_FILES
import org.fcitx.fcitx5.android.pack.TestPacks.Companion.VOICE_FILES
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.File
import java.io.FilterInputStream
import java.io.IOException
import java.io.InputStream

class PackShelfTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val packs = TestPacks()
    private val needs = mapOf(PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 2, 3), PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1))
    private val root by lazy { tmp.newFolder("packs") }

    private fun shelf(trusted: List<ByteArray> = listOf(packs.publicKey), margin: Long = 0) =
        PackShelf(root, trusted, needs, margin).apply { load() }

    private fun text(version: Int = 3, format: Int = 2, files: Map<String, ByteArray> = TEXT_FILES) =
        packs.pack(PackKind.TEXT, files, version, format)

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

    @Test
    fun `a good pack is imported, used, and found again by the next start`() {
        val shelf = shelf()
        assertSame(PackStatus.Missing, shelf.status(PackKind.TEXT))
        assertNull(shelf.dir(PackKind.TEXT))
        var last = 0L
        val result = shelf.import(ByteArrayInputStream(text())) { copied, total ->
            assertTrue(copied in last..total)
            last = copied
        }
        assertTrue(result is ImportResult.Imported)
        assertNull((result as ImportResult.Imported).replaced)
        assertEquals(TEXT_FILES.values.sumOf { it.size }.toLong(), last)
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
        assertSame(PackStatus.Missing, shelf.status(PackKind.VOICE))
        // a restart: the app's next process
        assertReady(shelf(), PackKind.TEXT, 3, TEXT_FILES)
        assertEquals(1, leftovers(PackKind.TEXT).size)
    }

    // each rename's directory synced after it: the generation's, then `current`'s
    @Test
    fun `an import syncs the pack's directory after each rename`() {
        val synced = ArrayList<String>()
        val shelf = PackShelf(root, listOf(packs.publicKey), needs, 0) { synced += it.name }.apply { load() }
        shelf.take(text())
        assertEquals(listOf(PackKind.TEXT.id, PackKind.TEXT.id), synced)
        assertTrue(PackShelf.syncDirectory(root))
    }

    // what an import would replace is asked first: the head's manifest, ours only
    @Test
    fun `a pack's manifest is read from its head and the one there is known`() {
        val shelf = shelf()
        assertNull(shelf.installed(PackKind.TEXT))
        assertEquals(4, shelf.manifestOf(ByteArrayInputStream(text(version = 4)))!!.version)
        assertNull("another key's", shelf.manifestOf(ByteArrayInputStream(TestPacks().pack(PackKind.TEXT, TEXT_FILES, 4, 2))))
        assertNull("no zip", shelf.manifestOf(ByteArrayInputStream(byteArrayOf(1, 2, 3))))
        // the provider's stream failing other than by I/O: none, said by the import that follows
        assertNull("a SecurityException", shelf.manifestOf(object : InputStream() { override fun read(): Int = throw SecurityException("denied") }))
        shelf.take(text(version = 4))
        assertEquals(4, shelf.installed(PackKind.TEXT)!!.version)
    }

    @Test
    fun `the same pack again copies nothing`() {
        val shelf = shelf()
        shelf.take(text())
        val dir = shelf.dir(PackKind.TEXT)
        assertTrue(shelf.take(text()) is ImportResult.AlreadyThere)
        assertEquals(dir, shelf.dir(PackKind.TEXT))
    }

    // a byte of a file in use changed, its size not (what a start does not see)
    private fun damage(shelf: PackShelf, kind: PackKind, path: String) {
        val file = File(shelf.dir(kind)!!, path)
        val bytes = file.readBytes()
        bytes[0] = (bytes[0].toInt() xor 1).toByte()
        file.writeBytes(bytes)
    }

    @Test
    fun `the same pack again over one damaged is copied anew, not already there`() {
        val shelf = shelf()
        shelf.take(text())
        val dir = shelf.dir(PackKind.TEXT)
        damage(shelf, PackKind.TEXT, "engine/pinyin.data")
        val result = shelf.take(text())
        assertTrue("$result", result is ImportResult.Imported)
        assertNotEquals(dir, shelf.dir(PackKind.TEXT))
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
        shelf.sweep()
        assertEquals(listOf(shelf.dir(PackKind.TEXT)!!.name), leftovers(PackKind.TEXT))
    }

    @Test
    fun `a pack read through and found changed is damaged till imported again`() {
        val shelf = shelf()
        shelf.take(text())
        shelf.take(packs.pack(PackKind.VOICE, VOICE_FILES))
        assertFalse(shelf.verify(PackKind.TEXT))
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
        assertFalse(PackShelf(tmp.newFolder(), listOf(packs.publicKey), needs).apply { load() }.verify(PackKind.TEXT))
        damage(shelf, PackKind.TEXT, "engine/pinyin.data")
        assertTrue(shelf.verify(PackKind.TEXT))
        val status = shelf.status(PackKind.TEXT)
        assertTrue("$status", status is PackStatus.Damaged)
        assertEquals(3, (status as PackStatus.Damaged).manifest.version)
        assertNull(shelf.dir(PackKind.TEXT))
        assertFalse(shelf.verify(PackKind.VOICE))
        assertTrue(shelf.status(PackKind.VOICE) is PackStatus.Ready)
        // a file gone is damage too
        File(shelf.dir(PackKind.VOICE)!!, VOICE_FILES.keys.first()).delete()
        assertTrue(shelf.verify(PackKind.VOICE))
        // the same pack imported again mends it
        val result = shelf.take(text())
        assertTrue("$result", result is ImportResult.Imported)
        assertEquals(3, (result as ImportResult.Imported).replaced?.version)
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
        assertFalse(shelf.verify(PackKind.TEXT))
    }

    // the damage found survives a restart till imported again
    @Test
    fun `a pack found damaged stays so after a restart till imported again`() {
        val shelf = shelf()
        shelf.take(text())
        val gen = shelf.dir(PackKind.TEXT)!!
        damage(shelf, PackKind.TEXT, "engine/pinyin.data")
        assertTrue(shelf.verify(PackKind.TEXT))
        assertTrue(File(gen, PackShelf.DAMAGED).exists())
        val restarted = shelf()
        val status = restarted.status(PackKind.TEXT)
        assertTrue("$status", status is PackStatus.Damaged)
        assertEquals(3, (status as PackStatus.Damaged).manifest.version)
        assertNull(restarted.dir(PackKind.TEXT))
        assertSame(VerifyDue.NONE, restarted.due(PackKind.TEXT))
        val result = restarted.take(text())
        assertTrue("$result", result is ImportResult.Imported)
        assertReady(restarted, PackKind.TEXT, 3, TEXT_FILES)
        assertReady(shelf(), PackKind.TEXT, 3, TEXT_FILES)
        assertFalse(shelf().verify(PackKind.TEXT))
    }

    // read through at the first start after an import, then once its 30 days are past
    @Test
    fun `a pack is read through once after its import, then after 30 days, the time kept by the next start`() {
        var now = 1_000_000_000_000L
        fun shelf() = PackShelf(root, listOf(packs.publicKey), needs, 0, { now }).apply { load() }
        val shelf = shelf()
        assertSame(VerifyDue.NONE, shelf.due(PackKind.TEXT))
        shelf.take(text())
        assertSame(VerifyDue.UNVERIFIED, shelf.due(PackKind.TEXT))
        // the import's own check is of the bytes as written, not as kept: still due at the next start
        assertSame(VerifyDue.UNVERIFIED, shelf().due(PackKind.TEXT))
        assertFalse(shelf.verify(PackKind.TEXT))
        assertSame(VerifyDue.NONE, shelf.due(PackKind.TEXT))
        assertEquals("$now", File(shelf.dir(PackKind.TEXT), PackShelf.VERIFIED).readText())
        val read = now
        now += PackShelf.VERIFY_EVERY_MS
        assertSame(VerifyDue.NONE, shelf().due(PackKind.TEXT))
        now += 1
        assertSame(VerifyDue.STALE, shelf().due(PackKind.TEXT))
        // the clock set back past a day: when it was read is not known
        now = read - 2 * 24 * 60 * 60 * 1000L
        assertSame(VerifyDue.STALE, shelf().due(PackKind.TEXT))
        now = read - 60_000
        assertSame(VerifyDue.NONE, shelf().due(PackKind.TEXT))
        // the mark half written: read through again
        File(shelf.dir(PackKind.TEXT), PackShelf.VERIFIED).writeText("x")
        assertSame(VerifyDue.UNVERIFIED, shelf().due(PackKind.TEXT))
        val again = shelf()
        assertTrue(again.take(text()) is ImportResult.AlreadyThere)
        assertSame(VerifyDue.NONE, again.due(PackKind.TEXT))
        assertSame(VerifyDue.NONE, shelf().due(PackKind.TEXT))
    }

    // the same pack again is read through, its progress told as an import's
    @Test
    fun `the same pack again tells how far its read through got`() {
        val shelf = shelf()
        shelf.take(text())
        var last = 0L
        var total = 0L
        assertTrue(
            shelf.import(ByteArrayInputStream(text())) { read, of ->
                assertTrue(read in last..of)
                last = read
                total = of
            } is ImportResult.AlreadyThere,
        )
        assertEquals(TEXT_FILES.values.sumOf { it.size }.toLong(), total)
        assertEquals(total, last)
    }

    // an import while a verify reads: the new pack neither marked damaged nor verified
    @Test
    fun `a verify whose pack is replaced as it reads leaves the new pack as it is`() {
        val reached = java.util.concurrent.CountDownLatch(1)
        val go = java.util.concurrent.CountDownLatch(1)
        val shelf = PackShelf(root, listOf(packs.publicKey), needs, 0, afterRead = {
            reached.countDown()
            go.await()
        }).apply { load() }
        shelf.take(text())
        val old = shelf.dir(PackKind.TEXT)!!
        damage(shelf, PackKind.TEXT, "engine/pinyin.data")
        var found: Boolean? = null
        val verify = Thread { found = shelf.verify(PackKind.TEXT) }.apply { start() }
        val files = TEXT_FILES + ("engine/english.data" to "en".toByteArray())
        try {
            assertTrue(reached.await(5, java.util.concurrent.TimeUnit.SECONDS))
            assertTrue(shelf.take(text(version = 4, files = files)) is ImportResult.Imported)
        } finally {
            go.countDown()
        }
        verify.join(5000)
        assertFalse("the verify still runs", verify.isAlive)
        assertEquals(false, found)
        assertReady(shelf, PackKind.TEXT, 4, files)
        assertSame(VerifyDue.UNVERIFIED, shelf.due(PackKind.TEXT))
        assertFalse(File(old, PackShelf.DAMAGED).exists())
        assertReady(PackShelf(root, listOf(packs.publicKey), needs, 0).apply { load() }, PackKind.TEXT, 4, files)
        lateinit var intact: PackShelf
        var imported = false
        intact = PackShelf(root, listOf(packs.publicKey), needs, 0, afterRead = {
            if (!imported) {
                imported = true
                assertTrue(intact.take(text(version = 5)) is ImportResult.Imported)
            }
        }).apply { load() }
        assertFalse(intact.verify(PackKind.TEXT))
        assertEquals(5, (intact.status(PackKind.TEXT) as PackStatus.Ready).manifest.version)
        assertSame(VerifyDue.UNVERIFIED, intact.due(PackKind.TEXT))
    }

    // a file gone is damage; one the disk cannot read now says nothing of the pack
    @Test
    fun `a file that cannot be read now is neither damage nor verified`() {
        var failing = true
        val shelf = PackShelf(root, listOf(packs.publicKey), needs, 0, openFile = { file ->
            if (failing && file.name == "pinyin.data") throw IOException("EIO") else file.inputStream()
        }).apply { load() }
        shelf.take(text())
        assertFalse(shelf.verify(PackKind.TEXT))
        assertTrue(shelf.status(PackKind.TEXT) is PackStatus.Ready)
        assertSame(VerifyDue.UNVERIFIED, shelf.due(PackKind.TEXT))
        assertFalse(File(shelf.dir(PackKind.TEXT), PackShelf.DAMAGED).exists())
        // the same pack again, unreadable: copied anew, not taken for there
        assertTrue(shelf.take(text()) is ImportResult.Imported)
        failing = false
        assertFalse(shelf.verify(PackKind.TEXT))
        assertSame(VerifyDue.NONE, shelf.due(PackKind.TEXT))
    }

    // FileNotFoundException for a file that is there (EMFILE, EACCES) is no damage
    @Test
    fun `a file there that cannot be opened now is no damage`() {
        var failing = true
        val shelf = PackShelf(root, listOf(packs.publicKey), needs, 0, openFile = { file ->
            if (failing && file.name == "pinyin.data") {
                throw java.io.FileNotFoundException("${file.path} (Too many open files)")
            }
            file.inputStream()
        }).apply { load() }
        shelf.take(text())
        assertTrue(File(shelf.dir(PackKind.TEXT), "engine/pinyin.data").exists())
        assertFalse(shelf.verify(PackKind.TEXT))
        assertTrue(shelf.status(PackKind.TEXT) is PackStatus.Ready)
        assertFalse(File(shelf.dir(PackKind.TEXT), PackShelf.DAMAGED).exists())
        assertSame(VerifyDue.UNVERIFIED, shelf.due(PackKind.TEXT))
        assertTrue(shelf.take(text()) is ImportResult.Imported)
        failing = false
        File(shelf.dir(PackKind.TEXT), "engine/pinyin.data").delete()
        assertTrue(shelf.verify(PackKind.TEXT))
        assertTrue(shelf.status(PackKind.TEXT) is PackStatus.Damaged)
    }

    @Test
    fun `a newer pack replaces the old one, which is deleted`() {
        val shelf = shelf()
        shelf.take(text())
        val old = shelf.dir(PackKind.TEXT)!!
        val files = TEXT_FILES + ("engine/english.data" to "en".toByteArray())
        val result = shelf.take(text(version = 4, files = files))
        assertEquals(3, (result as ImportResult.Imported).replaced?.version)
        assertReady(shelf, PackKind.TEXT, 4, files)
        // kept till swept: the host restarted on the new one first
        assertTrue(old.exists())
        shelf.sweep()
        assertFalse(old.exists())
        assertEquals(1, leftovers(PackKind.TEXT).size)
        assertReady(shelf, PackKind.TEXT, 4, files)
    }

    // the older one imported over the newer, the result saying what it replaced
    @Test
    fun `an older pack is imported over a newer one`() {
        val shelf = shelf()
        shelf.take(text(version = 4))
        val result = shelf.take(text(version = 3, files = TEXT_FILES + ("engine/english.data" to "en".toByteArray())))
        assertTrue("$result", result is ImportResult.Imported)
        assertEquals(4, (result as ImportResult.Imported).replaced?.version)
        assertEquals(3, result.manifest.version)
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
    }

    @Test
    fun `a voice pack first, then the text pack, each its own`() {
        val shelf = shelf()
        assertTrue(shelf.take(packs.pack(PackKind.VOICE, VOICE_FILES)) is ImportResult.Imported)
        assertSame(PackStatus.Missing, shelf.status(PackKind.TEXT))
        assertTrue(shelf.take(text()) is ImportResult.Imported)
        assertReady(shelf, PackKind.VOICE, 1, VOICE_FILES)
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
        val again = shelf()
        assertReady(again, PackKind.VOICE, 1, VOICE_FILES)
        assertReady(again, PackKind.TEXT, 3, TEXT_FILES)
    }

    @Test
    fun `a pack signed by another key is refused, and nothing is copied`() {
        val shelf = shelf()
        val other = TestPacks()
        val why = shelf.take(other.pack(PackKind.TEXT, TEXT_FILES, 3, 2)).refused<Refusal.BadSignature>()
        assertEquals(PackManifest.keyName(other.publicKey), why.key)
        assertSame(PackStatus.Missing, shelf.status(PackKind.TEXT))
        assertEquals(emptyList<String>(), leftovers(PackKind.TEXT))
    }

    @Test
    fun `a manifest changed after it was signed is refused`() {
        val manifest = packs.manifest(PackKind.TEXT, TEXT_FILES, 3, 2)
        val signature = packs.sign(manifest)
        val changed = String(manifest).replace("\"version\": 3", "\"version\": 9").toByteArray()
        shelf().take(packs.pack(PackKind.TEXT, TEXT_FILES, manifest = changed, signature = signature)).refused<Refusal.BadSignature>()
    }

    @Test
    fun `a file whose hash differs is refused, the old pack kept, the copy deleted`() {
        val shelf = shelf()
        shelf.take(text())
        val wrong = packs.manifest(PackKind.TEXT, TEXT_FILES, 4, 2, sha = mapOf("engine/table/wbx.data" to "0".repeat(64)))
        val why = shelf.take(packs.pack(PackKind.TEXT, TEXT_FILES, manifest = wrong)).refused<Refusal.BadFile>()
        assertEquals("engine/table/wbx.data", why.path)
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
        assertEquals(1, leftovers(PackKind.TEXT).size)
    }

    @Test
    fun `a file's bytes changed in the zip are a bad file, not an unreadable one`() {
        val bytes = text()
        val at = indexOf(bytes, ByteArray(1000) { it.toByte() }) + 500
        bytes[at] = (bytes[at] + 1).toByte()
        assertEquals("engine/pinyin.data", shelf().take(bytes).refused<Refusal.BadFile>().path)
    }

    private fun indexOf(haystack: ByteArray, needle: ByteArray): Int =
        (0..haystack.size - needle.size).first { i -> needle.indices.all { haystack[i + it] == needle[it] } }

    @Test
    fun `files not as the manifest lists them are refused`() {
        val shelf = shelf()
        // one more than it lists, one fewer, one longer, one outside the pack's directory
        val extra = TEXT_FILES + ("engine/table/zrm.data" to byteArrayOf(1))
        assertEquals("engine/table/zrm.data", shelf.take(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, entries = extra)).refused<Refusal.BadFile>().path)
        val fewer = TEXT_FILES - "handwriting/chars.txt"
        assertEquals("handwriting/chars.txt", shelf.take(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, entries = fewer)).refused<Refusal.BadFile>().path)
        val longer = TEXT_FILES + ("engine/table/wbx.data" to "wubi!".toByteArray())
        assertEquals("engine/table/wbx.data", shelf.take(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, entries = longer)).refused<Refusal.BadFile>().path)
        val slip = TEXT_FILES + ("../../evil" to byteArrayOf(1))
        shelf.take(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, entries = slip)).refused<Refusal.BadFile>()
        assertFalse(File(root.parentFile, "evil").exists())
        assertSame(PackStatus.Missing, shelf.status(PackKind.TEXT))
        assertEquals(emptyList<String>(), leftovers(PackKind.TEXT))
    }

    // a file listed once, in the zip twice: the zip writer refuses a name twice, so it is patched in
    @Test
    fun `a file twice in the zip is refused`() {
        val shelf = shelf()
        val twin = "engine/table/wbx.datb"
        val bytes = packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, entries = TEXT_FILES + (twin to TEXT_FILES.getValue("engine/table/wbx.data")))
        val from = twin.toByteArray()
        val to = "engine/table/wbx.data".toByteArray()
        var patched = 0
        var i = 0
        while (i <= bytes.size - from.size) {
            if ((from.indices).all { bytes[i + it] == from[it] }) {
                to.copyInto(bytes, i)
                patched++
            }
            i++
        }
        assertEquals("the local header's name and the central directory's", 2, patched)
        assertEquals("engine/table/wbx.data", shelf.take(bytes).refused<Refusal.BadFile>().path)
        assertSame(PackStatus.Missing, shelf.status(PackKind.TEXT))
    }

    // a file longer than listed is refused as its bytes pass the size: the copy never holds more
    @Test
    fun `a file longer than listed is refused before it is written past its size`() {
        val shelf = shelf()
        val longer = TEXT_FILES + ("handwriting/chars.txt" to ByteArray(1 shl 20))
        var most = 0L
        var total = 0L
        val result = shelf.import(ByteArrayInputStream(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, entries = longer))) { copied, of ->
            most = maxOf(most, copied)
            total = of
        }
        assertEquals("handwriting/chars.txt", result.refused<Refusal.BadFile>().path)
        assertTrue("$most > $total", most <= total)
    }

    // the manifest and its signature first, by name: other names or the other order are no pack
    @Test
    fun `the manifest and its signature must be the first two entries by name`() {
        val shelf = shelf()
        val manifest = packs.manifest(PackKind.TEXT, TEXT_FILES, 3, 2)
        val signature = packs.sign(manifest)
        fun zip(vararg entries: Pair<String, ByteArray>): ByteArray {
            val out = java.io.ByteArrayOutputStream()
            java.util.zip.ZipOutputStream(out).use { z -> entries.forEach { (name, bytes) -> TestPacks.stored(z, name, bytes) } }
            return out.toByteArray()
        }
        val files = TEXT_FILES.map { it.key to it.value }.toTypedArray()
        assertTrue(shelf.take(zip(PackManifest.NAME to manifest, PackManifest.SIGNATURE to signature, *files)) is ImportResult.Imported)
        val other = shelf()
        other.take(zip("pack.json" to manifest, PackManifest.SIGNATURE to signature, *files)).refused<Refusal.NotAPack>()
        other.take(zip(PackManifest.NAME to manifest, "pack.sig" to signature, *files)).refused<Refusal.NotAPack>()
        other.take(zip(PackManifest.SIGNATURE to signature, PackManifest.NAME to manifest, *files)).refused<Refusal.NotAPack>()
    }

    @Test
    fun `a manifest naming a path not its pack's, or an unsafe one, is no pack`() {
        val shelf = shelf()
        shelf.take(packs.pack(PackKind.TEXT, mapOf("voice/encoder.ort" to byteArrayOf(1)), 3, 2)).refused<Refusal.NotAPack>()
        shelf.take(packs.pack(PackKind.TEXT, mapOf("engine/table/../x" to byteArrayOf(1)), 3, 2)).refused<Refusal.NotAPack>()
        val unknown = """{"pack": "music", "version": 1, "format": 1, "files": []}""".toByteArray()
        shelf.take(packs.pack(PackKind.TEXT, emptyMap(), manifest = unknown)).refused<Refusal.NotAPack>()
    }

    @Test
    fun `what is no pack at all is said so`() {
        val shelf = shelf()
        shelf.take("hello".toByteArray()).refused<Refusal.NotAPack>()
        shelf.take(ByteArray(0)).refused<Refusal.NotAPack>()
        val out = java.io.ByteArrayOutputStream()
        java.util.zip.ZipOutputStream(out).use { TestPacks.stored(it, "readme.txt", byteArrayOf(1)) }
        shelf.take(out.toByteArray()).refused<Refusal.NotAPack>()
        val manifest = packs.manifest(PackKind.TEXT, TEXT_FILES, 3, 2)
        shelf.take(packs.pack(PackKind.TEXT, TEXT_FILES, manifest = manifest, signature = ByteArray(100))).refused<Refusal.NotAPack>()
    }

    @Test
    fun `an entry name that is not UTF-8 is no pack, not a crash`() {
        val shelf = shelf()
        // ZipInputStream throws IllegalArgumentException on a malformed UTF-8 name; it used to kill the process
        val bad = String(byteArrayOf(0xff.toByte(), 'a'.code.toByte()), Charsets.ISO_8859_1)
        val out = java.io.ByteArrayOutputStream()
        java.util.zip.ZipOutputStream(out, Charsets.ISO_8859_1).use { TestPacks.stored(it, bad, byteArrayOf(1)) }
        shelf.take(out.toByteArray()).refused<Refusal.NotAPack>()
        val files = TEXT_FILES + ("engine/table/$bad" to byteArrayOf(1))
        shelf.take(packs.pack(PackKind.TEXT, TEXT_FILES, 3, 2, entries = files, charset = Charsets.ISO_8859_1)).refused<Refusal.NotAPack>()
        assertSame(PackStatus.Missing, shelf.status(PackKind.TEXT))
        assertEquals(emptyList<String>(), leftovers(PackKind.TEXT))
        assertTrue(shelf.take(text()) is ImportResult.Imported)
    }

    @Test
    fun `a pack of another format or too old a version is refused, saying what is needed`() {
        val shelf = shelf()
        val older = shelf.take(text(format = 1)).refused<Refusal.Incompatible>()
        assertEquals(PackRequirement.of(PackKind.TEXT, 2, 3), older.needed)
        assertEquals(1, older.manifest.format)
        shelf.take(text(format = 3)).refused<Refusal.Incompatible>()
        assertEquals(2, shelf.take(text(version = 2)).refused<Refusal.Incompatible>().manifest.version)
        assertSame(PackStatus.Missing, shelf.status(PackKind.TEXT))
        // told before an import, as the store asks whether to replace a newer one
        fun usable(bytes: ByteArray) = shelf.usable(shelf.manifestOf(ByteArrayInputStream(bytes))!!)
        assertEquals(listOf(false, false, false, true), listOf(text(format = 1), text(format = 3), text(version = 2), text()).map(::usable))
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

    @Test
    fun `a pack the next build no longer takes reads as needing an update, or a newer app`() {
        PackShelf(root, listOf(packs.publicKey), mapOf(PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 2, 3), PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1)), 0)
            .apply { load() }.take(text())
        val newer = PackShelf(root, listOf(packs.publicKey), mapOf(PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 3, 1), PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1)), 0)
        newer.load()
        val status = newer.status(PackKind.TEXT)
        assertTrue("$status", status is PackStatus.NeedsUpdate)
        assertEquals(3..3, (status as PackStatus.NeedsUpdate).needed.formats)
        assertNull(newer.dir(PackKind.TEXT))
        val later = PackShelf(root, listOf(packs.publicKey), mapOf(PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 2, 4), PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1)), 0)
        later.load()
        assertTrue(later.status(PackKind.TEXT) is PackStatus.NeedsUpdate)
        val older = PackShelf(root, listOf(packs.publicKey), mapOf(PackKind.TEXT to PackRequirement.of(PackKind.TEXT, 1, 1), PackKind.VOICE to PackRequirement.of(PackKind.VOICE, 1, 1)), 0)
        older.load()
        assertTrue(older.status(PackKind.TEXT) is PackStatus.NeedsNewerApp)
        newer.take(text(version = 5, format = 3))
        assertReady(newer, PackKind.TEXT, 5, TEXT_FILES)
    }

    @Test
    fun `a pack whose key the next build no longer trusts is not used`() {
        shelf().take(text())
        val rotated = shelf(trusted = listOf(TestPacks().publicKey))
        assertSame(PackStatus.Missing, rotated.status(PackKind.TEXT))
        assertReady(shelf(trusted = listOf(TestPacks().publicKey, packs.publicKey)), PackKind.TEXT, 3, TEXT_FILES)
    }

    @Test
    fun `not enough room is refused before a byte is copied`() {
        val shelf = shelf(margin = Long.MAX_VALUE / 2)
        val why = shelf.take(text()).refused<Refusal.NoSpace>()
        assertTrue(why.need > why.free)
        assertEquals(emptyList<String>(), leftovers(PackKind.TEXT))
    }

    // the storage taken away, or the process killed as it reads
    private class Breaking(input: InputStream, private var left: Int) : FilterInputStream(input) {
        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (left <= 0) throw IOException("gone")
            val n = super.read(b, off, minOf(len, left))
            if (n > 0) left -= n
            return n
        }
    }

    @Test
    fun `a copy cut short keeps the pack in use, and the half copied is deleted`() {
        val shelf = shelf()
        shelf.take(text())
        val next = text(version = 4)
        val why = shelf.import(Breaking(ByteArrayInputStream(next), next.size / 2)).refused<Refusal.Unreadable>()
        assertEquals("gone", why.detail)
        assertReady(shelf, PackKind.TEXT, 3, TEXT_FILES)
        assertEquals(1, leftovers(PackKind.TEXT).size)
    }

    @Test
    fun `what an import killed outright left is deleted at the next start, the old pack used`() {
        shelf().take(text())
        val dir = File(root, PackKind.TEXT.id)
        // killed while copying, and between the generation's rename and the pointer's
        File(dir, ".staging-1/engine").mkdirs()
        File(dir, ".staging-1/engine/pinyin.data").writeText("half")
        File(dir, "g9-9/engine").mkdirs()
        File(dir, "${PackShelf.CURRENT}.tmp").writeText("g9-9")
        val next = shelf()
        assertReady(next, PackKind.TEXT, 3, TEXT_FILES)
        assertEquals(listOf(next.dir(PackKind.TEXT)!!.name), leftovers(PackKind.TEXT))
    }

    // a file of another size: damaged, said so, not as if never imported
    @Test
    fun `a pack whose files are not all there reads as damaged`() {
        val shelf = shelf()
        shelf.take(text())
        File(shelf.dir(PackKind.TEXT), "engine/table/wbx.data").writeText("w")
        val status = shelf().status(PackKind.TEXT)
        assertTrue("$status", status is PackStatus.Damaged)
        File(root, "${PackKind.TEXT.id}/${PackShelf.CURRENT}").writeText("../voice")
        assertSame(PackStatus.Missing, shelf().status(PackKind.TEXT))
    }

    @Test
    fun `a generation's manifest unreadable or not its pack's reads as missing`() {
        val shelf = shelf()
        shelf.take(text())
        val gen = shelf.dir(PackKind.TEXT)!!
        File(gen, PackManifest.SIGNATURE).delete()
        assertSame(PackStatus.Missing, shelf().status(PackKind.TEXT))
        val voice = packs.manifest(PackKind.VOICE, emptyMap())
        File(gen, PackManifest.NAME).writeBytes(voice)
        File(gen, PackManifest.SIGNATURE).writeBytes(packs.sign(voice))
        assertSame(PackStatus.Missing, shelf().status(PackKind.TEXT))
        val junk = "[]".toByteArray()
        File(gen, PackManifest.NAME).writeBytes(junk)
        File(gen, PackManifest.SIGNATURE).writeBytes(packs.sign(junk))
        assertSame(PackStatus.Missing, shelf().status(PackKind.TEXT))
    }

    @Test
    fun `a shelf needs a key and a requirement for each pack`() {
        assertTrue(runCatching { PackShelf(root, emptyList(), needs) }.isFailure)
        assertTrue(runCatching { PackShelf(root, listOf(ByteArray(31)), needs) }.isFailure)
        assertTrue(runCatching { PackShelf(root, listOf(packs.publicKey), needs - PackKind.VOICE) }.isFailure)
    }

    // load(tidy = false) leaves what an import left behind; tidy() deletes it after
    @Test
    fun `a load not tidying leaves the leftovers to tidy after`() {
        shelf().take(text())
        val dir = File(root, PackKind.TEXT.id)
        File(dir, ".staging-1/engine").mkdirs()
        File(dir, "g9-9/engine").mkdirs()
        File(dir, "${PackShelf.CURRENT}.tmp").writeText("g9-9")
        val next = PackShelf(root, listOf(packs.publicKey), needs, 0).apply { load(tidy = false) }
        assertReady(next, PackKind.TEXT, 3, TEXT_FILES)
        assertEquals(4, leftovers(PackKind.TEXT).size)
        next.tidy()
        assertEquals(listOf(next.dir(PackKind.TEXT)!!.name), leftovers(PackKind.TEXT))
    }

    // a pointer that cannot be read now: no pack this time, and nothing deleted
    @Test
    fun `a pointer that cannot be read is no pack and deletes nothing`() {
        shelf().take(text())
        val dir = File(root, PackKind.TEXT.id)
        File(dir, ".staging-1").mkdirs()
        val pointer = File(dir, PackShelf.CURRENT)
        pointer.setReadable(false)
        try {
            assumeTrue("running as a user who reads it anyway", !pointer.canRead())
            val before = leftovers(PackKind.TEXT).toSet()
            assertSame(PackStatus.Missing, shelf().status(PackKind.TEXT))
            assertEquals(before, leftovers(PackKind.TEXT).toSet())
        } finally {
            pointer.setReadable(true)
        }
        assertReady(shelf(), PackKind.TEXT, 3, TEXT_FILES)
    }

    // the pointer's step failing after the generation's rename: the renamed one deleted, the old pack kept
    @Test
    fun `a failure after the generation's rename deletes it`() {
        shelf().take(text())
        val failing = PackShelf(root, listOf(packs.publicKey), needs, 0) { throw IOException("sync") }.apply { load() }
        failing.take(text(version = 4)).refused<Refusal.Unreadable>()
        assertReady(failing, PackKind.TEXT, 3, TEXT_FILES)
        assertEquals(1, leftovers(PackKind.TEXT).size)
    }

    // a 0-byte file the manifest lists, gone: damaged, not ready
    @Test
    fun `an empty file gone reads as damaged`() {
        val shelf = shelf()
        shelf.take(text(files = TEXT_FILES + ("engine/table/empty.data" to ByteArray(0))))
        File(shelf.dir(PackKind.TEXT)!!, "engine/table/empty.data").delete()
        val status = shelf().status(PackKind.TEXT)
        assertTrue("$status", status is PackStatus.Damaged)
    }

    // a SecurityException from the provider: unreadable, not "no pack"
    @Test
    fun `a stream that throws a runtime exception is unreadable`() {
        val denied = object : InputStream() {
            override fun read(): Int = throw SecurityException("denied")
        }
        assertEquals("denied", shelf().import(denied).refused<Refusal.Unreadable>().detail)
    }
}
