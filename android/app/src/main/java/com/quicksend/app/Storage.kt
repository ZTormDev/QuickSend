package com.quicksend.app

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.MediaStore

/**
 * Writes received files through MediaStore so they show up immediately in the gallery
 * (and therefore in Instagram, WhatsApp, etc.). No storage permission needed on API 29+.
 */
class Storage(context: Context) {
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

    fun delete(uri: Uri) {
        runCatching { resolver.delete(uri, null, null) }
    }
}
