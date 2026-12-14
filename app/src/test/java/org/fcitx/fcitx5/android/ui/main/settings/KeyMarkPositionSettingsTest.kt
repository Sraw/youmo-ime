/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.DialogInterface
import androidx.appcompat.app.AlertDialog
import android.view.View
import android.widget.CheckBox
import android.widget.RadioButton
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.swipeWays
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.behavior.SwipeMarkPlacesFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.SwipePlacesView
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog

/** 滑动方向's four in one dialog; 滑动图标位置's page: a place another way on has greyed and saying which; the marks where placed. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class KeyMarkPositionSettingsTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @After
    fun close() = st.close()

    // what the dialogs pick put back after
    @Before
    fun defaults() {
        prefs.set(keyboard.swipeUpPosition, KeyMarkPosition.TopRight)
        prefs.set(keyboard.swipeDownPosition, KeyMarkPosition.TopLeft)
    }

    private val keyboard get() = AppPrefs.getInstance().keyboard

    private fun views(root: View) = KeyboardHarness.all(root)

    private fun waysDialog(): AlertDialog {
        st.open(SettingsRoute.Keys)
        st.pref(R.string.swipe_ways).performClick()
        st.idle()
        return ShadowDialog.getLatestDialog() as AlertDialog
    }

    private fun boxes(d: AlertDialog) = views(d.window!!.decorView).filterIsInstance<CheckBox>().toList()

    private fun ok(d: AlertDialog) {
        d.getButton(DialogInterface.BUTTON_POSITIVE).performClick()
        st.idle()
    }

    @Test
    @Uat("KB-66")
    fun theWaysInOneDialogStoredAtOk() {
        val d = waysDialog()
        val b = boxes(d)
        assertEquals(listOf("上滑", "下滑", "左滑", "右滑"), b.map { it.text.toString() })
        assertEquals(listOf(true, true, false, false), b.map { it.isChecked })
        assertTrue(b.all { it.isEnabled })
        b[3].performClick()
        b[1].performClick()
        // nothing stored before OK
        assertFalse(keyboard.swipeRight.getValue())
        ok(d)
        assertEquals(listOf(true, false, false, true), listOf(keyboard.swipeUp, keyboard.swipeDown, keyboard.swipeLeft, keyboard.swipeRight).map { it.getValue() })
        assertEquals("上滑、右滑", st.pref(R.string.swipe_ways).summary)
    }

    @Test
    fun cancelStoresNothingAndAllOffSaysSo() {
        prefs.setWays(up = false, down = false)
        st.open(SettingsRoute.Keys)
        assertEquals("都关着", st.pref(R.string.swipe_ways).summary)
        val d = waysDialog()
        boxes(d)[2].performClick()
        d.getButton(DialogInterface.BUTTON_NEGATIVE).performClick()
        st.idle()
        assertFalse(keyboard.swipeLeft.getValue())
    }

    @Test
    @Uat("KB-66")
    fun withGlideLeftAndRightGreyedAndKept() {
        prefs.set(keyboard.keyDrawing, KeyDrawing.Glide)
        prefs.set(keyboard.swipeLeft, true)
        val d = waysDialog()
        val b = boxes(d)
        assertEquals(listOf(true, true, false, false), b.map { it.isEnabled })
        assertTrue(st.s(R.string.swipe_sides_glide) in views(d.window!!.decorView).filterIsInstance<TextView>().map { it.text.toString() }.toList())
        b[0].performClick()
        ok(d)
        assertFalse(keyboard.swipeUp.getValue())
        // stored, not in effect
        assertTrue(keyboard.swipeLeft.getValue())
        assertFalse(swipeWays().left)
        assertEquals("下滑、左滑\n在键上划选了滑行输入时不能左右滑", st.pref(R.string.swipe_ways).summary.toString())
        prefs.set(keyboard.keyDrawing, KeyDrawing.Off)
        assertTrue(swipeWays().left)
    }

    private fun placesPage(): SwipePlacesView {
        st.open(SettingsRoute.Keys)
        st.pref(R.string.swipe_mark_places).performClick()
        st.idle()
        assertTrue(st.page is SwipeMarkPlacesFragment)
        return diagram()
    }

    private fun diagram() = views(st.activity.window.decorView).filterIsInstance<SwipePlacesView>().single()

    private fun wayButtons() = views(st.activity.window.decorView).filterIsInstance<RadioButton>().toList()

    private fun SwipePlacesView.said(at: KeyMarks.At) = places.getValue(at).let { it.text.toString() to it.isEnabled }

    @Test
    @Uat("KB-66")
    fun aPlaceAnotherWayOnHasIsGreyedAndSaysWhich() {
        val v = placesPage()
        assertEquals(listOf("上滑", "下滑"), wayButtons().map { it.text.toString() })
        assertTrue(wayButtons()[0].isChecked)
        assertEquals("左上\n下滑在这里" to false, v.said(KeyMarks.At.TopLeft))
        assertEquals("右上" to true, v.said(KeyMarks.At.TopRight))
        assertTrue(v.places.getValue(KeyMarks.At.TopRight).isSelected)
        assertEquals(
            listOf("右上", "右下", "左上", "左下", "顶部", "底部", "左侧", "右侧", "不显示"),
            KeyMarkPosition.entries.map { st.s(it.stringRes) },
        )
        assertEquals(9, v.places.size)
        // the greyed one not picked, another is
        v.places.getValue(KeyMarks.At.TopLeft).performClick()
        assertEquals(KeyMarkPosition.TopRight, keyboard.swipeUpPosition.getValue())
        v.places.getValue(KeyMarks.At.Left).performClick()
        st.idle()
        assertEquals(KeyMarkPosition.Left, keyboard.swipeUpPosition.getValue())
        st.capture("SwipeMarkPlaces/up_at_left")
        wayButtons()[1].performClick()
        st.idle()
        val down = diagram()
        assertEquals("左侧\n上滑在这里" to false, down.said(KeyMarks.At.Left))
        assertEquals("右上" to true, down.said(KeyMarks.At.TopRight))
        assertTrue(down.places.getValue(KeyMarks.At.TopLeft).isSelected)
        down.places.getValue(KeyMarks.At.None).performClick()
        st.idle()
        assertEquals(KeyMarkPosition.None, keyboard.swipeDownPosition.getValue())
        // 不显示 is no one's
        assertEquals("不显示" to true, diagram().said(KeyMarks.At.None))
    }

    @Test
    fun aWayOffHoldsNoPlaceNorIsOffered() {
        prefs.set(keyboard.swipeLeft, true)
        prefs.set(keyboard.swipeRight, false)
        val v = placesPage()
        assertEquals(listOf("上滑", "下滑", "左滑"), wayButtons().map { it.text.toString() })
        assertEquals("左侧\n左滑在这里" to false, v.said(KeyMarks.At.Left))
        assertEquals("右侧" to true, v.said(KeyMarks.At.Right))
    }

    @Test
    fun allOffThePageSaysSo() {
        prefs.setWays(up = false, down = false)
        st.open(SettingsRoute.SwipeMarkPlaces)
        assertTrue(st.s(R.string.swipe_mark_places_none_on) in st.texts())
        assertTrue(views(st.activity.window.decorView).none { it is SwipePlacesView })
    }

    // the marks floating, split or one-handed: z's 撤销 and symbol, ⌫'s 清空 and 恢复, one left out where the key has no room
    private fun placedIn(mode: String, restoreFits: Boolean = true) {
        prefs.set(keyboard.swipeUpPosition, KeyMarkPosition.BottomLeft)
        prefs.set(keyboard.swipeDownPosition, KeyMarkPosition.TopRight)
        KeyboardHarness().use { h ->
            h.start()
            val z = (h.key("z") as SceneShownKey).markPlaces()
            assertEquals(mode, listOf("TR") to "BL", z.shortcuts to z.symbol)
            val backspace = (h.keyNamed("backspace") as SceneShownKey).node
            val face = backspace.shape.bounds
            fun corner(icon: String): String? = backspace.ops(false).filterIsInstance<Op.Icon>().firstOrNull { it.name == icon }?.box?.let {
                (if (it.centerY < face.centerY) "T" else "B") + (if (it.centerX < face.centerX) "L" else "R")
            }
            assertEquals(mode, "BL", corner("delete-sweep"))
            // 恢复 may be left out only where the keys are low (floating)
            if (restoreFits) assertEquals(mode, "TR", corner("restore")) else assertTrue(mode, corner("restore").let { it == null || it == "TR" })
        }
    }

    @Test
    @Uat("KB-66")
    fun placedFloating() {
        prefs.setStyle(KeyboardStyle.FLOATING)
        placedIn("悬浮", restoreFits = false)
    }

    @Test
    @Uat("KB-66")
    fun placedSplit() {
        prefs.setStyle(KeyboardStyle.SPLIT)
        placedIn("分开")
    }

    @Test
    @Uat("KB-66")
    fun placedOneHanded() {
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
        placedIn("单手")
    }
}
