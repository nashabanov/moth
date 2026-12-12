import AppKit

// Launch a new instance from the extracted archive without touching a running user session.
@main
struct PackageTrial {
    @MainActor
    static func main() async throws {
        let bundle = URL(fileURLWithPath: CommandLine.arguments[1]).resolvingSymlinksInPath()
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: false,
                                                attributes: [.posixPermissions: 0o700])
        defer { try? FileManager.default.removeItem(at: root) }
        let catalog = root.appendingPathComponent("catalog")
        let runtime = root.appendingPathComponent("run")
        let options = NSWorkspace.OpenConfiguration()
        options.createsNewApplicationInstance = true
        options.activates = false
        options.environment = [
            "MOTH_CATALOG_DIR": catalog.path,
            "MOTH_RUNTIME_DIR": runtime.path,
            "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"
        ]
        let launched = try await NSWorkspace.shared.openApplication(at: bundle, configuration: options)
        guard launched.bundleURL?.resolvingSymlinksInPath().path == bundle.path else {
            throw TrialError.unexpectedBundle
        }
        let clock = ContinuousClock()
        let limit = clock.now + .seconds(10)
        while !FileManager.default.fileExists(atPath: catalog.path) && !launched.isTerminated && clock.now < limit {
            try await Task.sleep(for: .milliseconds(100))
        }
        let ready = !launched.isTerminated && launched.activationPolicy == .accessory
            && FileManager.default.fileExists(atPath: catalog.path)
            && !FileManager.default.fileExists(atPath: runtime.appendingPathComponent("control.sock").path)
        launched.terminate()
        let stop = clock.now + .seconds(5)
        while !launched.isTerminated && clock.now < stop {
            try await Task.sleep(for: .milliseconds(100))
        }
        if !launched.isTerminated {
            launched.forceTerminate()
            throw TrialError.shutdown
        }
        guard ready else { throw TrialError.startup }
    }

    enum TrialError: Error { case unexpectedBundle, startup, shutdown }
}
