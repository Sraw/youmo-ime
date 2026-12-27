/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.withEngineLibrary
import org.fcitx.fcitx5.android.engine.rs.RustSkins
import org.fcitx.fcitx5.android.engine.rs.SkinNotSaved
import org.fcitx.fcitx5.android.engine.rs.SkinRefused
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkin
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkinFormat
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkinRefusal
import org.fcitx.fcitx5.android.input.theme.ThemeFileName
import org.fcitx.fcitx5.android.utils.LowMemory
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.errorRuntime
import timber.log.Timber
import java.io.File
import java.io.InputStream

internal object SkinImport {
    /** Past it the conversion is refused as a broken file: a crafted skin must not spin for ever. */
    @VisibleForTesting
    internal var maxMillis = MAX_MILLIS

    /** [RustSkins.convert], refused in the user's words. */
    fun convert(src: InputStream, fileName: String, folder: File, own: (String) -> Boolean): RsSkin = try {
        val unsealed = if (LowMemory.on(appContext)) LOW_MEMORY_MAX_BYTES else Int.MAX_VALUE
        withEngineLibrary { RustSkins.convert(src, fileName, folder, RustSkins.Most(maxMillis, unsealed), ThemeFilesManager.skinCodec, own) }
    } catch (e: SkinRefused) {
        // a .zip that is no skin: most likely a theme exported under the old name
        if (e.why is RsSkinRefusal.Unknown && ThemeFileName.isZip(fileName)) {
            errorRuntime(R.string.exception_theme_filename, fileName)
        }
        refused(e.why)
    } catch (e: SkinNotSaved) {
        Timber.w(e, "A skin's files are not written")
        errorRuntime(R.string.theme_not_saved)
    }

    /** OOM or stack overflow becomes a refusal: a crafted skin must not take the input method down. */
    fun <T> backstop(r: Result<T>): Result<T> = r.recoverCatching { e ->
        when (e) {
            is OutOfMemoryError -> refused(RsSkinRefusal.UnpackedTooBig)
            is StackOverflowError -> refused(RsSkinRefusal.Broken)
            else -> throw e
        }
    }

    /** [check], a converted theme's: what a theme is refused for says nothing to one who gave a skin, so it goes to the log. */
    fun <T> asSkin(check: () -> T): T = runCatching(check).getOrElse { e ->
        if (e !is RuntimeException) throw e
        Timber.w(e, "A skin's theme is refused")
        refused(RsSkinRefusal.Unusable)
    }

    private fun refused(why: RsSkinRefusal): Nothing = when (why) {
        is RsSkinRefusal.NotZip -> errorRuntime(R.string.exception_skin_not_zip)
        is RsSkinRefusal.Unknown -> errorRuntime(R.string.exception_skin_unknown)
        is RsSkinRefusal.TooBig -> errorRuntime(R.string.exception_skin_too_big, (why.mostBytes / MB).toString())
        is RsSkinRefusal.TooManyFiles -> errorRuntime(R.string.exception_theme_entries, why.most.toString())
        is RsSkinRefusal.UnpackedTooBig -> errorRuntime(R.string.exception_skin_unpacked_too_big)
        is RsSkinRefusal.Encrypted -> errorRuntime(R.string.exception_skin_encrypted)
        is RsSkinRefusal.UnsafeName -> errorRuntime(R.string.exception_skin_unsafe_name, why.file)
        is RsSkinRefusal.SogouEncrypted -> errorRuntime(R.string.exception_skin_sogou_encrypted)
        is RsSkinRefusal.SogouPc -> errorRuntime(R.string.exception_skin_sogou_pc)
        is RsSkinRefusal.NoKeyboard -> errorRuntime(R.string.exception_skin_no_keyboard)
        is RsSkinRefusal.Unusable -> errorRuntime(R.string.exception_skin_unusable)
        is RsSkinRefusal.Broken -> errorRuntime(R.string.exception_skin_not_zip)
        is RsSkinRefusal.Unsupported -> errorRuntime(R.string.exception_skin_unsupported, appContext.getString(format(why.format)))
    }

    private fun format(f: RsSkinFormat): Int = when (f) {
        RsSkinFormat.SHOUXIN -> R.string.skin_format_shouxin
        RsSkinFormat.GBOARD -> R.string.skin_format_gboard
        RsSkinFormat.CANG -> R.string.skin_format_cang
        RsSkinFormat.APK -> R.string.skin_format_apk
    }

    private const val MB = 1024L * 1024
    private const val MAX_MILLIS = 60_000L

    // half of what a sealed skin's files may be
    private const val LOW_MEMORY_MAX_BYTES = 64 * 1024 * 1024
}
