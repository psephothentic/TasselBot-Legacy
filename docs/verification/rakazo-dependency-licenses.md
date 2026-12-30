# Rakazo frontend dependency and license inventory

Inventory source: `desktop/tauri-prototype/package-lock.json`, generated on 2026-12-26 for pinned Rakazo revision `bc27b42d7e90795f964dedb69f84bbfe762c6af0`. The lockfile is authoritative for resolved versions. This inventory covers the Tauri frontend's direct npm dependencies and the complete resolved lock graph.

## Direct dependencies

| Package | Resolved version | License | Use |
| --- | ---: | --- | --- |
| `@base-ui/react` | 1.9.0 | MIT | Dialog, menu, popover, and focus behavior |
| `@tauri-apps/api` | 2.13.0 | Apache-2.0 OR MIT | Typed commands and runtime events |
| `class-variance-authority` | 0.7.1 | Apache-2.0 | Rakazo component variants |
| `clsx` | 2.1.1 | MIT | Rakazo class composition |
| `katex` | 0.19.1 | MIT | Math rendering |
| `linkify-it` | 5.0.2 | MIT | Text link parsing |
| `lucide-react` | 1.96.0 | ISC | UI icons |
| `mdast-util-from-markdown` | 2.1.0 | MIT | Markdown parsing support |
| `mermaid` | 11.17.2 | MIT | Lazy, safe Mermaid diagrams |
| `micromark-util-types` | 2.0.3 | MIT | Markdown parser types |
| `prism-react-renderer` | 2.4.1 | MIT | Code syntax rendering |
| `react` | 19.3.1 | MIT | Frontend runtime |
| `react-dom` | 19.3.1 | MIT | Frontend DOM renderer |
| `react-markdown` | 10.1.0 | MIT | Rakazo Markdown rendering |
| `remark-breaks` | 4.0.0 | MIT | Markdown line breaks |
| `remark-gfm` | 4.0.1 | MIT | Tables and other GFM syntax |
| `remark-math` | 6.0.0 | MIT | Math Markdown syntax |
| `remark-parse` | 11.0.0 | MIT | Markdown parsing |
| `tailwind-merge` | 3.7.3 | MIT | Rakazo utility-class conflict resolution |
| `tailwindcss` | 4.3.5 | MIT | Rakazo source styles |
| `tldts` | 7.6.9 | MIT | Domain parsing in Markdown link handling |
| `tw-animate-css` | 1.5.0 | MIT | Rakazo component transition utilities |
| `unified` | 11.0.5 | MIT | Markdown processing pipeline |
| `zod` | 4.6.7 | MIT | Rakazo UI validation helpers |
| `@tailwindcss/vite` | 4.3.5 | MIT | Development/build integration |
| `@tauri-apps/cli` | 2.13.1 | Apache-2.0 OR MIT | Desktop packaging |
| `@types/react` | 19.3.4 | MIT | TypeScript types |
| `@types/react-dom` | 19.3.0 | MIT | TypeScript types |
| `@vitejs/plugin-react` | 6.4.0 | MIT | Development/build integration |
| `typescript` | 7.1.2 | Apache-2.0 | Type checking |
| `vite` | 8.4.5 | MIT | Development/build tool |

## Resolved transitive licenses

The lockfile contains 357 package entries. SPDX metadata reports 259 MIT, 25 Apache-2.0, 13 Apache-2.0 OR MIT, 36 ISC, 7 BSD-3-Clause, 1 0BSD, 1 BlueOak-1.0.0, 12 MPL-2.0, 1 MPL-2.0 OR Apache-2.0, and 1 Unlicense. `khroma` omits an SPDX field in its package manifest; its included `license` file states MIT, so the effective MIT count is 260 after manual inspection. The resolved graph includes no proprietary font or image asset package.

## Security audit and override

Rakazo's pinned Markdown graph allowed Mermaid and `micromark-extension-math` to install KaTeX 0.16.47 alongside TasselBot's direct KaTeX 0.19.1. `npm audit` reported four low-severity findings for the older copies, including the KaTeX trust-restriction advisory. TasselBot's direct rendering already uses `trust: false`; the lockfile now applies a narrow `katex: 0.19.1` override so the direct, Mermaid, and math-extension consumers share the patched version. The install tree was checked with `npm ls katex --all --depth=5`; the final audit is recorded in the verification report.

## Assets and attribution

Rakazo source is Apache-2.0 and retains its upstream `LICENSE` and `NOTICE` in `desktop/tauri-prototype/src/vendor/rakazo/`. Vendored code files name the pinned revision. No Grok Bot screenshot, recording, logo, or other proprietary asset is packaged. The app continues to use its existing TasselBot icon and source-rendered Rakazo avatars. Lucide icons retain their ISC license through the package dependency.
