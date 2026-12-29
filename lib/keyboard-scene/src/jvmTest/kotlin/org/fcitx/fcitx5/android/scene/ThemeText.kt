/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.engine.rs.TestScenes
import org.fcitx.fcitx5.android.scene.theme.Theme
import java.io.File

/** Themes the looks are worked out from, read as the app reads them: by the Rust engine. */
internal object ThemeText {
    val materialLightSource: String = File(System.getProperty("scene.testData"), "material-light.xml").readText()
    val materialLight: Theme by lazy { read(materialLightSource) }

    fun read(source: String): Theme = TestScenes.theme(source)

    /** [materialLightSource] with [style] added at its end. */
    fun withStyle(vararg style: String): String = materialLightSource.replace("</theme>", style.joinToString("\n", postfix = "\n</theme>"))

    fun theme(vararg style: String): Theme = read(withStyle(*style))
}
