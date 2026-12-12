package com.aether.music.mobile.ui.screens

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Logout
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.PhotoCamera
import androidx.compose.material.icons.rounded.PersonAdd
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Speaker
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import coil.compose.AsyncImage
import com.aether.music.mobile.data.AppLanguage
import com.aether.music.mobile.data.AudioQuality
import com.aether.music.mobile.data.AuthAccountSession
import com.aether.music.mobile.data.FriendActivity
import com.aether.music.mobile.data.PlayerAudioSettings
import com.aether.music.mobile.data.TopArtistStat
import com.aether.music.mobile.data.Track
import com.aether.music.mobile.data.UiStrings
import com.aether.music.mobile.data.UserProfile
import com.aether.music.mobile.ui.components.ArtworkImage
import com.aether.music.mobile.ui.components.SectionHeader
import com.aether.music.mobile.ui.components.TrackRow
import com.aether.music.mobile.ui.theme.AetherColors
import com.aether.music.mobile.ui.theme.formatBytesHuman

@Composable
fun AuthScreen(
    strings: UiStrings,
    loading: Boolean,
    error: String?,
    infoMessage: String? = null,
    supabaseEnabled: Boolean = true,
    backendUrl: String,
    onLogin: (String, String) -> Unit,
    onRegister: (String, String, String, String?) -> Unit,
    onContinueOffline: () -> Unit
) {
    var registerMode by remember { mutableStateOf(false) }
    var username by remember { mutableStateOf("") }
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var displayName by remember { mutableStateOf("") }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    0.0f to Color(0xFF281F4D),
                    0.45f to Color(0xFF101016),
                    1.0f to AetherColors.BgVoid
                )
            )
            .padding(24.dp),
        contentAlignment = Alignment.Center
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Box(
                modifier = Modifier
                    .size(72.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .background(Brush.linearGradient(listOf(AetherColors.AccentViolet, AetherColors.AccentCyan))),
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Rounded.GraphicEq, contentDescription = null, tint = Color.White, modifier = Modifier.size(38.dp))
            }
            Spacer(Modifier.height(16.dp))
            Text("Aether Music", fontSize = 26.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
            Text(
                text = if (registerMode) strings.signUpTitle else strings.signInTitle,
                fontSize = 14.sp,
                color = AetherColors.TextSecondary
            )
            Spacer(Modifier.height(22.dp))

            Surface(
                color = AetherColors.BgSurface,
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    if (registerMode) {
                        OutlinedTextField(
                            value = displayName,
                            onValueChange = { displayName = it },
                            label = { Text(strings.displayNameHint) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth()
                        )
                        OutlinedTextField(
                            value = email,
                            onValueChange = { email = it },
                            label = { Text(strings.emailHint) },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth()
                        )
                    }
                    OutlinedTextField(
                        value = username,
                        onValueChange = { username = it },
                        label = {
                            Text(if (registerMode) strings.usernameHint else strings.emailOrUsernameHint)
                        },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    OutlinedTextField(
                        value = password,
                        onValueChange = { password = it },
                        label = { Text(strings.passwordHint) },
                        singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        modifier = Modifier.fillMaxWidth()
                    )

                    if (!infoMessage.isNullOrBlank()) {
                        Text(infoMessage, color = AetherColors.AccentGreen, fontSize = 12.5.sp)
                    }
                    if (!error.isNullOrBlank()) {
                        Text(error, color = AetherColors.Danger, fontSize = 12.5.sp)
                    }

                    Button(
                        onClick = {
                            if (registerMode) {
                                onRegister(
                                    username.trim(),
                                    password,
                                    displayName.trim(),
                                    email.trim().takeIf { it.isNotBlank() }
                                )
                            } else {
                                onLogin(username.trim(), password)
                            }
                        },
                        enabled = !loading && username.isNotBlank() && password.length >= 4,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = AetherColors.AccentGreen,
                            contentColor = Color.Black
                        ),
                        shape = CircleShape,
                        modifier = Modifier.fillMaxWidth().height(48.dp)
                    ) {
                        if (loading) {
                            CircularProgressIndicator(color = Color.Black, strokeWidth = 2.dp, modifier = Modifier.size(20.dp))
                        } else {
                            Text(
                                text = if (registerMode) strings.signUpTitle else strings.signInTitle,
                                fontWeight = FontWeight.Bold,
                                fontSize = 15.sp
                            )
                        }
                    }

                    TextButton(
                        onClick = { registerMode = !registerMode },
                        modifier = Modifier.align(Alignment.CenterHorizontally)
                    ) {
                        Text(
                            text = if (registerMode) strings.signInTitle else strings.signUpTitle,
                            color = AetherColors.AccentCyan
                        )
                    }
                }
            }

            Spacer(Modifier.height(14.dp))
            Text(
                text = if (supabaseEnabled) "Aether Cloud • Global Sync" else "PC Server: $backendUrl",
                fontSize = 11.sp,
                color = AetherColors.TextMuted
            )
            Spacer(Modifier.height(8.dp))
            TextButton(onClick = onContinueOffline) {
                Text(strings.continueOffline, color = AetherColors.TextSecondary, fontSize = 14.sp)
            }
        }
    }
}

@Composable
fun ProfileScreen(
    profile: UserProfile,
    authSession: AuthAccountSession?,
    friends: List<FriendActivity>,
    userSearchResults: List<FriendActivity>,
    topArtists: List<TopArtistStat>,
    recentTracks: List<Track>,
    likedCount: Int,
    playlistsCount: Int,
    likedIds: Set<String>,
    activeTrackId: String?,
    strings: UiStrings,
    onUpdateProfile: (String, String) -> Unit,
    onPickPhoto: () -> Unit,
    onOpenLogin: () -> Unit,
    onSignOut: () -> Unit,
    onSearchUsers: (String) -> Unit,
    onToggleFollow: (FriendActivity) -> Unit,
    onOpenDevices: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenArtist: (String) -> Unit,
    onPlayTrack: (Track, List<Track>) -> Unit,
    onToggleLike: (Track) -> Unit,
    onMoreTrack: (Track) -> Unit
) {
    var editing by remember { mutableStateOf(false) }
    var draftName by remember(profile.displayName) { mutableStateOf(profile.displayName) }
    var draftBio by remember(profile.bio) { mutableStateOf(profile.bio) }
    var userSearchQuery by remember { mutableStateOf("") }

    if (editing) {
        AlertDialog(
            onDismissRequest = { editing = false },
            containerColor = AetherColors.BgSurface,
            title = { Text(strings.editProfile, color = Color.White) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedButton(onClick = onPickPhoto, modifier = Modifier.fillMaxWidth()) {
                        Icon(Icons.Rounded.PhotoCamera, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text(strings.pickPhotoLabel)
                    }
                    OutlinedTextField(value = draftName, onValueChange = { draftName = it }, singleLine = true)
                    OutlinedTextField(value = draftBio, onValueChange = { draftBio = it }, maxLines = 3)
                }
            },
            confirmButton = {
                Button(onClick = {
                    onUpdateProfile(draftName, draftBio)
                    editing = false
                }) { Text(strings.save) }
            },
            dismissButton = {
                TextButton(onClick = { editing = false }) { Text(strings.cancel) }
            }
        )
    }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    0.0f to Color(0xFF282042),
                    0.28f to AetherColors.BgVoid,
                    1.0f to AetherColors.BgVoid
                )
            ),
        contentPadding = PaddingValues(bottom = 152.dp)
    ) {
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(strings.profileTitle, fontSize = 24.sp, fontWeight = FontWeight.ExtraBold, color = Color.White)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (authSession == null) {
                        Button(
                            onClick = onOpenLogin,
                            colors = ButtonDefaults.buttonColors(containerColor = AetherColors.AccentGreen, contentColor = Color.Black),
                            shape = CircleShape
                        ) {
                            Text(strings.signInTitle, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        }
                    } else {
                        IconButton(onClick = onSignOut) {
                            Icon(Icons.AutoMirrored.Rounded.Logout, contentDescription = strings.signOut, tint = AetherColors.TextSecondary)
                        }
                    }
                    IconButton(onClick = onOpenDevices) {
                        Icon(Icons.Rounded.Speaker, contentDescription = strings.connectDevicesTitle, tint = Color.White)
                    }
                    IconButton(onClick = onOpenSettings) {
                        Icon(Icons.Rounded.Settings, contentDescription = strings.navSettings, tint = Color.White)
                    }
                }
            }
        }

        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(
                    modifier = Modifier
                        .size(82.dp)
                        .clip(CircleShape)
                        .background(
                            Brush.linearGradient(listOf(AetherColors.AccentViolet, AetherColors.AccentCyan))
                        )
                        .clickable(onClick = onPickPhoto),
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
                            fontSize = 32.sp,
                            fontWeight = FontWeight.ExtraBold,
                            color = Color.White
                        )
                    }
                }
                Spacer(Modifier.width(16.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(profile.displayName, fontSize = 22.sp, fontWeight = FontWeight.Bold, color = Color.White)
                    Text(profile.handle, fontSize = 13.sp, color = AetherColors.AccentCyan)
                    if (profile.bio.isNotBlank()) {
                        Spacer(Modifier.height(4.dp))
                        Text(profile.bio, fontSize = 13.sp, color = AetherColors.TextSecondary, maxLines = 2)
                    }
                }
                IconButton(onClick = { editing = true }) {
                    Icon(Icons.Rounded.Edit, contentDescription = strings.editProfile, tint = AetherColors.TextSecondary)
                }
            }
        }

        // Real Listening Stats (2x2 clean grid, cache lives in Settings)
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                StatTile(strings.totalPlaysLabel, profile.totalPlays.toString(), Modifier.weight(1f))
                StatTile(strings.listeningMinutesLabel, profile.totalMinutes.toString(), Modifier.weight(1f))
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                StatTile(strings.likedCountLabel, likedCount.toString(), Modifier.weight(1f))
                StatTile(strings.playlistsCountLabel, playlistsCount.toString(), Modifier.weight(1f))
            }
        }

        // Top Artists computed from listening & likes (clean name + photo, no "3x")
        if (topArtists.isNotEmpty()) {
            item { SectionHeader(strings.topArtistsTitle) }
            item {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    items(topArtists.take(10), key = { it.name }) { stat ->
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier
                                .width(92.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .clickable(enabled = !stat.artistId.isNullOrBlank()) {
                                    stat.artistId?.let(onOpenArtist)
                                }
                                .padding(4.dp)
                        ) {
                            ArtworkImage(url = stat.artworkUrl, size = 82.dp, circular = true)
                            Spacer(Modifier.height(6.dp))
                            Text(
                                stat.name,
                                color = Color.White,
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }
        }

        if (authSession != null) {
            item { SectionHeader("${strings.friendsTitle} • ${authSession.followersCount} / ${authSession.followingCount}") }
            item {
                OutlinedTextField(
                    value = userSearchQuery,
                    onValueChange = {
                        userSearchQuery = it
                        onSearchUsers(it)
                    },
                    placeholder = { Text(strings.searchUsersHint, color = AetherColors.TextMuted) },
                    leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                    singleLine = true,
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp)
                )
            }
            val listToShow = if (userSearchQuery.isNotBlank()) userSearchResults else friends
            items(listToShow, key = { "fr_${it.id}" }) { friend ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Box(
                        modifier = Modifier.size(44.dp).clip(CircleShape).background(AetherColors.AccentViolet),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(friend.displayName.take(1).uppercase(), color = Color.White, fontWeight = FontWeight.Bold)
                    }
                    Spacer(Modifier.width(12.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(friend.displayName, color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp)
                        val activity = if (!friend.lastTrackTitle.isNullOrBlank()) {
                            "${friend.lastTrackTitle} • ${friend.lastTrackArtist.orEmpty()}"
                        } else {
                            "@${friend.username}"
                        }
                        Text(activity, color = AetherColors.TextSecondary, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    OutlinedButton(
                        onClick = { onToggleFollow(friend) },
                        shape = CircleShape
                    ) {
                        if (!friend.isFollowing) {
                            Icon(Icons.Rounded.PersonAdd, contentDescription = null, modifier = Modifier.size(15.dp))
                            Spacer(Modifier.width(4.dp))
                        }
                        Text(if (friend.isFollowing) strings.followingLabel else strings.followLabel, fontSize = 11.5.sp)
                    }
                }
            }
        }

        if (recentTracks.isNotEmpty()) {
            item { SectionHeader(strings.recentlyPlayed) }
            val recentCap = recentTracks.take(5)
            items(recentCap, key = { "prof_${it.id}" }) { track ->
                TrackRow(
                    track = track,
                    isActive = track.id == activeTrackId,
                    isLiked = track.id in likedIds,
                    onClick = { onPlayTrack(track, recentCap) },
                    onToggleLike = { onToggleLike(track) },
                    onMoreClick = { onMoreTrack(track) }
                )
            }
        }
    }
}

@Composable
private fun StatTile(label: String, value: String, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier,
        color = AetherColors.BgSurface,
        shape = RoundedCornerShape(10.dp)
    ) {
        Column(modifier = Modifier.padding(12.dp)) {
            Text(value, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold, color = Color.White, maxLines = 1)
            Text(label, fontSize = 11.5.sp, color = AetherColors.TextSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
fun SettingsScreen(
    settings: PlayerAudioSettings,
    strings: UiStrings,
    usedCacheBytes: Long,
    onBack: () -> Unit,
    onUpdateSettings: ((PlayerAudioSettings) -> PlayerAudioSettings) -> Unit,
    onOpenEqualizer: () -> Unit,
    onClearCache: () -> Unit
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    fun checkUnrestricted(): Boolean {
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return true
        return pm.isIgnoringBatteryOptimizations(context.packageName)
    }
    var batteryUnrestricted by remember { mutableStateOf(checkUnrestricted()) }
    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                batteryUnrestricted = checkUnrestricted()
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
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
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = null, tint = Color.White)
                }
                Text(strings.navSettings, fontSize = 21.sp, fontWeight = FontWeight.Bold, color = Color.White)
            }
        }

        // Background Playback & Battery Protection
        item {
            SettingsCard(title = strings.batteryTitle) {
                if (batteryUnrestricted) {
                    Text(
                        text = strings.batteryUnrestricted,
                        color = AetherColors.AccentGreen,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                } else {
                    Text(
                        text = strings.batteryRestrictedSub,
                        color = AetherColors.TextSecondary,
                        fontSize = 13.sp
                    )
                    Spacer(Modifier.height(10.dp))
                    Button(
                        onClick = {
                            val reqIntent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                                data = Uri.parse("package:${context.packageName}")
                                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                            }
                            runCatching { context.startActivity(reqIntent) }
                                .onFailure {
                                    runCatching {
                                        context.startActivity(
                                            Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS).apply {
                                                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                                            }
                                        )
                                    }
                                }
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = AetherColors.AccentGreen,
                            contentColor = Color.Black
                        ),
                        shape = CircleShape
                    ) {
                        Text(strings.batteryAllowAction, fontWeight = FontWeight.Bold, fontSize = 13.sp)
                    }
                }
            }
        }

        // Language
        item {
            SettingsCard(title = strings.languageTitle) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    AppLanguage.entries.forEach { lang ->
                        FilterChip(
                            selected = settings.language == lang,
                            onClick = { onUpdateSettings { it.copy(language = lang) } },
                            label = { Text(lang.displayName) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = AetherColors.AccentGreen,
                                selectedLabelColor = Color.Black
                            )
                        )
                    }
                }
            }
        }

        // Audio Quality
        item {
            SettingsCard(title = strings.audioQuality) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    AudioQuality.entries.forEach { q ->
                        val label = if (settings.language == AppLanguage.TR) q.labelTr else q.labelEn
                        val selected = settings.audioQuality == q
                        Surface(
                            color = if (selected) Color(0xFF282446) else AetherColors.BgElevated,
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .clickable { onUpdateSettings { it.copy(audioQuality = q) } }
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(label, color = Color.White, fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium)
                                if (selected) {
                                    Text("ACTIVE", color = AetherColors.AccentGreen, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                }
                            }
                        }
                    }
                }
            }
        }

        // Crossfade / Automix / Autoplay / Normalize
        item {
            SettingsCard(title = strings.crossfadeAndMixing) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(strings.crossfadeSeconds, color = Color.White)
                    Text(
                        text = if (settings.crossfadeSeconds == 0) "Off" else "${settings.crossfadeSeconds}s",
                        color = AetherColors.AccentGreen,
                        fontWeight = FontWeight.Bold
                    )
                }
                Slider(
                    value = settings.crossfadeSeconds.toFloat(),
                    onValueChange = { v -> onUpdateSettings { it.copy(crossfadeSeconds = v.toInt().coerceIn(0, 12)) } },
                    valueRange = 0f..12f,
                    steps = 11,
                    colors = SliderDefaults.colors(thumbColor = Color.White, activeTrackColor = AetherColors.AccentGreen)
                )
                SettingsToggleRow(
                    title = strings.automixTitle,
                    subtitle = strings.automixSub,
                    checked = settings.automix,
                    onCheckedChange = { c -> onUpdateSettings { it.copy(automix = c) } }
                )
                SettingsToggleRow(
                    title = strings.normalizeTitle,
                    subtitle = strings.normalizeSub,
                    checked = settings.normalizeVolume,
                    onCheckedChange = { c -> onUpdateSettings { it.copy(normalizeVolume = c) } }
                )
                SettingsToggleRow(
                    title = strings.autoplayTitle,
                    subtitle = strings.autoplaySub,
                    checked = settings.autoplay,
                    onCheckedChange = { c -> onUpdateSettings { it.copy(autoplay = c) } }
                )
            }
        }

        // Equalizer shortcut
        item {
            SettingsCard(title = strings.eqTitle) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    val presetName = if (settings.language == AppLanguage.TR) settings.eqPreset.labelTr else settings.eqPreset.labelEn
                    Text(
                        text = if (settings.eqEnabled) presetName else "Off",
                        color = if (settings.eqEnabled) AetherColors.AccentGreen else AetherColors.TextSecondary
                    )
                    Button(
                        onClick = onOpenEqualizer,
                        colors = ButtonDefaults.buttonColors(containerColor = AetherColors.AccentViolet)
                    ) {
                        Icon(Icons.Rounded.Tune, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(strings.equalizer)
                    }
                }
            }
        }

        // 1-7 GB Disk Cache
        item {
            SettingsCard(title = strings.cacheTitle) {
                SettingsToggleRow(
                    title = strings.cacheEnable,
                    subtitle = null,
                    checked = settings.cacheEnabled,
                    onCheckedChange = { c -> onUpdateSettings { it.copy(cacheEnabled = c) } }
                )
                Spacer(Modifier.height(6.dp))
                val maxBytes = settings.cacheMaxGb.toLong() * 1024L * 1024L * 1024L
                val pct = if (maxBytes > 0) (usedCacheBytes.toFloat() / maxBytes.toFloat()).coerceIn(0f, 1f) else 0f
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(strings.cacheLimitLabel, color = AetherColors.TextSecondary, fontSize = 13.sp)
                    Text("${formatBytesHuman(usedCacheBytes)} / ${settings.cacheMaxGb} GB", color = AetherColors.AccentCyan, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                }
                Spacer(Modifier.height(6.dp))
                LinearProgressIndicator(
                    progress = { pct },
                    modifier = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape),
                    color = AetherColors.AccentViolet,
                    trackColor = AetherColors.BgVoid
                )
                Slider(
                    value = settings.cacheMaxGb.toFloat(),
                    onValueChange = { v -> onUpdateSettings { it.copy(cacheMaxGb = v.toInt().coerceIn(1, 7)) } },
                    valueRange = 1f..7f,
                    steps = 5,
                    enabled = settings.cacheEnabled
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    listOf(6, 7).forEach { gb ->
                        FilterChip(
                            selected = settings.cacheMaxGb == gb,
                            onClick = { onUpdateSettings { it.copy(cacheMaxGb = gb) } },
                            label = { Text("$gb GB") }
                        )
                    }
                    Spacer(Modifier.weight(1f))
                    OutlinedButton(onClick = onClearCache) {
                        Text(strings.cacheClear, color = AetherColors.Danger)
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsCard(
    title: String,
    content: @Composable () -> Unit
) {
    Surface(
        color = AetherColors.BgSurface,
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 7.dp)
    ) {
        Column(modifier = Modifier.padding(16.dp)) {
            Text(title, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = Color.White)
            Spacer(Modifier.height(10.dp))
            content()
        }
    }
}

@Composable
private fun SettingsToggleRow(
    title: String,
    subtitle: String?,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(title, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            if (!subtitle.isNullOrBlank()) {
                Text(subtitle, color = AetherColors.TextSecondary, fontSize = 12.sp)
            }
        }
        Spacer(Modifier.width(10.dp))
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(checkedTrackColor = AetherColors.AccentGreen)
        )
    }
}
