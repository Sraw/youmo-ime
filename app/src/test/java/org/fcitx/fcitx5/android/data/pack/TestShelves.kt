/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import org.fcitx.fcitx5.android.engine.rs.RustPackShelf
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.Shelf
import org.fcitx.fcitx5.android.pack.TestPacks
import org.fcitx.fcitx5.android.pack.packRequirement
import org.json.JSONObject
import java.io.File
import java.nio.file.Files

/** A [TestPacks.manifest] as the shelf tells it. */
fun manifestOf(json: ByteArray): PackManifest = JSONObject(String(json)).run {
    val kind = PackKind.byId(getString("pack"))!!
    val files = getJSONArray("files").let { a -> List(a.length()) { a.getJSONObject(it) } }
        .map { PackManifest.Entry(it.getString("path"), it.getLong("size"), it.getString("sha256")) }
    PackManifest(kind, getInt("version"), getInt("format"), files, getString("key"), optString("engine", kind.engine))
}

/**
 * Keyboard tests type with both packs there (KeyboardHarness); packs hold a dummy file, the text pack also the engine
 * data the test tasks build (pinyin, tables, strokes; linked), which the Rust engine maps as from an imported pack.
 * Every shelf is the app's, youmo-pack's through the host's build of the library: a status is a new object each read.
 */
object TestShelves {

    val packs = TestPacks()

    val requirements = PackKind.entries.associateWith { packRequirement(it, format = 1, minVersion = 1) }

    fun pack(kind: PackKind, version: Int = 1, format: Int = 1): ByteArray =
        packs.pack(kind, mapOf(FILES.getValue(kind) to "$kind v$version".toByteArray()), version, format)

    /** Not loaded. */
    fun rustShelf(
        root: File,
        requirements: Map<PackKind, PackRequirement> = this.requirements,
        clock: () -> Long = System::currentTimeMillis,
        support: EngineSupport = EngineSupport { null },
    ): Shelf = RustPackShelf(root, listOf(packs.publicKey), requirements, clock = clock, support = support)

    fun shelf(vararg kinds: PackKind): Shelf {
        // deleteOnExit takes an empty directory only: the packs imported are gone with the JVM by a hook of their own
        val dir = Files.createTempDirectory("packs").toFile()
        Runtime.getRuntime().addShutdownHook(Thread { dir.deleteRecursively() })
        val shelf = rustShelf(dir)
        shelf.load()
        for (kind in kinds) shelf.import(pack(kind).inputStream()).let { r -> check(r is ImportResult.Imported) { "$kind not imported: ${(r as? ImportResult.Refused)?.why?.let { "${it.javaClass.simpleName} $it" } ?: r}" } }
        if (PackKind.TEXT in kinds) linkEngineData(shelf.dir(PackKind.TEXT)!!)
        return shelf
    }

    // linked, not copied: pinyin's data alone is tens of MB, and a shelf is made per case in places. Only the test
    // tasks' declared inputs (app/build.gradle.kts): another task's output would be there on one run and not the next.
    // File by file: the shutdown hook's deleteRecursively follows a linked directory into build/generated.
    private fun linkEngineData(dir: File) {
        for (root in ENGINE_DATA.map { File("build/generated", it) }) {
            root.walkTopDown().filter { it.isFile }.forEach { f ->
                val to = File(dir, f.relativeTo(root).path).apply { parentFile!!.mkdirs() }
                if (!to.exists()) Files.createSymbolicLink(to.toPath(), f.absoluteFile.toPath())
            }
        }
        check(File(dir, "engine/pinyin.data").isFile) { "engine/pinyin.data not in build/generated: run ./gradlew :app:compileEngineData first" }
    }

    // made once a JVM, shared
    private val both by lazy { shelf(PackKind.TEXT, PackKind.VOICE) }

    /** Both by default (shared); the others missing. */
    fun use(text: Boolean = true, voice: Boolean = true): Shelf {
        val shelf = if (text && voice) both else shelf(*listOfNotNull(PackKind.TEXT.takeIf { text }, PackKind.VOICE.takeIf { voice }).toTypedArray())
        PackStore.useShelf(shelf)
        return shelf
    }

    // compileEngineData's pinyin, compileEngineTables' tables and strokes; no English, no sentence models
    private val ENGINE_DATA = listOf("engine-assets", "engine-tables")

    private val FILES = mapOf(PackKind.TEXT to "handwriting/test.txt", PackKind.VOICE to "voice/test.txt")
}
