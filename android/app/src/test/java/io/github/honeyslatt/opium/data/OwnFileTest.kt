package io.github.honeyslatt.opium.data

import io.github.honeyslatt.opium.core.model.ItemId
import io.github.honeyslatt.opium.core.model.ProviderKind
import io.github.honeyslatt.opium.core.model.Track
import java.time.Duration
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** DON-7: an address another phone gave a song is some other song's here. */
class OwnFileTest {
    private val track = Track(
        id = ItemId(ProviderKind.LOCAL, "content://media/external/audio/media/42"),
        title = "Song",
        artists = listOf("Someone"),
        album = "Album",
        albumId = null,
        duration = Duration.ofMillis(200_000),
        trackNumber = null,
        discNumber = null,
        artwork = null,
        explicit = false,
        quality = null,
        inLibrary = true,
        libraryId = null,
    )

    @Test
    fun `the phone's own song is known, some of its tags changed too`() {
        assertTrue(sameSong(track, Indexed("Song", "Someone", "Album", 200_000)))
        assertTrue(sameSong(track, Indexed("Renamed", "Someone", "Other", 200_000)))
        assertTrue(sameSong(track, Indexed("Song", null, null, 200_000)))
        assertTrue(sameSong(track, Indexed("Renamed", null, "Album", 200_000)))
        // Of a length Android doesn't know.
        assertTrue(sameSong(track.copy(duration = null), Indexed("Song", "Someone", "Album", 0)))
    }

    @Test
    fun `another song under the same address is not`() {
        assertFalse(sameSong(track, Indexed("Another", "Nobody", "Else", 200_000)))
        assertFalse(sameSong(track, Indexed("Song", "Someone", "Album", 180_000)))
        // No artist, album or length on either side is no likeness.
        val bare = track.copy(artists = emptyList(), album = null)
        assertFalse(sameSong(bare, Indexed("Another", null, null, 200_000)))
        assertFalse(sameSong(track.copy(duration = null), Indexed("Song", "Someone", "Album", 180_000)))
        assertFalse(sameSong(track, Indexed("Song", "Someone", "Album", 0)))
    }
}
