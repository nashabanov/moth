import Foundation

struct TerminalLaunch {
    let path: String
    var arguments: [String] {
        ["-e", """
        on run argv
            set executablePath to item 1 of argv
            tell application "Terminal"
                do script (quoted form of executablePath)
                activate
            end tell
        end run
        """, path]
    }

    func failure(timedOut: Bool, status: Int32) -> String? {
        if timedOut { return "Check Terminal before retrying. Launch timed out." }
        return status == 0 ? nil : "Check Automation permissions or run moth in Terminal."
    }

    func run() -> String? {
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        task.arguments = arguments
        task.standardError = FileHandle.nullDevice
        task.standardOutput = FileHandle.nullDevice
        let done = DispatchSemaphore(value: 0)
        task.terminationHandler = { _ in done.signal() }
        do { try task.run() } catch { return "Cannot launch Terminal. Run moth manually." }
        let expired = done.wait(timeout: .now() + 10) == .timedOut
        if expired && task.isRunning {
            task.terminate()
            if done.wait(timeout: .now() + 1) == .timedOut && task.isRunning {
                kill(task.processIdentifier, SIGKILL)
            }
        }
        task.waitUntilExit()
        return failure(timedOut: expired, status: task.terminationStatus)
    }
}
