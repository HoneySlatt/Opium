package io.github.honeyslatt.opium.data

import android.content.Context
import android.os.Build
import io.github.honeyslatt.opium.core.OpiumException
import io.github.honeyslatt.opium.core.Session
import io.github.honeyslatt.opium.core.SignedInWrite
import io.github.honeyslatt.opium.core.TokenKeeper
import io.github.honeyslatt.opium.core.logWarning
import io.github.honeyslatt.opium.core.model.ProviderKind
import io.github.honeyslatt.opium.core.startLog
import io.github.honeyslatt.opium.ui.theme.Appearance
import java.io.File
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import org.json.JSONObject

/** How a service stands. */
sealed interface Connection {
    data object Off : Connection
    data object Connecting : Connection

    /** `name`: Apple's storefront, the SoundCloud or Navidrome user. */
    data class Connected(val name: String) : Connection
    data class Failed(val reason: String) : Connection
}

/** The services one signs in to: Opium's own playlists are none, nor the phone's files. */
val SERVICES = ProviderKind.entries - ProviderKind.OPIUM - ProviderKind.LOCAL

/** Where the library's songs come from: the services and the phone's files. */
val SOURCES = SERVICES + ProviderKind.LOCAL

/**
 * The Rust core's session, and what the app keeps between launches: the
 * sign-ins (in the vault) and the settings.
 */
class Core(context: Context) {
    init {
        // Before the core's first call here, so that what goes wrong in it is said (ADR-0093).
        startLog(File(context.filesDir, "log").path, "Android ${Build.VERSION.RELEASE}, ${Build.MANUFACTURER} ${Build.MODEL}")
    }

    private val connectivity = context.getSystemService(android.net.ConnectivityManager::class.java)

    /** On mobile data (or another network that counts what it carries) now. */
    val metered: Boolean get() = connectivity.isActiveNetworkMetered

    /**
     * Before anything of the app's is read or written: the core refuses files a newer Opium wrote
     * (an older app put over a newer one from a computer), and the app stops there, its files as
     * they were, why in Opium's log and in Android's (ADR-0087).
     */
    val session = Session().apply {
        try {
            keepIn(context.filesDir.path)
        } catch (e: OpiumException) {
            android.util.Log.e("opium", "Opium can't start: ${(e as? OpiumException.Failed)?.reason ?: e.message}")
            throw e
        }
    }
    private val prefs = context.getSharedPreferences("opium", Context.MODE_PRIVATE)
    /** The sign-ins, and the downloads' key. */
    val vault = Vault(context)

    /** Sends SoundCloud's changes, as only a browser's are taken. */
    val soundCloudWeb = SoundCloudWeb(context.applicationContext)

    private val connections = ProviderKind.entries.associateWith { MutableStateFlow<Connection>(Connection.Off) }

    private val shown = connections.mapValues { it.value.asStateFlow() }

    /** The same flow each time: collected anew at each recomposition otherwise. */
    fun connection(kind: ProviderKind): StateFlow<Connection> = shown.getValue(kind)

    /** The phone's files, as [LocalFiles] reads them: their count, or Off. */
    fun filesRead(state: Connection) {
        connections.getValue(ProviderKind.LOCAL).value = state
    }

    val apple: StateFlow<Connection> = connection(ProviderKind.APPLE_MUSIC)

    private val _appleProfile = MutableStateFlow<io.github.honeyslatt.opium.core.AppleProfile?>(null)

    /** The account's profile on Apple Music, once connected and read. */
    val appleProfile: StateFlow<io.github.honeyslatt.opium.core.AppleProfile?> = _appleProfile.asStateFlow()

    init {
        // The account token from before the vault: moved in. Left in place when it
        // can't be, to move at the next start.
        val old = File(context.filesDir, "apple-token")
        if (old.exists()) {
            val token = runCatching { old.readText() }.getOrNull()
            if (token != null && vault.write(APPLE, token).isSuccess) old.delete()
        }
    }

    private val _appearance = MutableStateFlow(
        runCatching { Appearance.valueOf(prefs.getString("appearance", null) ?: "") }
            .getOrDefault(Appearance.Automatic),
    )
    val appearance: StateFlow<Appearance> = _appearance.asStateFlow()

    fun setAppearance(appearance: Appearance) {
        _appearance.value = appearance
        prefs.edit().putString("appearance", appearance.name).apply()
    }

    /** A choice the app remembers: a sort order, a switch. */
    fun setting(key: String): String? = prefs.getString(key, null)

    fun setSetting(key: String, value: String) {
        prefs.edit().putString(key, value).apply()
    }

    /** Whether a sign-in to `kind` is kept. */
    fun signedIn(kind: ProviderKind) = vault.has(kind.vaultName)

    /** Settings → a service → Use: off keeps the sign-in. */
    fun enabled(kind: ProviderKind) = prefs.getBoolean("enabled-${kind.keptName}", true)

    /** The first launch's screen, until one service is connected and Continue is tapped. */
    var welcomed: Boolean
        get() = prefs.getBoolean("welcomed", false) || SERVICES.any { signedIn(it) }
        set(v) = prefs.edit().putBoolean("welcomed", v).apply()

    /**
     * Sign in again with what was kept, every service at once; those that
     * are already, or on their way, are left be (the screen made anew calls
     * this again).
     */
    suspend fun start() {
        kotlinx.coroutines.coroutineScope {
            SERVICES.filter { signedIn(it) && enabled(it) }.forEach { kind ->
                val now = connections.getValue(kind).value
                if (now !is Connection.Connected && now != Connection.Connecting) launch { connect(kind) }
            }
        }
    }

    /**
     * When `kind`'s library was last read whole into lists this app reads, 0 if not lately: an
     * update that keeps them in another way finds none, and asks for them at once.
     */
    fun libraryReadAt(kind: ProviderKind) = prefs.getLong(readKey(kind), 0)

    fun libraryRead(kind: ProviderKind, at: Long) = prefs.edit().putLong(readKey(kind), at).apply()

    private fun readKey(kind: ProviderKind) = "library-read-${kind.keptName}-v${io.github.honeyslatt.opium.core.keptListsVersion()}"

    /** By service, failed tries in a row and when the last was. */
    private val tries = mutableMapOf<ProviderKind, Pair<Int, Long>>()

    /**
     * The network is back: the services it kept out are tried again, each
     * less often as it keeps failing (a server at home, away from it), from
     * a minute up to half an hour.
     */
    suspend fun retryFailed() {
        val now = android.os.SystemClock.elapsedRealtime()
        kotlinx.coroutines.coroutineScope {
            SERVICES.filter { signedIn(it) && enabled(it) && connections.getValue(it).value is Connection.Failed }.forEach { kind ->
                val (failed, at) = synchronized(tries) { tries[kind] } ?: (0 to 0L)
                val wait = (60_000L shl (failed - 1).coerceIn(0, 5)).coerceAtMost(30 * 60_000L)
                if (failed > 0 && now - at < wait) return@forEach
                launch {
                    val got = connect(kind)
                    synchronized(tries) {
                        if (got is Connection.Connected) tries.remove(kind) else tries[kind] = (failed + 1) to now
                    }
                }
            }
        }
    }

    suspend fun setEnabled(kind: ProviderKind, on: Boolean) {
        prefs.edit().putBoolean("enabled-${kind.keptName}", on).apply()
        if (on) {
            if (signedIn(kind)) connect(kind)
        } else {
            session.disconnect(kind)
            connections.getValue(kind).value = Connection.Off
        }
    }

    /** What was opened from searches, for Recently Searched. */
    val searched: String = File(context.filesDir, "recently-searched.json").path

    /**
     * The library's lists as last read, by service: see [Library]. In the
     * app's files, as the songs downloaded need them offline: a cache may be
     * cleared. The lists from before, in the cache, are moved in.
     *
     * The folder's name must match `KEPT_LISTS` in `crates/opium-ffi`, whose
     * `keepIn` sweeps the partial files a crash left here. Those among the
     * lists moved in from the cache, after `keepIn` ran, go at the next start.
     */
    val kept = File(context.filesDir, "library").apply {
        val old = File(context.cacheDir, "library")
        if (!exists() && old.exists()) old.renameTo(this)
        mkdirs()
    }

    /** Signed out of a service: its downloads are told, its protected songs then no longer playing. */
    var signedOut: (ProviderKind) -> Unit = {}

    /**
     * Forget the account: its sign-in goes from the phone, and its library as kept; its downloads
     * stay. Counted in the core first, so that nothing started before takes effect after: a
     * connect, a write to the vault or the library's lists, a subscription confirmed (ADR-0058).
     */
    fun signOut(kind: ProviderKind) {
        session.signOut(kind)
        if (kind == ProviderKind.APPLE_MUSIC) _appleProfile.value = null
        vault.delete(kind.vaultName)
        kept.listFiles { f -> f.name.endsWith("-${kind.keptName}.json") }?.forEach { it.delete() }
        signedOut(kind)
        connections.getValue(kind).value = Connection.Off
    }

    /**
     * `write` done while `kind`'s sign-in, as [Session.signOuts] counted it at `signOuts`, lasts:
     * under the core's lock, which a sign-out takes too, so that none falls between the check and
     * the write (ADR-0058). Its result; none, and nothing written, once signed out of since.
     * `write` must not call the session: it would wait on itself.
     */
    fun <T : Any> whileSignedIn(kind: ProviderKind, signOuts: ULong, write: () -> T): T? {
        var written: T? = null
        session.whileSignedIn(kind, signOuts, object : SignedInWrite {
            override fun write() {
                written = write()
            }
        })
        return written
    }

    /** The token Apple's sign-in page left, kept and used; failed if it can't be kept. */
    suspend fun signedInToApple(token: String): Connection {
        val kind = ProviderKind.APPLE_MUSIC
        val kept = whileSignedIn(kind, session.signOuts(kind)) { vault.write(APPLE, token) } ?: return signedOutMeanwhile(kind)
        kept.onFailure { return notKept(kind, it) }
        return connect(kind)
    }

    /** The tokens SoundCloud's web player left, kept and used; failed if they can't be kept. */
    suspend fun signedInToSoundCloud(oauth: String, refresh: String?): Connection {
        val kind = ProviderKind.SOUND_CLOUD
        val kept = whileSignedIn(kind, session.signOuts(kind)) { keepSoundCloud(oauth, refresh) } ?: return signedOutMeanwhile(kind)
        kept.onFailure { return notKept(kind, it) }
        return connect(kind)
    }

    /** A sign-in that a sign-out of `kind` overtook: nothing of it kept, and the service off. */
    private fun signedOutMeanwhile(kind: ProviderKind): Connection =
        Connection.Off.also { connections.getValue(kind).value = it }

    /**
     * A sign-in the vault couldn't keep (the Keystore failing, the disk full): not used, and shown
     * failed, to try again. The vault still holds what it held: the next start finds no sign-in,
     * or the service's older one, kept before, and uses that.
     */
    private fun notKept(kind: ProviderKind, error: Throwable): Connection {
        logWarning("$kind: couldn't keep the sign-in (${error.javaClass.simpleName}: ${error.message})")
        session.disconnect(kind)
        return Connection.Failed("Couldn’t keep the sign-in on this phone (${error.javaClass.simpleName}); try again")
            .also { connections.getValue(kind).value = it }
    }

    /**
     * Sign in to a Navidrome server. The password goes into a salted token
     * at once and is never kept; what signs in again is kept once it has.
     */
    suspend fun signInToNavidrome(url: String, user: String, password: String): Connection {
        val kind = ProviderKind.NAVIDROME
        val credentials = try {
            session.navidromeCredentials(url, user, password)
        } catch (e: OpiumException) {
            return Connection.Failed(e.message ?: e.toString()).also { connections.getValue(kind).value = it }
        }
        val signOuts = session.signOuts(kind)
        val got = attempt(kind, signOuts) { session.connectNavidrome(credentials, signOuts) }
        if (got is Connection.Connected) {
            val kept = whileSignedIn(kind, signOuts) { vault.write(kind.vaultName, credentials) } ?: return signedOutMeanwhile(kind)
            kept.onFailure { return notKept(kind, it) }
            prefs.edit().putBoolean("enabled-${kind.keptName}", true).apply()
            // A session on its own API too, for the changes that need one
            // (a playlist's cover); kept with the rest, never the password.
            runCatching { openNavidromeSession(password) }
        }
        return got
    }

    /**
     * A session on the Navidrome server's own API, for `password`, kept with
     * the sign-in: whether the server gave it (a wrong password: no).
     */
    suspend fun openNavidromeSession(password: String): Boolean {
        val signOuts = session.signOuts(ProviderKind.NAVIDROME)
        val opened = session.navidromeOpenSession(password)
        if (opened) keepNavidrome(signOuts)
        return opened
    }

    /**
     * The Navidrome sign-in as it stands, its session renewed, kept in place of the last, unless
     * it was signed out of since its sign-outs were `signOuts` (by default, now). Not kept (the
     * Keystore failing), the last one stays, and is used at the next start.
     */
    fun keepNavidrome(signOuts: ULong = session.signOuts(ProviderKind.NAVIDROME)) {
        // Read before the check: after a sign-out there is none to read.
        val kept = session.navidromeKept() ?: return
        whileSignedIn(ProviderKind.NAVIDROME, signOuts) { vault.write(ProviderKind.NAVIDROME.vaultName, kept) }
            ?.onFailure { notRenewed("Navidrome", it) }
    }

    private fun keepSoundCloud(oauth: String, refresh: String?): Result<Unit> =
        vault.write(SOUNDCLOUD, JSONObject().put("oauth", oauth).put("refresh", refresh ?: JSONObject.NULL).toString())

    /**
     * SoundCloud renews its tokens as they expire: the new ones are kept. Not kept (the
     * Keystore failing), the last ones stay; if SoundCloud no longer takes them at the next
     * start, it asks to sign in again.
     */
    private val keeper = object : TokenKeeper {
        override fun keep(oauth: String, refresh: String?) {
            keepSoundCloud(oauth, refresh).onFailure { notRenewed("SoundCloud", it) }
        }
    }

    /** A sign-in renewed but not kept, said in the log: nothing else can tell. */
    private fun notRenewed(service: String, error: Throwable) {
        logWarning("$service: couldn't keep the renewed sign-in (${error.javaClass.simpleName}: ${error.message})")
    }

    private suspend fun connect(kind: ProviderKind): Connection {
        val state = connections.getValue(kind)
        // Before the vault is read: a sign-out after it voids what follows.
        val signOuts = session.signOuts(kind)
        val kept = when (val step = signInStep(vault.read(kind.vaultName))) {
            SignInStep.NotSignedIn -> return Connection.Off.also { state.value = it }
            // Gone for good (its key lost, as after a restore): signed out, and told so.
            SignInStep.SignInAgain -> {
                logWarning("$kind: the kept sign-in can't be read any more, and is deleted")
                vault.delete(kind.vaultName)
                return Connection.Failed("Sign in again").also { state.value = it }
            }
            // Not readable now: kept, and tried again with the network or at the next start.
            is SignInStep.TryLater -> {
                logWarning("$kind: couldn't read the kept sign-in (${step.why})")
                return Connection.Failed("Couldn’t read the sign-in kept on this phone (${step.why})").also { state.value = it }
            }
            is SignInStep.Use -> step.kept
        }
        return attempt(kind, signOuts) {
            when (kind) {
                ProviderKind.APPLE_MUSIC -> session.connectApple(kept, signOuts)
                ProviderKind.NAVIDROME -> session.connectNavidrome(kept, signOuts).also { keepNavidrome(signOuts) }
                ProviderKind.SOUND_CLOUD -> {
                    val json = JSONObject(kept)
                    session.connectSoundcloud(json.getString("oauth"), json.optString("refresh").takeIf { !json.isNull("refresh") && it.isNotEmpty() }, keeper, soundCloudWeb, signOuts)
                }
                ProviderKind.OPIUM -> error("Opium's playlists need no sign-in")
                ProviderKind.LOCAL -> error("the files need no sign-in")
            }
        }
    }

    /**
     * `sign` run to connect `kind`, its state shown as it goes. A sign-out since its sign-outs were
     * `signOuts` leaves it off, whatever `sign` ended with: the core put nothing back.
     */
    private suspend fun attempt(kind: ProviderKind, signOuts: ULong, sign: suspend () -> String): Connection {
        val state = connections.getValue(kind)
        state.value = Connection.Connecting
        val got = try {
            Connection.Connected(sign())
        } catch (e: OpiumException) {
            Connection.Failed(e.message ?: e.toString())
        } catch (e: kotlinx.coroutines.CancellationException) {
            // Called off midway: not left Connecting for good.
            state.value = if (session.signOuts(kind) != signOuts) Connection.Off else Connection.Failed("cancelled")
            throw e
        } catch (e: Exception) {
            // Unforeseen (a kept sign-in that doesn't parse, a fault in the core): failed, never
            // a crash. Its message is left out: it may quote the sign-in.
            logWarning("$kind: couldn't sign in (${e.javaClass.simpleName})")
            Connection.Failed("Couldn’t sign in (${e.javaClass.simpleName})")
        }
        // Signed out of meanwhile: off, as the sign-out left it.
        state.value = if (session.signOuts(kind) != signOuts) Connection.Off else got
        if (kind == ProviderKind.APPLE_MUSIC) {
            val profile = if (state.value is Connection.Connected) runCatching { session.appleProfile() }.getOrNull() else null
            // Asked before a sign-out, it is the account's that left: not shown.
            if (session.signOuts(kind) == signOuts) _appleProfile.value = profile
        }
        return state.value
    }

    private val ProviderKind.vaultName
        get() = when (this) {
            ProviderKind.APPLE_MUSIC -> APPLE
            ProviderKind.SOUND_CLOUD -> SOUNDCLOUD
            ProviderKind.NAVIDROME -> "navidrome"
            ProviderKind.OPIUM -> "opium"
            ProviderKind.LOCAL -> "local"
        }

    private companion object {
        const val APPLE = "apple-music"
        const val SOUNDCLOUD = "soundcloud"
    }
}
