package io.github.honeyslatt.opium.data

import io.github.honeyslatt.opium.core.LyricsSite
import io.github.honeyslatt.opium.core.model.ProviderKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** The names in the files and settings of the first versions (ADR-0087): none may change. */
class KeptNamesTest {
    @Test
    fun `each service keeps its name`() {
        assertEquals(
            listOf("APPLE_MUSIC", "SOUND_CLOUD", "NAVIDROME", "OPIUM", "LOCAL"),
            listOf(ProviderKind.APPLE_MUSIC, ProviderKind.SOUND_CLOUD, ProviderKind.NAVIDROME, ProviderKind.OPIUM, ProviderKind.LOCAL)
                .map { it.keptName },
        )
        ProviderKind.entries.forEach { assertEquals(it, serviceKept(it.keptName)) }
        assertNull(serviceKept("TIDAL"))
    }

    @Test
    fun `each lyrics site keeps its name, and one unknown is left out`() {
        val kept = "KU_GOU,LRCLIB,NET_EASE"
        val sites = listOf(LyricsSite.KU_GOU, LyricsSite.LRCLIB, LyricsSite.NET_EASE)
        assertEquals(kept, sites.joinToString(",") { it.keptName })
        assertEquals(sites, sitesKept("KU_GOU,GENIUS,LRCLIB,NET_EASE"))
        assertEquals(emptyList(), sitesKept(""))
    }
}
