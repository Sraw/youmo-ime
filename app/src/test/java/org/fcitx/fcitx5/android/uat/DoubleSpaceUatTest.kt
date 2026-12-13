/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.ScriptedEngine
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.DoubleSpaceText
import org.fcitx.fcitx5.android.until as waitUntil
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** 连按两下空格打出, through a host whose pinyin leaves a space with nothing typed to the field. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class DoubleSpaceUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private val home = File(appContext.filesDir, "kotlin-host").apply { deleteRecursively() }
    private lateinit var fcitx: KotlinHost
    private lateinit var h: KeyboardHarness

    @After
    fun close() {
        if (::h.isInitialized) h.close()
        if (::fcitx.isInitialized) fcitx.stop()
        home.deleteRecursively()
    }

    private fun until(what: String, done: () -> Boolean) = waitUntil(what, step = { if (::h.isInitialized) h.idle() }, done = done)

    // the host's queue run through, and what it posted back to the main thread
    private fun synced() {
        val done = java.util.concurrent.atomic.AtomicBoolean()
        h.service.postFcitxJob { done.set(true) }
        until("the host's queue done") { done.get() }
        h.idle()
    }

    private fun started(choice: DoubleSpaceText): KeyboardHarness {
        AppPrefs.getInstance().keyboard.doubleSpace.setValue(choice)
        fcitx = startedHost(ScriptedEngine(home))
        h = KeyboardHarness(host = fcitx)
        h.service.postFcitxJob { activate(1, "org.example.app") }
        return h.start(prefill = { it.setText("你好"); it.setSelection(2) })
    }

    private fun space(after: Long) {
        h.tap(h.keyNamed("space"))
        synced()
        h.after(after)
    }

    @Test
    @Uat("KB-371")
    fun aQuickSecondSpaceTypesTheChosenMarkInPlaceOfTheFirst() {
        started(DoubleSpaceText.FullStop)
        space(100)
        until("the first space typed") { h.field.text.toString() == "你好 " }
        space(0)
        synced()
        assertEquals("你好。", h.field.text.toString())
        // a third straight after is a space again: the pair is done
        space(0)
        until("a space after it") { h.field.text.toString() == "你好。 " }
    }

    @Test
    @Uat("KB-371")
    fun offOrSlowTwoSpacesStayTwoSpaces() {
        started(DoubleSpaceText.Off)
        space(100)
        space(0)
        until("two spaces, the setting off") { h.field.text.toString() == "你好  " }
        h.close()
        fcitx.stop()
        home.deleteRecursively()
        started(DoubleSpaceText.Comma)
        space(500)
        space(0)
        until("two spaces, the second late") { h.field.text.toString() == "你好  " }
    }
}
