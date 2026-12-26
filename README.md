<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="CovenantLens" height="72">
  </picture>
</p>

<h3 align="center">Calculates the covenants of a bond the way its own contract defines them, and shows the words behind every number.</h3>

<p align="center">
  <a href="https://github.com/cesarsotovalero/covenantlens/actions/workflows/ci.yml"><img src="https://github.com/cesarsotovalero/covenantlens/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/leverage-18%20of%2018%20quarters%20match-3b2a8c" alt="Leverage matches the company in 18 of 18 quarters">
  <img src="https://img.shields.io/badge/bonds-24%20Swedish-19b0d2" alt="24 Swedish bonds">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-5b5a74" alt="MIT licence"></a>
</p>

<p align="center">
  <a href="https://www.cesarsotovalero.net/covenantlens/"><b>Try it in the browser</b></a> &nbsp;|&nbsp;
  <a href="#quick-start">Quick start</a> &nbsp;|&nbsp;
  <a href="docs/test.md">The test</a> &nbsp;|&nbsp;
  <a href="docs/architecture.md">Architecture</a>
</p>

A company that borrows with a bond makes promises, called covenants. A common one is to take on new debt or pay a dividend
only while net debt is below, say, 3.50 times EBITDA. But each contract says in its own words what EBITDA and debt are.
CovenantLens reads those words in the PDF file, turns them into a formula, and runs it on the numbers that the company
reports.

## One company, 18 contracts

On 30 September 2025, could MEKO, a Swedish seller of car parts, pay a dividend? Its bond allows that while net debt is at
most 3.50 times EBITDA. The report says that EBITDA was 1,555 million kronor. The bond counts in another way:

| The words of the bond | | SEK million |
| --- | --- | --: |
| “the consolidated earnings before interest, taxes and depreciation and amortization … as shown in the Financial Report” | EBITDA in the report | 1,555 |
| “but after excluding any cost for any Operating Lease” ([page 6](https://meko.com/media/gimlisf5/amended-tcs_2025-10-09.pdf#page=6)) | Cost of leases | − 817 |
| *One-off costs of 193 are not mentioned, so they are not added back* | | 0 |
| | **EBITDA of the bond** | **738** |
| “interest-bearing debt … (excluding pension liabilities, Operating Lease …), less (ii) Cash and Cash Equivalents” ([page 9](https://meko.com/media/gimlisf5/amended-tcs_2025-10-09.pdf#page=9)) | **Net debt of the bond** | **2,673** |

That is **3.62 times**, and MEKO reports 3.6. The test was not met. MEKO had seen it coming, and on 1 October asked its
bondholders to [allow the dividend anyway](https://storage.mfn.se/522f1962-b4ad-4209-82d4-13befc662d42/meko-bondholder-presentation.pdf).

![Net debt / EBITDA of MEKO for nine quarters, with the level of 3.50 that the bond allows. It is above the level from the third quarter of 2025 to the first quarter of 2026](docs/images/quarters.png)

Other companies got other words. Many bonds let the issuer add one-off costs back to EBITDA, up to a limit, and with such a
sentence MEKO would have been below 3.50. In the words of 18 bonds, the same numbers give anything from 1.53 to 3.62 times,
and even 7.27 in one of the two ways to read the bond of Aonic:

![The ratio of MEKO on the same day in the words of 18 bonds, as bars with a line at 3.50](docs/images/words.png)

[Open the example](https://www.cesarsotovalero.net/covenantlens/), pick another bond or change a number, and see what
follows.

## Why trust it

| Question | Answer |
| --- | --- |
| Is the calculation right? | It gives the ratio that the company itself reports in **18 of 18 quarters** of two companies, MEKO and Stillfront |
| Does it read the contract right? | Two readers look for 30 terms, without seeing each other. On 12 bonds that were kept aside, 86 % of the values were the same, and **97 % of those were right**. The rest waits for a person |
| Does the model make things up? | An answer counts only if the words that it quotes are in the document. It never calculates |
| Can I check it? | All 538 values of the 24 bonds have their words and a link to the page of the contract |
| What if a sentence is not clear? | The page calculates both ways to read it, and asks you |

[The whole test](docs/test.md), with what goes wrong and why.

## What you can use it for

- **Follow a company.** See how much room is left before a covenant stops a dividend, and what a weak quarter would do.
- **Read a new bond.** Open the PDF file and get 30 terms with their pages: margin, maturity, call prices, change of
  control, covenants, limits on dividends and debt.
- **Compare.** The page *Market* has 24 Swedish bonds side by side. Is a margin of 6 % with a loose EBITDA better than 5 %
  with a strict one?
- **Negotiate.** Replace the words of a bond by those of another one, and see what the sentence is worth in this company.

## Quick start

### In the browser

[Open CovenantLens](https://www.cesarsotovalero.net/covenantlens/). There is nothing to install. On the page *Open a bond*
you can choose the terms and conditions of any Nordic corporate bond in English, as a PDF file. The rules read it in a
second, and the file stays in your browser.

### With the second reader

The second reader is an open model on your own computer. You need [Rust](https://rustup.rs), [Node](https://nodejs.org) 24
and [Ollama](https://ollama.com). You need no key and pay nothing.

```sh
git clone https://github.com/cesarsotovalero/covenantlens && cd covenantlens
cargo install --locked wasm-bindgen-cli --version 0.2.131
npm --prefix web ci && npm --prefix web run engine && npm --prefix web run build
cargo install --locked --path .

ollama pull gemma4:e4b-it-qat
covenantlens serve --model-url http://localhost:11434/v1      # open http://localhost:8080
```

Then open a bond, and press *Connect* under its terms. Without a graphics card, the model needs about three minutes for one
bond. Any other server with an interface like that of OpenAI works too, with `--model` for the name of the model and
`COVENANTLENS_MODEL_KEY` for a key. If that server is not yours, passages of your document go there.

The page alone also runs with [Docker](https://docs.docker.com/get-started/get-docker/):

```sh
docker build -t covenantlens https://github.com/cesarsotovalero/covenantlens.git
docker run --rm -p 127.0.0.1:8080:8080 covenantlens
```

### In the terminal

| Command | What you get |
| --- | --- |
| `covenantlens read bond.pdf` | The 30 terms with their pages, or everything with `--json` |
| `covenantlens run figures/meko.toml` | The covenants of a company, quarter by quarter |
| `covenantlens check` | Both readers against the right answers |
| `covenantlens serve` | The page |

To follow another company, copy [`figures/meko.toml`](figures/meko.toml) and fill in its numbers.

## How it works

### From words to a formula

A definition is a small program. It starts with a number, changes it step by step, and uses other definitions:

```mermaid
flowchart TB
    ratio["“Net Debt to EBITDA Ratio”<br/>not greater than 3.50"] --> debt["“Net Debt”"]
    ratio --> ebitda["“EBITDA”"]
    ebitda --> operating["“Operating Lease”<br/>any lease that is no Finance Lease"]
    debt --> operating
    debt --> cash["“Cash and Cash Equivalents”"]
    operating --> finance["“Finance Lease”<br/>by the accounting rules of 2018"]
```

### Two readers, and a person where they differ

```mermaid
flowchart TB
    file["Terms of the bond as PDF"] --> rules["Rules in plain code"]
    file --> model["Open model<br/>answers with quotes"]
    rules --> same{"Same value?"}
    model --> same
    same -- yes --> run["Formula with the<br/>reported numbers"]
    same -- no --> person["A person decides"]
    person --> run
    person -- saved as --> test["Test case"]
```

A corrected value becomes a file in [`bonds/`](bonds). From then on, every change of the program is measured against it.

| Read more | |
| --- | --- |
| [The test](docs/test.md) | Results for each term, where both readers are wrong, how the right answers were made |
| [Architecture](docs/architecture.md) | Modules, formulas, two ways to read, decisions, what is not solved |
| [Contributing](CONTRIBUTING.md) | Terms, commands, rules, how to add a bond |

## Limits

- **It can be wrong.** Open the page of the document before you rely on a value.
- It reads bonds in the Nordic form, in English, with the defined terms in quotation marks. No scans, and no bonds under New
  York law.
- The numbers of a company are typed from its reports. Two companies are done.
- A ratio here is not a compliance certificate. The company may use numbers that it does not publish, such as the EBITDA of
  a business that it just bought.
- No lawyer has checked the right answers.

Next: more companies, tables with levels, and bonds in Norwegian.

## Cite

GitHub shows the citation under *Cite this repository*. It comes from [CITATION.cff](CITATION.cff).

## Disclaimer

For research and education. Not legal or investment advice. A personal project. It is not affiliated with or endorsed by any
employer or by any company that is named here. The contracts and reports are public documents of their issuers. The
repository has links to them, values and short quotes, and none of the documents.

## Licence

[MIT](LICENSE)
