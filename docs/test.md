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

RESULT

Neither reader is good enough alone. But they fail in different places, so agreement is a good sign: AGREETEXT

### Term by term, on the bonds kept aside

EACH

### Where both agree and are wrong

Nothing warns you about these, so they matter most:

BOTHWRONG

## What goes wrong

WRONG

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
