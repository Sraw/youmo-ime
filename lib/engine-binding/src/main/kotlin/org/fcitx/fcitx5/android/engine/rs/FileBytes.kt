/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Problem
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** A question's arguments as files_bytes.rs `In` reads them. */
internal class FileOut {
    private val out = ByteArrayOutputStream()

    fun bytes(): ByteArray = out.toByteArray()

    fun tag(v: Int) = out.write(v)

    fun flag(on: Boolean) = tag(if (on) 1 else 0)

    fun int(v: Int) {
        for (at in 0 until Int.SIZE_BITS step Byte.SIZE_BITS) tag(v ushr at)
    }

    fun text(s: String) {
        val b = s.encodeToByteArray()
        int(b.size)
        out.write(b, 0, b.size)
    }

    /** UTF-16 as it is: a look's names may be cut in the middle of a character. */
    fun units(s: String) {
        int(s.length)
        for (c in s) {
            tag(c.code)
            tag(c.code ushr Byte.SIZE_BITS)
        }
    }

    inline fun <T> list(of: Collection<T>, one: (T) -> Unit) {
        int(of.size)
        of.forEach(one)
    }

    inline fun <T : Any> opt(v: T?, one: (T) -> Unit) {
        flag(v != null)
        if (v != null) one(v)
    }

    fun textOpt(s: String?) = opt(s, ::text)

    fun texts(all: Map<String, String>) = list(all.entries) {
        text(it.key)
        text(it.value)
    }

    fun system(colors: SystemColors) = listOf(colors.light, colors.dark).forEach { side ->
        list(side.entries) {
            text(it.key)
            int(it.value.value)
        }
    }
}

/** An answer's bytes as files_bytes.rs `Out` writes them; not so, it throws. */
internal class FileIn(bytes: ByteArray) {
    private val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    init {
        val format = tag()
        check(format == FORMAT) { "the library's files are of format $format, not $FORMAT" }
    }

    /** First: why there is no value; null where it follows. */
    fun why(): String? = if (tag() == 0) null else text()

    fun tag(): Int = b.get().toInt() and 0xFF

    fun flag() = tag() != 0

    fun int(): Int = b.int

    fun number(): Double = b.double

    fun argb() = Argb(int())

    fun text(): String {
        val n = int()
        val s = String(b.array(), b.position(), n, Charsets.UTF_8)
        // Android before API 34 has no covariant ByteBuffer.position(int).
        (b as java.nio.Buffer).position(b.position() + n)
        return s
    }

    fun units(): String {
        val out = CharArray(int()) { b.char }
        return String(out)
    }

    inline fun <T> opt(read: () -> T): T? = if (flag()) read() else null

    fun textOpt() = opt(::text)

    inline fun <T> list(read: () -> T): List<T> {
        val n = int()
        val out = ArrayList<T>(n)
        repeat(n) { out += read() }
        return out
    }

    fun texts(): List<String> = list(::text)

    fun textMap(): Map<String, String> = list { text() to text() }.toMap()

    inline fun <T> parsed(value: () -> T): Parsed<T> = if (tag() == 0) Parsed.Ok(value(), problems()) else Parsed.Failed(problems())

    fun problems(): List<Problem> = list { Problem(int(), text()) }

    private companion object {
        const val FORMAT = 1
    }
}
