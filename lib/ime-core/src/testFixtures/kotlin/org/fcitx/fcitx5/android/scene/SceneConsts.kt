/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import java.io.File

/** Constants of the Rust scene the app is held to in tests, read from its source: no door of the app's asks them. */
object SceneConsts {
    // a module's tests run in its own directory
    private val src = listOf("../engine-rs", "../lib/engine-rs").map { File(it, "scene/src") }.first { it.exists() }

    fun source(file: String): String = File(src, file).readText()

    fun one(file: String, name: String): String =
        Regex("const $name: [^=]+ =\\s*\"?([^;\"]+)").find(source(file))?.groupValues?.get(1)?.trim() ?: error("no $name in $file")

    /** A number or a product of them. */
    fun number(file: String, name: String): Double = one(file, name).split('*').map { it.trim().replace("_", "").toDouble() }.reduce(Double::times)

    fun strings(file: String, name: String): List<String> {
        val list = Regex("const $name: \\[&str; [0-9]+\\] =\\s*\\[([^\\]]*)\\]").find(source(file))?.groupValues?.get(1) ?: error("no $name in $file")
        // an item may be another constant's name, of this file or of one beside it
        val files = listOf(file) + File(src, file).parentFile.listFiles()!!.filter { it.extension == "rs" }.map { it.relativeTo(src).path }
        return Regex("\"([^\"]+)\"|[A-Z_]+").findAll(list.replace(Regex("//.*"), "")).map { item ->
            item.groupValues[1].ifEmpty { one(files.first { "const ${item.value}: &str" in source(it) }, item.value) }
        }.toList()
    }
}
