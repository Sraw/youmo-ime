/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

/**
 * How much an Ogg Vorbis file decodes to, from its packets' block sizes: its pages' own positions may say less (Rust
 * vorbis.rs). The setup header is read from its start, as a decoder does: what follows its last bit is ignored there, so
 * a mode list looked for from the end could be another.
 */
internal object Vorbis {

    /**
     * The least a decoder makes of the packets (samples a channel), the last block left out: a file's end is cut within
     * it. [bodies] the pages' end to end, [ends] where each packet ends there. Null where a decoder could not start.
     */
    fun samples(bodies: ByteArray, ends: List<Int>, channels: Int): Long? = try {
        val packets = ends.indices.map { Bits(bodies, if (it == 0) 0 else ends[it - 1], ends[it]) }
        if (packets.size < HEADERS) null else read(packets, channels)
    } catch (_: Damaged) {
        null
    }

    private class Damaged : Exception()

    private fun hold(ok: Boolean) {
        if (!ok) throw Damaged()
    }

    // low bits first
    private class Bits(private val b: ByteArray, from: Int, to: Int) {
        private var at = from * BYTE
        private val end = to * BYTE
        val empty get() = at == end
        val left get() = end - at

        fun skip(n: Long) {
            hold(n <= left)
            at += n.toInt()
        }

        fun read(n: Int): Int {
            val from = at
            skip(n.toLong())
            return (0 until n).fold(0) { v, i -> v or (((b[(from + i) / BYTE].toInt() shr ((from + i) % BYTE)) and 1) shl i) }
        }

        fun flag(): Boolean = read(1) == 1
    }

    private fun read(packets: List<Bits>, channels: Int): Long {
        packets[0].skip(ID_BLOCKS)
        val short = packets[0].read(BLOCK_BITS)
        val long = packets[0].read(BLOCK_BITS)
        hold(short in BLOCK_POWERS && long in BLOCK_POWERS && short <= long)
        val setup = packets[HEADERS - 1]
        hold(SETUP_MAGIC.all { setup.read(BYTE) == it.code })
        val modes = modes(setup, channels)
        var before = 0L
        var last = 0L
        var all = 0L
        // a header's or an empty one decodes to nothing
        for (p in packets.drop(HEADERS).filter { !it.empty && !it.flag() }) {
            val block = 1L shl (if (modes.getOrElse(p.read(ilog(modes.size - 1))) { true }) long else short)
            // the first only fills the overlap
            last = if (before == 0L) 0 else (before + block) / OVERLAP
            all += last
            before = block
        }
        return all - last
    }

    private fun ilog(v: Int): Int = Int.SIZE_BITS - v.countLeadingZeroBits()

    /** Whether each mode's block is the long one. */
    private fun modes(b: Bits, channels: Int): List<Boolean> {
        repeat(b.read(8) + 1) { codebook(b) }
        b.skip((b.read(6) + 1) * 16L)
        repeat(b.read(6) + 1) { floor(b) }
        repeat(b.read(6) + 1) { residue(b) }
        repeat(b.read(6) + 1) { mapping(b, channels) }
        val modes = List(b.read(6) + 1) { b.flag().also { b.skip(16 + 16 + 8) } }
        hold(b.flag())
        return modes
    }

    private fun codebook(b: Bits) {
        hold(b.read(24) == CODEBOOK)
        val dimensions = b.read(16)
        val entries = b.read(24)
        if (b.flag()) ordered(b, entries) else lengths(b, entries)
        val lookup = b.read(4)
        if (lookup == 0) return
        b.skip(32 + 32)
        val bits = b.read(4) + 1
        b.skip(1)
        hold(lookup <= 2)
        b.skip((if (lookup == 1) lattice(entries, dimensions, b.left) else entries.toLong() * dimensions) * bits)
    }

    private fun ordered(b: Bits, entries: Int) {
        b.skip(5)
        var entry = 0
        while (entry < entries) entry += b.read(ilog(entries - entry))
        hold(entry == entries)
    }

    private fun lengths(b: Bits, entries: Int) {
        val sparse = b.flag()
        repeat(entries) { if (!sparse || b.flag()) b.skip(5) }
    }

    // the most values a side whose [dimensions]th power is within [entries]; damaged past [left], a bit each at least
    private fun lattice(entries: Int, dimensions: Int, left: Int): Long {
        hold(dimensions > 0)
        if (entries == 0) return 0
        var side = 1L
        while (within(side + 1, dimensions, entries)) hold(++side <= left)
        return side
    }

    private fun within(side: Long, dimensions: Int, entries: Int): Boolean {
        var power = 1L
        return (0 until dimensions).all {
            power *= side
            power <= entries
        }
    }

    private fun floor(b: Bits) {
        val type = b.read(16)
        hold(type <= 1)
        if (type == 1) return floor1(b)
        b.skip(8 + 16 + 16 + 6 + 8)
        b.skip((b.read(4) + 1) * 8L)
    }

    private fun floor1(b: Bits) {
        val classes = List(b.read(5)) { b.read(4) }
        val dimensions = List((classes.maxOrNull() ?: -1) + 1) {
            val dimension = b.read(3) + 1
            val subclasses = b.read(2)
            b.skip((if (subclasses > 0) 8L else 0L) + (8L shl subclasses))
            dimension
        }
        b.skip(2)
        val bits = b.read(4)
        b.skip(classes.sumOf { dimensions[it] } * bits.toLong())
    }

    private fun residue(b: Bits) {
        b.skip(16 + 24 + 24 + 24)
        val classes = b.read(6) + 1
        b.skip(8)
        var books = 0
        repeat(classes) {
            books += b.read(3).countOneBits()
            if (b.flag()) books += b.read(5).countOneBits()
        }
        b.skip(books * 8L)
    }

    private fun mapping(b: Bits, channels: Int) {
        b.skip(16)
        val submaps = if (b.flag()) b.read(4) + 1 else 1
        if (b.flag()) b.skip((b.read(8) + 1) * 2L * ilog(channels - 1))
        b.skip(2L + (if (submaps > 1) channels * 4 else 0) + submaps * 24)
    }

    private const val BYTE = 8
    private const val ID_BLOCKS = 28L * BYTE
    private const val BLOCK_BITS = 4
    private const val HEADERS = 3
    private const val OVERLAP = 4
    private const val CODEBOOK = 0x564342
    private const val SETUP_MAGIC = "\u0005vorbis"
    private val BLOCK_POWERS = 6..13
}
