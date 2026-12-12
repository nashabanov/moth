import AppKit

final class Companion: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    let menu = NSMenu()
    private let executable: URL

    init(executable: URL) {
        self.executable = executable
    }
    private var bridge: Bridge?
    private var current: Snapshot?
    private var terminalError: String?
    private var launching = false
    private var submitting = false

    func applicationDidFinishLaunching(_ notification: Notification) {
        menu.autoenablesItems = false
        menu.delegate = self
        item.menu = menu
        reconnect()
        let timer = Timer(timeInterval: 1, repeats: true) { [weak self] _ in self?.refresh() }
        RunLoop.main.add(timer, forMode: .common)
    }

    @objc private func reconnect() {
        bridge = try? Bridge(executable: executable)
        bridge?.receive = { [weak self] view in
            guard let self else { return }
            if view == nil { self.bridge = nil }
            guard self.current != view || self.submitting || view == nil else { return }
            self.submitting = false
            self.current = view
            self.render()
        }
        render()
        refresh()
    }

    func menuWillOpen(_ menu: NSMenu) { refresh() }

    private func refresh() { bridge?.send(Request(action: "refresh")) }

    private func render() {
        let state = current?.state ?? .unavailable
        item.button?.image = state.icon
        item.button?.toolTip = "Moth · " + state.rawValue
        item.button?.setAccessibilityLabel("Moth, " + state.rawValue)
        menu.removeAllItems()
        @discardableResult
        func add(_ title: String, _ action: Selector? = nil, enabled: Bool = true) -> NSMenuItem {
            let entry = menu.addItem(withTitle: title, action: action, keyEquivalent: "")
            entry.target = self
            entry.isEnabled = action != nil && enabled
            return entry
        }
        add("Moth · " + state.rawValue)
        if let active = current?.active { add(active.title) }
        if let error = current?.message { add(error) }
        if let error = terminalError { add(error) }
        let idle = current?.busy == false && !submitting
        if let view = current {
            menu.addItem(.separator())
            if view.rows.isEmpty { add("No saved profiles") }
            for row in view.rows {
                let entry = add(row.title, #selector(activate(_:)), enabled: idle && view.selectable)
                entry.representedObject = row.profile
                entry.state = row.active ? .on : .off
            }
        } else if bridge == nil {
            add("Retry Connection", #selector(reconnect))
        }
        menu.addItem(.separator())
        add("Disconnect", #selector(disconnect), enabled: idle && current?.disconnect == true)
        add("Open in Terminal", #selector(openTerminal), enabled: !launching)
        menu.addItem(.separator())
        add("Quit Moth", #selector(quit)).keyEquivalent = "q"
    }

    private func submit(_ request: Request) {
        guard !submitting, current?.busy == false else { return }
        submitting = true
        bridge?.send(request)
        render()
    }

    @objc private func activate(_ sender: NSMenuItem) {
        guard let profile = sender.representedObject as? Profile else { return }
        submit(Request(action: "activate", profile: profile))
    }

    @objc private func disconnect() { submit(Request(action: "down")) }

    @objc private func openTerminal() {
        guard !launching else { return }
        launching = true
        terminalError = nil
        render()
        let job = TerminalLaunch(path: executable.path)
        DispatchQueue.global().async {
            let result = job.run()
            DispatchQueue.main.async {
                self.launching = false
                self.terminalError = result
                self.render()
            }
        }
    }

    @objc private func quit() { NSApp.terminate(nil) }

    func applicationWillTerminate(_ notification: Notification) {
        bridge?.close()
        NSStatusBar.system.removeStatusItem(item)
    }
}
