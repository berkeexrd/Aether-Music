package com.aether.music.mobile

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Laptop
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.Smartphone
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.aether.music.mobile.data.AlbumDetail
import com.aether.music.mobile.data.AndroidAudioOutput
import com.aether.music.mobile.data.ArtistDetail
import com.aether.music.mobile.data.ConnectDeviceInfo
import com.aether.music.mobile.data.EqPreset
import com.aether.music.mobile.data.FriendActivity
import com.aether.music.mobile.data.HomeFeed
import com.aether.music.mobile.data.InnerTubeClient
import com.aether.music.mobile.data.LyricsResult
import com.aether.music.mobile.data.SearchResults
import com.aether.music.mobile.data.Track
import com.aether.music.mobile.data.UiStrings
import com.aether.music.mobile.data.stringsFor
import com.aether.music.mobile.ui.components.ConnectAndJamSheet
import com.aether.music.mobile.ui.components.EqualizerBottomSheet
import com.aether.music.mobile.ui.components.FloatingMiniPlayer
import com.aether.music.mobile.ui.components.NowPlayingDialog
import com.aether.music.mobile.ui.components.TrackOptionsSheet
import com.aether.music.mobile.ui.share.ShareCardStudioDialog
import com.aether.music.mobile.ui.share.ShareMode
import com.aether.music.mobile.ui.screens.ArtistDetailScreen
import com.aether.music.mobile.ui.screens.AuthScreen
import com.aether.music.mobile.ui.screens.CollectionDetailScreen
import com.aether.music.mobile.ui.screens.HomeScreen
import com.aether.music.mobile.ui.screens.LibraryScreen
import com.aether.music.mobile.ui.screens.ProfileScreen
import com.aether.music.mobile.ui.screens.SearchScreen
import com.aether.music.mobile.ui.screens.SettingsScreen
import com.aether.music.mobile.ui.theme.AetherColors
import com.aether.music.mobile.ui.theme.AetherMobileTheme
import com.aether.music.mobile.ui.theme.extractAccentFromArtwork
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private sealed interface NavRoute {
    data object Home : NavRoute
    data object Search : NavRoute
    data object Library : NavRoute
    data object Profile : NavRoute
    data object Settings : NavRoute
    data object Liked : NavRoute
    data object Auth : NavRoute
    data class PlaylistDetail(val playlistId: String) : NavRoute
    data class Album(val id: String) : NavRoute
    data class Artist(val id: String) : NavRoute
}

class MainActivity : ComponentActivity() {

    private val notifPermLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { /* optional notification permission for media controls */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        )
        if (Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            notifPermLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }

        val app = application as AetherApp
        setContent {
            AetherMobileTheme {
                AetherMobileRoot(app)
            }
        }
    }
}

@Composable
private fun AetherMobileRoot(app: AetherApp) {
    val store = app.libraryStore
    val repo = app.repository
    val player = app.playerController
    val jam = app.jamManager
    val connect = app.connectManager
    val cacheManager = app.cacheManager
    val scope = rememberCoroutineScope()
    val context = LocalContext.current

    val settings by store.settings.collectAsState()
    val strings = remember(settings.language) { stringsFor(settings.language) }
    val playerState by player.state.collectAsState()
    val cloudDevices by connect.devices.collectAsState()
    val jamRoom by jam.room.collectAsState()
    val jamStatus by jam.status.collectAsState()
    val jamError by jam.error.collectAsState()
    val likedTracks by store.likedTracks.collectAsState()
    val playlists by store.playlists.collectAsState()
    val recentTracks by store.recentTracks.collectAsState()
    val searchHistory by store.searchHistory.collectAsState()
    val userProfile by store.profile.collectAsState()
    val topArtists by store.topArtists.collectAsState()
    val authSession by store.authSession.collectAsState()
    val onboardingDone by store.onboardingDone.collectAsState()
    val likedIds = remember(likedTracks) { likedTracks.map { it.id }.toSet() }

    val snackbarHostState = remember { SnackbarHostState() }

    val photoPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent()
    ) { uri ->
        if (uri != null) {
            store.updateProfile(userProfile.displayName, userProfile.bio, uri)
            val bytes = store.readAvatarBytes(uri)
            if (authSession != null && bytes != null) {
                scope.launch {
                    runCatching { repo.updateCloudProfile(userProfile.displayName, userProfile.bio, bytes) }
                        .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Avatar sync failed") }
                }
            }
        }
    }

    val navStack = remember { mutableStateListOf<NavRoute>(NavRoute.Home) }
    val currentRoute = navStack.last()

    fun navigate(route: NavRoute) {
        if (currentRoute != route) navStack.add(route)
    }

    fun switchTab(tab: NavRoute) {
        navStack.clear()
        navStack.add(tab)
    }

    BackHandler(enabled = navStack.size > 1) {
        navStack.removeAt(navStack.lastIndex)
    }

    // Validate persisted session silently on boot & load Home
    var homeFeed by remember { mutableStateOf<HomeFeed?>(null) }
    var homeLoading by remember { mutableStateOf(true) }
    var homeError by remember { mutableStateOf<String?>(null) }
    var homeMoodQuery by remember { mutableStateOf<String?>(null) }
    var authLoading by remember { mutableStateOf(false) }
    var authError by remember { mutableStateOf<String?>(null) }
    var authInfo by remember { mutableStateOf<String?>(null) }
    var importBusy by remember { mutableStateOf(false) }
    var friendsList by remember { mutableStateOf<List<FriendActivity>>(emptyList()) }
    var userSearchResults by remember { mutableStateOf<List<FriendActivity>>(emptyList()) }

    fun loadHome(moodQuery: String? = homeMoodQuery) {
        homeMoodQuery = moodQuery
        scope.launch {
            homeLoading = true
            homeError = null
            runCatching {
                if (moodQuery.isNullOrBlank()) {
                    repo.getHome()
                } else {
                    val sr = repo.searchAll(moodQuery)
                    HomeFeed(
                        quickPicks = sr.tracks.take(8),
                        trending = sr.albums.take(10),
                        newReleases = emptyList(),
                        popular = sr.albums.drop(4),
                        recommended = emptyList()
                    )
                }
            }
                .onSuccess { homeFeed = it }
                .onFailure { homeError = it.localizedMessage ?: "Failed to load Home" }
            homeLoading = false
        }
    }

    LaunchedEffect(Unit) {
        launch { repo.warmup() }
        loadHome()
        if (authSession != null) {
            repo.refreshSession()
            repo.syncCloudLibrary()
            friendsList = repo.getFriends()
        }
    }

    LaunchedEffect(authSession?.userId) {
        connect.syncUser(authSession?.userId)
        connect.onReceivedTransfer = { title ->
            scope.launch { snackbarHostState.showSnackbar("PC -> $title") }
        }
    }

    LaunchedEffect(playerState.currentTrack?.id, playerState.isPlaying) {
        connect.updatePresence()
        while (playerState.isPlaying) {
            delay(3_000L)
            connect.updatePresence()
        }
    }

    LaunchedEffect(currentRoute, authSession?.token) {
        if (authSession == null) return@LaunchedEffect
        when (currentRoute) {
            NavRoute.Profile -> {
                repo.refreshSession()
                repo.syncCloudLibrary()
                friendsList = repo.getFriends()
            }
            NavRoute.Library -> {
                repo.syncCloudLibrary()
            }
            else -> Unit
        }
    }

    // Ambient accent from current track
    var ambientAccent by remember { mutableStateOf(Color(0xFF3E2D6B)) }
    LaunchedEffect(playerState.currentTrack?.artworkUrl) {
        ambientAccent = extractAccentFromArtwork(
            context,
            playerState.currentTrack?.artworkUrl,
            Color(0xFF3E2D6B)
        )
    }

    // Show player error snackbars
    LaunchedEffect(playerState.error) {
        val msg = playerState.error ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(msg)
        player.clearError()
    }

    // Search state
    var searchQuery by remember { mutableStateOf("") }
    var searchResults by remember { mutableStateOf<SearchResults?>(null) }
    var searching by remember { mutableStateOf(false) }
    var searchJob by remember { mutableStateOf<Job?>(null) }

    fun triggerSearch(q: String, immediate: Boolean = false) {
        searchQuery = q
        searchJob?.cancel()
        if (q.isBlank()) {
            searchResults = null
            searching = false
            return
        }
        searchJob = scope.launch {
            if (!immediate) delay(360)
            searching = true
            runCatching { repo.searchAll(q) }
                .onSuccess { searchResults = it }
                .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Search failed") }
            searching = false
        }
    }

    // Detail states
    var albumDetail by remember { mutableStateOf<AlbumDetail?>(null) }
    var albumLoading by remember { mutableStateOf(false) }
    LaunchedEffect(currentRoute) {
        val r = currentRoute as? NavRoute.Album ?: return@LaunchedEffect
        albumLoading = true
        albumDetail = null
        runCatching { repo.getAlbumDetail(r.id) }
            .onSuccess { albumDetail = it }
            .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Failed to load album") }
        albumLoading = false
    }

    var artistDetail by remember { mutableStateOf<ArtistDetail?>(null) }
    var artistLoading by remember { mutableStateOf(false) }
    LaunchedEffect(currentRoute) {
        val r = currentRoute as? NavRoute.Artist ?: return@LaunchedEffect
        artistLoading = true
        artistDetail = null
        runCatching { repo.getArtistDetail(r.id) }
            .onSuccess { artistDetail = it }
            .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Failed to load artist") }
        artistLoading = false
    }

    // Overlays
    var showNowPlaying by remember { mutableStateOf(false) }
    var showEqualizer by remember { mutableStateOf(false) }
    var showDevicesSheet by remember { mutableStateOf(false) }
    var audioOutputs by remember { mutableStateOf<List<AndroidAudioOutput>>(emptyList()) }
    var sheetTrack by remember { mutableStateOf<Track?>(null) }

    fun refreshDevicesSheet() {
        audioOutputs = player.listAudioOutputs()
        connect.updatePresence()
    }

    LaunchedEffect(showDevicesSheet) {
        if (showDevicesSheet) refreshDevicesSheet()
    }

    // Synced lyrics + Video Canvas cache for NowPlaying
    var lyricsResult by remember { mutableStateOf<LyricsResult?>(null) }
    var loadingLyrics by remember { mutableStateOf(false) }
    var canvasMedia by remember { mutableStateOf<InnerTubeClient.CanvasMedia?>(null) }
    var shareSession by remember { mutableStateOf<Triple<Track, ShareMode, Bitmap?>?>(null) }

    LaunchedEffect(playerState.currentTrack?.id, showNowPlaying) {
        val track = playerState.currentTrack
        if (!showNowPlaying || track == null) return@LaunchedEffect
        loadingLyrics = true
        launch {
            canvasMedia = runCatching { repo.getCanvas(track) }.getOrNull()
        }
        lyricsResult = runCatching { repo.getLyrics(track) }.getOrNull()
        loadingLyrics = false
    }

    // Cache stats
    var usedCacheBytes by remember { mutableLongStateOf(0L) }
    LaunchedEffect(currentRoute) {
        if (currentRoute == NavRoute.Settings || currentRoute == NavRoute.Profile) {
            usedCacheBytes = cacheManager.usedBytes()
        }
    }

    fun startRadioFrom(track: Track) {
        scope.launch {
            runCatching { repo.getRadioTracks(track.videoId) }
                .onSuccess { list ->
                    if (list.isNotEmpty()) {
                        player.playQueue(list, 0)
                        snackbarHostState.showSnackbar("${track.title} Radio")
                    }
                }
                .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Radio failed") }
        }
    }

    // Show onboarding / login on first open OR when explicitly opened via Profile
    if ((!onboardingDone && authSession == null) || currentRoute == NavRoute.Auth) {
        Box(modifier = Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
            AuthScreen(
                strings = strings,
                loading = authLoading,
                error = authError,
                infoMessage = authInfo,
                supabaseEnabled = repo.supabase.isEnabled,
                backendUrl = settings.backendUrl,
                onLogin = { u, p ->
                    scope.launch {
                        authLoading = true
                        authError = null
                        authInfo = null
                        runCatching { repo.login(u, p) }
                            .onSuccess {
                                if (currentRoute == NavRoute.Auth) navStack.removeAt(navStack.lastIndex)
                                friendsList = repo.getFriends()
                            }
                            .onFailure { authError = it.localizedMessage ?: "Login failed" }
                        authLoading = false
                    }
                },
                onRegister = { u, p, d, email ->
                    scope.launch {
                        authLoading = true
                        authError = null
                        authInfo = null
                        runCatching { repo.register(u, p, d, email) }
                            .onSuccess { outcome ->
                                if (outcome.confirmationRequired) {
                                    authInfo = strings.confirmEmailSent
                                } else {
                                    if (currentRoute == NavRoute.Auth) navStack.removeAt(navStack.lastIndex)
                                }
                            }
                            .onFailure { authError = it.localizedMessage ?: "Registration failed" }
                        authLoading = false
                    }
                },
                onContinueOffline = {
                    store.markOnboardingDone()
                    if (currentRoute == NavRoute.Auth) navStack.removeAt(navStack.lastIndex)
                }
            )
        }
        return
    }

    Scaffold(
        containerColor = AetherColors.BgVoid,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        bottomBar = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            0.0f to Color.Transparent,
                            0.45f to Color(0xCC09090D),
                            1.0f to Color(0xF508080B)
                        )
                    )
                    .navigationBarsPadding()
            ) {
                var latchedRemoteId by remember { mutableStateOf<String?>(null) }
                LaunchedEffect(playerState.isPlaying) {
                    if (playerState.isPlaying) latchedRemoteId = null
                }
                val playingRemote = cloudDevices.firstOrNull { it.playing && it.track != null }
                LaunchedEffect(playingRemote?.deviceId) {
                    if (playingRemote != null && !playerState.isPlaying) {
                        latchedRemoteId = playingRemote.deviceId
                    }
                }
                val activeRemote = if (!playerState.isPlaying) {
                    playingRemote ?: latchedRemoteId?.let { id ->
                        cloudDevices.firstOrNull { it.deviceId == id && it.track != null }
                    }
                } else null
                if (activeRemote != null) {
                    Surface(
                        color = Color(0xFF14241D),
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, Color(0x553FB984)),
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 4.dp)
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Icon(
                                if (activeRemote.kind.equals("mobile", true)) Icons.Rounded.Smartphone else Icons.Rounded.Laptop,
                                contentDescription = null,
                                tint = AetherColors.AccentGreen,
                                modifier = Modifier.size(18.dp)
                            )
                            Spacer(Modifier.width(8.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    if (activeRemote.playing) "${activeRemote.name} üzerinde çalıyor" else "${activeRemote.name} · Duraklatıldı",
                                    color = AetherColors.AccentGreen,
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 11.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    "${activeRemote.track?.title ?: ""} • ${activeRemote.track?.artist ?: ""}",
                                    color = Color.White,
                                    fontWeight = FontWeight.Medium,
                                    fontSize = 12.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            IconButton(
                                onClick = { connect.sendRemoteCommand(activeRemote.deviceId, "toggle_play") },
                                modifier = Modifier.size(32.dp)
                            ) {
                                Icon(
                                    if (activeRemote.playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                    contentDescription = null,
                                    tint = Color.White,
                                    modifier = Modifier.size(19.dp)
                                )
                            }
                            IconButton(
                                onClick = { connect.sendRemoteCommand(activeRemote.deviceId, "next") },
                                modifier = Modifier.size(32.dp)
                            ) {
                                Icon(
                                    Icons.Rounded.SkipNext,
                                    contentDescription = null,
                                    tint = Color.White,
                                    modifier = Modifier.size(19.dp)
                                )
                            }
                            TextButton(
                                onClick = {
                                    connect.takeOverFrom(activeRemote)
                                    scope.launch { snackbarHostState.showSnackbar("Bu cihaza alındı") }
                                },
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                            ) {
                                Text("Burada", color = AetherColors.AccentGreen, fontWeight = FontWeight.Bold, fontSize = 11.5.sp)
                            }
                        }
                    }
                }

                if (playerState.currentTrack != null) {
                    FloatingMiniPlayer(
                        state = playerState,
                        progressFlow = player.progress,
                        isLiked = playerState.currentTrack!!.id in likedIds,
                        accentColor = ambientAccent,
                        onExpand = { showNowPlaying = true },
                        onTogglePlay = { player.togglePlayPause() },
                        onToggleLike = { playerState.currentTrack?.let { tr -> scope.launch { repo.toggleLikeSynced(tr) } } },
                        onNext = { player.skipNext() },
                        onPrev = { player.skipPrev() }
                    )
                }

                LiquidGlassBottomDock(
                    currentRoute = currentRoute,
                    strings = strings,
                    onSelectTab = ::switchTab
                )
            }
        }
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .padding(top = innerPadding.calculateTopPadding() * 0f)
        ) {
            when (val r = currentRoute) {
                NavRoute.Home -> HomeScreen(
                    feed = homeFeed,
                    loading = homeLoading,
                    error = homeError,
                    profile = userProfile,
                    activeTrackId = playerState.currentTrack?.id,
                    recentTracks = recentTracks,
                    strings = strings,
                    ambientTint = ambientAccent,
                    onRefresh = { loadHome(homeMoodQuery) },
                    onSelectMood = { q -> loadHome(q) },
                    onPlayTrack = { t, q -> player.playTrack(t, q) },
                    onOpenAlbum = { id -> navigate(NavRoute.Album(id)) },
                    onOpenProfile = { switchTab(NavRoute.Profile) },
                    onOpenSettings = { navigate(NavRoute.Settings) },
                    onRetry = { loadHome(homeMoodQuery) }
                )

                NavRoute.Search -> SearchScreen(
                    query = searchQuery,
                    results = searchResults,
                    searching = searching,
                    history = searchHistory,
                    language = settings.language,
                    activeTrackId = playerState.currentTrack?.id,
                    likedIds = likedIds,
                    strings = strings,
                    onQueryChange = { triggerSearch(it, immediate = false) },
                    onSubmitQuery = { triggerSearch(it, immediate = true) },
                    onRemoveHistory = { store.removeSearchHistoryItem(it) },
                    onPickGenre = { g -> triggerSearch(g.query, immediate = true) },
                    onPlayTrack = { t, q -> player.playTrack(t, q) },
                    onToggleLike = { t -> scope.launch { repo.toggleLikeSynced(t) } },
                    onMoreTrack = { sheetTrack = it },
                    onOpenAlbum = { navigate(NavRoute.Album(it)) },
                    onOpenArtist = { navigate(NavRoute.Artist(it)) }
                )

                NavRoute.Library -> LibraryScreen(
                    likedTracks = likedTracks,
                    playlists = playlists,
                    recentTracks = recentTracks,
                    activeTrackId = playerState.currentTrack?.id,
                    strings = strings,
                    busyImport = importBusy,
                    onCreatePlaylist = { name ->
                        scope.launch {
                            runCatching { repo.createPlaylistSynced(name) }
                                .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Hata") }
                        }
                    },
                    onImportPlaylist = { url, customName ->
                        scope.launch {
                            importBusy = true
                            runCatching { repo.importPlaylistUrl(url, customName) }
                                .onSuccess { res ->
                                    snackbarHostState.showSnackbar("${res.playlist.name} (${res.matchedCount})")
                                    navigate(NavRoute.PlaylistDetail(res.playlist.id))
                                }
                                .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Import failed") }
                            importBusy = false
                        }
                    },
                    onJoinByCode = { code ->
                        scope.launch {
                            runCatching { repo.joinPlaylistByCode(code) }
                                .onSuccess { pl ->
                                    snackbarHostState.showSnackbar(pl.name)
                                    navigate(NavRoute.PlaylistDetail(pl.id))
                                }
                                .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Kod geçersiz") }
                        }
                    },
                    onDeletePlaylist = { pid -> scope.launch { repo.deletePlaylistSynced(pid) } },
                    onOpenPlaylist = { navigate(NavRoute.PlaylistDetail(it)) },
                    onOpenLiked = { navigate(NavRoute.Liked) },
                    onPlayTrack = { t, q -> player.playTrack(t, q) },
                    onToggleLike = { t -> scope.launch { repo.toggleLikeSynced(t) } },
                    onMoreTrack = { sheetTrack = it }
                )

                NavRoute.Profile -> ProfileScreen(
                    profile = userProfile,
                    authSession = authSession,
                    friends = friendsList,
                    userSearchResults = userSearchResults,
                    topArtists = topArtists,
                    recentTracks = recentTracks,
                    likedCount = likedTracks.size,
                    playlistsCount = playlists.size,
                    likedIds = likedIds,
                    activeTrackId = playerState.currentTrack?.id,
                    strings = strings,
                    onUpdateProfile = { name, bio ->
                        store.updateProfile(name, bio)
                        if (authSession != null) {
                            scope.launch {
                                runCatching { repo.updateCloudProfile(name, bio) }
                                    .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Sync failed") }
                            }
                        }
                    },
                    onPickPhoto = { photoPicker.launch("image/*") },
                    onOpenLogin = {
                        authError = null
                        authInfo = null
                        navigate(NavRoute.Auth)
                    },
                    onSignOut = {
                        store.setAuthSession(null)
                        friendsList = emptyList()
                    },
                    onSearchUsers = { q ->
                        scope.launch {
                            userSearchResults = if (q.isBlank()) emptyList() else repo.searchUsers(q)
                        }
                    },
                    onToggleFollow = { target ->
                        scope.launch {
                            runCatching { repo.setFollow(target.id, !target.isFollowing) }
                            friendsList = repo.getFriends()
                        }
                    },
                    onOpenDevices = { showDevicesSheet = true },
                    onOpenSettings = { navigate(NavRoute.Settings) },
                    onOpenArtist = { aid -> navigate(NavRoute.Artist(aid)) },
                    onPlayTrack = { t, q -> player.playTrack(t, q) },
                    onToggleLike = { t -> scope.launch { repo.toggleLikeSynced(t) } },
                    onMoreTrack = { sheetTrack = it }
                )

                NavRoute.Settings -> SettingsScreen(
                    settings = settings,
                    strings = strings,
                    usedCacheBytes = usedCacheBytes,
                    onBack = { if (navStack.size > 1) navStack.removeAt(navStack.lastIndex) },
                    onUpdateSettings = { store.updateSettings(it) },
                    onOpenEqualizer = { showEqualizer = true },
                    onClearCache = {
                        cacheManager.clearCache()
                        usedCacheBytes = 0L
                        scope.launch { snackbarHostState.showSnackbar(strings.cacheCleared) }
                    }
                )

                NavRoute.Liked -> CollectionDetailScreen(
                    title = strings.likedSongs,
                    subtitle = "${likedTracks.size} ${strings.songs.lowercase()}",
                    artworkUrl = likedTracks.firstOrNull()?.artworkUrl,
                    tracks = likedTracks,
                    loading = false,
                    activeTrackId = playerState.currentTrack?.id,
                    likedIds = likedIds,
                    strings = strings,
                    onBack = { navStack.removeAt(navStack.lastIndex) },
                    onPlayAll = { shuffle ->
                        val list = if (shuffle) likedTracks.shuffled() else likedTracks
                        player.playQueue(list, 0)
                    },
                    onPlayTrack = { t, q -> player.playTrack(t, q) },
                    onToggleLike = { t -> scope.launch { repo.toggleLikeSynced(t) } },
                    onMoreTrack = { sheetTrack = it }
                )

                is NavRoute.PlaylistDetail -> {
                    val pl = playlists.find { it.id == r.playlistId }
                    val list = pl?.tracks ?: emptyList()
                    CollectionDetailScreen(
                        title = pl?.name ?: "Playlist",
                        subtitle = pl?.ownerName?.let { "$it • ${list.size} ${strings.songs.lowercase()}" }
                            ?: "${list.size} ${strings.songs.lowercase()}",
                        artworkUrl = list.firstOrNull()?.artworkUrl,
                        tracks = list,
                        loading = false,
                        activeTrackId = playerState.currentTrack?.id,
                        likedIds = likedIds,
                        strings = strings,
                        playlist = pl,
                        onToggleVisibility = { pub ->
                            pl?.let { p ->
                                scope.launch {
                                    runCatching { repo.setPlaylistVisibility(p.id, pub) }
                                        .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Hata") }
                                }
                            }
                        },
                        onRegenerateInvite = {
                            pl?.let { p ->
                                scope.launch {
                                    runCatching { repo.regeneratePlaylistInvite(p.id) }
                                        .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Hata") }
                                }
                            }
                        },
                        onInviteUser = { handle, role ->
                            pl?.let { p ->
                                scope.launch {
                                    runCatching { repo.inviteCollaborator(p.id, handle, role) }
                                        .onSuccess { snackbarHostState.showSnackbar("@${handle.removePrefix("@")} davet edildi") }
                                        .onFailure { snackbarHostState.showSnackbar(it.localizedMessage ?: "Davet başarısız") }
                                }
                            }
                        },
                        onRemoveCollaborator = { uid ->
                            pl?.let { p ->
                                scope.launch {
                                    runCatching { repo.removeCollaborator(p.id, uid) }
                                }
                            }
                        },
                        onBack = { navStack.removeAt(navStack.lastIndex) },
                        onPlayAll = { shuffle ->
                            player.playQueue(if (shuffle) list.shuffled() else list, 0)
                        },
                        onPlayTrack = { t, q -> player.playTrack(t, q) },
                        onToggleLike = { t -> scope.launch { repo.toggleLikeSynced(t) } },
                        onMoreTrack = { sheetTrack = it }
                    )
                }

                is NavRoute.Album -> CollectionDetailScreen(
                    title = albumDetail?.album?.title ?: "...",
                    subtitle = albumDetail?.album?.artist ?: "",
                    artworkUrl = albumDetail?.album?.artworkUrl,
                    tracks = albumDetail?.tracks ?: emptyList(),
                    loading = albumLoading,
                    activeTrackId = playerState.currentTrack?.id,
                    likedIds = likedIds,
                    strings = strings,
                    onBack = { navStack.removeAt(navStack.lastIndex) },
                    onPlayAll = { shuffle ->
                        val tracks = albumDetail?.tracks ?: return@CollectionDetailScreen
                        player.playQueue(if (shuffle) tracks.shuffled() else tracks, 0)
                    },
                    onStartRadio = {
                        albumDetail?.tracks?.firstOrNull()?.let(::startRadioFrom)
                    },
                    onPlayTrack = { t, q -> player.playTrack(t, q) },
                    onToggleLike = { t -> scope.launch { repo.toggleLikeSynced(t) } },
                    onMoreTrack = { sheetTrack = it }
                )

                is NavRoute.Artist -> ArtistDetailScreen(
                    detail = artistDetail,
                    loading = artistLoading,
                    activeTrackId = playerState.currentTrack?.id,
                    likedIds = likedIds,
                    strings = strings,
                    onBack = { navStack.removeAt(navStack.lastIndex) },
                    onPlayTrack = { t, q -> player.playTrack(t, q) },
                    onOpenAlbum = { navigate(NavRoute.Album(it)) },
                    onToggleLike = { t -> scope.launch { repo.toggleLikeSynced(t) } },
                    onMoreTrack = { sheetTrack = it }
                )

                NavRoute.Auth -> Unit
            }
        }
    }

    sheetTrack?.let { tr ->
        TrackOptionsSheet(
            track = tr,
            strings = strings,
            isLiked = tr.id in likedIds,
            playlists = playlists,
            onDismiss = { sheetTrack = null },
            onToggleLike = { scope.launch { repo.toggleLikeSynced(tr) } },
            onAddToQueue = { player.addToQueue(listOf(tr)) },
            onStartRadio = { startRadioFrom(tr) },
            onAddToPlaylist = { pid -> scope.launch { repo.addTrackToPlaylistSynced(pid, tr) } },
            onCreateAndAdd = { name ->
                scope.launch {
                    val created = runCatching { repo.createPlaylistSynced(name) }.getOrElse { store.createPlaylist(name) }
                    repo.addTrackToPlaylistSynced(created.id, tr)
                }
            },
            onRemoveFromPlaylist = (currentRoute as? NavRoute.PlaylistDetail)?.let { plRoute ->
                { scope.launch { repo.removeTrackFromPlaylistSynced(plRoute.playlistId, tr.id) } }
            },
            onOpenArtist = { aid -> navigate(NavRoute.Artist(aid)) },
            onShare = {
                val liveFrame: Bitmap? = null
                shareSession = Triple(tr, ShareMode.TRACK, liveFrame)
            }
        )
    }

    if (showNowPlaying && playerState.currentTrack != null) {
        val activeTr = playerState.currentTrack!!
        NowPlayingDialog(
            state = playerState,
            progressFlow = player.progress,
            settings = settings,
            strings = strings,
            isLiked = activeTr.id in likedIds,
            lyrics = lyricsResult,
            loadingLyrics = loadingLyrics,
            onDismiss = { showNowPlaying = false },
            onTogglePlay = { player.togglePlayPause() },
            onSeekTo = { player.seekTo(it) },
            onNext = { player.skipNext() },
            onPrev = { player.skipPrev() },
            onMixNext = { player.mixNext() },
            onToggleShuffle = { player.toggleShuffle() },
            onCycleRepeat = { player.cycleRepeat() },
            onToggleLike = { scope.launch { repo.toggleLikeSynced(activeTr) } },
            onStartRadio = { startRadioFrom(activeTr) },
            onOpenEqualizer = { showEqualizer = true },
            onOpenDevices = { showDevicesSheet = true },
            onOpenArtist = { aid -> navigate(NavRoute.Artist(aid)) },
            onJumpQueueIndex = { idx -> player.playQueue(playerState.queue, idx) },
            onRemoveQueueIndex = { idx -> player.removeFromQueue(idx) },
            canvasMedia = canvasMedia?.takeIf { it.videoId == activeTr.videoId },
            httpClient = repo.httpClient,
            onShare = { mode, frame ->
                shareSession = Triple(activeTr, mode, frame)
            }
        )
    }

    shareSession?.let { (shareTrack, initialMode, frameBmp) ->
        val isCurrent = playerState.currentTrack?.id == shareTrack.id
        ShareCardStudioDialog(
            track = shareTrack,
            httpClient = repo.httpClient,
            lyrics = if (isCurrent) lyricsResult else null,
            canvasMedia = if (isCurrent) canvasMedia?.takeIf { it.videoId == shareTrack.videoId } else null,
            liveCanvasFrame = frameBmp,
            initialMode = initialMode,
            currentProgressMs = if (isCurrent) player.progress.value.progressMs else 0L,
            durationMs = if (isCurrent) player.progress.value.durationMs else (shareTrack.durationSec * 1000.0).toLong(),
            onFetchLyricsIfMissing = { repo.getLyrics(shareTrack) },
            onFetchCanvasIfMissing = { repo.getCanvas(shareTrack) },
            onDismiss = { shareSession = null }
        )
    }

    if (showDevicesSheet) {
        ConnectAndJamSheet(
            strings = strings,
            outputs = audioOutputs,
            connectDevices = cloudDevices,
            hasActiveTrack = playerState.currentTrack != null,
            jamRoom = jamRoom,
            jamStatus = jamStatus,
            jamError = jamError,
            onDismiss = { showDevicesSheet = false },
            onRefreshDevices = { refreshDevicesSheet() },
            onSelectOutput = { id ->
                player.selectAudioOutput(id)
                audioOutputs = player.listAudioOutputs()
            },
            onTransferToDevice = { dev ->
                val tr = playerState.currentTrack ?: return@ConnectAndJamSheet
                val ok = connect.transferTo(
                    targetDeviceId = dev.deviceId,
                    track = tr,
                    positionSec = player.progress.value.progressMs / 1000.0
                )
                if (ok) {
                    if (playerState.isPlaying) player.togglePlayPause()
                    showDevicesSheet = false
                    scope.launch { snackbarHostState.showSnackbar("-> ${dev.name}") }
                } else {
                    scope.launch { snackbarHostState.showSnackbar("Transfer için giriş yapmalısın") }
                }
            },
            onCreateJam = { jam.createRoom(userProfile.displayName) },
            onJoinJam = { code -> jam.joinRoom(code, userProfile.displayName) },
            onLeaveJam = { jam.leaveRoom() }
        )
    }

    if (showEqualizer) {
        EqualizerBottomSheet(
            settings = settings,
            strings = strings,
            onDismiss = { showEqualizer = false },
            onToggleEnabled = { en -> store.updateSettings { it.copy(eqEnabled = en) } },
            onToggleBassBoost = { bb -> store.updateSettings { it.copy(bassBoost = bb) } },
            onSelectPreset = { preset ->
                store.updateSettings { it.copy(eqEnabled = true, eqPreset = preset, eqBands = preset.bandsDb) }
            },
            onBandChange = { idx, db ->
                store.updateSettings { cur ->
                    val next = cur.eqBands.toMutableList()
                    if (idx in next.indices) next[idx] = db
                    cur.copy(eqEnabled = true, eqPreset = EqPreset.CUSTOM, eqBands = next)
                }
            }
        )
    }
}

@Composable
private fun LiquidGlassBottomDock(
    currentRoute: NavRoute,
    strings: UiStrings,
    onSelectTab: (NavRoute) -> Unit
) {
    val items = listOf(
        Triple(NavRoute.Home, strings.navHome, Icons.Rounded.Home),
        Triple(NavRoute.Search, strings.navSearch, Icons.Rounded.Search),
        Triple(NavRoute.Library, strings.navLibrary, Icons.Rounded.LibraryMusic),
        Triple(NavRoute.Profile, strings.navProfile, Icons.Rounded.Person)
    )
    val shape = RoundedCornerShape(28.dp)

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 6.dp)
            .shadow(18.dp, shape)
            .clip(shape)
            .background(
                Brush.verticalGradient(
                    listOf(Color(0xEB1E1E28), Color(0xF2121218))
                )
            )
            .border(
                width = 1.dp,
                brush = Brush.verticalGradient(
                    listOf(Color.White.copy(alpha = 0.24f), Color.White.copy(alpha = 0.05f))
                ),
                shape = shape
            )
            .heightIn(min = 66.dp)
            .padding(horizontal = 6.dp, vertical = 5.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceEvenly
        ) {
            items.forEach { (route, label, icon) ->
                val selected = currentRoute == route ||
                    (route == NavRoute.Library && (currentRoute == NavRoute.Liked || currentRoute is NavRoute.PlaylistDetail))
                LiquidGlassTabItem(
                    icon = icon,
                    label = label,
                    selected = selected,
                    onClick = { onSelectTab(route) },
                    modifier = Modifier.weight(1f)
                )
            }
        }
    }
}

@Composable
private fun LiquidGlassTabItem(
    icon: ImageVector,
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val contentColor by animateColorAsState(
        targetValue = if (selected) Color.White else Color(0xFF9396A5),
        animationSpec = tween(220),
        label = "tabColor"
    )
    val spotlightColor by animateColorAsState(
        targetValue = if (selected) Color.White.copy(alpha = 0.13f) else Color.Transparent,
        animationSpec = tween(220),
        label = "tabSpotlight"
    )
    val itemShape = RoundedCornerShape(22.dp)

    Column(
        modifier = modifier
            .heightIn(min = 54.dp)
            .clip(itemShape)
            .background(spotlightColor)
            .clickable(onClick = onClick)
            .padding(horizontal = 4.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = contentColor,
            modifier = Modifier.size(21.dp)
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = label,
            color = contentColor,
            fontSize = 11.sp,
            lineHeight = 13.sp,
            style = LocalTextStyle.current.copy(
                platformStyle = PlatformTextStyle(includeFontPadding = false)
            ),
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            maxLines = 1
        )
    }
}
