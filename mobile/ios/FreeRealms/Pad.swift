import CoreHaptics
import GameController

/// A game controller: tells the game how it stands, and shakes it. What its buttons do is the game's matter.
final class Pad {
    private weak var shown: GCController?
    private var kind: UInt32 = 1
    private let motor = Motor()
#if targetEnvironment(simulator)
    /// The simulator has no Bluetooth: with this argument the system draws a controller to try the game with.
    private let drawn: GCVirtualController? = {
        guard CommandLine.arguments.contains("--pad") else { return nil }
        let parts = GCVirtualController.Configuration()
        parts.elements = [
            GCInputLeftThumbstick, GCInputRightThumbstick, GCInputButtonA, GCInputButtonB, GCInputButtonX, GCInputButtonY,
            GCInputLeftTrigger, GCInputRightTrigger,
        ]
        return GCVirtualController(configuration: parts)
    }()

    init() { drawn?.connect() }
#endif

    /// Before every frame.
    func tell(_ client: OpaquePointer) {
        // The one used last, when there are two.
        let now = GCController.current ?? GCController.controllers().first { $0.extendedGamepad != nil }
        guard let now, let pad = now.extendedGamepad else {
            shown = nil
            return fr_pad(client, 0, 0, 0, 0, 0, 0, 0, 0)
        }
        if now !== shown { meet(now, pad) }
        // In the order of `Button` in `pad.rs`.
        let buttons: [GCControllerButtonInput?] = [
            pad.buttonA, pad.buttonB, pad.buttonX, pad.buttonY, pad.leftShoulder, pad.rightShoulder, nil, nil,
            pad.dpad.up, pad.dpad.down, pad.dpad.left, pad.dpad.right, pad.buttonMenu, pad.buttonOptions,
            pad.leftThumbstickButton, pad.rightThumbstickButton,
        ]
        var bits: UInt32 = 0
        for (place, button) in buttons.enumerated() where button?.isPressed == true { bits |= 1 << UInt32(place) }
        let (left, right) = (pad.leftThumbstick, pad.rightThumbstick)
        fr_pad(
            client, kind, bits, left.xAxis.value, left.yAxis.value, right.xAxis.value, right.yAxis.value,
            pad.leftTrigger.value, pad.rightTrigger.value)
    }

    private func meet(_ controller: GCController, _ pad: GCExtendedGamepad) {
        shown = controller
        // Nintendo's lower button is called B.
        let lower = pad.buttonA.unmappedLocalizedName ?? ""
        kind = pad is GCDualShockGamepad || pad is GCDualSenseGamepad ? 2 : lower.hasPrefix("B") ? 3 : 1
        // The system keeps the long and the double press of these for itself, and would hold back the short one.
        pad.buttonMenu.preferredSystemGestureState = .disabled
        pad.buttonOptions?.preferredSystemGestureState = .disabled
    }

    /// 0 not at all, 1 strongly, for a moment.
    func shake(_ strength: Float) {
        guard strength > 0, let haptics = shown?.haptics else { return }
        motor.shake(haptics, strength)
    }
}

/// To start it can take a while, so it has its own thread: a hit must not hold up the picture.
private final class Motor: @unchecked Sendable {
    private let queue = DispatchQueue(label: "pad.motor", qos: .userInitiated)
    private var engine: CHHapticEngine?
    private var turning: GCDeviceHaptics?

    func shake(_ haptics: GCDeviceHaptics, _ strength: Float) {
        nonisolated(unsafe) let haptics = haptics
        queue.async { [self] in
            do {
                if engine == nil || turning !== haptics {
                    (engine, turning) = (haptics.createEngine(withLocality: .default), haptics)
                    engine?.isAutoShutdownEnabled = true
                }
                guard let engine else { return }
                try engine.start()
                let how = [
                    CHHapticEventParameter(parameterID: .hapticIntensity, value: strength),
                    CHHapticEventParameter(parameterID: .hapticSharpness, value: 0.4),
                ]
                let event = CHHapticEvent(eventType: .hapticContinuous, parameters: how, relativeTime: 0, duration: 0.15)
                try engine.makePlayer(with: CHHapticPattern(events: [event], parameters: [])).start(atTime: CHHapticTimeImmediate)
            } catch {
                // The game is the same without; the next hit tries a new one.
                engine = nil
            }
        }
    }
}
