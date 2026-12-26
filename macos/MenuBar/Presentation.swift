import AppKit

enum State: String, Decodable, CaseIterable {
    case disconnected = "Disconnected", connecting = "Connecting", connected = "Connected"
    case disconnecting = "Disconnecting", error = "Error", unavailable = "Runtime unavailable"

    var label: String { self == .error ? "Failed" : rawValue }
    var heading: String { "Moth · " + label }

    var icon: NSImage {
        let logoOnly = self == .connected || self == .disconnected
        let size = NSSize(width: logoOnly ? 18 : 26, height: 18)
        let image = NSImage(size: size, flipped: false) { bounds in
            (self == .connected ? NSColor.systemGreen : NSColor.black).set()
            let centerX: CGFloat = logoOnly ? bounds.midX : 8
            for sign in [-1.0, 1.0] {
                func point(_ x: CGFloat, _ y: CGFloat) -> NSPoint {
                    NSPoint(x: centerX + sign * x, y: y)
                }
                let wing = NSBezierPath()
                wing.move(to: point(0, 10))
                wing.curve(to: point(7.5, 14), controlPoint1: point(3, 12), controlPoint2: point(5, 15))
                wing.curve(to: point(5, 6), controlPoint1: point(8, 10), controlPoint2: point(7, 7))
                wing.curve(to: point(1, 3), controlPoint1: point(6, 3), controlPoint2: point(4, 2))
                wing.close()
                wing.fill()
                let antenna = NSBezierPath()
                antenna.move(to: point(0, 10))
                antenna.line(to: point(2.5, 15))
                antenna.lineWidth = 1.3
                antenna.stroke()
            }
            let mark = NSBezierPath()
            mark.lineWidth = 1.6
            mark.lineCapStyle = .round
            mark.lineJoinStyle = .round
            func line(_ x: CGFloat, _ y: CGFloat, _ u: CGFloat, _ v: CGFloat) {
                mark.move(to: NSPoint(x: x, y: y))
                mark.line(to: NSPoint(x: u, y: v))
            }
            switch self {
            case .connected, .disconnected:
                return true
            case .connecting, .disconnecting:
                let top: CGFloat = self == .connecting ? 13 : 5
                line(21, 5, 21, 13)
                line(18, 9, 21, top)
                line(21, top, 24, 9)
            case .error:
                line(21, 14, 21, 8)
                line(21, 5, 21, 4.8)
                mark.lineWidth = 2.3
            case .unavailable:
                line(18, 4, 24, 14)
            }
            mark.stroke()
            return true
        }
        image.isTemplate = self != .connected
        image.accessibilityDescription = "Moth, " + label
        return image
    }
}

struct Profile: Codable, Equatable {
    let id: String
    let revision: UInt64
}

struct Row: Decodable, Equatable {
    struct Measurement: Decodable, Equatable {
        let elapsed_ms: UInt64
        let completed_at_ms: UInt64
    }
    let name: String
    let profile: Profile
    let active: Bool
    let latency: Measurement?

    var title: String {
        guard let value = latency else { return name }
        return "\(name)\t\(value.elapsed_ms) ms"
    }

    var detail: String {
        guard let value = latency else { return name }
        let date = Date(timeIntervalSince1970: Double(value.completed_at_ms) / 1000)
        let time = DateFormatter.localizedString(from: date, dateStyle: .short, timeStyle: .medium)
        return "\(name) · Last successful check: \(value.elapsed_ms) ms · \(time)"
    }

    func configure(_ entry: NSMenuItem, column: CGFloat) {
        entry.representedObject = profile
        entry.state = active ? .on : .off
        guard latency != nil else { return }
        let style = NSMutableParagraphStyle()
        style.tabStops = [NSTextTab(textAlignment: .right, location: column)]
        entry.attributedTitle = NSAttributedString(string: title, attributes: [.paragraphStyle: style])
        entry.toolTip = detail
        entry.setAccessibilityLabel(detail)
    }
}

struct Snapshot: Decodable, Equatable {
    let version: Int
    let state: State
    let active: Row?
    let rows: [Row]

    var unlistedSession: Row? {
        guard let active, !rows.contains(where: { $0.active && $0.name == active.name && $0.profile == active.profile }) else { return nil }
        return active
    }
    let disconnect: Bool
    let selectable: Bool
    let busy: Bool
    let message: String?
}
