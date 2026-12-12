import SwiftUI

@main
struct AetherMusicApp: App {
    @StateObject private var viewModel = AppViewModel()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(viewModel)
                .onChange(of: scenePhase) { _, newPhase in
                    if newPhase == .background {
                        if let current = viewModel.audio.currentTrack, let idx = viewModel.audio.currentIndex {
                            let state = SavedPlaybackState(
                                queue: Array(viewModel.audio.queue.prefix(40)),
                                currentIndex: min(idx, max(0, min(viewModel.audio.queue.count, 40) - 1)),
                                positionSec: viewModel.audio.progressSec,
                                updatedAtMs: Int64(Date().timeIntervalSince1970 * 1000)
                            )
                            viewModel.store.savePlaybackState(state)
                            Task {
                                await viewModel.repo.recordRecentSynced(current, positionSec: viewModel.audio.progressSec)
                            }
                        }
                    } else if newPhase == .active {
                        viewModel.connect.updatePresence()
                    }
                }
        }
    }
}
