/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import android.graphics.Bitmap
import android.graphics.Rect
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetState
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * lib/engine-rs/parity/panels/pet-frames and pet-hit replayed through the app's own PetFrames (plan, fit, sample, the
 * cells it draws on): the board crate's pet is checked against these, so the hand-copied Kotlin that wrote them
 * (board/tests/kotlin/PetHostGolden.kt) cannot drift from the app unseen. contract: written by that file, read by
 * board/tests/pet_host_parity.rs. pet-setup is not replayed: its bar heights (36.5 dp) are none the app's bar has.
 * Every row that differs is listed, so a recording made anew shows all its drift in one run.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class PetHostGoldenTest {

    private val dir = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity", "panels")

    // each input row with the line the golden has for it
    private fun rows(name: String): List<Pair<List<String>, String>> {
        val input = File(dir, "$name-in.txt").readLines()
        val want = File(dir, "$name.tsv").readLines()
        assertEquals(name, input.size, want.size)
        return input.map { it.split('\t') }.zip(want)
    }

    @Test
    fun whatOfAPetIsDecodedAsTheGoldenSays() {
        // fit reads a sheet's frame size alone
        val any = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)
        assertRows(rows("pet-frames"), { it.first.joinToString("\t") }) { (f, want) ->
            val box = f[0].toInt()
            val budget = f[1].toLong()
            val states = LinkedHashMap<PetState.Name, PetState>()
            val sizes = HashMap<PetState.Name, IntArray>()
            for (s in f.drop(2)) {
                val parts = s.split(':')
                val id = parts[0]
                val frames = parts[1]
                val columns = parts[2]
                val size = parts[3]
                val name = PetState.Name.of(id)!!
                states[name] = PetState("x.png", frames.toInt(), columns.toInt(), 8, false)
                if (size != "-") sizes[name] = size.split('x').map(String::toInt).toIntArray()
            }
            val pet = Pet(Pet.Place.KEYBOARD, Pet.Align.TOP_END, 40.0, 0.0, 0.0, states)
            val plan = PetFrames.plan(pet, sizes, box, budget)
            val got = if (plan == null) {
                "null"
            } else {
                val out = mutableListOf<Any>(plan.still, plan.dropped.joinToString(",") { it.id }.ifEmpty { "-" })
                for ((i, e) in plan.targets.entries.withIndex()) {
                    val (n, t) = e
                    val s = states.getValue(n)
                    val r = Rect()
                    val stands = (box + i) % 2 == 0
                    val smooth = PetFrames.fit(PetFrames.Sheet(any, t.width / s.columns, t.height / s.rows, s.columns), box, r, stands)
                    val sample = PetFrames.sample(sizes.getValue(n), t.width, t.height)
                    out += "${n.id}:${t.width}x${t.height}:$sample:$stands:${r.left},${r.top},${r.right},${r.bottom}:$smooth"
                }
                out.joinToString("\t")
            }
            assertEquals(want, got)
        }
    }

    @Test
    fun theCellsAPetDrawsOnAreTheGoldensCells() {
        assertRows(rows("pet-hit"), { it.first.joinToString("\t") }) { (f, want) ->
            val box = f[0].toInt()
            val cell = f[1].toInt()
            val stands = f[2].toBooleanStrict()
            val sheets = f.drop(3).map { s ->
                val (d, a) = s.split(':')
                val dims = d.split(',').map(String::toInt)
                val fw = dims[0]
                val fh = dims[1]
                val w = dims[2]
                val h = dims[3]
                // only alpha is read: each hex digit 17 steps of it, as the golden's writer made them
                val pixels = IntArray(w * h) { a[it].digitToInt(16) * 17 shl 24 }
                PetFrames.Sheet(Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888), fw, fh, w / fw)
            }
            val cells = PetFrames.hitOf(sheets, box, cell, stands).cells
            val got = cells.joinToString(" ") { "${it.left},${it.top},${it.right},${it.bottom}" }.ifEmpty { "-" }
            assertEquals(want, got)
        }
    }
}
