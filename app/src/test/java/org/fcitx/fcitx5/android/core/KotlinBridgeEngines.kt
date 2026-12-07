/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.text.TextPaint
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.engine.learn.Simplifier
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmThreads
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.input.address.AddressStore
import org.fcitx.fcitx5.android.input.popup.EmojiModifier
import org.fcitx.fcitx5.android.utils.Const
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.File
import java.io.IOException

/**
 * Kotlin's engine as [EngineBridge] made it before the Rust one was the app's: the engine of the app's Robolectric
 * tests ([EngineBridge.engineMaker]), whose text pack has no pinyin.data for the Rust one to open.
 */
object KotlinBridgeEngines : (EngineBridge) -> EngineDoors {

    // one thread for every engine made: a fresh one per commit would allocate the models' buffers anew each time
    private val contextReads = JvmThreads.single("engine-context")

    override fun invoke(bridge: EngineBridge): EngineDoors = Engines(
        blobs = bridge::asset,
        userDir = bridge.userDir()?.let(bridge::restored)?.let(::JvmFiles),
        onError = bridge::userDataFailed,
        additions = { bridge.data().let { bridge.additions(bridge.pinyinDir(it), it.writable) } },
        kernel = ThisDevice.kernel,
        contextReads = contextReads,
        emojiShows = EmojiModifier.validator(),
        // a paint of its own: this is the fcitx thread's
        textShows = TextPaint().let { paint -> paint::hasGlyph },
        simplifier = ::simplifier,
        installFile = JvmFile(File(appContext.noBackupFilesDir, "learn.install")),
        appVersion = Const.versionName,
        legacyFiles = bridge.legacyFiles().map(::JvmFile),
        addresses = AddressStore::data,
        putAddresses = AddressStore::put,
        offHostThread = if (BuildConfig.DEBUG) ({ Timber.e(IllegalStateException(it)) }) else null,
        unkept = bridge::learningUnkept,
    )

    private fun simplifier(): Simplifier = try {
        val assets = appContext.assets
        Simplifier.read(
            assets.open(EngineBridge.TRADITIONAL_TABLE).use { it.readBytes() },
            assets.open(EngineBridge.SIMPLIFIED_TABLE).use { it.readBytes() },
        )
    } catch (e: IOException) {
        Timber.w(e, "no traditional-to-simplified table: text read as it is")
        Simplifier.NONE
    }
}
