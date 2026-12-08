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
import org.fcitx.fcitx5.android.FcitxApplication
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException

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
        for ((files, checked) in listOf(
            provider(5) to true,
            provider(0, 5) to true,
            provider(60, 60, 5) to true,
            provider(0, text = "whole") to true,
            provider(-1, text = "whole") to true,
            provider(0, text = "") to false,
            provider(9, text = "whole old") to false,
            provider(4, text = "whol") to false,
            provider(-1) to false,
        )) {
            val save = PickedSave(files, uri)
            val deleted = deleted {
                save.open().close()
                save.written(copy, lateMs = 0)
                // its name asked for, say
                save.failed()
            }
            assertFalse(deleted)
            assertEquals(checked, save.checked)
        }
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
        for (old in listOf(provider(60, text = "old"), provider(60, text = "old", listed = 60), provider(60, text = "", listed = 60), provider(60))) {
            val save = PickedSave(old, uri)
            assertFalse(deleted {
                save.open()
                assertEquals("told it may be damaged", true, save.failed())
            })
        }
        assertFalse("offline, its read ends at once", deleted { assertEquals(false, PickedSave(provider(60, text = "", listed = 60), uri).failed()) })
        deleted { assertEquals("deleted: nothing to tell", false, PickedSave(provider(0, text = "", listed = 0), uri).run { open(); failed() }) }
    }

    // offline a provider may list no size, or nothing at all, and the read of the old backup just end
    @Test
    fun aFileOfNoKnownSizeIsNotDeleted() {
        val unlisted = provider(0, text = "").also { every { it.query(uri, any(), any(), any(), any()) } returns null }
        val refused = provider(0, text = "").also { every { it.query(uri, any(), any(), any(), any()) } throws SecurityException() }
        for (old in listOf(provider(0, text = ""), provider(0, text = "", listed = -1), unlisted, refused)) {
            assertFalse(deleted { assertTrue("told it may be damaged", PickedSave(old, uri).run { open(); failed() }) })
        }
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
}
