/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.net.Uri
import android.text.format.Formatter
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.Replacing
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PackImportsTest {

    // the question published while the import waits, the answer resumes it; the next file asked once the first is answered
    @Test
    fun theReplaceQuestionWaitsForThePagesAnswerOneFileAtATime() {
        val manifestOf = { version: Int -> PackManifest.parse(TestShelves.packs.manifest(PackKind.TEXT, mapOf("handwriting/test.txt" to "x".toByteArray()), version)) }
        val installed = manifestOf(2)
        val importer = PackImports.importer
        val older = Replacing(installed, crossEngine = false, older = true)
        PackImports.importer = { _, _, _, replace ->
            val manifest = manifestOf(1)
            if (replace(manifest, older)) ImportResult.Imported(manifest, installed) else ImportResult.KeptNewer(manifest, installed)
        }
        try {
            val uris = listOf("a.youmopack", "b.youmopack").map { Uri.parse("file:///sdcard/$it") }
            val outcomes = ArrayList<PackImports.Outcome>()
            runBlocking {
                val job = launch(Dispatchers.Default) { PackImports.importAll(RuntimeEnvironment.getApplication().contentResolver, uris, outcomes) }
                val first = withTimeout(WAIT) { PackImports.replaceQuestion.filterNotNull().first() }
                assertEquals(listOf("a.youmopack", 1, 2), listOf(first.file, first.manifest.version, first.replacing.installed.version))
                // an answer to a question no longer asked is let be: the one asked still waits
                PackImports.answer(PackImports.ReplaceQuestion("stale", manifestOf(1), older), true)
                assertEquals(first, PackImports.replaceQuestion.value)
                PackImports.answer(first, false)
                val second = withTimeout(WAIT) { PackImports.replaceQuestion.filterNotNull().first { it !== first } }
                assertEquals("b.youmopack", second.file)
                PackImports.answer(second, true)
                withTimeout(WAIT) { job.join() }
            }
            assertEquals(null, PackImports.replaceQuestion.value)
            assertTrue("${outcomes[0].result}", outcomes[0].result is ImportResult.KeptNewer)
            assertTrue("${outcomes[1].result}", outcomes[1].result is ImportResult.Imported)
            val app = RuntimeEnvironment.getApplication()
            assertEquals(
                app.getString(R.string.pack_kept_newer, app.getString(R.string.pack_text), 2, 1),
                PackImports.describe(app, outcomes[0]),
            )
        } finally {
            PackImports.importer = importer
            PackImports.reset()
        }
    }

    // the import cancelled while it asks: the question taken down, not left for the page
    @Test
    fun aCancelledImportTakesItsQuestionDown() {
        val manifest = PackManifest.parse(TestShelves.packs.manifest(PackKind.TEXT, mapOf("handwriting/test.txt" to "x".toByteArray()), 1))
        val importer = PackImports.importer
        PackImports.importer = { _, _, _, replace ->
            replace(manifest, Replacing(manifest, crossEngine = false, older = true))
            ImportResult.AlreadyThere(manifest)
        }
        try {
            runBlocking {
                val job = launch(Dispatchers.Default) {
                    PackImports.importAll(RuntimeEnvironment.getApplication().contentResolver, listOf(Uri.parse("file:///sdcard/a.youmopack")), ArrayList())
                }
                withTimeout(WAIT) { PackImports.replaceQuestion.filterNotNull().first() }
                job.cancelAndJoin()
            }
            assertEquals(null, PackImports.replaceQuestion.value)
        } finally {
            PackImports.importer = importer
            PackImports.reset()
        }
    }

    // the two voice packs said apart wherever a voice pack is named; versions of the two not compared
    @Test
    fun theBasicAndEnhancedVoicePacksAreSaidApartWithWhatIsReplaced() {
        val app = RuntimeEnvironment.getApplication()
        fun voice(engine: String?, version: Int, bytes: Int = 1) = PackManifest.parse(
            TestShelves.packs.manifest(PackKind.VOICE, mapOf("voice/a.bin" to ByteArray(bytes)), version, if (engine == null) 1 else 2, engine = engine),
        )
        val basic = voice(null, 2, bytes = 185_000_000)
        val enhanced = voice(EngineSupport.FUN, 1)
        assertEquals(app.getString(R.string.pack_voice_basic), PackImports.name(app, basic))
        assertEquals(app.getString(R.string.pack_voice_fun), PackImports.name(app, enhanced))
        assertEquals(app.getString(R.string.pack_voice), PackImports.name(app, voice("later", 1)))
        assertEquals(app.getString(R.string.pack_text), PackImports.name(app, PackManifest.parse(TestShelves.packs.manifest(PackKind.TEXT, mapOf("handwriting/a" to ByteArray(1))))))
        // the card says the size
        val size = Formatter.formatShortFileSize(app, 185_000_000)
        assertEquals(app.getString(R.string.pack_status_ready_sized, 2, size), PackImports.describeInstalled(app, PackStatus.Ready(basic)))
        assertEquals(app.getString(R.string.pack_status_missing), PackImports.describeInstalled(app, PackStatus.Missing))
        // the question says which pack goes, and how large it is
        val cross = PackImports.ReplaceQuestion("f", enhanced, Replacing(basic, crossEngine = true, older = false))
        assertEquals(
            app.getString(R.string.pack_replace_engine, app.getString(R.string.pack_voice_fun_long), app.getString(R.string.pack_voice_basic_long), 2, size, Formatter.formatShortFileSize(app, 1)),
            PackImports.ask(app, cross),
        )
        assertEquals(
            app.getString(R.string.pack_replace_newer, 3, 2),
            PackImports.ask(app, PackImports.ReplaceQuestion("f", basic, Replacing(voice(null, 3), crossEngine = false, older = true))),
        )
        fun said(result: ImportResult) = PackImports.describe(app, PackImports.Outcome("f", result))
        assertEquals(
            app.getString(R.string.pack_imported_replacing, app.getString(R.string.pack_voice_fun), 1, app.getString(R.string.pack_voice_basic_long)),
            said(ImportResult.Imported(enhanced, basic)),
        )
        // a lower version of the other engine is not "in place of the newer"
        assertEquals(
            app.getString(R.string.pack_imported_replacing, app.getString(R.string.pack_voice_basic), 2, app.getString(R.string.pack_voice_fun_long)),
            said(ImportResult.Imported(basic, voice(EngineSupport.FUN, 5))),
        )
        assertEquals(
            app.getString(R.string.pack_kept_installed, app.getString(R.string.pack_voice_basic), app.getString(R.string.pack_voice_fun_long), 1),
            said(ImportResult.KeptNewer(enhanced, basic)),
        )
        assertEquals(
            app.getString(R.string.pack_unsupported_cpu, "f", app.getString(R.string.pack_voice_fun_long)),
            said(ImportResult.Refused(Refusal.Unsupported(enhanced, Refusal.Unsupported.Reason.CPU))),
        )
        assertEquals(
            app.getString(R.string.pack_unsupported_memory, "f", app.getString(R.string.pack_voice_fun_long)),
            said(ImportResult.Refused(Refusal.Unsupported(enhanced, Refusal.Unsupported.Reason.MEMORY))),
        )
        assertEquals(
            app.getString(R.string.pack_unsupported_runtime, "f", app.getString(R.string.pack_voice_fun_long)),
            said(ImportResult.Refused(Refusal.Unsupported(enhanced, Refusal.Unsupported.Reason.RUNTIME))),
        )
        // an app without the engine: update the app, the pack named as what it is
        assertEquals(
            app.getString(R.string.pack_incompatible_new, "f", app.getString(R.string.pack_voice_fun_long), 1),
            said(ImportResult.Refused(Refusal.Incompatible(enhanced, PackRequirement.of(PackKind.VOICE, 1, 2)))),
        )
    }

    private companion object {
        const val WAIT = 10_000L
    }
}
