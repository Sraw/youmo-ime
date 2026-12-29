/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Looper
import android.view.View
import android.view.inputmethod.InputMethodInfo
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.CheckBox
import android.widget.RadioButton
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import androidx.viewpager2.widget.ViewPager2
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.FakeHostConnection
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.HostCached
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.utils.InputMethodUtil
import org.junit.After
import org.junit.Before
import org.robolectric.Robolectric
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import java.time.Duration

/** The fake engine, the prefs and the page helpers that SetupActivityTest and MainActivityGuideTest share. */
abstract class SetupActivityFixture {

    protected val context = ApplicationProvider.getApplicationContext<Context>()
    protected val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    protected val api = FakeHostApi()

    /** A host that answers the read and then, set, no more. */
    protected var unreached = false

    /** Set, the host answers once it completes. */
    protected var held: CompletableDeferred<Unit>? = null

    /** How many times the engine was asked, answered or not. */
    protected var asked = 0

    protected val connection = object : HostConnection {
        private val fake = FakeHostConnection(scope, api)
        override val lifecycleScope get() = fake.lifecycleScope
        override fun <T> cached(read: HostCached.() -> T): T = fake.cached(read)
        override fun <T> runImmediately(block: suspend HostApi.() -> T): T = fake.runImmediately(block)
        override suspend fun <T> runOnReady(block: suspend HostApi.() -> T): T {
            asked++
            check(!unreached) { "host gone" }
            held?.await()
            return fake.runOnReady(block)
        }
        override fun runIfReady(block: suspend HostApi.() -> Unit) = fake.runIfReady(block)
    }

    protected val internal get() = AppPrefs.getInstance().internal
    protected val pinyinKeyboard get() = AppPrefs.getInstance().keyboard.pinyinKeyboard
    protected val before = HostDaemon.testConnection
    private val shownTo = SetupActivity.shownTo
    protected val controllers = mutableListOf<ActivityController<SetupActivity>>()

    protected fun entry(name: String) = InputMethodEntry(name, name, "", name, "zh_CN")

    @Before
    fun setUp() {
        api.availableIme = (ALL_LISTED + InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        api.enabledIme = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.ENGLISH).map(::entry).toTypedArray()
        HostDaemon.testConnection = { connection }
        GuideModel.configWritable = { true }
        SetupActivity.skipped = false
        pinyinKeyboard.setValue(PinyinKeyboard.Full)
        internal.guidePending.setValue(true)
        internal.introSeen.setValue(IntroPages.newest)
        internal.introNever.setValue(false)
        internal.guideStep.setValue("")
    }

    // the flag and the seams are the process's: a later test must not find them set
    @After
    fun tearDown() {
        controllers.forEach { runCatching { it.pause().stop().destroy() } }
        HostDaemon.testConnection = before
        GuideModel.configWritable = { true }
        SetupActivity.skipped = false
        SetupActivity.shownTo = shownTo
        held = null
        pinyinKeyboard.setValue(PinyinKeyboard.Full)
        internal.guidePending.setValue(false)
        internal.introSeen.setValue(IntroPages.newest)
        internal.introNever.setValue(false)
        internal.guideStep.setValue("")
        enable(false)
        PackImports.seen()
        scope.cancel()
    }

    protected fun idle() = shadowOf(Looper.getMainLooper()).idle()

    protected fun launch(intent: Intent, saved: Bundle? = null): ActivityController<SetupActivity> {
        val c = Robolectric.buildActivity(SetupActivity::class.java, intent)
        if (saved == null) c.setup() else c.setup(saved)
        controllers += c
        settle(c.get())
        return c
    }

    // the pager makes its pages as a drawn frame would
    protected fun settle(activity: SetupActivity) {
        idle()
        activity.window.decorView.let {
            it.measure(View.MeasureSpec.makeMeasureSpec(WIDTH, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(HEIGHT, View.MeasureSpec.EXACTLY))
            it.layout(0, 0, WIDTH, HEIGHT)
        }
        idle()
    }

    /** Waited for, as a write first asks the storage off the main thread. */
    protected fun until(activity: SetupActivity, what: String, done: () -> Boolean) {
        repeat(WAITS) {
            settle(activity)
            if (done()) return
            Thread.sleep(WAIT_MS)
        }
        error("never $what")
    }

    /** As [until], with no page: each turn also moves the clock on by [step]. */
    protected fun waitFor(what: String, step: Duration = Duration.ZERO, done: () -> Boolean) {
        repeat(WAITS) {
            shadowOf(Looper.getMainLooper()).idleFor(step)
            if (done()) return
            Thread.sleep(WAIT_MS)
        }
        error("never $what")
    }

    protected fun SetupActivity.pager() = findViewById<ViewPager2>(R.id.viewpager)
    protected fun SetupActivity.at() = pages[pager().currentItem]

    protected fun SetupActivity.go(id: String) {
        pager().setCurrentItem(pages.indexOf(id), false)
        settle(this)
    }

    protected fun SetupActivity.click(id: Int) {
        findViewById<Button>(id).performClick()
        settle(this)
    }

    protected fun SetupActivity.views(): List<View> = KeyboardHarness.all(window.decorView).filter { it.isShown }.toList()

    protected fun SetupActivity.box(im: String): CheckBox =
        views().filterIsInstance<CheckBox>().first { it.text.startsWith(InputMethodNames.of(this, im, im)) }

    protected fun SetupActivity.radio(text: String): RadioButton = views().filterIsInstance<RadioButton>().first { it.text == text }

    protected fun SetupActivity.shows(text: String) = views().filterIsInstance<TextView>().any { it.text.toString() == text }

    protected fun guide(start: String = GuidePolicy.WELCOME) = launch(SetupActivity.guide(context, start))

    protected fun onIms(): SetupActivity = guide().get().apply {
        go(GuidePolicy.IMS)
        until(this, "read") { views().any { it is CheckBox } }
    }

    protected fun enable(on: Boolean) {
        val ours = InputMethodInfo(context.packageName, InputMethodUtil.serviceName, "幽默输入法", null)
        shadowOf(context.getSystemService(InputMethodManager::class.java)).setEnabledInputMethodInfoList(if (on) listOf(ours) else emptyList())
    }

    protected fun writes() = api.calls.filter { it.startsWith("setEnabledIme") || it.startsWith("setImOptions") }

    protected fun slowHost(gate: CompletableDeferred<Unit>) = object : HostApi by api {
        override suspend fun enabledIme() = gate.await().let { api.enabledIme() }
    }

    protected fun upgraded() {
        internal.guidePending.setValue(false)
        internal.introSeen.setValue("")
    }

    protected fun SettingsHarness.started() = shadowOf(activity).nextStartedActivity?.component?.className

    protected companion object {
        const val SLOW_S = 11L
        val ALL_LISTED = listOf(
            InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.WUBI,
        )
        const val WIDTH = 1080
        const val HEIGHT = 2400
        const val WAITS = 200
        const val WAIT_MS = 10L
    }
}
