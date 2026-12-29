/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

import org.gradle.api.GradleException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream

/** What a release uploads: a mistake here would show only on the day of a release. */
class AssetPacksBundleTest {

    @get:Rule
    val folder = TemporaryFolder()

    private fun listing(id: String, version: Int = 1, content: String = "c-$id", releaseKey: Boolean = true, format: Int = 1): AssetPacksPlugin.Listing {
        val file = folder.root.resolve("packs/${AssetPacksPlugin.filePrefix(id)}$version.youmopack").apply { parentFile.mkdirs() }
        ZipOutputStream(file.outputStream()).use { zip ->
            AssetPacksPlugin.storedBytes(zip, "manifest.json", "{}".toByteArray())
            AssetPacksPlugin.storedBytes(zip, "manifest.sig", ByteArray(64) { it.toByte() })
            AssetPacksPlugin.storedBytes(zip, "engine/$id.data", id.repeat(10_000).toByteArray())
        }
        return AssetPacksPlugin.Listing(id, version, format, file, "s-$id", content, releaseKey)
    }

    private fun apk() = folder.root.resolve("app-release.apk").apply { writeText("apk") }

    @Test
    fun aReleaseIsTheApkAndEachPackAsAFileOfItsOwn() {
        val out = folder.root.resolve("out")
        AssetPacksPlugin.writeBundles(apk(), listOf(listing("text"), listing("voice")), "0.6.0", emptyMap(), out) {
            listOf(folder.root.resolve("youmo-kb-v0.6.0.json").apply { writeText("{}") })
        }
        assertEquals(
            setOf("youmo-0.6.0.apk", "youmo-kb-v0.6.0.json", "youmo-text-v1.youmopack", "youmo-voice-basic-v1.youmopack", "release-packs.json"),
            out.list()!!.toSet(),
        )
    }

    // the import reads the manifest and its signature first, then checks every file against it
    @Test
    fun theTextAndVoicePacksAreCompressedWithTheSameFilesInOrder() {
        fun held(file: File) = ZipFile(file).use { zip -> zip.entries().toList().map { it.name to zip.getInputStream(it).readBytes().toList() } }
        val out = folder.root.resolve("out")
        val packs = listOf(listing("text"), listing("voice"), listing("voice-fun", format = 2))
        AssetPacksPlugin.writeBundles(apk(), packs, "0.8.1", emptyMap(), out)
        val listed = AssetPacksPlugin.Listing.readAll(out.resolve("release-packs.json"))
        for (p in packs) {
            val released = out.resolve(p.file.name)
            assertEquals(p.id, held(p.file), held(released))
            assertEquals(p.id, p.id != "voice-fun", released.length() < p.file.length() / 2)
            assertEquals(p.id, AssetPacksPlugin.sums(released).second, listed.getValue(p.id).sha256)
        }
    }

    // the enhanced pack fills the voice slot too, but is compared with no other pack's listing
    @Test
    fun theEnhancedVoicePackIsNewTheFirstTimeBesideAnUnchangedVoicePack() {
        val out = folder.root.resolve("out")
        val before = mapOf("text" to listing("text"), "voice" to listing("voice", version = 2, content = "c-voice"))
        val fun1 = listing("voice-fun", format = 2)
        AssetPacksPlugin.writeBundles(apk(), listOf(listing("text"), listing("voice", version = 2), fun1), "0.7.0", before, out)
        assertTrue(out.resolve("youmo-voice-enhanced-v1.youmopack").isFile)
        val json = groovy.json.JsonSlurper().parseText(out.resolve("release-packs.json").readText()) as Map<*, *>
        val changed = (json["packs"] as List<*>).associate { (it as Map<*, *>)["pack"] to it["changed"] }
        assertEquals(mapOf("text" to false, "voice" to false, "voice-fun" to true), changed)
        val read = AssetPacksPlugin.Listing.readAll(out.resolve("release-packs.json")).getValue("voice-fun")
        assertEquals(listOf(1, 2), listOf(read.version, read.format))
        // and held to the release key like the rest
        val refused = runCatching {
            AssetPacksPlugin.writeBundles(apk(), listOf(listing("text"), listing("voice"), listing("voice-fun", releaseKey = false)), "0.7.0", emptyMap(), folder.root.resolve("out2"))
        }.exceptionOrNull()
        assertTrue("$refused", refused is IllegalStateException && "voice-fun" in refused.message.orEmpty())
    }

    // the two voice packs share build/packs: `youmo-voice-` matched both, so `single` threw and releaseBundles failed
    @Test
    fun eachPacksListingIsFoundBesideTheOther() {
        val dir = folder.newFolder("packs-dir")
        for (name in listOf("youmo-voice-basic-v2", "youmo-voice-enhanced-v1", "youmo-text-v1")) {
            dir.resolve("$name.json").writeText("{}")
            dir.resolve("$name.youmopack").writeText("")
        }
        assertEquals("youmo-voice-basic-v2.json", AssetPacksPlugin.listingIn(dir, "voice").name)
        assertEquals("youmo-voice-enhanced-v1.json", AssetPacksPlugin.listingIn(dir, "voice-fun").name)
        assertEquals("youmo-text-v1.json", AssetPacksPlugin.listingIn(dir, "text").name)
        dir.resolve("youmo-voice-enhanced-v1.json").delete()
        assertThrows(GradleException::class.java) { AssetPacksPlugin.listingIn(dir, "voice-fun") }
    }

    // a build/packs that 0.7.0's build filled: its names are still each pack's
    @Test
    fun aListingUnderItsOldNameIsStillFound() {
        val dir = folder.newFolder("old-packs")
        for (name in listOf("youmo-voice-v4", "youmo-voice-fun-v1")) dir.resolve("$name.json").writeText("{}")
        assertEquals("youmo-voice-v4.json", AssetPacksPlugin.listingIn(dir, "voice").name)
        assertEquals("youmo-voice-fun-v1.json", AssetPacksPlugin.listingIn(dir, "voice-fun").name)
    }

    @Test
    fun theReleasesListingIsReadBackAsTheNextOnesPrevious() {
        val out = folder.root.resolve("out")
        val before = mapOf("text" to listing("text", content = "c-text"))
        AssetPacksPlugin.writeBundles(apk(), listOf(listing("text"), listing("voice", version = 2)), "0.6.0", before, out)
        val read = AssetPacksPlugin.Listing.readAll(out.resolve("release-packs.json"))
        assertEquals(setOf("text", "voice"), read.keys)
        assertEquals(2, read.getValue("voice").version)
        assertEquals("c-voice", read.getValue("voice").contentSha256)
        val json = groovy.json.JsonSlurper().parseText(out.resolve("release-packs.json").readText()) as Map<*, *>
        val changed = (json["packs"] as List<*>).associate { (it as Map<*, *>)["pack"] to it["changed"] }
        // the text pack as the last release had it: not uploaded again; the voice pack new
        assertEquals(mapOf("text" to false, "voice" to true), changed)
    }

    @Test
    fun aRefusedReleaseWritesNothing() {
        fun write(apkFile: File = apk(), text: AssetPacksPlugin.Listing = listing("text"), voice: AssetPacksPlugin.Listing = listing("voice"), version: String = "0.6.0",
                  before: Map<String, AssetPacksPlugin.Listing> = emptyMap(), profileable: Boolean = false,
                  more: () -> List<File> = { emptyList() }): (File) -> Unit =
            { out -> AssetPacksPlugin.writeBundles(apkFile, listOf(text, voice), version, before, out, profileable, more) }
        val unsigned = folder.root.resolve("app-arm64-v8a-release-unsigned.apk").apply { writeText("apk") }
        // each row's own refusal: one refused for another reason would pass a table that took any refusal
        val stateException = IllegalStateException::class.java
        val gradleException = GradleException::class.java
        val rows = listOf(
            Triple("a pack signed with the test key: a phone with the release build refuses it", stateException to "test key",
                write(text = listing("text", releaseKey = false))),
            Triple("a pack's content changed under the last release's version: phones that have it would not take the new one",
                gradleException to "content changed",
                write(text = listing("text", content = "new"), before = mapOf("text" to listing("text", content = "old")))),
            Triple("a pack's version below the last release's: a phone with the newer one refuses the lower", gradleException to "is below",
                write(voice = listing("voice", version = 1), before = mapOf("voice" to listing("voice", version = 2, content = "old")))),
            // build-03: the APK must be the release's own
            Triple("the APK unsigned (AGP's *-unsigned.apk: no release key set)", gradleException to "is not signed", write(apkFile = unsigned)),
            Triple("a profileable APK: a test build's", gradleException to "profileable", write(profileable = true)),
            Triple("the knowledge bundle not made (a broken docs link)", gradleException to "a broken link", write(more = { throw GradleException("a broken link") })),
            Triple("built past the tag", gradleException to "not a release's tag", write(version = "0.6.0-5-gabc1234")),
            Triple("built off any tag", gradleException to "not a release's tag", write(version = "0.6.0-untagged")),
            Triple("built past a pre-release's tag", gradleException to "not a release's tag", write(version = "0.6.0-beta1-3-gabc1234")),
        )
        val wrong = rows.mapIndexedNotNull { i, (why, refusal, release) ->
            val (kind, word) = refusal
            val out = folder.root.resolve("out-$i")
            val thrown = runCatching { release(out) }.exceptionOrNull()
            when {
                thrown == null -> "$why: not refused"
                thrown::class.java != kind || word !in thrown.message.orEmpty() -> "$why: $thrown"
                out.exists() -> "$why: wrote ${out.list()?.toList()}"
                else -> null
            }
        }
        assertEquals(emptyList<String>(), wrong)
    }

    @Test
    fun aPreReleaseAtItsTagIsShipped() {
        val out = folder.root.resolve("out")
        AssetPacksPlugin.writeBundles(apk(), listOf(listing("text"), listing("voice")), "0.6.1-beta1", emptyMap(), out)
        assertTrue(out.resolve("youmo-0.6.1-beta1.apk").isFile)
    }

    @Test
    fun jsonStringsEscapeQuotesBackslashesAndControlCharacters() {
        assertEquals("\"a\\\"b\\\\c\\u000ad\\u0009\"", AssetPacksPlugin.jsonString("a\"b\\c\nd\t"))
        assertEquals("\"文字\"", AssetPacksPlugin.jsonString("文字"))
    }

    // contract: the build's pack ownership repeats the app's PackKind; one side changed alone shows only on import
    @Test
    fun theOwnedPathsAreTheAppsPackKinds() {
        val source = File(System.getProperty("user.dir"))
            .resolve("../../lib/ime-core/src/main/kotlin/org/fcitx/fcitx5/android/pack/PackManifest.kt").canonicalFile.readText()
        // KIND("id", "engine", listOf(…))
        val kinds = Regex("""(\w+)\(\s*"(\w+)",\s*"[\w-]+",\s*listOf\(([^)]*)\)""").findAll(source).associate { m ->
            m.groupValues[2] to Regex("\"([^\"]+)\"").findAll(m.groupValues[3]).map { it.groupValues[1] }.toList()
        }
        assertEquals(setOf("text", "voice"), kinds.keys)
        // a listing id filling another's slot owns the slot's paths
        AssetPacksPlugin.OWNED.forEach { (id, owned) -> assertEquals(id, kinds.getValue(AssetPacksPlugin.slot(id)), owned) }
    }

    // a minVersion above the version: the build would ship an app that refuses its own pack
    @Test
    fun aMinVersionAboveTheVersionFailsTheBuild() {
        assertEquals(2, AssetPacksPlugin.checkMinVersion("text", 2, 2))
        assertEquals(1, AssetPacksPlugin.checkMinVersion("text", 1, 3))
        assertThrows(GradleException::class.java) { AssetPacksPlugin.checkMinVersion("voice", 3, 2) }
    }

    // the key set as `~/…` or relative: home's and the root project's, not the Gradle daemon's directory
    @Test
    fun theKeyPathIsHomesOrTheRootProjects() {
        val root = File("/r/youmo")
        assertEquals("/home/me/keys/k.pem", AssetPacksPlugin.resolveKeyPath(" ~/keys/k.pem ", root, "/home/me"))
        assertEquals(File(root, "keys/k.pem").path, AssetPacksPlugin.resolveKeyPath("keys/k.pem", root, "/home/me"))
        assertEquals("/abs/k.pem", AssetPacksPlugin.resolveKeyPath("/abs/k.pem", root, "/home/me"))
        assertEquals("", AssetPacksPlugin.resolveKeyPath("", root, "/home/me"))
    }
}
