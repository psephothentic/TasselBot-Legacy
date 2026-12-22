import AppKit
import SwiftUI

struct MarkdownReply: View, Equatable {
    let source: String

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            ForEach(Array(MarkdownDocument(source).blocks.enumerated()), id: \.offset) { _, block in
                blockView(block)
            }
        }
        .textSelection(.enabled)
    }

    private func blockView(_ block: MarkdownDocument.Block) -> some View {
        HStack(alignment: .top, spacing: 8) {
            if block.listDepth > 0 {
                Text(block.listMarker ?? "")
                    .monospacedDigit()
                    .frame(minWidth: 20, alignment: .trailing)
                    .accessibilityHidden(block.listMarker == nil)
            }
            content(block.content)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.leading, block.quoteDepth > 0 ? 11 : 0)
        .overlay(alignment: .leading) {
            if block.quoteDepth > 0 {
                RoundedRectangle(cornerRadius: 2)
                    .fill(.tertiary)
                    .frame(width: 3)
                    .accessibilityHidden(true)
            }
        }
        .padding(.leading, CGFloat(max(0, block.listDepth - 1) + max(0, block.quoteDepth - 1)) * 16)
    }

    @ViewBuilder
    private func content(_ block: MarkdownDocument.Block.Content) -> some View {
        switch block {
        case let .text(text, heading: .some(level)):
            Text(text)
                .font(level <= 2 ? .title3.weight(.semibold) : .headline)
                .accessibilityAddTraits(.isHeader)
        case let .text(text, heading: nil):
            Text(text).fixedSize(horizontal: false, vertical: true)
        case let .code(code, language):
            CodeBlock(code: code, language: language)
        case let .table(table):
            ReplyTable(table: table)
        case .divider:
            Divider().accessibilityHidden(true)
        }
    }
}

private struct CodeBlock: View {
    let code: String
    let language: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(language ?? "Code")
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                    .accessibilityLabel(language.map { "\($0) code block" } ?? "Code block")
                Spacer()
                Button("Copy Code", systemImage: "doc.on.doc") {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(code, forType: .string)
                }
                .buttonStyle(.borderless)
                .labelStyle(.iconOnly)
                .accessibilityLabel("Copy code")
                .help("Copy code")
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            Divider()
            ScrollView(.horizontal) {
                Text(verbatim: code)
                    .font(.system(.body, design: .monospaced))
                    .fixedSize(horizontal: true, vertical: false)
                    .padding(10)
            }
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityLabel("Code contents")
        }
        .background(.quaternary.opacity(0.6), in: RoundedRectangle(cornerRadius: DesktopLayout.corner))
    }
}

private struct ReplyTable: View {
    let table: MarkdownDocument.Table

    var body: some View {
        ScrollView(.horizontal) {
            Grid(alignment: .topLeading, horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach(Array(table.rows.enumerated()), id: \.offset) { index, row in
                    GridRow {
                        ForEach(row.cells.indices, id: \.self) { column in
                            let cell = row.cells[column]
                            Text(cell.characters.isEmpty ? AttributedString("–") : cell)
                                .font(row.header ? .subheadline.weight(.semibold) : .subheadline)
                                .fixedSize(horizontal: false, vertical: true)
                                .frame(minWidth: 72, maxWidth: 240, alignment: horizontalAlignment(column))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 7)
                                .accessibilityAddTraits(row.header ? .isHeader : [])
                                .accessibilityLabel(cellLabel(cell, column: column, header: row.header))
                        }
                    }
                    .background(index.isMultiple(of: 2) ? Color.primary.opacity(0.06) : Color.clear)
                }
            }
            .fixedSize(horizontal: true, vertical: false)
        }
        .fixedSize(horizontal: false, vertical: true)
        .overlay(RoundedRectangle(cornerRadius: DesktopLayout.corner).strokeBorder(.quaternary))
        .clipShape(RoundedRectangle(cornerRadius: DesktopLayout.corner))
        .accessibilityLabel("Table")
    }

    private func horizontalAlignment(_ column: Int) -> Alignment {
        switch table.columns[column].alignment {
        case .right: return .topTrailing
        case .center: return .top
        default: return .topLeading
        }
    }

    private func cellLabel(_ cell: AttributedString, column: Int, header: Bool) -> String {
        let value = cell.characters.isEmpty ? "Empty" : String(cell.characters)
        if !header, let headings = table.rows.first(where: \.header), !headings.cells[column].characters.isEmpty {
            return "\(String(headings.cells[column].characters)): \(value)"
        }
        return value
    }
}
