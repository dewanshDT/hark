import AppKit

let demoText = "um so I think we should move the Storm release to Friday so the Mac pass has time to finish and can you ping Dewansh about it"
let wordInterval: TimeInterval = 0.24
let demoDuration: TimeInterval = 6
let maxTextWidth: CGFloat = 1100
let bottomOffset: CGFloat = 104
let bandPadX: CGFloat = 12
let bandHeight: CGFloat = 30
let chipHeight: CGFloat = 28
let chipGap: CGFloat = 8
let fadedWords = 2
let windowSize = NSSize(width: 1140, height: 110)

let keepWindow = CommandLine.arguments.contains("--keep-window")

func nowMs() -> Double { ProcessInfo.processInfo.systemUptime * 1000 }

func log(_ message: String) {
    print(message)
    fflush(stdout)
    let dir = NSString(string: "~/Library/Logs/HarkPrototype").expandingTildeInPath
    try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
    let path = dir + "/appkit.log"
    guard let data = (message + "\n").data(using: .utf8) else { return }
    if let handle = FileHandle(forWritingAtPath: path) {
        handle.seekToEndOfFile()
        handle.write(data)
        try? handle.close()
    } else {
        FileManager.default.createFile(atPath: path, contents: data)
    }
}

func color(_ hex: UInt32, alpha: CGFloat = 1) -> NSColor {
    NSColor(
        srgbRed: CGFloat((hex >> 16) & 0xFF) / 255,
        green: CGFloat((hex >> 8) & 0xFF) / 255,
        blue: CGFloat(hex & 0xFF) / 255,
        alpha: alpha)
}

struct CaptionLine {
    var head: String
    var tail: String
}

final class OverlayView: NSView {
    private let captionFont = NSFont.systemFont(ofSize: 20, weight: .medium)
    private let chipFont = NSFont.systemFont(ofSize: 13, weight: .medium)
    private var words: [String] = []
    private var chipText = ""
    var pendingWordTrigger: Double?

    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }

    func update(words: [String], chip: String) {
        self.words = words
        self.chipText = chip
        needsDisplay = true
    }

    private func width(_ text: String, font: NSFont) -> CGFloat {
        ceil((text as NSString).size(withAttributes: [.font: font]).width)
    }

    private func wrap() -> [[String]] {
        var lines: [[String]] = []
        var current: [String] = []
        let limit = maxTextWidth - 2 * bandPadX
        for word in words {
            let candidate = (current + [word]).joined(separator: " ")
            if current.isEmpty || width(candidate, font: captionFont) <= limit {
                current.append(word)
            } else {
                lines.append(current)
                current = [word]
            }
        }
        if !current.isEmpty { lines.append(current) }
        return lines
    }

    private func visibleLines() -> [CaptionLine] {
        let lines = wrap()
        let first = max(0, lines.count - 2)
        return lines.enumerated().filter { $0.offset >= first }.map { index, line in
            let split = index == lines.count - 1 ? max(0, line.count - fadedWords) : line.count
            let head = line[..<split].joined(separator: " ")
            var tail = line[split...].joined(separator: " ")
            if !head.isEmpty && !tail.isEmpty { tail = " " + tail }
            return CaptionLine(head: head, tail: tail)
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        let lines = visibleLines()
        drawChip(above: CGFloat(lines.count) * bandHeight)
        for (i, line) in lines.enumerated() {
            let headWidth = width(line.head, font: captionFont)
            let tailWidth = width(line.tail, font: captionFont)
            let bandWidth = headWidth + tailWidth + 2 * bandPadX
            let y = bounds.height - CGFloat(lines.count - i) * bandHeight
            let band = NSRect(x: (bounds.width - bandWidth) / 2, y: y, width: bandWidth, height: bandHeight)
            color(0x080808, alpha: 0.8).setFill()
            NSBezierPath(roundedRect: band, xRadius: 4, yRadius: 4).fill()
            let lineHeight = captionFont.boundingRectForFont.height
            let textY = y + (bandHeight - lineHeight) / 2
            (line.head as NSString).draw(
                at: NSPoint(x: band.minX + bandPadX, y: textY),
                withAttributes: [.font: captionFont, .foregroundColor: NSColor.white])
            (line.tail as NSString).draw(
                at: NSPoint(x: band.minX + bandPadX + headWidth, y: textY),
                withAttributes: [.font: captionFont, .foregroundColor: NSColor.white.withAlphaComponent(0.55)])
        }
        if let t0 = pendingWordTrigger, !lines.isEmpty {
            pendingWordTrigger = nil
            log(String(format: "fn-down -> first word drawn: %.1f ms", nowMs() - t0))
        }
    }

    private func drawChip(above textHeight: CGFloat) {
        let textWidth = width(chipText, font: chipFont)
        let chipWidth = bandPadX + 8 + 8 + textWidth + bandPadX
        let y = bounds.height - textHeight - chipGap - chipHeight
        let rect = NSRect(x: (bounds.width - chipWidth) / 2, y: y, width: chipWidth, height: chipHeight)
        color(0x080808, alpha: 0.78).setFill()
        NSBezierPath(roundedRect: rect, xRadius: 14, yRadius: 14).fill()
        color(0xFF5A5F).setFill()
        NSBezierPath(ovalIn: NSRect(x: rect.minX + bandPadX, y: rect.midY - 4, width: 8, height: 8)).fill()
        let glyphHeight = chipFont.boundingRectForFont.height
        (chipText as NSString).draw(
            at: NSPoint(x: rect.minX + bandPadX + 16, y: rect.midY - glyphHeight / 2),
            withAttributes: [.font: chipFont, .foregroundColor: NSColor.white])
    }
}

final class OverlayPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }

    init() {
        super.init(
            contentRect: NSRect(origin: .zero, size: windowSize),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false)
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        level = .statusBar
        ignoresMouseEvents = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle, .fullScreenAuxiliary]
    }
}

final class OverlayController {
    private var panel: OverlayPanel?
    private var view: OverlayView?
    private var ticker: Timer?
    private var demoStop: Timer?
    private var started = Date()
    private var shown = 0

    var isShowing: Bool { ticker != nil }

    func show(trigger: Double) {
        guard !isShowing else { return }
        let panel = self.panel ?? OverlayPanel()
        let view = self.view ?? OverlayView(frame: NSRect(origin: .zero, size: windowSize))
        if self.panel == nil {
            panel.contentView = view
            self.panel = panel
            self.view = view
        }
        started = Date()
        shown = 1
        view.pendingWordTrigger = trigger
        render()
        if let screen = NSScreen.main {
            let frame = screen.frame
            panel.setFrameOrigin(NSPoint(
                x: frame.minX + (frame.width - windowSize.width) / 2,
                y: frame.minY + bottomOffset))
        }
        panel.orderFrontRegardless()
        view.displayIfNeeded()
        CATransaction.flush()
        log(String(format: "fn-down -> first frame visible: %.1f ms", nowMs() - trigger))

        let timer = Timer(timeInterval: wordInterval, repeats: true) { [weak self] _ in
            guard let self else { return }
            self.shown += 1
            self.render()
        }
        RunLoop.main.add(timer, forMode: .common)
        ticker = timer
    }

    func hide() {
        demoStop?.invalidate()
        demoStop = nil
        guard let timer = ticker else { return }
        timer.invalidate()
        ticker = nil
        panel?.orderOut(nil)
        if !keepWindow {
            panel?.contentView = nil
            panel?.close()
            panel = nil
            view = nil
        }
    }

    func demo() {
        show(trigger: nowMs())
        demoStop = Timer.scheduledTimer(withTimeInterval: demoDuration, repeats: false) { [weak self] _ in
            self?.hide()
        }
    }

    private func render() {
        let all = demoText.split(separator: " ").map(String.init)
        let secs = Int(Date().timeIntervalSince(started))
        let chip = String(format: "Listening %d:%02d \u{B7} release fn to finish", secs / 60, secs % 60)
        view?.update(words: Array(all.prefix(shown)), chip: chip)
    }
}

let overlay = OverlayController()
var eventTap: CFMachPort?
var fnHeld = false

let tapCallback: CGEventTapCallBack = { _, type, event, _ in
    if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
        if let tap = eventTap { CGEvent.tapEnable(tap: tap, enable: true) }
        return Unmanaged.passUnretained(event)
    }
    let trigger = nowMs()
    let down = event.flags.contains(.maskSecondaryFn)
    if down != fnHeld {
        fnHeld = down
        if down { overlay.show(trigger: trigger) } else { overlay.hide() }
    }
    return Unmanaged.passUnretained(event)
}

func installFnTap() {
    if !CGPreflightListenEventAccess() { _ = CGRequestListenEventAccess() }
    let mask = CGEventMask(1 << CGEventType.flagsChanged.rawValue)
    guard let tap = CGEvent.tapCreate(
        tap: .cghidEventTap, place: .headInsertEventTap, options: .listenOnly,
        eventsOfInterest: mask, callback: tapCallback, userInfo: nil)
    else {
        log("ERROR: cannot create the fn key event tap: grant Input Monitoring (and Accessibility) to this app in System Settings > Privacy & Security, then relaunch")
        return
    }
    eventTap = tap
    let source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0)
    CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
    CGEvent.tapEnable(tap: tap, enable: true)
    log("fn key tap installed")
}

func waveformImage() -> NSImage {
    let heights: [CGFloat] = [4, 8, 13, 16, 11, 6, 3]
    let image = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { _ in
        NSColor.black.setFill()
        for (i, h) in heights.enumerated() {
            let rect = NSRect(x: 1.5 + CGFloat(i) * 2.5, y: (18 - h) / 2, width: 1.5, height: h)
            NSBezierPath(roundedRect: rect, xRadius: 0.75, yRadius: 0.75).fill()
        }
        return true
    }
    image.isTemplate = true
    return image
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var statusItem: NSStatusItem?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        item.button?.image = waveformImage()
        let menu = NSMenu()
        let title = NSMenuItem(title: "Hark prototype (AppKit)", action: nil, keyEquivalent: "")
        title.isEnabled = false
        menu.addItem(title)
        menu.addItem(.separator())
        let demo = NSMenuItem(title: "Show captions (demo)", action: #selector(showDemo), keyEquivalent: "")
        demo.target = self
        menu.addItem(demo)
        let quit = NSMenuItem(title: "Quit", action: #selector(quit), keyEquivalent: "q")
        quit.target = self
        menu.addItem(quit)
        item.menu = menu
        statusItem = item
        log("overlay-appkit starting (keep_window=\(keepWindow))")
        installFnTap()
    }

    @objc private func showDemo() { overlay.demo() }
    @objc private func quit() { NSApp.terminate(nil) }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
