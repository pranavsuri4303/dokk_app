import DokkCore
import DokkDesignSystem
import Foundation

// The generated UniFFI types (DokkModel, DokkChat, DokkMessage) are Equatable +
// Hashable but not Identifiable. SwiftUI ForEach requires Identifiable. These
// extensions add conformance without touching the generated file. @retroactive
// is unnecessary because DokkCore lives in the same SwiftPM package (DokkApple).

extension DokkModel: Identifiable {}
extension DokkChat: Identifiable {}
extension DokkMessage: Identifiable {}
