/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureScreenRoboImage
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.comparesScreenshots
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keys.First
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper

/** A key's long press edited in its dialog where the keyboard pops it up. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class MenuStageTest : PopupOverridesFragmentTest.EditorDialog() {

    private fun open(lists: String = KeyLists.HEADER, page: Int = R.string.shortcut_page_nine) {
        prefs.set(AppPrefs.getInstance().internal.keyLists, lists)
        st.activity
        st.open(SettingsRoute.PopupOverrides)
        var v: View = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<TextView>().first { it.text.toString() == st.s(page) }
        while (!v.hasOnClickListeners()) v = v.parent as View
        v.performClick()
        st.idle()
    }

    private val many = KeyLists.Empty.plus(
        KeyId("t9/5"), UserList(false, listOf("j", "k", "l", "5", "#", "(", ")", "!", "?", "*", "+", "=", "/", ":", ";", "~"), First.Literal("j")),
    ).serialize()

    private fun AlertDialog.texts() = KeyboardHarness.all(window!!.decorView).filterIsInstance<TextView>().filter { it.isShown }.map { it.text.toString() }.toList()

    private fun AlertDialog.buttons() = listOf(
        R.string.long_press_make_first, R.string.long_press_move_left, R.string.long_press_move_right, R.string.delete, R.string.text_variables_use, R.string.text_as_is,
    ).map { enabled(it) }

    private fun View.at() = IntArray(2).also(::getLocationInWindow).toList() + width + height

    private fun index(item: String, of: AlertDialog) = of.stage()!!.let { s -> of.spoken().indexOfFirst { it.substringBefore(", ") == item }.let { s.inOrder()[it] } }

    // spoken row by row, boxOf by the list's index
    private fun MenuStage.inOrder(): List<Int> =
        (0 until spoken().size).sortedWith(compareBy({ boxOf(it)!!.top }, { boxOf(it)!!.left }))

    private fun MenuStage.touch(action: Int, x: Float, y: Float, down: Long) =
        MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0).let { dispatchTouchEvent(it).also { _ -> it.recycle() } }

    /** Held, then carried [from] onto [to]. */
    private fun AlertDialog.drag(from: String, to: String, drop: Boolean = true) {
        val stage = stage()!!
        val a = stage.boxOf(index(from, this))!!
        val b = stage.boxOf(index(to, this))!!
        val down = SystemClock.uptimeMillis()
        stage.touch(MotionEvent.ACTION_DOWN, a.centerX(), a.centerY(), down)
        ShadowLooper.idleMainLooper(ViewConfiguration.getLongPressTimeout() + 10L, java.util.concurrent.TimeUnit.MILLISECONDS)
        stage.touch(MotionEvent.ACTION_MOVE, b.centerX(), b.centerY(), down)
        if (!drop) return
        stage.touch(MotionEvent.ACTION_UP, b.centerX(), b.centerY(), down)
        ShadowLooper.idleMainLooper(300, java.util.concurrent.TimeUnit.MILLISECONDS)
        st.idle()
    }

    @OptIn(ExperimentalRoborazziApi::class)
    private fun AlertDialog.shoot(name: String) {
        st.idle()
        if (!comparesScreenshots) {
            val decor = window!!.decorView
            decor.draw(Canvas(Bitmap.createBitmap(decor.width.coerceAtLeast(1), decor.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)))
            return
        }
        captureScreenRoboImage(
            "src/test/screenshots/MenuStageTest/$name.png",
            RoborazziOptions(recordOptions = RoborazziOptions.RecordOptions(resizeScale = 0.5)),
        )
    }

    @Test
    @Uat("ST-542")
    fun theNineKeysFiveIsAsItPopsUp() {
        open()
        dialogOf("5").apply {
            assertEquals(listOf("#", "(", ")"), spoken().take(3).map { it.substringBefore(", ") }.sorted())
            val first = firstOf("t9/5")!!
            assertEquals(listOf(first), spoken().filter { it.endsWith(st.s(R.string.long_press_is_first)) }.map { it.substringBefore(", ") })
            assertTrue(st.s(R.string.long_press_card_line) in texts())
            assertTrue(enabled(R.string.delete).isEnabled)
            shoot("five")
            val places = buttons().map { it.at() }
            tapItem("K")
            assertTrue(st.s(R.string.long_press_selected, "K") in texts())
            assertEquals("no button moves", places, buttons().map { it.at() })
            shoot("five_selected")
            ok()
        }
        assertEquals("nothing changed writes nothing", null, stored("t9/5"))
    }

    @Test
    @Uat("ST-543")
    fun aDragSwapsTheTwoAlone() {
        open()
        dialogOf("5").apply {
            val before = spoken().map { it.substringBefore(", ") }
            drag("K", "l", drop = false)
            shoot("five_carried")
            stage()!!.touch(MotionEvent.ACTION_CANCEL, 0f, 0f, 0)
            ShadowLooper.idleMainLooper(300, java.util.concurrent.TimeUnit.MILLISECONDS)
            assertEquals("a cancelled drag", before, spoken().map { it.substringBefore(", ") })
            drag("K", "l")
            val swapped = before.map { if (it == "K") "l" else if (it == "l") "K" else it }
            assertEquals(swapped, spoken().map { it.substringBefore(", ") })
            ok()
        }
        dialogOf("5").apply {
            assertEquals("stored", "l", spoken().map { it.substringBefore(", ") }[own("t9/5").let { spoken().indexOfFirst { s -> s.startsWith("l, ") } }])
            ok()
        }
    }

    @Test
    @Uat("ST-544")
    fun aLetterDroppedOnASymbolSpringsBack() {
        open()
        dialogOf("5").apply {
            val before = spoken()
            drag("K", "#")
            assertTrue(st.s(R.string.long_press_rows_apart) in texts())
            assertEquals(before, spoken())
            shoot("five_refused")
            ok()
        }
        assertEquals(null, stored("t9/5"))
    }

    // up and down are in no button: a screen reader's own
    @Test
    @Uat("ST-538")
    fun movesWithoutADrag() {
        open(many)
        dialogOf("5").apply {
            val stage = stage()!!
            fun said(item: String) = spoken().first { it.startsWith("$item, ") }
            fun actions(item: String) = stage.spoken().first { it.contentDescription.startsWith("$item, ") }.actionList.map { it.id }
            val top = spoken().first().substringBefore(", ")
            assertFalse(R.id.menu_move_up in actions(top))
            assertTrue(R.id.menu_move_down in actions(top))
            val row = said(top)
            assertTrue(stage.perform(top, R.id.menu_move_down))
            assertFalse(said(top) == row)
            assertTrue(stage.perform(top, R.id.menu_move_up))
            assertEquals(row, said(top))
            assertTrue(stage.perform(top, R.id.menu_make_first))
            assertTrue(said(top).endsWith(st.s(R.string.long_press_is_first)))
            shoot("many_rows")
            assertTrue(stage.perform(top, R.id.menu_delete))
            assertTrue(spoken().none { it.startsWith("$top, ") })
        }
    }

    // its popup leans inwards; what is added joins its row
    @Test
    @Uat("ST-539")
    fun aKeyByTheEdge() {
        open(page = R.string.shortcut_page_full)
        dialogOf("q").apply {
            shoot("edge")
            KeyboardHarness.all(window!!.decorView).filterIsInstance<EditText>().first().setText("① ②")
            KeyboardHarness.all(window!!.decorView).filterIsInstance<TextView>().first { it.text.toString() == st.s(R.string.add) }.performClick()
            st.idle()
            assertTrue(spoken().any { it.startsWith("①, ") } && st.s(R.string.long_press_selected, "②") in texts())
            val s = stage()!!
            s.spoken().indices.forEach { i -> s.boxOf(i)!!.let { assertTrue("$it in ${s.width}", it.left >= 0 && it.right <= s.width && it.top >= 0) } }
            shoot("edge_added")
        }
    }

    private fun AlertDialog.add(text: String) {
        KeyboardHarness.all(window!!.decorView).filterIsInstance<EditText>().first().setText(text)
        button(R.string.add)
    }

    @Test
    @Uat("KB-497")
    fun theNineKeysOneReadsAsItsListIsEdited() {
        open()
        dialogOf("1").apply {
            val stage = stage()!!
            fun row() = characters().takeLast(5)
            assertEquals(listOf(":", ";", "1", "~", "^") to ":;~^", row() to stage.keyShown)
            shoot("one")
            while (enabled(R.string.delete).isEnabled) button(R.string.delete)
            assertEquals(",.?!", stage.keyShown)
            add("~ @ \\ 1")
            assertEquals(listOf("1", "~", "@", "\\") to "~@\\", characters() to stage.keyShown)
            shoot("one_added")
            ok()
        }
        fun face(marks: Map<String, String>) = KeyCaps.nineOne(st.activity, marks).joinToString("")
        assertEquals("～@、" to "~@\\", face(mapOf("~" to "～", "\\" to "、")) to face(emptyMap()))
        dialogOf("1").apply {
            listOf("1", "~", "@").forEach { tapItem(it); button(R.string.delete) }
            add(", . ? ! 1")
            tapItem("\\")
            button(R.string.delete)
            listOf(",", ".", "?", "!", "1").forEachIndexed { i, item -> if (characters()[i] != item) drag(item, characters()[i]) }
            assertEquals(listOf(",", ".", "?", "!", "1") to ",.?!", characters() to stage()!!.keyShown)
            ok()
        }
        assertEquals(",.?!", face(emptyMap()))
    }

    // the first in the corner, as the 2 key has it
    @Test
    fun theCornerIsTheFirstAsItIsEdited() {
        prefs.set(AppPrefs.getInstance().keyboard.swipeUp, true)
        open()
        dialogOf("2").apply {
            val before = stage()!!.keyCorner
            tapItem("A")
            button(R.string.long_press_make_first)
            assertEquals("2" to "A", before to stage()!!.keyCorner)
            shoot("two_first")
            ok()
        }
    }

    // 变量 and 原样 under their items, inside the line round the selected one
    @Test
    fun whatAnItemIsMarkedStandsInsideTheSelection() {
        val marks = mapOf("\$year" to ItemMark.Variables, "^" to ItemMark.AsIs)
        open(KeyLists.Empty.plus(KeyId("t9/5"), UserList(false, listOf("5", "\$year", "^", "~"), marks = marks)).serialize())
        dialogOf("5").apply {
            tapItem("^")
            shoot("marked")
        }
    }

    private fun whole(name: String) {
        open()
        dialogOf("5").apply {
            val s = stage()!!
            // no room for it from the start: every card is folded
            if (!s.isShown) {
                var head: View = KeyboardHarness.all(window!!.decorView).filterIsInstance<TextView>().first { it.text.toString() == st.s(R.string.long_press_card) }
                while (!head.hasOnClickListeners()) head = head.parent as View
                head.performClick()
                ShadowLooper.idleMainLooper(1, java.util.concurrent.TimeUnit.SECONDS)
                st.idle()
            }
            s.spoken().indices.forEach { i -> s.boxOf(i)!!.let { assertTrue("$it in ${s.width}", it.left >= 0 && it.right <= s.width && it.top >= 0) } }
            val places = buttons().map { it.at() }
            tapItem("K")
            // the longest line of all, in whatever it takes
            drag("K", "#")
            val line = KeyboardHarness.all(window!!.decorView).filterIsInstance<TextView>().first { it.text.toString() == st.s(R.string.long_press_rows_apart) }
            assertEquals(0, (0 until line.layout.lineCount).sumOf(line.layout::getEllipsisCount))
            assertEquals("no button moves", places, buttons().map { it.at() })
            shoot(name)
        }
    }

    @Test
    @Config(fontScale = 1.5f)
    fun inLargeText() = whole("five_font15")

    @Test
    @Config(qualifiers = "zh-rCN-w320dp-h533dp-port-240dpi", fontScale = 2f)
    fun onTheSmallestScreenInTheLargestText() = whole("five_small_font20")

    @Test
    @Config(qualifiers = "en-rUS-w320dp-h533dp-port-night-240dpi")
    fun inEnglishAtNight() = whole("five_en_night")
}
