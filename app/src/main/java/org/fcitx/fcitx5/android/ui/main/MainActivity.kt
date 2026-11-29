/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.ViewGroup
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.graphics.drawable.DrawerArrowDrawable
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updateLayoutParams
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.navigation.NavController
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.fragment.NavHostFragment
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.ThisDevice
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.databinding.ActivityMainBinding
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.Intro
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.ui.guide.IntroPages.imsNow
import org.fcitx.fcitx5.android.ui.main.settings.QuickPhraseFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.setup.SetupActivity
import org.fcitx.fcitx5.android.utils.AppUtil
import org.fcitx.fcitx5.android.utils.InputMethodUtil
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import org.fcitx.fcitx5.android.utils.parcelable
import splitties.views.topPadding
import timber.log.Timber
import java.io.File

class MainActivity : AppCompatActivity() {

    private val viewModel: MainViewModel by viewModels()

    private lateinit var navController: NavController

    // how this opening came, read once: the next resume is the launcher's (a singleTask keeps its intent)
    private var entry = GuidePolicy.Entry.LAUNCHER

    private var introRead: Job? = null

    // decided at an opening and at a return after the user left the app; not back from a picker, a permission's dialog
    // or the system's settings a page here opened, which would put the guide over that page
    private var decideAtResume = true
    private var away = false
    private var opening = false

    override fun onCreate(savedInstanceState: Bundle?) {
        // after an update the settings are often the first to ask, and would probe and try on the main thread
        ThisDevice.warm()
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val binding = ActivityMainBinding.inflate(layoutInflater)
        ViewCompat.setOnApplyWindowInsetsListener(binding.root) { _, windowInsets ->
            val statusBars = windowInsets.getInsets(WindowInsetsCompat.Type.statusBars())
            val navBars = windowInsets.getInsets(WindowInsetsCompat.Type.navigationBars())
            binding.root.updateLayoutParams<ViewGroup.MarginLayoutParams> {
                leftMargin = navBars.left
                rightMargin = navBars.right
            }
            binding.toolbar.topPadding = statusBars.top
            windowInsets
        }
        setContentView(binding.root)
        setSupportActionBar(binding.toolbar)
        navController = binding.navHostFragment.getFragment<NavHostFragment>().navController
        intent.dropDeepLinks()
        navController.graph = SettingsRoute.createGraph(navController)
        viewModel.toolbarTitle.observe(this) {
            supportActionBar!!.title = it
        }
        navController.addOnDestinationChangedListener { _, dest, _ ->
            dest.label?.let { viewModel.setToolbarTitle(it.toString()) }
            if (!dest.hasRoute<SettingsRoute.Index>()) dropRead("page opened")
            // no up arrow at the top level (system back still leaves)
            supportActionBar?.setDisplayHomeAsUpEnabled(!dest.hasRoute<SettingsRoute.Index>())
        }
        // recreated: the pages are restored and the intent was acted on
        if (savedInstanceState == null) entry = processIntent(intent)
        // a rotation keeps the page in use; a read the home page was waiting for is asked again
        decideAtResume = savedInstanceState?.getBoolean(KEY_DECIDE) ?: true
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(KEY_DECIDE, decideAtResume || away || introRead?.isActive == true)
    }

    override fun onResume() {
        super.onResume()
        opening = false
        // a leave that ended without a stop (a translucent page, a permission's dialog) was no leave
        away = false
        // the system's settings open this singleTask activity over the gone setup, and the launcher only brings the task back
        if (decideAtResume) showGuide()
        decideAtResume = false
    }

    override fun onRestart() {
        super.onRestart()
        if (away) decideAtResume = true
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        // also said for a page this one opens
        if (!opening) away = true
        dropRead(if (opening) "page opened" else "left")
    }

    override fun onPause() {
        // a rotation's read is asked again by the new one
        if (!isChangingConfigurations) dropRead("not resumed")
        super.onPause()
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION")
    override fun startActivityForResult(intent: Intent, requestCode: Int, options: Bundle?) {
        opening = true
        try {
            super.startActivityForResult(intent, requestCode, options)
        } catch (e: ActivityNotFoundException) {
            opening = false
            throw e
        }
    }

    // the intros wait for the engine only while the home page is in use: decided again after the next leave
    private fun dropRead(why: String) {
        if (introRead?.isActive != true) return
        introRead?.cancel()
        Timber.i("guide: intro read dropped, %s", why)
    }

    private fun showGuide() {
        val entry = entry.also { entry = GuidePolicy.Entry.LAUNCHER }
        val state = AppPrefs.getInstance().internal.guideState()
        val intros = IntroPages.intros()
        fun policy(shown: List<Intro>, skipped: Boolean) = GuidePolicy.decide(
            state, InputMethodUtil.isEnabled(), InputMethodUtil.isSelected(), skipped, shown, entry, IntroPages.guide(),
        )
        fun decide(shown: List<Intro>) = policy(shown, SetupActivity.skipped).also {
            val bySkip = it is GuidePolicy.Decision.None && SetupActivity.skipped && policy(shown, false) !is GuidePolicy.Decision.None
            Timber.i("guide: %s from %s%s", it, entry, if (bySkip) ", skipped this process" else "")
        }
        if (!GuidePolicy.mayShowIntro(state, entry, intros)) return show(decide(intros))
        if (introRead?.isActive == true) return
        introRead = lifecycleScope.launch {
            val now = try {
                viewModel.fcitx.runOnReady { imsNow() }
            } catch (e: CancellationException) {
                throw e
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "intro: input methods not read")
                null
            }
            // the intros are for the input methods in use: unread, none this time (nor marked seen)
            val shown = now?.uses(AppPrefs.getInstance().keyboard.imKeyboards())?.let { uses -> intros.map { it.shownTo(uses) } }.orEmpty()
            // a leave or a page opened cancels it; STARTED, as an answer at once comes in onResume before the lifecycle says resumed
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED) && !isChangingConfigurations && !opening) {
                show(decide(shown))
            } else {
                Timber.i("guide: intro read dropped, not resumed")
            }
        }
    }

    private fun show(decision: GuidePolicy.Decision) {
        val seen = AppPrefs.getInstance().internal.introSeen
        when (decision) {
            is GuidePolicy.Decision.Full -> startActivity(SetupActivity.guide(this, decision.startAt))
            is GuidePolicy.Decision.Intro -> startActivity(SetupActivity.intro(this, decision))
            is GuidePolicy.Decision.SystemOnly -> {
                decision.seen?.let(seen::setValue)
                startActivity(SetupActivity.system(this))
            }
            is GuidePolicy.Decision.None -> decision.seen?.let(seen::setValue)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        entry = processIntent(intent)
        decideAtResume = true
    }

    override fun onSupportNavigateUp(): Boolean {
        // prevent navigate up when child fragment has enabled `OnBackPressedCallback`
        if (onBackPressedDispatcher.hasEnabledCallbacks()) {
            onBackPressedDispatcher.onBackPressed()
            return true
        }
        // "minimize" the activity if we can't go back
        return navController.navigateUp() || super.onSupportNavigateUp() || moveTaskToBack(false)
    }

    private fun processIntent(intent: Intent?): GuidePolicy.Entry {
        if (intent?.getBooleanExtra(EXTRA_HOME, false) == true) navController.popBackStack(SettingsRoute.Index, false)
        val action = intent?.action ?: return GuidePolicy.Entry.LAUNCHER
        when (action) {
            // a dictionary to import: nothing else shown over its question
            Intent.ACTION_VIEW -> {
                intent.data?.takeIf { importable(this, it) }?.let {
                    AlertDialog.Builder(this)
                        .setTitle(R.string.pinyin_dict)
                        .setMessage(R.string.whether_import_dict)
                        .setNegativeButton(android.R.string.cancel) { _, _ -> }
                        .setPositiveButton(android.R.string.ok) { _, _ ->
                            navController.popBackStack(SettingsRoute.Index, false)
                            navController.navigateWithAnim(SettingsRoute.PinyinDict(it))
                        }
                        .show()
                }
                return GuidePolicy.Entry.KEYBOARD_ROUTE
            }
            Intent.ACTION_RUN -> {
                val route = try {
                    intent.parcelable<SettingsRoute>(EXTRA_SETTINGS_ROUTE)
                } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
                    // exported: another app's parcel need not read
                    Timber.w(e, "Unreadable settings route")
                    null
                }
                if (route == null) return GuidePolicy.Entry.LAUNCHER
                // any app can send this: only the pages the keyboard itself opens
                if (!AppUtil.isLaunchRoute(route)) {
                    Timber.w("Settings route not opened from outside: ${route::class.simpleName}")
                    return GuidePolicy.Entry.LAUNCHER
                }
                val came = if (route == SettingsRoute.Packs && intent.getBooleanExtra(EXTRA_PACK_GATE, false)) {
                    GuidePolicy.Entry.PACK_GATE
                } else {
                    GuidePolicy.Entry.KEYBOARD_ROUTE
                }
                if (route is SettingsRoute.QuickPhrase) {
                    // the keyboard refuses a longer one before sending; another app's is refused here
                    if (route.content.length > QuickPhraseBook.MAX_CONTENT) return came
                    // quick input's page with its editor changed: it asks before that is dropped
                    val page = supportFragmentManager.findFragmentById(R.id.nav_host_fragment)?.childFragmentManager?.primaryNavigationFragment
                    if ((page as? QuickPhraseFragment)?.takeRequest(route) == true) return came
                }
                navController.popBackStack(SettingsRoute.Index, false)
                navController.navigateWithAnim(SettingsRoute.now(route))
                return came
            }
        }
        return GuidePolicy.Entry.LAUNCHER
    }

    override fun onStop() {
        viewModel.fcitx.runIfReady {
            save()
        }
        super.onStop()
    }

    companion object {
        const val EXTRA_SETTINGS_ROUTE = "${BuildConfig.APPLICATION_ID}.EXTRA_SETTINGS_ROUTE"

        /** With [SettingsRoute.Packs]: sent from the keyboard's 需要导入文字包, which takes an unfinished guide to its pack page. */
        const val EXTRA_PACK_GATE = "${BuildConfig.APPLICATION_ID}.EXTRA_PACK_GATE"

        /** The guide done: its settings' home page. */
        const val EXTRA_HOME = "${BuildConfig.APPLICATION_ID}.EXTRA_HOME"

        private const val KEY_DECIDE = "guide_decide"

        /**
         * `content://`, or `file://` outside this app's own directories: read with the app's rights, such a path would import
         * its private files (say, the pre-restore learning backup).
         */
        internal fun importable(ctx: Context, uri: Uri): Boolean = when (uri.scheme) {
            ContentResolver.SCHEME_CONTENT -> true
            ContentResolver.SCHEME_FILE -> {
                val path = uri.path?.let { runCatching { File(it).canonicalFile }.getOrNull() }
                val own = listOfNotNull(
                    ctx.dataDir, ctx.createDeviceProtectedStorageContext().dataDir,
                    ctx.getExternalFilesDir(null)?.parentFile, ctx.externalCacheDir?.parentFile,
                ).map { it.canonicalFile }
                path != null && own.none { path.startsWith(it) }
            }
            else -> false
        }.also { if (!it) Timber.w("Not opened: ${uri.scheme} ${uri.path}") }
    }

}

/** Drops the deep links Navigation would open: this activity is exported and the app sends none. */
// the keys are Navigation's own (restricted), the only way to drop them before the NavController reads them
@SuppressLint("RestrictedApi")
internal fun Intent.dropDeepLinks() {
    try {
        removeExtra(NavController.KEY_DEEP_LINK_IDS)
        removeExtra(NavController.KEY_DEEP_LINK_ARGS)
        removeExtra(NavController.KEY_DEEP_LINK_EXTRAS)
    } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
        // unreadable extras would crash Navigation as well; the app's own always read
        Timber.w(e, "Dropped unreadable intent extras")
        replaceExtras(null as Bundle?)
    }
}
