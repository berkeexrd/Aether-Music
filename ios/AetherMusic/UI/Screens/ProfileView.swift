import SwiftUI
import PhotosUI
import UIKit

struct ProfileView: View {
    let authSession: AuthAccountSession?
    let likedCount: Int
    let playlistsCount: Int
    let topArtists: [TopArtistStat]
    let friends: [FriendActivity]
    let userSearchResults: [FriendActivity]
    let isAuthBusy: Bool
    let authError: String?
    let authInfoMessage: String?
    let strings: UiStrings

    let onSignIn: (String, String) -> Void
    let onSignUp: (String, String, String, String?) -> Void
    let onSignOut: () -> Void
    let onUpdateProfile: (String, String, String) -> Void
    let onUploadAvatar: (Data) -> Void
    let onUploadBanner: (Data) -> Void
    let onSearchUsers: (String) -> Void
    let onToggleFollow: (FriendActivity) -> Void
    let onOpenArtist: (TopArtistStat) -> Void
    let onOpenSettings: () -> Void

    @State private var showEditSheet = false
    @State private var showAuthSheet = false
    @State private var authStartsInSignUp = false
    @State private var showSignOutConfirm = false
    @State private var userSearchQuery = ""

    private var isTurkish: Bool {
        strings.navProfile == "Profil"
    }

    private var displayName: String {
        if let name = authSession?.displayName.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty {
            return name
        }
        return isTurkish ? "Aether Dinleyicisi" : "Aether Listener"
    }

    private var usernameHandle: String {
        if let uname = authSession?.username.trimmingCharacters(in: .whitespacesAndNewlines), !uname.isEmpty {
            return "@\(uname)"
        }
        return isTurkish ? "@misafir" : "@guest"
    }

    private var accentAvatarColor: Color {
        Color(hexString: authSession?.avatarColor ?? "#7C5CFF")
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: AetherTheme.xl) {
                    profileHeroHeader

                    listeningStatsRow

                    if authSession == nil {
                        signedOutPromoCard
                    }

                    if !topArtists.isEmpty {
                        topArtistsSection
                    }

                    if authSession != nil {
                        friendActivitySection
                        signOutButtonSection
                    }
                }
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .sheet(isPresented: $showEditSheet) {
            if let session = authSession {
                EditProfileSheet(
                    initialDisplayName: session.displayName,
                    initialBio: session.bio ?? "",
                    initialAvatarColor: session.avatarColor,
                    currentAvatarUrl: session.avatarUrl,
                    currentBannerUrl: session.bannerUrl,
                    strings: strings,
                    onSave: { name, bio, colorHex in
                        onUpdateProfile(name, bio, colorHex)
                    },
                    onUploadAvatar: onUploadAvatar,
                    onUploadBanner: onUploadBanner
                )
            }
        }
        .sheet(isPresented: $showAuthSheet) {
            AuthAccountSheet(
                initialSignUp: authStartsInSignUp,
                isBusy: isAuthBusy,
                errorMessage: authError,
                infoMessage: authInfoMessage,
                strings: strings,
                onSignIn: onSignIn,
                onSignUp: onSignUp
            )
        }
        .onChange(of: authSession?.userId) { _, newValue in
            if newValue != nil {
                showAuthSheet = false
            }
        }
        .confirmationDialog(strings.signOut, isPresented: $showSignOutConfirm, titleVisibility: .visible) {
            Button(strings.signOut, role: .destructive, action: onSignOut)
            Button(strings.cancel, role: .cancel) {}
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - Banner + Circular Avatar + Privacy-Safe @username Header

    private var profileHeroHeader: some View {
        VStack(alignment: .leading, spacing: 0) {
            ZStack(alignment: .topTrailing) {
                // Banner Background
                Group {
                    if let banner = authSession?.bannerUrl, let url = URL(string: banner) {
                        AsyncImage(url: url) { phase in
                            switch phase {
                            case .success(let image):
                                image
                                    .resizable()
                                    .scaledToFill()
                            default:
                                defaultBannerGradient
                            }
                        }
                    } else {
                        defaultBannerGradient
                    }
                }
                .frame(height: 152)
                .frame(maxWidth: .infinity)
                .clipped()
                .overlay(
                    LinearGradient(
                        colors: [Color.clear, AetherTheme.bgVoid.opacity(0.85)],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                )

                // Top-Right Settings Gear Button
                Button(action: onOpenSettings) {
                    ZStack {
                        Circle()
                            .fill(Color.black.opacity(0.45))
                            .overlay(
                                Circle().strokeBorder(Color.white.opacity(0.18), lineWidth: 1)
                            )
                        Image(systemName: "gearshape.fill")
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(.white)
                    }
                    .frame(width: 38, height: 38)
                }
                .buttonStyle(.plain)
                .padding(.top, 12)
                .padding(.trailing, AetherTheme.lg)
            }

            // Overlapping Circular Avatar + Edit Button Row
            HStack(alignment: .bottom) {
                profileAvatarView(size: 86)
                    .overlay(
                        Circle().strokeBorder(AetherTheme.bgVoid, lineWidth: 4)
                    )
                    .shadow(color: Color.black.opacity(0.45), radius: 10, y: 5)

                Spacer()

                if authSession != nil {
                    Button {
                        showEditSheet = true
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: "pencil")
                                .font(.system(size: 12.5, weight: .bold))
                            Text(strings.editProfile)
                                .font(.system(size: 13, weight: .semibold))
                        }
                        .foregroundStyle(AetherTheme.textPrimary)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .background(AetherTheme.bgElevated)
                        .clipShape(Capsule())
                        .overlay(
                            Capsule().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, AetherTheme.lg)
            .offset(y: -34)
            .padding(.bottom, -24)

            // Display Name + @username ONLY (Never email) + Bio
            VStack(alignment: .leading, spacing: 5) {
                Text(displayName)
                    .font(.system(size: 23, weight: .bold, design: .rounded))
                    .foregroundStyle(AetherTheme.textPrimary)

                Text(usernameHandle)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(AetherTheme.accentHover)

                if let bio = authSession?.bio?.trimmingCharacters(in: .whitespacesAndNewlines), !bio.isEmpty {
                    Text(bio)
                        .font(.system(size: 13.5))
                        .foregroundStyle(AetherTheme.textSecondary)
                        .lineLimit(3)
                        .padding(.top, 4)
                }
            }
            .padding(.horizontal, AetherTheme.lg)
        }
    }

    private var defaultBannerGradient: some View {
        LinearGradient(
            colors: [
                accentAvatarColor.opacity(0.75),
                AetherTheme.bgElevated,
                AetherTheme.bgVoid
            ],
            startPoint: .topLeading,
            endPoint: .bottomTrailing
        )
    }

    private func profileAvatarView(size: CGFloat) -> some View {
        ZStack {
            Circle()
                .fill(
                    LinearGradient(
                        colors: [accentAvatarColor, accentAvatarColor.opacity(0.65)],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    )
                )

            if let avatarUrl = authSession?.avatarUrl, let url = URL(string: avatarUrl) {
                AsyncImage(url: url) { phase in
                    switch phase {
                    case .success(let image):
                        image
                            .resizable()
                            .scaledToFill()
                    default:
                        avatarInitialLabel(size: size)
                    }
                }
            } else {
                avatarInitialLabel(size: size)
            }
        }
        .frame(width: size, height: size)
        .clipShape(Circle())
    }

    private func avatarInitialLabel(size: CGFloat) -> some View {
        Text(String(displayName.prefix(1)).uppercased())
            .font(.system(size: size * 0.4, weight: .bold, design: .rounded))
            .foregroundStyle(.white)
    }

    // MARK: - Listening Stats Row (Beğeni / Liste / Takipçi / Takip)

    private var listeningStatsRow: some View {
        HStack(spacing: AetherTheme.sm) {
            statTile(
                value: "\(max(likedCount, authSession?.likedCount ?? 0))",
                label: isTurkish ? "Beğeni" : "Likes"
            )
            statTile(
                value: "\(max(playlistsCount, authSession?.playlistsCount ?? 0))",
                label: isTurkish ? "Liste" : "Playlists"
            )
            statTile(
                value: "\(authSession?.followersCount ?? 0)",
                label: isTurkish ? "Takipçi" : "Followers"
            )
            statTile(
                value: "\(authSession?.followingCount ?? 0)",
                label: isTurkish ? "Takip" : "Following"
            )
        }
        .padding(.horizontal, AetherTheme.lg)
    }

    private func statTile(value: String, label: String) -> some View {
        VStack(spacing: 3) {
            Text(value)
                .font(.system(size: 18, weight: .bold, design: .rounded))
                .foregroundStyle(AetherTheme.textPrimary)
                .lineLimit(1)
                .minimumScaleFactor(0.75)

            Text(label)
                .font(.system(size: 11.5, weight: .medium))
                .foregroundStyle(AetherTheme.textSecondary)
                .lineLimit(1)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 12)
        .background(AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
        )
    }

    // MARK: - Signed Out Inline Card

    private var signedOutPromoCard: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            HStack(spacing: AetherTheme.md) {
                ZStack {
                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                        .fill(
                            LinearGradient(
                                colors: [AetherTheme.accent, Color(hex: 0x3FB984)],
                                startPoint: .topLeading,
                                endPoint: .bottomTrailing
                            )
                        )
                    Image(systemName: "waveform")
                        .font(.system(size: 20, weight: .bold))
                        .foregroundStyle(.white)
                }
                .frame(width: 46, height: 46)

                VStack(alignment: .leading, spacing: 3) {
                    Text(isTurkish ? "Aether Cloud Hesabı" : "Aether Cloud Account")
                        .font(.system(size: 16, weight: .bold))
                        .foregroundStyle(AetherTheme.textPrimary)

                    Text(
                        isTurkish
                            ? "Listelerini, beğenilerini ve arkadaş aktiviteni cihazlar arası eşitle."
                            : "Sync playlists, liked songs, and friend activity across devices."
                    )
                    .font(.system(size: 12.5))
                    .foregroundStyle(AetherTheme.textSecondary)
                    .fixedSize(horizontal: false, vertical: true)
                }
            }

            HStack(spacing: AetherTheme.sm) {
                Button {
                    authStartsInSignUp = false
                    showAuthSheet = true
                } label: {
                    Text(strings.signIn)
                        .font(.system(size: 14, weight: .bold))
                        .foregroundStyle(.black)
                        .frame(maxWidth: .infinity)
                        .frame(height: 42)
                        .background(AetherTheme.accentGreen)
                        .clipShape(Capsule())
                }
                .buttonStyle(.plain)

                Button {
                    authStartsInSignUp = true
                    showAuthSheet = true
                } label: {
                    Text(strings.signUp)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(AetherTheme.textPrimary)
                        .frame(maxWidth: .infinity)
                        .frame(height: 42)
                        .background(AetherTheme.bgElevated)
                        .clipShape(Capsule())
                        .overlay(
                            Capsule().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )
                }
                .buttonStyle(.plain)
            }
        }
        .padding(AetherTheme.lg)
        .background(AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
        )
        .padding(.horizontal, AetherTheme.lg)
    }

    // MARK: - Top Artists Strip

    private var topArtistsSection: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(
                title: isTurkish ? "En Çok Dinlenen Sanatçılar" : "Top Artists"
            )

            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(alignment: .top, spacing: AetherTheme.md) {
                    ForEach(topArtists.prefix(12)) { stat in
                        Button {
                            onOpenArtist(stat)
                        } label: {
                            VStack(spacing: AetherTheme.sm) {
                                ArtworkView(
                                    url: stat.artworkUrl,
                                    size: 88,
                                    cornerRadius: 44,
                                    circular: true
                                )
                                .shadow(color: Color.black.opacity(0.35), radius: 6, y: 3)

                                Text(stat.name)
                                    .font(.system(size: 12.5, weight: .semibold))
                                    .foregroundStyle(AetherTheme.textPrimary)
                                    .lineLimit(1)
                                    .frame(width: 88)
                            }
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, AetherTheme.lg)
            }
        }
    }

    // MARK: - Friend Activity + User Search

    private var friendActivitySection: some View {
        let isSearchingUsers = !userSearchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let displayedList = isSearchingUsers ? userSearchResults : friends

        return VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(title: strings.friendActivity)

            HStack(spacing: 10) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(AetherTheme.textMuted)

                TextField(
                    "",
                    text: $userSearchQuery,
                    prompt: Text(strings.searchUsers).foregroundStyle(AetherTheme.textMuted)
                )
                .font(.system(size: 14.5))
                .foregroundStyle(AetherTheme.textPrimary)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .onChange(of: userSearchQuery) { _, newValue in
                    onSearchUsers(newValue)
                }

                if !userSearchQuery.isEmpty {
                    Button {
                        userSearchQuery = ""
                        onSearchUsers("")
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 15))
                            .foregroundStyle(AetherTheme.textMuted)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(AetherTheme.bgElevated)
            .clipShape(Capsule())
            .overlay(
                Capsule().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
            )
            .padding(.horizontal, AetherTheme.lg)

            if displayedList.isEmpty {
                VStack(spacing: 6) {
                    Image(systemName: "person.2")
                        .font(.system(size: 24))
                        .foregroundStyle(AetherTheme.textMuted)
                    Text(
                        isSearchingUsers
                            ? strings.noResults
                            : (isTurkish ? "Henüz arkadaş aktivitesi yok" : "No friend activity yet")
                    )
                    .font(.system(size: 13.5))
                    .foregroundStyle(AetherTheme.textSecondary)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 24)
                .background(AetherTheme.bgSurface.opacity(0.7))
                .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                )
                .padding(.horizontal, AetherTheme.lg)
            } else {
                VStack(spacing: 8) {
                    ForEach(displayedList) { friend in
                        friendRow(friend)
                    }
                }
                .padding(.horizontal, AetherTheme.lg)
            }
        }
    }

    private func friendRow(_ friend: FriendActivity) -> some View {
        let color = Color(hexString: friend.avatarColor)
        return HStack(spacing: AetherTheme.md) {
            ZStack {
                Circle()
                    .fill(color.opacity(0.85))
                if let urlStr = friend.avatarUrl, let url = URL(string: urlStr) {
                    AsyncImage(url: url) { phase in
                        switch phase {
                        case .success(let image):
                            image.resizable().scaledToFill()
                        default:
                            Text(String(friend.displayName.prefix(1)).uppercased())
                                .font(.system(size: 16, weight: .bold))
                                .foregroundStyle(.white)
                        }
                    }
                } else {
                    Text(String(friend.displayName.prefix(1)).uppercased())
                        .font(.system(size: 16, weight: .bold))
                        .foregroundStyle(.white)
                }
            }
            .frame(width: 44, height: 44)
            .clipShape(Circle())

            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 5) {
                    Text(friend.displayName)
                        .font(.system(size: 14.5, weight: .semibold))
                        .foregroundStyle(AetherTheme.textPrimary)
                        .lineLimit(1)
                    Text("@\(friend.username)")
                        .font(.system(size: 12))
                        .foregroundStyle(AetherTheme.textMuted)
                        .lineLimit(1)
                }

                if let trackTitle = friend.lastTrackTitle, !trackTitle.isEmpty {
                    HStack(spacing: 5) {
                        Image(systemName: "music.note")
                            .font(.system(size: 10.5, weight: .bold))
                            .foregroundStyle(AetherTheme.accentGreen)
                        Text("\(trackTitle) • \(friend.lastTrackArtist ?? "")")
                            .font(.system(size: 12))
                            .foregroundStyle(AetherTheme.textSecondary)
                            .lineLimit(1)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            Button {
                onToggleFollow(friend)
            } label: {
                Text(friend.isFollowing ? strings.following : strings.follow)
                    .font(.system(size: 12, weight: .bold))
                    .foregroundStyle(friend.isFollowing ? AetherTheme.textPrimary : .white)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 7)
                    .background(friend.isFollowing ? AetherTheme.bgElevated : AetherTheme.accent)
                    .clipShape(Capsule())
                    .overlay(
                        Capsule()
                            .strokeBorder(
                                friend.isFollowing ? AetherTheme.borderSubtle : Color.clear,
                                lineWidth: 1
                            )
                    )
            }
            .buttonStyle(.plain)
        }
        .padding(12)
        .background(AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 0.75)
        )
    }

    // MARK: - Sign Out Button

    private var signOutButtonSection: some View {
        Button {
            showSignOutConfirm = true
        } label: {
            HStack(spacing: AetherTheme.sm) {
                Image(systemName: "rectangle.portrait.and.arrow.right")
                    .font(.system(size: 15, weight: .semibold))
                Text(strings.signOut)
                    .font(.system(size: 15, weight: .semibold))
            }
            .foregroundStyle(AetherTheme.danger)
            .frame(maxWidth: .infinity)
            .frame(height: 46)
            .background(AetherTheme.danger.opacity(0.12))
            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                    .strokeBorder(AetherTheme.danger.opacity(0.28), lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .padding(.horizontal, AetherTheme.lg)
    }
}

// MARK: - Edit Profile Sheet (Name, Bio, Avatar Color, PhotosPicker for Avatar & Banner)

struct EditProfileSheet: View {
    let initialDisplayName: String
    let initialBio: String
    let initialAvatarColor: String
    let currentAvatarUrl: String?
    let currentBannerUrl: String?
    let strings: UiStrings

    let onSave: (String, String, String) -> Void
    let onUploadAvatar: (Data) -> Void
    let onUploadBanner: (Data) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var displayName: String
    @State private var bio: String
    @State private var selectedColorHex: String

    @State private var avatarPickerItem: PhotosPickerItem?
    @State private var bannerPickerItem: PhotosPickerItem?
    @State private var previewAvatarImage: UIImage?
    @State private var previewBannerImage: UIImage?

    private let paletteHexes: [String] = [
        "#7C5CFF", "#3FB984", "#E11D48", "#F97316",
        "#0EA5E9", "#EC4899", "#EAB308", "#10B981"
    ]

    private var isTurkish: Bool {
        strings.editProfile == "Profili Düzenle"
    }

    init(
        initialDisplayName: String,
        initialBio: String,
        initialAvatarColor: String,
        currentAvatarUrl: String?,
        currentBannerUrl: String?,
        strings: UiStrings,
        onSave: @escaping (String, String, String) -> Void,
        onUploadAvatar: @escaping (Data) -> Void,
        onUploadBanner: @escaping (Data) -> Void
    ) {
        self.initialDisplayName = initialDisplayName
        self.initialBio = initialBio
        self.initialAvatarColor = initialAvatarColor
        self.currentAvatarUrl = currentAvatarUrl
        self.currentBannerUrl = currentBannerUrl
        self.strings = strings
        self.onSave = onSave
        self.onUploadAvatar = onUploadAvatar
        self.onUploadBanner = onUploadBanner
        _displayName = State(initialValue: initialDisplayName)
        _bio = State(initialValue: initialBio)
        _selectedColorHex = State(initialValue: initialAvatarColor)
    }

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                ScrollView(.vertical, showsIndicators: false) {
                    VStack(alignment: .leading, spacing: AetherTheme.xl) {
                        // Banner & Avatar PhotosPickers
                        VStack(spacing: AetherTheme.md) {
                            PhotosPicker(selection: $bannerPickerItem, matching: .images) {
                                ZStack {
                                    if let previewBannerImage {
                                        Image(uiImage: previewBannerImage)
                                            .resizable()
                                            .scaledToFill()
                                    } else if let currentBannerUrl, let url = URL(string: currentBannerUrl) {
                                        AsyncImage(url: url) { phase in
                                            switch phase {
                                            case .success(let image):
                                                image.resizable().scaledToFill()
                                            default:
                                                bannerFallback
                                            }
                                        }
                                    } else {
                                        bannerFallback
                                    }

                                    HStack(spacing: 6) {
                                        Image(systemName: "photo.fill")
                                            .font(.system(size: 13, weight: .semibold))
                                        Text(isTurkish ? "Kapak Fotoğrafı Seç" : "Change Banner")
                                            .font(.system(size: 13, weight: .semibold))
                                    }
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 7)
                                    .background(Color.black.opacity(0.55))
                                    .clipShape(Capsule())
                                }
                                .frame(height: 112)
                                .frame(maxWidth: .infinity)
                                .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                                )
                            }
                            .buttonStyle(.plain)

                            HStack(spacing: AetherTheme.md) {
                                PhotosPicker(selection: $avatarPickerItem, matching: .images) {
                                    ZStack(alignment: .bottomTrailing) {
                                        Group {
                                            if let previewAvatarImage {
                                                Image(uiImage: previewAvatarImage)
                                                    .resizable()
                                                    .scaledToFill()
                                            } else if let currentAvatarUrl, let url = URL(string: currentAvatarUrl) {
                                                AsyncImage(url: url) { phase in
                                                    switch phase {
                                                    case .success(let image):
                                                        image.resizable().scaledToFill()
                                                    default:
                                                        avatarCircleFallback
                                                    }
                                                }
                                            } else {
                                                avatarCircleFallback
                                            }
                                        }
                                        .frame(width: 68, height: 68)
                                        .clipShape(Circle())

                                        ZStack {
                                            Circle()
                                                .fill(AetherTheme.accent)
                                                .frame(width: 24, height: 24)
                                            Image(systemName: "camera.fill")
                                                .font(.system(size: 11, weight: .bold))
                                                .foregroundStyle(.white)
                                        }
                                    }
                                }
                                .buttonStyle(.plain)

                                VStack(alignment: .leading, spacing: 3) {
                                    Text(isTurkish ? "Profil Fotoğrafı" : "Profile Photo")
                                        .font(.system(size: 15, weight: .semibold))
                                        .foregroundStyle(AetherTheme.textPrimary)
                                    Text(isTurkish ? "Değiştirmek için dokun" : "Tap to pick from Photos")
                                        .font(.system(size: 12.5))
                                        .foregroundStyle(AetherTheme.textSecondary)
                                }

                                Spacer()
                            }
                        }

                        // Display Name
                        VStack(alignment: .leading, spacing: AetherTheme.sm) {
                            Text(isTurkish ? "Görünen Ad" : "Display Name")
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(AetherTheme.textSecondary)

                            TextField("", text: $displayName)
                                .font(.system(size: 15.5, weight: .medium))
                                .foregroundStyle(AetherTheme.textPrimary)
                                .padding(AetherTheme.md)
                                .background(AetherTheme.bgElevated)
                                .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                                )
                        }

                        // Bio
                        VStack(alignment: .leading, spacing: AetherTheme.sm) {
                            Text(isTurkish ? "Hakkında" : "Bio")
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(AetherTheme.textSecondary)

                            TextField("", text: $bio, axis: .vertical)
                                .lineLimit(3...5)
                                .font(.system(size: 14.5))
                                .foregroundStyle(AetherTheme.textPrimary)
                                .padding(AetherTheme.md)
                                .background(AetherTheme.bgElevated)
                                .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                                )
                        }

                        // Avatar Accent Color Picker
                        VStack(alignment: .leading, spacing: AetherTheme.sm) {
                            Text(isTurkish ? "Profil Rengi" : "Avatar Color")
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(AetherTheme.textSecondary)

                            HStack(spacing: 12) {
                                ForEach(paletteHexes, id: \.self) { hex in
                                    let selected = selectedColorHex.caseInsensitiveCompare(hex) == .orderedSame
                                    Button {
                                        selectedColorHex = hex
                                    } label: {
                                        Circle()
                                            .fill(Color(hexString: hex))
                                            .frame(width: 32, height: 32)
                                            .overlay(
                                                Circle()
                                                    .strokeBorder(Color.white, lineWidth: selected ? 2.5 : 0)
                                            )
                                            .scaleEffect(selected ? 1.1 : 1.0)
                                            .animation(.easeInOut(duration: 0.16), value: selected)
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }
                    }
                    .padding(AetherTheme.lg)
                }
            }
            .navigationTitle(strings.editProfile)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(strings.cancel) { dismiss() }
                        .foregroundStyle(AetherTheme.textSecondary)
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button(strings.save) {
                        let cleanName = displayName.trimmingCharacters(in: .whitespacesAndNewlines)
                        let cleanBio = bio.trimmingCharacters(in: .whitespacesAndNewlines)
                        onSave(cleanName.isEmpty ? initialDisplayName : cleanName, cleanBio, selectedColorHex)
                        dismiss()
                    }
                    .fontWeight(.bold)
                    .foregroundStyle(AetherTheme.accentGreen)
                }
            }
        }
        .onChange(of: avatarPickerItem) { _, item in
            guard let item else { return }
            Task {
                if let data = try? await item.loadTransferable(type: Data.self) {
                    if let uiImage = UIImage(data: data) {
                        await MainActor.run { previewAvatarImage = uiImage }
                    }
                    let compressed = UIImage(data: data)?.jpegData(compressionQuality: 0.82) ?? data
                    await MainActor.run { onUploadAvatar(compressed) }
                }
            }
        }
        .onChange(of: bannerPickerItem) { _, item in
            guard let item else { return }
            Task {
                if let data = try? await item.loadTransferable(type: Data.self) {
                    if let uiImage = UIImage(data: data) {
                        await MainActor.run { previewBannerImage = uiImage }
                    }
                    let compressed = UIImage(data: data)?.jpegData(compressionQuality: 0.82) ?? data
                    await MainActor.run { onUploadBanner(compressed) }
                }
            }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .preferredColorScheme(.dark)
    }

    private var bannerFallback: some View {
        LinearGradient(
            colors: [Color(hexString: selectedColorHex).opacity(0.8), AetherTheme.bgElevated],
            startPoint: .topLeading,
            endPoint: .bottomTrailing
        )
    }

    private var avatarCircleFallback: some View {
        ZStack {
            Circle().fill(Color(hexString: selectedColorHex))
            Text(String(displayName.prefix(1)).uppercased())
                .font(.system(size: 26, weight: .bold, design: .rounded))
                .foregroundStyle(.white)
        }
    }
}

// MARK: - Sign In / Sign Up Sheet

private struct AuthAccountSheet: View {
    let initialSignUp: Bool
    let isBusy: Bool
    let errorMessage: String?
    let infoMessage: String?
    let strings: UiStrings
    let onSignIn: (String, String) -> Void
    let onSignUp: (String, String, String, String?) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var isSignUp: Bool
    @State private var displayName = ""
    @State private var email = ""
    @State private var usernameOrEmail = ""
    @State private var password = ""

    private var isTurkish: Bool {
        strings.signIn == "Giriş Yap"
    }

    init(
        initialSignUp: Bool,
        isBusy: Bool,
        errorMessage: String?,
        infoMessage: String?,
        strings: UiStrings,
        onSignIn: @escaping (String, String) -> Void,
        onSignUp: @escaping (String, String, String, String?) -> Void
    ) {
        self.initialSignUp = initialSignUp
        self.isBusy = isBusy
        self.errorMessage = errorMessage
        self.infoMessage = infoMessage
        self.strings = strings
        self.onSignIn = onSignIn
        self.onSignUp = onSignUp
        _isSignUp = State(initialValue: initialSignUp)
    }

    private var canSubmit: Bool {
        guard !isBusy else { return false }
        let u = usernameOrEmail.trimmingCharacters(in: .whitespacesAndNewlines)
        if isSignUp {
            return !u.isEmpty && password.count >= 6
        }
        return !u.isEmpty && password.count >= 4
    }

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                ScrollView(.vertical, showsIndicators: false) {
                    VStack(spacing: AetherTheme.lg) {
                        VStack(spacing: 8) {
                            ZStack {
                                RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                                    .fill(
                                        LinearGradient(
                                            colors: [AetherTheme.accent, AetherTheme.accentGreen],
                                            startPoint: .topLeading,
                                            endPoint: .bottomTrailing
                                        )
                                    )
                                Image(systemName: "waveform")
                                    .font(.system(size: 26, weight: .bold))
                                    .foregroundStyle(.white)
                            }
                            .frame(width: 58, height: 58)

                            Text("Aether Music")
                                .font(.system(size: 22, weight: .bold, design: .rounded))
                                .foregroundStyle(AetherTheme.textPrimary)

                            Text(isSignUp ? strings.signUp : strings.signIn)
                                .font(.system(size: 13.5))
                                .foregroundStyle(AetherTheme.textSecondary)
                        }
                        .padding(.top, AetherTheme.sm)

                        VStack(spacing: AetherTheme.md) {
                            if isSignUp {
                                authField(
                                    placeholder: isTurkish ? "Görünen Ad" : "Display Name",
                                    text: $displayName,
                                    autocap: .words
                                )
                                authField(
                                    placeholder: isTurkish ? "E-posta" : "Email",
                                    text: $email,
                                    keyboard: .emailAddress
                                )
                            }

                            authField(
                                placeholder: isSignUp
                                    ? (isTurkish ? "Kullanıcı Adı" : "Username")
                                    : (isTurkish ? "Kullanıcı Adı veya E-posta" : "Username or Email"),
                                text: $usernameOrEmail
                            )

                            SecureField(
                                "",
                                text: $password,
                                prompt: Text(isTurkish ? "Şifre" : "Password").foregroundStyle(AetherTheme.textMuted)
                            )
                            .font(.system(size: 15))
                            .foregroundStyle(AetherTheme.textPrimary)
                            .padding(AetherTheme.md)
                            .background(AetherTheme.bgElevated)
                            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                            )

                            if let infoMessage, !infoMessage.isEmpty {
                                Text(infoMessage)
                                    .font(.system(size: 13))
                                    .foregroundStyle(AetherTheme.accentGreen)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }

                            if let errorMessage, !errorMessage.isEmpty {
                                Text(errorMessage)
                                    .font(.system(size: 13))
                                    .foregroundStyle(AetherTheme.danger)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }

                            Button {
                                let cleanUser = usernameOrEmail.trimmingCharacters(in: .whitespacesAndNewlines)
                                if isSignUp {
                                    let cleanName = displayName.trimmingCharacters(in: .whitespacesAndNewlines)
                                    let cleanEmail = email.trimmingCharacters(in: .whitespacesAndNewlines)
                                    onSignUp(
                                        cleanUser,
                                        password,
                                        cleanName.isEmpty ? cleanUser : cleanName,
                                        cleanEmail.isEmpty ? nil : cleanEmail
                                    )
                                } else {
                                    onSignIn(cleanUser, password)
                                }
                            } label: {
                                HStack {
                                    if isBusy {
                                        ProgressView().tint(.black)
                                    } else {
                                        Text(isSignUp ? strings.signUp : strings.signIn)
                                            .font(.system(size: 15.5, weight: .bold))
                                    }
                                }
                                .foregroundStyle(.black)
                                .frame(maxWidth: .infinity)
                                .frame(height: 48)
                                .background(canSubmit ? AetherTheme.accentGreen : AetherTheme.bgElevated)
                                .clipShape(Capsule())
                            }
                            .buttonStyle(.plain)
                            .disabled(!canSubmit)

                            Button {
                                withAnimation(.easeInOut(duration: 0.18)) {
                                    isSignUp.toggle()
                                }
                            } label: {
                                Text(isSignUp ? strings.signIn : strings.signUp)
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(AetherTheme.accentHover)
                            }
                            .buttonStyle(.plain)
                            .padding(.top, 4)
                        }
                    }
                    .padding(AetherTheme.lg)
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        dismiss()
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 20))
                            .foregroundStyle(AetherTheme.textMuted)
                    }
                }
            }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .preferredColorScheme(.dark)
    }

    private func authField(
        placeholder: String,
        text: Binding<String>,
        keyboard: UIKeyboardType = .default,
        autocap: TextInputAutocapitalization = .never
    ) -> some View {
        TextField(
            "",
            text: text,
            prompt: Text(placeholder).foregroundStyle(AetherTheme.textMuted)
        )
        .keyboardType(keyboard)
        .textInputAutocapitalization(autocap)
        .autocorrectionDisabled()
        .font(.system(size: 15))
        .foregroundStyle(AetherTheme.textPrimary)
        .padding(AetherTheme.md)
        .background(AetherTheme.bgElevated)
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
        )
    }
}
