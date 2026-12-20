/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.app.AlertDialog
import android.content.res.Configuration
import android.os.SystemClock
import android.text.InputType
import android.view.KeyEvent
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog

/** A password field's input method switched, through a real [KotlinHost] on a scripted engine. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class PasswordInputMethodHostTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule("password-im-host")
    private val h get() = host.h

    private val pinyin = InputMethodCatalog.PINYIN
    private val english = InputMethodCatalog.ENGLISH
    private val shuangpin = InputMethodCatalog.SHUANGPIN

    private val im get() = host.fcitx.inputMethodEntryCached.uniqueName
    private val previous get() = AppPrefs.getInstance().internal.lastOtherInputMethod.getValue()
    private val globe get() = h.keys().single { it.description == h.service.getString(R.string.a11y_key_switch_language) }

    private fun enable(vararg ims: String) {
        host.up()
        h.start()
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(*ims))
            activateIme(ims.first())
        }
        host.synced()
    }

    private fun password(fieldId: Int = 7, type: Int = PASSWORD) {
        h.start(type, fieldId = fieldId)
        host.synced()
    }

    private fun ordinary() {
        h.start()
        host.synced()
    }

    private fun on(expected: String) = host.until("on $expected", { im }) { im == expected }

    private fun pressGlobe(expected: String) {
        // as after a pause
        h.after(2000)
        h.tap(globe)
        on(expected)
        host.synced()
    }

    private fun type(keys: String) {
        keys.forEach { h.tap(h.key(it.toString())) }
        host.until("$keys typed") { host.preedit == keys }
    }

    @Test
    @Uat("PR-106")
    fun theGlobeSwitchesToChineseAndBackForThatFieldAlone() {
        enable(pinyin, shuangpin, english)
        pressGlobe(shuangpin)
        assertEquals(pinyin, previous)
        password()
        assertEquals(english, im)
        // the one other fields are on, then back
        pressGlobe(shuangpin)
        pressGlobe(english)
        pressGlobe(shuangpin)
        password(fieldId = 8)
        assertEquals("the next password", english, im)
        pressGlobe(shuangpin)
        ordinary()
        assertEquals(shuangpin, im)
        assertEquals("🌐's way back is other fields'", pinyin, previous)
        password()
        assertEquals("entered anew", english, im)
        pressGlobe(shuangpin)
        pressGlobe(english)
        ordinary()
        assertEquals(shuangpin, im)
        pressGlobe(pinyin)
        assertEquals(shuangpin, previous)
    }

    @Test
    @Uat("PR-106")
    fun whatIsTypedShowsAboveTheKeysAndOnlyWhatIsPickedGoesIn() {
        enable(pinyin, english)
        password()
        pressGlobe(pinyin)
        type("ni")
        assertEquals("", h.field.text.toString())
        h.tap(h.keys().first { it.description?.startsWith("空格") == true })
        host.until("committed") { h.field.text.toString() == "你" }
        assertEquals("", host.preedit)
        assertTrue("no predictions", host.fcitx.candidatesCached.candidates.isEmpty())
    }

    @Test
    @Uat("PR-107")
    fun restartedTurnedOrMadeAnewTheFieldKeepsIt() {
        enable(pinyin, english)
        password()
        pressGlobe(pinyin)
        h.restart()
        host.synced()
        assertEquals("restarted", pinyin, im)
        h.turn()
        host.synced()
        assertEquals("turned", pinyin, im)
        h.hide()
        h.service.onStartInputView(h.service.startedField!!, false)
        host.synced()
        assertEquals("hidden and shown", pinyin, im)
        h.service.onConfigurationChanged(
            Configuration(h.service.resources.configuration).apply { uiMode = uiMode xor Configuration.UI_MODE_NIGHT_MASK },
        )
        h.recreate()
        host.synced()
        assertEquals("the app's screen made anew", pinyin, im)
        // past the change, the same field once more is entered anew
        h.after(3000)
        h.recreate()
        host.synced()
        assertEquals(english, im)
    }

    @Test
    @Uat("PR-107")
    fun aChangeToldAgainOnceTheFieldIsFinishedKeepsItAndTheCode() {
        enable(pinyin, english)
        password()
        pressGlobe(pinyin)
        type("ni")
        fun resizedTo(qualifiers: String) {
            RuntimeEnvironment.setQualifiers(qualifiers)
            h.service.onConfigurationChanged(Configuration(h.service.resources.configuration))
            h.idle()
        }
        resizedTo("+w851dp-h393dp-land")
        h.finish()
        resizedTo("+w800dp")
        password()
        assertEquals(pinyin, im)
        assertEquals("ni", host.preedit)
        assertEquals("", h.field.text.toString())
    }

    @Test
    @Uat("PR-109")
    fun emptiedByItsAppForAnotherTryItKeepsIt() {
        enable(pinyin, english)
        password(fieldId = android.R.id.edit)
        pressGlobe(pinyin)
        type("ni")
        h.tap(h.keys().first { it.description?.startsWith("空格") == true })
        host.until("committed") { h.field.text.toString() == "你" }
        h.field.setText("")
        h.restart()
        host.synced()
        assertEquals(pinyin, im)
        type("ni")
        assertEquals("", h.field.text.toString())
    }

    @Test
    @Uat("PR-106")
    fun withoutEnglishEnabledItIsSwitchedBackToAllTheSame() {
        enable(pinyin)
        password()
        assertEquals(english, im)
        pressGlobe(pinyin)
        pressGlobe(english)
        ordinary()
        assertEquals(pinyin, im)
        assertEquals(listOf(pinyin), host.fcitx.enabledImeCached.map { it.uniqueName })
    }

    @Test
    @Uat("PR-106")
    fun theMenuAndThePickerOfferThemToo() {
        prefs.set(AppPrefs.getInstance().internal.keySwipes, SwipeSlots.Default.with("full/q", up = true, SwipeSlot.Command(KeyCommand.ChooseInputMethod)).serialize())
        enable(pinyin, shuangpin)
        password()
        val q = h.key("q")
        val finger = h.finger(q, h.at(q))
        for (i in 1..6) finger.move(h.at(q, dy = -10f * i, ms = 16))
        fun name(im: String) = InputMethodNames.of(h.service, im, "")
        assertEquals(listOf(name(pinyin), name(shuangpin), name(english)), h.popupChoices().map { it.text }.take(3))
        assertEquals(name(pinyin), h.popupChoices().single { it.focused }.text)
        finger.up(h.at(q, dy = -60f))
        on(pinyin)
        h.longPress(globe)
        fun picker() = ShadowDialog.getShownDialogs().filterIsInstance<AlertDialog>().firstOrNull { it.isShowing }
        fun rows() = picker()?.window?.decorView?.let { d -> KeyboardHarness.all(d).filterIsInstance<TextView>().toList() }.orEmpty()
        host.until("the picker shown") { rows().any { it.text.toString() == name(english) } }
        rows().first { it.text.toString() == name(shuangpin) }.let { row ->
            generateSequence<View>(row) { it.parent as? View }.first { it.isClickable }.performClick()
        }
        on(shuangpin)
        ordinary()
        assertEquals(pinyin, im)
    }

    @Test
    @Uat("HK-24")
    fun aHardwareKeyboardsCtrlSpaceGoesBetweenEnglishAndTheOneOtherFieldsAreOn() {
        enable(pinyin, shuangpin, english)
        pressGlobe(shuangpin)
        password()
        ctrlSpace()
        on(shuangpin)
        ctrlSpace()
        on(english)
        ordinary()
        assertEquals(shuangpin, im)
        ctrlSpace()
        on(english)
        ctrlSpace()
        on(shuangpin)
    }

    @Test
    @Uat("PR-04")
    fun aPinStaysOnEnglish() {
        enable(pinyin, english)
        password(type = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD)
        assertEquals(english, im)
        ctrlSpace()
        assertEquals(english, im)
    }

    private fun ctrlSpace() {
        fun key(action: Int) = SystemClock.uptimeMillis().let { KeyEvent(it, it, action, KeyEvent.KEYCODE_SPACE, 0, KeyEvent.META_CTRL_ON) }
        h.service.onKeyDown(KeyEvent.KEYCODE_SPACE, key(KeyEvent.ACTION_DOWN))
        h.service.onKeyUp(KeyEvent.KEYCODE_SPACE, key(KeyEvent.ACTION_UP))
        host.synced()
    }

    private companion object {
        const val PASSWORD = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
    }
}
