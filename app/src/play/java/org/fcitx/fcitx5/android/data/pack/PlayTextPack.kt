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
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.pack.BundledPack
import org.fcitx.fcitx5.android.pack.BundledPackFlow
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Action
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Delivery
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Problem
import org.fcitx.fcitx5.android.pack.BundledPackFlow.Shown
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.utils.openUrl
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber
import java.io.File
import java.lang.ref.WeakReference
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
    private const val PREF_FETCHED = "fetched"
    private const val PREF_REFUSALS = "refusals"

    /** What the gate shows, with the download's size (0: not known). */
    val state = MutableStateFlow<Pair<Shown, Long>>(Shown.Idle to 0L)

    private val flow = BundledPackFlow()
    private val main = Handler(Looper.getMainLooper())
    private val importing = Any()
    private val sizeAsked = AtomicBoolean(false)

    private lateinit var app: Application
    private lateinit var manager: AssetPackManager

    // the resumed activity, for Play's dialog
    @Volatile
    private var front: WeakReference<ComponentActivity>? = null

    // the gate's intent already counted: Play's dialog closing resumes the same activity with it
    private var gateIntent: WeakReference<Intent>? = null

    /** At once: the gate and the packs page are the Play build's before [start] has run. */
    fun hook() {
        PlayHooks.gate = ::bindGate
        PlayHooks.packsPage = ::addVoicePacks
    }

    /** On a thread of its own, the app created and the user unlocked (Play's files are in credential storage). */
    fun start(app: Application) {
        this.app = app
        manager = AssetPackManagerFactory.getInstance(app)
        manager.registerListener(::onUpdate)
        app.registerActivityLifecycleCallbacks(Resumed)
        val downloaded = manager.getPackLocation(PACK) != null
        // kept across processes: only the very first download is the app's own
        val prefs = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val memory = BundledPackFlow.Memory.of(
            prefs.getInt(PREF_VERSION, 0), BuildConfig.VERSION_CODE, prefs.getBoolean(PREF_FETCHED, false), prefs.getInt(PREF_REFUSALS, 0),
        )
        act { started(usable(), downloaded, memory) }
    }

    private fun usable() = !BundledPack.fetches(PackStore.status(PackKind.TEXT))

    private fun act(step: BundledPackFlow.() -> Action) {
        var memory: BundledPackFlow.Memory? = null
        var sizeWanted = false
        val action = synchronized(flow) {
            val before = flow.memory
            flow.step().also {
                state.value = flow.shown to flow.size
                memory = flow.memory.takeIf { m -> m != before }
                val s = flow.shown
                sizeWanted = flow.size == 0L && s is Shown.Failed && s.problem != Problem.BROKEN && s.problem != Problem.NO_SPACE
            }
        }
        // committed before the removal that follows: a process killed between the two must not find no copy and no memory
        memory?.let { m ->
            app.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
                .putInt(PREF_VERSION, BuildConfig.VERSION_CODE).putBoolean(PREF_FETCHED, m.fetched).putInt(PREF_REFUSALS, m.refusals).commit()
        }
        // the gate offers the download again with its size; asked once, as Play's answer comes back through here
        if (sizeWanted && sizeAsked.compareAndSet(false, true)) packSize { }
        when (action) {
            Action.NOTHING -> Unit
            Action.IMPORT -> thread(name = "text-pack-import") { importDownloaded() }
            Action.FETCH -> fetch()
            Action.FETCH_TOLD -> main.post(::fetchTold)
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
            Action.SHOW_PROGRESS -> main.post {
                (state.value.first as? Shown.Downloading)?.percent?.let { app.toast(app.getString(R.string.play_pack_downloading_percent, it)) }
            }
        }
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

    // the user opened the app for it (on the main thread, an activity in front): its size is said first
    private fun fetchTold() = packSize { size ->
        app.toast(if (size > 0) app.getString(R.string.play_pack_retrying_size, Formatter.formatShortFileSize(app, size)) else app.getString(R.string.play_pack_retrying))
        fetch()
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
        val usable = usable()
        val foreground = front?.get() != null
        act { delivery(Delivery.of(s.status()), s.bytesDownloaded(), s.totalBytesToDownload(), s.errorCode(), usable, foreground, answer) }
    }

    private fun importDownloaded() = synchronized(importing) {
        val location = manager.getPackLocation(PACK)
        if (location == null) {
            act {
                missing()
                Action.NOTHING
            }
            return@synchronized
        }
        val file = File(location.assetsPath(), ASSET)
        val started = System.currentTimeMillis()
        val result = try {
            BundledPack.install(
                open = { file.takeIf { it.isFile }?.inputStream() },
                status = PackStore::status,
                import = { runBlocking { PackStore.import(it) } },
            )
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.e(e, "text pack not imported")
            ImportResult.Refused(Refusal.Unreadable(e.message ?: e.javaClass.simpleName))
        }
        Timber.i("text pack: %s in %d ms", result ?: "nothing to do", System.currentTimeMillis() - started)
        val usable = usable()
        act { imported(result, usable) }
    }

    private fun confirm() {
        val activity = front?.get() ?: return act {
            notAsked()
            Action.NOTHING
        }
        var launcher: ActivityResultLauncher<IntentSenderRequest>? = null
        launcher = activity.activityResultRegistry.register(CONFIRM_KEY, ActivityResultContracts.StartIntentSenderForResult()) { r ->
            launcher?.unregister()
            act {
                confirmed(r.resultCode == Activity.RESULT_OK)
                Action.NOTHING
            }
        }
        if (!manager.showConfirmationDialog(launcher)) {
            launcher.unregister()
            act {
                notAsked()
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

    private fun addVoicePacks(screen: PreferenceScreen) {
        val ctx = screen.context
        screen.addPreference(Preference(ctx).apply {
            isIconSpaceReserved = false
            title = ctx.getString(R.string.play_voice_packs)
            summary = ctx.getString(R.string.play_voice_packs_summary)
            setOnPreferenceClickListener {
                ctx.openUrl(VOICE_PACKS_URL)
                true
            }
        })
    }

    private object Resumed : Application.ActivityLifecycleCallbacks {
        override fun onActivityResumed(activity: Activity) {
            front = (activity as? ComponentActivity)?.let(::WeakReference)
            val intent = activity.intent
            val fromGate = intent?.getBooleanExtra(MainActivity.EXTRA_PACK_GATE, false) == true && gateIntent?.get() !== intent
            if (fromGate) gateIntent = WeakReference(intent)
            val usable = usable()
            val downloaded = manager.getPackLocation(PACK) != null
            act { resumed(usable, downloaded, fromGate) }
        }

        override fun onActivityPaused(activity: Activity) {
            if (front?.get() === activity) front = null
        }

        override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = Unit

        override fun onActivityStarted(activity: Activity) = Unit

        override fun onActivityStopped(activity: Activity) = Unit

        override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit

        override fun onActivityDestroyed(activity: Activity) = Unit
    }
}
