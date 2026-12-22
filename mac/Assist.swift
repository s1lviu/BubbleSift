import AppKit
import ApplicationServices
import OSLog

private let diagnostics = Logger(subsystem: "io.github.s1lviu.bubblesift", category: "Assist")

// This helper never opens the database or reads the clipboard.
let bundle = "com.apple.MobileSMS"
let transcript = "TranscriptCollectionView"

func canControlMessages() -> Bool {
  // The general trust flag may refer to a different app on macOS 27.3.
  #if compiler(>=6.4.4)
  if #available(macOS 27.3, *) {
    let options = [kAXTrustedCheckOptionTargetBundleIdentifier as String: bundle]
    return AXIsProcessTrustedWithOptions(options as CFDictionary)
  }
  #endif
  return AXIsProcessTrusted()
}

func attr(_ e: AXUIElement, _ key: String) -> CFTypeRef? {
  var v: CFTypeRef?
  guard AXUIElementCopyAttributeValue(e, key as CFString, &v) == .success else { return nil }
  return v
}
func string(_ e: AXUIElement, _ key: String) -> String {
  attr(e, key) as? String ?? ""
}
func element(_ e: AXUIElement, _ key: String) -> AXUIElement? {
  guard let v = attr(e, key), CFGetTypeID(v) == AXUIElementGetTypeID() else { return nil }
  return (v as! AXUIElement)
}
func children(_ e: AXUIElement) -> [AXUIElement] {
  attr(e, "AXChildren") as? [AXUIElement] ?? []
}
func frame(_ e: AXUIElement) -> CGRect? {
  var point = CGPoint.zero
  var size = CGSize.zero
  guard let p = attr(e, "AXPosition"), let s = attr(e, "AXSize"),
    CFGetTypeID(p) == AXValueGetTypeID(), CFGetTypeID(s) == AXValueGetTypeID(),
    AXValueGetValue(p as! AXValue, .cgPoint, &point),
    AXValueGetValue(s as! AXValue, .cgSize, &size), size.width > 0, size.height > 0
  else { return nil }
  return CGRect(origin: point, size: size)
}

func actions(_ e: AXUIElement) -> [(String, String)] {
  var names: CFArray?
  guard AXUIElementCopyActionNames(e, &names) == .success else { return [] }
  return (names as? [String] ?? []).map { name in
    var d: CFString?
    _ = AXUIElementCopyActionDescription(e, name as CFString, &d)
    return (name, d as String? ?? "")
  }
}
private let systemDelete = Bundle(for: NSMenu.self).localizedString(
  forKey: "Delete", value: "Delete", table: "MenuCommands")

func isDelete(_ s: String) -> Bool {
  // Only accept the exact action that opens a confirmation dialog.
  s == "Delete…" || s == "Delete..." || s == systemDelete + "…" || s == systemDelete + "..."
}
func deletion(_ e: AXUIElement) -> String? {
  let found = actions(e).filter { isDelete($0.1) || isDelete($0.0) }
  return found.count == 1 ? found[0].0 : nil
}

func app() -> NSRunningApplication? {
  let apps = NSRunningApplication.runningApplications(withBundleIdentifier: bundle)
  return apps.count == 1 ? apps[0] : nil
}
func views(_ e: AXUIElement, depth: Int = 0) -> [AXUIElement] {
  let id = string(e, "AXIdentifier")
  if id == transcript { return [e] }
  if depth >= 9 || id == "ConversationList" { return [] }
  return children(e).prefix(50).flatMap { views($0, depth: depth + 1) }
}
func probe() {
  guard canControlMessages() else {
    print("Cannot control Messages. Manual review still works.")
    return
  }
  guard let proc = app(),
    let window = element(AXUIElementCreateApplication(proc.processIdentifier), "AXMainWindow")
  else {
    print("No Messages window")
    return
  }
  let lists = views(window)
  var buttons = 0
  var matching = 0
  var timed = 0
  var right = 0
  for list in lists {
    for row in children(list) {
      for bubble in [row] + children(row) {
        guard deletion(bubble) != nil else { continue }
        buttons += 1
        if let b = frame(bubble), let r = frame(list), b.midX > r.midX { right += 1 }
        let description = string(row, "AXDescription")
        if description.range(of: #"\d{1,2}:\d\d"#, options: .regularExpression) != nil {
          timed += 1
        }
        if string(bubble, "AXIdentifier").range(
          of: #"[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-"#, options: .regularExpression) != nil
        {
          matching += 1
        }
      }
    }
  }
  print(
    "Visible transcripts \(lists.count) · Delete… actions \(buttons) · timestamped \(timed) · right-aligned \(right) · UUID identifiers \(matching)"
  )
}

// AX descriptions are localized. Require a trailing clock, never a body substring.
func clockMatches(_ label: String, _ clock: String) -> Bool {
  guard let h = Int(clock.prefix(2)), h < 24, h >= 0 else { return false }
  let text = label.replacingOccurrences(of: "\u{202F}", with: " ")
    .replacingOccurrences(of: "\u{00A0}", with: " ").trimmingCharacters(in: .whitespacesAndNewlines)
  let hour12 = String((h + 11) % 12 + 1)
  let minute = String(clock.suffix(3))
  let period = h < 12 ? " AM" : " PM"
  return [
    clock, "\(h)\(minute)", hour12 + minute + period,
    String(format: "%02d", (h + 11) % 12 + 1) + minute + period,
  ]
  .contains { text.hasSuffix(", " + $0) || text == $0 }
}

func onSide(_ box: CGRect, _ view: CGRect, _ sent: Bool) -> Bool {
  let aligned = sent ? box.midX > view.midX + 4 : box.midX < view.midX - 4
  return aligned && box.width < view.width * 0.96
}

// Keep the choice next to its bubble without covering the attachment.
func previewButton(_ box: CGRect, in view: CGRect, sent: Bool) -> CGRect? {
  guard view.contains(box), onSide(box, view, sent) else { return nil }
  let tag = CGRect(x: sent ? box.minX - 88 : box.maxX + 4, y: box.midY - 14, width: 84, height: 28)
  return view.contains(tag) ? tag : nil
}

struct Target {
  let item: AXUIElement
  let row: AXUIElement
  let list: AXUIElement
  let window: AXUIElement
  let action: String
  let description: String
  let box: CGRect

  func matches(_ other: Target) -> Bool {
    CFEqual(window, other.window) && CFEqual(list, other.list)
      && CFEqual(row, other.row) && CFEqual(item, other.item) && action == other.action
      && description == other.description && box == other.box
  }
}

struct Slot {
  let clock: String
  let sent: Bool

  init(_ clock: String, _ sent: Bool) {
    self.clock = clock
    self.sent = sent
  }

  init?(_ token: String) {
    guard token.utf8.count == 6,
      token.range(of: #"^[SR]([01][0-9]|2[0-3]):[0-5][0-9]$"#, options: .regularExpression) != nil
    else { return nil }
    self.init(String(token.dropFirst()), token.first == "S")
  }
}

func candidates(_ proc: NSRunningApplication, _ slots: [Slot]) -> [Target] {
  guard proc.isActive, !proc.isTerminated, proc.bundleIdentifier == bundle,
    proc.bundleURL?.path == "/System/Applications/Messages.app"
  else { return [] }
  let root = AXUIElementCreateApplication(proc.processIdentifier)
  guard let window = element(root, "AXMainWindow"),
    (attr(window, "AXSheets") as? [AXUIElement] ?? []).isEmpty,
    string(window, "AXIdentifier") == "SceneWindow"
  else { return [] }
  let lists = views(window)
  guard lists.count == 1, let list = lists.first, let viewport = frame(list),
    let owner = element(list, "AXWindow"), CFEqual(owner, window),
    (attr(list, "AXSelectedChildren") as? [AXUIElement] ?? []).count <= 1
  else { return [] }

  var matches = [Target]()
  let rows = children(list)
  guard rows.count >= slots.count else { return [] }
  for row in rows {
    let label = string(row, "AXDescription")
    let times = slots.filter { clockMatches(label, $0.clock) }
    guard !times.isEmpty else { continue }
    for item in [row] + children(row) {
      guard let action = deletion(item) else { continue }
      guard let box = frame(item) else { return [] }
      guard times.contains(where: { onSide(box, viewport, $0.sent) }),
        viewport.intersects(box) else { continue }
      matches.append(Target(item: item, row: row, list: list, window: window, action: action,
        description: label, box: box))
    }
  }
  return matches
}

func verified(_ candidate: Target, in matches: [Target], _ proc: NSRunningApplication, _ sent: Bool,
  click: CGPoint? = nil) -> Bool {
  let box = candidate.box
  let list = candidate.list
  guard proc.isActive, let viewport = frame(list), viewport.contains(box),
    matches.filter({ $0.box == box }).count == 1, matches.contains(where: candidate.matches)
  else { return false }
  let root = AXUIElementCreateApplication(proc.processIdentifier)
  let point = click ?? CGPoint(x: box.midX, y: box.midY)
  var hit: AXUIElement?
  guard AXUIElementCopyElementAtPosition(root, Float(point.x), Float(point.y), &hit) == .success,
    var node = hit
  else { return false }
  var path = [AXUIElement]()
  for _ in 0..<12 {
    var pid: pid_t = -1
    guard AXUIElementGetPid(node, &pid) == .success, pid == proc.processIdentifier else {
      return false
    }
    let id = string(node, "AXIdentifier")
    if ["ConversationList", "MessageEntryView", "messageBodyField"].contains(id) { return false }
    if id == transcript {
      guard CFEqual(node, list), let row = path.last, CFEqual(row, candidate.row) else { return false }
      let label = string(row, "AXDescription")
      guard label == candidate.description else { return false }
      // Only a plain part of the bubble can receive a selection click.
      if click != nil {
        return path.contains(where: { CFEqual($0, candidate.item) }) && frame(candidate.item) == box && path.allSatisfy {
          ["AXGroup", "AXTextArea", "AXStaticText", "AXImage"].contains(string($0, "AXRole"))
            && attr($0, "AXURL") == nil && !actions($0).contains(where: { $0.0 == "AXPress" })
        }
      }
      let choices = path.compactMap { e -> (AXUIElement, String)? in
        guard let name = deletion(e), let r = frame(e), onSide(r, viewport, sent) else {
          return nil
        }
        return (e, name)
      }
      guard choices.count == 1, let (item, action) = choices.first,
        CFEqual(item, candidate.item), frame(item) == box else {
        return false
      }
      return action == candidate.action
    }
    path.append(node)
    guard let parent = element(node, "AXParent") else { return false }
    node = parent
  }
  return false
}

// AX uses a top-left origin. AppKit uses the bottom-left of the primary screen.
func appKitRect(_ rect: CGRect, top: CGFloat) -> CGRect {
  CGRect(x: rect.minX, y: top - rect.maxY, width: rect.width, height: rect.height)
}

func panelOrigin(_ size: CGSize, screen: CGRect, avoiding box: CGRect, sent: Bool) -> CGPoint? {
  let left = screen.minX + 16
  let right = screen.maxX - size.width - 16
  for x in sent ? [left, right] : [right, left] {
    for y in [screen.maxY - size.height - 16, screen.minY + 16] {
      let rect = CGRect(origin: CGPoint(x: x, y: y), size: size)
      if screen.contains(rect) && !rect.intersects(box) { return rect.origin }
    }
  }
  return nil
}

func makeOutline() -> NSPanel {
  let outline = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel],
    backing: .buffered, defer: false)
  outline.level = .floating
  outline.hidesOnDeactivate = false
  outline.collectionBehavior = [.fullScreenAuxiliary, .moveToActiveSpace]
  outline.isOpaque = false
  outline.backgroundColor = .clear
  outline.hasShadow = false
  outline.ignoresMouseEvents = true
  outline.contentView?.wantsLayer = true
  outline.contentView?.layer?.borderWidth = 3
  outline.contentView?.layer?.borderColor = NSColor.systemGreen.cgColor
  outline.contentView?.layer?.cornerRadius = 12
  return outline
}

// Keep Messages active. Only the explicit button can request its Delete… action.
final class Picker: NSObject {
  let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 372, height: 141),
    styleMask: [.titled, .nonactivatingPanel], backing: .buffered, defer: false)
  let outline = makeOutline()
  let clock: String
  let sent: Bool
  let parent = getppid()
  let preview = NSTextField(wrappingLabelWithString: "")
  let action = NSButton()
  var shown: Target?
  var visible = [Target]()
  var buttons = [NSPanel]()
  var monitor: Timer?

  init(_ timestamp: String, _ sent: Bool) {
    self.clock = String(timestamp.suffix(5))
    self.sent = sent
    super.init()
    panel.level = .floating
    panel.hidesOnDeactivate = false
    panel.collectionBehavior = [.fullScreenAuxiliary, .moveToActiveSpace]
    panel.title = "BubbleSift  ·  \(sent ? "Sent" : "Received")  ·  \(timestamp)"
    preview.frame = NSRect(x: 15, y: 78, width: 342, height: 51)
    preview.maximumNumberOfLines = 3
    preview.lineBreakMode = .byTruncatingTail
    let hint = NSTextField(labelWithString: "Check the chat and date. Deletion syncs across devices.")
    hint.frame = NSRect(x: 15, y: 50, width: 344, height: 21)
    hint.font = NSFont.systemFont(ofSize: 12)
    hint.textColor = .secondaryLabelColor
    let cancel = NSButton(title: "Cancel", target: self, action: #selector(stop))
    cancel.frame = NSRect(x: 9, y: 8, width: 105, height: 34)
    action.bezelStyle = .rounded
    action.target = self
    action.frame = NSRect(x: 167, y: 8, width: 196, height: 34)
    for view in [preview, hint, cancel, action] { panel.contentView?.addSubview(view) }
    if let screen = NSScreen.main?.visibleFrame,
      let origin = panelOrigin(panel.frame.size, screen: screen, avoiding: .null, sent: sent) {
      panel.setFrameOrigin(origin)
    }
    search()
  }

  @objc func stop() { exit(4) }

  func clearPreview() {
    monitor?.invalidate()
    for button in buttons { button.orderOut(nil) }
    buttons.removeAll()
    outline.orderOut(nil)
    shown = nil
  }

  func unavailable(_ hint: String) {
    clearPreview()
    diagnostics.debug("Manual review or retry")
    action.title = "Try Again"
    action.action = #selector(search)
    action.isEnabled = true
    preview.stringValue = hint
    panel.orderFrontRegardless()
  }

  @objc func search() {
    clearPreview()
    visible.removeAll()
    action.isEnabled = false
    panel.orderOut(nil)
    var attempts = 0
    // Messages can animate the jump. Require two identical observations before preview.
    Timer.scheduledTimer(withTimeInterval: 0.18, repeats: true) { [self] timer in
      guard getppid() == parent else { exit(4) }
      let matches = app().map { candidates($0, [Slot(clock, sent)]) } ?? []
      if !matches.isEmpty, sameResults(matches) {
        timer.invalidate()
        if matches.count == 1 { show(matches[0]) } else { offerChoices() }
        return
      }
      visible = matches
      attempts += 1
      if attempts >= 12 {
        timer.invalidate()
        guard app()?.isActive == true else { exit(4) }
        unavailable("No match at \(clock). Bring the whole message into view and try again, or review it manually in Messages.")
      }
    }
  }

  func sameResults(_ matches: [Target]) -> Bool {
    visible.elementsEqual(matches) { $0.matches($1) }
  }

  func watch() {
    monitor = Timer.scheduledTimer(withTimeInterval: 0.4, repeats: true) { [self] _ in
      guard app()?.isActive == true, getppid() == parent else { exit(4) }
      for t in visible where frame(t.item) != t.box || string(t.row, "AXDescription") != t.description {
        unavailable("The conversation moved. Check the message again.")
        return
      }
    }
  }

  func offerChoices() {
    guard let top = NSScreen.screens.first?.frame.maxY, let first = visible.first,
      let view = frame(first.list) else { exit(5) }
    unavailable("Several bubbles match. Click Preview beside the one you want.")
    for (i, t) in visible.enumerated() {
      guard let tag = previewButton(t.box, in: view, sent: sent),
        !visible.contains(where: { $0.box.intersects(tag) }) else { continue }
      let rect = appKitRect(tag, top: top)
      guard !rect.intersects(panel.frame), !buttons.contains(where: { $0.frame.intersects(rect) }),
        NSScreen.screens.contains(where: { $0.visibleFrame.contains(rect) }) else { continue }
      let badge = NSPanel(contentRect: rect, styleMask: [.borderless, .nonactivatingPanel],
        backing: .buffered, defer: false)
      badge.isOpaque = false
      badge.backgroundColor = .clear
      badge.level = .floating
      badge.hidesOnDeactivate = false
      badge.collectionBehavior = panel.collectionBehavior
      let button = NSButton(title: "Preview", target: self, action: #selector(choose(_:)))
      button.tag = i
      button.frame = CGRect(origin: .zero, size: rect.size)
      badge.contentView?.addSubview(button)
      buttons.append(badge)
      badge.orderFrontRegardless()
    }
    guard !buttons.isEmpty else {
      unavailable("Bring a full bubble into view and try again, or review it manually in Messages.")
      return
    }
    diagnostics.debug("Preview choices shown")
    watch()
  }

  @objc func choose(_ button: NSButton) {
    guard visible.indices.contains(button.tag), buttons.contains(where: { $0 == button.window }) else { return }
    show(visible[button.tag])
  }

  func stillMatches(_ t: Target) -> Bool {
    guard let proc = app() else { return false }
    let current = candidates(proc, [Slot(clock, sent)])
    return sameResults(current) && verified(t, in: current, proc, sent) && proc.isActive
  }

  func show(_ match: Target) {
    clearPreview()
    panel.orderOut(nil)
    guard stillMatches(match) else {
      unavailable("Could not verify the whole bubble. Bring it into view and try again.")
      return
    }
    guard let top = NSScreen.screens.first?.frame.maxY else { exit(5) }
    let box = appKitRect(match.box, top: top).insetBy(dx: -4, dy: -4)
    guard let screen = NSScreen.screens.first(where: { $0.frame.contains(box) }),
      let origin = panelOrigin(panel.frame.size, screen: screen.visibleFrame, avoiding: box, sent: sent)
    else {
      unavailable("Make the entire message visible and leave room for the preview.")
      return
    }
    shown = match
    preview.stringValue = String(match.description.prefix(220))
    panel.setFrameOrigin(origin)
    outline.setFrame(box, display: true)
    outline.orderFrontRegardless()
    action.title = "Request Delete…"
    action.action = #selector(request)
    action.isEnabled = true
    panel.orderFrontRegardless()
    diagnostics.debug("Bubble highlighted and preview shown")
    watch()
  }

  @objc func request() {
    action.isEnabled = false
    outline.orderOut(nil)
    panel.orderOut(nil)
    monitor?.invalidate()
    guard getppid() == parent, let shown, stillMatches(shown) else {
      unavailable("The message changed or moved. No action taken.")
      return
    }
    // Never press a key or confirm the system dialog.
    if AXUIElementPerformAction(shown.item, shown.action as CFString) == .success { exit(0) }
    let alert = NSAlert()
    alert.messageText = "Check Messages before retrying"
    alert.informativeText = "Messages did not confirm the request."
    alert.runModal()
    exit(6)
  }
}

func arm(_ timestamp: String, _ sent: Bool) -> Never {
  guard canControlMessages() else { exit(3) }
  _ = NSApplication.shared
  NSApp.setActivationPolicy(.accessory)
  let picker = Picker(timestamp, sent)
  DispatchQueue.main.asyncAfter(deadline: .now() + 90) { exit(4) }
  FileHandle.standardInput.readabilityHandler = { file in
    if file.availableData.isEmpty { exit(4) }
  }
  withExtendedLifetime(picker) { NSApp.run() }
  exit(4)
}

// Compare the native selection itself, including any unexpected extra rows.
func exactSelection(_ selected: [AXUIElement], _ rows: [AXUIElement]) -> Bool {
  selected.count == rows.count && !rows.isEmpty
    && rows.allSatisfy { row in
      selected.filter { CFEqual(row, $0) }.count == 1
        && rows.filter { CFEqual(row, $0) }.count == 1
    }
}

// Messages can report an empty AXSelectedChildren even when several bubbles are selected.
func selection(_ list: AXUIElement) -> [AXUIElement] {
  children(list).flatMap { [$0] + children($0) }.filter { attr($0, "AXSelected") as? Bool == true }
}

func selectPoint(_ box: CGRect, sent: Bool) -> CGPoint {
  let inset = min(5, box.width / 2)
  return CGPoint(x: sent ? box.maxX - inset : box.minX + inset, y: box.midY)
}

func selectBubbles(_ matches: [Target], _ slots: [Slot], _ proc: NSRunningApplication) -> Bool {
  guard let first = matches.first, let top = NSScreen.screens.first?.frame.maxY,
    CGPreflightPostEventAccess(), selection(first.list).isEmpty
  else { return false }
  var expected = [AXUIElement]()
  for (t, slot) in zip(matches, slots) {
    let point = selectPoint(t.box, sent: slot.sent)
    let number = NSWindow.windowNumber(at: CGPoint(x: point.x, y: top - point.y), belowWindowWithWindowNumber: 0)
    guard getppid() > 1, number > 0,
      verified(t, in: matches, proc, slot.sent, click: point),
      let down = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: point, mouseButton: .left),
      let up = CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: point, mouseButton: .left),
      proc.isActive, let window = element(AXUIElementCreateApplication(proc.processIdentifier), "AXMainWindow"),
      CFEqual(window, t.window)
    else { return false }
    // Scope both events to Messages. Never send a key or click a confirmation.
    for event in [down, up] {
      event.flags = expected.isEmpty ? [] : .maskCommand
      event.setIntegerValueField(.mouseEventClickState, value: 1)
      event.setIntegerValueField(.mouseEventWindowUnderMousePointer, value: Int64(number))
      event.setIntegerValueField(.mouseEventWindowUnderMousePointerThatCanHandleThisEvent, value: Int64(number))
      event.postToPid(proc.processIdentifier)
    }
    expected.append(t.item)
    let until = ProcessInfo.processInfo.systemUptime + 0.6
    repeat {
      RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.06))
      guard proc.isActive else { return false }
      if exactSelection(selection(first.list), expected) { break }
    } while ProcessInfo.processInfo.systemUptime < until
    guard exactSelection(selection(first.list), expected) else {
      diagnostics.debug("Automatic selection stopped after a click. Check manually.")
      return false
    }
  }
  return true
}

func groupSelection(_ proc: NSRunningApplication, _ slots: [Slot], _ matches: [Target]) -> Bool {
  guard let first = matches.first, slots.count == matches.count,
    let view = frame(first.list), let top = NSScreen.screens.first?.frame.maxY
  else { return false }
  let rows = matches.map(\.row)
  let items = matches.map(\.item)
  guard exactSelection(rows, rows),
    zip(slots, matches).allSatisfy({ slot, t in
      clockMatches(t.description, slot.clock) && onSide(t.box, view, slot.sent)
        && verified(t, in: matches, proc, slot.sent, click: selectPoint(t.box, sent: slot.sent))
    })
  else { diagnostics.debug("Could not verify a plain bubble in the group"); return false }

  let rects = matches.map { appKitRect($0.box, top: top).insetBy(dx: -2, dy: -2) }
  let area = rects.reduce(CGRect.null) { $0.union($1) }
  let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 376, height: 100),
    styleMask: [.titled, .nonactivatingPanel], backing: .buffered, defer: false)
  guard let screen = NSScreen.screens.first(where: { $0.frame.contains(area) }),
    let origin = panelOrigin(panel.frame.size, screen: screen.visibleFrame, avoiding: area, sent: slots[0].sent)
  else { return false }
  panel.level = .floating
  panel.hidesOnDeactivate = false
  panel.collectionBehavior = [.fullScreenAuxiliary, .moveToActiveSpace]
  panel.setFrameOrigin(origin)
  let hint = NSTextField(wrappingLabelWithString: "")
  hint.frame = NSRect(x: 14, y: 39, width: 348, height: 54)
  let close = NSButton(title: "Close guide", target: panel, action: #selector(NSWindow.orderOut(_:)))
  close.frame = NSRect(x: 242, y: 6, width: 124, height: 30)
  panel.contentView?.addSubview(hint)
  panel.contentView?.addSubview(close)
  let initial = children(first.list)
  let consecutive = initial.compactMap { row -> AXUIElement? in
    if rows.contains(where: { CFEqual($0, row) }) { return row }
    return ([row] + children(row)).contains(where: { deletion($0) != nil }) ? row : nil
  }
  let contiguous = consecutive.firstIndex(where: { CFEqual($0, first.row) }).map {
    consecutive.dropFirst($0).prefix(rows.count).elementsEqual(rows, by: { CFEqual($0, $1) })
  } ?? false
  let automatic = selectBubbles(matches, slots, proc)
  let outlines = rects.map { box in
    let outline = makeOutline()
    outline.setFrame(box, display: true)
    return outline
  }
  diagnostics.debug("Group guide displayed. Automatic selection \(automatic,privacy:.public)")
  let expiry = ProcessInfo.processInfo.systemUptime + 90
  var previous: [AXUIElement]?
  Timer.scheduledTimer(withTimeInterval: 0.24, repeats: true) { _ in
    guard previous == nil || panel.isVisible, ProcessInfo.processInfo.systemUptime < expiry,
      getppid() > 1, proc.isActive, children(first.list).elementsEqual(initial, by: { CFEqual($0, $1) }),
      (attr(first.window, "AXSheets") as? [AXUIElement] ?? []).isEmpty,
      matches.allSatisfy({ frame($0.item) == $0.box && string($0.row, "AXDescription") == $0.description })
    else { exit(4) }
    let current = selection(first.list)
    if previous?.elementsEqual(current, by: { CFEqual($0, $1) }) != true {
      let exact = exactSelection(current, items)
      let count = items.filter { item in current.contains { CFEqual(item, $0) } }.count
      panel.title = "BubbleSift  ·  \(count) of \(items.count) selected"
      if exact {
        diagnostics.debug("Group selection verified \(count,privacy:.public) automatic \(automatic,privacy:.public)")
        hint.stringValue = "Check the chat, dates and green bubbles. Press Delete and confirm once in Messages. Deletion syncs via iCloud."
      } else if current.count != count {
        hint.stringValue = "Extra messages selected. Do not delete. Click empty chat space to clear the selection and start again."
      } else if contiguous && (current.isEmpty || exactSelection(current, [first.item])) {
        hint.stringValue = "Click the first outlined bubble, then Shift-click the last. Wait for all outlines to turn green."
      } else {
        hint.stringValue = "Click the first outline, then Command-click each remaining orange bubble. Wait for all outlines to turn green."
      }
      for (t, outline) in zip(matches, outlines) {
        outline.contentView?.layer?.borderColor = (exact ? NSColor.systemGreen :
          current.contains(where: { CFEqual($0, t.item) }) ? NSColor.systemBlue : NSColor.systemOrange).cgColor
        outline.orderFrontRegardless()
      }
      panel.orderFrontRegardless()
      previous = current
    }
  }
  NSApp.run()
  return true
}

func selectGroup(_ slots: [Slot]) -> Never {
  guard canControlMessages() else { exit(3) }
  let parent = getppid()
  diagnostics.debug("Checking group")
  _ = NSApplication.shared
  NSApp.setActivationPolicy(.accessory)
  let deadline = ProcessInfo.processInfo.systemUptime + 3
  var previous: [Target] = []
  repeat {
    RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.2))
    guard getppid() == parent else { exit(4) }
    guard let proc = app(), proc.isActive else { previous.removeAll(); continue }
    let found = candidates(proc, slots)
    if found.count == slots.count, previous.elementsEqual(found, by: { $0.matches($1) }) {
      if groupSelection(proc, slots, found) { exit(0) }
      break
    }
    previous = found
  } while ProcessInfo.processInfo.systemUptime < deadline
  guard app()?.isActive == true else { exit(4) }
  diagnostics.debug("No complete native selection")
  let alert = NSAlert()
  alert.messageText = "Could not select all \(slots.count) messages"
  alert.informativeText = "No deletion requested. Choose nearby messages in one view. Links, albums and messages from the same minute may be ambiguous. Your checkmarks are still in BubbleSift."
  alert.addButton(withTitle: "OK")
  NSApp.activate(ignoringOtherApps: true)
  alert.runModal()
  exit(5)
}

func selfTest() {
  precondition(Slot("S00:00")?.sent == true && Slot("R23:59")?.sent == false)
  precondition(Slot("S24:00") == nil && Slot("R00:60") == nil && Slot("Z12:30") == nil)
  precondition(Slot("S11:15\n") == nil && Slot("S11:15X") == nil)
  precondition(clockMatches("An example, 00:01", "00:01"))
  precondition(clockMatches("Item, 12:01 AM", "00:01"))
  precondition(clockMatches("Item, 12:01 PM", "12:01"))
  precondition(clockMatches("Item, 9:17\u{202f}PM", "21:17"))
  precondition(!clockMatches("09:34, other, 09:35", "09:34"))
  precondition(!clockMatches("11:34", "01:34"))
  precondition(!clockMatches("Item, 09:34 AM", "21:34"))
  precondition(isDelete("Delete…") && isDelete("Delete..."))
  precondition(isDelete(systemDelete + "…") && isDelete(systemDelete + "..."))
  precondition(!isDelete(systemDelete) && !isDelete("Delete Conversation…") && !isDelete("Delete"))
  let v = CGRect(x: 0, y: 0, width: 500, height: 300)
  let right = CGRect(x: 380, y: 50, width: 90, height: 50)
  let left = CGRect(x: 10, y: 50, width: 90, height: 50)
  precondition(previewButton(right, in: v, sent: true)!.maxX < right.minX)
  precondition(previewButton(left, in: v, sent: false)!.minX > left.maxX)
  precondition(previewButton(right, in: v, sent: false) == nil)
  precondition(previewButton(left, in: v, sent: true) == nil)
  precondition(previewButton(v, in: v, sent: true) == nil)
  precondition(previewButton(right.offsetBy(dx: 0, dy: -75), in: v, sent: true) == nil)
  precondition(previewButton(right.offsetBy(dx: 40, dy: 0), in: v, sent: true) == nil)
  let node = AXUIElementCreateApplication(getpid())
  let otherNode = AXUIElementCreateSystemWide()
  precondition(exactSelection([otherNode, node], [node, otherNode]))
  precondition(!exactSelection([node], [otherNode, node]))
  precondition(!exactSelection([node, otherNode], [node, node]))
  precondition(!exactSelection([node, node], [node, otherNode]))
  func sample(_ box: CGRect, _ label: String) -> Target {
    Target(item: node, row: node, list: node, window: node, action: "Delete…",
      description: label, box: box)
  }
  precondition(right.contains(selectPoint(right, sent: true)))
  precondition(left.contains(selectPoint(left, sent: false)))
  let original = sample(right, "Item, 12:01")
  precondition(original.matches(sample(right, "Item, 12:01")))
  precondition(!original.matches(sample(right, "Other, 12:01")))
  precondition(!original.matches(sample(right.offsetBy(dx: 0, dy: 1), "Item, 12:01")))
  let screen = CGRect(x: -1280, y: 140, width: 1280, height: 800)
  let other = appKitRect(CGRect(x: -255, y: 90, width: 120, height: 110), top: 1000)
  precondition(other == CGRect(x: -255, y: 800, width: 120, height: 110))
  let size = CGSize(width: 372, height: 175)
  guard let origin = panelOrigin(size, screen: screen, avoiding: other, sent: true) else {
    fatalError("Cannot place review panel")
  }
  let panel = CGRect(origin: origin, size: size)
  precondition(screen.contains(panel) && !panel.intersects(other))
  precondition(panelOrigin(size, screen: screen, avoiding: .null, sent: false) != nil)
  precondition(panelOrigin(size, screen: screen, avoiding: screen, sent: true) == nil)
  print("Assist guards passed")
}

let arguments = Array(CommandLine.arguments.dropFirst())
// Only the explicit Request Auto button asks for broader access. The OS decides.
if arguments == ["--request-clicks"] {
  guard canControlMessages(), !CGPreflightPostEventAccess() else { exit(0) }
  #if compiler(>=6.4.4)
  if #available(macOS 27.3, *) {
    let options: [String: Any] = [
      kAXTrustedCheckOptionTargetBundleIdentifier as String: kAXTrustedCheckTargetAllApplications,
      kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true,
    ]
    _ = AXIsProcessTrustedWithOptions(options as CFDictionary)
    exit(0)
  }
  #endif
  _ = CGRequestPostEventAccess()
  exit(0)
}
if arguments == ["--check-access"] || arguments == ["--open-settings"] {
  if arguments == ["--open-settings"] {
    guard let settings = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"),
      NSWorkspace.shared.open(settings) else { exit(7) }
  }
  if canControlMessages() {
    if CGPreflightPostEventAccess() { print("group-clicks") }
    exit(0)
  }
  if #available(macOS 27.3, *) {
    print("System & App Protection Override   /   Add BubbleSift with + and choose only Messages.")
  } else {
    print("Privacy & Security > Accessibility   /   Add BubbleSift with + to enable UI Assist.")
  }
  exit(3)
}
if arguments == ["--probe"] {
  probe()
  exit(0)
}
if arguments == ["--self-test"] {
  selfTest()
  exit(0)
}
if arguments.count >= 3, arguments[0] == "--select-group" {
  let slots = arguments.dropFirst().compactMap { Slot($0) }
  guard slots.count == arguments.count - 1 else { exit(2) }
  selectGroup(slots)
}
if arguments.count == 3, arguments[0] == "--pick", ["Sent", "Received"].contains(arguments[1]),
  arguments[2].range(
    of: #"^[0-9]{4}-[0-9]{2}-[0-9]{2} ([01][0-9]|2[0-3]):[0-5][0-9]$"#, options: .regularExpression)
    != nil
{
  arm(arguments[2], arguments[1] == "Sent")
}
exit(2)
