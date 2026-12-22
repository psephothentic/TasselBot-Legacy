import Foundation

struct MarkdownDocument {
    struct Block {
        enum Content {
            case text(AttributedString, heading: Int?)
            case code(String, language: String?)
            case table(Table)
            case divider
        }

        var content: Content
        var listDepth = 0
        var listMarker: String?
        var quoteDepth = 0
    }

    struct Table {
        let columns: [PresentationIntent.TableColumn]
        var rows: [Row] = []

        struct Row {
            let header: Bool
            var cells: [AttributedString]
        }
    }

    let blocks: [Block]

    init(_ source: String) {
        guard let parsed = try? AttributedString(markdown: source), !parsed.characters.isEmpty else {
            blocks = source.isEmpty ? [] : [Block(content: .text(AttributedString(source), heading: nil))]
            return
        }

        var fragments: [Fragment] = []
        for run in parsed.runs {
            let components = run.presentationIntent?.components ?? []
            var text = AttributedString(parsed[run.range])
            text.presentationIntent = nil
            // A reply may link to a webpage. Local files and custom URL
            // handlers are outside the conversation's interaction scope.
            if let url = run.link, !["http", "https"].contains(url.scheme?.lowercased() ?? "") {
                text.link = nil
            }
            text.imageURL = nil
            if let last = fragments.indices.last,
               fragments[last].components.first?.identity == components.first?.identity {
                fragments[last].text.append(text)
            } else {
                fragments.append(Fragment(components: components, text: text))
            }
        }

        var result: [Block] = []
        var listedItems: Set<Int> = []
        var tableID: Int?
        var tableRowID: Int?
        for fragment in fragments {
            let context = fragment.context
            if let cell = fragment.tableCell {
                if tableID != cell.tableID {
                    result.append(context.block(.table(Table(columns: cell.columns)), listedItems: &listedItems))
                    tableID = cell.tableID
                    tableRowID = nil
                }
                if let index = result.indices.last, case var .table(table) = result[index].content {
                    if tableRowID != cell.rowID {
                        table.rows.append(Table.Row(header: cell.header, cells: Array(repeating: AttributedString(), count: table.columns.count)))
                        tableRowID = cell.rowID
                    }
                    if let row = table.rows.indices.last, table.rows[row].cells.indices.contains(cell.column) {
                        table.rows[row].cells[cell.column] = fragment.text
                    }
                    result[index].content = .table(table)
                }
            } else {
                tableID = nil
                let content: Block.Content
                switch fragment.components.first?.kind {
                case let .header(level):
                    content = .text(fragment.text, heading: level)
                case let .codeBlock(language):
                    var code = String(fragment.text.characters)
                    if code.hasSuffix("\n") { code.removeLast() }
                    content = .code(code, language: language)
                case .thematicBreak:
                    content = .divider
                default:
                    content = .text(fragment.text, heading: nil)
                }
                result.append(context.block(content, listedItems: &listedItems))
            }
        }
        blocks = result
    }

    private struct Fragment {
        let components: [PresentationIntent.IntentType]
        var text: AttributedString

        var context: BlockContext {
            var result = BlockContext()
            for component in components {
                switch component.kind {
                case let .listItem(ordinal):
                    result.listDepth += 1
                    if result.item == nil {
                        result.item = component.identity
                        result.ordinal = ordinal
                    }
                case .orderedList:
                    if result.ordered == nil { result.ordered = true }
                case .unorderedList:
                    if result.ordered == nil { result.ordered = false }
                case .blockQuote:
                    result.quoteDepth += 1
                default:
                    break
                }
            }
            return result
        }

        var tableCell: TableCell? {
            guard case let .tableCell(column) = components.first?.kind,
                  components.count >= 3 else { return nil }
            let row = components[1]
            let table = components[2]
            guard case let .table(columns) = table.kind else { return nil }
            let header: Bool
            switch row.kind {
            case .tableHeaderRow: header = true
            case .tableRow: header = false
            default: return nil
            }
            return TableCell(tableID: table.identity, rowID: row.identity, columns: columns, column: column, header: header)
        }
    }

    private struct TableCell {
        let tableID: Int
        let rowID: Int
        let columns: [PresentationIntent.TableColumn]
        let column: Int
        let header: Bool
    }

    private struct BlockContext {
        var item: Int?
        var ordinal = 1
        var ordered: Bool?
        var listDepth = 0
        var quoteDepth = 0

        func block(_ content: Block.Content, listedItems: inout Set<Int>) -> Block {
            let marker = item.flatMap { id -> String? in
                guard listedItems.insert(id).inserted else { return nil }
                return ordered == true ? "\(ordinal)." : "•"
            }
            return Block(content: content, listDepth: listDepth, listMarker: marker, quoteDepth: quoteDepth)
        }
    }
}
