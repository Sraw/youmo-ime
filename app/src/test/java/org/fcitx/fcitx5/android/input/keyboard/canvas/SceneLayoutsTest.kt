/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.scene.SceneConsts
import org.fcitx.fcitx5.android.scene.engine.Popups
import org.fcitx.fcitx5.android.scene.layout.Groups
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.KeyData
import org.fcitx.fcitx5.android.scene.layout.PackLayouts
import org.fcitx.fcitx5.android.scene.layout.Slot
import org.fcitx.fcitx5.android.scene.look.NineSlice
import org.fcitx.fcitx5.android.scene.theme.RasterIcon
import org.fcitx.fcitx5.android.scene.theme.SoundFile
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** A layout that does not read draws nothing (no fall back), so one shipped unreadable is a packaging error caught here. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SceneLayoutsTest {

    // contract: every layout file shipped in keyboard-scene reads with no problem
    @Test
    fun everyBuiltInLayoutReads() {
        val context = RuntimeEnvironment.getApplication()
        // one copied in and not named in RAW is never read
        val built = R.raw::class.java.fields.filter { it.name.startsWith(PREFIX) }
            .associate { it.name.removePrefix(PREFIX).replace('_', '-') to it.getInt(null) }
        assertTrue("no scene layouts built", built.isNotEmpty())
        assertEquals(built, BuiltInLayouts.RAW)
        SceneLayouts.source = ::BuiltInLayouts
        SceneLayouts.fallback = ::BuiltInLayouts
        val read = (BuiltInLayouts.RAW.keys - BuiltInLayouts.FRAGMENTS).mapNotNull { id -> SceneLayouts.of(context, id)?.let { id to it } }.toMap()
        val included = read.values.flatMap { l -> l.layout.parts.filterIsInstance<Include>().map { it.src } }.toSet()
        // read as a layout, each fragment would be logged as broken
        assertEquals(included, BuiltInLayouts.FRAGMENTS)
        for (id in BuiltInLayouts.RAW.keys) {
            if (id in included) {
                assertTrue("fragment $id read by no layout", read.values.any { id in it.fragments })
            } else {
                assertNotNull("layout $id does not read", read[id])
            }
        }
    }

    @Test
    fun theBoardsStoodForAreRustsButTheListed() {
        assertEquals(SceneConsts.strings("layout/key_data.rs", "LISTED").toSet(), KeyData.LISTED)
        assertEquals(SceneConsts.strings("layout/pack_layouts.rs", "FRAGMENTS").toSet(), PackLayouts.FRAGMENTS)
        for (id in BuiltInLayouts.RAW.keys) assertEquals(id, id !in KeyData.LISTED, PackLayouts.replaces(id))
        assertFalse(PackLayouts.replaces("mine"))
    }

    @Test
    fun theNumbersAreTheRustScenes() {
        for ((file, name, app) in listOf<Triple<String, String, Number>>(
            Triple("engine/popups.rs", "KEY_HEIGHT_DP", Popups.KEY_HEIGHT_DP),
            Triple("engine/popups.rs", "MENU_CELL_DP", Popups.MENU_CELL_DP),
            Triple("engine/popups.rs", "MENU_WORDS_WIDTH", Popups.MENU_WORDS_WIDTH),
            Triple("layout/model.rs", "CUSTOM_MAX", Groups.CUSTOM_MAX),
            Triple("layout/model.rs", "DEFAULT_SHOW", Slot.DEFAULT_SHOW),
            Triple("layout/pack_layouts.rs", "MAX_BYTES", PackLayouts.MAX_BYTES),
            Triple("theme/sound_file.rs", "MAX_BYTES", SoundFile.MAX_BYTES),
            Triple("theme/raster_icon.rs", "MAX_STICKERS", RasterIcon.MAX_STICKERS),
            Triple("look/mod.rs", "MAX_SIDE", NineSlice.MAX_SIDE),
        )) assertEquals("$file $name", SceneConsts.number(file, name), app.toDouble(), 0.0)
    }

    private companion object {
        const val PREFIX = "scene_layout_"
    }
}
