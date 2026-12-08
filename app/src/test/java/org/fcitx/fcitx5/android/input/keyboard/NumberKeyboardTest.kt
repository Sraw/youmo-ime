/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.view.View
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.rs.RustSceneBehavior
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Under the app, whose preferences the keys read; the keys' descriptions are placeholders, the tests having none of the app's strings. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class NumberKeyboardTest {

    @get:Rule
    val prefs = PrefsRule()

    private fun keyboard() = NumberKeyboard(PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelDark).laidOut()

    // found by its view's name (uat.py, TalkBack's node: KeyNames.BOARD_RESOURCES)
    @Test
    fun theSpaceKeepsItsName() {
        val k = keyboard()
        assertTrue(KeyboardHarness.all(k).any { it is KeyboardCanvasView && it.visibility == View.VISIBLE })
        assertEquals("space", k.shownKeyWithId(R.id.button_mini_space)?.id)
    }

    // no blank place: a phone's and a date's field have this pad too
    @Test
    fun thePadShowsItsKeysNamedReadAndSized() {
        val keys = keyboard().shownKeys().filter { it.enabled }
        assertTrue(keys.isNotEmpty())
        keys.forEach { assertTrue("${it.id}", it.id != null && (it.description ?: it.label).isNotEmpty() && !it.bounds.isEmpty) }
    }

    // no bubble nor long press keys (preview="off" popups="off"), Return's Emoji menu alone
    @Test
    fun eachKeyIsWiredAsCommitted() {
        val k = keyboard()
        val scene = KeyboardHarness.all(k).filterIsInstance<KeyboardCanvasView>().single().scene!!
        val lines = scene.keys.map { node ->
            val read = RustSceneBehavior.read(node)
            val now = SceneKeyDef.of(SceneKeyDef.onBoard(read.does, scene), read.swiped, node, object : SceneKeyDef.Table {})
            val popups = now.popup.orEmpty().map { p -> (p as? KeyDef.Popup.Menu)?.items?.map { it.action }?.let { "menu $it" } ?: "$p" }.toSet()
            WiringSnapshot.line(node.id, now.shortcut, now.swipesBothWays, actions(now), popups, WiringSnapshot.layoutSound(now.systemSound), now.isSpace, now.isBackspace, k.sceneKey(node)!!.keyEnabled)
        }
        WiringSnapshot.check("number-full", lines)
    }

    private fun actions(def: KeyDef) = def.behaviors.map {
        when (it) {
            is KeyDef.Behavior.Press -> "press ${it.action}"
            is KeyDef.Behavior.LongPress -> "long ${it.action}"
            is KeyDef.Behavior.Repeat -> "repeat ${it.action}"
            is KeyDef.Behavior.Swipe -> "swipe ${it.action}"
            is KeyDef.Behavior.DoubleTap -> "double ${it.action}"
        }
    }.toSet()
}
