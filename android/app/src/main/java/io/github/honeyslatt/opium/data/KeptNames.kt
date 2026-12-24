package io.github.honeyslatt.opium.data

import io.github.honeyslatt.opium.core.LyricsSite
import io.github.honeyslatt.opium.core.model.ProviderKind

/**
 * A service's name in the settings kept and the names of the files: spelt here, and never to
 * change, whatever the core, which Kotlin's own names come from, calls it later (ADR-0087).
 */
val ProviderKind.keptName: String
    get() = when (this) {
        ProviderKind.APPLE_MUSIC -> "APPLE_MUSIC"
        ProviderKind.SOUND_CLOUD -> "SOUND_CLOUD"
        ProviderKind.NAVIDROME -> "NAVIDROME"
        ProviderKind.OPIUM -> "OPIUM"
        ProviderKind.LOCAL -> "LOCAL"
    }

/** The service kept under `name`; none for one this app doesn't know. */
fun serviceKept(name: String): ProviderKind? = ProviderKind.entries.find { it.keptName == name }

/** A lyrics site's name in the settings kept, likewise. */
val LyricsSite.keptName: String
    get() = when (this) {
        LyricsSite.LRCLIB -> "LRCLIB"
        LyricsSite.NET_EASE -> "NET_EASE"
        LyricsSite.KU_GOU -> "KU_GOU"
    }

/** The sites kept in `names`, by comma, but those this app doesn't know. */
fun sitesKept(names: String): List<LyricsSite> =
    names.split(',').mapNotNull { name -> LyricsSite.entries.find { it.keptName == name } }
