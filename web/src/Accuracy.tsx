import { type Bond, type Library, same, type Score } from './engine'
import { Glyph } from './Reader'
import { percent, shown } from './words'

/** Counts one term over some bonds. */
export function count(bonds: Bond[], keys: string[]): Score {
  const score = { terms: 0, rules_right: 0, model_right: 0, agree: 0, agree_right: 0 }
  for (const bond of bonds)
    for (const key of keys) {
      const [right, rules, model] = [bond.terms[key], bond.rules[key], bond.model[key]]
      score.terms += 1
      if (same(rules, right)) score.rules_right += 1
      if (same(model, right)) score.model_right += 1
      if (same(rules, model)) {
        score.agree += 1
        if (same(rules, right)) score.agree_right += 1
      }
    }
  return score
}

const of = (part: number, all: number) => (all ? percent(part / all) : '–')

export function Accuracy({ library }: { library: Library }) {
  const keys = library.terms.map((term) => term.key)
  const [built, aside] = [false, true].map((kept) => library.bonds.filter((bond) => bond.kept_aside === kept))
  const wrong = aside!.flatMap((bond) =>
    keys.filter((key) => same(bond.rules[key], bond.model[key]) && !same(bond.rules[key], bond.terms[key])).map((key) => ({ bond, key })),
  )
  return (
    <section>
      <h1>How often the readers are right</h1>
      <p className="lead">
        The right answers were written down by reading the documents, before the program read them. No lawyer has checked them. The rules
        were written with {built!.length} of the bonds on the table. The other {aside!.length} were kept aside until the rules were done, so
        they show what to expect from a new bond.
      </p>
      <div className="scroll">
        <table>
          <thead>
            <tr>
              <th>Bonds</th>
              <th className="number">Terms</th>
              <th className="number">
                <Glyph who="rules" /> Rules right
              </th>
              <th className="number">
                <Glyph who="model" /> Model right
              </th>
              <th className="number">
                <Glyph who="both" /> Both agree
              </th>
              <th className="number">Right when they agree</th>
            </tr>
          </thead>
          <tbody>
            {(
              [
                ['Kept aside', aside!],
                ['Used to write the rules', built!],
              ] as const
            ).map(([name, bonds]) => {
              const s = count(bonds, keys)
              return (
                <tr key={name}>
                  <th scope="row">{name}</th>
                  <td className="number">{s.terms}</td>
                  <td className="number">{of(s.rules_right, s.terms)}</td>
                  <td className="number">{of(s.model_right, s.terms)}</td>
                  <td className="number">{of(s.agree, s.terms)}</td>
                  <td className="number">
                    <b>{of(s.agree_right, s.agree)}</b>
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>

      <h2>Term by term, on the bonds kept aside</h2>
      <div className="scroll">
        <table>
          <thead>
            <tr>
              <th>Term</th>
              <th className="number">
                <Glyph who="rules" /> Rules right
              </th>
              <th className="number">
                <Glyph who="model" /> Model right
              </th>
              <th className="number">
                <Glyph who="both" /> Both agree
              </th>
              <th className="number">Right when they agree</th>
            </tr>
          </thead>
          <tbody>
            {library.terms.map((term) => {
              const s = count(aside!, [term.key])
              return (
                <tr key={term.key}>
                  <th scope="row" title={term.question}>
                    {term.name}
                  </th>
                  <td className="number">
                    {s.rules_right} of {s.terms}
                  </td>
                  <td className="number">
                    {s.model_right} of {s.terms}
                  </td>
                  <td className="number">{s.agree}</td>
                  <td className="number">{s.agree_right}</td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>

      {wrong.length > 0 && (
        <>
          <h2>Where both readers agree and are wrong</h2>
          <p className="lead">Nothing on the page warns about these, so they matter most.</p>
          <table>
            <thead>
              <tr>
                <th>Bond</th>
                <th>Term</th>
                <th>Both found</th>
                <th>Right</th>
              </tr>
            </thead>
            <tbody>
              {wrong.map(({ bond, key }) => (
                <tr key={bond.id + key}>
                  <th scope="row">
                    <a href={`#/terms/${bond.id}`}>{bond.name}</a>
                  </th>
                  <td>{library.terms.find((term) => term.key === key)!.name}</td>
                  <td>{shown(key, bond.rules[key])}</td>
                  <td>{shown(key, bond.terms[key])}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </section>
  )
}
