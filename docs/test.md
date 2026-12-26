# The test

Two questions: does the program read a contract right, and does it calculate right?

## Does it calculate right?

MEKO and Stillfront publish the ratio that their bonds ask for. CovenantLens calculates it from the words of the bond and the
other numbers in the same reports, without knowing the published ratio:

| | MEKO, calculated | MEKO reports | Stillfront, calculated | Stillfront reports |
| --- | --: | --: | --: | --: |
| 30 September 2024 | 2.05 | 2.1 | 1.87 | 1.87 |
| 31 December 2024 | 2.07 | 2.1 | 1.81 | 1.81 |
| 31 March 2025 | 2.38 | 2.4 | 1.66 | 1.66 |
| 30 June 2025 | 2.68 | 2.7 | 1.99 | 1.99 |
| 30 September 2025 | 3.62 | 3.6 | 1.87 | 1.87 |
| 31 December 2025 | 4.02 | 4.0 | 1.80 | 1.80 |
| 31 March 2026 | 3.61 | 3.6 | 1.96 | 1.96 |
| 30 June 2026 | 3.41 | 3.4 | 1.97 | 1.97 |
| 30 September 2026 | 3.03 | 3.0 | 1.95 | 1.95 |

All 18 are the same, up to the rounding of the reports, which are in whole millions. The interest cover of Stillfront also
matches in its nine quarters. `covenantlens run figures/meko.toml` prints the table, and the tests check it on every change.

For MEKO this needs one decision, because a sentence of its bond [can be read in two ways](architecture.md#two-ways-to-read-are-two-results).
The program finds the sentence and calculates both. Only one of them gives the published ratio.

Aonic was tried as well and left out. It counts the EBITDA of companies that it had just bought, and does not publish that
number. No outsider can calculate its ratio.

## Does it read right?

### The bonds

24 contracts of Swedish issuers, from 2016 to 2026, 34 to 141 pages long. 21 are in kronor and three in euro. One half
was used to write the rules and the questions to the model. The other half was kept aside.

| | Bonds |
| --- | --- |
| Used to write the rules | Aonic, Betsson, Dura, Enad Global 7, Hedin Mobility, MEKO (2021 and 2025), Pricer, Stillfront (2021 and 2026), Taptravel, Titania |
| Kept aside | Arwidsro, Brödernas, Fortinova, Genexis, K-Fast, Kustom, Logent, Moment Group, Nobina, Novedo, Smart Eye, Strömma |

### The right answers

They were written down by reading each contract, before the program read it. An answer changed only when the contract, read
again, showed that it was wrong. Each answer has [one form](architecture.md#one-bond-as-a-file). A term that the bond does not have is `none`, and finding that is
part of the test. Be aware of two weak points:

- No lawyer has checked the answers.
- Whoever wrote the rules had also read the bonds that were kept aside, to write down their answers. No rule was tested on
  them before the end, but it was not a blind test.

### The result

| | Bonds kept aside | Bonds used to write the rules |
| --- | --: | --: |
| Terms | 360 | 360 |
| Rules right | 319 (89 %) | 360 (100 %) |
| Model right | 326 (91 %) | 341 (95 %) |
| Both give the same value | 311 (86 %) | 341 (95 %) |
| **Right when both give the same value** | **301 (97 %)** | **341 (100 %)** |

The first column is the one that counts for a new bond. The rules were frozen before they read these 12 bonds for the first
time, and so were the questions to the model. Nothing was changed afterwards.

Neither reader is good enough alone. But they fail in different places, so agreement is a good sign. Alone, each reader is
wrong in about one of ten terms. Together they are wrong in 10 of 311, and they point to the 49 terms that a person has to
look at.

### Term by term, on the bonds kept aside

| Term | Rules right | Model right | Agree | Agree and right |
|---|--:|--:|--:|--:|
| Issuer | 12 | 12 | 12 | 12 |
| ISIN | 12 | 11 | 11 | 11 |
| Currency | 8 | 12 | 8 | 8 |
| First issue | 8 | 10 | 7 | 7 |
| Largest total amount | 7 | 12 | 7 | 7 |
| First issue date | 12 | 12 | 12 | 12 |
| Final maturity | 11 | 12 | 11 | 11 |
| Security | 12 | 12 | 12 | 12 |
| Base rate | 12 | 11 | 11 | 11 |
| Margin, or the fixed rate | 11 | 12 | 11 | 11 |
| First call, months after issue | 11 | 10 | 11 | 10 |
| Price at the first call | 12 | 11 | 11 | 11 |
| Price after a change of control | 11 | 11 | 11 | 11 |
| Share that means control | 12 | 12 | 12 | 12 |
| Early repayment after a listing | 10 | 9 | 11 | 9 |
| Always: net debt / EBITDA below | 11 | 8 | 9 | 8 |
| Always: interest cover above | 12 | 10 | 10 | 10 |
| Always: equity ratio above | 11 | 12 | 11 | 11 |
| Always: cash above | 11 | 11 | 12 | 11 |
| For new debt: net debt / EBITDA below | 10 | 10 | 9 | 9 |
| For dividends: net debt / EBITDA below | 10 | 11 | 11 | 10 |
| For new debt: interest cover above | 11 | 11 | 11 | 11 |
| For new debt or dividends: equity ratio above | 11 | 11 | 12 | 11 |
| One-off costs added back, at most | 12 | 11 | 11 | 11 |
| Leases in net debt | 6 | 8 | 5 | 4 |
| Dividends, at most this share of net profit | 12 | 12 | 12 | 12 |
| Any other debt, at most | 8 | 12 | 8 | 8 |
| Unpaid other debt that is a default | 11 | 8 | 9 | 8 |
| Annual report within | 11 | 11 | 12 | 11 |
| Quarterly report within | 11 | 11 | 11 | 11 |

### Where both agree and are wrong

Nothing warns you about these, so they matter most:

| Bond | Term | Both found | Right | What happened |
| --- | --- | --- | --- | --- |
| Brödernas | Net debt / EBITDA at all times | 8 | 8, then 5.5, then 4 | The levels are in a table |
| Brödernas | Annual report within | 46 months | 6 months | The document shows its changes, and the deleted “four (4)” still stands before the new “six (6)” |
| Fortinova | Equity ratio for new debt or dividends | none | 25 % | It stands in a “Distribution Test” of its own. The rules put it under the tests at all times, and the model missed it |
| Kustom | Early repayment after a listing | none | without a limit | The clause has no share in per cent, and both looked for one |
| Novedo | Early repayment after a listing | none | 35 % | The clause calls it “Equity Listing”, and not an equity claw or a listing event |
| Logent | Leases in net debt | debt | not debt | The definition excludes them through another defined term |
| Moment Group | First call | 12 months | from the start | The definition of the first call date is a leftover. The amended clause lets the issuer repay on any day |
| Smart Eye | Cash at all times | none | interest of 12 months | It is not an amount |
| Strömma | Net debt / EBITDA for dividends | none | 3.25 | An older contract, which writes “three point twenty-five (3.25)” |
| Strömma | Unpaid other debt that is a default | none | SEK 10 million | The same: “SEK ten million (10,000,000)” |

## What goes wrong

The rules miss what nobody had seen before:

- **The first pages.** Four bonds state their currency and amounts in other words. That alone is 12 of the 41 wrong terms.
- **Leases.** Many contracts leave them out of net debt through another defined term, such as “Original Accounting
  Principles”. The rules look at the definition itself, and are right in only 6 of 12.
- **A number from another subject.** In three contracts without a limit on other debt, the rules took the 50 % of votes that
  a decision of the bondholders needs.

The model misreads what is long or close by:

- **Default through other debt.** The amount comes at the end of a long clause, and the model says that there is none in 4 of
  12 bonds.
- **Look-alikes.** It took the loan-to-value of two property companies, 65 % and 75 %, for net debt / EBITDA.
- **Words that are not exactly there.** 7 of its 720 answers on all bonds were thrown away because the quote is not in the
  document, and 2 because the value has no known form. In six of the seven the value was right, but nothing on a page could
  show it.

Values are compared strictly. “3.75 after 2018-04-01” counts as wrong where the answer is “3.75 after 2018-03-31”, although
both mean the same first day.

## What the numbers don't show

- Contracts from other law firms or other countries may use other words. All 24 follow the Nordic form.
- 12 bonds are few. One bond more or less moves the result by up to two points.
- *Leases are debt or not* hides detail. A contract that leaves out only offices counts as *not debt*.
- The formulas themselves have no list of right answers. They were read one by one. That found two mistakes, which are
  corrected: contracts that keep the accounting rules from before 2019, and a limit that is the higher of two numbers.

## Run it again

```sh
covenantlens check          # these tables, from readings/ and bonds/
covenantlens record         # reads the documents again, see CONTRIBUTING.md
```

The model was Gemma 4 E4B with 4-bit weights (`gemma4:e4b-it-qat` in Ollama), at temperature 0. It needed about four minutes
for one bond on four processor cores.
