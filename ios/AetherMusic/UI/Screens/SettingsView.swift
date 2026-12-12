import SwiftUI

struct SettingsView: View {
    let settings: PlayerAudioSettings
    let usedCacheBytes: Int64
    let strings: UiStrings

    let onUpdateSettings: (PlayerAudioSettings) -> Void
    let onOpenEqualizer: () -> Void
    let onClearCache: () -> Void

    @State private var showClearCacheConfirm = false

    private var isTurkish: Bool {
        settings.language == .tr
    }

    private var maxCacheBytes: Double {
        Double(max(1, settings.cacheMaxGb)) * 1_073_741_824.0
    }

    private var cacheFillRatio: Double {
        min(max(Double(usedCacheBytes) / maxCacheBytes, 0), 1)
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: AetherTheme.xl) {
                    audioQualitySection
                    playbackAndMixingSection
                    equalizerSection
                    audioCacheSection
                    languageSection
                }
                .padding(.horizontal, AetherTheme.lg)
                .padding(.top, AetherTheme.md)
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
        }
        .navigationTitle(strings.settings)
        .navigationBarTitleDisplayMode(.large)
        .confirmationDialog(strings.clearCache, isPresented: $showClearCacheConfirm, titleVisibility: .visible) {
            Button(strings.clearCache, role: .destructive, action: onClearCache)
            Button(strings.cancel, role: .cancel) {}
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - 1. Audio Quality Picker

    private var audioQualitySection: some View {
        settingsCard(title: strings.audioQuality, icon: "hifispeaker.2.fill") {
            VStack(spacing: AetherTheme.sm) {
                ForEach(AudioQuality.allCases) { quality in
                    let isSelected = settings.audioQuality == quality
                    Button {
                        var updated = settings
                        updated.audioQuality = quality
                        onUpdateSettings(updated)
                    } label: {
                        HStack(spacing: AetherTheme.md) {
                            Text(quality.label(for: settings.language))
                                .font(.system(size: 14.5, weight: isSelected ? .bold : .medium))
                                .foregroundStyle(AetherTheme.textPrimary)

                            Spacer()

                            if isSelected {
                                Image(systemName: "checkmark.circle.fill")
                                    .font(.system(size: 18))
                                    .foregroundStyle(AetherTheme.accentGreen)
                            } else {
                                Circle()
                                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1.5)
                                    .frame(width: 18, height: 18)
                            }
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 12)
                        .background(isSelected ? AetherTheme.accent.opacity(0.16) : AetherTheme.bgElevated)
                        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                .strokeBorder(
                                    isSelected ? AetherTheme.accent.opacity(0.6) : AetherTheme.borderSubtle,
                                    lineWidth: 1
                                )
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    // MARK: - 2. Crossfade, Automix, Autoplay, Video Canvas

    private var playbackAndMixingSection: some View {
        settingsCard(
            title: isTurkish ? "Oynatma & Geçiş" : "Playback & Mixing",
            icon: "slider.horizontal.3"
        ) {
            VStack(spacing: AetherTheme.lg) {
                // Crossfade Slider (0..12s)
                VStack(alignment: .leading, spacing: AetherTheme.sm) {
                    HStack {
                        Text(strings.crossfade)
                            .font(.system(size: 14.5, weight: .semibold))
                            .foregroundStyle(AetherTheme.textPrimary)
                        Spacer()
                        Text(
                            settings.crossfadeSeconds == 0
                                ? (isTurkish ? "Kapalı" : "Off")
                                : "\(settings.crossfadeSeconds)s"
                        )
                        .font(.system(size: 13.5, weight: .bold, design: .monospaced))
                        .foregroundStyle(AetherTheme.accentGreen)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3)
                        .background(AetherTheme.accentGreen.opacity(0.14))
                        .clipShape(Capsule())
                    }

                    Slider(
                        value: Binding(
                            get: { Double(settings.crossfadeSeconds) },
                            set: { newVal in
                                var updated = settings
                                updated.crossfadeSeconds = max(0, min(12, Int(newVal.rounded())))
                                onUpdateSettings(updated)
                            }
                        ),
                        in: 0...12,
                        step: 1
                    )
                    .tint(AetherTheme.accentGreen)
                }

                Divider().background(AetherTheme.borderSubtle)

                // Automix Toggle
                settingsToggleRow(
                    title: strings.automix,
                    subtitle: isTurkish
                        ? "Şarkılar arasında akıllı yumuşak geçiş uygular"
                        : "Smoothly blends compatible tracks together",
                    isOn: Binding(
                        get: { settings.automix },
                        set: { value in
                            var updated = settings
                            updated.automix = value
                            onUpdateSettings(updated)
                        }
                    )
                )

                Divider().background(AetherTheme.borderSubtle)

                // Autoplay Toggle
                settingsToggleRow(
                    title: strings.autoplay,
                    subtitle: isTurkish
                        ? "Sıra bitince benzer şarkılarla devam eder"
                        : "Keep playing similar songs when queue ends",
                    isOn: Binding(
                        get: { settings.autoplay },
                        set: { value in
                            var updated = settings
                            updated.autoplay = value
                            onUpdateSettings(updated)
                        }
                    )
                )

                Divider().background(AetherTheme.borderSubtle)

                // Normalize Volume Toggle
                settingsToggleRow(
                    title: isTurkish ? "Ses Seviyesi Dengeleme" : "Volume Normalization",
                    subtitle: isTurkish
                        ? "Tüm şarkılarda dengeli ses düzeyi sağlar"
                        : "Keep loudness consistent across tracks",
                    isOn: Binding(
                        get: { settings.normalizeVolume },
                        set: { value in
                            var updated = settings
                            updated.normalizeVolume = value
                            onUpdateSettings(updated)
                        }
                    )
                )

                Divider().background(AetherTheme.borderSubtle)

                // Show Video Canvas Toggle
                settingsToggleRow(
                    title: strings.showVideoCanvas,
                    subtitle: isTurkish
                        ? "Tam ekran oynatıcıda döngülü video arka planı gösterir"
                        : "Display looping visual canvas in Now Playing",
                    isOn: Binding(
                        get: { settings.canvasEnabled },
                        set: { value in
                            var updated = settings
                            updated.canvasEnabled = value
                            onUpdateSettings(updated)
                        }
                    )
                )
            }
        }
    }

    // MARK: - 3. Equalizer Shortcut

    private var equalizerSection: some View {
        Button(action: onOpenEqualizer) {
            HStack(spacing: AetherTheme.md) {
                ZStack {
                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                        .fill(AetherTheme.accent.opacity(0.18))
                    Image(systemName: "waveform.path.ecg")
                        .font(.system(size: 19, weight: .bold))
                        .foregroundStyle(AetherTheme.accentHover)
                }
                .frame(width: 44, height: 44)

                VStack(alignment: .leading, spacing: 3) {
                    Text(isTurkish ? "10-Band Ekolayzır" : "10-Band Equalizer")
                        .font(.system(size: 15.5, weight: .bold))
                        .foregroundStyle(AetherTheme.textPrimary)

                    Text(
                        settings.eqEnabled
                            ? settings.eqPreset.label(for: settings.language)
                            : (isTurkish ? "Kapalı • Dokun ve özelleştir" : "Off • Tap to customize")
                    )
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(settings.eqEnabled ? AetherTheme.accentGreen : AetherTheme.textSecondary)
                }

                Spacer()

                Image(systemName: "chevron.right")
                    .font(.system(size: 13.5, weight: .semibold))
                    .foregroundStyle(AetherTheme.textMuted)
            }
            .padding(AetherTheme.lg)
            .background(AetherTheme.bgSurface)
            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
    }

    // MARK: - 4. Audio Cache Section

    private var audioCacheSection: some View {
        settingsCard(title: strings.cacheTitle, icon: "internaldrive.fill") {
            VStack(alignment: .leading, spacing: AetherTheme.md) {
                settingsToggleRow(
                    title: isTurkish ? "Ses Önbelleğini Etkinleştir" : "Enable Audio Cache",
                    subtitle: isTurkish
                        ? "Tekrar dinlenen şarkıları anında açar"
                        : "Instantly plays recently streamed songs",
                    isOn: Binding(
                        get: { settings.cacheEnabled },
                        set: { value in
                            var updated = settings
                            updated.cacheEnabled = value
                            onUpdateSettings(updated)
                        }
                    )
                )

                Divider().background(AetherTheme.borderSubtle)

                // Usage Bar & Label
                VStack(alignment: .leading, spacing: AetherTheme.sm) {
                    HStack {
                        Text(isTurkish ? "Kullanılan Alan" : "Storage Used")
                            .font(.system(size: 13.5, weight: .medium))
                            .foregroundStyle(AetherTheme.textSecondary)
                        Spacer()
                        Text("\(formatByteCount(usedCacheBytes)) / \(settings.cacheMaxGb) GB")
                            .font(.system(size: 13.5, weight: .bold, design: .monospaced))
                            .foregroundStyle(AetherTheme.accentHover)
                    }

                    GeometryReader { proxy in
                        ZStack(alignment: .leading) {
                            Capsule()
                                .fill(AetherTheme.bgVoid)
                            Capsule()
                                .fill(
                                    LinearGradient(
                                        colors: [AetherTheme.accent, AetherTheme.accentGreen],
                                        startPoint: .leading,
                                        endPoint: .trailing
                                    )
                                )
                                .frame(width: max(6, proxy.size.width * cacheFillRatio))
                        }
                    }
                    .frame(height: 8)
                }

                // Max Cache GB Stepper
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(isTurkish ? "Maksimum Önbellek" : "Max Cache Limit")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(AetherTheme.textPrimary)
                        Text("\(settings.cacheMaxGb) GB")
                            .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                            .foregroundStyle(AetherTheme.accentGreen)
                    }

                    Spacer()

                    Stepper(
                        "",
                        value: Binding(
                            get: { settings.cacheMaxGb },
                            set: { newVal in
                                var updated = settings
                                updated.cacheMaxGb = max(1, min(15, newVal))
                                onUpdateSettings(updated)
                            }
                        ),
                        in: 1...15
                    )
                    .labelsHidden()
                    .disabled(!settings.cacheEnabled)
                }

                Button {
                    showClearCacheConfirm = true
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "trash")
                            .font(.system(size: 14, weight: .semibold))
                        Text(strings.clearCache)
                            .font(.system(size: 14, weight: .bold))
                    }
                    .foregroundStyle(AetherTheme.danger)
                    .frame(maxWidth: .infinity)
                    .frame(height: 42)
                    .background(AetherTheme.danger.opacity(0.12))
                    .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                            .strokeBorder(AetherTheme.danger.opacity(0.28), lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)
            }
        }
    }

    // MARK: - 5. Language Switcher

    private var languageSection: some View {
        settingsCard(title: strings.language, icon: "globe") {
            HStack(spacing: AetherTheme.sm) {
                ForEach(AppLanguage.allCases) { lang in
                    let isSelected = settings.language == lang
                    Button {
                        var updated = settings
                        updated.language = lang
                        onUpdateSettings(updated)
                    } label: {
                        Text(lang.displayName)
                            .font(.system(size: 14.5, weight: .bold))
                            .foregroundStyle(isSelected ? .black : AetherTheme.textPrimary)
                            .frame(maxWidth: .infinity)
                            .frame(height: 42)
                            .background(isSelected ? AetherTheme.accentGreen : AetherTheme.bgElevated)
                            .clipShape(Capsule())
                            .overlay(
                                Capsule()
                                    .strokeBorder(
                                        isSelected ? Color.clear : AetherTheme.borderSubtle,
                                        lineWidth: 1
                                    )
                            )
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    // MARK: - Card & Row Helpers

    private func settingsCard<Content: View>(
        title: String,
        icon: String,
        @ViewBuilder content: () -> Content
    ) -> some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            HStack(spacing: AetherTheme.sm) {
                Image(systemName: icon)
                    .font(.system(size: 14, weight: .bold))
                    .foregroundStyle(AetherTheme.accentHover)
                Text(title)
                    .font(.system(size: 15, weight: .bold, design: .rounded))
                    .foregroundStyle(AetherTheme.textPrimary)
            }

            content()
        }
        .padding(AetherTheme.lg)
        .background(AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
        )
    }

    private func settingsToggleRow(
        title: String,
        subtitle: String?,
        isOn: Binding<Bool>
    ) -> some View {
        Toggle(isOn: isOn) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.system(size: 14.5, weight: .semibold))
                    .foregroundStyle(AetherTheme.textPrimary)
                if let subtitle, !subtitle.isEmpty {
                    Text(subtitle)
                        .font(.system(size: 12))
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
        }
        .tint(AetherTheme.accentGreen)
    }
}
