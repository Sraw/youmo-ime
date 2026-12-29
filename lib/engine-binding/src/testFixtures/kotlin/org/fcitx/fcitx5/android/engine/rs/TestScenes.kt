/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.FixedMeasurer
import org.fcitx.fcitx5.android.scene.engine.TextMeasurer
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.fcitx.fcitx5.android.scene.theme.Theme

/** Layouts, themes and scenes as the app has them of a file's text; what is refused fails the test with its reasons. */
object TestScenes {
    const val LAYOUT_NAMESPACE = "https://youmo-ime/layout/1"

    fun layout(text: String): Layout = taken(SceneFiles.layoutRead(text))

    /** The app reads none by itself: read as a layout of the same rows. */
    fun fragment(text: String): Fragment =
        layout(text.replaceFirst("<fragment", "<keyboard name=\"t\" family=\"grouped\"").replace("</fragment>", "</keyboard>"))
            .let { Fragment(it.id, it.defaults, it.parts.filterIsInstance<Row>()) }

    fun theme(text: String, system: SystemColors = SystemColors.NONE, maxStyles: Int = LookTheme.MAX_STYLES): Theme = taken(SceneFiles.themeRead(text, system, null, maxStyles))

    fun themeXml(look: ThemeLook, name: String, dark: Boolean): String = SceneFiles.lookXml(ThemeLookFile(name, dark, look)).orNull()!!.xml

    fun scene(theme: Theme, layout: String, env: Env, measurer: TextMeasurer = FixedMeasurer, fragments: Map<String, String> = emptyMap()): Scene =
        scene(theme, LayoutDrawn.Texts(layout, fragments), env, measurer)

    fun scene(theme: Theme, layout: LayoutDrawn.Texts, env: Env, measurer: TextMeasurer = FixedMeasurer): Scene = ok(RustScenes.build(theme, layout, env, measurer))

    fun <T> ok(answer: Parsed<T>): T = (answer as? Parsed.Ok ?: error("$answer")).value

    private fun <T> taken(answer: Answer<Parsed<T>>): T = (answer.orNull() as? Parsed.Ok ?: error("${(answer as? Answer.Broken)?.why} ${answer.orNull()}")).value
}
