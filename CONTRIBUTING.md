# Contributing to CovenantLens

From the terms of a bond to formulas, and from the formulas to covenants on reported numbers. Rust in `src`, the same code
as WebAssembly in the page in `web`. Read `docs/architecture.md` before changing how a document is read, and
`docs/test.md` before changing the rules or the questions to the model.

## Commands

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cd web && npm ci && npm run engine && npm run lint && npm test && npm run build

cd web && npm run dev                              # the page with live reload

cargo run -- read some.pdf                         # all terms of one document
cargo run -- run figures/meko.toml                 # the covenants of a company, quarter by quarter
cargo run -- check                                 # both readers against the right answers

# These need the documents as data/bonds/<name>.pdf, from the addresses in bonds/<name>.toml.
cargo run --release -- record                      # read all bonds again with the rules
cargo run --release -- record meko-2025 --model-url http://localhost:11434/v1
```

`npm run engine` needs the program `wasm-bindgen` in the version of `Cargo.lock`:
`cargo install --locked wasm-bindgen-cli --version 0.2.131`.

## Terms

- **Terms and conditions**: the contract of a bond. The *issuer* borrows, the *bondholders* lend.
- **Covenant**: a promise in it. A **maintenance** test has to be met at all times. An **incurrence** test only before
  new debt or a dividend, and not meeting it is no default.
- **Leverage**: net debt divided by EBITDA, both as the contract defines them.
- **Interest cover**: EBITDA divided by net finance costs.
- **Level**: the number that a test allows. It can change with time.
- **Room**: how far EBITDA can fall, or net debt can rise, before a test is no longer met.
- **Exceptional items** or **one-off costs**: costs that the contract may let the company add back to EBITDA.
- **Term**: one of the 30 values that both readers look for, such as `put_price`.
- **Reading**: a value with the place of its words.
- **Step**: one change in a definition, such as "add tax".
- **Kept aside**: a bond that is not used to write the rules or the questions, only to test them.

## Rules

- Every value has its words and its page. A value without them is `none`.
- The model never calculates, and its answer counts only if its words are in the document.
- If a sentence can be read in two ways, calculate both and ask. Write a decision down with its reason.
- Say *not met*, and never that a company broke its contract. Add a company only if the calculated ratio matches the one
  that it reports.
- Write rules with the bonds that are not kept aside. Whoever changes a rule because of a kept-aside bond has to say so in
  `docs/test.md`, and needs new bonds for the next test.
- Never commit a contract or a report. No names of people.
- Keep an amount as it stands in the report, and name the report and the page.
- If a number in the docs changes, change it in the README and in `docs/test.md`.

## Add a bond

1. Open the PDF file on the page *Open a bond*, let a model read it too, and decide every term.
2. Save the test case into `bonds/`, and add the address of the document as `url`.
3. Put the PDF file into `data/bonds/` under the same name, and run `cargo run --release -- record <name>`.
4. Run `npm run engine`. It stops at a value that neither reader found. Add its words to the file in `bonds/` under
   `[words]`, as in `bonds/moment.toml`, and record the bond again. Then commit the files in `bonds/` and `readings/`.
