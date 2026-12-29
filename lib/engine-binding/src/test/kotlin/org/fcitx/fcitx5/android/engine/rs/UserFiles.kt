/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.io.File
import java.lang.reflect.Modifier
import java.util.zip.ZipInputStream

/** A value with all it holds, by its fields: most of the scene's classes are not data classes. */
fun dump(v: Any?): String = StringBuilder().apply { dumped(v) }.toString()

private fun StringBuilder.dumped(v: Any?) {
    when (v) {
        null, is Number, is Boolean, is Char -> append(v)
        is String -> append('"').append(v).append('"')
        is Enum<*> -> append(v.name)
        is Map<*, *> -> v.entries.joinTo(this, ",\n", "{", "}") { "${dump(it.key)}: ${dump(it.value)}" }
        is Set<*> -> v.map(::dump).sorted().joinTo(this, ", ", "#{", "}")
        is Iterable<*> -> v.joinTo(this, ",\n", "[", "]") { dump(it) }
        is Pair<*, *> -> append(dump(v.first)).append(" to ").append(dump(v.second))
        else -> {
            append(v.javaClass.simpleName).append('(')
            for (f in fieldsOf(v.javaClass)) append(f.name).append('=').append(dump(f.get(v))).append(' ')
            append(')')
        }
    }
}

private val fields = HashMap<Class<*>, List<java.lang.reflect.Field>>()

private fun fieldsOf(c: Class<*>) = synchronized(fields) {
    fields.getOrPut(c) {
        c.declaredFields.filter {
            !Modifier.isStatic(it.modifiers) && !Lazy::class.java.isAssignableFrom(it.type) && !Function::class.java.isAssignableFrom(it.type)
        }.onEach { it.isAccessible = true }
    }
}

/** The layouts, themes, icons and sounds of the app, the web page, the tests and the themes shipped. */
object UserFiles {
    private val repo = File(System.getProperty("repo.dir")!!)
    private val scene = File(System.getProperty("scene.src")!!)

    private val packs: List<Map<String, ByteArray>> =
        listOf("app/src/main/res/raw", "web/theme-maker/test/testdata").flatMap { File(repo, it).listFiles().orEmpty().sorted() }
            .filter { it.name.endsWith(".theme") }.map(::unzipped)

    private fun unzipped(f: File): Map<String, ByteArray> = buildMap {
        ZipInputStream(f.inputStream()).use { zip -> generateSequence { zip.nextEntry }.filter { !it.isDirectory }.forEach { put(it.name, zip.readBytes()) } }
    }

    private fun texts(dir: File, vararg ends: String) =
        dir.walk().filter { f -> f.isFile && ends.any { f.name.endsWith(it) } }.sorted().map { it.readText() }.toList()

    private val builtIn: Map<String, String> = File(scene, "commonMain/layouts").listFiles()!!.sorted().associate { it.nameWithoutExtension to it.readText() }

    val fragments = builtIn.filterValues { "<fragment" in it }
    val boards = builtIn - fragments.keys

    val layouts: List<String> = boards.values +
        texts(File(scene, "commonTest/data"), "qwerty-060.xml", ".layout") +
        texts(File(repo, "uat/fixtures/layouts"), ".layout") + texts(File(repo, "web/theme-maker/examples/layouts"), ".layout") +
        packs.flatMap { p -> p.filterKeys { it.startsWith("layouts/") }.values.map { it.decodeToString() } }

    val themes: List<String> = texts(File(scene, "commonMain/themes"), ".xml") +
        texts(File(scene, "commonTest/data"), ".xml").filter { "<theme" in it } + texts(File(repo, "uat/fixtures/theme-sounds-icons"), "theme.xml") +
        packs.mapNotNull { it["theme.xml"]?.decodeToString() }

    private fun files(vararg ends: String): List<Pair<String, ByteArray>> =
        (File(repo, "uat/fixtures/theme-sounds-icons").walk().filter { it.isFile }.sorted().map { it.name to it.readBytes() } + packs.flatMap { it.toList() })
            .filter { f -> ends.any { f.first.endsWith(it) } }.toList()

    val icons = files(".svg")
    val pictures = files(".png", ".webp")
    val sounds = files(".ogg", ".wav", ".mp3")
}
