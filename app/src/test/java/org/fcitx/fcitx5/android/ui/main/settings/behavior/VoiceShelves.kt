/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackShelf
import java.nio.file.Files

/** Shelves with the text pack and a voice pack of either engine, for the pages that say whether voice runs. */
internal object VoiceShelves {

    private val takesBoth = PackRequirement(1..2, mapOf(PackKind.VOICE.engine to 1, EngineSupport.FUN to 1))

    private fun requirements(voice: PackRequirement) = TestShelves.requirements + (PackKind.VOICE to voice)

    /** The voice pack [bytes] imported by a shelf taking both engines, then the shelf read again as [then] has it. */
    fun shelfWith(bytes: ByteArray, then: PackRequirement = takesBoth): PackShelf {
        val dir = Files.createTempDirectory("packs").toFile()
        val first = PackShelf(dir, listOf(TestShelves.packs.publicKey), requirements(takesBoth)).apply { load() }
        check(first.import(TestShelves.pack(PackKind.TEXT).inputStream()) is ImportResult.Imported)
        check(first.import(bytes.inputStream()) is ImportResult.Imported)
        return PackShelf(dir, listOf(TestShelves.packs.publicKey), requirements(then)).apply { load() }
    }

    fun voicePack(version: Int = 1, format: Int = 1, engine: String? = null): ByteArray {
        val files = mapOf("voice/test.txt" to "voice v$version".toByteArray())
        return TestShelves.packs.pack(PackKind.VOICE, files, version, format, TestShelves.packs.manifest(PackKind.VOICE, files, version, format, engine = engine))
    }

    fun enhanced(): PackShelf = shelfWith(voicePack(engine = EngineSupport.FUN))
}
