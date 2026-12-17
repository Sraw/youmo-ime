/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PackManifestTest {

    private val packs = TestPacks()

    @Test
    fun `each asset path is one pack's or the APK's`() {
        assertEquals(PackKind.TEXT, PackKind.of("engine/pinyin.data"))
        assertEquals(PackKind.TEXT, PackKind.of("engine/sentence-model-large.safetensors"))
        assertEquals(PackKind.TEXT, PackKind.of("engine/table/wbx.data"))
        assertEquals(PackKind.TEXT, PackKind.of("engine/stroke.data"))
        assertEquals(PackKind.TEXT, PackKind.of("handwriting/char_image.ort"))
        assertEquals(PackKind.VOICE, PackKind.of("voice/encoder.ort"))
        // small data the code changes with: the APK's
        for (apk in listOf("engine/emoji.data", "engine/chaizi.data", "engine/charinfo.data", "engine/opencc-s2tw.data", "learn/TSCharacters.txt", "pkgdata/punctuation/punc.mb.zh_CN")) {
            assertNull(apk, PackKind.of(apk))
        }
        assertEquals(PackKind.VOICE, PackKind.byId("voice"))
        assertNull(PackKind.byId("music"))
    }
}
