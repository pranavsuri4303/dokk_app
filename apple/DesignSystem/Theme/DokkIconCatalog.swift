import CoreGraphics

public enum DokkIconName: String, CaseIterable, Sendable, Hashable {
    case plus
    case minus
    case x
    case check
    case search
    case chat
    case chatSquare
    case chevronLeft
    case chevronRight
    case chevronDown
    case chevronUp
    case user
    case settings
    case alert
    case alertTriangle
    case info
    case externalLink
    case logOut
    case menu
    case more
    case copy
    case trash
    case pencil
    case send
    case stop
    case paperclip
    case folder
    case file
    case fileText
    case loader
    case eye
    case eyeOff
    case lock
    case mail
    case key
    case globe
    case sun
    case moon
    case download
    case upload
    case refresh
    case home
    case terminal
    case code
    case bot
    case sparkles
    case wrench
    case link
    case image
    case mic
    case panelLeft
    case panelRight
    case circleX
    case circleCheck
    case arrowLeft
    case arrowRight
    case arrowDown
    case pin
    case bookmark
    case share
    case filter
    case sliders
    case database
    case wifi
    case wifiOff
}

public enum DokkIconNode: Sendable, Hashable {
    case path(String)
    case circle(cx: CGFloat, cy: CGFloat, r: CGFloat)
    case rect(x: CGFloat, y: CGFloat, width: CGFloat, height: CGFloat, rx: CGFloat, ry: CGFloat)
    case line(x1: CGFloat, y1: CGFloat, x2: CGFloat, y2: CGFloat)
    case ellipse(cx: CGFloat, cy: CGFloat, rx: CGFloat, ry: CGFloat)
}

public enum DokkIconCatalog {
    public static func nodes(for name: DokkIconName) -> [DokkIconNode] {
        switch name {
        case .plus:
            return [.path("M5 12h14"), .path("M12 5v14")]
        case .minus:
            return [.path("M5 12h14")]
        case .x:
            return [.path("M18 6 6 18"), .path("m6 6 12 12")]
        case .check:
            return [.path("M20 6 9 17l-5-5")]
        case .search:
            return [.path("m21 21-4.34-4.34"), .circle(cx: 11, cy: 11, r: 8)]
        case .chat:
            return [.path("M2.992 16.342a2 2 0 0 1 .094 1.167l-1.065 3.29a1 1 0 0 0 1.236 1.168l3.413-.998a2 2 0 0 1 1.099.092 10 10 0 1 0-4.777-4.719")]
        case .chatSquare:
            return [.path("M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z")]
        case .chevronLeft:
            return [.path("m15 18-6-6 6-6")]
        case .chevronRight:
            return [.path("m9 18 6-6-6-6")]
        case .chevronDown:
            return [.path("m6 9 6 6 6-6")]
        case .chevronUp:
            return [.path("m18 15-6-6-6 6")]
        case .user:
            return [.path("M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"), .circle(cx: 12, cy: 7, r: 4)]
        case .settings:
            return [.path("M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"), .circle(cx: 12, cy: 12, r: 3)]
        case .alert:
            return [.circle(cx: 12, cy: 12, r: 10), .line(x1: 12, y1: 8, x2: 12, y2: 12), .line(x1: 12, y1: 16, x2: 12.01, y2: 16)]
        case .alertTriangle:
            return [.path("m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"), .path("M12 9v4"), .path("M12 17h.01")]
        case .info:
            return [.circle(cx: 12, cy: 12, r: 10), .path("M12 16v-4"), .path("M12 8h.01")]
        case .externalLink:
            return [.path("M15 3h6v6"), .path("M10 14 21 3"), .path("M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6")]
        case .logOut:
            return [.path("m16 17 5-5-5-5"), .path("M21 12H9"), .path("M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4")]
        case .menu:
            return [.path("M4 5h16"), .path("M4 12h16"), .path("M4 19h16")]
        case .more:
            return [.circle(cx: 12, cy: 12, r: 1), .circle(cx: 19, cy: 12, r: 1), .circle(cx: 5, cy: 12, r: 1)]
        case .copy:
            return [.rect(x: 8, y: 8, width: 14, height: 14, rx: 2, ry: 2), .path("M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2")]
        case .trash:
            return [.path("M10 11v6"), .path("M14 11v6"), .path("M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"), .path("M3 6h18"), .path("M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2")]
        case .pencil:
            return [.path("M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"), .path("m15 5 4 4")]
        case .send:
            return [.path("m5 12 7-7 7 7"), .path("M12 19V5")]
        case .stop:
            return [.rect(x: 3, y: 3, width: 18, height: 18, rx: 2, ry: 2)]
        case .paperclip:
            return [.path("m16 6-8.414 8.586a2 2 0 0 0 2.829 2.829l8.414-8.586a4 4 0 1 0-5.657-5.657l-8.379 8.551a6 6 0 1 0 8.485 8.485l8.379-8.551")]
        case .folder:
            return [.path("M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z")]
        case .file:
            return [.path("M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"), .path("M14 2v5a1 1 0 0 0 1 1h5")]
        case .fileText:
            return [.path("M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"), .path("M14 2v5a1 1 0 0 0 1 1h5"), .path("M10 9H8"), .path("M16 13H8"), .path("M16 17H8")]
        case .loader:
            return [.path("M21 12a9 9 0 1 1-6.219-8.56")]
        case .eye:
            return [.path("M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"), .circle(cx: 12, cy: 12, r: 3)]
        case .eyeOff:
            return [.path("M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49"), .path("M14.084 14.158a3 3 0 0 1-4.242-4.242"), .path("M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"), .path("m2 2 20 20")]
        case .lock:
            return [.rect(x: 3, y: 11, width: 18, height: 11, rx: 2, ry: 2), .path("M7 11V7a5 5 0 0 1 10 0v4")]
        case .mail:
            return [.path("m22 7-8.991 5.727a2 2 0 0 1-2.009 0L2 7"), .rect(x: 2, y: 4, width: 20, height: 16, rx: 2, ry: 2)]
        case .key:
            return [.path("m2 21 9.6-9.6"), .path("m7.5 15.5 2.3 2.3a1 1 0 0 1 0 1.4l-2.1 2.1a1 1 0 0 1-1.4 0L4 19"), .circle(cx: 15.5, cy: 7.5, r: 5.5)]
        case .globe:
            return [.circle(cx: 12, cy: 12, r: 10), .path("M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"), .path("M2 12h20")]
        case .sun:
            return [.circle(cx: 12, cy: 12, r: 4), .path("M12 2v2"), .path("M12 20v2"), .path("m4.93 4.93 1.41 1.41"), .path("m17.66 17.66 1.41 1.41"), .path("M2 12h2"), .path("M20 12h2"), .path("m6.34 17.66-1.41 1.41"), .path("m19.07 4.93-1.41 1.41")]
        case .moon:
            return [.path("M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401")]
        case .download:
            return [.path("M12 15V3"), .path("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"), .path("m7 10 5 5 5-5")]
        case .upload:
            return [.path("M12 3v12"), .path("m17 8-5-5-5 5"), .path("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4")]
        case .refresh:
            return [.path("M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"), .path("M21 3v5h-5"), .path("M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"), .path("M8 16H3v5")]
        case .home:
            return [.path("M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"), .path("M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z")]
        case .terminal:
            return [.path("M12 19h8"), .path("m4 17 6-6-6-6")]
        case .code:
            return [.path("m16 18 6-6-6-6"), .path("m8 6-6 6 6 6")]
        case .bot:
            return [.path("M12 8V4H8"), .rect(x: 4, y: 8, width: 16, height: 12, rx: 2, ry: 2), .path("M2 14h2"), .path("M20 14h2"), .path("M15 13v2"), .path("M9 13v2")]
        case .sparkles:
            return [.path("M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"), .path("M20 2v4"), .path("M22 4h-4"), .circle(cx: 4, cy: 20, r: 2)]
        case .wrench:
            return [.path("M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z")]
        case .link:
            return [.path("m11 6 1.5-1.5a5 5 0 0 1 8.415 3.51A5 5 0 0 1 19.5 11.5L18 13"), .path("m13 18-1.5 1.5a5 5 0 0 1-8.415-3.51A5 5 0 0 1 4.5 12.5L6 11"), .path("m9 15 6-6")]
        case .image:
            return [.rect(x: 3, y: 3, width: 18, height: 18, rx: 2, ry: 2), .circle(cx: 9, cy: 9, r: 2), .path("m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21")]
        case .mic:
            return [.path("M12 19v3"), .path("M19 10v2a7 7 0 0 1-14 0v-2"), .rect(x: 9, y: 2, width: 6, height: 13, rx: 3, ry: 3)]
        case .panelLeft:
            return [.rect(x: 3, y: 3, width: 18, height: 18, rx: 2, ry: 2), .path("M9 3v18")]
        case .panelRight:
            return [.rect(x: 3, y: 3, width: 18, height: 18, rx: 2, ry: 2), .path("M15 3v18")]
        case .circleX:
            return [.circle(cx: 12, cy: 12, r: 10), .path("m15 9-6 6"), .path("m9 9 6 6")]
        case .circleCheck:
            return [.circle(cx: 12, cy: 12, r: 10), .path("m16 9-5.5 5.5L8 12")]
        case .arrowLeft:
            return [.path("m12 19-7-7 7-7"), .path("M19 12H5")]
        case .arrowRight:
            return [.path("M5 12h14"), .path("m12 5 7 7-7 7")]
        case .arrowDown:
            return [.path("M12 5v14"), .path("m19 12-7 7-7-7")]
        case .pin:
            return [.path("M12 17v5"), .path("M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z")]
        case .bookmark:
            return [.path("M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z")]
        case .share:
            return [.path("M12 2v13"), .path("m16 6-4-4-4 4"), .path("M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8")]
        case .filter:
            return [.path("M10 20a1 1 0 0 0 .553.895l2 1A1 1 0 0 0 14 21v-7a2 2 0 0 1 .517-1.341L21.74 4.67A1 1 0 0 0 21 3H3a1 1 0 0 0-.742 1.67l7.225 7.989A2 2 0 0 1 10 14z")]
        case .sliders:
            return [.path("M10 5H3"), .path("M12 19H3"), .path("M14 3v4"), .path("M16 17v4"), .path("M21 12h-9"), .path("M21 19h-5"), .path("M21 5h-7"), .path("M8 10v4"), .path("M8 12H3")]
        case .database:
            return [.ellipse(cx: 12, cy: 5, rx: 9, ry: 3), .path("M3 5v14a9 3 0 0 0 18 0V5"), .path("M3 12a9 3 0 0 0 18 0")]
        case .wifi:
            return [.path("M12 20h.01"), .path("M2 8.82a15 15 0 0 1 20 0"), .path("M5 12.859a10 10 0 0 1 14 0"), .path("M8.5 16.429a5 5 0 0 1 7 0")]
        case .wifiOff:
            return [.path("M12 20h.01"), .path("M8.5 16.429a5 5 0 0 1 7 0"), .path("M5 12.859a10 10 0 0 1 5.17-2.69"), .path("M19 12.859a10 10 0 0 0-2.007-1.523"), .path("M2 8.82a15 15 0 0 1 4.177-2.643"), .path("M22 8.82a15 15 0 0 0-11.288-3.764"), .path("m2 2 20 20")]
        }
    }
}
