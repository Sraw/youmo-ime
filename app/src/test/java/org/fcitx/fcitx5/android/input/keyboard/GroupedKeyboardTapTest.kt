/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.view.MotionEvent
import androidx.core.view.allViews
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.pinyin.g14Code
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.keyboard.canvas.LayoutSource
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKey
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.scene.KeyNode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** A 14-key tap sends where across the key it came down: real touches, never performClick, which no touch makes. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class GroupedKeyboardTapTest {

    private val context = RuntimeEnvironment.getApplication()
    private val sent = ArrayList<KeyAction>()

    private val touches = ArrayList<Touch?>()

    private class Owner : LifecycleOwner {
        override val lifecycle = LifecycleRegistry(this)
    }

    private fun grouped() = wired(GroupedKeyboard(context, TestThemes.PixelDark))

    private fun wired(k: GroupedKeyboard) = k.apply {
        setViewTreeLifecycleOwner(Owner())
        keyActionListener = KeyActionListener { action, _ ->
            touches += (action as? KeyAction.SymAction)?.touch
            sent += (action as? KeyAction.SymAction)?.copy(touch = null) ?: action
        }
        laidOut(1080, 800)
    }

    private lateinit var keyboard: GroupedKeyboard

    private fun drawn(check: () -> Unit) {
        keyboard = grouped()
        sent.clear()
        check()
    }

    private fun key(face: String) = keyboard.shownKey(face)

    private fun source(key: String, read: (String) -> String?) = object : LayoutSource {
        override val key = key

        override fun text(id: String) = read(id)
    }

    private fun code(c: Char) = KeyAction.SymAction(KeySym(UNICODE + c.code), KeyStates.Virtual)

    private fun tap(c: Char, at: Float) = KeyAction.SymAction(KeySym(UNICODE + Keyboard.tapKey(c, at)), KeyStates.Virtual)

    // down at [x] across [key] ([down] its height down), each move by (dx, dy), up where the last left it
    private fun touch(key: ShownKey, x: Float, vararg moves: Pair<Float, Float>, down: Float = 0.5f) {
        key as SceneShownKey
        val (view, left, top) = Triple(keyboard, key.canvas.left + key.bounds.left, key.canvas.top + key.bounds.top)
        val y = top + key.height * down
        var time = 1_000L
        fun send(action: Int, ex: Float, ey: Float) {
            val event = MotionEvent.obtain(1_000L, time, action, ex, ey, 0)
            view.dispatchTouchEvent(event)
            event.recycle()
            time += 10
        }
        send(MotionEvent.ACTION_DOWN, left + x, y)
        var last = left + x to y
        for ((dx, dy) in moves) {
            last = left + x + dx to y + dy
            send(MotionEvent.ACTION_MOVE, last.first, last.second)
        }
        send(MotionEvent.ACTION_UP, last.first, last.second)
    }

    @Test
    fun aTapSendsItsCodeWithWhereTheFingerCameDown() = drawn {
        val bn = key("BN")
        assertTrue(bn.width > 0)
        touch(bn, bn.width * 0.75f)
        assertEquals(listOf<KeyAction>(tap(g14Code('b'), 0.75f)), sent)
        sent.clear()
        touch(bn, bn.width * 0.25f)
        assertEquals(listOf<KeyAction>(tap(g14Code('b'), 0.25f)), sent)
    }

    // every key sends what it did before, at five places across: the characters as written down then, not as Keyboard
    // reckons them now
    @Test
    fun theFourteenKeysTapsAreTheSameWhereverDownTheKey() = drawn {
        val across = listOf(0.1f, 0.25f, 0.5f, 0.75f, 0.9f)
        for ((face, expected) in FOURTEEN_TAPS) {
            val key = key(face)
            for ((x, sym) in across.zip(expected)) {
                for (down in listOf(0.1f, 0.5f, 0.9f)) touch(key, key.width * x, down = down)
                assertEquals("$face $x", List(3) { KeyAction.SymAction(KeySym(UNICODE + sym), KeyStates.Virtual) }, sent)
                sent.clear()
            }
        }
    }

    // a tap carries where it fell and the group keys around it; a click no touch made (TalkBack), none
    @Test
    @Uat("PY-141")
    fun aTapCarriesWhereItFellAndTheKeysAroundIt() = drawn {
        val bn = key("BN")
        touches.clear()
        touch(bn, bn.width * 0.75f, down = 0.25f)
        val touch = touches.single()!!
        assertEquals(0.25f, touch.dx, 0.02f)
        assertEquals(-0.25f, touch.dy, 0.02f)
        assertEquals(setOf(g14Code('c'), g14Code('m'), g14Code('g'), g14Code('j')), touch.near.map { it.char }.toSet())
        assertTrue(touch.near(g14Code('m'))!!.nx > 0f)
        touches.clear()
        assertTrue(bn.click())
        assertEquals(listOf<Touch?>(null), touches)
    }

    // the keys around a tap are the codes the engine reads, whatever each is sent as (past the BMP, read back by Keyboard.keyedChar)
    @Test
    @Uat("PY-142", "SP-48", "SP-49")
    fun everyGroupedKeyboardsTapCarriesTheKeysAroundItAsTheEngineReadsThem() {
        val made = listOf(
            "拼音 18" to GroupedKeyboard(context, TestThemes.PixelDark, NineKeyLetters.G18, Keyboard::pinyin18Key, semicolon = false),
            "双拼 18" to GroupedKeyboard(context, TestThemes.PixelDark, NineKeyLetters.G18),
            "双拼 14" to GroupedKeyboard(context, TestThemes.PixelDark, NineKeyLetters.G14, Keyboard::shuangpin14Key),
        )
        for ((what, k) in made) {
            keyboard = wired(k)
            val letters = if (what.endsWith("18")) NineKeyLetters.G18 else NineKeyLetters.G14
            assertEquals(what, letters.codes.toSet(), keyboard.typingKeys().map { it.first }.toSet())
            sent.clear()
            touches.clear()
            val bn = key("BN")
            touch(bn, bn.width * 0.9f)
            val touch = touches.single()!!
            assertTrue("$what ${touch.near}", touch.near(letters.key('m')) != null)
            assertEquals(what, letters.key('b'), keyboard.typingKeys().single { it.second.id == bn.id && !it.second.copy }.first)
        }
    }

    @Test
    fun aFingerThatMovedALittleStillTapsWithItsPlace() = drawn {
        // a real finger moves a few pixels between down and up: no swipe, the place kept
        val bn = key("BN")
        touch(bn, bn.width * 0.75f, 2f to 1f)
        assertEquals(listOf<KeyAction>(tap(g14Code('b'), 0.75f)), sent)
    }

    @Test
    fun aSwipeTheOtherWayIsATapWhereTheFingerCameDown() = drawn {
        // past the threshold where BN has no shortcut: KeySwipe's Tap, with where it came down
        val bn = key("BN")
        touch(bn, bn.width * 0.75f, 0f to bn.height.toFloat() / 2 + 1, 0f to bn.height.toFloat() / 2 + 1)
        assertTrue(sent.toString(), sent.isNotEmpty() && sent.all { it == tap(g14Code('b'), 0.75f) })
        assertEquals(0.25f, touches.last()!!.dx, 0.02f)
    }

    // whether a tap leans is its layout's (lean=), whichever draws the keys
    @Test
    fun aGroupItsLayoutLeansNotSendsItsCodeAlone() {
        val builtIn = SceneLayouts.source
        SceneLayouts.source = { ctx ->
            val own = BuiltInLayouts(ctx)
            source("lean-off") { id -> own.text(id)?.let { if (id == "k14") it.replace("letters=\"bn\"", "letters=\"bn\" lean=\"off\"") else it } }
        }
        try {
            drawn {
                val bn = key("BN")
                touch(bn, bn.width * 0.75f)
                assertEquals(listOf<KeyAction>(code(g14Code('b'))), sent)
                sent.clear()
                val cv = key("CV")
                touch(cv, cv.width * 0.75f)
                assertEquals(listOf<KeyAction>(tap(g14Code('c'), 0.75f)), sent)
            }
        } finally {
            SceneLayouts.source = builtIn
        }
    }

    // groups a layout writes that are not the keyboard's and lack a key typed there (微软's ;): logged, the
    // keyboard's groups typed as ever
    @Test
    fun aLayoutsOtherGroupsAreLoggedAndTheKeyboardsKept() {
        val builtIn = SceneLayouts.source
        SceneLayouts.source = { ctx ->
            val own = BuiltInLayouts(ctx)
            source("nb") { id -> own.text(id)?.let { if (id == "k14") it.replace("letters=\"bn\"", "letters=\"nb\"") else it } }
        }
        val logged = mutableListOf<String>()
        val tree = object : timber.log.Timber.Tree() {
            override fun log(priority: Int, tag: String?, message: String, t: Throwable?) {
                if (priority == android.util.Log.ERROR) logged += message
            }
        }
        timber.log.Timber.plant(tree)
        try {
            keyboard = wired(GroupedKeyboard(context, TestThemes.PixelDark, typist = SceneGroups.Typist.SHUANGPIN_SEMICOLON))
            val bn = key("BN")
            assertTrue(bn is SceneShownKey)
            touch(bn, bn.width * 0.25f)
            assertEquals(listOf<KeyAction>(tap(g14Code('b'), 0.25f)), sent)
            assertTrue(logged.toString(), logged.single().contains(NineKeyLetters.G14.tag()))
        } finally {
            timber.log.Timber.uproot(tree)
            SceneLayouts.source = builtIn
        }
    }

    @Test
    fun aKeyOfOneLetterHasItsPlaceAndAClickNoTouchMadeSendsTheCode() = drawn {
        // M's place weighs nothing of its own, only a slip from it onto BN's halves (T9Segmenter)
        val m = key("M")
        touch(m, m.width * 0.9f)
        assertEquals(listOf<KeyAction>(KeyAction.SymAction(KeySym(UNICODE + Keyboard.tapKey(g14Code('m'), 0.9f)), KeyStates.Virtual)), sent)
        sent.clear()
        key("BN").click()
        assertEquals(listOf<KeyAction>(code(g14Code('b'))), sent)
    }

    // a node a scene made anew does other than it did gets a key of its own: the old key's long press never fires
    @Test
    fun aKeyANodeNoLongerDoesAsHasItsGesturesCancelled() {
        keyboard = grouped()
        val canvas = keyboard.allViews.filterIsInstance<KeyboardCanvasView>().single()
        val looper = org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper())
        val box = android.graphics.Rect(0, 0, 100, 100)
        var fired = 0
        val n = canvas.scene!!.keys.first { it.id == "space" }
        // first the same press on a key not replaced fires: the long press is wired at all
        val control = SceneKeys(keyboard) { key, _ -> key.onLongClick { fired++; true } }
        control.byNodes(canvas, object : SceneKeyDef.Table {}) { }
        val down = android.os.SystemClock.uptimeMillis()
        control.of(n)!!.touch(box, MotionEvent.ACTION_DOWN, 50f, 50f, 0, down)
        looper.idleFor(java.time.Duration.ofSeconds(3))
        assertEquals("a key not replaced", 1, fired)
        control.of(n)!!.touch(box, MotionEvent.ACTION_UP, 50f, 50f, 0, android.os.SystemClock.uptimeMillis())
        fired = 0

        val replaced = mutableListOf<SceneKey>()
        val keys = SceneKeys(keyboard) { key, _ -> key.onLongClick { fired++; true } }
        keys.byNodes(canvas, object : SceneKeyDef.Table {}, replaced::add)
        val old = keys.of(n)!!
        assertTrue(old === keys.of(n))
        old.touch(box, MotionEvent.ACTION_DOWN, 50f, 50f, 0, android.os.SystemClock.uptimeMillis())
        val other = KeyNode(
            id = n.id, copy = n.copy, kind = n.kind, role = n.role, shape = n.shape, bounds = n.bounds, hit = n.hit, anchor = n.anchor,
            up = n.up, states = n.states, faces = n.faces, a11y = n.a11y, actions = n.actions + ("send" to "sym:Tab"),
        )
        val new = keys.of(other)!!
        assertTrue(new !== old)
        assertEquals(listOf(old), replaced)
        looper.idleFor(java.time.Duration.ofSeconds(3))
        assertEquals(0, fired)
    }

    private companion object {
        // each key's character at 0.1, 0.25, 0.5, 0.75 and 0.9 across, as e3d3edbfd sent them
        val FOURTEEN_TAPS = listOf(
            "QW" to listOf(0xF0312, 0xF0314, 0xF0318, 0xF031C, 0xF031E),
            "ER" to listOf(0xF0246, 0xF0248, 0xF024C, 0xF0250, 0xF0252),
            "TY" to listOf(0xF0345, 0xF0347, 0xF034B, 0xF034F, 0xF0351),
            "UI" to listOf(0xF0356, 0xF0358, 0xF035C, 0xF0360, 0xF0362),
            "OP" to listOf(0xF02F0, 0xF02F2, 0xF02F6, 0xF02FA, 0xF02FC),
            "AS" to listOf(0xF0202, 0xF0204, 0xF0208, 0xF020C, 0xF020E),
            "DF" to listOf(0xF0235, 0xF0237, 0xF023B, 0xF023F, 0xF0241),
            "GH" to listOf(0xF0268, 0xF026A, 0xF026E, 0xF0272, 0xF0274),
            "JK" to listOf(0xF029B, 0xF029D, 0xF02A1, 0xF02A5, 0xF02A7),
            "L" to listOf(0xF02BD, 0xF02BF, 0xF02C3, 0xF02C7, 0xF02C9),
            "ZX" to listOf(0xF03AB, 0xF03AD, 0xF03B1, 0xF03B5, 0xF03B7),
            "CV" to listOf(0xF0224, 0xF0226, 0xF022A, 0xF022E, 0xF0230),
            "BN" to listOf(0xF0213, 0xF0215, 0xF0219, 0xF021D, 0xF021F),
            "M" to listOf(0xF02CE, 0xF02D0, 0xF02D4, 0xF02D8, 0xF02DA),
        )
    }
}
