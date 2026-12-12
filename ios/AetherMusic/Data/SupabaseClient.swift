import Foundation

enum SupabaseError: LocalizedError, Sendable {
    case invalidInput(String)
    case httpError(String)
    case notFound(String)
    case invalidResponse(String)

    var errorDescription: String? {
        switch self {
        case .invalidInput(let msg): return msg
        case .httpError(let msg): return msg
        case .notFound(let msg): return msg
        case .invalidResponse(let msg): return msg
        }
    }
}

actor SupabaseClient {

    private let baseUrl: String
    private let apiKey: String
    private let session: URLSession
    private var refreshTask: Task<AuthAccountSession, Never>?

    var isEnabled: Bool {
        !baseUrl.isEmpty && !apiKey.isEmpty
    }

    init(
        baseUrl: String = AetherConfig.supabaseUrl,
        apiKey: String = AetherConfig.supabaseKey,
        session: URLSession? = nil
    ) {
        self.baseUrl = baseUrl.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        self.apiKey = apiKey.trimmingCharacters(in: .whitespacesAndNewlines)

        if let session {
            self.session = session
        } else {
            let cfg = URLSessionConfiguration.default
            cfg.timeoutIntervalForRequest = 18
            cfg.timeoutIntervalForResource = 35
            cfg.requestCachePolicy = .reloadIgnoringLocalCacheData
            self.session = URLSession(configuration: cfg)
        }
    }

    // MARK: - Auth

    func signIn(usernameOrEmail: String, password: String) async throws -> AuthAccountSession {
        let raw = usernameOrEmail.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty, !password.isEmpty else {
            throw SupabaseError.invalidInput("Kullanıcı adı ve şifre gerekli")
        }

        let email: String
        if raw.contains("@") && !raw.hasPrefix("@") {
            email = raw.lowercased()
        } else {
            let clean = raw.hasPrefix("@") ? String(raw.dropFirst()).lowercased() : raw.lowercased()
            let rows = (try? await restGetArray(
                path: "/rest/v1/profiles?username=eq.\(Self.enc(clean))&select=login_email&limit=1",
                token: nil
            )) ?? []
            if let first = rows.first, let found = Self.nonEmptyString(first["login_email"]) {
                email = found
            } else {
                email = "\(clean)@users.aether.app"
            }
        }

        let authObj = try await postAuth(
            path: "/auth/v1/token?grant_type=password",
            body: ["email": email, "password": password]
        )
        return await buildSessionFromAuth(authObj, fallback: nil)
    }

    func signUp(
        username: String,
        password: String,
        displayName: String,
        email: String?
    ) async throws -> SignUpOutcome {
        let trimmedUser = username.trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanUser = (trimmedUser.hasPrefix("@") ? String(trimmedUser.dropFirst()) : trimmedUser).lowercased()
        guard cleanUser.count >= 2 else {
            throw SupabaseError.invalidInput("Kullanıcı adı en az 2 karakter olmalı")
        }

        let avail = try await postRpc(
            fnName: "is_username_available",
            body: ["p_username": cleanUser],
            token: nil
        ).trimmingCharacters(in: .whitespacesAndNewlines)

        if avail == "false" {
            throw SupabaseError.invalidInput("@\(cleanUser) kullanıcı adı zaten alınmış")
        }

        let trimmedEmail = email?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let cleanEmail = (trimmedEmail?.isEmpty == false) ? trimmedEmail! : "\(cleanUser)@users.aether.app"
        let trimmedDisplay = displayName.trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanDisplay = trimmedDisplay.isEmpty ? cleanUser : trimmedDisplay

        let payload: [String: Any] = [
            "email": cleanEmail,
            "password": password,
            "data": [
                "username": cleanUser,
                "display_name": cleanDisplay,
                "avatar_color": "#7c5cff"
            ]
        ]

        let resp = try await postAuth(path: "/auth/v1/signup", body: payload)
        let accessToken = Self.nonEmptyString(resp["access_token"]) ?? ""
        if accessToken.isEmpty {
            return SignUpOutcome(
                session: nil,
                confirmationRequired: true,
                infoMessage: cleanEmail
            )
        }

        let built = await buildSessionFromAuth(resp, fallback: nil)
        return SignUpOutcome(session: built, confirmationRequired: false, infoMessage: nil)
    }

    func ensureFreshSession(_ session: AuthAccountSession) async -> AuthAccountSession {
        let nowMs = Self.nowMs()
        if session.expiresAtMs == 0 || nowMs < session.expiresAtMs - 60_000 || session.refreshToken.isEmpty {
            return session
        }

        if let active = refreshTask {
            return await active.value
        }

        let task = Task<AuthAccountSession, Never> {
            await self.performTokenRefresh(session: session)
        }
        refreshTask = task
        let result = await task.value
        refreshTask = nil
        return result
    }

    private func performTokenRefresh(session: AuthAccountSession) async -> AuthAccountSession {
        do {
            let resp = try await postAuth(
                path: "/auth/v1/token?grant_type=refresh_token",
                body: ["refresh_token": session.refreshToken]
            )
            return await buildSessionFromAuth(resp, fallback: session)
        } catch {
            return session
        }
    }

    // MARK: - Profile & Media

    func fetchProfile(token: String, userId: String) async throws -> AuthAccountSession {
        let rows = try await restGetArray(
            path: "/rest/v1/profiles?id=eq.\(Self.enc(userId))&select=*&limit=1",
            token: token
        )
        guard let prof = rows.first else {
            throw SupabaseError.notFound("Profil bulunamadı")
        }
        let counts = await fetchSocialCounts(token: token, userId: userId)
        let username = Self.nonEmptyString(prof["username"]) ?? ""
        let displayName = Self.nonEmptyString(prof["display_name"]) ?? username

        return AuthAccountSession(
            token: token,
            refreshToken: "",
            expiresAtMs: 0,
            userId: userId,
            username: username,
            displayName: displayName,
            bio: Self.nonEmptyString(prof["bio"]),
            avatarColor: Self.nonEmptyString(prof["avatar_color"]) ?? "#7c5cff",
            avatarUrl: Self.nonEmptyString(prof["avatar_url"]),
            bannerUrl: Self.nonEmptyString(prof["banner_url"]),
            likedCount: counts.liked,
            playlistsCount: counts.playlists,
            followersCount: counts.followers,
            followingCount: counts.following
        )
    }

    func updateProfile(
        token: String,
        userId: String,
        displayName: String,
        bio: String,
        avatarColor: String
    ) async throws {
        let body: [String: Any] = [
            "display_name": displayName.trimmingCharacters(in: .whitespacesAndNewlines),
            "bio": bio.trimmingCharacters(in: .whitespacesAndNewlines),
            "avatar_color": avatarColor.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "#7c5cff" : avatarColor
        ]
        try await restPatch(path: "/rest/v1/profiles?id=eq.\(Self.enc(userId))", body: body, token: token)
    }

    func uploadProfileImage(
        token: String,
        userId: String,
        kind: String,
        jpegData: Data
    ) async throws -> String {
        let cleanKind = kind.lowercased() == "banner" ? "banner" : "avatar"
        let objectPath = "\(userId)/\(cleanKind).jpg"
        guard let url = URL(string: "\(baseUrl)/storage/v1/object/profile-media/\(objectPath)") else {
            throw SupabaseError.invalidInput("Geçersiz yükleme adresi")
        }

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.httpBody = jpegData
        req.setValue("image/jpeg", forHTTPHeaderField: "Content-Type")
        req.setValue(apiKey, forHTTPHeaderField: "apikey")
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.setValue("true", forHTTPHeaderField: "x-upsert")

        let (data, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            let code = (response as? HTTPURLResponse)?.statusCode ?? 0
            let bodyText = String(data: data, encoding: .utf8) ?? ""
            throw SupabaseError.httpError("Upload HTTP \(code): \(bodyText)")
        }

        let publicUrl = "\(baseUrl)/storage/v1/object/public/profile-media/\(objectPath)?v=\(Self.nowMs())"
        let column = cleanKind == "banner" ? "banner_url" : "avatar_url"
        try await restPatch(
            path: "/rest/v1/profiles?id=eq.\(Self.enc(userId))",
            body: [column: publicUrl],
            token: token
        )
        return publicUrl
    }

    // MARK: - Likes & Recents (with Cross-Device Resume)

    func fetchLikes(token: String, userId: String) async -> [Track] {
        guard let arr = try? await restGetArray(
            path: "/rest/v1/user_likes?user_id=eq.\(Self.enc(userId))&order=liked_at.desc&select=track",
            token: token
        ) else {
            return []
        }
        return arr.compactMap { row -> Track? in
            guard let trackObj = row["track"] as? [String: Any] else { return nil }
            return Self.jsonToTrack(trackObj)
        }
    }

    func setLike(token: String, userId: String, track: Track, liked: Bool) async {
        if liked {
            let body: [String: Any] = [
                "user_id": userId,
                "track_id": track.id,
                "track": Self.trackToJson(track)
            ]
            _ = try? await restPost(
                path: "/rest/v1/user_likes?on_conflict=user_id,track_id",
                bodyObject: body,
                token: token,
                prefer: "resolution=merge-duplicates"
            )
        } else {
            try? await restDelete(
                path: "/rest/v1/user_likes?user_id=eq.\(Self.enc(userId))&track_id=eq.\(Self.enc(track.id))",
                token: token
            )
        }
    }

    func fetchRecents(token: String, userId: String) async -> [Track] {
        guard let arr = try? await restGetArray(
            path: "/rest/v1/user_recent?user_id=eq.\(Self.enc(userId))&order=played_at.desc&limit=25&select=track",
            token: token
        ) else {
            return []
        }
        return arr.compactMap { row -> Track? in
            guard let trackObj = row["track"] as? [String: Any] else { return nil }
            return Self.jsonToTrack(trackObj)
        }
    }

    func recordRecent(token: String, userId: String, track: Track, lastPosition: Double? = nil) async {
        var trackJson = Self.trackToJson(track)
        if let pos = lastPosition ?? track.lastPosition, pos.isFinite, pos >= 0 {
            trackJson["lastPosition"] = pos
            trackJson["lastUpdatedMs"] = Self.nowMs()
        }

        let body: [String: Any] = [
            "user_id": userId,
            "track_id": track.id,
            "track": trackJson,
            "played_at": Self.isoNow()
        ]
        _ = try? await restPost(
            path: "/rest/v1/user_recent?on_conflict=user_id,track_id",
            bodyObject: body,
            token: token,
            prefer: "resolution=merge-duplicates"
        )
    }

    // MARK: - Cloud Playlists & Collaborators

    func fetchPlaylists(token: String, userId: String) async -> [PlaylistModel] {
        let ownedRows = (try? await restGetArray(
            path: "/rest/v1/cloud_playlists?owner_id=eq.\(Self.enc(userId))&select=id,owner_id,name,description,is_public,invite_code,created_at,updated_at&order=updated_at.desc",
            token: token
        )) ?? []

        var collabRoles: [String: String] = [:]
        if let cArr = try? await restGetArray(
            path: "/rest/v1/cloud_playlist_collaborators?user_id=eq.\(Self.enc(userId))&select=playlist_id,role",
            token: token
        ) {
            for item in cArr {
                if let pid = Self.nonEmptyString(item["playlist_id"]) {
                    collabRoles[pid] = Self.nonEmptyString(item["role"]) ?? "viewer"
                }
            }
        }

        var allRows: [[String: Any]] = []
        var seenIds: Set<String> = []
        for row in ownedRows {
            if let pid = Self.nonEmptyString(row["id"]), seenIds.insert(pid).inserted {
                allRows.append(row)
            }
        }

        let extraIds = collabRoles.keys.filter { !seenIds.contains($0) }
        if !extraIds.isEmpty,
           let sharedRows = try? await restGetArray(
               path: "/rest/v1/cloud_playlists?id=in.(\(extraIds.joined(separator: ",")))&select=id,owner_id,name,description,is_public,invite_code,created_at,updated_at&order=updated_at.desc",
               token: token
           ) {
            for row in sharedRows {
                if let pid = Self.nonEmptyString(row["id"]), seenIds.insert(pid).inserted {
                    allRows.append(row)
                }
            }
        }

        var out: [PlaylistModel] = []
        for row in allRows {
            guard let pid = Self.nonEmptyString(row["id"]),
                  let ownerId = Self.nonEmptyString(row["owner_id"]) else { continue }

            let isMine = ownerId == userId
            let collabs = await fetchCollaborators(token: token, playlistId: pid)
            let role = isMine ? "owner" : (collabRoles[pid] ?? collabs.first { $0.userId == userId }?.role ?? "viewer")

            let tracks = await fetchPlaylistTracks(token: token, playlistId: pid)
            let ownerName = await fetchDisplayName(token: token, userId: ownerId)
            let updatedAtMs = Self.parseIsoMs(Self.nonEmptyString(row["updated_at"])) ?? Self.nowMs()

            out.append(
                PlaylistModel(
                    id: pid,
                    name: Self.nonEmptyString(row["name"]) ?? "Playlist",
                    description: Self.nonEmptyString(row["description"]),
                    tracks: tracks,
                    updatedAtMs: updatedAtMs,
                    ownerId: ownerId,
                    ownerName: ownerName,
                    isPublic: (row["is_public"] as? Bool) ?? true,
                    inviteCode: Self.nonEmptyString(row["invite_code"]),
                    role: role,
                    collaborators: collabs
                )
            )
        }
        return out
    }

    func createPlaylist(
        token: String,
        userId: String,
        name: String,
        description: String? = nil
    ) async throws -> PlaylistModel {
        let cleanName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanName.isEmpty else {
            throw SupabaseError.invalidInput("Çalma listesi adı boş olamaz")
        }

        let code = Self.makeInviteCode()
        let cleanDesc = description?.trimmingCharacters(in: .whitespacesAndNewlines)
        let body: [String: Any] = [
            "owner_id": userId,
            "name": cleanName,
            "description": (cleanDesc?.isEmpty == false) ? cleanDesc! : NSNull(),
            "is_public": true,
            "invite_code": code
        ]

        let arr = try await restPostArray(path: "/rest/v1/cloud_playlists", body: body, token: token)
        guard let row = arr.first, let pid = Self.nonEmptyString(row["id"]) else {
            throw SupabaseError.invalidResponse("Çalma listesi oluşturulamadı")
        }

        return PlaylistModel(
            id: pid,
            name: Self.nonEmptyString(row["name"]) ?? cleanName,
            description: Self.nonEmptyString(row["description"]),
            tracks: [],
            updatedAtMs: Self.nowMs(),
            ownerId: userId,
            ownerName: nil,
            isPublic: (row["is_public"] as? Bool) ?? true,
            inviteCode: Self.nonEmptyString(row["invite_code"]) ?? code,
            role: "owner",
            collaborators: []
        )
    }

    func renamePlaylist(token: String, playlistId: String, name: String) async throws {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            throw SupabaseError.invalidInput("Çalma listesi adı boş olamaz")
        }
        try await restPatch(
            path: "/rest/v1/cloud_playlists?id=eq.\(Self.enc(playlistId))",
            body: ["name": trimmed, "updated_at": Self.isoNow()],
            token: token
        )
    }

    func deletePlaylist(token: String, playlistId: String) async throws {
        try await restDelete(path: "/rest/v1/cloud_playlists?id=eq.\(Self.enc(playlistId))", token: token)
    }

    func addTrackToPlaylist(token: String, playlistId: String, track: Track) async throws {
        try await addTracksToPlaylist(token: token, playlistId: playlistId, tracks: [track])
    }

    func addTracksToPlaylist(token: String, playlistId: String, tracks: [Track]) async throws {
        guard !tracks.isEmpty else { return }
        let existing = (try? await restGetArray(
            path: "/rest/v1/cloud_playlist_tracks?playlist_id=eq.\(Self.enc(playlistId))&order=position.desc&limit=1&select=position",
            token: token
        )) ?? []
        var nextPos = (Self.asInt(existing.first?["position"]) ?? -1) + 1

        var payload: [[String: Any]] = []
        payload.reserveCapacity(tracks.count)
        for track in tracks {
            payload.append([
                "playlist_id": playlistId,
                "track_id": track.id,
                "track": Self.trackToJson(track),
                "position": nextPos
            ])
            nextPos += 1
        }

        _ = try await restPost(
            path: "/rest/v1/cloud_playlist_tracks?on_conflict=playlist_id,track_id",
            bodyObject: payload,
            token: token,
            prefer: "resolution=ignore-duplicates"
        )
        try? await restPatch(
            path: "/rest/v1/cloud_playlists?id=eq.\(Self.enc(playlistId))",
            body: ["updated_at": Self.isoNow()],
            token: token
        )
    }

    func removeTrackFromPlaylist(token: String, playlistId: String, trackId: String) async throws {
        let normalizedId = trackId.hasPrefix("youtube:") ? trackId : "youtube:\(trackId)"
        try await restDelete(
            path: "/rest/v1/cloud_playlist_tracks?playlist_id=eq.\(Self.enc(playlistId))&track_id=eq.\(Self.enc(normalizedId))",
            token: token
        )
    }

    func joinPlaylistByCode(token: String, code: String) async throws -> PlaylistModel {
        let cleanCode = code.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanCode.isEmpty else {
            throw SupabaseError.invalidInput("Davet kodu boş olamaz")
        }

        let rawId = try await postRpc(
            fnName: "join_cloud_playlist_by_code",
            body: ["p_code": cleanCode],
            token: token
        )
        let pid = rawId.trimmingCharacters(in: CharacterSet.whitespacesAndNewlines.union(CharacterSet(charactersIn: "\"")))
        guard !pid.isEmpty else {
            throw SupabaseError.notFound("Davet kodu geçersiz veya liste bulunamadı")
        }

        let rows = try await restGetArray(
            path: "/rest/v1/cloud_playlists?id=eq.\(Self.enc(pid))&select=*&limit=1",
            token: token
        )
        guard let row = rows.first else {
            throw SupabaseError.notFound("Katılınan çalma listesi yüklenemedi")
        }

        let ownerId = Self.nonEmptyString(row["owner_id"])
        let tracks = await fetchPlaylistTracks(token: token, playlistId: pid)
        let collabs = await fetchCollaborators(token: token, playlistId: pid)
        let ownerName = ownerId != nil ? await fetchDisplayName(token: token, userId: ownerId!) : nil
        let updatedAtMs = Self.parseIsoMs(Self.nonEmptyString(row["updated_at"])) ?? Self.nowMs()

        return PlaylistModel(
            id: pid,
            name: Self.nonEmptyString(row["name"]) ?? "Playlist",
            description: Self.nonEmptyString(row["description"]),
            tracks: tracks,
            updatedAtMs: updatedAtMs,
            ownerId: ownerId,
            ownerName: ownerName,
            isPublic: (row["is_public"] as? Bool) ?? true,
            inviteCode: Self.nonEmptyString(row["invite_code"]),
            role: "editor",
            collaborators: collabs
        )
    }

    // MARK: - Social (Friends, Search Users, Follow)

    func fetchFriendActivity(token: String, userId: String) async -> [FriendActivity] {
        guard let follows = try? await restGetArray(
            path: "/rest/v1/follows?follower_id=eq.\(Self.enc(userId))&select=following_id",
            token: token
        ) else {
            return []
        }
        let ids = follows.compactMap { Self.nonEmptyString($0["following_id"]) }
        guard !ids.isEmpty else { return [] }

        let inClause = ids.joined(separator: ",")
        guard let profiles = try? await restGetArray(
            path: "/rest/v1/profiles?id=in.(\(inClause))&select=*",
            token: token
        ) else {
            return []
        }

        let recents = (try? await restGetArray(
            path: "/rest/v1/user_recent?user_id=in.(\(inClause))&order=played_at.desc&select=user_id,track",
            token: token
        )) ?? []

        var latestTrackByUser: [String: [String: Any]] = [:]
        for row in recents {
            guard let uid = Self.nonEmptyString(row["user_id"]),
                  latestTrackByUser[uid] == nil,
                  let tr = row["track"] as? [String: Any] else { continue }
            latestTrackByUser[uid] = tr
        }

        return profiles.compactMap { p -> FriendActivity? in
            guard let id = Self.nonEmptyString(p["id"]) else { return nil }
            let tr = latestTrackByUser[id]
            let rawTrackId = Self.nonEmptyString(tr?["id"])
            let vid = Self.nonEmptyString(tr?["videoId"])
                ?? rawTrackId.map { $0.hasPrefix("youtube:") ? String($0.dropFirst(8)) : $0 }

            return FriendActivity(
                id: id,
                username: Self.nonEmptyString(p["username"]) ?? "",
                displayName: Self.nonEmptyString(p["display_name"]) ?? Self.nonEmptyString(p["username"]) ?? "User",
                avatarColor: Self.nonEmptyString(p["avatar_color"]) ?? "#7c5cff",
                avatarUrl: Self.nonEmptyString(p["avatar_url"]),
                lastTrackTitle: Self.nonEmptyString(tr?["title"]),
                lastTrackArtist: Self.nonEmptyString(tr?["artist"]),
                lastVideoId: vid,
                lastArtworkUrl: Self.nonEmptyString(tr?["artworkUrl"]),
                isFollowing: true
            )
        }
    }

    func searchUsers(token: String, currentUserId: String, query: String) async -> [FriendActivity] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        let q = trimmed.hasPrefix("@") ? String(trimmed.dropFirst()) : trimmed
        guard !q.isEmpty else { return [] }

        let pattern = Self.enc("*\(q)*")
        guard let profiles = try? await restGetArray(
            path: "/rest/v1/profiles?or=(username.ilike.\(pattern),display_name.ilike.\(pattern))&id=neq.\(Self.enc(currentUserId))&limit=20&select=*",
            token: token
        ) else {
            return []
        }

        let follows = (try? await restGetArray(
            path: "/rest/v1/follows?follower_id=eq.\(Self.enc(currentUserId))&select=following_id",
            token: token
        )) ?? []
        let followingSet = Set(follows.compactMap { Self.nonEmptyString($0["following_id"]) })

        return profiles.compactMap { p -> FriendActivity? in
            guard let id = Self.nonEmptyString(p["id"]) else { return nil }
            return FriendActivity(
                id: id,
                username: Self.nonEmptyString(p["username"]) ?? "",
                displayName: Self.nonEmptyString(p["display_name"]) ?? Self.nonEmptyString(p["username"]) ?? "User",
                avatarColor: Self.nonEmptyString(p["avatar_color"]) ?? "#7c5cff",
                avatarUrl: Self.nonEmptyString(p["avatar_url"]),
                lastTrackTitle: nil,
                lastTrackArtist: nil,
                lastVideoId: nil,
                lastArtworkUrl: nil,
                isFollowing: followingSet.contains(id)
            )
        }
    }

    func setFollow(token: String, currentUserId: String, targetUserId: String, follow: Bool) async throws {
        if follow {
            _ = try await restPost(
                path: "/rest/v1/follows",
                bodyObject: ["follower_id": currentUserId, "following_id": targetUserId],
                token: token,
                prefer: "resolution=ignore-duplicates"
            )
        } else {
            try await restDelete(
                path: "/rest/v1/follows?follower_id=eq.\(Self.enc(currentUserId))&following_id=eq.\(Self.enc(targetUserId))",
                token: token
            )
        }
    }

    // MARK: - Internal Builders & Helpers

    private struct SocialCounts: Sendable {
        let liked: Int
        let playlists: Int
        let followers: Int
        let following: Int
    }

    private func buildSessionFromAuth(
        _ authObj: [String: Any],
        fallback: AuthAccountSession?
    ) async -> AuthAccountSession {
        let token = Self.nonEmptyString(authObj["access_token"]) ?? fallback?.token ?? ""
        let refresh = Self.nonEmptyString(authObj["refresh_token"]) ?? fallback?.refreshToken ?? ""
        let expiresIn = Self.asInt64(authObj["expires_in"]) ?? 3600
        let expiresAtMs = Self.nowMs() + expiresIn * 1000

        let userObj = authObj["user"] as? [String: Any]
        let uid = Self.nonEmptyString(userObj?["id"]) ?? fallback?.userId ?? ""
        let meta = userObj?["user_metadata"] as? [String: Any]

        let prof = (try? await restGetArray(
            path: "/rest/v1/profiles?id=eq.\(Self.enc(uid))&select=*&limit=1",
            token: token
        ))?.first

        let username = Self.nonEmptyString(prof?["username"])
            ?? Self.nonEmptyString(meta?["username"])
            ?? fallback?.username ?? ""
        let displayName = Self.nonEmptyString(prof?["display_name"])
            ?? Self.nonEmptyString(meta?["display_name"])
            ?? (fallback?.displayName.isEmpty == false ? fallback!.displayName : username)
        let bio = Self.nonEmptyString(prof?["bio"]) ?? fallback?.bio
        let avatarColor = Self.nonEmptyString(prof?["avatar_color"]) ?? fallback?.avatarColor ?? "#7c5cff"
        let avatarUrl = Self.nonEmptyString(prof?["avatar_url"]) ?? fallback?.avatarUrl
        let bannerUrl = Self.nonEmptyString(prof?["banner_url"]) ?? fallback?.bannerUrl

        let counts = await fetchSocialCounts(token: token, userId: uid)

        return AuthAccountSession(
            token: token,
            refreshToken: refresh,
            expiresAtMs: expiresAtMs,
            userId: uid,
            username: username,
            displayName: displayName,
            bio: bio,
            avatarColor: avatarColor,
            avatarUrl: avatarUrl,
            bannerUrl: bannerUrl,
            likedCount: counts.liked,
            playlistsCount: counts.playlists,
            followersCount: counts.followers,
            followingCount: counts.following
        )
    }

    private func fetchSocialCounts(token: String, userId: String) async -> SocialCounts {
        guard !userId.isEmpty, !token.isEmpty else {
            return SocialCounts(liked: 0, playlists: 0, followers: 0, following: 0)
        }
        let encUid = Self.enc(userId)
        async let likes = restRowCount(path: "/rest/v1/user_likes?user_id=eq.\(encUid)&select=track_id", token: token)
        async let pls = restRowCount(path: "/rest/v1/cloud_playlists?owner_id=eq.\(encUid)&select=id", token: token)
        async let followers = restRowCount(path: "/rest/v1/follows?following_id=eq.\(encUid)&select=follower_id", token: token)
        async let following = restRowCount(path: "/rest/v1/follows?follower_id=eq.\(encUid)&select=following_id", token: token)
        return await SocialCounts(liked: likes, playlists: pls, followers: followers, following: following)
    }

    private func restRowCount(path: String, token: String) async -> Int {
        (try? await restGetArray(path: path, token: token).count) ?? 0
    }

    private func fetchPlaylistTracks(token: String, playlistId: String) async -> [Track] {
        guard let arr = try? await restGetArray(
            path: "/rest/v1/cloud_playlist_tracks?playlist_id=eq.\(Self.enc(playlistId))&order=position.asc&select=track",
            token: token
        ) else {
            return []
        }
        return arr.compactMap { row -> Track? in
            guard let tr = row["track"] as? [String: Any] else { return nil }
            return Self.jsonToTrack(tr)
        }
    }

    private func fetchDisplayName(token: String, userId: String) async -> String? {
        guard let rows = try? await restGetArray(
            path: "/rest/v1/profiles?id=eq.\(Self.enc(userId))&select=display_name&limit=1",
            token: token
        ) else {
            return nil
        }
        return Self.nonEmptyString(rows.first?["display_name"])
    }

    private func fetchCollaborators(token: String, playlistId: String) async -> [PlaylistCollaborator] {
        guard let rows = try? await restGetArray(
            path: "/rest/v1/cloud_playlist_collaborators?playlist_id=eq.\(Self.enc(playlistId))&select=user_id,role",
            token: token
        ), !rows.isEmpty else {
            return []
        }

        let ids = rows.compactMap { Self.nonEmptyString($0["user_id"]) }
        guard !ids.isEmpty else { return [] }

        let profs = (try? await restGetArray(
            path: "/rest/v1/profiles?id=in.(\(ids.joined(separator: ",")))&select=id,username,display_name,avatar_color,avatar_url",
            token: token
        )) ?? []

        var profileMap: [String: [String: Any]] = [:]
        for p in profs {
            if let uid = Self.nonEmptyString(p["id"]) {
                profileMap[uid] = p
            }
        }

        return rows.compactMap { r -> PlaylistCollaborator? in
            guard let uid = Self.nonEmptyString(r["user_id"]) else { return nil }
            let p = profileMap[uid]
            return PlaylistCollaborator(
                userId: uid,
                username: Self.nonEmptyString(p?["username"]) ?? "",
                displayName: Self.nonEmptyString(p?["display_name"]) ?? "User",
                avatarColor: Self.nonEmptyString(p?["avatar_color"]) ?? "#7c5cff",
                avatarUrl: Self.nonEmptyString(p?["avatar_url"]),
                role: Self.nonEmptyString(r["role"]) ?? "viewer"
            )
        }
    }

    // MARK: - HTTP Transport

    private func postAuth(path: String, body: [String: Any]) async throws -> [String: Any] {
        guard let url = URL(string: "\(baseUrl)\(path)") else {
            throw SupabaseError.invalidResponse("Geçersiz Auth URL")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.httpBody = try JSONSerialization.data(withJSONObject: body)
        req.setValue(apiKey, forHTTPHeaderField: "apikey")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")

        let (data, response) = try await session.data(for: req)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            throw SupabaseError.httpError(Self.extractErrorMessage(from: data, fallback: "Auth HTTP \(status)"))
        }
        guard let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw SupabaseError.invalidResponse("Geçersiz Auth yanıtı")
        }
        return obj
    }

    private func postRpc(fnName: String, body: [String: Any], token: String?) async throws -> String {
        guard let url = URL(string: "\(baseUrl)/rest/v1/rpc/\(fnName)") else {
            throw SupabaseError.invalidResponse("Geçersiz RPC URL")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.httpBody = try JSONSerialization.data(withJSONObject: body)
        req.setValue(apiKey, forHTTPHeaderField: "apikey")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let token, !token.isEmpty {
            req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }

        let (data, response) = try await session.data(for: req)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            throw SupabaseError.httpError(Self.extractErrorMessage(from: data, fallback: "RPC \(fnName) HTTP \(status)"))
        }
        return String(data: data, encoding: .utf8) ?? ""
    }

    private func restGetArray(path: String, token: String?) async throws -> [[String: Any]] {
        guard let url = URL(string: "\(baseUrl)\(path)") else {
            throw SupabaseError.invalidResponse("Geçersiz REST URL")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "GET"
        req.setValue(apiKey, forHTTPHeaderField: "apikey")
        req.setValue("application/json", forHTTPHeaderField: "Accept")
        if let token, !token.isEmpty {
            req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }

        let (data, response) = try await session.data(for: req)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            throw SupabaseError.httpError(Self.extractErrorMessage(from: data, fallback: "REST GET HTTP \(status)"))
        }
        guard let arr = try JSONSerialization.jsonObject(with: data) as? [[String: Any]] else {
            return []
        }
        return arr
    }

    @discardableResult
    private func restPost(
        path: String,
        bodyObject: Any,
        token: String,
        prefer: String = "return=minimal"
    ) async throws -> Data {
        guard let url = URL(string: "\(baseUrl)\(path)") else {
            throw SupabaseError.invalidResponse("Geçersiz REST URL")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.httpBody = try JSONSerialization.data(withJSONObject: bodyObject)
        req.setValue(apiKey, forHTTPHeaderField: "apikey")
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue(prefer, forHTTPHeaderField: "Prefer")

        let (data, response) = try await session.data(for: req)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            throw SupabaseError.httpError(Self.extractErrorMessage(from: data, fallback: "REST POST HTTP \(status)"))
        }
        return data
    }

    private func restPostArray(path: String, body: [String: Any], token: String) async throws -> [[String: Any]] {
        let data = try await restPost(path: path, bodyObject: body, token: token, prefer: "return=representation")
        guard let arr = try JSONSerialization.jsonObject(with: data) as? [[String: Any]] else {
            return []
        }
        return arr
    }

    private func restPatch(path: String, body: [String: Any], token: String) async throws {
        guard let url = URL(string: "\(baseUrl)\(path)") else {
            throw SupabaseError.invalidResponse("Geçersiz REST URL")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "PATCH"
        req.httpBody = try JSONSerialization.data(withJSONObject: body)
        req.setValue(apiKey, forHTTPHeaderField: "apikey")
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")

        let (data, response) = try await session.data(for: req)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            throw SupabaseError.httpError(Self.extractErrorMessage(from: data, fallback: "REST PATCH HTTP \(status)"))
        }
    }

    private func restDelete(path: String, token: String) async throws {
        guard let url = URL(string: "\(baseUrl)\(path)") else {
            throw SupabaseError.invalidResponse("Geçersiz REST URL")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "DELETE"
        req.setValue(apiKey, forHTTPHeaderField: "apikey")
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        let (data, response) = try await session.data(for: req)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            throw SupabaseError.httpError(Self.extractErrorMessage(from: data, fallback: "REST DELETE HTTP \(status)"))
        }
    }

    // MARK: - Track JSONB Parity (PC / Android / iOS)

    private static func trackToJson(_ t: Track) -> [String: Any] {
        var dict: [String: Any] = [
            "id": t.id,
            "videoId": t.videoId,
            "title": t.title,
            "artist": t.artist,
            "album": t.album ?? "YouTube Music",
            "duration": t.durationSec,
            "source": "youtube"
        ]
        if let artworkUrl = t.artworkUrl { dict["artworkUrl"] = artworkUrl }
        if let artistId = t.artistId { dict["artistId"] = artistId }
        if let albumId = t.albumId { dict["albumId"] = albumId }
        if let lastPosition = t.lastPosition, lastPosition.isFinite, lastPosition >= 0 {
            dict["lastPosition"] = lastPosition
        }
        if let lastUpdatedMs = t.lastUpdatedMs {
            dict["lastUpdatedMs"] = lastUpdatedMs
        }
        return dict
    }

    private static func jsonToTrack(_ obj: [String: Any]) -> Track? {
        guard let rawId = nonEmptyString(obj["id"]) ?? nonEmptyString(obj["videoId"]) else {
            return nil
        }
        let vid = rawId.hasPrefix("youtube:") ? String(rawId.dropFirst(8)) : rawId
        guard !vid.isEmpty else { return nil }
        let fullId = rawId.hasPrefix("youtube:") ? rawId : "youtube:\(vid)"

        let lastPos = asDouble(obj["lastPosition"]).flatMap { ($0.isFinite && $0 >= 0) ? $0 : nil }
        let lastUpd = asInt64(obj["lastUpdatedMs"])

        return Track(
            id: fullId,
            videoId: vid,
            title: nonEmptyString(obj["title"]) ?? "Untitled",
            artist: nonEmptyString(obj["artist"]) ?? "Artist",
            album: nonEmptyString(obj["album"]),
            albumId: nonEmptyString(obj["albumId"]),
            artistId: nonEmptyString(obj["artistId"]),
            durationSec: asDouble(obj["duration"]) ?? 0,
            artworkUrl: nonEmptyString(obj["artworkUrl"]),
            lastPosition: lastPos,
            lastUpdatedMs: lastUpd
        )
    }

    // MARK: - Formatting & Parsing Utilities

    private static func extractErrorMessage(from data: Data, fallback: String) -> String {
        if let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
            if let msg = nonEmptyString(obj["msg"]) { return msg }
            if let desc = nonEmptyString(obj["error_description"]) { return desc }
            if let message = nonEmptyString(obj["message"]) { return message }
            if let err = nonEmptyString(obj["error"]) { return err }
        }
        return fallback
    }

    private static func nonEmptyString(_ raw: Any?) -> String? {
        guard let s = raw as? String else { return nil }
        let trimmed = s.trimmingCharacters(in: .whitespacesAndNewlines)
        return (trimmed.isEmpty || trimmed == "null") ? nil : trimmed
    }

    private static func asInt(_ raw: Any?) -> Int? {
        if let v = raw as? Int { return v }
        if let v = raw as? NSNumber { return v.intValue }
        if let s = raw as? String { return Int(s) }
        return nil
    }

    private static func asInt64(_ raw: Any?) -> Int64? {
        if let v = raw as? Int64 { return v }
        if let v = raw as? Int { return Int64(v) }
        if let v = raw as? NSNumber { return v.int64Value }
        if let s = raw as? String { return Int64(s) }
        return nil
    }

    private static func asDouble(_ raw: Any?) -> Double? {
        if let v = raw as? Double { return v }
        if let v = raw as? NSNumber { return v.doubleValue }
        if let s = raw as? String { return Double(s) }
        return nil
    }

    private static func makeInviteCode() -> String {
        let chars = Array("ABCDEFGHJKLMNPQRSTUVWXYZ23456789")
        var out = "PL-"
        for _ in 0..<6 {
            if let c = chars.randomElement() { out.append(c) }
        }
        return out
    }

    private static func nowMs() -> Int64 {
        Int64(Date().timeIntervalSince1970 * 1000)
    }

    private static func isoNow() -> String {
        let fmt = ISO8601DateFormatter()
        fmt.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return fmt.string(from: Date())
    }

    private static func parseIsoMs(_ iso: String?) -> Int64? {
        guard let iso, !iso.isEmpty else { return nil }
        let fmtFrac = ISO8601DateFormatter()
        fmtFrac.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let d = fmtFrac.date(from: iso) {
            return Int64(d.timeIntervalSince1970 * 1000)
        }
        let fmtPlain = ISO8601DateFormatter()
        fmtPlain.formatOptions = [.withInternetDateTime]
        if let d = fmtPlain.date(from: iso) {
            return Int64(d.timeIntervalSince1970 * 1000)
        }
        return nil
    }

    private static func enc(_ value: String) -> String {
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "+&=?/#;:@$,!")
        return value.addingPercentEncoding(withAllowedCharacters: allowed) ?? value
    }
}
