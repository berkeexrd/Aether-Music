import SwiftUI
import UIKit

// MARK: - Equalizer Bottom Sheet

struct EqualizerSheet: View {
    let settings: PlayerAudioSettings
    let strings: UiStrings
    let onToggleEnabled: (Bool) -> Void
    let onToggleBassBoost: (Bool) -> Void
    let onSelectPreset: (EqPreset) -> Void
    let onBandChange: (Int, Float) -> Void

    @Environment(\.dismiss) private var dismiss

    private var normalizedBands: [Float] {
        (0..<eqFrequenciesHz.count).map { idx in
            idx < settings.eqBands.count ? settings.eqBands[idx] : 0
        }
    }

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                ScrollView(showsIndicators: false) {
                    VStack(spacing: 18) {
                        // Master EQ Switch Card
                        HStack(spacing: 12) {
                            ZStack {
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .fill(settings.eqEnabled ? AetherTheme.accentGreen.opacity(0.16) : AetherTheme.bgElevated)
                                    .frame(width: 38, height: 38)
                                Image(systemName: "slider.horizontal.3")
                                    .font(.system(size: 16, weight: .bold))
                                    .foregroundStyle(settings.eqEnabled ? AetherTheme.accentGreen : AetherTheme.textMuted)
                            }

                            VStack(alignment: .leading, spacing: 2) {
                                Text(strings.equalizer)
                                    .font(.system(size: 16, weight: .bold))
                                    .foregroundStyle(AetherTheme.textPrimary)
                                Text(settings.eqPreset.label(for: settings.language))
                                    .font(.system(size: 12, weight: .medium))
                                    .foregroundStyle(settings.eqEnabled ? AetherTheme.accentGreen : AetherTheme.textSecondary)
                            }

                            Spacer()

                            Toggle("", isOn: Binding(
                                get: { settings.eqEnabled },
                                set: { onToggleEnabled($0) }
                            ))
                            .labelsHidden()
                            .tint(AetherTheme.accentGreen)
                        }
                        .padding(14)
                        .background(AetherTheme.bgSurface)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16, style: .continuous)
                                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )

                        // Live Cubic Bézier Frequency Response Curve
                        EqFrequencyResponseCurve(
                            bands: normalizedBands,
                            enabled: settings.eqEnabled
                        )

                        // Horizontal Scrollable Preset Chips
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 8) {
                                ForEach(EqPreset.allCases) { preset in
                                    let isSelected = settings.eqPreset == preset
                                    Button {
                                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                                        onSelectPreset(preset)
                                    } label: {
                                        Text(preset.label(for: settings.language))
                                            .font(.system(size: 12.5, weight: isSelected ? .bold : .medium))
                                            .foregroundStyle(isSelected ? Color(hex: 0x071912) : AetherTheme.textPrimary)
                                            .padding(.horizontal, 13)
                                            .padding(.vertical, 8)
                                            .background(isSelected ? AetherTheme.accentGreen : AetherTheme.bgSurface)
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
                            .padding(.vertical, 2)
                        }

                        // 10-Band Vertical Studio Sliders (32 Hz .. 16 kHz)
                        VStack(alignment: .leading, spacing: 10) {
                            HStack {
                                Text("10-BAND GRAPHIC EQ")
                                    .font(.system(size: 11, weight: .bold))
                                    .tracking(1.1)
                                    .foregroundStyle(AetherTheme.textMuted)
                                Spacer()
                                Button {
                                    onSelectPreset(.flat)
                                } label: {
                                    Text("0 dB")
                                        .font(.system(size: 11.5, weight: .semibold, design: .monospaced))
                                        .foregroundStyle(AetherTheme.accentHover)
                                }
                                .buttonStyle(.plain)
                                .disabled(!settings.eqEnabled)
                                .opacity(settings.eqEnabled ? 1 : 0.4)
                            }

                            HStack(spacing: 4) {
                                ForEach(0..<eqFrequenciesHz.count, id: \.self) { idx in
                                    VerticalEqBandSlider(
                                        frequencyHz: eqFrequenciesHz[idx],
                                        gainDb: normalizedBands[idx],
                                        enabled: settings.eqEnabled,
                                        onChange: { newValue in
                                            onBandChange(idx, newValue)
                                        }
                                    )
                                }
                            }
                            .frame(height: 196)
                        }
                        .padding(14)
                        .background(AetherTheme.bgSurface)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16, style: .continuous)
                                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )

                        // Bass Boost Row
                        HStack(spacing: 12) {
                            ZStack {
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .fill(settings.bassBoost ? AetherTheme.accent.opacity(0.20) : AetherTheme.bgElevated)
                                    .frame(width: 38, height: 38)
                                Image(systemName: "waveform.path.ecg")
                                    .font(.system(size: 16, weight: .bold))
                                    .foregroundStyle(settings.bassBoost ? AetherTheme.accentHover : AetherTheme.textMuted)
                            }

                            VStack(alignment: .leading, spacing: 2) {
                                Text(strings.bassBoost)
                                    .font(.system(size: 15, weight: .semibold))
                                    .foregroundStyle(AetherTheme.textPrimary)
                                Text("+4.5 dB Low-Shelf (60 Hz)")
                                    .font(.system(size: 12, weight: .regular))
                                    .foregroundStyle(AetherTheme.textSecondary)
                            }

                            Spacer()

                            Toggle("", isOn: Binding(
                                get: { settings.bassBoost },
                                set: { onToggleBassBoost($0) }
                            ))
                            .labelsHidden()
                            .tint(AetherTheme.accentGreen)
                        }
                        .padding(14)
                        .background(AetherTheme.bgSurface)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16, style: .continuous)
                                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )
                    }
                    .padding(.horizontal, 16)
                    .padding(.top, 8)
                    .padding(.bottom, 28)
                }
            }
            .navigationTitle(strings.equalizer)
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
}

// MARK: - Cubic Bézier Frequency Response Curve

private struct EqFrequencyResponseCurve: View {
    let bands: [Float]
    let enabled: Bool

    var body: some View {
        ZStack(alignment: .leading) {
            Canvas { context, size in
                let padLeft: CGFloat = 34
                let padRight: CGFloat = 14
                let padTop: CGFloat = 16
                let padBottom: CGFloat = 16
                let plotW = max(1, size.width - padLeft - padRight)
                let plotH = max(1, size.height - padTop - padBottom)
                let midY = padTop + plotH / 2.0

                // Subtle horizontal reference gridlines (+12, +6, 0, -6, -12 dB)
                let levels: [CGFloat] = [1.0, 0.5, 0.0, -0.5, -1.0]
                for level in levels {
                    let y = midY - level * (plotH / 2.0)
                    var line = Path()
                    line.move(to: CGPoint(x: padLeft, y: y))
                    line.addLine(to: CGPoint(x: size.width - padRight, y: y))
                    let isZero = level == 0.0
                    context.stroke(
                        line,
                        with: .color(Color.white.opacity(isZero ? 0.20 : 0.06)),
                        style: StrokeStyle(lineWidth: isZero ? 1.0 : 0.75, dash: isZero ? [] : [4, 4])
                    )
                }

                guard bands.count >= 2 else { return }

                let points: [CGPoint] = bands.enumerated().map { idx, db in
                    let t = CGFloat(idx) / CGFloat(bands.count - 1)
                    let x = padLeft + t * plotW
                    let norm = CGFloat(min(max(db, -12), 12)) / 12.0
                    let y = midY - norm * (plotH * 0.46)
                    return CGPoint(x: x, y: y)
                }

                // Catmull-Rom spline converted to smooth Cubic Bézier segments
                let curvePath = smoothBezierPath(through: points)

                // Area fill relative to 0 dB centerline
                var fillPath = curvePath
                if let last = points.last, let first = points.first {
                    fillPath.addLine(to: CGPoint(x: last.x, y: midY))
                    fillPath.addLine(to: CGPoint(x: first.x, y: midY))
                    fillPath.closeSubpath()
                }

                let activeColor = enabled ? AetherTheme.accentGreen : AetherTheme.textMuted
                context.fill(
                    fillPath,
                    with: .linearGradient(
                        Gradient(colors: [
                            activeColor.opacity(enabled ? 0.30 : 0.12),
                            activeColor.opacity(0.02)
                        ]),
                        startPoint: CGPoint(x: 0, y: padTop),
                        endPoint: CGPoint(x: 0, y: size.height - padBottom)
                    )
                )

                // Soft ambient glow behind active curve
                if enabled {
                    context.stroke(
                        curvePath,
                        with: .color(AetherTheme.accentGreen.opacity(0.28)),
                        style: StrokeStyle(lineWidth: 7, lineCap: .round, lineJoin: .round)
                    )
                }

                // Crisp main response stroke
                context.stroke(
                    curvePath,
                    with: .color(activeColor),
                    style: StrokeStyle(lineWidth: 2.5, lineCap: .round, lineJoin: .round)
                )

                // Band anchor nodes
                for pt in points {
                    let dotRect = CGRect(x: pt.x - 3.2, y: pt.y - 3.2, width: 6.4, height: 6.4)
                    context.fill(Path(ellipseIn: dotRect), with: .color(activeColor))
                    let innerRect = CGRect(x: pt.x - 1.4, y: pt.y - 1.4, width: 2.8, height: 2.8)
                    context.fill(Path(ellipseIn: innerRect), with: .color(AetherTheme.bgVoid))
                }
            }

            // Left dB axis labels
            VStack {
                Text("+12")
                Spacer()
                Text("0dB")
                Spacer()
                Text("-12")
            }
            .font(.system(size: 9, weight: .medium, design: .monospaced))
            .foregroundStyle(AetherTheme.textMuted)
            .padding(.leading, 8)
            .padding(.vertical, 12)
        }
        .frame(height: 124)
        .background(AetherTheme.bgVoid)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
        )
    }

    private func smoothBezierPath(through points: [CGPoint]) -> Path {
        var path = Path()
        guard points.count >= 2 else { return path }
        path.move(to: points[0])

        let tension: CGFloat = 1.0 / 6.0
        for i in 0..<(points.count - 1) {
            let p0 = i > 0 ? points[i - 1] : points[i]
            let p1 = points[i]
            let p2 = points[i + 1]
            let p3 = (i + 2 < points.count) ? points[i + 2] : p2

            let cp1 = CGPoint(
                x: p1.x + (p2.x - p0.x) * tension,
                y: p1.y + (p2.y - p0.y) * tension
            )
            let cp2 = CGPoint(
                x: p2.x - (p3.x - p1.x) * tension,
                y: p2.y - (p3.y - p1.y) * tension
            )
            path.addCurve(to: p2, control1: cp1, control2: cp2)
        }
        return path
    }
}

// MARK: - Vertical Band Slider

private struct VerticalEqBandSlider: View {
    let frequencyHz: Float
    let gainDb: Float
    let enabled: Bool
    let onChange: (Float) -> Void

    private var shortFreqLabel: String {
        if frequencyHz >= 1000 {
            let k = Int(frequencyHz / 1000)
            return "\(k)K"
        }
        return "\(Int(frequencyHz))"
    }

    private var dbLabel: String {
        let rounded = Int(gainDb.rounded())
        if rounded > 0 { return "+\(rounded)" }
        return "\(rounded)"
    }

    var body: some View {
        VStack(spacing: 6) {
            Text(dbLabel)
                .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                .foregroundStyle(
                    enabled
                        ? (abs(gainDb) >= 0.5 ? AetherTheme.accentGreen : AetherTheme.textSecondary)
                        : AetherTheme.textMuted
                )
                .frame(height: 14)

            GeometryReader { geo in
                let trackH = max(1, geo.size.height)
                let norm = CGFloat((min(max(gainDb, -12), 12) + 12) / 24.0) // 0 bottom .. 1 top
                let thumbY = (1.0 - norm) * trackH
                let centerY = trackH / 2.0
                let fillTop = min(centerY, thumbY)
                let fillHeight = abs(centerY - thumbY)

                ZStack {
                    // Inactive groove
                    Capsule()
                        .fill(Color.white.opacity(0.10))
                        .frame(width: 4, height: trackH)

                    // Center 0dB tick
                    Rectangle()
                        .fill(Color.white.opacity(0.28))
                        .frame(width: 10, height: 1)
                        .position(x: geo.size.width / 2, y: centerY)

                    // Active fill from 0dB center toward thumb
                    Capsule()
                        .fill(enabled ? AetherTheme.accentGreen : AetherTheme.textMuted.opacity(0.5))
                        .frame(width: 4, height: max(2, fillHeight))
                        .position(x: geo.size.width / 2, y: fillTop + fillHeight / 2)

                    // Thumb knob
                    Circle()
                        .fill(enabled ? Color.white : AetherTheme.textMuted)
                        .frame(width: 14, height: 14)
                        .shadow(color: Color.black.opacity(0.45), radius: 3, y: 1)
                        .overlay(
                            Circle()
                                .strokeBorder(enabled ? AetherTheme.accentGreen : Color.clear, lineWidth: 2)
                        )
                        .position(x: geo.size.width / 2, y: min(max(thumbY, 7), trackH - 7))
                }
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { value in
                            guard enabled else { return }
                            let clampedY = min(max(value.location.y, 0), trackH)
                            let ratio = Float(1.0 - (clampedY / trackH))
                            let rawDb = (ratio * 24.0) - 12.0
                            let snapped = (rawDb * 2.0).rounded() / 2.0
                            onChange(min(max(snapped, -12), 12))
                        }
                )
            }
            .frame(maxWidth: .infinity)
            .opacity(enabled ? 1.0 : 0.45)

            Text(shortFreqLabel)
                .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                .foregroundStyle(AetherTheme.textSecondary)
                .frame(height: 14)
        }
        .frame(maxWidth: .infinity)
    }
}
