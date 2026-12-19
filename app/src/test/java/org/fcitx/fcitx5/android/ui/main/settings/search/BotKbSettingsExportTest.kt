/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.search

import org.fcitx.fcitx5.android.FcitxApplication
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

/**
 * docs/kb/settings.tsv, the group bot's settings map (docs/kb/README.md): every entry settings search finds, with the
 * Chinese names a user sees, so the bot names menus as the app does. Compared, or with -PupdateBotKb written.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN")
class BotKbSettingsExportTest {

    @Test
    fun theSettingsMapIsTheIndexAsBuilt() {
        val file = File(System.getProperty("botKb.dir") ?: "../docs/kb", "settings.tsv")
        val made = SettingsIndex.build(RuntimeEnvironment.getApplication()).joinToString("") { e ->
            listOf(e.kind.name, e.id, e.title, e.summary, e.path.joinToString(" › "), e.keywords.joinToString("|"))
                .joinToString("\t") { it.replace('\t', ' ').replace('\n', ' ') } + "\n"
        }
        if (System.getProperty("botKb.update") == "true") file.writeText(made)
        assertEquals("docs/kb/settings.tsv is stale: run with -PupdateBotKb", file.readText(), made)
    }
}
