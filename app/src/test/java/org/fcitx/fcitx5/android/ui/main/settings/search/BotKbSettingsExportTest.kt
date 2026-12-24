/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.search

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarPlaces
import org.fcitx.fcitx5.android.ui.main.settings.im.auxCodesLacking
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

/**
 * docs/kb/settings.tsv and toolbar.tsv, the group bot's settings map and toolbar buttons (docs/kb/README.md): every
 * entry settings search finds and every button the toolbar page offers, with the Chinese names a user sees, so the bot
 * names menus as the app does. Compared, or with -PupdateBotKb written.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN")
class BotKbSettingsExportTest {

    @Test
    fun theSettingsMapIsTheIndexAsBuilt() {
        val file = File(System.getProperty("botKb.dir") ?: "../docs/kb", "settings.tsv")
        // named as with a text pack that has every 辅助码 table, which no test's has
        val was = auxCodesLacking
        auxCodesLacking = { emptyList() }
        val index = try {
            SettingsIndex.build(RuntimeEnvironment.getApplication())
        } finally {
            auxCodesLacking = was
        }
        val made = index.joinToString("") { e ->
            listOf(e.kind.name, e.id, e.title, e.summary, e.path.joinToString(" › "), e.keywords.joinToString("|"))
                .joinToString("\t") { it.replace('\t', ' ').replace('\n', ' ') } + "\n"
        }
        check(file, made)
    }

    @Test
    fun theToolbarButtonsAreTheEnumAsLabelled() {
        val app = RuntimeEnvironment.getApplication()
        val file = File(System.getProperty("botKb.dir") ?: "../docs/kb", "toolbar.tsv")
        check(file, ToolbarButton.settable.joinToString("") { "${it.key}\t${ToolbarPlaces.name(app, it)}\n" })
    }

    private fun check(file: File, made: String) {
        if (System.getProperty("botKb.update") == "true") file.writeText(made)
        assertEquals("docs/kb/${file.name} is stale: run with -PupdateBotKb", file.readText(), made)
    }
}
