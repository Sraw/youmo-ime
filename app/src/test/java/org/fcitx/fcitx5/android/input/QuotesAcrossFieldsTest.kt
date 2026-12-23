/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** A “ typed in one box and not closed is that box's: the next box's first quote opens. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class QuotesAcrossFieldsTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule("quotes-host")
    private val h get() = host.h

    @Before
    fun up() {
        prefs.set(AppPrefs.getInstance().keyboard.autoPairs, false)
        host.up({ home ->
            File(home, "data/punctuation/punc.mb.zh_CN").apply { parentFile!!.mkdirs() }.writeText("\" “ ”\n")
            TinyEngine(home)
        })
        h.start(fieldId = 1)
        quote()
        assertEquals("“", text)
    }

    private val text get() = h.field.text.toString()

    private fun quote() {
        h.service.postFcitxJob { sendKey('"') }
        host.synced()
    }

    @Test
    @Uat("KB-487")
    fun anotherBoxStartsWithAnOpeningOne() {
        h.start(fieldId = 2)
        quote()
        assertEquals("“", text)
    }

    @Test
    @Uat("KB-487")
    fun theSameBoxHiddenAndShownAgainClosesIt() {
        h.restart()
        quote()
        assertEquals("“”", text)
    }

    @Test
    @Uat("KB-487")
    fun aBoxEmptiedByItsAppStartsAnew() {
        h.field.setText("")
        h.restart()
        quote()
        assertEquals("“", text)
    }
}
