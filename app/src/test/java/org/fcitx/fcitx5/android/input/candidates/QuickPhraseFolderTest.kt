/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.inLandscape
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The host is told no folder is shown once the list goes, with its view too: 添加 from the bar would add to it. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class QuickPhraseFolderTest {

    @get:Rule
    val prefs = PrefsRule()

    @Test
    @Uat("QU-34")
    fun theViewReplacedUnderAFoldersListForgetsTheFolder() = KeyboardHarness().use { h ->
        prefs.set(AppPrefs.getInstance().internal.quickPhraseList, true)
        fun shownText(text: String) =
            KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text.toString() == text }
        h.start()
        h.api.candidates = arrayOf(CandidateWord("", "北京市海淀区", "家"), CandidateWord("", "下午三点开会", "会议"), CandidateWord("", "＋添加", ""))
        h.api.quickFolders[""] = listOf(0, 2)
        h.api.quickFolders["工作"] = listOf(1, 2)
        h.emit(HostEvent.InputPanel(FormattedText.Empty, FormattedText(arrayOf("快速输入: "), intArrayOf(0), -1), FormattedText.Empty, quickPhrase = true))
        h.emit(HostEvent.Candidates(3, h.api.candidates.toList()))
        h.waitFor("the tabs") { shownText("工作") != null }
        h.tap(shownText("工作")!!)
        h.waitFor("the folder told") { "quickListShown(工作)" in h.api.calls }
        h.api.calls.clear()
        h.inLandscape {
            h.waitFor("forgotten") { "quickListShown(null)" in h.api.calls }
        }
    }
}
