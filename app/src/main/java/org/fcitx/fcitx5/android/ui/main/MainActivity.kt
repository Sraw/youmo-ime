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
import androidx.annotation.VisibleForTesting
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.graphics.drawable.DrawerArrowDrawable
import androidx.core.net.toUri
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updateLayoutParams
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.navigation.NavController
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.fragment.NavHostFragment
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.ThisDevice
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.databinding.ActivityMainBinding
import org.fcitx.fcitx5.android.engine.rs.RustGuide
import org.fcitx.fcitx5.android.engine.rs.RustGuideOpening
import org.fcitx.fcitx5.android.engine.rs.RustOpenedFile
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.Intro
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.pack.OpenedFile
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.guide.IntroPages
import org.fcitx.fcitx5.android.ui.main.settings.QuickPhraseFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.setup.SetupActivity
import org.fcitx.fcitx5.android.ui.setup.imsNow
import org.fcitx.fcitx5.android.utils.AppUtil
import org.fcitx.fcitx5.android.utils.InputMethodUtil
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import org.fcitx.fcitx5.android.utils.parcelable
import org.fcitx.fcitx5.android.utils.queryFileName
import org.fcitx.fcitx5.android.utils.toast
import splitties.views.topPadding
import timber.log.Timber
import java.io.File
import java.io.InputStream

class MainActivity : AppCompatActivity() {

    private val viewModel: MainViewModel by viewModels()

    private lateinit var navController: NavController

    // a singleTask keeps its intent: how this opening came is used once, at its resume; null where the engine did not load,
    // the guide then skipped for the settings' home (which says the engine failed)
    private var opening: RustGuideOpening? = null

    private var introRead: Job? = null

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
        // recreated: the pages are restored and the intent was acted on, but for a file still read or asked about
        val unanswered = savedInstanceState?.getString(KEY_OPENED)?.toUri()
        val entry = when {
            savedInstanceState == null -> processIntent(intent)
            unanswered != null -> openFile(unanswered)
            else -> GuidePolicy.Entry.LAUNCHER
        }
        opening = try {
            Hooks.opening(entry, savedInstanceState?.getBoolean(KEY_DECIDE))
        } catch (e: LinkageError) {
            Timber.w(e, "guide: skipped, the engine did not load")
            null
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            // a panic is uniffi's InternalException, a kotlin.Exception
            Timber.w(e, "guide: skipped, the engine failed")
            null
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (opened?.isActive == true || asked?.isShowing == true) outState.putString(KEY_OPENED, openedUri?.toString())
        opening?.let { outState.putBoolean(KEY_DECIDE, it.saved(reading = introRead?.isActive == true)) }
    }

    override fun onResume() {
        super.onResume()
        // the system's settings open this singleTask activity over the gone setup, and the launcher only brings the task back
        opening?.resumed()?.let(::showGuide)
    }

    override fun onRestart() {
        super.onRestart()
        opening?.restarted()
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        opening?.userLeft()?.let(::dropRead)
    }

    override fun onPause() {
        opening?.paused(isChangingConfigurations)?.let(::dropRead)
        super.onPause()
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION")
    override fun startActivityForResult(intent: Intent, requestCode: Int, options: Bundle?) {
        opening?.opened()
        try {
            super.startActivityForResult(intent, requestCode, options)
        } catch (e: ActivityNotFoundException) {
            opening?.notOpened()
            throw e
        }
    }

    // the intros wait for the engine only while the home page is in use: decided again after the next leave
    private fun dropRead(why: String) {
        if (introRead?.isActive != true) return
        introRead?.cancel()
        Timber.i("guide: intro read dropped, %s", why)
    }

    private fun showGuide(entry: GuidePolicy.Entry) {
        val state = AppPrefs.getInstance().internal.guideState()
        val intros = IntroPages.intros()
        fun decide(shown: List<Intro>) = RustGuide.decide(
            state,
            enabled = InputMethodUtil.isEnabled(),
            selected = InputMethodUtil.isSelected(),
            skippedThisProcess = SetupActivity.skipped,
            intros = shown,
            entry = entry,
            guide = IntroPages.guide(),
        ).also {
            val bySkip = (it as? GuidePolicy.Decision.None)?.bySkip == true
            Timber.i("guide: %s from %s%s", it, entry, if (bySkip) ", skipped this process" else "")
        }
        if (!RustGuide.mayShowIntro(state, entry, intros)) return show(decide(intros))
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
            val shown = now?.uses(AppPrefs.getInstance().keyboard.imKeyboards())?.let { uses -> intros.map { RustGuide.shownTo(it, uses) } }.orEmpty()
            // a leave or a page opened cancels it; STARTED, as an answer at once comes in onResume before the lifecycle says resumed
            if (opening?.answered(lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED), isChangingConfigurations) == true) {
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
        opening?.newIntent(processIntent(intent))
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

    private var opened: Job? = null
    private var openedUri: Uri? = null
    private var asked: AlertDialog? = null

    private fun processIntent(intent: Intent?): GuidePolicy.Entry {
        if (intent?.getBooleanExtra(EXTRA_HOME, false) == true) navController.popBackStack(SettingsRoute.Index, false)
        val action = intent?.action ?: return GuidePolicy.Entry.LAUNCHER
        when (action) {
            // a file to import: nothing else shown over its question; one not opened asks nothing, as the launcher
            Intent.ACTION_VIEW -> {
                val uri = intent.data?.takeIf { importable(this, it) } ?: return GuidePolicy.Entry.LAUNCHER
                return openFile(uri)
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
                    if ((shownPage() as? QuickPhraseFragment)?.takeRequest(route) == true) return came
                }
                // not a file's question: none to open again if this one goes with the activity
                openedUri = null
                leavePage {
                    navController.popBackStack(SettingsRoute.Index, false)
                    navController.navigateWithAnim(SettingsRoute.now(route))
                }
                return came
            }
        }
        return GuidePolicy.Entry.LAUNCHER
    }

    private fun shownPage(): Fragment? =
        supportFragmentManager.findFragmentById(R.id.nav_host_fragment)?.childFragmentManager?.primaryNavigationFragment

    /** [open] at once, or once the user drops what the page shown holds typed. */
    private fun leavePage(open: () -> Unit) {
        asked?.dismiss()
        if ((shownPage() as? HoldsTyped)?.typed != true) return open()
        asked = AlertDialog.Builder(this)
            .setMessage(R.string.quick_phrase_discard_confirm)
            .setNegativeButton(R.string.quick_phrase_keep_editing, null)
            .setPositiveButton(R.string.quick_phrase_discard) { _, _ -> open() }
            .show()
    }

    private fun openFile(uri: Uri): GuidePolicy.Entry {
        // the last one opened is the one asked about
        opened?.cancel()
        asked?.dismiss()
        openedUri = uri
        opened = lifecycleScope.launch {
            val kind = withContext(Dispatchers.IO) {
                val name = runCatching { contentResolver.queryFileName(uri) }.getOrNull()
                try {
                    Hooks.openedKind(runCatching { contentResolver.openInputStream(uri) }.getOrNull(), name)
                } catch (e: LinkageError) {
                    Timber.w(e, "opened file: the engine did not load")
                    null
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    // as the guide's
                    Timber.w(e, "opened file: the engine failed")
                    null
                }
            }
            // application/octet-stream's filter offers the app for every file of no known type: no question for those
            when (kind) {
                null -> toast(R.string.engine_unavailable_here)
                OpenedFile.OTHER -> toast(R.string.opened_file_not_importable)
                else -> askImport(uri, kind)
            }
        }
        return GuidePolicy.Entry.KEYBOARD_ROUTE
    }

    private fun askImport(uri: Uri, kind: OpenedFile) {
        // these pages ask with what the file holds
        val page = when (kind) {
            OpenedFile.BACKUP -> SettingsRoute.Backup(uri)
            OpenedFile.THEME -> SettingsRoute.OpenedLook(uri, layout = false)
            OpenedFile.LAYOUT -> SettingsRoute.OpenedLook(uri, layout = true)
            OpenedFile.SCHEME -> SettingsRoute.ShuangpinSchemes(uri)
            OpenedFile.PACK, OpenedFile.DICTIONARY, OpenedFile.OTHER -> null
        }
        if (page != null) {
            leavePage {
                navController.popBackStack(SettingsRoute.Index, false)
                navController.navigateWithAnim(page)
            }
            return
        }
        val pack = kind == OpenedFile.PACK
        asked = AlertDialog.Builder(this)
            .setTitle(if (pack) R.string.packs else R.string.pinyin_dict)
            .setMessage(if (pack) R.string.whether_import_pack else R.string.whether_import_dict)
            .setNegativeButton(android.R.string.cancel) { _, _ -> }
            .setPositiveButton(android.R.string.ok) { _, _ ->
                leavePage {
                    navController.popBackStack(SettingsRoute.Index, false)
                    if (pack) {
                        // the packs page shows its progress and results
                        PackImports.busy()?.let { toast(it) } ?: PackImports.start(this, listOf(uri))
                        navController.navigateWithAnim(SettingsRoute.Packs)
                    } else {
                        navController.navigateWithAnim(SettingsRoute.PinyinDict(uri))
                    }
                }
            }
            .show()
    }

    override fun onDestroy() {
        asked?.dismiss()
        super.onDestroy()
    }

    override fun onStop() {
        viewModel.fcitx.runIfReady {
            save()
        }
        super.onStop()
    }

    /** Tests fail the library. */
    @VisibleForTesting
    internal object Hooks {
        var opening: (GuidePolicy.Entry, Boolean?) -> RustGuideOpening = ::RustGuideOpening
        var openedKind: (InputStream?, String?) -> OpenedFile = RustOpenedFile::of
    }

    companion object {
        const val EXTRA_SETTINGS_ROUTE = "${BuildConfig.APPLICATION_ID}.EXTRA_SETTINGS_ROUTE"

        /** With [SettingsRoute.Packs]: sent from the keyboard's 需要导入文字包, which takes an unfinished guide to its pack page. */
        const val EXTRA_PACK_GATE = "${BuildConfig.APPLICATION_ID}.EXTRA_PACK_GATE"

        /** The guide done: its settings' home page. */
        const val EXTRA_HOME = "${BuildConfig.APPLICATION_ID}.EXTRA_HOME"

        private const val KEY_DECIDE = "guide_decide"
        private const val KEY_OPENED = "opened_unanswered"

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
