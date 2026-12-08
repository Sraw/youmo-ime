/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner

/** Values one after another in a String, each its length (two units, -1 for null) and its text: what policy_door.rs reads and answers. */
internal class Packed {
    private val out = StringBuilder()

    fun text(value: String?) = apply {
        val n = value?.length ?: -1
        out.append((n ushr Char.SIZE_BITS).toChar()).append(n.toChar())
        if (value != null) out.append(value)
    }

    fun number(value: Number) = text(value.toString())

    fun flag(on: Boolean) = number(if (on) 1 else 0)

    /** How many, then each. */
    fun texts(values: Collection<String>) = apply {
        number(values.size)
        values.forEach(::text)
    }

    fun add(other: Packed) = apply { out.append(other.out) }

    /** What [from] has left, as it is. */
    fun rest(from: Reader) = apply { out.append(from.rest()) }

    override fun toString() = out.toString()

    class Reader(private val from: String) {
        private var at = 0

        val more: Boolean get() = at < from.length

        fun text(): String? {
            val n = (from[at].code shl Char.SIZE_BITS) or from[at + 1].code
            at += 2
            if (n < 0) return null
            return from.substring(at, at + n).also { at += n }
        }

        fun rest(): String = from.substring(at).also { at = from.length }

        fun number(): Int = text()!!.toInt()

        fun flag(): Boolean = number() == 1

        fun <T> all(read: Reader.() -> T): List<T> = buildList { while (more) add(read()) }
    }
}

/** The board crate's policies through plain JNI (the ffi crate's `policy_door.rs`); nothing calls back. */
internal object KeyPolicyDoor {
    /** [op]: policy_door.rs's; null where the library did not load. */
    inline fun ask(op: Int, values: Packed.() -> Unit): Packed.Reader? =
        if (TouchLibrary.loaded) ask(op, Packed().apply(values).toString())?.let(Packed::Reader) else null

    @JvmStatic external fun ask(op: Int, values: String): String?

    /** A policy kept from call to call, made by [make]'s op; main thread only. */
    class Kept(make: Int, values: Packed.() -> Unit = {}) {
        // at the first call, not with the service: by then the library is loaded off the main thread
        private val handle: Long by lazy {
            if (!TouchLibrary.loaded) return@lazy 0L
            make(make, Packed().apply(values).toString()).also { made -> if (made != 0L) Cleaner.getCleaner().register(this) { release(made) } }
        }

        fun call(op: Int, values: Packed.() -> Unit = {}): Packed.Reader? {
            if (handle == 0L) return null
            TouchLibrary.checkThread()
            return call(handle, op, Packed().apply(values).toString())?.let(Packed::Reader)
        }

        // on the object, which it keeps reachable while it runs
        private external fun call(handle: Long, op: Int, values: String): String?
    }

    @JvmStatic external fun make(kind: Int, values: String): Long
    @JvmStatic external fun release(handle: Long)
}
