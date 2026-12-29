/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

import org.fcitx.fcitx5.android.engine.rs.TestScenes
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.theme.Theme
import java.io.File

/** keyboard-scene's example layouts and themes and the app's layouts beside them. */
object SceneData {
    private val src = File(System.getProperty("scene.src"))

    fun read(name: String) = listOf("commonTest/data", "commonMain/layouts").map { File(src, "$it/$name") }.first { it.exists() }.readText()

    fun theme(name: String): Theme = TestScenes.theme(read(name))

    val qwerty: Layout by lazy { TestScenes.layout(read("qwerty.xml")) }

    val portrait = Env(1080.0, 720.0, 2.625, input = Input(langKey = true), texts = Texts(imeName = "拼音", returnLabel = "换行"))
}
