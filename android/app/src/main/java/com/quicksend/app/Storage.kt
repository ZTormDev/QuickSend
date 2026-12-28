package com.quicksend.app

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import java.io.File

/**
 * Reads the files to send, and writes received files through MediaStore so they show up immediately in the gallery
 * (and therefore in Instagram, WhatsApp, etc.). No storage permission needed on API 29+.
 */
class Storage(private val context: Context) {
    private val resolver = context.contentResolver

    fun create(name: String, mime: String?): Pair<Uri, ParcelFileDescriptor> {
        val type = mime ?: "application/octet-stream"
        val (collection, folder) = when {
            type.startsWith("image/") ->
                MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY) to "Pictures/QuickSend"
            type.startsWith("video/") ->
                MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY) to "Movies/QuickSend"
            type.startsWith("audio/") ->
                MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY) to "Music/QuickSend"
            else ->
                MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY) to "Download/QuickSend"
        }
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, name)
            put(MediaStore.MediaColumns.MIME_TYPE, type)
            put(MediaStore.MediaColumns.RELATIVE_PATH, folder)
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val uri = resolver.insert(collection, values) ?: error("MediaStore refused $name")
        val pfd = try {
            resolver.openFileDescriptor(uri, "w") ?: error("cannot open $uri")
        } catch (e: Exception) {
            resolver.delete(uri, null, null)
            throw e
        }
        return uri to pfd
    }

    /** Makes the file visible to other apps. */
    fun publish(uri: Uri) {
        val values = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
        resolver.update(uri, values, null, null)
    }

    class FileDetails(val name: String, val size: Long, val mime: String?, val modifiedMs: Long?)

    /** Name, type and date of a file shared by another app. Providers may leave anything out. */
    fun describe(uri: Uri): FileDetails {
        val mime = runCatching { resolver.getType(uri) }.getOrNull()
        var name: String? = null
        var size = 0L
        var modified: Long? = null
        runCatching {
            resolver.query(uri, null, null, null, null)?.use { c ->
                if (!c.moveToFirst()) return@use
                fun column(key: String) = c.getColumnIndex(key).takeIf { it >= 0 && !c.isNull(it) }
                name = column(OpenableColumns.DISPLAY_NAME)?.let(c::getString)
                size = column(OpenableColumns.SIZE)?.let(c::getLong) ?: 0L
                modified = column(DocumentsContract.Document.COLUMN_LAST_MODIFIED)?.let(c::getLong)
                    ?: column(MediaStore.MediaColumns.DATE_MODIFIED)?.let(c::getLong)?.times(1000)
            }
        }
        var final = name?.takeIf { it.isNotBlank() } ?: uri.lastPathSegment?.substringAfterLast('/') ?: "file"
        if ('.' !in final) MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)?.let { final = "$final.$it" }
        return FileDetails(final, size, mime, modified?.takeIf { it > 0 })
    }

    /** An open file of known size, plus the temporary copy behind it, if one was needed. */
    class Source(val pfd: ParcelFileDescriptor, private val copy: File?) : AutoCloseable {
        override fun close() {
            runCatching { pfd.close() }
            copy?.delete()
        }
    }

    fun openForSending(uri: Uri): Source {
        val direct = runCatching { resolver.openFileDescriptor(uri, "r") }.getOrNull()
        if (direct != null && direct.statSize >= 0) return Source(direct, null)
        direct?.close()
        // The provider streams its content (a pipe): copy it to learn the size.
        val copy = File.createTempFile("send", null, context.cacheDir)
        try {
            val input = resolver.openInputStream(uri) ?: error("The file could not be opened")
            input.use { from -> copy.outputStream().use { from.copyTo(it) } }
            return Source(ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY), copy)
        } catch (e: Exception) {
            copy.delete()
            throw e
        }
    }

    fun delete(uri: Uri) {
        runCatching { resolver.delete(uri, null, null) }
    }
}
