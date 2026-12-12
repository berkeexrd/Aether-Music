import Foundation

enum AudioCacheError: LocalizedError {
    case invalidURL(String)
    case httpError(Int)
    case emptyPayload
    case fileWriteFailed(String)

    var errorDescription: String? {
        switch self {
        case .invalidURL(let raw):
            return "Invalid stream URL: \(raw)"
        case .httpError(let code):
            return "Stream download failed with HTTP \(code)"
        case .emptyPayload:
            return "Downloaded audio stream was empty"
        case .fileWriteFailed(let reason):
            return "Failed to save cached audio: \(reason)"
        }
    }
}

actor AudioCacheManager {
    static let shared = AudioCacheManager()

    private let fileManager = FileManager.default
    private let cacheDirectory: URL
    private let transientDirectory: URL
    private let session: URLSession
    private var inFlight: [String: Task<URL, Error>] = [:]

    private static let chunkSizeBytes: Int64 = 1_048_576 // 1 MiB
    private static let minimumValidFileSize: Int64 = 1_024

    init() {
        let cachesRoot = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        let baseDir = cachesRoot.appendingPathComponent("AetherAudioCache", isDirectory: true)
        let tempDir = baseDir.appendingPathComponent("_transient", isDirectory: true)
        self.cacheDirectory = baseDir
        self.transientDirectory = tempDir

        let config = URLSessionConfiguration.default
        config.urlCache = nil
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        config.timeoutIntervalForRequest = 30
        config.timeoutIntervalForResource = 300
        config.waitsForConnectivity = false
        self.session = URLSession(configuration: config)

        try? FileManager.default.createDirectory(at: baseDir, withIntermediateDirectories: true)
        try? FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
    }

    // MARK: - Public API

    func cachedFileURL(videoId: String, quality: AudioQuality) -> URL? {
        let url = persistentFileURL(videoId: videoId, quality: quality)
        guard isValidCachedFile(at: url) else {
            return nil
        }
        touchFile(at: url)
        return url
    }

    func downloadAndCache(
        videoId: String,
        quality: AudioQuality,
        stream: ResolvedStream,
        enabled: Bool,
        maxGb: Int
    ) async throws -> URL {
        ensureDirectoriesExist()

        if enabled, let existing = cachedFileURL(videoId: videoId, quality: quality) {
            return existing
        }

        let key = "\(sanitize(videoId))_\(quality.apiValue)_\(enabled ? "p" : "t")"
        if let running = inFlight[key] {
            return try await running.value
        }

        let destinationURL = enabled
            ? persistentFileURL(videoId: videoId, quality: quality)
            : transientFileURL(videoId: videoId, quality: quality)

        if !enabled, isValidCachedFile(at: destinationURL) {
            touchFile(at: destinationURL)
            return destinationURL
        }

        let task = Task<URL, Error> {
            try await self.performDownload(
                stream: stream,
                destinationURL: destinationURL,
                isPersistent: enabled,
                maxGb: maxGb
            )
        }
        inFlight[key] = task

        do {
            let result = try await task.value
            inFlight[key] = nil
            return result
        } catch {
            inFlight[key] = nil
            throw error
        }
    }

    func usedBytes() -> Int64 {
        ensureDirectoriesExist()
        return persistentFiles().reduce(into: Int64(0)) { total, item in
            total += item.size
        }
    }

    func clearCache() {
        for task in inFlight.values {
            task.cancel()
        }
        inFlight.removeAll()

        clearDirectory(cacheDirectory, keepSubdirectories: true)
        clearDirectory(transientDirectory, keepSubdirectories: false)
    }

    func remove(videoId: String, quality: AudioQuality) {
        let persistent = persistentFileURL(videoId: videoId, quality: quality)
        let transient = transientFileURL(videoId: videoId, quality: quality)
        try? fileManager.removeItem(at: persistent)
        try? fileManager.removeItem(at: transient)
    }

    // MARK: - Download Implementation

    private func performDownload(
        stream: ResolvedStream,
        destinationURL: URL,
        isPersistent: Bool,
        maxGb: Int
    ) async throws -> URL {
        guard let url = URL(string: stream.url) else {
            throw AudioCacheError.invalidURL(stream.url)
        }

        let partURL = destinationURL
            .deletingLastPathComponent()
            .appendingPathComponent(".\(UUID().uuidString).part")

        var succeeded = false
        defer {
            if !succeeded {
                try? fileManager.removeItem(at: partURL)
            }
        }

        fileManager.createFile(atPath: partURL.path, contents: nil)

        do {
            try await downloadStreamedWithRangeFallback(
                from: url,
                userAgent: stream.userAgent,
                to: partURL
            )
        } catch {
            if Task.isCancelled { throw error }
            // Reset partial file and attempt clean 1 MiB chunked range fetching from byte 0
            try? fileManager.removeItem(at: partURL)
            fileManager.createFile(atPath: partURL.path, contents: nil)
            try await downloadChunkedRanges(
                from: url,
                userAgent: stream.userAgent,
                to: partURL,
                startOffset: 0,
                knownTotalSize: nil
            )
        }

        try Task.checkCancellation()

        let finalSize = fileSize(at: partURL)
        guard finalSize >= Self.minimumValidFileSize else {
            throw AudioCacheError.emptyPayload
        }

        do {
            if fileManager.fileExists(atPath: destinationURL.path) {
                try fileManager.removeItem(at: destinationURL)
            }
            try fileManager.moveItem(at: partURL, to: destinationURL)
            touchFile(at: destinationURL)
            succeeded = true
        } catch {
            throw AudioCacheError.fileWriteFailed(error.localizedDescription)
        }

        if isPersistent {
            evictPersistentLRU(maxGb: maxGb, protecting: destinationURL)
        } else {
            trimTransientDirectory(maxFiles: 3, protecting: destinationURL)
        }

        return destinationURL
    }

    private func downloadStreamedWithRangeFallback(
        from url: URL,
        userAgent: String,
        to partURL: URL
    ) async throws {
        var request = URLRequest(url: url)
        request.httpMethod = "GET"
        request.setValue(userAgent, forHTTPHeaderField: "User-Agent")
        request.setValue("bytes=0-", forHTTPHeaderField: "Range")
        request.setValue("identity", forHTTPHeaderField: "Accept-Encoding")

        let (tempDownloadedURL, response) = try await session.download(for: request)
        defer { try? fileManager.removeItem(at: tempDownloadedURL) }

        guard let http = response as? HTTPURLResponse else {
            throw AudioCacheError.httpError(0)
        }
        guard (200...299).contains(http.statusCode) else {
            throw AudioCacheError.httpError(http.statusCode)
        }

        try Task.checkCancellation()

        if fileManager.fileExists(atPath: partURL.path) {
            try fileManager.removeItem(at: partURL)
        }
        try fileManager.moveItem(at: tempDownloadedURL, to: partURL)

        let written = fileSize(at: partURL)
        let expectedTotal = parseTotalLength(from: http)

        // If server capped the initial range response (common on throttled endpoints), continue via 1 MiB chunks.
        if let total = expectedTotal, written > 0, written < total {
            try await downloadChunkedRanges(
                from: url,
                userAgent: userAgent,
                to: partURL,
                startOffset: written,
                knownTotalSize: total
            )
        } else if written < Self.minimumValidFileSize {
            throw AudioCacheError.emptyPayload
        }
    }

    private func downloadChunkedRanges(
        from url: URL,
        userAgent: String,
        to partURL: URL,
        startOffset: Int64,
        knownTotalSize: Int64?
    ) async throws {
        let handle = try FileHandle(forWritingTo: partURL)
        defer { try? handle.close() }
        try handle.seek(toOffset: UInt64(max(0, startOffset)))

        var offset = max(0, startOffset)
        var totalSize = knownTotalSize
        var emptyIterations = 0

        while true {
            try Task.checkCancellation()

            if let total = totalSize, offset >= total {
                break
            }

            let endByte: Int64
            if let total = totalSize {
                endByte = min(offset + Self.chunkSizeBytes - 1, total - 1)
            } else {
                endByte = offset + Self.chunkSizeBytes - 1
            }

            var request = URLRequest(url: url)
            request.httpMethod = "GET"
            request.setValue(userAgent, forHTTPHeaderField: "User-Agent")
            request.setValue("bytes=\(offset)-\(endByte)", forHTTPHeaderField: "Range")
            request.setValue("identity", forHTTPHeaderField: "Accept-Encoding")

            let (data, response) = try await session.data(for: request)
            guard let http = response as? HTTPURLResponse else {
                throw AudioCacheError.httpError(0)
            }

            if http.statusCode == 416 {
                // Reached EOF cleanly
                break
            }
            guard (200...299).contains(http.statusCode) else {
                throw AudioCacheError.httpError(http.statusCode)
            }

            if data.isEmpty {
                emptyIterations += 1
                if emptyIterations >= 2 { break }
                continue
            }
            emptyIterations = 0

            if http.statusCode == 200 && offset == 0 {
                // Server ignored Range and returned the complete resource
                try handle.seek(toOffset: 0)
                try handle.truncate(atOffset: 0)
                try handle.write(contentsOf: data)
                try handle.synchronize()
                return
            }

            try handle.write(contentsOf: data)
            offset += Int64(data.count)

            if totalSize == nil {
                totalSize = parseTotalLength(from: http)
            }

            if let total = totalSize, offset >= total {
                break
            }
            if Int64(data.count) < Self.chunkSizeBytes && totalSize == nil {
                break
            }
        }

        try handle.synchronize()
    }

    private func parseTotalLength(from response: HTTPURLResponse) -> Int64? {
        if let contentRange = response.value(forHTTPHeaderField: "Content-Range") {
            // Format: "bytes 0-1048575/5242880"
            if let slashIndex = contentRange.lastIndex(of: "/") {
                let totalPart = contentRange[contentRange.index(after: slashIndex)...]
                    .trimmingCharacters(in: .whitespacesAndNewlines)
                if let total = Int64(totalPart), total > 0 {
                    return total
                }
            }
        }
        if response.statusCode == 200,
           let lengthStr = response.value(forHTTPHeaderField: "Content-Length"),
           let length = Int64(lengthStr),
           length > 0 {
            return length
        }
        return nil
    }

    // MARK: - LRU Eviction & File Utilities

    private struct CachedEntry {
        let url: URL
        let size: Int64
        let modifiedAt: Date
    }

    private func evictPersistentLRU(maxGb: Int, protecting protectedURL: URL) {
        let limitBytes = Int64(max(1, maxGb)) * 1_024 * 1_024 * 1_024
        var entries = persistentFiles()
        var totalBytes = entries.reduce(into: Int64(0)) { $0 += $1.size }
        guard totalBytes > limitBytes else { return }

        // Oldest modification date first
        entries.sort { $0.modifiedAt < $1.modifiedAt }

        for entry in entries {
            guard totalBytes > limitBytes else { break }
            if entry.url.standardizedFileURL == protectedURL.standardizedFileURL {
                continue
            }
            if (try? fileManager.removeItem(at: entry.url)) != nil {
                totalBytes -= entry.size
            }
        }
    }

    private func trimTransientDirectory(maxFiles: Int, protecting protectedURL: URL) {
        var entries = filesInDirectory(transientDirectory)
        guard entries.count > maxFiles else { return }
        entries.sort { $0.modifiedAt < $1.modifiedAt }

        var remaining = entries.count
        for entry in entries {
            guard remaining > maxFiles else { break }
            if entry.url.standardizedFileURL == protectedURL.standardizedFileURL {
                continue
            }
            if (try? fileManager.removeItem(at: entry.url)) != nil {
                remaining -= 1
            }
        }
    }

    private func persistentFiles() -> [CachedEntry] {
        filesInDirectory(cacheDirectory)
    }

    private func filesInDirectory(_ dir: URL) -> [CachedEntry] {
        let keys: Set<URLResourceKey> = [
            .isRegularFileKey,
            .fileSizeKey,
            .contentModificationDateKey
        ]
        guard let urls = try? fileManager.contentsOfDirectory(
            at: dir,
            includingPropertiesForKeys: Array(keys),
            options: [.skipsHiddenFiles]
        ) else {
            return []
        }

        var entries: [CachedEntry] = []
        for url in urls {
            guard url.pathExtension.lowercased() == "m4a" else { continue }
            guard let values = try? url.resourceValues(forKeys: keys),
                  values.isRegularFile == true else {
                continue
            }
            let size = Int64(values.fileSize ?? 0)
            let modified = values.contentModificationDate ?? .distantPast
            entries.append(CachedEntry(url: url, size: size, modifiedAt: modified))
        }
        return entries
    }

    private func clearDirectory(_ dir: URL, keepSubdirectories: Bool) {
        guard let urls = try? fileManager.contentsOfDirectory(
            at: dir,
            includingPropertiesForKeys: [.isDirectoryKey],
            options: []
        ) else {
            return
        }
        for url in urls {
            if keepSubdirectories,
               let isDir = try? url.resourceValues(forKeys: [.isDirectoryKey]).isDirectory,
               isDir == true {
                continue
            }
            try? fileManager.removeItem(at: url)
        }
    }

    private func persistentFileURL(videoId: String, quality: AudioQuality) -> URL {
        cacheDirectory.appendingPathComponent("\(sanitize(videoId))_\(quality.apiValue).m4a")
    }

    private func transientFileURL(videoId: String, quality: AudioQuality) -> URL {
        transientDirectory.appendingPathComponent("\(sanitize(videoId))_\(quality.apiValue).m4a")
    }

    private func sanitize(_ raw: String) -> String {
        let allowed = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: "-_"))
        let cleaned = raw.unicodeScalars.map { allowed.contains($0) ? Character($0) : "_" }
        let str = String(cleaned)
        return str.isEmpty ? "track" : str
    }

    private func isValidCachedFile(at url: URL) -> Bool {
        fileManager.fileExists(atPath: url.path) && fileSize(at: url) >= Self.minimumValidFileSize
    }

    private func fileSize(at url: URL) -> Int64 {
        let attrs = try? fileManager.attributesOfItem(atPath: url.path)
        return (attrs?[.size] as? NSNumber)?.int64Value ?? 0
    }

    private func touchFile(at url: URL) {
        try? fileManager.setAttributes([.modificationDate: Date()], ofItemAtPath: url.path)
    }

    private func ensureDirectoriesExist() {
        if !fileManager.fileExists(atPath: cacheDirectory.path) {
            try? fileManager.createDirectory(at: cacheDirectory, withIntermediateDirectories: true)
        }
        if !fileManager.fileExists(atPath: transientDirectory.path) {
            try? fileManager.createDirectory(at: transientDirectory, withIntermediateDirectories: true)
        }
    }
}
