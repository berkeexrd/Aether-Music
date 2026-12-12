package com.aether.music.mobile

import android.app.Application
import com.aether.music.mobile.audio.AudioCacheManager
import com.aether.music.mobile.audio.ConnectManager
import com.aether.music.mobile.audio.JamManager
import com.aether.music.mobile.audio.PlayerController
import com.aether.music.mobile.data.LocalLibraryStore
import com.aether.music.mobile.data.MusicRepository

class AetherApp : Application() {
    lateinit var libraryStore: LocalLibraryStore
        private set
    lateinit var repository: MusicRepository
        private set
    lateinit var cacheManager: AudioCacheManager
        private set
    lateinit var playerController: PlayerController
        private set
    lateinit var jamManager: JamManager
        private set
    lateinit var connectManager: ConnectManager
        private set

    override fun onCreate() {
        super.onCreate()
        libraryStore = LocalLibraryStore(this)
        repository = MusicRepository(libraryStore)
        cacheManager = AudioCacheManager(
            context = this,
            httpClient = repository.httpClient,
            initialMaxGb = libraryStore.settings.value.cacheMaxGb
        )
        playerController = PlayerController(
            app = this,
            store = libraryStore,
            repo = repository,
            cacheManager = cacheManager
        )
        jamManager = JamManager(
            http = repository.httpClient,
            player = playerController
        )
        connectManager = ConnectManager(
            http = repository.httpClient,
            player = playerController
        )
    }

    override fun onTerminate() {
        cacheManager.release()
        super.onTerminate()
    }
}
