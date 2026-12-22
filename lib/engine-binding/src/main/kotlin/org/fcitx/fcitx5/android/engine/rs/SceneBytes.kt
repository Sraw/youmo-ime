/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.Ink
import org.fcitx.fcitx5.android.scene.KeyEffect
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.MarkFate
import org.fcitx.fcitx5.android.scene.Motion
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Point
import org.fcitx.fcitx5.android.scene.Problem
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.Shape
import org.fcitx.fcitx5.android.scene.SlotNode
import org.fcitx.fcitx5.android.scene.engine.PopupMotion
import org.fcitx.fcitx5.android.scene.TextShadow
import org.fcitx.fcitx5.android.scene.TextStroke
import org.fcitx.fcitx5.android.scene.layout.Direction
import org.fcitx.fcitx5.android.scene.layout.Face
import org.fcitx.fcitx5.android.scene.layout.Letters
import org.fcitx.fcitx5.android.scene.layout.MenuItem
import org.fcitx.fcitx5.android.scene.layout.Popup
import org.fcitx.fcitx5.android.scene.theme.Appear
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Transition
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** The Rust scene's bytes (ffi/src/scene.rs `Bytes`, the same order) read into the Kotlin [Scene] the painter draws. */
internal class SceneBytes private constructor(bytes: ByteArray) {
    private val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    private fun u8(): Int = b.get().toInt() and 0xFF
    private fun bool() = u8() != 0
    private fun i32() = b.int
    private fun f64() = b.double
    private fun argb() = Argb(i32())

    private fun str(): String {
        val n = i32()
        val s = String(b.array(), b.position(), n, Charsets.UTF_8)
        // Android before API 34 has no covariant ByteBuffer.position(int).
        (b as java.nio.Buffer).position(b.position() + n)
        return s
    }

    private inline fun <T> opt(read: () -> T): T? = if (u8() == 0) null else read()
    private fun optStr() = opt(::str)
    private inline fun <T> list(read: () -> T): List<T> = List(i32()) { read() }

    private fun box() = Box(f64(), f64(), f64(), f64())

    private fun shape(): Shape = when (val t = u8()) {
        0 -> {
            val box = box()
            val radii = List(4) { f64() }
            if (radii.all { it == 0.0 }) Shape.Rect(box) else Shape.Rect(box, radii)
        }
        1 -> Shape.Path(
            list {
                when (val o = u8()) {
                    0 -> Shape.Path.Op.MoveTo(f64(), f64())
                    1 -> Shape.Path.Op.LineTo(f64(), f64())
                    2 -> Shape.Path.Op.Close
                    else -> error("path op $o")
                }
            },
        )
        else -> error("shape $t")
    }

    private fun ops(): List<Op> = list(::op)

    private fun op(): Op = when (val t = u8()) {
        0 -> Op.Fill(shape(), argb(), opt(::shape))
        1 -> Op.Gradient(shape(), f64(), list { argb() to f64() })
        2 -> Op.NineSlice(shape(), str(), list(::i32), i32(), opt(::argb))
        3 -> Op.Picture(shape(), opt(::f64), opt(::f64), opt(::argb))
        4 -> Op.Shadow(shape(), f64(), argb())
        5 -> Op.InnerShadow(shape(), shape(), box(), f64(), argb())
        6 -> Op.Stroke(shape(), f64(), argb())
        7 -> Op.Ripple(shape(), argb())
        8 -> Op.Text(
            text = str(), x = f64(), baseline = f64(), font = str(), weight = i32(), size = f64(), color = argb(),
            scaleX = f64(), rotation = f64(), letterSpacing = f64(),
            stroke = opt { TextStroke(f64(), argb()) },
            shadow = opt { TextShadow(f64(), f64(), f64(), argb()) },
            part = optStr(),
        )
        9 -> Op.Icon(str(), box(), argb(), f64(), bool(), bool())
        10 -> Op.Sticker(str(), box(), f64(), ops())
        else -> error("op $t")
    }

    private fun states(): Set<KeyState> = list { STATES[u8()] }.toSet()

    private fun transition() = opt { Transition(i32(), str()) }

    private fun key(): KeyNode {
        val id = str()
        val copy = i32()
        val kind = str()
        val role = optStr()
        val shape = shape()
        val bounds = box()
        val hit = shape()
        val anchor = Point(f64(), f64())
        val up = Point(f64(), f64())
        val states = states()
        val faces = LinkedHashMap<Set<KeyState>, List<Op>>().also { m -> repeat(i32()) { m[states()] = ops() } }
        val a11y = str()
        val actions = LinkedHashMap<String, String>().also { m -> repeat(i32()) { m[str()] = str() } }
        val label = optStr()
        val alt = optStr()
        val altRaw = optStr()
        val popup = opt {
            Popup(str(), optStr(), list { str() to optStr() }, LinkedHashMap<String, String>().also { m -> repeat(i32()) { m[str()] = str() } })
        }
        val menu = list { MenuItem(str(), optStr(), str()) }
        val sound = str()
        val ownSound = optStr()
        val shortcut = optStr()
        val letters = opt { Letters(list(::str)) }
        val lean = bool()
        val face = FACES[u8()]
        val margin = bool()
        val motion = opt {
            Motion(
                transition(), transition(), f64(), f64(),
                opt {
                    when (val e = u8()) {
                        0 -> KeyEffect.Ripple(str(), f64(), i32())
                        1 -> KeyEffect.Particles(str(), i32(), f64(), i32())
                        else -> error("effect $e")
                    }
                },
            )
        }
        val fates = LinkedHashMap<Boolean, MarkFate>().also { m ->
            repeat(i32()) {
                val up = bool()
                m[up] = when (val f = u8()) {
                    0 -> MarkFate.AsSet
                    1 -> MarkFate.Shortened(str())
                    2 -> MarkFate.Sign
                    3 -> MarkFate.Dropped
                    else -> error("mark fate $f")
                }
            }
        }
        return KeyNode(
            id, copy, kind, role, shape, bounds, hit, anchor, up, states, faces, a11y, actions, label, alt, altRaw, popup, menu,
            sound, shortcut, letters, lean, face, margin, motion, fates, head = box(), content = box(), ownSound = ownSound,
        )
    }

    private fun slot() = SlotNode(
        kind = str(), id = optStr(), bounds = box(), ops = ops(), ink = opt { Ink(argb(), f64()) }, list = optStr(),
        direction = DIRECTIONS[u8()], show = i32(),
    )

    private fun problems() = list { Problem(i32(), str()) }

    private fun scene() = Scene(
        width = f64(), height = f64(), base = ops(), keys = list(::key), slots = list(::slot), board = box(), preview = bool(),
        popups = bool(), warnings = problems(),
    )

    companion object {
        // ffi's FORMAT: changed on both sides with the bytes
        private const val FORMAT = 2

        // youmo-scene's orders (KeyState::ALL, Face, Direction)
        private val STATES = listOf("pressed", "shifted", "locked", "on", "disabled", "selected").map { x -> KeyState.entries.first { it.xml == x } }
        private val FACES = listOf(Face.Default, Face.Keep, Face.None, Face.Special)
        private val DIRECTIONS = listOf(Direction.Vertical, Direction.Horizontal)

        /** The scene or its problems; null where the build lacked sizes, each given to [lacking] to be measured. */
        fun read(bytes: ByteArray, lacking: (text: String, font: String, weight: Int, size: Double, letterSpacing: Double) -> Unit): Parsed<Scene>? =
            read(bytes, lacking) { scene() }

        /** As [read], ffi's `scene_popup` answering a [Scene]. */
        fun popupScene(bytes: ByteArray, lacking: (text: String, font: String, weight: Int, size: Double, letterSpacing: Double) -> Unit): Parsed<Scene>? =
            popup(bytes, lacking, 0) { scene() }

        /** As [read], ffi's `scene_popup` answering a [PopupMotion] or null. */
        fun popupMotion(bytes: ByteArray, lacking: (text: String, font: String, weight: Int, size: Double, letterSpacing: Double) -> Unit): Parsed<PopupMotion?>? =
            popup(bytes, lacking, 1) { opt { PopupMotion(opt { Appear(str(), i32()) }, transition()) } }

        /** As [read], ffi's `scene_popup` answering [count] numbers, made into the caller's value by [of]. */
        fun <T> popupNumbers(
            bytes: ByteArray,
            lacking: (text: String, font: String, weight: Int, size: Double, letterSpacing: Double) -> Unit,
            count: Int,
            of: (List<Double>) -> T,
        ): Parsed<T>? = popup(bytes, lacking, 2) {
            of(list { f64() }.also { check(it.size == count) { "popup answer of ${it.size} numbers, not $count" } })
        }

        // the answer's kind (0 a scene, 1 a motion, 2 numbers) checked: Rust answering another throws here, read inside
        // RustScenes' catch, never where the value is used
        private inline fun <T> popup(
            bytes: ByteArray,
            lacking: (text: String, font: String, weight: Int, size: Double, letterSpacing: Double) -> Unit,
            want: Int,
            value: SceneBytes.() -> T,
        ): Parsed<T>? = read(bytes, lacking) {
            u8().let { check(it == want) { "popup answer $it, not $want" } }
            value()
        }

        private inline fun <T> read(
            bytes: ByteArray,
            lacking: (text: String, font: String, weight: Int, size: Double, letterSpacing: Double) -> Unit,
            value: SceneBytes.() -> T,
        ): Parsed<T>? = SceneBytes(bytes).run {
            u8().let { check(it == FORMAT) { "the scene's bytes are format $it, not $FORMAT" } }
            when (val tag = u8()) {
                0 -> Parsed.Ok(value())
                1 -> Parsed.Failed(problems())
                2 -> null.also { repeat(i32()) { lacking(str(), str(), i32(), f64(), f64()) } }
                else -> error("answer $tag")
            }.also { check(!b.hasRemaining()) { "${b.remaining()} of the scene's bytes not read" } }
        }
    }
}
