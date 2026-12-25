---
name: dokk-swiftui
description: Dokk SwiftUI rules for macOS and iOS. Use when writing or reviewing SwiftUI in apple/. Complements generic SwiftUI skills with Dokk tokens, UniFFI, and dark native chrome.
paths:
  - "apple/**/*.swift"
---

# Dokk SwiftUI

Read `apple/AGENTS.md` first. Deployment targets: macOS 26, iOS 26. Use current macOS 26 and iOS 26 APIs. Do not apply APIs newer than the installed SDK.

## Must

- Tokens from `DokkTheme` only.
- Dark via `.preferredColorScheme(.dark)` and dynamic palette colors.
- Native navigation: `NavigationSplitView`, `List(.sidebar)`, `.searchable`.
- View models `@Observable`, protocol-injected, Swift Testing.
- UniFFI callbacks hop to `@MainActor` before touching UI state.
- One public view or model per file.

## Must not

- Hardcoded `Color(...)`, padding, or `.font(.system(size:))`.
- Hand-written FFI declarations.
- Client-side tool/RAG/agent orchestration.
- UIKit/AppKit escapes unless SwiftUI cannot express the control.

## Review extras

If a generic SwiftUI skill is available (`swiftui-pro`), use it for API/a11y/performance, then apply this file for Dokk constraints. Project rules win on conflict.
