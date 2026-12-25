/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.content.res.Resources
import android.os.Bundle
import androidx.appcompat.app.AlertDialog
import androidx.lifecycle.lifecycleScope
import com.mikepenz.aboutlibraries.Libs
import com.mikepenz.aboutlibraries.entity.License
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.handwriting.BuildConfig as HandwritingBuildConfig
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.ui.common.PaddingPreferenceFragment
import org.fcitx.fcitx5.android.utils.addPreference
import org.fcitx.fcitx5.android.utils.openUrl
import org.json.JSONArray

class LicensesFragment : PaddingPreferenceFragment() {

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        val res = resources
        val ort = HandwritingBuildConfig.ORT_VERSION
        // app/licenses/credits.json has those the iOS and HarmonyOS apps or the text pack hold: a change here is made there too
        val engineData = listOf(
            VoiceFeature.Credit(getString(R.string.engine_data_libime), "LGPL-2.1-or-later", "https://github.com/fcitx/libime"),
            VoiceFeature.Credit(getString(R.string.engine_data_fineweb), "ODC-By-1.0", "https://huggingface.co/datasets/HuggingFaceFW/fineweb-2"),
            VoiceFeature.Credit(getString(R.string.engine_data_handwriting), "Arphic Public License", "https://github.com/skishore/makemeahanzi"),
            VoiceFeature.Credit(getString(R.string.engine_data_handwriting_animcjk), "Arphic Public License", "https://github.com/parsimonhi/animCJK"),
            VoiceFeature.Credit(getString(R.string.engine_data_handwriting_font_twkai), "OFL-1.1", "https://www.cns11643.gov.tw"),
            VoiceFeature.Credit(getString(R.string.engine_data_handwriting_font_lxgw), "OFL-1.1", "https://github.com/lxgw/LxgwZhenKai"),
            VoiceFeature.Credit(getString(R.string.engine_data_handwriting_font_zhuque), "OFL-1.1", "https://github.com/TrionesType/zhuque"),
            VoiceFeature.Credit(getString(R.string.engine_data_stroke), "LGPL-3.0-only", "https://github.com/rime/rime-stroke"),
            VoiceFeature.Credit(getString(R.string.engine_data_wubi98), "Unlicense", "https://github.com/yanhuacuo/98wubi-tables"),
            VoiceFeature.Credit(getString(R.string.engine_data_emoji), "Unicode-3.0", "https://www.unicode.org/license.txt"),
            VoiceFeature.Credit(getString(R.string.engine_data_chaizi), "CC-BY-3.0", "https://github.com/kfcd/chaizi"),
            VoiceFeature.Credit(getString(R.string.engine_data_aux_code), "CC-BY-4.0", "https://github.com/amzxyz/rime_wanxiang"),
            VoiceFeature.Credit(getString(R.string.engine_data_aux_moran), "CC-BY-NC-SA-4.0", "https://github.com/rimeinn/rime-moran"),
            VoiceFeature.Credit(getString(R.string.engine_data_aux_moqi), "MIT, Copyright (c) 2024 gaboolic", "https://github.com/gaboolic/moqima-tables"),
            VoiceFeature.Credit(getString(R.string.engine_data_aux_hexing), "CC-BY-4.0", "https://github.com/amzxyz/rime-wanxiang"),
            VoiceFeature.Credit(getString(R.string.engine_data_aux_huma), "CC-BY-4.0", "https://github.com/amzxyz/rime-wanxiang"),
            VoiceFeature.Credit(
                getString(R.string.engine_data_stroke_order), "MIT, Copyright (c) 2017 - present theajack",
                "https://github.com/theajack/cnchar/blob/b8397db3e08e88ebbf8acf92b5cbab1a7e4c1550/LICENSE",
            ),
            VoiceFeature.Credit(getString(R.string.engine_data_unihan), "Unicode-3.0", "https://www.unicode.org/license.txt"),
            VoiceFeature.Credit(getString(R.string.engine_data_pinyin_data), "MIT", "https://github.com/mozillazg/pinyin-data"),
            VoiceFeature.Credit(getString(R.string.engine_data_phrase_pinyin), "MIT", "https://github.com/mozillazg/phrase-pinyin-data"),
            VoiceFeature.Credit(getString(R.string.engine_data_icons), "Apache-2.0", "https://github.com/google/material-design-icons"),
            VoiceFeature.Credit("onnxruntime:$ort", "MIT", "https://github.com/microsoft/onnxruntime/blob/main/LICENSE"),
            // others' code built into libonnxruntime.so: the notices of the release it is built from
            VoiceFeature.Credit(
                "onnxruntime third-party notices:$ort", "Apache-2.0, BSD-3-Clause, MIT and others",
                "https://github.com/microsoft/onnxruntime/blob/v$ort/ThirdPartyNotices.txt",
            ),
        )
        lifecycleScope.launch {
            // a few hundred libraries' entries: read and parsed off the main thread
            val crates = withContext(Dispatchers.IO) { crates(res) }
            val libraries = withContext(Dispatchers.IO) {
                val jsonString = res.openRawResource(R.raw.aboutlibraries)
                    .bufferedReader()
                    .use { it.readText() }
                Libs.Builder()
                    .withJson(jsonString)
                    .build()
                    .libraries
                    .sortedBy {
                        if (it.tag == "native") it.uniqueId.uppercase() else it.uniqueId.lowercase()
                    }
            }
            preferenceScreen = preferenceManager.createPreferenceScreen(requireContext()).apply {
                (engineData + VoiceFeature.credits(requireContext())).forEach { credit ->
                    addPreference(title = credit.title, summary = credit.licence) {
                        requireContext().openUrl(credit.url)
                    }
                }
                libraries.forEach {
                    addPreference(
                        title = "${it.uniqueId}:${it.artifactVersion}",
                        summary = it.licenses.joinToString { l -> l.spdxId ?: l.name }
                    ) {
                        showLicenseDialog(it.uniqueId, it.licenses)
                    }
                }
                crates.forEach { (credit, text) ->
                    addPreference(title = credit.title, summary = credit.licence) {
                        AlertDialog.Builder(requireContext())
                            .setTitle(credit.title)
                            .setMessage(text)
                            .setPositiveButton(android.R.string.ok, null)
                            .setNeutralButton(R.string.license_website) { _, _ -> requireContext().openUrl(credit.url) }
                            .show()
                    }
                }
            }
        }
    }

    // the engine's Rust libraries, whose licences ask for their notices along with the app: app/licenses/licenses.py's page
    private fun crates(res: Resources): List<Pair<VoiceFeature.Credit, String>> {
        val page = JSONArray(res.openRawResource(R.raw.rust_licenses).bufferedReader().use { it.readText() })
        return page.objects().flatMap { it.getJSONArray("credits").objects() }.map {
            VoiceFeature.Credit(it.getString("name"), it.getString("licence"), it.getString("url")) to it.getString("text")
        }
    }

    private fun JSONArray.objects() = (0 until length()).map(::getJSONObject)

    private fun showLicenseDialog(uniqueId: String, licenses: Set<License>): Boolean {
        when (licenses.size) {
            0 -> {}
            1 -> showLicenseContent(licenses.first())
            else -> {
                val licenseArray = licenses.toTypedArray()
                val licenseNames = licenseArray.map { it.spdxId ?: it.name }.toTypedArray()
                AlertDialog.Builder(requireContext())
                    .setTitle(uniqueId)
                    .setItems(licenseNames) { _, idx ->
                        showLicenseContent(licenseArray[idx])
                    }
                    .setPositiveButton(android.R.string.cancel, null)
                    .show()
            }
        }
        return true
    }

    private fun showLicenseContent(license: License) {
        license.url?.takeIf { it.isNotBlank() }?.let { requireContext().openUrl(it) }
    }
}
