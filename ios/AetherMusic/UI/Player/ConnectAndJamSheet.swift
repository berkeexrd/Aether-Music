import AVFoundation
import SwiftUI
import UIKit

// MARK: - Connect & Jam Sheet

struct ConnectAndJamSheet: View {
    let strings: UiStrings
    let connectDevices: [ConnectDeviceInfo]
    let hasActiveTrack: Bool
    let jamRoom: JamRoom?
    let jamStatus: JamStatus
    let jamError: String?
    let onRefreshDevices: () -> Void
    let onRemoteTogglePlay: (ConnectDeviceInfo) -> Void
    let onRemoteNext: (ConnectDeviceInfo) -> Void
    let onTakeoverDevice: (ConnectDeviceInfo) -> Void
    let onTransferToDevice: (ConnectDeviceInfo) -> Void
    let onCreateJam: () -> Void
    let onJoinJam: (String) -> Void
    let onLeaveJam: () -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var jamCodeInput: String = ""
    @State private var copiedCode: Bool = false
    @State private var currentRouteName: String = ""
    @State private var currentRouteSymbol: String = "iphone"

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                ScrollView(showsIndicators: false) {
                    VStack(alignment: .leading, spacing: 20) {
                        // Section 1: Native iOS AirPlay / Bluetooth Audio Output
                        airPlaySection

                        // Section 2: Aether Connect Cloud Devices
                        cloudDevicesSection

                        // Section 3: Listen Together (Jam)
                        jamSection
                    }
                    .padding(.horizontal, 16)
                    .padding(.top, 10)
                    .padding(.bottom, 32)
                }
            }
            .navigationTitle(strings.devicesAndJam)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        refreshCurrentAudioRoute()
                        onRefreshDevices()
                    } label: {
                        Image(systemName: "arrow.clockwise")
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(AetherTheme.textPrimary)
                    }
                }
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
        .onAppear {
            refreshCurrentAudioRoute()
        }
    }

    // MARK: - Section 1: AirPlay / Bluetooth Output

    private var airPlaySection: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(strings.airplayOutput)
                .font(.system(size: 12, weight: .bold))
                .foregroundStyle(AetherTheme.textSecondary)
                .textCase(.uppercase)
                .tracking(0.6)

            HStack(spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .fill(AetherTheme.accentGreen.opacity(0.16))
                        .frame(width: 44, height: 44)
                    Image(systemName: currentRouteSymbol)
                        .font(.system(size: 19, weight: .semibold))
                        .foregroundStyle(AetherTheme.accentGreen)
                }

                VStack(alignment: .leading, spacing: 3) {
                    Text(currentRouteName.isEmpty ? AetherConfig.deviceDisplayName : currentRouteName)
                        .font(.system(size: 15, weight: .bold))
                        .foregroundStyle(AetherTheme.textPrimary)
                        .lineLimit(1)
                    Text("AirPlay • Bluetooth • Hoparlör")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(AetherTheme.textSecondary)
                        .lineLimit(1)
                }

                Spacer()

                ZStack {
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(AetherTheme.bgElevated)
                        .frame(width: 40, height: 40)
                    AirPlayRoutePickerView(
                        tintColor: .white,
                        activeTintColor: UIColor(red: 0.25, green: 0.73, blue: 0.52, alpha: 1.0),
                        prioritizesVideoDevices: false,
                        onEndPresentingRoutes: {
                            refreshCurrentAudioRoute()
                        }
                    )
                    .frame(width: 36, height: 36)
                }
            }
            .padding(14)
            .background(AetherTheme.bgSurface)
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
            )
        }
    }

    // MARK: - Section 2: Aether Connect Cloud Devices

    private var cloudDevicesSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text(strings.cloudDevices)
                    .font(.system(size: 12, weight: .bold))
                    .foregroundStyle(AetherTheme.textSecondary)
                    .textCase(.uppercase)
                    .tracking(0.6)
                Spacer()
                Button {
                    onRefreshDevices()
                } label: {
                    Image(systemName: "arrow.triangle.2.circlepath")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(AetherTheme.accentGreen)
                }
                .buttonStyle(.plain)
            }

            if connectDevices.isEmpty {
                HStack(spacing: 10) {
                    Image(systemName: "desktopcomputer.trianglebadge.exclamationmark")
                        .font(.system(size: 18))
                        .foregroundStyle(AetherTheme.textMuted)
                    Text(strings.noOtherDevices)
                        .font(.system(size: 13.5, weight: .medium))
                        .foregroundStyle(AetherTheme.textSecondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(16)
                .background(AetherTheme.bgSurface)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                )
            } else {
                VStack(spacing: 10) {
                    ForEach(connectDevices) { device in
                        connectDeviceCard(device)
                    }
                }
            }
        }
    }

    private func connectDeviceCard(_ device: ConnectDeviceInfo) -> some View {
        let isRemoteActive = device.playing || device.track != nil
        return VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                ZStack {
                    RoundedRectangle(cornerRadius: 11, style: .continuous)
                        .fill(device.playing ? AetherTheme.accentGreen.opacity(0.18) : AetherTheme.bgElevated)
                        .frame(width: 42, height: 42)
                    Image(systemName: iconName(for: device.kind))
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(device.playing ? AetherTheme.accentGreen : AetherTheme.accentHover)
                }

                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(device.name)
                            .font(.system(size: 15, weight: .bold))
                            .foregroundStyle(device.playing ? AetherTheme.accentGreen : AetherTheme.textPrimary)
                            .lineLimit(1)

                        if device.playing {
                            Text("• Çalıyor")
                                .font(.system(size: 11, weight: .bold))
                                .foregroundStyle(AetherTheme.accentGreen)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 2)
                                .background(AetherTheme.accentGreen.opacity(0.16))
                                .clipShape(Capsule())
                        }
                    }

                    if let track = device.track {
                        Text("\(track.title) • \(track.artist)")
                            .font(.system(size: 12.5, weight: .medium))
                            .foregroundStyle(AetherTheme.textSecondary)
                            .lineLimit(1)
                    } else {
                        Text(device.kind.capitalized)
                            .font(.system(size: 12, weight: .regular))
                            .foregroundStyle(AetherTheme.textMuted)
                            .lineLimit(1)
                    }
                }

                Spacer(minLength: 4)

                if device.playing {
                    AnimatedEqBars(color: AetherTheme.accentGreen, isPlaying: true)
                }
            }

            HStack(spacing: 8) {
                if isRemoteActive {
                    Button {
                        onRemoteTogglePlay(device)
                    } label: {
                        Image(systemName: device.playing ? "pause.fill" : "play.fill")
                            .font(.system(size: 13.5, weight: .bold))
                            .foregroundStyle(.white)
                            .frame(width: 34, height: 34)
                            .background(Color.white.opacity(0.10))
                            .clipShape(Circle())
                    }
                    .buttonStyle(.plain)

                    Button {
                        onRemoteNext(device)
                    } label: {
                        Image(systemName: "forward.end.fill")
                            .font(.system(size: 12.5, weight: .bold))
                            .foregroundStyle(.white)
                            .frame(width: 34, height: 34)
                            .background(Color.white.opacity(0.10))
                            .clipShape(Circle())
                    }
                    .buttonStyle(.plain)

                    Button {
                        onTakeoverDevice(device)
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: "iphone.and.arrow.forward")
                                .font(.system(size: 12, weight: .bold))
                            Text(strings.playHere)
                                .font(.system(size: 12.5, weight: .bold))
                        }
                        .foregroundStyle(Color(hex: 0x071912))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(AetherTheme.accentGreen)
                        .clipShape(Capsule())
                    }
                    .buttonStyle(.plain)
                }

                Spacer()

                if hasActiveTrack {
                    Button {
                        onTransferToDevice(device)
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: "paperplane.fill")
                                .font(.system(size: 11.5, weight: .bold))
                            Text(strings.transferTo)
                                .font(.system(size: 12.5, weight: .semibold))
                        }
                        .foregroundStyle(AetherTheme.textPrimary)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(AetherTheme.bgElevated)
                        .clipShape(Capsule())
                        .overlay(
                            Capsule()
                                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(14)
        .background(device.playing ? Color(hex: 0x14241D) : AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(
                    device.playing ? AetherTheme.accentGreen.opacity(0.45) : AetherTheme.borderSubtle,
                    lineWidth: 1
                )
        )
    }

    // MARK: - Section 3: Listen Together (Jam)

    private var jamSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Image(systemName: "person.2.wave.2.fill")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(AetherTheme.accentHover)
                Text(strings.listenTogether)
                    .font(.system(size: 15, weight: .bold))
                    .foregroundStyle(AetherTheme.textPrimary)
                Spacer()
                if jamStatus == .connecting {
                    ProgressView()
                        .tint(AetherTheme.accentHover)
                        .scaleEffect(0.8)
                }
            }

            if let room = jamRoom {
                activeJamRoomCard(room)
            } else {
                VStack(spacing: 12) {
                    Button {
                        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                        onCreateJam()
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: "plus.circle.fill")
                                .font(.system(size: 16, weight: .bold))
                            Text(strings.createRoom)
                                .font(.system(size: 14.5, weight: .bold))
                        }
                        .foregroundStyle(.white)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 13)
                        .background(AetherTheme.accent)
                        .clipShape(RoundedRectangle(cornerRadius: 13, style: .continuous))
                    }
                    .buttonStyle(.plain)
                    .disabled(jamStatus == .connecting)

                    HStack(spacing: 8) {
                        TextField(strings.inviteCodePlaceholder, text: $jamCodeInput)
                            .textInputAutocapitalization(.characters)
                            .autocorrectionDisabled()
                            .font(.system(size: 14, weight: .semibold, design: .monospaced))
                            .foregroundStyle(AetherTheme.textPrimary)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 11)
                            .background(AetherTheme.bgElevated)
                            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                            )
                            .onChange(of: jamCodeInput) { _, newValue in
                                let filtered = newValue
                                    .uppercased()
                                    .filter { $0.isLetter || $0.isNumber }
                                let capped = String(filtered.prefix(6))
                                if capped != newValue {
                                    jamCodeInput = capped
                                }
                            }

                        Button {
                            let clean = jamCodeInput.trimmingCharacters(in: .whitespacesAndNewlines)
                            guard !clean.isEmpty else { return }
                            onJoinJam(clean)
                        } label: {
                            Text(strings.joinRoom)
                                .font(.system(size: 13.5, weight: .bold))
                                .foregroundStyle(.white)
                                .padding(.horizontal, 16)
                                .padding(.vertical, 11)
                                .background(
                                    jamCodeInput.count >= 4 ? AetherTheme.accentGreen : AetherTheme.bgElevated
                                )
                                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                        }
                        .buttonStyle(.plain)
                        .disabled(jamCodeInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || jamStatus == .connecting)
                    }
                }
                .padding(14)
                .background(AetherTheme.bgSurface)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                )
            }

            if let jamError, !jamError.isEmpty {
                HStack(spacing: 8) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .font(.system(size: 13))
                        .foregroundStyle(AetherTheme.danger)
                    Text(jamError)
                        .font(.system(size: 12.5, weight: .medium))
                        .foregroundStyle(AetherTheme.danger)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(AetherTheme.danger.opacity(0.12))
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            }
        }
    }

    private func activeJamRoomCard(_ room: JamRoom) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .center) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(strings.roomCode.uppercased())
                        .font(.system(size: 10.5, weight: .bold))
                        .tracking(1.1)
                        .foregroundStyle(AetherTheme.textMuted)
                    Text(room.code)
                        .font(.system(size: 24, weight: .heavy, design: .monospaced))
                        .foregroundStyle(AetherTheme.accentGreen)
                }

                Spacer()

                HStack(spacing: 8) {
                    Button {
                        UIPasteboard.general.string = room.code
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        withAnimation(.easeInOut(duration: 0.2)) {
                            copiedCode = true
                        }
                        DispatchQueue.main.asyncAfter(deadline: .now() + 1.8) {
                            withAnimation(.easeInOut(duration: 0.2)) {
                                copiedCode = false
                            }
                        }
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: copiedCode ? "checkmark" : "doc.on.doc")
                                .font(.system(size: 12, weight: .bold))
                            Text(copiedCode ? "✓" : strings.copyCode)
                                .font(.system(size: 12, weight: .bold))
                        }
                        .foregroundStyle(.white)
                        .padding(.horizontal, 11)
                        .padding(.vertical, 8)
                        .background(AetherTheme.bgElevated)
                        .clipShape(Capsule())
                    }
                    .buttonStyle(.plain)

                    Button {
                        onLeaveJam()
                    } label: {
                        Text(strings.leaveRoom)
                            .font(.system(size: 12, weight: .bold))
                            .foregroundStyle(AetherTheme.danger)
                            .padding(.horizontal, 11)
                            .padding(.vertical, 8)
                            .background(AetherTheme.danger.opacity(0.14))
                            .clipShape(Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }

            if !room.members.isEmpty {
                Divider().background(AetherTheme.borderSubtle)

                VStack(alignment: .leading, spacing: 8) {
                    ForEach(room.members) { member in
                        HStack(spacing: 10) {
                            ZStack {
                                Circle()
                                    .fill(member.isHost ? AetherTheme.accent.opacity(0.24) : AetherTheme.bgElevated)
                                    .frame(width: 30, height: 30)
                                Text(String(member.name.prefix(1)).uppercased())
                                    .font(.system(size: 12.5, weight: .bold))
                                    .foregroundStyle(member.isHost ? AetherTheme.accentHover : AetherTheme.textPrimary)
                            }
                            Text(member.name)
                                .font(.system(size: 13.5, weight: .semibold))
                                .foregroundStyle(AetherTheme.textPrimary)
                            if member.isHost {
                                Text("HOST")
                                    .font(.system(size: 9.5, weight: .heavy))
                                    .foregroundStyle(AetherTheme.accentGreen)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(AetherTheme.accentGreen.opacity(0.15))
                                    .clipShape(Capsule())
                            }
                            Spacer()
                            Circle()
                                .fill(AetherTheme.accentGreen)
                                .frame(width: 7, height: 7)
                        }
                    }
                }
            }
        }
        .padding(14)
        .background(AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(AetherTheme.accent.opacity(0.35), lineWidth: 1)
        )
    }

    // MARK: - Helpers

    private func iconName(for kind: String) -> String {
        let lower = kind.lowercased()
        if lower.contains("desktop") || lower.contains("pc") || lower.contains("mac") || lower.contains("laptop") || lower.contains("web") {
            return "laptopcomputer"
        }
        if lower.contains("phone") || lower.contains("ios") || lower.contains("android") || lower.contains("mobile") {
            return "iphone"
        }
        return "hifispeaker.fill"
    }

    private func refreshCurrentAudioRoute() {
        let outputs = AVAudioSession.sharedInstance().currentRoute.outputs
        guard let first = outputs.first else {
            currentRouteName = AetherConfig.deviceDisplayName
            currentRouteSymbol = "iphone"
            return
        }
        currentRouteName = first.portName
        switch first.portType {
        case .bluetoothA2DP, .bluetoothHFP, .bluetoothLE:
            currentRouteSymbol = "airpodspro"
        case .airPlay:
            currentRouteSymbol = "airplayaudio"
        case .headphones, .headsetMic:
            currentRouteSymbol = "headphones"
        case .carAudio:
            currentRouteSymbol = "car.fill"
        case .builtInSpeaker:
            currentRouteSymbol = "speaker.wave.2.fill"
        default:
            currentRouteSymbol = "iphone"
        }
    }
}
