# Architecture

```mermaid
flowchart TB
    pdf["PDF file"] --> document["Rows with their place<br/>pdf.rs, document.rs"]
    document --> definitions["Defined terms and<br/>which ones they use<br/>definitions.rs"]
    document --> model["Second reader<br/>model.rs"]
    definitions --> rules["First reader<br/>rules.rs"]
    definitions --> formula["Formulas of EBITDA<br/>and net debt<br/>formula.rs"]
    rules --> compare["Both readings side by side<br/>compare.rs"]
    model --> compare
    compare --> covenants["Covenants on the numbers<br/>engine.rs, covenants.rs"]
    formula --> covenants
    figures["Reported numbers<br/>figures/*.toml"] --> covenants
    covenants --> out["Web page and command line<br/>wasm.rs, main.rs"]
```

| Path | What it does |
| --- | --- |
| `src/pdf.rs`, `src/document.rs` | The text of a PDF file as rows, without headers and footers. Each letter keeps its place, so that words can be marked on the page |
| `src/definitions.rs` | Finds "“Net Debt” means …", and which defined terms each definition uses |
| `src/terms.rs` | The 30 terms: their names, their questions, and the one way in which each value is written |
| `src/rules.rs` | The first reader, about 40 patterns in plain code |
| `src/model.rs` | The second reader: picks passages, writes nine forms, checks the answers of the model |
| `src/formula.rs` | Turns a definition into a starting number and a list of changes, each with its limit and its words |
| `src/engine.rs`, `src/covenants.rs` | Runs the formulas on reported numbers, and gives the ratio, the level of that day and the room that is left |
| `src/compare.rs` | Puts both readings next to each other and next to the right answers |
| `src/server.rs` | Serves the page and passes questions on to a model server |
| `bonds` | 24 bonds with their right answers, and the address and SHA-256 of each document |
| `readings` | What both readers found in them |
| `figures` | The numbers of two companies for nine quarters, with the page of each report |
| `web/src` | The page. It calculates nothing itself |

## Decisions

### A definition is a small program

"Net debt / EBITDA below 3.50" says little until you read what the contract calls EBITDA. The definition starts with a
number and changes it: add this back, take that off, but at most ten per cent. `formula.rs` reads it as such a list:

```text
start   profit                 “EBITDA” means the consolidated profit of the Group …
add     finance costs          (b) before deducting any Net Finance Charges;
add     one-off costs, ≤ 10 %  (d) before taking into account any Exceptional Items, up to a total of ten (10) per cent. …
leave   cost of leases         (e) after excluding any cost for vessels on an Operating Lease;    or: deduct
```

The kinds of items form a closed list. Words that fit none of them stay in the formula as *no kind of its own*, so that a
person sees them. A limit such as "ten per cent of EBITDA" limits a part of EBITDA by EBITDA itself, so the engine goes
round until the result settles. It also knows the other form, "of EBITDA before the add-back", which lets less through.

### Two ways to read are two results

Some sentences are not clear. "After excluding any cost for any Operating Lease" can mean that the cost of leases does not
lower EBITDA, or that it is taken off. The program does not choose. It calculates both, says how far they are apart, and
asks. For MEKO the choice is written down in [`figures/meko.toml`](../figures/meko.toml) with the reason: the company
itself takes the cost off.

### Two readers that fail in different ways

The rules look for the words that carry a meaning. They are exact and always the same, but they miss a sentence that nobody
thought of. The model understands new sentences, but it can mix two of them up. Neither sees the result of the other. Where
both find the same, the value is accepted. Where they differ, a person decides, and the decision can be saved as a test
case. [The test](test.md) shows how much more often they are right when they agree.

### The model quotes, and never calculates

The model gets nine short forms, each with the few passages that hold the most words about its subject. It answers with a
value and with the words that show it. The code then looks for those words in the document. An answer whose words are not
there is thrown away. So a value that the model made up does not reach the page, but one that it read wrongly can.

### The page and the program run the same code

The Rust code is compiled to WebAssembly, about 2.2 MB compressed. Most of that reads PDF files and draws their pages. The
page needs no server, and a document that you open stays in the browser. Only the questions to a model leave it, to the
address that you type.

### Documents stay with their owners

The contracts and reports belong to the companies. The repository has their addresses, their SHA-256, the values, and
short quotes with the page. `covenantlens record` reads the documents again if you download them.

## One bond as a file

`bonds/meko-2025.toml` has the right answers. Every value has one way in which it is written, so that two readers can be
compared letter by letter:

| Value | Written as |
| --- | --- |
| Amount | `SEK 1250` in millions, or `1.75%` of total assets |
| Date | `2025-06-18` |
| Period | `54` months after the first issue |
| Level that changes | `4.9, 4.7 after 12m, 4.5 after 2026-12-31` |
| The bond has no such term | `none` |

The words behind a value come from the readers. Where both missed it, `[words]` has them, and `record` looks up their page.
The page can't be built with a value that has no words.

## Not solved yet

- A glossary without quotation marks. Without “…” around the terms, no definition is found, and the page says so.
- Documents in Swedish or Norwegian, and scanned pages.
- Levels in a table, and levels that depend on something else than time.
- Numbers of a company come from its reports by hand. The tags in the yearly reports of listed companies have no lease
  costs and no one-off costs, so they can't replace that.
