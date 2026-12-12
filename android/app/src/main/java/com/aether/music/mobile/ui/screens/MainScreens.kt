package com.aether.music.mobile.ui.screens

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
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Group
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.PersonAdd
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Public
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import com.aether.music.mobile.data.AlbumItem
import com.aether.music.mobile.data.AppLanguage
import com.aether.music.mobile.data.ArtistDetail
import com.aether.music.mobile.data.ArtistItem
import com.aether.music.mobile.data.DEFAULT_GENRES
import com.aether.music.mobile.data.GenreCategory
import com.aether.music.mobile.data.HomeFeed
import com.aether.music.mobile.data.PlaylistModel
import com.aether.music.mobile.data.SearchResults
import com.aether.music.mobile.data.Track
import com.aether.music.mobile.data.UiStrings
import com.aether.music.mobile.data.UserProfile
import com.aether.music.mobile.ui.components.AlbumCard
import com.aether.music.mobile.ui.components.ArtworkImage
import com.aether.music.mobile.ui.components.QuickPickTile
import com.aether.music.mobile.ui.components.SectionHeader
import com.aether.music.mobile.ui.components.TrackRow
import com.aether.music.mobile.ui.theme.AetherColors

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(
    feed: HomeFeed?,
    loading: Boolean,
    error: String?,
    profile: UserProfile,
    activeTrackId: String?,
    recentTracks: List<Track>,
    strings: UiStrings,
    ambientTint: Color,
    onRefresh: () -> Unit,
    onSelectMood: (String?) -> Unit,
    onPlayTrack: (Track, List<Track>) -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenProfile: () -> Unit,
    onOpenSettings: () -> Unit,
    onRetry: () -> Unit
) {
    var selectedChip by remember { mutableStateOf("all") }

    PullToRefreshBox(
        isRefreshing = loading,
        onRefresh = onRefresh,
        modifier = Modifier.fillMaxSize()
    ) {
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        0.0f to ambientTint.copy(alpha = 0.28f),
                        0.26f to AetherColors.BgVoid,
                        1.0f to AetherColors.BgVoid
                    )
                ),
            contentPadding = PaddingValues(bottom = 152.dp)
        ) {
            // Spotify-authentic sticky-style top row: Avatar + Filter Pills + Settings
            item {
                val chips = listOf(
                    "all" to (strings.chipAll to ""),
                    "tr" to (strings.chipTurkish to "turkish hits pop"),
                    "chill" to (strings.chipChill to "chill lofi beats"),
                    "workout" to (strings.chipWorkout to "workout gym energy"),
                    "focus" to (strings.chipFocus to "deep focus ambient")
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 16.dp, end = 14.dp, top = 12.dp, bottom = 12.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    // User avatar circle
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(CircleShape)
                            .border(1.dp, Color.White.copy(alpha = 0.16f), CircleShape)
                            .background(AetherColors.AccentViolet)
                            .clickable(onClick = onOpenProfile),
                        contentAlignment = Alignment.Center
                    ) {
                        if (!profile.avatarUri.isNullOrBlank()) {
                            AsyncImage(
                                model = profile.avatarUri,
                                contentDescription = null,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize()
                            )
                        } else {
                            Text(
                                text = profile.displayName.take(1).uppercase(),
                                color = Color.White,
                                fontWeight = FontWeight.ExtraBold,
                                fontSize = 15.sp
                            )
                        }
                    }

                    Spacer(Modifier.width(10.dp))

                    LazyRow(
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(end = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        items(chips) { (id, pair) ->
                            val (label, query) = pair
                            val active = selectedChip == id
                            Surface(
                                color = if (active) AetherColors.AccentGreen else Color(0xFF1F1F28),
                                shape = CircleShape,
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .border(
                                        width = 1.dp,
                                        color = if (active) Color.Transparent else Color.White.copy(alpha = 0.08f),
                                        shape = CircleShape
                                    )
                                    .clickable {
                                        selectedChip = id
                                        onSelectMood(if (id == "all") null else query)
                                    }
                            ) {
                                Text(
                                    text = label,
                                    color = if (active) Color.Black else Color.White,
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 7.dp)
                                )
                            }
                        }
                    }

                    Spacer(Modifier.width(8.dp))

                    // Dedicated Liquid Glass pill for Settings so chips never collide with it
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(CircleShape)
                            .background(Color(0xCC1E1E28))
                            .border(1.dp, Color.White.copy(alpha = 0.14f), CircleShape)
                            .clickable(onClick = onOpenSettings),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Settings,
                            contentDescription = strings.navSettings,
                            tint = Color.White,
                            modifier = Modifier.size(19.dp)
                        )
                    }
                }
            }

            if (error != null && feed == null) {
                item {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(32.dp),
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        Text(error, color = AetherColors.TextSecondary)
                        Spacer(Modifier.height(12.dp))
                        Button(onClick = onRetry) { Text(strings.retry) }
                    }
                }
            }

            val quickList = (recentTracks.take(4) + (feed?.quickPicks ?: emptyList()))
                .distinctBy { it.videoId }
                .take(8)

            if (quickList.isNotEmpty()) {
                val pairs = quickList.chunked(2)
                items(pairs) { pair ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        QuickPickTile(
                            track = pair[0],
                            isActive = pair[0].id == activeTrackId,
                            onClick = { onPlayTrack(pair[0], quickList) },
                            modifier = Modifier.weight(1f)
                        )
                        if (pair.size > 1) {
                            QuickPickTile(
                                track = pair[1],
                                isActive = pair[1].id == activeTrackId,
                                onClick = { onPlayTrack(pair[1], quickList) },
                                modifier = Modifier.weight(1f)
                            )
                        } else {
                            Spacer(Modifier.weight(1f))
                        }
                    }
                }
            }

            if (!feed?.recommended.isNullOrEmpty()) {
                item { SectionHeader(strings.recommendedForYou) }
                item { AlbumShelfRow(albums = feed!!.recommended, onOpenAlbum = onOpenAlbum) }
            }

            if (!feed?.trending.isNullOrEmpty()) {
                item { SectionHeader(strings.trendingNow) }
                item { AlbumShelfRow(albums = feed!!.trending, onOpenAlbum = onOpenAlbum) }
            }

            if (!feed?.newReleases.isNullOrEmpty()) {
                item { SectionHeader(strings.newReleases) }
                item { AlbumShelfRow(albums = feed!!.newReleases, onOpenAlbum = onOpenAlbum) }
            }

            if (!feed?.popular.isNullOrEmpty()) {
                item { SectionHeader(strings.popularPlaylists) }
                item { AlbumShelfRow(albums = feed!!.popular, onOpenAlbum = onOpenAlbum) }
            }
        }
    }
}

@Composable
private fun AlbumShelfRow(albums: List<AlbumItem>, onOpenAlbum: (String) -> Unit) {
    LazyRow(
        contentPadding = PaddingValues(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        items(albums, key = { it.id }) { alb ->
            AlbumCard(album = alb, onClick = { onOpenAlbum(alb.id) })
        }
    }
}

@Composable
fun SearchScreen(
    query: String,
    results: SearchResults?,
    searching: Boolean,
    history: List<String>,
    language: AppLanguage,
    activeTrackId: String?,
    likedIds: Set<String>,
    strings: UiStrings,
    onQueryChange: (String) -> Unit,
    onSubmitQuery: (String) -> Unit,
    onRemoveHistory: (String) -> Unit,
    onPickGenre: (GenreCategory) -> Unit,
    onPlayTrack: (Track, List<Track>) -> Unit,
    onToggleLike: (Track) -> Unit,
    onMoreTrack: (Track) -> Unit,
    onOpenAlbum: (String) -> Unit,
    onOpenArtist: (String) -> Unit
) {
    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(AetherColors.BgVoid),
        contentPadding = PaddingValues(bottom = 152.dp)
    ) {
        item {
            Text(
                text = strings.navSearch,
                fontSize = 24.sp,
                fontWeight = FontWeight.ExtraBold,
                color = Color.White,
                modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 10.dp)
            )
        }

        // High-contrast Spotify-style white search bar when idle / clean filled pill
        item {
            OutlinedTextField(
                value = query,
                onValueChange = onQueryChange,
                singleLine = true,
                placeholder = {
                    Text(
                        strings.searchPlaceholder,
                        color = Color(0xFF3E3E48),
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 14.sp
                    )
                },
                leadingIcon = {
                    Icon(Icons.Rounded.Search, contentDescription = null, tint = Color(0xFF141418))
                },
                trailingIcon = {
                    if (query.isNotEmpty()) {
                        IconButton(onClick = { onQueryChange("") }) {
                            Icon(Icons.Rounded.Close, contentDescription = null, tint = Color(0xFF141418))
                        }
                    }
                },
                shape = RoundedCornerShape(8.dp),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedContainerColor = Color.White,
                    unfocusedContainerColor = Color(0xFFF3F4F6),
                    focusedBorderColor = Color.Transparent,
                    unfocusedBorderColor = Color.Transparent,
                    focusedTextColor = Color(0xFF111116),
                    unfocusedTextColor = Color(0xFF111116),
                    cursorColor = Color(0xFF111116)
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp)
            )
        }

        if (searching) {
            item {
                Box(modifier = Modifier.fillMaxWidth().padding(28.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = AetherColors.AccentGreen)
                }
            }
        }

        if (query.isBlank()) {
            if (history.isNotEmpty()) {
                item { SectionHeader(strings.recentSearches) }
                items(history.take(5)) { itemQuery ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onSubmitQuery(itemQuery) }
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(Icons.Rounded.History, contentDescription = null, tint = AetherColors.TextMuted)
                        Spacer(Modifier.width(12.dp))
                        Text(itemQuery, color = Color.White, modifier = Modifier.weight(1f), fontSize = 15.sp)
                        IconButton(onClick = { onRemoveHistory(itemQuery) }, modifier = Modifier.size(30.dp)) {
                            Icon(Icons.Rounded.Close, contentDescription = null, tint = AetherColors.TextMuted, modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }

            item { SectionHeader(strings.browseGenres) }
            val genreRows = DEFAULT_GENRES.chunked(2)
            items(genreRows) { rowGenres ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 5.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    rowGenres.forEach { genre ->
                        val title = if (language == AppLanguage.TR) genre.nameTr else genre.nameEn
                        val base = Color(genre.colorHex)
                        Surface(
                            modifier = Modifier
                                .weight(1f)
                                .height(92.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .clickable { onPickGenre(genre) },
                            color = base,
                            shape = RoundedCornerShape(8.dp)
                        ) {
                            Box(modifier = Modifier.fillMaxSize()) {
                                // Spotify-style tilted mini-card accent at bottom-right
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.BottomEnd)
                                        .offset(x = 12.dp, y = 8.dp)
                                        .size(58.dp)
                                        .graphicsLayer { rotationZ = 22f }
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(Color.Black.copy(alpha = 0.25f)),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.MusicNote,
                                        contentDescription = null,
                                        tint = Color.White.copy(alpha = 0.85f),
                                        modifier = Modifier.size(28.dp)
                                    )
                                }
                                Text(
                                    text = title,
                                    color = Color.White,
                                    fontWeight = FontWeight.ExtraBold,
                                    fontSize = 15.sp,
                                    lineHeight = 19.sp,
                                    maxLines = 2,
                                    modifier = Modifier
                                        .padding(12.dp)
                                        .fillMaxWidth(0.76f)
                                )
                            }
                        }
                    }
                    if (rowGenres.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        } else if (results != null) {
            val topTrack = results.tracks.firstOrNull()
            if (topTrack != null) {
                item { SectionHeader(strings.topResult) }
                item {
                    Surface(
                        color = AetherColors.BgSurface,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .clickable { onPlayTrack(topTrack, results.tracks) }
                    ) {
                        Row(
                            modifier = Modifier.padding(14.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            ArtworkImage(url = topTrack.artworkUrl, size = 70.dp, cornerRadius = 8.dp)
                            Spacer(Modifier.width(14.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(topTrack.title, fontSize = 17.5.sp, fontWeight = FontWeight.Bold, color = Color.White, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(topTrack.artist, fontSize = 13.5.sp, color = AetherColors.TextSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                            Surface(
                                color = AetherColors.AccentGreen,
                                shape = CircleShape,
                                modifier = Modifier.size(44.dp)
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Icon(Icons.Rounded.PlayArrow, contentDescription = null, tint = Color.Black, modifier = Modifier.size(28.dp))
                                }
                            }
                        }
                    }
                }
            }

            if (results.tracks.isNotEmpty()) {
                item { SectionHeader(strings.songs) }
                items(results.tracks, key = { it.id }) { track ->
                    TrackRow(
                        track = track,
                        isActive = track.id == activeTrackId,
                        isLiked = track.id in likedIds,
                        onClick = { onPlayTrack(track, results.tracks) },
                        onToggleLike = { onToggleLike(track) },
                        onMoreClick = { onMoreTrack(track) }
                    )
                }
            }

            if (results.albums.isNotEmpty()) {
                item { SectionHeader(strings.albumsAndPlaylists) }
                item { AlbumShelfRow(albums = results.albums, onOpenAlbum = onOpenAlbum) }
            }

            if (results.artists.isNotEmpty()) {
                item { SectionHeader(strings.artists) }
                item {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        items(results.artists, key = { it.id }) { artist ->
                            ArtistChipCard(artist = artist, onClick = { onOpenArtist(artist.id) })
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ArtistChipCard(artist: ArtistItem, onClick: () -> Unit) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .width(114.dp)
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(6.dp)
    ) {
        ArtworkImage(url = artist.artworkUrl, size = 96.dp, circular = true)
        Spacer(Modifier.height(6.dp))
        Text(
            artist.name,
            color = Color.White,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
fun LibraryScreen(
    likedTracks: List<Track>,
    playlists: List<PlaylistModel>,
    recentTracks: List<Track>,
    activeTrackId: String?,
    strings: UiStrings,
    busyImport: Boolean = false,
    onCreatePlaylist: (String) -> Unit,
    onImportPlaylist: (String, String?) -> Unit,
    onJoinByCode: (String) -> Unit,
    onDeletePlaylist: (String) -> Unit,
    onOpenPlaylist: (String) -> Unit,
    onOpenLiked: () -> Unit,
    onPlayTrack: (Track, List<Track>) -> Unit,
    onToggleLike: (Track) -> Unit,
    onMoreTrack: (Track) -> Unit
) {
    var showCreateDialog by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }
    var showImportDialog by remember { mutableStateOf(false) }
    var importUrl by remember { mutableStateOf("") }
    var importName by remember { mutableStateOf("") }
    var showJoinDialog by remember { mutableStateOf(false) }
    var joinCode by remember { mutableStateOf("") }

    if (showCreateDialog) {
        AlertDialog(
            onDismissRequest = { showCreateDialog = false },
            containerColor = AetherColors.BgSurface,
            title = { Text(strings.createPlaylist, color = Color.White) },
            text = {
                OutlinedTextField(
                    value = newPlaylistName,
                    onValueChange = { newPlaylistName = it },
                    placeholder = { Text(strings.playlistNameHint) },
                    singleLine = true
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        if (newPlaylistName.isNotBlank()) {
                            onCreatePlaylist(newPlaylistName)
                            newPlaylistName = ""
                            showCreateDialog = false
                        }
                    }
                ) { Text(strings.create) }
            },
            dismissButton = {
                TextButton(onClick = { showCreateDialog = false }) { Text(strings.cancel) }
            }
        )
    }

    if (showImportDialog) {
        AlertDialog(
            onDismissRequest = { showImportDialog = false },
            containerColor = AetherColors.BgSurface,
            title = { Text(strings.importPlaylistTitle, color = Color.White, fontSize = 17.sp) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = importUrl,
                        onValueChange = { importUrl = it },
                        placeholder = { Text(strings.importPlaylistUrlHint, fontSize = 12.sp) },
                        singleLine = true
                    )
                    OutlinedTextField(
                        value = importName,
                        onValueChange = { importName = it },
                        placeholder = { Text(strings.playlistNameHint) },
                        singleLine = true
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        if (importUrl.isNotBlank()) {
                            onImportPlaylist(importUrl.trim(), importName.trim().takeIf { it.isNotEmpty() })
                            importUrl = ""
                            importName = ""
                            showImportDialog = false
                        }
                    },
                    enabled = importUrl.isNotBlank() && !busyImport
                ) { Text(strings.importAction) }
            },
            dismissButton = {
                TextButton(onClick = { showImportDialog = false }) { Text(strings.cancel) }
            }
        )
    }

    if (showJoinDialog) {
        AlertDialog(
            onDismissRequest = { showJoinDialog = false },
            containerColor = AetherColors.BgSurface,
            title = { Text(strings.joinPlaylistTitle, color = Color.White, fontSize = 17.sp) },
            text = {
                OutlinedTextField(
                    value = joinCode,
                    onValueChange = { joinCode = it.uppercase() },
                    placeholder = { Text(strings.joinCodeHint, fontSize = 12.sp) },
                    singleLine = true
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        if (joinCode.isNotBlank()) {
                            onJoinByCode(joinCode.trim())
                            joinCode = ""
                            showJoinDialog = false
                        }
                    },
                    enabled = joinCode.isNotBlank()
                ) { Text(strings.joinAction) }
            },
            dismissButton = {
                TextButton(onClick = { showJoinDialog = false }) { Text(strings.cancel) }
            }
        )
    }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(AetherColors.BgVoid),
        contentPadding = PaddingValues(bottom = 152.dp)
    ) {
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 12.dp, top = 14.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(
                    strings.libraryTitle,
                    fontSize = 24.sp,
                    fontWeight = FontWeight.ExtraBold,
                    color = Color.White
                )
                IconButton(onClick = { showCreateDialog = true }) {
                    Icon(Icons.Rounded.Add, contentDescription = strings.createPlaylist, tint = Color.White, modifier = Modifier.size(28.dp))
                }
            }
        }

        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedButton(
                    onClick = { showImportDialog = true },
                    enabled = !busyImport,
                    shape = CircleShape,
                    modifier = Modifier.weight(1f)
                ) {
                    if (busyImport) {
                        CircularProgressIndicator(strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                    } else {
                        Icon(Icons.Rounded.Download, contentDescription = null, modifier = Modifier.size(16.dp))
                    }
                    Spacer(Modifier.width(6.dp))
                    Text(strings.importAction, fontSize = 12.5.sp, maxLines = 1)
                }
                OutlinedButton(
                    onClick = { showJoinDialog = true },
                    shape = CircleShape,
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(Icons.Rounded.Link, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(strings.joinAction, fontSize = 12.5.sp, maxLines = 1)
                }
            }
        }

        // Liked Songs Hero Row
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(onClick = onOpenLiked)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(
                    modifier = Modifier
                        .size(62.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(
                            Brush.linearGradient(listOf(Color(0xFF450AF5), Color(0xFFC4EFD9)))
                        ),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Rounded.Favorite, contentDescription = null, tint = Color.White, modifier = Modifier.size(28.dp))
                }
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(strings.likedSongs, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                    Text("${likedTracks.size} ${strings.songs.lowercase()}", color = AetherColors.TextSecondary, fontSize = 13.sp)
                }
            }
        }

        // User Playlists
        items(playlists, key = { it.id }) { pl ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onOpenPlaylist(pl.id) }
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                ArtworkImage(url = pl.tracks.firstOrNull()?.artworkUrl, size = 62.dp, cornerRadius = 6.dp)
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(pl.name, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Icon(
                            imageVector = if (pl.isPublic) Icons.Rounded.Public else Icons.Rounded.Lock,
                            contentDescription = null,
                            tint = AetherColors.TextMuted,
                            modifier = Modifier.size(13.dp)
                        )
                    }
                    val sub = buildString {
                        append("${pl.tracks.size} ${strings.songs.lowercase()}")
                        if (pl.collaborators.isNotEmpty()) append(" • ${pl.collaborators.size + 1} üye")
                    }
                    Text(sub, color = AetherColors.TextSecondary, fontSize = 13.sp)
                }
                IconButton(onClick = { onDeletePlaylist(pl.id) }) {
                    Icon(Icons.Rounded.DeleteOutline, contentDescription = strings.delete, tint = AetherColors.TextMuted)
                }
            }
        }

        if (recentTracks.isNotEmpty()) {
            item { SectionHeader(strings.recentlyPlayed) }
            val likedSet = likedTracks.map { it.id }.toSet()
            val recentCap = recentTracks.take(5)
            items(recentCap, key = { "rec_${it.id}" }) { track ->
                TrackRow(
                    track = track,
                    isActive = track.id == activeTrackId,
                    isLiked = track.id in likedSet,
                    onClick = { onPlayTrack(track, recentCap) },
                    onToggleLike = { onToggleLike(track) },
                    onMoreClick = { onMoreTrack(track) }
                )
            }
        }
    }
}

@Composable
fun CollectionDetailScreen(
    title: String,
    subtitle: String,
    artworkUrl: String?,
    tracks: List<Track>,
    loading: Boolean,
    activeTrackId: String?,
    likedIds: Set<String>,
    strings: UiStrings,
    playlist: PlaylistModel? = null,
    onToggleVisibility: ((Boolean) -> Unit)? = null,
    onRegenerateInvite: (() -> Unit)? = null,
    onInviteUser: ((String, String) -> Unit)? = null,
    onRemoveCollaborator: ((String) -> Unit)? = null,
    onBack: () -> Unit,
    onPlayAll: (Boolean) -> Unit,
    onStartRadio: (() -> Unit)? = null,
    onPlayTrack: (Track, List<Track>) -> Unit,
    onToggleLike: (Track) -> Unit,
    onMoreTrack: (Track) -> Unit
) {
    val clipboard = LocalClipboardManager.current
    var showCollabDialog by remember { mutableStateOf(false) }
    var inviteHandle by remember { mutableStateOf("") }
    var inviteRole by remember { mutableStateOf("viewer") }

    if (showCollabDialog && playlist != null) {
        AlertDialog(
            onDismissRequest = { showCollabDialog = false },
            containerColor = AetherColors.BgSurface,
            title = { Text(strings.collaboratorsTitle, color = Color.White, fontSize = 17.sp) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (playlist.role == "owner" && onInviteUser != null) {
                        OutlinedTextField(
                            value = inviteHandle,
                            onValueChange = { inviteHandle = it },
                            placeholder = { Text(strings.inviteUserHint) },
                            singleLine = true
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = inviteRole == "viewer",
                                onClick = { inviteRole = "viewer" },
                                label = { Text(strings.roleViewer, fontSize = 12.sp) }
                            )
                            FilterChip(
                                selected = inviteRole == "editor",
                                onClick = { inviteRole = "editor" },
                                label = { Text(strings.roleEditor, fontSize = 12.sp) }
                            )
                        }
                        Button(
                            onClick = {
                                if (inviteHandle.isNotBlank()) {
                                    onInviteUser(inviteHandle.trim(), inviteRole)
                                    inviteHandle = ""
                                }
                            },
                            enabled = inviteHandle.isNotBlank(),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Icon(Icons.Rounded.PersonAdd, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(strings.inviteAction)
                        }
                    }

                    if (playlist.collaborators.isEmpty()) {
                        Text(strings.noOtherDevices.take(0).ifEmpty { "Henüz ortak düzenleyici yok" }, color = AetherColors.TextSecondary, fontSize = 12.5.sp)
                    } else {
                        playlist.collaborators.forEach { c ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(c.displayName, color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                                    Text(
                                        "@${c.username} • ${if (c.role == "editor") strings.roleEditor else strings.roleViewer}",
                                        color = AetherColors.TextSecondary,
                                        fontSize = 11.5.sp
                                    )
                                }
                                if (playlist.role == "owner" && onRemoveCollaborator != null) {
                                    IconButton(onClick = { onRemoveCollaborator(c.userId) }) {
                                        Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = AetherColors.Danger)
                                    }
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showCollabDialog = false }) { Text(strings.save) }
            }
        )
    }
    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    0.0f to Color(0xFF282042),
                    0.42f to AetherColors.BgVoid,
                    1.0f to AetherColors.BgVoid
                )
            ),
        contentPadding = PaddingValues(bottom = 152.dp)
    ) {
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = null, tint = Color.White)
                }
            }
        }

        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                ArtworkImage(url = artworkUrl ?: tracks.firstOrNull()?.artworkUrl, size = 216.dp, cornerRadius = 10.dp, highRes = true)
                Spacer(Modifier.height(14.dp))
                Text(title, fontSize = 22.sp, fontWeight = FontWeight.ExtraBold, color = Color.White, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(subtitle, fontSize = 14.sp, color = AetherColors.TextSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Spacer(Modifier.height(14.dp))
                Row(
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Button(
                        onClick = { onPlayAll(false) },
                        enabled = tracks.isNotEmpty(),
                        colors = ButtonDefaults.buttonColors(containerColor = AetherColors.AccentGreen, contentColor = Color.Black),
                        shape = CircleShape
                    ) {
                        Icon(Icons.Rounded.PlayArrow, contentDescription = null)
                        Spacer(Modifier.width(4.dp))
                        Text(strings.playAll, fontWeight = FontWeight.Bold)
                    }
                    Button(
                        onClick = { onPlayAll(true) },
                        enabled = tracks.isNotEmpty(),
                        colors = ButtonDefaults.buttonColors(containerColor = AetherColors.BgElevated, contentColor = Color.White),
                        shape = CircleShape
                    ) {
                        Icon(Icons.Rounded.Shuffle, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(strings.shufflePlay)
                    }
                    if (onStartRadio != null) {
                        IconButton(onClick = onStartRadio) {
                            Icon(Icons.Rounded.Radio, contentDescription = strings.startRadio, tint = Color.White)
                        }
                    }
                }
                if (playlist != null && playlist.ownerId != null) {
                    Spacer(Modifier.height(10.dp))
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        FilterChip(
                            selected = playlist.isPublic,
                            onClick = {
                                if (playlist.role == "owner") onToggleVisibility?.invoke(!playlist.isPublic)
                            },
                            leadingIcon = {
                                Icon(
                                    imageVector = if (playlist.isPublic) Icons.Rounded.Public else Icons.Rounded.Lock,
                                    contentDescription = null,
                                    modifier = Modifier.size(15.dp)
                                )
                            },
                            label = {
                                Text(
                                    if (playlist.isPublic) strings.publicPlaylist else strings.privatePlaylist,
                                    fontSize = 11.5.sp
                                )
                            }
                        )
                        if (!playlist.inviteCode.isNullOrBlank()) {
                            Surface(
                                color = AetherColors.BgSurface,
                                shape = CircleShape,
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .clickable { clipboard.setText(AnnotatedString(playlist.inviteCode)) }
                            ) {
                                Row(
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                                ) {
                                    Text(playlist.inviteCode, color = AetherColors.AccentCyan, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                                    Icon(Icons.Rounded.ContentCopy, contentDescription = null, tint = AetherColors.TextSecondary, modifier = Modifier.size(13.dp))
                                    if (playlist.role == "owner" && onRegenerateInvite != null) {
                                        Icon(
                                            Icons.Rounded.Refresh,
                                            contentDescription = null,
                                            tint = AetherColors.TextSecondary,
                                            modifier = Modifier
                                                .size(14.dp)
                                                .clickable { onRegenerateInvite() }
                                        )
                                    }
                                }
                            }
                        }
                        IconButton(onClick = { showCollabDialog = true }, modifier = Modifier.size(34.dp)) {
                            Icon(Icons.Rounded.Group, contentDescription = strings.collaboratorsTitle, tint = Color.White, modifier = Modifier.size(19.dp))
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
            }
        }

        if (loading) {
            item {
                Box(modifier = Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = AetherColors.AccentGreen)
                }
            }
        }

        itemsIndexed(tracks, key = { idx, t -> "${t.id}_$idx" }) { _, track ->
            TrackRow(
                track = track,
                isActive = track.id == activeTrackId,
                isLiked = track.id in likedIds,
                onClick = { onPlayTrack(track, tracks) },
                onToggleLike = { onToggleLike(track) },
                onMoreClick = { onMoreTrack(track) }
            )
        }
    }
}

@Composable
fun ArtistDetailScreen(
    detail: ArtistDetail?,
    loading: Boolean,
    activeTrackId: String?,
    likedIds: Set<String>,
    strings: UiStrings,
    onBack: () -> Unit,
    onPlayTrack: (Track, List<Track>) -> Unit,
    onOpenAlbum: (String) -> Unit,
    onToggleLike: (Track) -> Unit,
    onMoreTrack: (Track) -> Unit
) {
    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(AetherColors.BgVoid),
        contentPadding = PaddingValues(bottom = 152.dp)
    ) {
        item {
            Row(modifier = Modifier.padding(8.dp)) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = null, tint = Color.White)
                }
            }
        }
        if (loading || detail == null) {
            item {
                Box(modifier = Modifier.fillMaxWidth().padding(40.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = AetherColors.AccentGreen)
                }
            }
            return@LazyColumn
        }
        item {
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                ArtworkImage(url = detail.artist.artworkUrl, size = 160.dp, circular = true, highRes = true)
                Spacer(Modifier.height(12.dp))
                Text(detail.artist.name, fontSize = 24.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
                if (!detail.bio.isNullOrBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Text(detail.bio, fontSize = 13.sp, color = AetherColors.TextSecondary, maxLines = 3, overflow = TextOverflow.Ellipsis)
                }
                Spacer(Modifier.height(12.dp))
                Button(
                    onClick = { detail.tracks.firstOrNull()?.let { onPlayTrack(it, detail.tracks) } },
                    enabled = detail.tracks.isNotEmpty(),
                    colors = ButtonDefaults.buttonColors(containerColor = AetherColors.AccentGreen, contentColor = Color.Black),
                    shape = CircleShape
                ) {
                    Icon(Icons.Rounded.PlayArrow, contentDescription = null)
                    Spacer(Modifier.width(4.dp))
                    Text(strings.playAll, fontWeight = FontWeight.Bold)
                }
            }
        }
        if (detail.tracks.isNotEmpty()) {
            item { SectionHeader(strings.songs) }
            items(detail.tracks, key = { it.id }) { track ->
                TrackRow(
                    track = track,
                    isActive = track.id == activeTrackId,
                    isLiked = track.id in likedIds,
                    onClick = { onPlayTrack(track, detail.tracks) },
                    onToggleLike = { onToggleLike(track) },
                    onMoreClick = { onMoreTrack(track) }
                )
            }
        }
        if (detail.albums.isNotEmpty()) {
            item { SectionHeader(strings.albumsAndPlaylists) }
            item { AlbumShelfRow(albums = detail.albums, onOpenAlbum = onOpenAlbum) }
        }
    }
}
