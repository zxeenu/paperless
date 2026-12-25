# Dhivehi Audit Trail with Typst — Design Note

Paperless, 13 Dec 2026 (reviewed against the code 15 Dec 2026). Built on 19 Dec 2026 behind the per-organization `typst_audit_trail` flag, now on by default: see "The signed copy" in `docs/features.md` for what it does. The drawn trail (`signing::audit_trail`) stays for organizations without the flag.

**As built:**

- **Layout:** `audit_trail.mode` decides it per organization. `both` means two separate, complete trails, one in English and then one in the chosen language, not side by side or stacked labels.
- **Content:** the same as the drawn trail. Rejection reasons are included, as plain text; rich-text comments remain a later feature.
- **Fonts:** MV Faseyha regular and bold for Thaana, Faruma as a fallback, and Noto Sans for Latin, all committed under `resources/fonts`. Confirm Faseyha's licence allows embedding before signed copies rely on it.
- **Thaana copy and search:** Typst draws each letter and its fili separately and gives both the cluster's text, so `typeset::split_thaana_clusters` remaps them, as the drawn trail does.
- **Wording:** in `signing::wording`, a first draft of the Dhivehi that still needs review (Languages in `TODO.md`).

The rest of this note is the original proposal.

---

## Why

- **It sets Paperless apart locally.** An audit trail in Dhivehi suits Maldivian organizations and government-facing work.
- **It's core, not an extra.** The audit trail is part of every signed copy, so this replaces a component rather than adding a feature.
- **It's cheaper now.** Switch formats before any pilot organization has signed copies in the current layout.
- **Typst handles layout.** It has paragraphs, tables, RTL text, styling and rich text, all of which would take far longer to build by hand on top of `fonts.rs`.

## What each tool does

| Tool                      | Job                                                                                                                             | Why                                                         |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| **lopdf**                 | Everything that touches the uploaded original: signature stamps, text and date boxes, stripping active content, appending pages | Edits existing PDFs and keeps the original's objects intact |
| **`fonts.rs`** (existing) | Shaping text stamped onto the original pages (Thaana via rustybuzz + unicode-bidi)                                              | Already works and is tested                                 |
| **Typst**                 | Generating the audit-trail pages from scratch                                                                                   | Does layout; can't edit existing PDFs                       |

**Flow:** original PDF → lopdf stamps signatures → Typst renders the audit-trail pages → lopdf appends them → signed copy. All of it runs in the signing sandbox (`paperless sandbox:sign`, see Upload sandbox in `docs/features.md`), as `signing::render` does now.

**Appending is a merge.** Today `audit_trail::append` draws the trail into the same lopdf document. Typst makes a separate PDF, so its pages and everything they use (fonts, resources) are copied into the signed copy with their objects renumbered. Its own step, with a test; `active_content::ensure_none` still checks the result before it's saved.

Typst can place pages of an existing PDF like images, but don't use that to rebuild the signed copy. It produces a new PDF that only looks like the original and loses its internal objects, form fields, links and annotations.

## Cost of Typst

- **Runtime:** light. It runs in-process, compiles a few pages in milliseconds, and uses modest memory. No browser, no separate service.
- **Build:** heavier. The `typst` and `typst-pdf` crates add a sizeable set of dependencies, so clean builds are slower and the binary is bigger. Skip the bundled fonts and serve only Paperless's own.
- **Setup:** implement the `World` trait once (fonts, files, data), roughly a hundred lines.
- **Stability:** Typst is still 0.x, so upgrades can break the Rust API and the markup. Pin the version and keep everything behind one module.

## Security rules

1. **User data is never markup.** Typst markup can run code, so a name like `#read(...)` or `#{...}` would be interpreted. Names, emails, comments, timestamps and hashes reach the template only as data, through `sys.inputs` or a JSON file the `World` serves and the template reads with `json()`. The template itself is fixed and checked into the repo.
2. **The `World` is the sandbox.** It serves only the template, the data file and the allowed fonts. Typst has no network access and can't read any other file.
3. **Run it in the sandbox.** Compilation is synchronous and CPU-bound. It runs in the signing child process, which has no environment and capped memory, CPU time and files, so the worker never renders anything itself and a pathological workflow hits the child's limits, not the worker's. Being its own process, the child may block; no `spawn_blocking` is needed.
4. **Bound the input.** Cap the size of the data and the length of each field, so a huge comment can't produce a thousand-page audit trail. The sandbox's limits are the backstop, not the plan.

## Rich text (comments, notes)

A separate, later feature: comments are plain text today, and moving them to rich text changes the comment form, how comments are stored and how they're shown in the browser. The audit trail switches to Typst with plain-text comments first.

Typst can't take HTML in (it can only export it). Don't convert HTML into Typst markup either, because that brings back the injection risk.

**Use structured JSON with an allow-list:**

- **Frontend:** Mantine's `RichTextEditor` is built on Tiptap. Save `editor.getJSON()`, not HTML.
- **Server:** validate against an allow-list and drop everything else:
    - Block nodes: `paragraph`, `bulletList`, `orderedList`, `listItem`, `hardBreak`
    - Marks: `bold`, `italic`, `underline`
    - Attribute: `dir` (`rtl` / `ltr`) on paragraphs
- **Template:** walk the nodes and map each one to a Typst element: `par`, `list`, `enum`, `strong`, `emph`, `underline`, and `text(dir: rtl)` for Dhivehi.
- **HTML from elsewhere:** parse it with `html5ever` or `scraper`, keep only the allowed tags, convert it to the same JSON, and never pass raw HTML through.
- **Bonus:** the same allow-list protects anywhere rich text is shown in the browser, such as workflow comments.

The alternative is Markdown via the Typst package cmarker. It's simpler, but you get less control and you rely on a third party for safety.

## Language and layout

- **Bilingual by default:** Dhivehi as the primary language, English labels kept. Or let each organization choose (`DynamicTenantConfig`).
- **Always in Latin script:** SHA-256 fingerprints, IDs, UTC timestamps, email addresses.
- **Dhivehi paragraphs:** RTL base direction and right-aligned. Mixed lines keep each part in its own direction.
- **Fonts:** a regular and a bold Thaana font for text and headings; Noto Sans for Latin script and Noto Sans Mono for hashes. Faseyha's regular and bold (`Faseyha_reg_hinted_v2.ttf`, `Faseyha_bld_hinted_v2.ttf`, in `resources/fonts`, not committed) would do; Faruma, used now, has no bold. Only the Noto fonts' licence (`OFL.txt`) is in the repository: confirm Faseyha's and Faruma's allow embedding in PDFs before either ships in signed copies, and keep each licence beside its font.
- **Times:** each person's timezone plus UTC, as now.
- **Wording:** have someone fluent in formal or legal Dhivehi review the labels ("Approved by", "Rejected by", "Document fingerprint", "Signed copy"), since the audit trail is evidence.

## Implementation steps

- [ ] Add `typst` and `typst-pdf`, pinned, without bundled fonts.
- [ ] `signing::audit_trail` (it exists, drawing the trail with lopdf today) owns all Typst code: the `World`, the template and the data types.
- [ ] Implement `World`: in-memory template, the data JSON, and only the allowed fonts.
- [ ] Define `AuditTrailData` (serde): organization, document, original and signed SHA-256, levels, participants, decisions, comments (as allow-listed rich-text JSON), timestamps, and the timezone note.
- [ ] Write the template: header, document summary, a table of levels and decisions, the event log, fingerprints.
- [ ] Render to PDF bytes in the signing sandbox, within its limits.
- [ ] Merge the pages into the stamped original with lopdf (renumbering their objects), replacing the current trail rendering in `signing/audit_trail.rs`.
- [ ] Later, its own item: rich-text comments as Tiptap JSON, with a server-side allow-list validator.
- [ ] Commit the Thaana fonts once their licences are confirmed, with the licences beside them.
- [ ] Translate the labels and have the Dhivehi reviewed.

## Tests

- [ ] **Injection:** user data that contains Typst syntax (`#read("/etc/passwd")`, `#{1+1}`, `]`, `$`) comes out as literal text.
- [ ] **Allow-list:** disallowed nodes, marks and attributes in rich-text JSON are dropped, and oversized input is refused.
- [ ] **Thaana:** fili sit on their letters, Dhivehi paragraphs run RTL, and mixed lines keep each part in its own direction.
- [ ] **Text extraction:** check that `page_text` / `read_cmap` handle Typst's `ToUnicode` CMaps, and that audit-trail text is searchable and copyable.
- [ ] **Integrity:** the original pages of the signed copy are unchanged apart from the stamps, and the fingerprints in the trail match.
- [ ] **Sandbox:** the template can't read any file beyond what the `World` serves, and rendering runs in the signing child.
- [ ] **Merge:** the merged trail pages open, their text extracts, and the signed copy passes `ensure_none`.
- [ ] **Limits:** a very long workflow renders within a page and time limit.

## Open questions

- Bilingual layout: side by side, or each label stacked above its translation?
- Is the language a per-organization setting, or are both always shown?
- Do the comments go in the signed copy at all, or only the decisions?
- Is there a legal-language reviewer available before the pilot?
