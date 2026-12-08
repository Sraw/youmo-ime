/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.pet.PetHitShape
import org.fcitx.fcitx5.android.input.pet.PetPlacement
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Spot
import org.fcitx.fcitx5.android.input.pet.PetSpotStore
import org.fcitx.fcitx5.android.input.pet.PetTouchGate
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner.Edge
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner.Where
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.junit.Test

/**
 * The Rust board crate's golden files for the theme's pet: its two settings, where it stands and its touches. A place's
 * shares are written as their bits.
 * contract: read by lib/engine-rs/board/tests/pet_parity.rs, which has the same state and answers.
 */
class PetParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinPetAsTheGoldenFilesSay() {
        check("pet-offered", { listOf("") }, { listOf(PetActionStore.OFFERED.joinToString(" ") { it.key }) }, cases = 1)
        check("pet-actions", ::actionsCase, ::actions, cases = 3000)
        check("pet-spots", ::spotsCase, ::spots, cases = 4000)
        check("pet-place", ::placeCase, ::place, cases = 5000)
        check("pet-drag", { room() + ints(-100..700, -100..500, 0..40, 0..20) }, ::drag, cases = 4000)
        check("pet-nudge", { room() + spot() + ints(-1..1, -1..1) }, ::nudge, cases = 3000)
        check("pet-covers", { ints(0..9, 0..9, 0..9, 0..9) + List(3) { "${random.nextInt(0, 40) / 4f}" } }, ::covers, cases = 2000)
        check("pet-gate", script(::gateLine), ::gate, cases = 8000)
        check("pet-owner", script(::ownerLine), ::owner, cases = 8000)
        check("pet-takes", { listOf(pick(Where.entries).name) + ints(0..1, 0..1, 0..1) }, ::takes, cases = 100)
        check("pet-shape", ::shapeCase, ::shape, cases = 2000)
    }

    private fun header() = if (random.nextInt(3) > 0) listOf("@1") else HEADERS

    private fun actionsCase(): List<String> {
        val text = stored(header()) { listOf(pick(GESTURES), pick(KEYS)).joinToString("\t") + if (random.nextInt(9) == 0) "\tx" else "" }
        return listOf(text, pick(PetActionStore.Gesture.entries).name, if (random.nextInt(3) == 0) "-" else pick(KeyCommand.entries).key)
    }

    private fun actions(f: List<String>): List<Any?> {
        val read = PetActionStore.parse(f[0])
        return listOf(read, read.with(PetActionStore.Gesture.valueOf(f[1]), KeyCommand.ofKey(f[2]))).flatMap { s ->
            listOf(s.newer, s.isEmpty, PetActionStore.Gesture.entries.joinToString(" ") { "${s[it]?.key}" }, s.serialize())
        }
    }

    private fun spotsCase(): List<String> {
        val text = stored(header()) { (listOf(pick(WHERES)) + List(if (random.nextInt(5) > 0) 2 else random.nextInt(4)) { pick(SHARES) }).joinToString("\t") }
        val set = if (random.nextInt(3) == 0) listOf("-", "-") else List(2) { "${if (random.nextInt(4) == 0) random.nextInt(-40, 40) / 20_000.0 else random.nextDouble(-1.0, 1.0)}" }
        return listOf(text) + ints(0..1, 0..1) + set
    }

    private fun spots(f: List<String>): List<Any?> {
        val read = PetSpotStore.parse(f[0])
        val at = PetSpotStore.Where(f[1] == "1", f[2] == "1")
        val set = read.with(at, f[3].toDoubleOrNull()?.let { Spot(it, f[4].toDouble()) })
        return listOf(at.id, read.cleared().serialize()) + listOf(read, set).flatMap { s -> listOf(s.newer, s.isEmpty, WHERE.map { told(s[it]) }, s.serialize()) }
    }

    private fun told(s: Spot?) = s?.let { "${it.x.toRawBits().toULong().toString(16)} ${it.y.toRawBits().toULong().toString(16)}" }

    // the keys' left, top and right, the room's top and the pet's side; now and then narrower than the pet
    private fun room() = ints(0..60, 100..500).let { it + "${it[0].toInt() + random.nextInt(if (random.nextInt(20) == 0) 10 else 200, 600)}" } + ints(0..99, 20..70)

    private fun keys(n: List<Int>) = Box(n[0], n[1], n[2], n[1] + 300)

    // at the ends more often than not
    private fun spot() = List(2) { i ->
        "${if (random.nextBoolean()) pick(listOf(-1.5, -1.0, 0.0, -0.0, 0.5, 1.0, 1.5)) else random.nextDouble(if (i == 0) 0.0 else -1.0, 1.0)}"
    }

    private fun placeCase(): List<String> {
        val (theme, dragged) = ints(0..1, -40..60, -10..50) to if (random.nextInt(3) == 0) listOf("-", "-") else spot()
        return room() + theme + dragged + ints(0..40, 0..1, 0..9, 150..600, 10..60, 0..13)
    }

    private fun place(f: List<String>): List<Any?> {
        val n = f.map { it.toIntOrNull() ?: 0 }
        val spot = f[8].toDoubleOrNull()?.let { Spot(it, f[9].toDouble()) }
        val dock = PetPlacement.Dock(n[12], n[13], n[14], n[15])
        val at = PetPlacement.place(keys(n), n[3], n[4], PetPlacement.Theme(n[5] == 1, n[6], n[7]), spot, n[10], n[11] == 1, dock)
        return when (at) {
            is PetPlacement.Above -> listOf(at.left, at.top, at.sink, at.roomLeft, told(PetPlacement.spotOf(keys(n), n[3], n[4], at, n[10])))
            is PetPlacement.BarEnd -> listOf(at.left, dock.leftOf(n[4], at.left), dock.room(n[4]), dock.fits(n[4]))
        }
    }

    private fun drag(f: List<String>): List<Any?> {
        val n = f.map(String::toInt)
        val (left, top) = PetPlacement.dragged(keys(n), n[3], n[4], n[5], n[6], n[7])
        return listOf(left, top) + listOf(n[5] to n[6], left to top).map { (x, y) -> told(PetPlacement.spot(keys(n), n[3], n[4], x, y, n[7], n[8])) }
    }

    private fun nudge(f: List<String>): List<Any?> {
        val n = f.map { it.toIntOrNull() ?: 0 }
        return listOf(told(PetPlacement.nudged(keys(n), n[4], Spot(f[5].toDouble(), f[6].toDouble()), n[7], n[8])))
    }

    private fun covers(f: List<String>): List<Any?> {
        val n = f.take(4).map(String::toInt)
        return listOf(PetPlacement.covers(Box(n[0], n[1], n[2], n[3]), f[4].toFloat(), f[5].toFloat(), f[6].toFloat()))
    }

    private var clock = 0L
    private var gate = PetTouchGate(SLOP, LONG_PRESS, DOUBLE)

    private fun at() = "${pick(listOf(0f, 0f, 3f, 5f, 6f, 8f))} ${pick(listOf(0f, 0f, 4f, 5f, 6f, 8f))}"

    // a key typed `last` ms before
    private fun gateLine() = "${pick(listOf(0, 0, 0, 1, 50, 299, 300, 300, 301, 400))} " + when (random.nextInt(12)) {
        in 0..3 -> "down ${at()} ${pick(listOf("-", "299", "300", "301"))} ${random.nextInt(8) / 7}"
        4 -> "move ${at()}"
        in 5..6 -> "held ${random.nextInt(2)}"
        in 7..9 -> "up ${at()} ${random.nextInt(2)}"
        10 -> "timeout"
        else -> if (random.nextInt(4) == 0) "cancel" else "timeout"
    }

    private fun gate(f: List<String>): List<Any?> {
        if (f[0] == "new") {
            gate = PetTouchGate(SLOP, LONG_PRESS, DOUBLE)
            clock = 0
            return listOf("")
        }
        val op = f[0].split(' ')
        clock += op[0].toInt()
        val did: Any = when (op[1]) {
            "down" -> gate.down(clock, op[2].toFloat(), op[3].toFloat(), op[4].toIntOrNull()?.let { clock - it } ?: (Long.MIN_VALUE / 2), op[5] == "1")
            "move" -> "".also { gate.move(op[2].toFloat(), op[3].toFloat()) }
            "held" -> gate.held(clock, op[2] == "1")
            "up" -> gate.up(clock, op[2].toFloat(), op[3].toFloat(), op[4] == "1")
            "timeout" -> gate.timeout(clock)
            else -> "".also { gate.cancel() }
        }
        return listOf(did, gate.lifted)
    }

    private var owner = PetTouchOwner(PetTouchGate(SLOP, LONG_PRESS, DOUBLE))

    private fun ownerLine(): String {
        val edge = pick(Edge.entries).name
        return "${pick(listOf(1, 100, 299, 300, 301))} " + when (random.nextInt(10)) {
            in 0..1 -> "arriving $edge ${random.nextInt(1, 4)}"
            in 2..4 -> "handed $edge ${random.nextInt(3)}"
            5 -> "key ${random.nextInt(3) / 2}"
            else -> "down ${random.nextInt(3)} ${random.nextInt(7).coerceAtMost(1)} ${random.nextInt(7).coerceAtMost(1)} ${pick(Where.entries)}"
        }
    }

    private fun owner(f: List<String>): List<Any?> {
        if (f[0] == "new") {
            owner = PetTouchOwner(PetTouchGate(SLOP, LONG_PRESS, DOUBLE))
            clock = 0
            return listOf("")
        }
        val op = f[0].split(' ')
        clock += op[0].toInt()
        val did: Any = when (op[1]) {
            "arriving" -> "".also { owner.arriving(Edge.valueOf(op[2]), op[3].toInt()) }
            "handed" -> owner.handedOn(Edge.valueOf(op[2]), op[3].toInt(), clock)
            "key" -> if (op[2] == "1") owner.running { owner.key(clock) } else owner.key(clock)
            else -> owner.down(clock, 0f, 0f, op[2].toInt(), op[3] == "1", op[4] == "1", Where.valueOf(op[5]))
        }
        return listOf(did, owner.fingers, owner.finger)
    }

    private fun takes(f: List<String>): List<Any?> = listOf(PetTouchOwner.takes(Where.valueOf(f[0]), f[1] == "1", f[2] == "1", f[3] == "1"))

    // a row often as the one above, so runs merge
    private fun shapeCase(): List<String> {
        val columns = random.nextInt(0, 9)
        val grid = ArrayList<String>()
        repeat(random.nextInt(0, 8)) { grid += if (grid.isNotEmpty() && random.nextBoolean()) grid.last() else List(columns) { pick(listOf('#', '#', '.')) }.joinToString("") }
        return listOf("$columns", grid.joinToString("/"), "${random.nextInt(0, 5)}") + List(2) { if (random.nextInt(6) == 0) "0.0" else "${random.nextInt(-12, 130) / 4f}" }
    }

    private fun shape(f: List<String>): List<Any?> {
        val grid = f[1].split('/')
        val cells = PetHitShape.of(f[0].toInt(), if (f[1].isEmpty()) 0 else grid.size) { c, r -> grid[r][c] == '#' }
        return listOf(cells.joinToString("|") { "${it.left} ${it.top} ${it.right} ${it.bottom}" }, PetTouchOwner.drawn(cells, f[2].toInt(), f[3].toFloat(), f[4].toFloat()))
    }

    private companion object {
        const val SEED = 20261212
        const val SLOP = 7f
        const val LONG_PRESS = 400L
        const val DOUBLE = 300L
        val HEADERS = listOf("@1", "@1 ", "﻿@1", " \n@1", "@01", "@0", "@2", "　@2", "@99999999999", "@", "1", "", "@1x", "@-1", "@１", "x\n@1")
        val GESTURES = listOf("tap", "double", "swipe", "tap", "hold", "")
        val KEYS = listOf("copy", "clipboard", "hide_keyboard", "clear", "swipe_select", "stroke_h", "later", "")
        val WHERE = listOf(false, true).flatMap { l -> listOf(false, true).map { PetSpotStore.Where(l, it) } }
        val WHERES = WHERE.map { it.id } + listOf("port-docked", "fold-docked", "")
        val SHARES = listOf("0.5", "1.0", "0.0", "-0.25", "1e-3", "2", "-3", "0.3333", " .5 ", "1f", "0x1p-2", "NaN", "Infinity", "-Infinity", "", "x")
    }
}
