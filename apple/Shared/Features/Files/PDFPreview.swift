import DokkDesignSystem
import PDFKit
import SwiftUI

#if canImport(UIKit)
    import UIKit

    /// PDFKit-backed preview for a PDF document's raw bytes.
    struct PDFPreview: UIViewRepresentable {
        let data: Data

        func makeUIView(context _: Context) -> PDFView {
            let view = PDFView()
            view.autoScales = true
            view.backgroundColor = .clear
            return view
        }

        func updateUIView(_ view: PDFView, context _: Context) {
            view.document = PDFDocument(data: data)
        }
    }
#elseif canImport(AppKit)
    import AppKit

    /// PDFKit-backed preview for a PDF document's raw bytes.
    struct PDFPreview: NSViewRepresentable {
        let data: Data

        func makeNSView(context _: Context) -> PDFView {
            let view = PDFView()
            view.autoScales = true
            return view
        }

        func updateNSView(_ view: PDFView, context _: Context) {
            view.document = PDFDocument(data: data)
        }
    }
#endif
