import Foundation

struct Request: Encodable {
    let version = 1
    let action: String
    var profile: Profile?
}

final class Bridge {
    private let process = Process()
    private let input = Pipe()
    private let output = Pipe()
    private let stopped = DispatchSemaphore(value: 0)
    private var waiting = false
    private var pending: Request?
    private var timeout: DispatchWorkItem?
    private var closed = false
    var receive: ((Snapshot?) -> Void)?

    init(executable: URL) throws {
        process.executableURL = executable
        process.arguments = ["__menu"]
        process.standardInput = input
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        var environment = ProcessInfo.processInfo.environment
        var path = environment["PATH"] ?? "/usr/bin:/bin"
        if let directory = Bundle.main.object(forInfoDictionaryKey: "MothXrayDirectory") as? String {
            path += ":" + directory
        }
        // Keep legacy search locations after the formula's own dependency.
        environment["PATH"] = path + ":/opt/homebrew/opt/moth-xray/bin:/usr/local/opt/moth-xray/bin:/opt/homebrew/bin:/usr/local/bin"
        process.environment = environment
        process.terminationHandler = { [weak self] _ in
            self?.stopped.signal()
            DispatchQueue.main.async { [weak self] in self?.fail() }
        }
        try process.run()
    }

    // One exchange at a time. A queued click supersedes any older refresh.
    func send(_ request: Request) {
        guard !closed else { return }
        if waiting {
            if pending == nil || pending?.action == "refresh" { pending = request }
            return
        }
        waiting = true
        let deadline = DispatchWorkItem { [weak self] in self?.fail() }
        timeout = deadline
        DispatchQueue.main.asyncAfter(deadline: .now() + 10, execute: deadline)
        DispatchQueue.global().async { [self] in
            let snapshot = try? exchange(request)
            DispatchQueue.main.async { [self] in
                guard !closed else { return }
                deadline.cancel()
                waiting = false
                guard let snapshot, snapshot.version == 1 else { fail(); return }
                let next = pending
                pending = nil
                if next == nil || next?.action == "refresh" { receive?(snapshot) }
                if let next { send(next) }
            }
        }
    }

    private func exchange(_ request: Request) throws -> Snapshot {
        var data = try JSONEncoder().encode(request)
        data.append(10)
        try input.fileHandleForWriting.write(contentsOf: data)
        var response = Data()
        while response.last != 10 {
            let part = output.fileHandleForReading.availableData
            guard !part.isEmpty, response.count + part.count <= 4 * 1024 * 1024 + 1
            else { throw CocoaError(.fileReadCorruptFile) }
            response.append(part)
        }
        return try JSONDecoder().decode(Snapshot.self, from: response)
    }

    private func fail() {
        guard !closed else { return }
        receive?(nil)
        close()
    }

    func close() {
        guard !closed else { return }
        closed = true
        timeout?.cancel()
        try? input.fileHandleForWriting.close()
        if stopped.wait(timeout: .now() + 2) == .timedOut && process.isRunning {
            process.terminate()
            if stopped.wait(timeout: .now() + 1) == .timedOut && process.isRunning {
                kill(process.processIdentifier, SIGKILL)
            }
        }
        process.waitUntilExit()
        try? output.fileHandleForReading.close()
    }
}
