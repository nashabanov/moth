import AppKit

signal(SIGPIPE, SIG_IGN)
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let companion = Companion(executable: Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/moth"))
app.delegate = companion
app.run()
