/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.app.Activity
import android.app.Application
import android.os.Bundle
import android.view.View
import android.widget.TextView
import androidx.preference.Preference
import androidx.preference.PreferenceScreen
import com.google.android.play.core.assetpacks.AssetPackManager
import com.google.android.play.core.assetpacks.AssetPackManagerFactory
import com.google.android.play.core.assetpacks.AssetPackState
import com.google.android.play.core.assetpacks.model.AssetPackErrorCode
import com.google.android.play.core.assetpacks.model.AssetPackStatus
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.pack.BundledPack
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.utils.openUrl
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber
import java.io.File
import kotlin.concurrent.thread

/**
 * The text pack Play downloads after the install (the fast-follow asset pack `textpack`): imported through [PackStore.import],
 * then removed, so one copy stays. The gate says how the download goes; opening the app asks for mobile data or tries again.
 */
object PlayTextPack {

    sealed interface State {
        data object Idle : State

        class Downloading(val percent: Int?) : State

        data object WaitingForWifi : State

        class Failed(val noSpace: Boolean) : State

        data object Installing : State
    }

    private const val PACK = "textpack"
    private const val ASSET = "youmo-text.youmopack"
    private const val VOICE_PACKS_URL = "https://github.com/Sraw/youmo-ime/blob/main/docs/voice-packs.md"

    val state = MutableStateFlow<State>(State.Idle)

    private lateinit var manager: AssetPackManager

    private val importing = Any()

    /** On a thread of its own, the app created. */
    fun start(app: Application) {
        manager = AssetPackManagerFactory.getInstance(app)
        PlayHooks.gate = ::bindGate
        PlayHooks.packsPage = ::addVoicePacks
        manager.registerListener(::onUpdate)
        app.registerActivityLifecycleCallbacks(Resumed)
        if (!importDownloaded() && BundledPack.fetches(PackStore.status(PackKind.TEXT))) fetch()
    }

    private fun fetch() {
        state.value = State.Downloading(null)
        manager.fetch(listOf(PACK)).addOnFailureListener { e ->
            Timber.w(e, "text pack: fetch failed")
            state.value = State.Failed(noSpace = false)
        }
    }

    private fun onUpdate(s: AssetPackState) {
        if (s.name() != PACK) return
        state.value = when (s.status()) {
            AssetPackStatus.PENDING, AssetPackStatus.DOWNLOADING -> State.Downloading(BundledPack.percent(s.bytesDownloaded(), s.totalBytesToDownload()))
            AssetPackStatus.TRANSFERRING -> State.Installing
            AssetPackStatus.COMPLETED -> State.Installing.also { thread(name = "text-pack-import") { importDownloaded() } }
            AssetPackStatus.WAITING_FOR_WIFI, AssetPackStatus.REQUIRES_USER_CONFIRMATION -> State.WaitingForWifi
            AssetPackStatus.FAILED, AssetPackStatus.CANCELED -> State.Failed(s.errorCode() == AssetPackErrorCode.INSUFFICIENT_STORAGE)
            else -> return
        }
        Timber.i("text pack: Play says %d (%d of %d bytes, error %d)", s.status(), s.bytesDownloaded(), s.totalBytesToDownload(), s.errorCode())
    }

    /** False if Play has none downloaded. */
    private fun importDownloaded(): Boolean = synchronized(importing) {
        val location = manager.getPackLocation(PACK) ?: return false
        state.value = State.Installing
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
        if (BundledPack.removes(result)) {
            manager.removePack(PACK)
            state.value = State.Idle
        } else {
            state.value = State.Failed(noSpace = false)
        }
        true
    }

    private fun bindGate(status: PackStatus, title: TextView, hint: TextView) {
        if (status is PackStatus.Ready) return
        title.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            private var job: Job? = null

            override fun onViewAttachedToWindow(v: View) {
                job = MainScope().launch { state.collect { show(it, title, hint) } }
            }

            override fun onViewDetachedFromWindow(v: View) {
                job?.cancel()
            }
        })
    }

    private fun show(s: State, title: TextView, hint: TextView) {
        val ctx = title.context
        val (t, h) = when (s) {
            State.Idle -> return
            is State.Downloading -> (s.percent?.let { ctx.getString(R.string.play_pack_downloading_percent, it) } ?: ctx.getString(R.string.play_pack_downloading)) to
                ctx.getString(R.string.play_pack_downloading_hint)
            State.WaitingForWifi -> ctx.getString(R.string.play_pack_wifi) to ctx.getString(R.string.play_pack_wifi_hint)
            is State.Failed -> ctx.getString(if (s.noSpace) R.string.play_pack_no_space else R.string.play_pack_failed) to ctx.getString(R.string.play_pack_failed_hint)
            State.Installing -> ctx.getString(R.string.play_pack_installing) to ctx.getString(R.string.play_pack_downloading_hint)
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

    // the gate's tap opens the app: there Play may ask for mobile data, or a failed download is tried again
    private object Resumed : Application.ActivityLifecycleCallbacks {
        override fun onActivityResumed(activity: Activity) {
            when (val s = state.value) {
                State.WaitingForWifi -> @Suppress("DEPRECATION") manager.showConfirmationDialog(activity)
                is State.Failed -> {
                    activity.toast(R.string.play_pack_retrying)
                    thread(name = "text-pack-retry") { if (!importDownloaded()) fetch() }
                }
                is State.Downloading -> s.percent?.let { activity.toast(activity.getString(R.string.play_pack_downloading_percent, it)) }
                else -> Unit
            }
        }

        override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = Unit

        override fun onActivityStarted(activity: Activity) = Unit

        override fun onActivityPaused(activity: Activity) = Unit

        override fun onActivityStopped(activity: Activity) = Unit

        override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit

        override fun onActivityDestroyed(activity: Activity) = Unit
    }
}
