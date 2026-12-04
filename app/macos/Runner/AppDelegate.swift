import Cocoa
import FlutterMacOS

@main
class AppDelegate: FlutterAppDelegate {
  private var menuChannel: FlutterMethodChannel?

  override func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
    return true
  }

  override func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool {
    return true
  }

  override func applicationDidFinishLaunching(_ notification: Notification) {
    let controller = NSApp.windows.compactMap { $0.contentViewController as? FlutterViewController }.first
    if let controller = controller {
      menuChannel = FlutterMethodChannel(
        name: "dev.dewansh.hark/menu", binaryMessenger: controller.engine.binaryMessenger)
    }
    super.applicationDidFinishLaunching(notification)
  }

  @IBAction func openPreferences(_ sender: Any?) {
    NSApp.activate(ignoringOtherApps: true)
    NSApp.windows.first { $0.contentViewController is FlutterViewController }?.makeKeyAndOrderFront(nil)
    menuChannel?.invokeMethod("preferences", arguments: nil)
  }

  @IBAction func quitHark(_ sender: Any?) {
    let pkill = Process()
    pkill.executableURL = URL(fileURLWithPath: "/usr/bin/pkill")
    pkill.arguments = ["-x", "hark-agent"]
    try? pkill.run()
    pkill.waitUntilExit()
    NSApp.terminate(sender)
  }
}
