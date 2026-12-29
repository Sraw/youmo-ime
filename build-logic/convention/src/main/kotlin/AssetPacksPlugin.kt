/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import com.android.build.api.variant.BuildConfigField
import com.android.build.api.variant.BuiltArtifactsLoader
import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputDirectory
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.process.ExecOperations
import javax.inject.Inject
import org.gradle.api.tasks.Optional
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.UntrackedTask
import org.gradle.kotlin.dsl.getByType
import org.gradle.kotlin.dsl.register
import org.gradle.work.DisableCachingByDefault
import java.io.File
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.Signature
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import java.time.LocalDateTime
import java.util.Base64
import java.util.Properties
import java.util.zip.CRC32
import java.util.zip.Deflater
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/** The resource packs: signed reproducible `.youmopack` zips and the release's APK bundles; without `youmo.packKey` only [TEST_KEY_BUILDS] build. */
class AssetPacksPlugin : Plugin<Project> {

    companion object {
        const val PROPERTY_KEY = "youmo.packKey"
        const val ENV_KEY = "YOUMO_PACK_KEY"

        private const val HANDWRITING = "handwriting/"

        /** `packTextIosPack`'s: in the iOS app, never released. */
        const val TEXT_IOS = "text-ios"

        /** PackKind's lists, repeated, by listing id: a pack filling another's slot ([SLOTS]) owns that slot's paths. */
        val OWNED = mapOf(
            "text" to listOf(
                "engine/pinyin.data", "engine/english.data", "engine/sentence-model", "engine/stroke.data",
                "engine/table/", HANDWRITING,
            ),
            "voice" to listOf("voice/"),
            "voice-fun" to listOf("voice/"),
        )

        /** The slot (the manifest's `pack`) of a listing id that is not one: one slot, two engines, two files. */
        val SLOTS = mapOf("voice-fun" to "voice")

        /** The engine a pack's manifest names; the rest name none, read by the app as their slot's first. */
        val ENGINES = mapOf("voice-fun" to "fun")

        /** Made and released alone, never in a bundle nor by `packs`: its models are on few machines, and it is large. */
        val ALONE = listOf("voice-fun")

        fun slot(id: String) = SLOTS[id] ?: id

        /** `packVoiceFunPack`: a task name of words, not of the id's hyphens. */
        fun taskName(id: String) = "pack" + id.split('-').joinToString("") { it.capitalized() } + "Pack"

        /** `PACK_VOICE_FUN_…`: a Java identifier. */
        fun fieldPrefix(id: String) = "PACK_" + id.uppercase().replace('-', '_')

        /** The name a listing id's files carry, where it is not the id: what a user downloads says which voice pack it is. */
        private val FILE_NAMES = mapOf("voice" to "voice-basic", "voice-fun" to "voice-enhanced")

        /** `youmo-voice-basic-v`: [id]'s files start so, then the version; not a prefix of another id's. */
        fun filePrefix(id: String) = "youmo-${FILE_NAMES[id] ?: id}-v"

        fun packFile(dir: File, id: String, version: Int) = dir.resolve("${filePrefix(id)}$version.youmopack")

        /** Never 0: an app told so would download without asking for room. */
        fun packBytes(dir: File, id: String, version: Int): Long {
            val file = packFile(dir, id, version)
            return file.length().also { if (it == 0L) throw GradleException("no $id pack, or an empty one, at $file") }
        }

        /** The prefix [id]'s files had before [FILE_NAMES] (0.7.0's build): `youmo-voice-v` is not a prefix of `youmo-voice-fun-v`. */
        fun oldFilePrefix(id: String) = "youmo-$id-v"

        /** [id]'s listing in [dir], under its name or its old one. */
        fun listingIn(dir: File, id: String): File =
            dir.listFiles().orEmpty().singleOrNull {
                (it.name.startsWith(filePrefix(id)) || it.name.startsWith(oldFilePrefix(id))) && it.name.endsWith(".json")
            } ?: throw GradleException("no single listing of the $id pack in $dir")

        /** The tasks whose outputs make each pack. A data task added to the text pack goes into EngineDataPlugin's DATA_CONFIGURATION too. */
        private val SOURCES = mapOf(
            "text" to listOf(
                EngineDataPlugin.COMPILE_TASK, EngineDataPlugin.ENGLISH_TASK, EngineDataPlugin.MODEL_TASK,
                EngineDataPlugin.TABLES_TASK, HandwritingDataPlugin.EXTRACT_TASK,
            ) + EngineDataPlugin.AUX_TABLE_TASKS,
            "voice" to listOf(VoiceDataPlugin.COPY_TASK),
            "voice-fun" to listOf(VoiceFunDataPlugin.COPY_TASK),
        )

        // a raw Ed25519 key as X.509's SubjectPublicKeyInfo: this prefix, then the 32 bytes
        private val X509_PREFIX = byteArrayOf(0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00)

        // entries' time: a LocalDateTime, as an instant differs by zone; not 1980-01-01, which ZipEntry reads as "before 1980"
        private val ZIP_TIME: LocalDateTime = LocalDateTime.of(1980, 2, 1, 0, 0)

        fun publicKey(raw: ByteArray) = KeyFactory.getInstance("Ed25519").generatePublic(X509EncodedKeySpec(X509_PREFIX + raw))

        fun privateKey(pem: String): PrivateKey {
            val body = pem.lines().filter { !it.startsWith("-----") }.joinToString("")
            return KeyFactory.getInstance("Ed25519").generatePrivate(PKCS8EncodedKeySpec(Base64.getDecoder().decode(body)))
        }

        /** The raw public keys of a `.pub` file: one base64 a line, `#` comments. */
        fun readKeys(file: File): List<ByteArray> = if (!file.isFile) emptyList() else
            file.readLines().map { it.substringBefore('#').trim() }.filter { it.isNotEmpty() }.map {
                Base64.getDecoder().decode(it).also { k -> require(k.size == 32) { "$file: a key of ${k.size} bytes, not 32" } }
            }

        fun sign(key: PrivateKey, message: ByteArray): ByteArray = Signature.getInstance("Ed25519").run {
            initSign(key)
            update(message)
            sign()
        }

        fun verifies(raw: ByteArray, message: ByteArray, signature: ByteArray) = Signature.getInstance("Ed25519").run {
            initVerify(publicKey(raw))
            update(message)
            verify(signature)
        }

        /** Which of [keys] [key] is: its index, or -1 (a probe signed and checked). */
        fun indexOfKey(key: PrivateKey, keys: List<ByteArray>): Int {
            val probe = "youmo pack key".toByteArray()
            val signature = sign(key, probe)
            return keys.indexOfFirst { verifies(it, probe, signature) }
        }

        fun keyName(raw: ByteArray) = hex(MessageDigest.getInstance("SHA-256").digest(raw)).take(16)

        fun stored(zip: ZipOutputStream, name: String, size: Long, crc: Long, write: (ZipOutputStream) -> Unit) {
            val entry = ZipEntry(name)
            entry.method = ZipEntry.STORED
            entry.size = size
            entry.compressedSize = size
            entry.crc = crc
            entry.timeLocal = ZIP_TIME
            zip.putNextEntry(entry)
            write(zip)
            zip.closeEntry()
        }

        fun storedBytes(zip: ZipOutputStream, name: String, bytes: ByteArray) =
            stored(zip, name, bytes.size.toLong(), CRC32().apply { update(bytes) }.value) { it.write(bytes) }

        fun storedFile(zip: ZipOutputStream, name: String, file: File, crc: Long) =
            stored(zip, name, file.length(), crc) { out -> file.inputStream().use { it.copyTo(out, 1 shl 16) } }

        /** The packs a release has [smaller]: the enhanced voice pack would lose a twentieth, not worth a new file for the same version. */
        private val SMALLER = setOf("text", "voice")

        /**
         * [pack] with its files compressed, for a download: the app's import (since 0.6.0) takes it and keeps the files as they
         * were. Not for a pack an app carries, which is mapped in place.
         */
        fun smaller(pack: File, out: File) {
            ZipInputStream(pack.inputStream().buffered(1 shl 16)).use { from ->
                ZipOutputStream(out.outputStream().buffered(1 shl 16)).use { to ->
                    to.setLevel(Deflater.BEST_COMPRESSION)
                    generateSequence { from.nextEntry }.forEach { e ->
                        to.putNextEntry(ZipEntry(e.name).apply { timeLocal = ZIP_TIME })
                        from.copyTo(to, 1 shl 16)
                        to.closeEntry()
                    }
                }
            }
        }

        fun sums(file: File): Pair<Long, String> {
            val crc = CRC32()
            val sha = MessageDigest.getInstance("SHA-256")
            val buffer = ByteArray(1 shl 16)
            file.inputStream().use { input ->
                while (true) {
                    val n = input.read(buffer)
                    if (n < 0) break
                    crc.update(buffer, 0, n)
                    sha.update(buffer, 0, n)
                }
            }
            return crc.value to hex(sha.digest())
        }

        /** Whether [now] changed since [old]; content changed under the same version fails, as the app could not tell them apart. */
        fun changed(old: Listing?, now: Listing): Boolean {
            if (old == null) return true
            if (now.version < old.version) {
                throw GradleException("the ${now.id} pack's version ${now.version} is below the last release's ${old.version}: app/packs.properties")
            }
            if (old.contentSha256 != now.contentSha256 && old.version == now.version) {
                throw GradleException("the ${now.id} pack's content changed but its version is still ${now.version}: raise ${now.id}.version in app/packs.properties")
            }
            return old.contentSha256 != now.contentSha256 || old.version != now.version
        }

        /** The app's `PackManifest.contentSha256`, repeated (build-logic does not see ime-core); two tests hold both to the same hex. */
        fun contentSha256(format: Int, files: List<Triple<String, Long, String>>): String = MessageDigest.getInstance("SHA-256").run {
            update("format\t$format\n".toByteArray())
            files.sortedBy { it.first }.forEach { (path, size, sha) -> update("$path\t$size\t$sha\n".toByteArray()) }
            hex(digest())
        }

        /** The listing [ReleaseBundlesTask] compares with: [previous]'s, or none for the first release with packs. */
        fun previousListing(previous: File?, firstRelease: Boolean): Map<String, Listing> = when {
            previous != null && firstRelease ->
                throw GradleException("-PfirstPackRelease, but there is a previous pack listing ($previous): a release after the first compares with it")
            previous != null -> Listing.readAll(previous)
            firstRelease -> emptyMap()
            else -> throw GradleException(
                "no previous pack listing: app/$RELEASED (the last release's release-packs.json) or -PpreviousPacks=<file>; " +
                    "the first release with packs: -PfirstPackRelease",
            )
        }

        const val RELEASED = "packs-released.json"

        /** The build types that also trust the test key: an allow list, so a build type added later trusts the release key only. */
        val TEST_KEY_BUILDS = setOf("debug", "benchmark")

        fun packKeys(buildType: String?, release: List<ByteArray>, test: List<ByteArray>): String =
            (if (buildType in TEST_KEY_BUILDS) release + test else release).joinToString(",") { Base64.getEncoder().encodeToString(it) }

        fun jsonString(s: String) = buildString {
            append('"')
            for (c in s) {
                when {
                    c == '"' || c == '\\' -> append('\\').append(c)
                    c < ' ' -> append("\\u%04x".format(c.code))
                    else -> append(c)
                }
            }
            append('"')
        }

        /** The signing key's path: `~/` is [home], a relative path [root]'s (not the daemon's directory); empty stays empty */
        fun resolveKeyPath(value: String, root: File, home: String): String {
            val path = homed(value, home)
            return if (path.isEmpty() || File(path).isAbsolute) path else root.resolve(path).path
        }

        /** [minVersion], failing when above [version]: the app would refuse its own pack */
        fun checkMinVersion(id: String, minVersion: Int, version: Int): Int {
            if (minVersion > version) throw GradleException("$id.minVersion $minVersion above $id.version $version: the app would refuse its own pack")
            return minVersion
        }

        /**
         * The release's files in [out], with those [more] makes elsewhere: every check runs before anything is written, [more]'s
         * too, so a failed run leaves nothing releasable.
         */
        fun writeBundles(
            apk: File, packs: List<Listing>, version: String, before: Map<String, Listing>, out: File, profileable: Boolean = false,
            more: () -> List<File> = { emptyList() },
        ) {
            if (apk.name.endsWith("-unsigned.apk")) throw GradleException("${apk.name} is not signed: set the release key (SIGN_KEY_FILE or SIGN_KEY_BASE64, BUILDING.md)")
            if (profileable) throw GradleException("buildProfileable is set: a release APK is never profileable (unset BUILD_PROFILEABLE / -PbuildProfileable)")
            if (!Versions.isTaggedName(version)) throw GradleException("version $version is not a release's tag: build at the release's tag (git tag v<version>)")
            packs.forEach { check(it.releaseKey) { "the ${it.id} pack is signed with the test key: a release ships the release key's" } }
            val changed = packs.map { changed(before[it.id], it) }
            val made = more()
            out.deleteRecursively()
            out.mkdirs()
            apk.copyTo(out.resolve("youmo-$version.apk"))
            made.forEach { it.copyTo(out.resolve(it.name)) }
            val lines = packs.zip(changed) { p, c ->
                val file = out.resolve(p.file.name)
                if (p.id in SMALLER) smaller(p.file, file) else p.file.copyTo(file)
                "  {\"pack\": ${jsonString(p.id)}, \"version\": ${p.version}, \"format\": ${p.format}, \"file\": ${jsonString(p.file.name)}, " +
                    "\"size\": ${file.length()}, \"sha256\": \"${sums(file).second}\", \"contentSha256\": \"${p.contentSha256}\", \"changed\": $c}"
            }
            out.resolve("release-packs.json").writeText("{\"app\": ${jsonString(version)}, \"packs\": [\n${lines.joinToString(",\n")}\n]}\n")
        }
    }

    override fun apply(target: Project) {
        val root = target.rootProject.layout.projectDirectory
        val keysDir = target.layout.projectDirectory.dir("pack-keys")
        val packsProps = packsProperties(target)
        fun prop(name: String) = packsProperty(packsProps, name)

        val local = target.providers.fileContents(root.file("local.properties")).asText.map { text ->
            Properties().apply { load(text.reader()) }.getProperty(PROPERTY_KEY).orEmpty()
        }.orElse("")
        val keyPath = target.providers.environmentVariable(ENV_KEY)
            .orElse(target.providers.gradleProperty(PROPERTY_KEY))
            .orElse(local)
            .map { resolveKeyPath(it, root.asFile, System.getProperty("user.home")) }
        val testKey = keysDir.file("test-ed25519.pem")

        fun PackTask.signed() {
            group = "build"
            key.set(keyPath)
            this.testKey.set(testKey)
            releaseKeys.set(keysDir.file("release.pub"))
            // the packs share build/packs (uat.py and emulator_test read it): each task deletes only its own files
            outputDir.set(target.layout.buildDirectory.dir("packs"))
        }

        val packs = OWNED.keys.associateWith { id ->
            target.tasks.register<PackTask>(taskName(id)) {
                signed()
                description = "The $id resource pack, signed"
                packId.set(id)
                slot.set(slot(id))
                ENGINES[id]?.let(engine::set)
                version.set(prop("$id.version"))
                format.set(prop("$id.format"))
                owned.set(OWNED.getValue(id))
                sources.from(SOURCES.getValue(id).map { target.tasks.named(it) })
            }
        }
        // under the text pack's own version: an import of the full one is compared with it
        target.tasks.register<PackTask>(taskName(TEXT_IOS)) {
            signed()
            description = "The text pack the iOS app carries: without handwriting, which iOS has none of, and 魔然's codes"
            packId.set(TEXT_IOS)
            slot.set("text")
            version.set(prop("text.version"))
            format.set(prop("text.format"))
            owned.set(OWNED.getValue("text") - HANDWRITING)
            // 魔然's CC BY-NC-SA forbids further restrictions, which the App Store's encryption is
            sources.from((SOURCES.getValue("text") - HandwritingDataPlugin.EXTRACT_TASK - EngineDataPlugin.AUX_MORAN_TASK).map { target.tasks.named(it) })
        }
        target.tasks.register("packs") {
            group = "build"
            description = "The text and voice packs, signed (not ${ALONE.joinToString()}: its own task)"
            dependsOn(packs.filterKeys { it !in ALONE }.values)
        }

        val components = target.extensions.getByType<ApplicationAndroidComponentsExtension>()
        val release = readKeys(keysDir.file("release.pub").asFile)
        val test = readKeys(keysDir.file("test.pub").asFile)
        components.onVariants { variant ->
            val fields = variant.buildConfigFields ?: return@onVariants
            fields.put(
                "PACK_KEYS",
                BuildConfigField("String", jsonString(packKeys(variant.buildType, release, test)), "the Ed25519 keys whose packs this build takes"),
            )
            for (id in OWNED.keys) {
                val field = fieldPrefix(id)
                val minVersion = checkMinVersion(id, prop("$id.minVersion"), prop("$id.version"))
                fields.put("${field}_FORMAT", BuildConfigField("int", prop("$id.format").toString(), "the $id pack's data format this build reads"))
                fields.put("${field}_MIN_VERSION", BuildConfigField("int", minVersion.toString(), "the oldest $id pack this build takes"))
            }
            val textMinFormat = prop("text.minFormat")
            if (textMinFormat > prop("text.format")) throw GradleException("text.minFormat $textMinFormat above text.format: the app would refuse its own pack")
            fields.put("PACK_TEXT_MIN_FORMAT", BuildConfigField("int", textMinFormat.toString(), "the oldest text pack format this build reads"))
            // Google Play's build ships the pack itself: an older one installed is replaced by it
            if (variant.buildType == "play") {
                val textVersion = prop("text.version")
                fields.put("PACK_TEXT_VERSION", BuildConfigField("int", textVersion.toString(), "the text pack in the AAB"))
                // from the pack made: the room its download and import need
                val bytes = packs.getValue("text").flatMap { it.outputDir }.map { packBytes(it.asFile, "text", textVersion) }
                fields.put("PACK_TEXT_BYTES", bytes.map { BuildConfigField("long", "${it}L", "its size") })
            }
            if (variant.buildType !in TEST_KEY_BUILDS && release.isEmpty()) {
                // a release that trusted no key would take no pack, and one that trusted the test key anyone's
                val check = target.tasks.register("checkPackKeys${variant.name.replaceFirstChar(Char::uppercase)}") {
                    doLast { throw GradleException("app/pack-keys/release.pub has no key: a release build must trust the release key (never the test key)") }
                }
                target.tasks.matching { it.name == "pre${variant.name.replaceFirstChar(Char::uppercase)}Build" }.configureEach { dependsOn(check) }
            }
            if (variant.name == "release") {
                target.tasks.register<ReleaseBundlesTask>("releaseBundles") {
                    group = "build"
                    description = "What a release uploads: the APK, the text and voice packs, which packs changed, the group bot's knowledge"
                    apkDir.set(variant.artifacts.get(SingleArtifact.APK))
                    loader.set(variant.artifacts.getBuiltArtifactsLoader())
                    textPack.set(packs.getValue("text").flatMap { it.outputDir })
                    voicePack.set(packs.getValue("voice").flatMap { it.outputDir })
                    voiceFunPack.set(packs.getValue("voice-fun").flatMap { it.outputDir })
                    dependsOn(packs.values)
                    versionName.set(variant.outputs.first().versionName)
                    profileable.set(target.buildProfileable)
                    val released = target.layout.projectDirectory.file(RELEASED)
                    previous.set(
                        target.providers.gradleProperty("previousPacks").map { root.file(it) }
                            .orElse(target.provider { released.takeIf { it.asFile.isFile } }),
                    )
                    firstRelease.set(target.providers.gradleProperty("firstPackRelease").map { it != "false" }.orElse(false))
                    releaseKeys.set(keysDir.file("release.pub"))
                    docsDir.set(root.dir("docs"))
                    outputDir.set(target.layout.buildDirectory.dir("release-bundles"))
                }
            }
        }
    }

    @DisableCachingByDefault(because = "hundreds of MB, quicker made than fetched")
    abstract class PackTask : DefaultTask() {
        @get:Input
        abstract val packId: Property<String>

        /** The manifest's `pack`, the app's slot: [packId] unless another fills it. */
        @get:Input
        abstract val slot: Property<String>

        /** The manifest's `engine`, if it names one. */
        @get:Optional
        @get:Input
        abstract val engine: Property<String>

        init {
            slot.convention(packId)
        }

        @get:Input
        abstract val version: Property<Int>

        @get:Input
        abstract val format: Property<Int>

        @get:Input
        abstract val owned: ListProperty<String>

        @get:InputFiles
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val sources: ConfigurableFileCollection

        /** The release key's path, or empty for [testKey]. The path, not the content, is the input: never copied into caches. */
        @get:Input
        abstract val key: Property<String>

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val testKey: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val releaseKeys: RegularFileProperty

        @get:OutputDirectory
        abstract val outputDir: DirectoryProperty

        @TaskAction
        fun pack() {
            val id = packId.get()
            val prefixes = owned.get()
            val files = sources.files.flatMap { dir ->
                dir.walkTopDown().filter { it.isFile }.map { it.relativeTo(dir).invariantSeparatorsPath to it }.toList()
            }.sortedBy { it.first }
            check(files.isNotEmpty()) { "the $id pack has no files" }
            check(files.map { it.first }.toSet().size == files.size) { "the $id pack: a path made twice" }
            files.forEach { (path, _) -> check(prefixes.any { path.startsWith(it) }) { "$path is not the $id pack's (AssetPacksPlugin.OWNED, PackKind)" } }

            val keyPath = key.get()
            val releaseKey = keyPath.isNotEmpty()
            val keyFile = if (releaseKey) File(keyPath) else testKey.get().asFile
            check(keyFile.isFile) { "no pack signing key at $keyFile (${PROPERTY_KEY} in local.properties, or $ENV_KEY)" }
            val privateKey = privateKey(keyFile.readText())
            val publicRaw = if (releaseKey) {
                val trusted = readKeys(releaseKeys.get().asFile)
                val i = indexOfKey(privateKey, trusted)
                check(i >= 0) { "the key at ${PROPERTY_KEY} is not one of app/pack-keys/release.pub's: release builds would refuse its packs" }
                trusted[i]
            } else {
                val trusted = readKeys(testKey.get().asFile.resolveSibling("test.pub"))
                trusted[indexOfKey(privateKey, trusted).also { check(it >= 0) { "test-ed25519.pem is not test.pub's" } }]
            }
            if (!releaseKey) logger.warn("the $id pack is signed with the test key: debug builds take it, release builds do not")

            val digests = files.map { (path, file) -> Triple(path, file, sums(file)) }
            val entries = digests.joinToString(",\n    ") { (path, file, s) ->
                "{\"path\": ${jsonString(path)}, \"size\": ${file.length()}, \"sha256\": \"${s.second}\"}"
            }
            val named = engine.orNull?.let { "\n  \"engine\": ${jsonString(it)}," }.orEmpty()
            val manifest = """
                |{
                |  "pack": ${jsonString(slot.get())},
                |  "version": ${version.get()},
                |  "format": ${format.get()},$named
                |  "key": "${keyName(publicRaw)}",
                |  "files": [
                |    $entries
                |  ]
                |}
                |""".trimMargin().toByteArray()
            val signature = sign(privateKey, manifest)
            check(verifies(publicRaw, manifest, signature))

            val out = outputDir.get().asFile
            out.mkdirs()
            val name = "${filePrefix(id)}${version.get()}"
            // `youmo-voice-` would take the voice-fun pack's files with it; an old-named leftover would be found beside the new
            out.listFiles()?.filter { it.name.startsWith(filePrefix(id)) || it.name.startsWith(oldFilePrefix(id)) }?.forEach { it.delete() }
            val pack = packFile(out, id, version.get())
            ZipOutputStream(pack.outputStream().buffered(1 shl 16)).use { zip ->
                storedBytes(zip, "manifest.json", manifest)
                storedBytes(zip, "manifest.sig", signature)
                digests.forEach { (path, file, s) -> storedFile(zip, path, file, s.first) }
            }
            val content = contentSha256(format.get(), digests.map { (path, file, s) -> Triple(path, file.length(), s.second) })
            out.resolve("$name.json").writeText(
                """
                |{"pack": ${jsonString(id)}, "version": ${version.get()}, "format": ${format.get()},
                | "file": ${jsonString(pack.name)}, "size": ${pack.length()}, "sha256": "${sums(pack).second}",
                | "contentSha256": "$content", "key": "${keyName(publicRaw)}", "releaseKey": $releaseKey}
                |""".trimMargin(),
            )
        }
    }

    // never up to date: an old knowledge bundle uploaded with a right .sha256 says nothing
    @UntrackedTask(because = "build_kb.py reads the changelog, every platform's sources and git's tags, not docs/ alone")
    abstract class ReleaseBundlesTask : DefaultTask() {
        @get:Inject
        abstract val exec: ExecOperations

        /** docs/: the group bot's knowledge bundle is made from it (docs/kb/README.md). */
        @get:InputDirectory
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val docsDir: DirectoryProperty

        @get:InputDirectory
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val apkDir: DirectoryProperty

        @get:Internal
        abstract val loader: Property<BuiltArtifactsLoader>

        @get:InputDirectory
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val textPack: DirectoryProperty

        @get:InputDirectory
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val voicePack: DirectoryProperty

        @get:InputDirectory
        @get:PathSensitive(PathSensitivity.RELATIVE)
        abstract val voiceFunPack: DirectoryProperty

        @get:Input
        abstract val versionName: Property<String>

        @get:Input
        abstract val profileable: Property<Boolean>

        @get:Optional
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val previous: RegularFileProperty

        @get:Input
        abstract val firstRelease: Property<Boolean>

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val releaseKeys: RegularFileProperty

        @get:OutputDirectory
        abstract val outputDir: DirectoryProperty

        /**
         * A release asset the group bot answers from, and its .sha256; none for a pre-release, or the bot would explain
         * features not out yet. build_kb.py fails on broken docs links, gone references and its size cap.
         */
        private fun knowledge(): List<File> {
            val version = versionName.get()
            if (!Regex("\\d+(\\.\\d+)*").matches(version)) {
                logger.lifecycle("v$version is a pre-release: no knowledge bundle for the group bot")
                return emptyList()
            }
            val out = temporaryDir.resolve("youmo-kb-v$version.json")
            exec.exec { commandLine("python3", docsDir.get().asFile.resolve("kb/tools/build_kb.py").path, "--tag", "v$version", "--out", out.path) }
            return listOf(out, out.resolveSibling("${out.name}.sha256"))
        }

        @TaskAction
        fun bundle() {
            // before anything is made: a release that compared with nothing would call every pack changed
            val before = previousListing(previous.orNull?.asFile, firstRelease.get())
            val apks = checkNotNull(loader.get().load(apkDir.get())) { "no release APK" }.elements.map { File(it.outputFile) }
            val apk = apks.singleOrNull() ?: throw GradleException("one APK expected (-PbuildABI=arm64-v8a), found ${apks.map { it.name }}")
            val packs = listOf("text" to textPack, "voice" to voicePack, "voice-fun" to voiceFunPack).map { (id, dir) ->
                Listing.read(listingIn(dir.get().asFile, id))
            }
            writeBundles(apk, packs, versionName.get(), before, outputDir.get().asFile, profileable.get(), ::knowledge)
            logger.lifecycle(
                packs.joinToString("\n") { p ->
                    val old = before[p.id]
                    "${p.id} v${p.version}: " + when {
                        old == null -> "new (no previous listing for it)"
                        old.contentSha256 == p.contentSha256 && old.version == p.version -> "unchanged since v${old.version}: an upgrade needs the APK alone"
                        else -> "changed (v${old.version} -> v${p.version}): the release notes say so"
                    }
                },
            )
        }
    }

    class Listing(val id: String, val version: Int, val format: Int, val file: File, val sha256: String, val contentSha256: String, val releaseKey: Boolean) {
        companion object {
            private fun parse(text: String) = groovy.json.JsonSlurper().parseText(text)

            private fun of(m: Map<*, *>, dir: File) = Listing(
                m["pack"] as String, (m["version"] as Number).toInt(), (m["format"] as Number).toInt(),
                dir.resolve(m["file"] as String), m["sha256"] as String, m["contentSha256"] as String, m["releaseKey"] as? Boolean ?: true,
            )

            fun read(file: File) = of(parse(file.readText()) as Map<*, *>, file.parentFile)

            fun readAll(file: File): Map<String, Listing> =
                ((parse(file.readText()) as Map<*, *>)["packs"] as List<*>).map { of(it as Map<*, *>, file.parentFile) }.associateBy { it.id }
        }
    }
}
