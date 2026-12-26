import { useState } from 'react'
import type { Sheet } from './sheet'
import { levels, shown } from './words'

const first = (value?: string) => (value && value !== 'none' ? Number.parseFloat(value) : undefined)

const COLUMNS: { name: string; show: (s: Sheet) => string; sort: (s: Sheet) => number | string | undefined; number?: boolean }[] = [
  { name: 'Bond', show: (s) => s.label, sort: (s) => s.label },
  {
    name: 'Margin, %',
    show: (s) => (s.terms.margin === 'none' ? 'fixed rate' : Number(s.terms.margin).toFixed(2)),
    sort: (s) => first(s.terms.margin),
    number: true,
  },
  { name: 'Net debt / EBITDA for new debt', show: (s) => levels(s.terms.incurrence_leverage!), sort: (s) => first(s.terms.incurrence_leverage) },
  { name: 'For a dividend', show: (s) => levels(s.terms.distribution_leverage!), sort: (s) => first(s.terms.distribution_leverage) },
  { name: 'At all times', show: (s) => levels(s.terms.maintenance_leverage!), sort: (s) => first(s.terms.maintenance_leverage) },
  {
    name: 'One-off costs added back',
    show: (s) => ({ none: 'none', 'no limit': 'all' })[s.terms.exceptional_cap!] ?? `up to ${s.terms.exceptional_cap} %`,
    sort: (s) => (s.terms.exceptional_cap === 'no limit' ? 1000 : (first(s.terms.exceptional_cap) ?? 0)),
  },
  { name: 'Leases', show: (s) => (s.terms.leases === 'none' ? '–' : s.terms.leases!), sort: (s) => s.terms.leases },
  {
    name: 'Dividends, share of net profit',
    show: (s) => (s.terms.distribution_cap === 'none' ? '–' : shown('distribution_cap', s.terms.distribution_cap)),
    sort: (s) => first(s.terms.distribution_cap),
  },
  {
    name: 'General basket',
    show: (s) => (s.terms.general_basket === 'none' ? '–' : shown('general_basket', s.terms.general_basket)),
    sort: (s) => first(s.terms.general_basket?.replace(/^\D+/, '')),
  },
]

export function Market({ sheets, open }: { sheets: Sheet[]; open: (id: string) => void }) {
  const [by, setBy] = useState<[number, 1 | -1]>([0, 1])
  const { sort } = COLUMNS[by[0]]!
  const rows = [...sheets].sort((a, b) => {
    const [x, y] = [sort(a), sort(b)]
    if (x === undefined || y === undefined) return x === y ? 0 : x === undefined ? 1 : -1
    return by[1] * (typeof x === 'string' ? x.localeCompare(String(y), 'sv') : x - Number(y))
  })
  return (
    <section>
      <h1>{sheets.length} Swedish bonds side by side</h1>
      <p className="lead">
        The same words, such as “net leverage below 3.50”, promise different things from one bond to the next, because each bond defines
        EBITDA and debt itself. Pick a column to sort, or a bond to see its terms.
      </p>
      <div className="scroll">
        <table className="market">
          <thead>
            <tr>
              {COLUMNS.map((column, index) => (
                <th key={column.name} className={column.number ? 'number' : ''} aria-sort={by[0] === index ? (by[1] === 1 ? 'ascending' : 'descending') : undefined}>
                  <button className="link" onClick={() => setBy([index, by[0] === index && by[1] === 1 ? -1 : 1])}>
                    {column.name}
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((sheet) => (
              <tr key={sheet.id}>
                {COLUMNS.map((column, index) =>
                  index === 0 ? (
                    <th key={column.name} scope="row">
                      <button className="link" onClick={() => open(sheet.id)}>
                        {sheet.label}
                      </button>
                    </th>
                  ) : (
                    <td key={column.name} className={column.number ? 'number' : ''}>
                      {column.show(sheet)}
                    </td>
                  ),
                )}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  )
}
