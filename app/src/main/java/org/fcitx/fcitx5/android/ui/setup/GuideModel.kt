/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.os.Build
import androidx.annotation.VisibleForTesting
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.core.SubtypeManager
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.guide.ImPicks
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.ui.guide.IntroPages.imsNow
import timber.log.Timber

/** The guide's 选中文输入法: what the user has, read once the engine answers, and the picks, kept across a process's death. */
class GuideModel(private val saved: SavedStateHandle) : ViewModel() {

    sealed interface Read {
        data object Reading : Read
        data class Done(val now: ImPicks.Now) : Read
        data object Failed : Read
    }

    enum class Failure { UNREACHED, UNWRITABLE }

    private val readNow = MutableStateFlow<Read>(Read.Reading)
    val read: StateFlow<Read> = readNow.asStateFlow()

    private val picksNow = MutableStateFlow(restored())
    val picks: StateFlow<ImPicks?> = picksNow.asStateFlow()

    private val failureNow = MutableStateFlow<Failure?>(null)
    val failure: StateFlow<Failure?> = failureNow.asStateFlow()

    private val writingNow = MutableStateFlow(false)
    val writing: StateFlow<Boolean> = writingNow.asStateFlow()

    // a name of this guide's own, as the setup page's restore has
    private val clientName = HostDaemon.clientName(this)
    private var fcitx: HostConnection? = null
    private var reading: Job? = null

    private fun fcitx() = fcitx ?: HostDaemon.connect(clientName).also { fcitx = it }

    /** Read again each time the page is come to: a restore or the system's settings may have changed the list meanwhile. */
    fun read() {
        if (reading?.isActive == true || writingNow.value) return
        val before = (readNow.value as? Read.Done)?.now
        if (before == null) readNow.value = Read.Reading
        reading = viewModelScope.launch {
            val now = reached { fcitx().runOnReady { imsNow() } } ?: run {
                if (before == null) readNow.value = Read.Failed
                return@launch
            }
            // picks the user has not touched follow what is now the user's; touched, they are kept
            val picks = picksNow.value
            if (picks == null || before != null && picks == ImPicks.of(before)) pick(ImPicks.of(now))
            if (failureNow.value == Failure.UNREACHED) failureNow.value = null
            readNow.value = Read.Done(now)
        }
    }

    fun pick(picks: ImPicks) {
        picksNow.value = picks
        failureNow.value = null
        saved[IMS] = ArrayList(picks.ims)
        saved[KEYBOARD] = picks.keyboard.name
        saved[SCHEME] = picks.scheme
    }

    /** True once written, or with nothing to write ([ImPicks.after]); false with [failure] said. */
    suspend fun write(): Boolean {
        if (writingNow.value) return false
        val now = when (val read = readNow.value) {
            is Read.Done -> read.now
            // still asked: not a failure, 下一步 waits
            Read.Reading -> return false
            Read.Failed -> return failed(Failure.UNREACHED)
        }
        val change = picksNow.value?.let { ImPicks.after(now, it) } ?: return true
        writingNow.value = true
        try {
            // a config directory not written to is still handed out, closed: asked before, as writing tells nothing
            val writable = withContext(Dispatchers.IO) { runCatching { configWritable() }.getOrDefault(false) }
            if (!writable) return failed(Failure.UNWRITABLE)
            val wrote = reached {
                fcitx().runOnReady {
                    val enabled = change.enabled?.let { list ->
                        setEnabledIme(list.toTypedArray())
                        enabledIme()
                    }
                    change.scheme?.let { setImOptions(InputMethodCatalog.SHUANGPIN, mapOf(EngineSettings.SHUANGPIN_PROFILE to it)) }
                    enabled ?: emptyArray()
                }
            } ?: return failed(Failure.UNREACHED)
            // names each subtype from resources: off the main thread, as the input method list's change does
            if (change.enabled != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                withContext(Dispatchers.Default) { SubtypeManager.syncWith(wrote) }
            }
            change.keyboard?.let { AppPrefs.getInstance().keyboard.setImKeyboard(InputMethodCatalog.PINYIN, it) }
            // what is now the user's: the same picks again write nothing
            readNow.value = Read.Done(ImPicks.Now(change.enabled ?: now.enabled, change.keyboard ?: now.keyboard, change.scheme ?: now.scheme))
            failureNow.value = null
            return true
        } finally {
            writingNow.value = false
        }
    }

    private fun failed(why: Failure): Boolean {
        failureNow.value = why
        return false
    }

    private suspend fun <T : Any> reached(block: suspend () -> T): T? = try {
        withTimeoutOrNull(HOST_MS) { block() }
    } catch (e: CancellationException) {
        throw e
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        Timber.w(e, "guide: input methods not reached")
        null
    }

    private fun restored(): ImPicks? {
        val ims = saved.get<ArrayList<String>>(IMS) ?: return null
        val keyboard = saved.get<String>(KEYBOARD)?.let { name -> ImKeyboard.entries.firstOrNull { it.name == name } } ?: return null
        return ImPicks(ims, keyboard, saved.get<String>(SCHEME) ?: EngineSettings.XIAOHE)
    }

    override fun onCleared() {
        if (fcitx != null) HostDaemon.disconnect(clientName)
        fcitx = null
    }

    companion object {
        private const val IMS = "picks_ims"
        private const val KEYBOARD = "picks_keyboard"
        private const val SCHEME = "picks_scheme"

        // a first start reads the dictionaries before it answers
        private const val HOST_MS = 10_000L

        // a JVM test's files are always writable
        @VisibleForTesting
        internal var configWritable: () -> Boolean = { HostConfigDir.inUse(ConfigHome.CONFIG).writable }
    }
}
