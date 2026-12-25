/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.ContentResolver
import android.content.res.AssetFileDescriptor
import android.database.MatrixCursor
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import io.mockk.every
import io.mockk.mockk
import io.mockk.mockkStatic
import io.mockk.unmockkStatic
import io.mockk.verify
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast

/** A file the user picked that cannot be read or written is told of, where thrown it would close the app. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PickedFilesTest {

    private val ctx = RuntimeEnvironment.getApplication()

    @Test
    fun aFileThatCannotBeReadOrOpenedIsShownNotThrown() {
        ctx.showingFileErrors("test") { throw IOException("cannot read x") }
        assertEquals("cannot read x", ShadowToast.getTextOfLatestToast())
        ctx.showingFileErrors("test") { throw SecurityException("not yours") }
        assertEquals("not yours", ShadowToast.getTextOfLatestToast())
    }

    @Test(expected = IllegalStateException::class)
    fun aBugIsNotTakenForOne() {
        ctx.showingFileErrors("test") { error("a bug") }
    }

    private val uri = Uri.parse("content://docs/1")

    // mode w leaves the rest of a longer file that is replaced: a backup saved over one could not be restored
    @Test
    fun aPickedFileIsWrittenFromEmpty() {
        val emptied = ByteArrayOutputStream()
        val files = mockk<ContentResolver> { every { openOutputStream(uri, "wt") } returns emptied }
        assertSame(emptied, files.openOutputStreamOrThrow(uri))
        val other = mockk<FileOutputStream>()
        val file = mockk<AssetFileDescriptor>(relaxed = true) { every { createOutputStream() } returns other }
        val old = mockk<ContentResolver> {
            every { openOutputStream(uri, "wt") } throws IllegalArgumentException("Bad mode: wt")
            every { openAssetFileDescriptor(uri, "w") } returns file
        }
        assertSame(other, old.openOutputStreamOrThrow(uri))
        verify { file.fileDescriptor }
    }

    private val copy = File.createTempFile("copy", null).apply { writeText("whole"); deleteOnExit() }

    /** A provider that says [sizes], one each time asked, the last from then on, and reads as [text]; listed with [listed] for its size. */
    private fun provider(vararg sizes: Long, text: String? = null, listed: Long? = null) = mockk<ContentResolver> {
        every { query(uri, any(), any(), any(), any()) } answers { MatrixCursor(arrayOf(OpenableColumns.SIZE)).apply { addRow(arrayOf(listed)) } }
        every { openFileDescriptor(uri, "r") } returnsMany sizes.map { size -> mockk(relaxed = true) { every { statSize } returns size } }
        every { openInputStream(uri) } answers { text?.byteInputStream() ?: throw FileNotFoundException() }
        every { openOutputStream(uri, "wt") } returns ByteArrayOutputStream()
    }

    private fun deleted(test: () -> Unit): Boolean {
        mockkStatic(DocumentsContract::class)
        try {
            var asked = false
            every { DocumentsContract.deleteDocument(any(), any()) } answers { true.also { asked = true } }
            test()
            return asked
        } finally {
            unmockkStatic(DocumentsContract::class)
        }
    }

    // a cloud's or a share's provider commits after the close: what it says then is no reason to fail, less to delete
    @Test
    fun aFileWrittenStaysWhateverItsProviderSays() {
        fun stays(files: ContentResolver, checked: Boolean) {
            val save = PickedSave(files, uri)
            val deleted = deleted {
                save.open().close()
                save.written(copy, lateMs = 0)
                // its name asked for, say
                save.failed()
            }
            assertFalse("deleted", deleted)
            assertEquals("checked", checked, save.checked)
        }
        assertRows(
            "its size right at once" to { stays(provider(5), checked = true) },
            "size late: 0 then 5" to { stays(provider(0, 5), checked = true) },
            "size late: the old one's twice, then 5" to { stays(provider(60, 60, 5), checked = true) },
            "no size, read back whole" to { stays(provider(0, text = "whole"), checked = true) },
            "size unknown, read back whole" to { stays(provider(-1, text = "whole"), checked = true) },
            "read back empty: not checked" to { stays(provider(0, text = ""), checked = false) },
            "read back with the old one's rest: not checked" to { stays(provider(9, text = "whole old"), checked = false) },
            "cut short: not checked" to { stays(provider(4, text = "whol"), checked = false) },
            "size unknown, not readable: not checked" to { stays(provider(-1), checked = false) },
        )
    }

    // the save page made it, empty; one the user chose to replace is still the old backup until written over
    @Test
    fun aFailedExportsFileGoesButNotAnOldOneStillWhole() {
        assertFalse(deleted { PickedSave(provider(60, text = "old"), uri).failed() })
        assertFalse("its size late or wrong", deleted { PickedSave(provider(0, text = "old"), uri).failed() })
        assertFalse("not readable", deleted { PickedSave(provider(0), uri).failed() })
        assertTrue(deleted { PickedSave(provider(0, text = "", listed = 0), uri).failed() })
        assertTrue("cut short", deleted { PickedSave(provider(60, text = "", listed = 0), uri).run { open(); failed() } })
    }

    // behind a pipe an old backup opened to be written over is replaced only as its provider commits: refused, it is whole there
    @Test
    fun anOldBackupIsNotDeletedForAWriteRefused() {
        fun keptAndTold(old: ContentResolver) {
            val save = PickedSave(old, uri)
            assertFalse(
                "deleted",
                deleted {
                    save.open()
                    assertEquals("told it may be damaged", true, save.failed())
                },
            )
        }
        assertRows(
            "readable, no size listed" to { keptAndTold(provider(60, text = "old")) },
            "readable, its size listed" to { keptAndTold(provider(60, text = "old", listed = 60)) },
            "its size listed, its read ends at once" to { keptAndTold(provider(60, text = "", listed = 60)) },
            "not readable" to { keptAndTold(provider(60)) },
            "offline, its read ends at once, never opened: nothing to tell" to {
                assertFalse("deleted", deleted { assertEquals(false, PickedSave(provider(60, text = "", listed = 60), uri).failed()) })
            },
            "empty, listed empty: deleted, nothing to tell" to {
                deleted { assertEquals(false, PickedSave(provider(0, text = "", listed = 0), uri).run { open(); failed() }) }
            },
        )
    }

    // offline a provider may list no size, or nothing at all, and the read of the old backup just end
    @Test
    fun aFileOfNoKnownSizeIsNotDeleted() {
        fun keptAndTold(old: ContentResolver) =
            assertFalse("deleted", deleted { assertTrue("told it may be damaged", PickedSave(old, uri).run { open(); failed() }) })
        assertRows(
            "offline: no size listed" to { keptAndTold(provider(0, text = "")) },
            "listed as unknown" to { keptAndTold(provider(0, text = "", listed = -1)) },
            "not listed at all" to {
                keptAndTold(provider(0, text = "").also { every { it.query(uri, any(), any(), any(), any()) } returns null })
            },
            "its listing refused" to {
                keptAndTold(provider(0, text = "").also { every { it.query(uri, any(), any(), any(), any()) } throws SecurityException() })
            },
        )
    }

    // not a byte written: called damaged, a good backup would be thrown away
    @Test
    fun anOldBackupNeverOpenedIsNotCalledDamaged() {
        val old = provider(60, text = "old", listed = 60).also {
            every { it.openOutputStream(uri, "wt") } throws FileNotFoundException()
            every { it.openAssetFileDescriptor(uri, "w") } throws FileNotFoundException()
        }
        assertFalse(deleted {
            val save = PickedSave(old, uri)
            assertTrue(runCatching { save.open() }.exceptionOrNull() is IOException)
            assertFalse(save.failed())
        })
    }

    // an export that fails as it is made: the file the user was to replace is not yet emptied
    @Test
    fun anExportNotMadeLeavesTheFileAsItWas() = runBlocking {
        val out = ByteArrayOutputStream()
        val into = Uri.parse("content://docs/2")
        shadowOf(ctx.contentResolver).registerOutputStream(into, out)
        assertTrue(runCatching { ctx.exportTo(into) { it.write(1); throw IOException("not made") } }.exceptionOrNull() is IOException)
        assertEquals(0, out.size())
        ctx.exportTo(into) { it.write("whole".toByteArray()) }
        assertEquals("whole", out.toString())
    }

    // no space left halfway into one that was there: its file is no copy of anything now
    @Test
    fun anExportCutShortIntoAFileThatWasThereSaysItMayBeDamaged() = runBlocking {
        val into = Uri.parse("content://docs/3")
        shadowOf(ctx.contentResolver).registerOutputStream(into, object : ByteArrayOutputStream() {
            override fun write(b: ByteArray, off: Int, len: Int) = throw IOException("no space")
        })
        val thrown = runCatching { ctx.exportTo(into) { it.write("whole".toByteArray()) } }.exceptionOrNull()
        assertEquals(ctx.getString(R.string.export_left_damaged), thrown?.message)
    }
}
