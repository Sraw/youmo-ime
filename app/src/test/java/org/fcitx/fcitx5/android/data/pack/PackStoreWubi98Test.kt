/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackShelf
import org.fcitx.fcitx5.android.pack.PackStatus
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.nio.file.Files

/** 五笔 98 comes with text pack v2, found by its file list; v1 stays usable under the app's own requirements. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PackStoreWubi98Test {

    @After
    fun back() {
        TestShelves.use()
    }

    private val v98 = InputMethodCatalog.VERSIONS.values.map { "${InputMethodCatalog.TABLE_DIR}/${it.file}" }

    private fun shelfOf(version: Int, paths: List<String>): PackShelf {
        val root = Files.createTempDirectory("packs").toFile().apply { deleteOnExit() }
        val shelf = PackShelf(root, listOf(TestShelves.packs.publicKey), PackStore.requirements()).apply { load() }
        val pack = TestShelves.packs.pack(PackKind.TEXT, paths.associateWith { it.toByteArray() }, version, BuildConfig.PACK_TEXT_FORMAT)
        assertTrue(shelf.import(pack.inputStream()) is ImportResult.Imported)
        return shelf
    }

    // v2 adds 98 and the app still takes v1; half of it is none: 五笔拼音 would have no table
    @Test
    fun hasWubi98GoesByTheTextPacksFiles() {
        assertEquals(1, BuildConfig.PACK_TEXT_MIN_VERSION)
        val wbx = "${InputMethodCatalog.TABLE_DIR}/wbx.data"
        assertRows(
            "v1" to {
                val v1 = shelfOf(1, listOf(wbx))
                assertTrue(v1.status(PackKind.TEXT) is PackStatus.Ready)
                PackStore.useShelf(v1)
                assertFalse(PackStore.hasWubi98())
            },
            "v2" to {
                PackStore.useShelf(shelfOf(2, listOf(wbx) + v98))
                assertTrue(PackStore.hasWubi98())
            },
            "half of 98" to {
                PackStore.useShelf(shelfOf(2, listOf(v98.first())))
                assertFalse(PackStore.hasWubi98())
            },
            "no text pack" to {
                TestShelves.use(text = false)
                assertFalse(PackStore.hasWubi98())
            },
        )
    }
}
