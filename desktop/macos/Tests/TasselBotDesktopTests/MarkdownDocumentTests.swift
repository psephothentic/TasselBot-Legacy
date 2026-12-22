import Foundation
import Testing
@testable import TasselBotDesktop

struct MarkdownDocumentTests {
    @Test func headingsInlineEmphasisAndNestedListNumberingSurviveParsing() throws {
        let document = MarkdownDocument("""
        # Review

        3. **Check** the log
           - Keep `stdout`
           - Record [evidence](https://example.com)
        4. Publish
        """)
        #expect(document.blocks.count == 5)
        let heading = try #require(document.blocks.first)
        guard case let .text(label, level) = heading.content else {
            Issue.record("Expected a text heading")
            return
        }
        #expect(level == 1)
        #expect(String(label.characters) == "Review")
        #expect(document.blocks.map(\.listDepth) == [0, 1, 2, 2, 1])
        #expect(document.blocks.compactMap(\.listMarker) == ["3.", "•", "•", "4."])
        let first = try #require(document.blocks.dropFirst().first)
        guard case let .text(text, _) = first.content else {
            Issue.record("Expected styled list item")
            return
        }
        #expect(text.runs.contains { $0.inlinePresentationIntent?.contains(.stronglyEmphasized) == true })
    }

    @Test func tablesKeepColumnAlignmentEscapedPipesAndEmptyCells() throws {
        let document = MarkdownDocument("""
        | Area | Notes | Count |
        | :--- | :---: | ---: |
        | **UI** | A \\| B | 3 |
        | IPC | | 0 |
        """)
        let block = try #require(document.blocks.first)
        guard case let .table(table) = block.content else {
            Issue.record("Expected a table")
            return
        }
        #expect(table.columns.map(\.alignment) == [.left, .center, .right])
        #expect(table.rows.map(\.header) == [true, false, false])
        #expect(table.rows.map { $0.cells.map { String($0.characters) } } == [
            ["Area", "Notes", "Count"], ["UI", "A | B", "3"], ["IPC", "", "0"],
        ])
    }

    @Test func fencesKeepLiteralBackticksAndPreserveIndentation() throws {
        let document = MarkdownDocument("""
        ````swift
        let marker = "```"
            verify(marker)
        ````

        ~~~sh
        printf '%s\\n' hi
        ~~~
        """)
        let code = document.blocks.compactMap { block -> (String, String?)? in
            if case let .code(value, language) = block.content { return (value, language) }
            return nil
        }
        #expect(code.map { $0.0 } == ["let marker = \"```\"\n    verify(marker)", "printf '%s\\n' hi"])
        #expect(code.map { $0.1 } == ["swift", "sh"])
    }

    @Test func localAndCustomURLHandlersAreRemovedWhileWebLinksRemain() throws {
        let document = MarkdownDocument("[open](https://example.com), [file](file:///tmp/demo), [custom](custom:run)")
        let block = try #require(document.blocks.first)
        guard case let .text(text, _) = block.content else {
            Issue.record("Expected inline text")
            return
        }
        #expect(text.runs.compactMap(\.link).map(\.scheme) == ["https"])
        #expect(String(text.characters) == "open, file, custom")
    }
}
