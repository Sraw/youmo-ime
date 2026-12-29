/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.content.Context
import android.net.Uri
import android.os.Bundle
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.lifecycle.lifecycleScope
import androidx.preference.Preference
import androidx.preference.PreferenceScreen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.restoreDirectory
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustAuxCode
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.ui.main.settings.HostPreferenceFragment
import org.fcitx.fcitx5.android.ui.main.settings.openInputStreamOrThrow
import org.fcitx.fcitx5.android.ui.main.settings.readAtMost
import org.fcitx.fcitx5.android.ui.main.settings.showingFileErrors
import org.fcitx.fcitx5.android.utils.navigateWithAnim
import org.fcitx.fcitx5.android.utils.toast
import java.io.File

/** Over pinyin's config: the addon keeps one value of each; pinyin need not be among the input methods turned on. */
class SharedInputFragment : HostPreferenceFragment() {

    private lateinit var auxCodeLauncher: ActivityResultLauncher<String>

    // EngineBridge.userDir: where the keyboard's engine reads the imported table
    private val userDir get() = File(requireContext().filesDir, "engine")

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        auxCodeLauncher = registerForActivityResult(ActivityResultContracts.GetContent()) { it?.let(::importAuxCode) }
    }

    override fun getPageTitle(): String = getString(R.string.shared_input)

    override fun createScreen(options: MutableMap<String, String>, save: () -> Unit): PreferenceScreen =
        InputMethodSettings.create(preferenceManager, InputMethodSettings.SHARED, options, save, pick = { auxCodeLauncher.launch("*/*") }) { route ->
            navigateWithAnim(route)
        }.also { sayAuxCode() }

    private fun sayAuxCode() {
        val dir = userDir
        lifecycleScope.launch {
            val kept = withContext(Dispatchers.IO) { RustAuxCode.imported(dir) }
            findPreference<Preference>(AUX_CODE_IMPORT)?.summary = auxCodeSummary(requireContext(), kept, onLuan17)
        }
    }

    private fun importAuxCode(uri: Uri) {
        val ctx = requireContext()
        val dir = userDir
        lifecycleScope.launch {
            ctx.showingFileErrors("aux code import") {
                val done = withContext(Dispatchers.IO) {
                    // a user-data import cut between its renames left the learning aside: back first, else the table's
                    // new directory hides it
                    restoreDirectory(dir)
                    // a byte past the table's most, so Rust says too_large rather than a bare read error
                    val bytes = ctx.contentResolver.openInputStreamOrThrow(uri).use { it.readAtMost(AUX_MOST_BYTES + 1) }
                    RustAuxCode.import(dir, bytes)
                }
                ctx.toast(
                    when (done.failure) {
                        null -> ctx.getString(R.string.aux_code_import_done, done.chars, done.codes, done.skipped)
                        "too_large" -> ctx.getString(R.string.aux_code_import_too_large)
                        "too_many" -> ctx.getString(R.string.aux_code_import_too_many)
                        "empty" -> ctx.getString(R.string.aux_code_import_empty)
                        "not_text" -> ctx.getString(R.string.aux_code_import_not_text)
                        else -> ctx.getString(R.string.aux_code_import_failed)
                    },
                )
                sayAuxCode()
            }
        }
    }

    // read with the page's options, so the import row speaks of 乱序17 only to whoever uses it
    @Volatile private var onLuan17 = false

    override suspend fun obtainConfig(fcitx: HostApi) = fcitx.imOptions(InputMethodCatalog.PINYIN).also {
        onLuan17 = fcitx.imOptions(InputMethodCatalog.SHUANGPIN)?.get(EngineSettings.SHUANGPIN_PROFILE) == EngineSettings.LUAN17
    }

    override suspend fun saveConfig(fcitx: HostApi, newConfig: Map<String, String>) {
        // the shared options alone: pinyin's own on its page, which may be open behind this one
        fcitx.setImOptions(InputMethodCatalog.PINYIN, InputMethodSettings.only(InputMethodSettings.SHARED, newConfig))
    }

    override fun onStop() {
        // before the first unlock the keyboard reads them from device-protected storage
        AppPrefs.getInstance().syncToDeviceEncryptedStorage()
        super.onStop()
    }
}

/** What the import row says is there, and, to one using 乱序17 ([luan17]), why it has no 形 with it. */
internal fun auxCodeSummary(ctx: Context, kept: RustAuxCode.Kept, luan17: Boolean): String = when {
    kept.chars == 0 -> ctx.getString(R.string.aux_code_import_none)
    kept.onLuan17 || !luan17 -> ctx.getString(R.string.aux_code_import_count, kept.chars)
    else -> "${ctx.getString(R.string.aux_code_import_count, kept.chars)}\n${ctx.getString(R.string.aux_code_import_not_luan17)}"
}

// the Rust table's own most (aux_code::MOST_BYTES)
private const val AUX_MOST_BYTES = 8 shl 20
