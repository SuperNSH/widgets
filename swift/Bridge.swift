import Foundation
import WidgetKit

@_cdecl("nsh_widgets_reload_kind")
public func nsh_widgets_reload_kind(_ kind: UnsafePointer<CChar>) {
    WidgetCenter.shared.reloadTimelines(ofKind: String(cString: kind))
    #if os(iOS)
    if #available(iOS 18.0, *) { ControlCenter.shared.reloadAllControls() }
    #endif
}

@_cdecl("nsh_widgets_reload_all")
public func nsh_widgets_reload_all() {
    WidgetCenter.shared.reloadAllTimelines()
}

@_cdecl("nsh_widgets_container_path")
public func nsh_widgets_container_path(_ group: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    guard let url = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: String(cString: group)) else { return nil }
    return strdup(url.path)
}

@_cdecl("nsh_widgets_info_group")
public func nsh_widgets_info_group() -> UnsafeMutablePointer<CChar>? {
    guard let group = Bundle.main.object(forInfoDictionaryKey: "NshWidgetsAppGroup") as? String, !group.isEmpty else { return nil }
    return strdup(group)
}

private let changeQueue = DispatchQueue(label: "nsh.widgets.changes")
private var changeCount = 0
private var observing = Set<String>()

@_cdecl("nsh_widgets_observe")
public func nsh_widgets_observe(_ name: UnsafePointer<CChar>) {
    let key = String(cString: name)
    guard changeQueue.sync(execute: { observing.insert(key).inserted }) else { return }
    CFNotificationCenterAddObserver(CFNotificationCenterGetDarwinNotifyCenter(), nil, { _, _, _, _, _ in
        changeQueue.sync { changeCount += 1 }
    }, key as CFString, nil, .deliverImmediately)
}

@_cdecl("nsh_widgets_change_count")
public func nsh_widgets_change_count() -> Int {
    changeQueue.sync { changeCount }
}

#if os(iOS) && canImport(ActivityKit)
@_weakLinked import ActivityKit

struct NshActivityAttributes: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        var data: String
    }
    var kind: String
}
#endif

@_cdecl("nsh_widgets_activity_start")
public func nsh_widgets_activity_start(_ kind: UnsafePointer<CChar>, _ data: UnsafePointer<CChar>) -> Int32 {
    #if os(iOS) && canImport(ActivityKit)
    if #available(iOS 16.2, *) {
        guard ActivityAuthorizationInfo().areActivitiesEnabled else { return 2 }
        let (k, d) = (String(cString: kind), String(cString: data))
        for a in Activity<NshActivityAttributes>.activities where a.attributes.kind == k {
            Task { await a.end(nil, dismissalPolicy: .immediate) }
        }
        do {
            _ = try Activity.request(attributes: NshActivityAttributes(kind: k),
                                     content: .init(state: .init(data: d), staleDate: nil), pushType: nil)
            return 0
        } catch {
            return 3
        }
    }
    #endif
    return 1
}

@_cdecl("nsh_widgets_activity_update")
public func nsh_widgets_activity_update(_ kind: UnsafePointer<CChar>, _ data: UnsafePointer<CChar>) -> Int32 {
    #if os(iOS) && canImport(ActivityKit)
    if #available(iOS 16.2, *) {
        let (k, d) = (String(cString: kind), String(cString: data))
        let running = Activity<NshActivityAttributes>.activities.filter { $0.attributes.kind == k }
        guard !running.isEmpty else { return 4 }
        for a in running { Task { await a.update(.init(state: .init(data: d), staleDate: nil)) } }
        return 0
    }
    #endif
    return 1
}

@_cdecl("nsh_widgets_activity_end")
public func nsh_widgets_activity_end(_ kind: UnsafePointer<CChar>) -> Int32 {
    #if os(iOS) && canImport(ActivityKit)
    if #available(iOS 16.2, *) {
        let k = String(cString: kind)
        for a in Activity<NshActivityAttributes>.activities where a.attributes.kind == k {
            Task { await a.end(nil, dismissalPolicy: .immediate) }
        }
        return 0
    }
    #endif
    return 1
}
