import CoreGraphics
import SwiftUI

enum DokkSVGPath {
    static func make(_ data: String) -> Path {
        var parser = Parser(data)
        return parser.parse()
    }

    private struct Parser {
        private let chars: [Character]
        private var index = 0
        private var path = Path()
        private var current = CGPoint.zero
        private var start = CGPoint.zero
        private var lastCubic: CGPoint?
        private var lastQuad: CGPoint?
        private var lastCommand: Character = "M"

        init(_ data: String) {
            chars = Array(data)
        }

        mutating func parse() -> Path {
            while true {
                skipSeparators()
                guard index < chars.count else { break }
                let command: Character
                if chars[index].isLetter {
                    command = chars[index]
                    index += 1
                } else if lastCommand == "M" {
                    command = "L"
                } else if lastCommand == "m" {
                    command = "l"
                } else {
                    command = lastCommand
                }
                apply(command)
                lastCommand = command
            }
            return path
        }

        private mutating func apply(_ command: Character) {
            let relative = command.isLowercase
            switch command {
            case "M", "m":
                let point = readPoint(relative: relative)
                path.move(to: point)
                current = point
                start = point
                lastCubic = nil
                lastQuad = nil
            case "L", "l":
                let point = readPoint(relative: relative)
                path.addLine(to: point)
                current = point
                lastCubic = nil
                lastQuad = nil
            case "H", "h":
                let x = readNumber()
                let point = CGPoint(x: relative ? current.x + x : x, y: current.y)
                path.addLine(to: point)
                current = point
                lastCubic = nil
                lastQuad = nil
            case "V", "v":
                let y = readNumber()
                let point = CGPoint(x: current.x, y: relative ? current.y + y : y)
                path.addLine(to: point)
                current = point
                lastCubic = nil
                lastQuad = nil
            case "C", "c":
                let c1 = readPoint(relative: relative)
                let c2 = readPoint(relative: relative)
                let point = readPoint(relative: relative)
                path.addCurve(to: point, control1: c1, control2: c2)
                current = point
                lastCubic = c2
                lastQuad = nil
            case "S", "s":
                let c1 = reflected(lastCubic)
                let c2 = readPoint(relative: relative)
                let point = readPoint(relative: relative)
                path.addCurve(to: point, control1: c1, control2: c2)
                current = point
                lastCubic = c2
                lastQuad = nil
            case "Q", "q":
                let control = readPoint(relative: relative)
                let point = readPoint(relative: relative)
                path.addQuadCurve(to: point, control: control)
                current = point
                lastQuad = control
                lastCubic = nil
            case "T", "t":
                let control = reflected(lastQuad)
                let point = readPoint(relative: relative)
                path.addQuadCurve(to: point, control: control)
                current = point
                lastQuad = control
                lastCubic = nil
            case "A", "a":
                addArc(relative: relative)
            case "Z", "z":
                path.closeSubpath()
                current = start
                lastCubic = nil
                lastQuad = nil
            default:
                break
            }
        }

        private mutating func addArc(relative: Bool) {
            let rx = abs(readNumber())
            let ry = abs(readNumber())
            let rotation = readNumber() * .pi / 180
            let large = readFlag()
            let sweep = readFlag()
            let end = readPoint(relative: relative)
            appendArc(rx: rx, ry: ry, rotation: rotation, large: large, sweep: sweep, end: end)
            current = end
            lastCubic = nil
            lastQuad = nil
        }

        private mutating func appendArc(
            rx: CGFloat,
            ry: CGFloat,
            rotation: CGFloat,
            large: Bool,
            sweep: Bool,
            end: CGPoint
        ) {
            if rx == 0 || ry == 0 || (current.x == end.x && current.y == end.y) {
                path.addLine(to: end)
                return
            }
            let cosA = cos(rotation)
            let sinA = sin(rotation)
            let dx = (current.x - end.x) / 2
            let dy = (current.y - end.y) / 2
            let x1 = cosA * dx + sinA * dy
            let y1 = -sinA * dx + cosA * dy
            var rx = rx
            var ry = ry
            let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry)
            if lambda > 1 {
                let scale = sqrt(lambda)
                rx *= scale
                ry *= scale
            }
            let rxSq = rx * rx
            let rySq = ry * ry
            let x1Sq = x1 * x1
            let y1Sq = y1 * y1
            var radicand = (rxSq * rySq - rxSq * y1Sq - rySq * x1Sq) / (rxSq * y1Sq + rySq * x1Sq)
            if radicand < 0 { radicand = 0 }
            var coef = sqrt(radicand)
            if large == sweep { coef = -coef }
            let cx1 = coef * (rx * y1) / ry
            let cy1 = coef * -(ry * x1) / rx
            let cx = cosA * cx1 - sinA * cy1 + (current.x + end.x) / 2
            let cy = sinA * cx1 + cosA * cy1 + (current.y + end.y) / 2
            let startVector = CGPoint(x: (x1 - cx1) / rx, y: (y1 - cy1) / ry)
            let endVector = CGPoint(x: (-x1 - cx1) / rx, y: (-y1 - cy1) / ry)
            var startAngle = atan2(startVector.y, startVector.x)
            var delta = atan2(
                startVector.x * endVector.y - startVector.y * endVector.x,
                startVector.x * endVector.x + startVector.y * endVector.y
            )
            if !sweep && delta > 0 { delta -= 2 * .pi }
            if sweep && delta < 0 { delta += 2 * .pi }
            let segments = max(1, Int(ceil(abs(delta) / (.pi / 2))))
            let step = delta / CGFloat(segments)
            for _ in 0..<segments {
                addArcSegment(
                    cx: cx, cy: cy, rx: rx, ry: ry, rotation: rotation,
                    startAngle: startAngle, delta: step
                )
                startAngle += step
            }
        }

        private mutating func addArcSegment(
            cx: CGFloat,
            cy: CGFloat,
            rx: CGFloat,
            ry: CGFloat,
            rotation: CGFloat,
            startAngle: CGFloat,
            delta: CGFloat
        ) {
            let alpha = sin(delta) * (sqrt(4 + 3 * pow(tan(delta / 2), 2)) - 1) / 3
            let cosA = cos(rotation)
            let sinA = sin(rotation)
            func map(_ angle: CGFloat) -> (CGPoint, CGPoint) {
                let cosT = cos(angle)
                let sinT = sin(angle)
                let point = CGPoint(
                    x: cx + rx * cosT * cosA - ry * sinT * sinA,
                    y: cy + rx * cosT * sinA + ry * sinT * cosA
                )
                let derivative = CGPoint(
                    x: -rx * sinT * cosA - ry * cosT * sinA,
                    y: -rx * sinT * sinA + ry * cosT * cosA
                )
                return (point, derivative)
            }
            let (p1, d1) = map(startAngle)
            let (p2, d2) = map(startAngle + delta)
            path.addCurve(
                to: p2,
                control1: CGPoint(x: p1.x + alpha * d1.x, y: p1.y + alpha * d1.y),
                control2: CGPoint(x: p2.x - alpha * d2.x, y: p2.y - alpha * d2.y)
            )
        }

        private func reflected(_ control: CGPoint?) -> CGPoint {
            guard let control else { return current }
            return CGPoint(x: 2 * current.x - control.x, y: 2 * current.y - control.y)
        }

        private mutating func readPoint(relative: Bool) -> CGPoint {
            let x = readNumber()
            let y = readNumber()
            if relative {
                return CGPoint(x: current.x + x, y: current.y + y)
            }
            return CGPoint(x: x, y: y)
        }

        private mutating func readFlag() -> Bool {
            skipSeparators()
            guard index < chars.count else { return false }
            let flag = chars[index] == "1"
            index += 1
            return flag
        }

        private mutating func readNumber() -> CGFloat {
            skipSeparators()
            let startIndex = index
            if index < chars.count, chars[index] == "+" || chars[index] == "-" {
                index += 1
            }
            while index < chars.count, chars[index].isNumber { index += 1 }
            if index < chars.count, chars[index] == "." {
                index += 1
                while index < chars.count, chars[index].isNumber { index += 1 }
            }
            if index < chars.count, chars[index] == "e" || chars[index] == "E" {
                index += 1
                if index < chars.count, chars[index] == "+" || chars[index] == "-" {
                    index += 1
                }
                while index < chars.count, chars[index].isNumber { index += 1 }
            }
            let raw = String(chars[startIndex..<index])
            return CGFloat(Double(raw) ?? 0)
        }

        private mutating func skipSeparators() {
            while index < chars.count {
                let ch = chars[index]
                if ch == "," || ch.isWhitespace {
                    index += 1
                } else {
                    break
                }
            }
        }
    }
}
