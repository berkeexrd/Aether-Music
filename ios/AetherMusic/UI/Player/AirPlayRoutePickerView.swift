import AVKit
import SwiftUI
import UIKit

struct AirPlayRoutePickerView: UIViewRepresentable {
    var tintColor: UIColor = .white
    var activeTintColor: UIColor = UIColor(red: 0.25, green: 0.73, blue: 0.52, alpha: 1.0)
    var prioritizesVideoDevices: Bool = false
    var onBeginPresentingRoutes: (() -> Void)? = nil
    var onEndPresentingRoutes: (() -> Void)? = nil

    func makeCoordinator() -> Coordinator {
        Coordinator(
            onBeginPresentingRoutes: onBeginPresentingRoutes,
            onEndPresentingRoutes: onEndPresentingRoutes
        )
    }

    func makeUIView(context: Context) -> AVRoutePickerView {
        let picker = AVRoutePickerView(frame: .zero)
        picker.tintColor = tintColor
        picker.activeTintColor = activeTintColor
        picker.prioritizesVideoDevices = prioritizesVideoDevices
        picker.backgroundColor = .clear
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIView(_ uiView: AVRoutePickerView, context: Context) {
        uiView.tintColor = tintColor
        uiView.activeTintColor = activeTintColor
        uiView.prioritizesVideoDevices = prioritizesVideoDevices
        context.coordinator.onBeginPresentingRoutes = onBeginPresentingRoutes
        context.coordinator.onEndPresentingRoutes = onEndPresentingRoutes
    }

    final class Coordinator: NSObject, AVRoutePickerViewDelegate {
        var onBeginPresentingRoutes: (() -> Void)?
        var onEndPresentingRoutes: (() -> Void)?

        init(
            onBeginPresentingRoutes: (() -> Void)?,
            onEndPresentingRoutes: (() -> Void)?
        ) {
            self.onBeginPresentingRoutes = onBeginPresentingRoutes
            self.onEndPresentingRoutes = onEndPresentingRoutes
        }

        func routePickerViewWillBeginPresentingRoutes(_ routePickerView: AVRoutePickerView) {
            DispatchQueue.main.async { [weak self] in
                self?.onBeginPresentingRoutes?()
            }
        }

        func routePickerViewDidEndPresentingRoutes(_ routePickerView: AVRoutePickerView) {
            DispatchQueue.main.async { [weak self] in
                self?.onEndPresentingRoutes?()
            }
        }
    }
}
