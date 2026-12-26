import { Fragment, useEffect, useRef, useState } from 'react'
import { type Found, normal, same, type Term } from './engine'
import { Page } from './Covenants'
import { Glyph } from './Reader'
import { type Sheet, status, testCase } from './sheet'
import { shown } from './words'

const GROUPS: [string, string[]][] = [
  ['The bond', ['issuer', 'isin', 'currency', 'initial_amount', 'maximum_amount', 'issue_date', 'maturity', 'ranking']],
  ['Interest and repayment', ['base_rate', 'margin', 'first_call', 'call_price', 'equity_claw', 'put_price', 'control_threshold']],
  ['Covenants at all times', ['maintenance_leverage', 'maintenance_cover', 'maintenance_equity', 'maintenance_cash']],
  [
    'Covenants before new debt or a dividend',
    ['incurrence_leverage', 'distribution_leverage', 'incurrence_cover', 'incurrence_equity', 'distribution_cap', 'general_basket'],
  ],
  ['How the ratio is counted', ['exceptional_cap', 'leases']],
  ['Default and reports', ['cross_default', 'annual_report', 'quarterly_report']],
]

interface Props {
  sheet: Sheet
  terms: Term[]
  decide?: (key: string, value: string | undefined) => void
}

export function Terms({ sheet, terms, decide }: Props) {
  const [at, setAt] = useState<string>('incurrence_leverage')
  const term = terms.find((t) => t.key === at)!
  const states = terms.map((t) => status(sheet, t.key))
  const open = states.filter((state) => state === 'differ').length
  const hasModel = Object.keys(sheet.model).length > 0
  return (
    <div className={sheet.own ? 'terms with-page' : 'terms'}>
      <div>
        <p className="lead">
          {sheet.url ? (
            <>
              Every value has its words and its page in <a href={sheet.url}>the terms of the bond</a>.{' '}
            </>
          ) : (
            'Pick a row to see its words on the page. '
          )}
          {hasModel
            ? `The two readers agree on ${states.filter((state) => state === 'agree').length} of ${terms.length} terms${
                sheet.own && open > 0 ? `, and ${open} ${open === 1 ? 'waits' : 'wait'} for your decision` : ''
              }.`
            : sheet.own && 'Only the rules have read it so far.'}
        </p>
        <ul className="legend">
          <li>
            <Glyph who="rules" /> rules
          </li>
          <li>
            <Glyph who="model" /> model
          </li>
          <li>
            <Glyph who="both" /> both, the same value
          </li>
          {!sheet.own && (
            <li>
              <s>value</s> read wrongly
            </li>
          )}
        </ul>
        <table className="terms-table">
          <thead>
            <tr>
              <th>Term</th>
              <th>Value</th>
              <th className="wide">Words of the bond</th>
              <th>Found by</th>
            </tr>
          </thead>
          <tbody>
            {GROUPS.map(([group, keys]) => (
              <Fragment key={group}>
                <tr className="group">
                  <th colSpan={4} scope="rowgroup">
                    {group}
                  </th>
                </tr>
                {keys.map((key) => (
                  <Row
                    key={key}
                    sheet={sheet}
                    term={terms.find((t) => t.key === key)!}
                    picked={sheet.own !== undefined && key === at}
                    pick={() => setAt(key)}
                    decide={decide}
                  />
                ))}
              </Fragment>
            ))}
          </tbody>
        </table>
        {sheet.own && <Save sheet={sheet} order={terms.map((t) => t.key)} open={open} />}
      </div>
      {sheet.own && <Paper sheet={sheet} term={term} />}
    </div>
  )
}

function Row(props: { sheet: Sheet; term: Term; picked: boolean; pick: () => void; decide?: Props['decide'] }) {
  const { sheet, term } = props
  const { key } = term
  const state = status(sheet, key)
  const [rules, model] = [sheet.rules[key]?.value, sheet.model[key]?.value]
  const value = sheet.terms[key]
  const found = sheet.words[key]
  const unsettled = state === 'differ' && sheet.own
  return (
    <tr className={`${props.picked ? 'picked ' : ''}${value === 'none' ? 'nothing' : ''}`} onClick={props.pick}>
      <th scope="row" title={term.question}>
        {sheet.own ? (
          <button className="link" onClick={props.pick}>
            {term.name}
          </button>
        ) : (
          term.name
        )}
      </th>
      <td className="value">
        {unsettled ? (
          <Decide term={term} values={[rules!, model!]} issued={sheet.terms.issue_date} decide={(v) => props.decide!(key, v)} />
        ) : (
          <>
            {shown(key, value)}
            {state === 'person' && (
              <button className="link small" onClick={() => props.decide!(key, undefined)}>
                undo
              </button>
            )}
          </>
        )}
      </td>
      <td className="wide">
        {found?.quote && !unsettled && (
          <q>
            {found.quote}
            <Page sheet={sheet} page={found.page} />
          </q>
        )}
      </td>
      <td className="found">
        {state === 'agree' && <Reading who="both" keyOf={key} value={rules!} right={value!} />}
        {state === 'person' && 'you'}
        {state === 'none' && 'nobody'}
        {(state === 'differ' || state === 'one') && !sheet.own && (
          <>
            {rules !== undefined && <Reading who="rules" keyOf={key} value={rules} right={value!} />}
            {model !== undefined && <Reading who="model" keyOf={key} value={model} right={value!} />}
          </>
        )}
        {state === 'one' && sheet.own && <Glyph who={rules === undefined ? 'model' : 'rules'} />}
      </td>
    </tr>
  )
}

function Reading(props: { who: 'rules' | 'model' | 'both'; keyOf: string; value: string; right: string }) {
  return (
    <span className="reading">
      <Glyph who={props.who} />
      <span className="hidden">{props.who}</span> {!same(props.value, props.right) && <s>{shown(props.keyOf, props.value)}</s>}
    </span>
  )
}

function Decide(props: { term: Term; values: string[]; issued?: string; decide: (value: string) => void }) {
  const [typed, setTyped] = useState('')
  const value = typed && normal(props.term.key, typed, props.issued)
  return (
    <div className="decide" onClick={(e) => e.stopPropagation()}>
      {props.values.map((v, reader) => (
        <button key={v} onClick={() => props.decide(v)}>
          <Glyph who={reader === 0 ? 'rules' : 'model'} />
          {shown(props.term.key, v)}
        </button>
      ))}
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (value) props.decide(value)
        }}
      >
        <input aria-label={`Another value for ${props.term.name}`} placeholder="another value" value={typed} onChange={(e) => setTyped(e.target.value)} />
        <button disabled={!value}>Use it</button>
      </form>
    </div>
  )
}

function Save({ sheet, order, open }: { sheet: Sheet; order: string[]; open: number }) {
  const save = async () => {
    const link = document.createElement('a')
    link.href = URL.createObjectURL(new Blob([await testCase(sheet, order)], { type: 'application/toml' }))
    link.download = `${sheet.name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}.toml`
    link.click()
    URL.revokeObjectURL(link.href)
  }
  return (
    <p>
      <button className="main" onClick={save} disabled={open > 0}>
        Save as a test case
      </button>{' '}
      {open > 0
        ? 'You can save it when every term is decided.'
        : 'The file goes into the folder bonds of the repository. From then on every change of the program is measured against your values.'}
    </p>
  )
}

/** The page of the person's own file, with the words of the picked term marked. */
function Paper({ sheet, term }: { sheet: Sheet; term: Term }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [scale, setScale] = useState(1)
  const readers: ['rules' | 'model', Found | undefined][] = [
    ['rules', sheet.rules[term.key]],
    ['model', sheet.model[term.key]],
  ]
  const wanted = sheet.words[term.key]?.page ?? readers.find(([, found]) => found?.page)?.[1]?.page
  const [turned, setTurned] = useState<{ term: string; page: number }>()
  const page = turned?.term === term.key ? turned.page : (wanted ?? 1)
  const { file, pages } = sheet.own!
  useEffect(() => {
    const target = canvas.current
    if (!target) return
    const width = 1100
    const picture = file.page(page, width)
    target.width = width
    target.height = picture.length / 4 / width
    target.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(picture), width), 0, 0)
    setScale(100 / pages[page - 1]![0])
  }, [file, page, pages])
  const height = pages[page - 1]![1]
  return (
    <aside className="paper">
      <p className="turn">
        <button aria-label="Previous page" disabled={page === 1} onClick={() => setTurned({ term: term.key, page: page - 1 })}>
          ‹
        </button>
        <span>
          Page {page} of {pages.length}
          {wanted === undefined && `, no words found for “${term.name}”`}
        </span>
        <button aria-label="Next page" disabled={page === pages.length} onClick={() => setTurned({ term: term.key, page: page + 1 })}>
          ›
        </button>
      </p>
      <div className="sheet">
        <canvas ref={canvas} aria-label={`Page ${page} of the document`} role="img" />
        {readers.flatMap(([who, found]) =>
          (found?.marks ?? [])
            .filter((mark) => mark.page === page)
            .map((mark, index) => (
              <span
                key={`${who}${index}`}
                className={`mark ${who}`}
                style={{
                  left: `${mark.left * scale}%`,
                  width: `${(mark.right - mark.left) * scale}%`,
                  top: `${(100 * mark.top) / height}%`,
                  height: `${(100 * (mark.bottom - mark.top)) / height}%`,
                }}
              />
            )),
        )}
      </div>
    </aside>
  )
}
