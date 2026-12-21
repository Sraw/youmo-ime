/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.format.Formatter
import android.view.View
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.preference.Preference
import androidx.preference.PreferenceScreen
import com.google.android.play.core.assetpacks.AssetPackException
import com.google.android.play.core.assetpacks.AssetPackManager
import com.google.android.play.core.assetpacks.AssetPackManagerFactory
import com.google.android.play.core.assetpacks.AssetPackState
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.pack.BundledPack
import org.fcitx.fcitx5.android.pack.BundledPack.Standing
import org.fcitx.fcitx5.android.pack.BundledPackFlow
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Action
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Came
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Delivery
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Problem
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Shown
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.setup.SetupActivity
import org.fcitx.fcitx5.android.utils.openUrl
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber
import java.io.File
import java.lang.ref.WeakReference
import java.util.Date
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

/**
 * The text pack Play downloads after the install (the fast-follow asset pack `textpack`): imported through [PackStore.import],
 * then removed, so one copy stays. [BundledPackFlow] decides; this wires it to Play, the gate's text and the app's activities.
 */
object PlayTextPack {

    private const val PACK = "textpack"
    private const val ASSET = "youmo-text.youmopack"
    private const val VOICE_PACKS_URL = "https://github.com/Sraw/youmo-ime/blob/main/docs/voice-packs.md"
    private const val CONFIRM_KEY = "play-text-pack-confirm"
    private const val PREFS = "play_text_pack"
    private const val PREF_VERSION = "version"
    private const val PREF_INSTALL = "install"
    private const val PREF_FETCHED = "fetched"
    private const val PREF_REFUSALS = "refusals"
    private const val PREF_DECLINED = "declined"
    private const val PREF_NO_ROOM = "no_room"
    private const val PREF_LAST = "last_delivery"
    private const val TIDY_TRIES = 10
    private const val TIDY_WAIT_MS = 30_000L
    private const val HOST_WAIT_MS = 1_000L

    /** What the gate shows, with the download's size (0: not known). */
    val state = MutableStateFlow<Pair<Shown, Long>>(Shown.Idle to 0L)

    private val flow = BundledPackFlow()
    private val main = Handler(Looper.getMainLooper())
    private val importing = Any()
    private val keeping = Any()
    private val sizeAsked = AtomicBoolean(false)

    private lateinit var app: Application
    private lateinit var manager: AssetPackManager

    // set on the main thread: the activities' resumes count from then on
    private val ready = MutableStateFlow(false)

    // of a download Play stopped midway, asked when the room was short
    @Volatile
    private var done = 0L

    // the resumed activity, for Play's dialog
    @Volatile
    private var front: WeakReference<ComponentActivity>? = null

    // for Play's dialog, registered as each page is made: one made anew under the dialog (a rotation) hears the answer
    private val launchers = HashMap<Activity, ActivityResultLauncher<IntentSenderRequest>>()

    // an answer that came before the start was done, a process killed behind the dialog
    private var answer: Boolean? = null

    // the gate's intent already counted: Play's dialog closing resumes the same activity with it
    private var gateIntent: WeakReference<Intent>? = null

    /** At once: the gate and the packs page are the Play build's before [start] has run. */
    fun hook() {
        PlayHooks.gate = ::bindGate
        PlayHooks.packsPage = ::addRows
    }

    fun watch(app: Application) = app.registerActivityLifecycleCallbacks(Resumed)

    /** On a thread of its own, the app created and the user unlocked (Play's files are in credential storage). */
    fun start(app: Application) {
        this.app = app
        manager = AssetPackManagerFactory.getInstance(app)
        manager.registerListener(::onUpdate)
        val copy = copy()
        // kept across processes: only the very first download is the app's own
        val prefs = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val memory = BundledPackFlow.Memory.of(
            prefs.getInt(PREF_VERSION, 0), BuildConfig.VERSION_CODE, prefs.getLong(PREF_INSTALL, 0), installedAt(),
            BundledPackFlow.Memory(
                prefs.getBoolean(PREF_FETCHED, false), prefs.getInt(PREF_REFUSALS, 0), prefs.getBoolean(PREF_DECLINED, false), prefs.getBoolean(PREF_NO_ROOM, false),
            ),
        )
        // in the exported log: whether an update of the app brought the unchanged pack again
        Timber.i(
            "text pack: app %d ships v%d, %s there; Play's copy: %d bytes; last delivery: %s", BuildConfig.VERSION_CODE, BuildConfig.PACK_TEXT_VERSION,
            installed()?.let { "v${it.version}" } ?: "none", copy?.length() ?: 0, prefs.getString(PREF_LAST, null) ?: "none",
        )
        // what an import cut short left takes the room this start's import needs
        PlayHooks.shelf?.let { PackStore.tidyAtStart(it) }
        act { started(standing(), copy != null, memory) }
        main.post {
            ready.value = true
            answer?.let(::answered)
            front?.get()?.let(::resumed)
        }
    }

    private fun installedAt() = app.packageManager.getPackageInfo(app.packageName, 0).firstInstallTime

    private fun standing() = BundledPack.standing(PackStore.status(PackKind.TEXT), BuildConfig.PACK_TEXT_VERSION)

    private fun installed() = (PackStore.status(PackKind.TEXT) as? PackStatus.Ready)?.manifest

    private fun copy(): File? = manager.getPackLocation(PACK)?.let { File(it.assetsPath(), ASSET) }

    private fun roomShort(): Long =
        BundledPack.roomShort(BuildConfig.PACK_TEXT_BYTES, copy() != null, done, app.createDeviceProtectedStorageContext().filesDir.usableSpace)

    private fun act(step: BundledPackFlow.() -> Action) {
        var remembered = false
        var sizeWanted = false
        val action = synchronized(flow) {
            val before = flow.memory
            flow.step().also {
                state.value = flow.shown to flow.size
                remembered = flow.memory != before
                val s = flow.shown
                sizeWanted = flow.size == 0L && s is Shown.Failed && s.problem != Problem.BROKEN && s.problem != Problem.NO_SPACE
            }
        }
        // committed before the removal that follows: a process killed between the two must not find no copy and no memory
        if (remembered) keepMemory()
        // the gate offers the download again with its size; asked once, as Play's answer comes back through here
        if (sizeWanted && sizeAsked.compareAndSet(false, true)) packSize { }
        when (action) {
            Action.NOTHING -> Unit
            Action.IMPORT -> thread(name = "text-pack-import") {
                importDownloaded()
                tidy()
            }
            Action.FETCH -> fetch()
            Action.FETCH_TOLD -> main.post(::fetchTold)
            Action.FETCH_ANYWAY -> main.post(::tellAndFetch)
            Action.REMOVE -> remove()
            // fetched after the removal: a fetch while Play still has the copy answers COMPLETED with it
            Action.REFETCH -> manager.removePack(PACK).addOnCompleteListener {
                act {
                    removed()
                    Action.NOTHING
                }
                fetchTold()
            }
            Action.CONFIRM -> main.post(::confirm)
            Action.SAY_NO_ROOM -> main.post { app.toast(describe(app, Shown.Failed(Problem.NO_SPACE), 0)) }
            Action.SHOW_PROGRESS -> main.post {
                (state.value.first as? Shown.Downloading)?.percent?.let { app.toast(app.getString(R.string.play_pack_downloading_percent, it)) }
            }
        }
    }

    // read again under the lock: the import's thread and the main thread may both have changed it, and the last write stays
    private fun keepMemory() = synchronized(keeping) {
        val m = synchronized(flow) { flow.memory }
        app.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putInt(PREF_VERSION, BuildConfig.VERSION_CODE).putLong(PREF_INSTALL, installedAt()).putBoolean(PREF_FETCHED, m.fetched)
            .putInt(PREF_REFUSALS, m.refusals).putBoolean(PREF_DECLINED, m.declined).putBoolean(PREF_NO_ROOM, m.noRoom).commit()
    }

    private fun fetch() {
        // a fetch of a pack Play already handles answers with its state, maybe with no listener update (waiting for Wi-Fi)
        manager.fetch(listOf(PACK))
            .addOnSuccessListener { it.packStates()[PACK]?.let { s -> onUpdate(s, answer = true) } }
            .addOnFailureListener { e ->
                Timber.w(e, "text pack: fetch failed")
                act {
                    fetchFailed((e as? AssetPackException)?.errorCode ?: 0)
                    Action.NOTHING
                }
            }
    }

    private fun fetchTold() {
        done = 0
        if (roomShort() == 0L) return tellAndFetch()
        // a part may be downloaded already: Play knows
        manager.getPackStates(listOf(PACK)).addOnCompleteListener { task ->
            val states = if (task.isSuccessful) task.result.packStates() else null
            val s = states?.get(PACK)
            done = s?.bytesDownloaded() ?: 0
            if (roomShort() == 0L) return@addOnCompleteListener tellAndFetch()
            val pack = standing()
            act { noRoom(pack, copy() != null, states?.let { Delivery.of(s?.status() ?: 0) }) }
        }
    }

    // the user opened the app for it (on the main thread, an activity in front): its size is said first
    private fun tellAndFetch() {
        done = 0
        val newer = standing() == Standing.OLDER
        packSize { size ->
            val told = if (size > 0) {
                app.getString(if (newer) R.string.play_pack_newer_started_size else R.string.play_pack_retrying_size, Formatter.formatShortFileSize(app, size))
            } else {
                app.getString(if (newer) R.string.play_pack_newer_started else R.string.play_pack_retrying)
            }
            app.toast(told)
            fetch()
        }
    }

    /** The download's size, 0 if Play does not say; asked of Play when not known yet. On the main thread. */
    private fun packSize(then: (Long) -> Unit) {
        val known = synchronized(flow) { flow.size }
        if (known > 0) {
            main.post { then(known) }
            return
        }
        manager.getPackStates(listOf(PACK)).addOnCompleteListener { task ->
            val total = if (task.isSuccessful) task.result.packStates()[PACK]?.totalBytesToDownload() ?: 0 else 0
            act {
                sized(total)
                Action.NOTHING
            }
            then(total)
        }
    }

    private fun remove() {
        manager.removePack(PACK).addOnFailureListener { Timber.w(it, "text pack: Play's copy not removed") }
    }

    private fun onUpdate(s: AssetPackState) = onUpdate(s, answer = false)

    private fun onUpdate(s: AssetPackState, answer: Boolean) {
        if (s.name() != PACK) return
        Timber.i("text pack: Play says %d (%d of %d bytes, error %d)", s.status(), s.bytesDownloaded(), s.totalBytesToDownload(), s.errorCode())
        val pack = standing()
        val foreground = front?.get() != null
        act { delivery(Delivery.of(s.status()), s.bytesDownloaded(), s.totalBytesToDownload(), s.errorCode(), pack, foreground, answer) }
    }

    private fun importDownloaded() = synchronized(importing) {
        val file = copy()
        if (file == null) {
            act {
                missing()
                Action.NOTHING
            }
            return@synchronized
        }
        val before = installed()?.version
        val started = System.currentTimeMillis()
        val result = try {
            BundledPack.install(
                open = { file.takeIf { it.isFile }?.inputStream() },
                manifestOf = { PlayHooks.shelf?.manifestOf(it.buffered()) },
                status = PackStore::status,
                import = { runBlocking { PackStore.import(it) } },
            )
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.e(e, "text pack not imported")
            ImportResult.Refused(Refusal.Unreadable(e.message ?: e.javaClass.simpleName))
        }
        val pack = standing()
        val said = result ?: if (pack == Standing.CURRENT) "nothing to do" else "Play's copy is no pack of ours"
        Timber.i("text pack: %s in %d ms", said, System.currentTimeMillis() - started)
        val last = "app ${BuildConfig.VERSION_CODE}, ${file.length()} bytes over ${before?.let { "v$it" } ?: "none"}, v${installed()?.version} since, ${Date(started)}"
        app.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(PREF_LAST, last).apply()
        val short = roomShort() > 0
        act { imported(result, pack, short) }
    }

    /** The replaced pack, kept while the host that reads it did not restart ([BundledPack.Tidying]); past the tries the next start deletes it. */
    private fun tidy() {
        val tidying = BundledPack.Tidying((PackStore.dir(PackKind.TEXT) ?: return).name, HostDaemon.restarts.value)
        repeat(TIDY_TRIES) {
            val used = PackStore.dir(PackKind.TEXT) ?: return
            val names = used.parentFile?.list().orEmpty().toList()
            val unread = when (tidying.look(names, used.name, HostDaemon.restarts.value, host(), composing())) {
                BundledPack.Tidy.DONE -> return
                BundledPack.Tidy.WAIT -> false
                BundledPack.Tidy.DELETE -> true
                // the counted one: the keyboard's field is focused again after it
                BundledPack.Tidy.RESTART -> HostDaemon.restartFcitx()
            }
            if (unread) {
                // asked under the shelf's lock: a pack imported meanwhile replaced one the host reads, and deletes it itself
                PlayHooks.shelf?.let { PackStore.tidyAtStart(it) { PackStore.dir(PackKind.TEXT) != used } }
                return
            }
            Thread.sleep(TIDY_WAIT_MS)
        }
    }

    private fun host(): BundledPack.Host {
        val connection = HostDaemon.getFirstConnectionOrNull() ?: return BundledPack.Host.NONE
        val ready = try {
            runBlocking { withTimeoutOrNull(HOST_WAIT_MS) { connection.runOnReady { true } } } == true
        } catch (@Suppress("SwallowedException") e: IllegalStateException) {
            // disconnected or stopped meanwhile: the next look says
            false
        }
        return if (ready) BundledPack.Host.READY else BundledPack.Host.STARTING
    }

    private fun composing(): Boolean = try {
        HostDaemon.getFirstConnectionOrNull()?.runImmediately { composingCached } == true
    } catch (@Suppress("SwallowedException") e: IllegalStateException) {
        // disconnected or stopped meanwhile
        false
    }

    private fun confirm() {
        val launcher = front?.get()?.let { launchers[it] }
        if (launcher == null || !manager.showConfirmationDialog(launcher)) {
            act {
                notAsked()
                Action.NOTHING
            }
        }
    }

    private fun answered(accepted: Boolean) {
        answer = accepted.takeIf { !ready.value }
        if (answer == null) {
            act {
                confirmed(accepted)
                Action.NOTHING
            }
        }
    }

    private fun bindGate(status: PackStatus, title: TextView, hint: TextView) {
        if (status is PackStatus.Ready) return
        val plain = title.text to hint.text
        title.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            private var job: Job? = null

            override fun onViewAttachedToWindow(v: View) {
                job = MainScope().launch { state.collect { (s, size) -> show(s, size, title, hint, plain) } }
            }

            override fun onViewDetachedFromWindow(v: View) {
                job?.cancel()
            }
        })
    }

    private fun show(s: Shown, bytes: Long, title: TextView, hint: TextView, plain: Pair<CharSequence, CharSequence>) {
        val ctx = title.context
        // no size rather than "0 B" while Play has not said it
        val size = bytes.takeIf { it > 0 }?.let { Formatter.formatShortFileSize(ctx, it) }
        val failedHint = size?.let { ctx.getString(R.string.play_pack_failed_hint_size, it) } ?: ctx.getString(R.string.play_pack_failed_hint)
        val (t, h) = when (s) {
            Shown.Idle -> plain
            is Shown.Downloading -> (s.percent?.let { ctx.getString(R.string.play_pack_downloading_percent, it) } ?: ctx.getString(R.string.play_pack_downloading)) to
                ctx.getString(R.string.play_pack_downloading_hint)
            Shown.WaitingForWifi -> ctx.getString(R.string.play_pack_wifi) to ctx.getString(R.string.play_pack_wifi_hint)
            Shown.NeedsConfirmation -> ctx.getString(R.string.play_pack_confirm) to ctx.getString(R.string.play_pack_confirm_hint)
            Shown.Installing -> ctx.getString(R.string.play_pack_installing) to ctx.getString(R.string.play_pack_downloading_hint)
            is Shown.Failed -> when (s.problem) {
                Problem.NO_SPACE -> ctx.getString(R.string.play_pack_no_space) to ctx.getString(R.string.play_pack_no_space_hint)
                Problem.NETWORK -> ctx.getString(R.string.play_pack_network) to failedHint
                Problem.DAMAGED -> ctx.getString(R.string.play_pack_damaged) to failedHint
                Problem.BROKEN -> ctx.getString(R.string.play_pack_broken) to ctx.getString(R.string.play_pack_broken_hint)
                Problem.OTHER -> ctx.getString(R.string.play_pack_failed) to failedHint
            }
        }
        title.text = t
        hint.text = h
        (title.parent as? View)?.contentDescription = t
    }

    private fun addRows(screen: PreferenceScreen) {
        val ctx = screen.context
        // the newer pack right under the text pack, the screen's first row
        for (i in 0 until screen.preferenceCount) screen.getPreference(i).order = 2 * i
        screen.addPreference(NewerPack(ctx).apply { order = 1 })
        screen.addPreference(Preference(ctx).apply {
            order = 2 * screen.preferenceCount
            isIconSpaceReserved = false
            title = ctx.getString(R.string.play_voice_packs)
            summary = ctx.getString(R.string.play_voice_packs_summary)
            setOnPreferenceClickListener {
                ctx.openUrl(VOICE_PACKS_URL)
                true
            }
        })
    }

    /** The app's own pack while an older one is in use: how its download goes, a tap asks for it (again). */
    private class NewerPack(ctx: Context) : Preference(ctx) {
        private var job: Job? = null

        init {
            isIconSpaceReserved = false
            isVisible = false
            title = ctx.getString(R.string.play_pack_newer, BuildConfig.PACK_TEXT_VERSION)
            setOnPreferenceClickListener {
                if (ready.value) tapped()
                true
            }
        }

        private fun tapped() {
            val pack = standing()
            val downloaded = copy() != null
            act { resumed(pack, downloaded, Came.ROW) }
        }

        override fun onAttached() {
            super.onAttached()
            job?.cancel()
            job = MainScope().launch {
                combine(state, PackStore.state, ready) { s, _, r -> s to r }.collect { (told, ready) ->
                    val (s, size) = told
                    isVisible = ready && standing() == Standing.OLDER
                    if (isVisible) summary = describe(context, s, size)
                    if (isVisible && size == 0L && sizeAsked.compareAndSet(false, true)) packSize { }
                }
            }
        }

        override fun onDetached() {
            super.onDetached()
            job?.cancel()
        }
    }

    // how the newer pack's download goes
    private fun describe(ctx: Context, s: Shown, bytes: Long): String {
        val size = bytes.takeIf { it > 0 }?.let { ctx.getString(R.string.play_pack_newer_size, Formatter.formatShortFileSize(ctx, it)) }.orEmpty()
        return when (s) {
            Shown.Idle -> ctx.getString(R.string.play_pack_newer_offer, size)
            is Shown.Downloading -> ctx.getString(R.string.play_pack_newer_downloading, s.percent ?: 0)
            Shown.WaitingForWifi -> ctx.getString(R.string.play_pack_newer_wifi)
            Shown.NeedsConfirmation -> ctx.getString(R.string.play_pack_newer_confirm)
            Shown.Installing -> ctx.getString(R.string.play_pack_newer_installing)
            is Shown.Failed -> when (s.problem) {
                Problem.NO_SPACE -> roomShort().let { short ->
                    if (short > 0) ctx.getString(R.string.play_pack_newer_no_space, Formatter.formatShortFileSize(ctx, short)) else ctx.getString(R.string.play_pack_newer_no_space_before, size)
                }
                Problem.NETWORK -> ctx.getString(R.string.play_pack_newer_network, size)
                Problem.DAMAGED -> ctx.getString(R.string.play_pack_newer_damaged, size)
                Problem.BROKEN -> ctx.getString(R.string.play_pack_newer_broken)
                Problem.OTHER -> ctx.getString(R.string.play_pack_newer_failed, size)
            }
        }
    }

    private fun resumed(activity: Activity) {
        val intent = activity.intent
        val fromGate = intent?.getBooleanExtra(MainActivity.EXTRA_PACK_GATE, false) == true && gateIntent?.get() !== intent
        if (fromGate) gateIntent = WeakReference(intent)
        val pack = standing()
        val downloaded = copy() != null
        act { resumed(pack, downloaded, if (fromGate) Came.GATE else Came.OPENED) }
    }

    private object Resumed : Application.ActivityLifecycleCallbacks {
        override fun onActivityResumed(activity: Activity) {
            val page = page(activity) ?: return
            front = WeakReference(page)
            if (ready.value) resumed(page)
        }

        override fun onActivityPaused(activity: Activity) {
            if (front?.get() === activity) front = null
        }

        override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) {
            val page = page(activity) ?: return
            launchers[page] = page.activityResultRegistry.register(CONFIRM_KEY, ActivityResultContracts.StartIntentSenderForResult()) { r ->
                answered(r.resultCode == Activity.RESULT_OK)
            }
        }

        override fun onActivityStarted(activity: Activity) = Unit

        override fun onActivityStopped(activity: Activity) = Unit

        override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit

        override fun onActivityDestroyed(activity: Activity) {
            launchers.remove(activity)
        }

        // the app opened, not a window of its own over another app (the microphone's permission, a clip to edit)
        private fun page(activity: Activity) = (activity as? ComponentActivity)?.takeIf { it is MainActivity || it is SetupActivity }
    }
}
