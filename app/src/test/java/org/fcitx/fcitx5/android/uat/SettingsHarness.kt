/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Looper
import android.view.View
import android.widget.TextView
import androidx.fragment.app.Fragment
import androidx.fragment.app.FragmentManager
import androidx.navigation.fragment.NavHostFragment
import androidx.preference.Preference
import androidx.preference.PreferenceFragmentCompat
import androidx.preference.PreferenceGroup
import androidx.viewpager2.widget.ViewPager2
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.captureRoboImage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.comparesScreenshots
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.FakeHostConnection
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.theme.ThemeAssets
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.robolectric.Robolectric
import org.robolectric.Shadows.shadowOf
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** The settings app on a [FakeHostApi]; [close] at the end: the daemon seam is global. */
class SettingsHarness(
    val api: FakeHostApi = FakeHostApi(),
    private val intent: Intent? = null,
    private val host: HostApi = api,
) : AutoCloseable {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    // put back at close: a keyboard harness still open beside this one keeps its own
    private val before = HostDaemon.testConnection

    private val lazyController = lazy {
        HostDaemon.testConnection = { FakeHostConnection(scope, api, host) }
        Robolectric.buildActivity(MainActivity::class.java, intent).setup().also { idle() }
    }
    private val controller by lazyController

    val activity: MainActivity get() = controller.get()

    /** As a rotation or a theme change does. */
    fun recreate() {
        controller.recreate()
        idle()
    }

    fun idle() = shadowOf(Looper.getMainLooper()).idle()

    /** As Home and the launcher: the user left the app. */
    fun leaveAndReturn(meanwhile: () -> Unit = {}) {
        controller.userLeaving().pause().stop()
        idle()
        meanwhile()
        controller.restart().start().resume()
        idle()
    }

    /** A translucent one over it, as a permission's dialog. */
    fun dialogOver() {
        controller.userLeaving().pause().resume()
        idle()
    }

    /** onNewIntent, as the keyboard's 存为 does with settings open. */
    fun newIntent(intent: Intent) {
        controller.newIntent(intent)
        idle()
    }

    fun s(id: Int, vararg args: Any): String = activity.getString(id, *args)

    private val nav get() = activity.supportFragmentManager.findFragmentById(R.id.nav_host_fragment) as NavHostFragment

    fun open(route: SettingsRoute) {
        nav.navController.navigate(route)
        idle()
    }

    /** Its pages made as a swipe to it would. */
    fun tab(at: Int) {
        KeyboardHarness.all(activity.window.decorView).filterIsInstance<ViewPager2>().first().setCurrentItem(at, false)
        idle()
        activity.window.decorView.let {
            it.measure(View.MeasureSpec.makeMeasureSpec(it.width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(it.height, View.MeasureSpec.EXACTLY))
            it.layout(0, 0, it.width, it.height)
        }
        idle()
    }

    val page: Fragment get() = nav.childFragmentManager.primaryNavigationFragment!!

    private fun fragments(fm: FragmentManager): List<Fragment> = fm.fragments.flatMap { listOf(it) + fragments(it.childFragmentManager) }

    fun preferences(): List<Preference> = (listOf(page) + fragments(page.childFragmentManager))
        .filterIsInstance<PreferenceFragmentCompat>()
        .flatMap { f -> f.preferenceScreen?.let(::preferences).orEmpty() }

    private fun preferences(group: PreferenceGroup): List<Preference> =
        (0 until group.preferenceCount).map(group::getPreference).filter { it.isVisible }.flatMap { p ->
            listOf(p) + ((p as? PreferenceGroup)?.let(::preferences) ?: emptyList())
        }

    fun titles() = preferences().map { it.title.toString() }

    fun pref(title: String): Preference = preferences().firstOrNull { it.title.toString() == title }
        ?: error("no $title in ${titles()}")

    fun pref(title: Int) = pref(s(title))

    /** A text view's, and those of each key cap the engine draws (SceneKeyCell). */
    fun texts(): List<String> = KeyboardHarness.all(activity.window.decorView)
        .filter { it.visibility == View.VISIBLE && it.isShown }
        .flatMap { v ->
            when (v) {
                is TextView -> sequenceOf(v.text.toString())
                is SceneKeyCell -> v.keyNode?.ops(false).orEmpty().filterIsInstance<Op.Text>().map { it.text }.asSequence()
                else -> emptySequence()
            }
        }.toList()

    fun capture(path: String) {
        // theme thumbnails decode on ThemeAssets' one thread, which an earlier test's decodes may still hold: waited for, and
        // what they post drawn, else a busy run shoots the cards bare
        repeat(2) {
            val drained = CountDownLatch(1)
            ThemeAssets.runner { drained.countDown() }
            check(drained.await(DRAIN_SECONDS, TimeUnit.SECONDS)) { "ThemeAssets still busy" }
            idle()
        }
        val root = activity.window.decorView
        // a check box or switch just set animates to its state on frames the paused looper never draws: drawn mid-way
        root.jumpDrawablesToCurrentState()
        if (!comparesScreenshots) {
            root.draw(Canvas(Bitmap.createBitmap(root.width.coerceAtLeast(1), root.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)))
            return
        }
        root.captureRoboImage(
            "src/test/screenshots/$path.png",
            RoborazziOptions(recordOptions = RoborazziOptions.RecordOptions(resizeScale = 0.5)),
        )
    }

    override fun close() {
        // the activity destroyed, its views off the window: else its RecyclerViews stay in GapWorker's list, a ThreadLocal
        // of the main thread that lives the whole test JVM, holding every view that ever asked to be drawn
        // the fake connection given back even when the activity's teardown throws: else every later test of the fork has it
        try {
            if (lazyController.isInitialized()) {
                controller.close()
                idle()
            }
        } finally {
            HostDaemon.testConnection = before
            scope.cancel()
        }
    }

    private companion object {
        const val DRAIN_SECONDS = 30L
    }
}
