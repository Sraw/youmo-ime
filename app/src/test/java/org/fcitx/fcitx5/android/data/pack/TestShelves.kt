/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackShelf
import org.fcitx.fcitx5.android.pack.TestPacks
import java.io.File
import java.nio.file.Files

/**
 * Keyboard tests type with both packs there (KeyboardHarness); packs hold a dummy file, the text pack also the engine
 * data the test tasks build (pinyin, tables, strokes; linked), which the Rust engine maps as from an imported pack.
 */
object TestShelves {

    val packs = TestPacks()

    val requirements = PackKind.entries.associateWith { PackRequirement.of(it, format = 1, minVersion = 1) }

    fun pack(kind: PackKind, version: Int = 1, format: Int = 1): ByteArray =
        packs.pack(kind, mapOf(FILES.getValue(kind) to "$kind v$version".toByteArray()), version, format)

    fun shelf(vararg kinds: PackKind): PackShelf {
        // deleteOnExit takes an empty directory only: the packs imported are gone with the JVM by a hook of their own
        val dir = Files.createTempDirectory("packs").toFile()
        Runtime.getRuntime().addShutdownHook(Thread { dir.deleteRecursively() })
        val shelf = PackShelf(dir, listOf(packs.publicKey), requirements)
        shelf.load()
        for (kind in kinds) check(shelf.import(pack(kind).inputStream()) is ImportResult.Imported) { "$kind not imported" }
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
    fun use(text: Boolean = true, voice: Boolean = true): PackShelf {
        val shelf = if (text && voice) both else shelf(*listOfNotNull(PackKind.TEXT.takeIf { text }, PackKind.VOICE.takeIf { voice }).toTypedArray())
        PackStore.useShelf(shelf)
        return shelf
    }

    // compileEngineData's pinyin, compileEngineTables' tables and strokes; no English, no sentence models
    private val ENGINE_DATA = listOf("engine-assets", "engine-tables")

    private val FILES = mapOf(PackKind.TEXT to "handwriting/test.txt", PackKind.VOICE to "voice/test.txt")
}
