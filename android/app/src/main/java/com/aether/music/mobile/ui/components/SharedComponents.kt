package com.aether.music.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import com.aether.music.mobile.data.AlbumItem
import com.aether.music.mobile.data.PlaylistModel
import com.aether.music.mobile.data.Track
import com.aether.music.mobile.data.UiStrings
import com.aether.music.mobile.ui.theme.AetherColors
import com.aether.music.mobile.ui.theme.formatMillis

fun upgradeArtworkUrl(url: String?, highRes: Boolean = false): String? {
    val clean = url?.trim()?.takeIf { it.isNotBlank() && it != "null" } ?: return null
    val dim = if (highRes) 1080 else 544
    if (clean.contains("googleusercontent.com") || clean.contains("ggpht.com")) {
        val wh = Regex("=w\\d+-h\\d+[^?#]*")
        if (wh.containsMatchIn(clean)) {
            return wh.replace(clean, "=w$dim-h$dim-l90-rj")
        }
        val sq = Regex("=s\\d+[^?#]*")
        if (sq.containsMatchIn(clean)) {
            return sq.replace(clean, "=s$dim")
        }
    }
    if (highRes && (clean.contains("i.ytimg.com/vi/") || clean.contains("img.youtube.com/vi/"))) {
        val ytRes = Regex("/(default|mqdefault|hqdefault)\\.jpg")
        if (ytRes.containsMatchIn(clean)) {
            return ytRes.replace(clean, "/hq720.jpg")
        }
    }
    return clean
}

@Composable
fun ArtworkImage(
    url: String?,
    size: Dp,
    cornerRadius: Dp = 6.dp,
    circular: Boolean = false,
    highRes: Boolean = false,
    modifier: Modifier = Modifier
) {
    val shape = if (circular) CircleShape else RoundedCornerShape(cornerRadius)
    var activeUrl by remember(url, highRes) { mutableStateOf(upgradeArtworkUrl(url, highRes)) }
    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .background(
                Brush.linearGradient(
                    listOf(AetherColors.BgElevated, Color(0xFF28253A))
                )
            ),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = Icons.Rounded.MusicNote,
            contentDescription = null,
            tint = AetherColors.TextMuted,
            modifier = Modifier.size(size * 0.40f)
        )
        if (!activeUrl.isNullOrBlank()) {
            AsyncImage(
                model = activeUrl,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                onError = {
                    if (activeUrl != url && !url.isNullOrBlank()) {
                        activeUrl = url
                    }
                },
                modifier = Modifier.fillMaxSize()
            )
        }
    }
}

@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier
) {
    Text(
        text = title,
        style = MaterialTheme.typography.headlineMedium.copy(
            fontSize = 19.sp,
            fontWeight = FontWeight.Bold
        ),
        color = AetherColors.TextPrimary,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 8.dp)
    )
}

@Composable
fun QuickPickTile(
    track: Track,
    isActive: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier
            .height(54.dp)
            .clip(RoundedCornerShape(6.dp))
            .clickable(onClick = onClick),
        color = if (isActive) Color(0xFF2C2938) else AetherColors.BgSurface,
        shape = RoundedCornerShape(6.dp)
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.fillMaxSize()
        ) {
            ArtworkImage(url = track.artworkUrl, size = 54.dp, cornerRadius = 4.dp)
            Column(
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 9.dp),
                verticalArrangement = Arrangement.Center
            ) {
                Text(
                    text = track.title,
                    color = if (isActive) AetherColors.AccentGreen else AetherColors.TextPrimary,
                    fontSize = 12.5.sp,
                    lineHeight = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
fun AlbumCard(
    album: AlbumItem,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier
            .width(152.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(4.dp)
    ) {
        ArtworkImage(url = album.artworkUrl, size = 144.dp, cornerRadius = 8.dp)
        Spacer(Modifier.height(7.dp))
        Text(
            text = album.title,
            color = AetherColors.TextPrimary,
            fontSize = 13.5.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Text(
            text = album.artist,
            color = AetherColors.TextSecondary,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
fun TrackRow(
    track: Track,
    isActive: Boolean,
    isLiked: Boolean,
    onClick: () -> Unit,
    onToggleLike: () -> Unit,
    onMoreClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        ArtworkImage(url = track.artworkUrl, size = 48.dp, cornerRadius = 6.dp)
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (isActive) {
                    Icon(
                        imageVector = Icons.Rounded.GraphicEq,
                        contentDescription = null,
                        tint = AetherColors.AccentGreen,
                        modifier = Modifier
                            .size(15.dp)
                            .padding(end = 4.dp)
                    )
                }
                Text(
                    text = track.title,
                    color = if (isActive) AetherColors.AccentGreen else AetherColors.TextPrimary,
                    fontSize = 14.5.sp,
                    fontWeight = if (isActive) FontWeight.Bold else FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            Spacer(Modifier.height(2.dp))
            val sub = buildString {
                append(track.artist)
                if (track.durationSec > 0) {
                    append(" • ")
                    append(formatMillis((track.durationSec * 1000).toLong()))
                }
            }
            Text(
                text = sub,
                color = AetherColors.TextSecondary,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        IconButton(onClick = onToggleLike, modifier = Modifier.size(34.dp)) {
            Icon(
                imageVector = if (isLiked) Icons.Rounded.CheckCircle else Icons.Rounded.FavoriteBorder,
                contentDescription = null,
                tint = if (isLiked) AetherColors.AccentGreen else AetherColors.TextMuted,
                modifier = Modifier.size(18.dp)
            )
        }
        IconButton(onClick = onMoreClick, modifier = Modifier.size(34.dp)) {
            Icon(
                imageVector = Icons.Rounded.MoreVert,
                contentDescription = null,
                tint = AetherColors.TextSecondary,
                modifier = Modifier.size(19.dp)
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrackOptionsSheet(
    track: Track,
    strings: UiStrings,
    isLiked: Boolean,
    playlists: List<PlaylistModel>,
    onDismiss: () -> Unit,
    onToggleLike: () -> Unit,
    onAddToQueue: () -> Unit,
    onStartRadio: () -> Unit,
    onAddToPlaylist: (String) -> Unit,
    onCreateAndAdd: (String) -> Unit,
    onRemoveFromPlaylist: (() -> Unit)? = null,
    onOpenArtist: ((String) -> Unit)? = null,
    onShare: (() -> Unit)? = null
) {
    var pickPlaylistMode by remember { mutableStateOf(false) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = AetherColors.BgSurface,
        contentColor = AetherColors.TextPrimary
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 24.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp)
            ) {
                ArtworkImage(url = track.artworkUrl, size = 52.dp, cornerRadius = 6.dp)
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        track.title,
                        color = AetherColors.TextPrimary,
                        fontWeight = FontWeight.Bold,
                        fontSize = 15.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        track.artist,
                        color = AetherColors.TextSecondary,
                        fontSize = 13.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
            HorizontalDivider(color = AetherColors.BorderSubtle, modifier = Modifier.padding(vertical = 6.dp))

            if (!pickPlaylistMode) {
                SheetActionItem(
                    icon = if (isLiked) Icons.Rounded.CheckCircle else Icons.Rounded.FavoriteBorder,
                    iconTint = if (isLiked) AetherColors.AccentGreen else AetherColors.TextPrimary,
                    label = strings.likedSongs,
                    onClick = {
                        onToggleLike()
                        onDismiss()
                    }
                )
                SheetActionItem(
                    icon = Icons.AutoMirrored.Rounded.QueueMusic,
                    label = strings.addToQueue,
                    onClick = {
                        onAddToQueue()
                        onDismiss()
                    }
                )
                SheetActionItem(
                    icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                    label = strings.addToPlaylist,
                    onClick = { pickPlaylistMode = true }
                )
                SheetActionItem(
                    icon = Icons.Rounded.Radio,
                    label = strings.startRadio,
                    onClick = {
                        onStartRadio()
                        onDismiss()
                    }
                )
                if (onShare != null) {
                    SheetActionItem(
                        icon = Icons.Rounded.Share,
                        iconTint = Color(0xFF9F85FF),
                        label = "Paylaş (Hikaye / Söz Kartı)",
                        onClick = {
                            onDismiss()
                            onShare()
                        }
                    )
                }
                if (onRemoveFromPlaylist != null) {
                    SheetActionItem(
                        icon = Icons.Rounded.DeleteOutline,
                        iconTint = AetherColors.Danger,
                        label = strings.delete,
                        onClick = {
                            onRemoveFromPlaylist()
                            onDismiss()
                        }
                    )
                }
                if (!track.artistId.isNullOrBlank() && onOpenArtist != null) {
                    SheetActionItem(
                        icon = Icons.Rounded.Person,
                        label = track.artist,
                        onClick = {
                            onOpenArtist(track.artistId)
                            onDismiss()
                        }
                    )
                }
            } else {
                Text(
                    text = strings.addToPlaylist,
                    fontWeight = FontWeight.Bold,
                    fontSize = 15.sp,
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 6.dp)
                )
                LazyColumn(modifier = Modifier.height(220.dp)) {
                    item {
                        SheetActionItem(
                            icon = Icons.Rounded.Add,
                            iconTint = AetherColors.AccentGreen,
                            label = "+ ${track.artist} Mix",
                            onClick = {
                                onCreateAndAdd("${track.artist} Mix")
                                onDismiss()
                            }
                        )
                    }
                    items(playlists, key = { it.id }) { pl ->
                        SheetActionItem(
                            icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                            label = "${pl.name} (${pl.tracks.size})",
                            onClick = {
                                onAddToPlaylist(pl.id)
                                onDismiss()
                            }
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SheetActionItem(
    icon: ImageVector,
    label: String,
    iconTint: Color = AetherColors.TextPrimary,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(imageVector = icon, contentDescription = null, tint = iconTint, modifier = Modifier.size(22.dp))
        Spacer(Modifier.width(16.dp))
        Text(
            text = label,
            color = AetherColors.TextPrimary,
            fontSize = 14.5.sp,
            fontWeight = FontWeight.Medium
        )
    }
}
