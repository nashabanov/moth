import AppKit

let path = "/Applications/Moth's $(exit 1).app/Contents/MacOS/moth"
let job = TerminalLaunch(path: path)
precondition(job.arguments.last == path)
precondition(!job.arguments.dropLast().joined().contains(path))
precondition(job.arguments.joined().contains("quoted form of"))
precondition(job.failure(timedOut: true, status: 0) != nil)
precondition(job.failure(timedOut: false, status: 1) != nil)
precondition(job.failure(timedOut: false, status: 0) == nil)
let app = NSApplication.shared
for name in [NSAppearance.Name.aqua, .darkAqua] {
    let appearance = NSAppearance(named: name)!
    var images = Set<Data>()
    appearance.performAsCurrentDrawingAppearance {
        for state in State.allCases {
            let icon = state.icon
            precondition(icon.accessibilityDescription == "Moth, " + state.rawValue)
            let data = icon.tiffRepresentation!
            images.insert(data)
            if state == .connected || state == .disconnected {
                guard icon.size == NSSize(width: 18, height: 18) else {
                    fputs("Expected the moth alone without a status circle\n", stderr)
                    exit(1)
                }
            }
            precondition(icon.isTemplate == (state != .connected))
            if state == .connected {
                let bitmap = NSBitmapImageRep(data: data)!
                var visible = 0
                for y in 0..<bitmap.pixelsHigh {
                    for x in 0..<bitmap.pixelsWide {
                        let color = bitmap.colorAt(x: x, y: y)!.usingColorSpace(.sRGB)!
                        guard color.alphaComponent > 0.5 else { continue }
                        precondition(color.greenComponent > max(color.redComponent, color.blueComponent))
                        visible += 1
                    }
                }
                precondition(visible > 0)
            }
        }
    }
    precondition(images.count == 6)
}

if CommandLine.arguments.last == "queue" {
    let binary = URL(fileURLWithPath: CommandLine.arguments[1])
    let bridge = try Bridge(executable: binary)
    bridge.receive = { view in
        precondition(view?.state == .disconnected, "A stale reply crossed a click")
        bridge.close()
        exit(0)
    }
    bridge.send(Request(action: "refresh"))
    bridge.send(Request(action: "down"))
    bridge.send(Request(action: "refresh"))
    dispatchMain()
}

if CommandLine.arguments.count == 3 {
    signal(SIGPIPE, SIG_IGN)
    app.setActivationPolicy(.accessory)
    let binary = URL(fileURLWithPath: CommandLine.arguments[1])
    let companion = Companion(executable: binary)
    app.delegate = companion
    var step = 0
    let disconnect = CommandLine.arguments[2] == "disconnect"
    let activate = CommandLine.arguments[2] == "activate"
    let deadline = Date().addingTimeInterval(30)
    _ = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { _ in
        precondition(Date() < deadline, "Native menu did not converge")
        precondition(app.mainWindow == nil && app.activationPolicy() == .accessory)
        let menu = companion.menu
        let header = menu.items.first?.title
        if activate {
            if step == 0 && header == "Moth · Disconnected",
               let entry = menu.item(withTitle: "office"), entry.isEnabled {
                step = 1
                menu.performActionForItem(at: menu.index(of: entry))
            } else if step == 1 && header == "Moth · Connected"
                        && menu.items.contains(where: { $0.title == "office" && $0.state == .on }) {
                app.terminate(nil)
            }
            return
        }
        if !disconnect && step == 0 && header == "Moth · Disconnected" {
            print("ready"); fflush(stdout)
            step = 1
        }
        if menu.items.contains(where: { $0.title == "office" && $0.state == .on }) {
            if disconnect && step == 0 {
                step = 1
                menu.performActionForItem(at: menu.indexOfItem(withTitle: "Disconnect"))
                return
            }
            guard !disconnect && step == 1 else { return }
            print("office"); fflush(stdout)
            step = 2
        }
        if header == "Moth · Connected" && menu.items.contains(where: {
            $0.state == .on && $0.title.hasPrefix("home") && $0.title.contains(" ms · ")
        }) {
            if !disconnect && step == 2 { app.terminate(nil) }
        }
        if disconnect && step == 1 && header == "Moth · Disconnected" {
            precondition(menu.item(withTitle: "Disconnect")?.isEnabled == false)
            app.terminate(nil)
        }
    }
    app.run()
}

if CommandLine.arguments.count == 2 {
    if let failure = TerminalLaunch(path: CommandLine.arguments[1]).run() {
        FileHandle.standardError.write(Data((failure + "\n").utf8))
        exit(1)
    }
}
