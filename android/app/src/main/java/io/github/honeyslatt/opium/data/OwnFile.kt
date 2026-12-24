package io.github.honeyslatt.opium.data

import io.github.honeyslatt.opium.core.model.Track
import java.time.Duration

/** What Android's music index says of a file, as [LocalFiles] hands it to the core; a length it doesn't know is 0. */
internal class Indexed(val title: String?, val artist: String?, val album: String?, val durationMs: Long)

/**
 * Whether `track` is the song this phone's index has under its address: as long, and of the same
 * title, artist or album. The index numbers its files, and another phone numbers its own the
 * same way: `content://…/42` in a playlist made there is some other song here. Not all three
 * need agree, as tags written since change some.
 */
internal fun sameSong(track: Track, indexed: Indexed): Boolean {
    if ((track.duration ?: Duration.ZERO).toMillis() != indexed.durationMs) return false
    return track.title == indexed.title ||
        (indexed.artist != null && indexed.artist in track.artists) ||
        (indexed.album != null && indexed.album == track.album)
}
