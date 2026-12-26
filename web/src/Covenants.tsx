import { type ReactNode, useMemo, useState } from 'react'
import { Chart } from './Chart'
import { type Company, type Effect, type Figures, type Formula, type Outcome, type Way, type Worked, decide, figuresOf, run } from './engine'
import type { Sheet } from './sheet'
import { amount, ENTRIES, gist, ITEMS, levels, limitWords, longDay, percent, TESTS, times } from './words'

interface Props {
  sheets: Sheet[]
  sheet: Sheet
  pickSheet: (id: string) => void
  companies: Company[]
}

const LEVERAGE = ['maintenance_leverage', 'incurrence_leverage', 'distribution_leverage']
const OWN = 'own numbers'
const today = () => new Date().toISOString().slice(0, 10)

export function Covenants({ sheets, sheet, pickSheet, companies }: Props) {
  const [name, setName] = useState((companies.find((c) => c.bond === sheet.id) ?? companies[0]!).name)
  const [picked, setPicked] = useState('2025-09-30')
  const [edits, setEdits] = useState<Record<string, number | null>>({})
  const [choices, setChoices] = useState<Record<string, Effect>>({})

  const company = companies.find((c) => c.name === name)
  const period = company?.periods.find((p) => p.day === picked) ?? company?.periods.at(-1)
  const day = period?.day ?? today()
  // The company decided how it reads the words of its own bond. Under the words of another bond, that says nothing.
  const decisions = company?.bond === sheet.id ? company.decisions : {}
  const chosen = {
    ...Object.fromEntries(Object.entries(decisions).map(([item, decision]) => [item, decision.effect])),
    ...choices,
  }
  const figures = useMemo(() => {
    const all: Record<string, number | null> = { ...(period ? figuresOf(period) : {}), ...edits }
    return Object.fromEntries(Object.entries(all).filter(([, value]) => value !== null)) as Figures
  }, [period, edits])

  const earnings = sheet.earnings && decide(sheet.earnings, chosen)
  const ways = earnings && sheet.net_debt ? run(earnings, sheet.net_debt, sheet.terms, figures, day) : []
  const way = ways[0]
  const test = way?.outcomes.find((o) => o.measure === 'leverage')
  const usable = sheets.filter((s) => s.earnings && s.net_debt)
  const enter = (item: string, value: number | null) => setEdits((now) => ({ ...now, [item]: value }))
  const pickDay = (next: string) => {
    setPicked(next)
    setEdits({})
  }
  const unit = `${company?.currency ?? sheet.terms.currency ?? ''} million`

  return (
    <>
      <section className="statement">
        <h1>
          {period && (
            <>
              On{' '}
              <Pick label="Day" value={day} onChange={pickDay} options={company!.periods.map((p) => [p.day, longDay(p.day)])} />,{' '}
            </>
          )}
          <Pick
            label="Numbers"
            value={company ? name : OWN}
            onChange={(next) => {
              setName(next)
              setEdits({})
            }}
            options={[...companies.map((c): [string, string] => [c.name, c.name]), [OWN, 'Your company']]}
          />{' '}
          had net debt of <strong>{way?.leverage == null ? '…' : `${way.leverage.toFixed(2)} times`}</strong> EBITDA, as the bond{' '}
          <Pick label="Bond" value={sheet.id} onChange={pickSheet} options={usable.map((s) => [s.id, s.label])} /> counts it.
          {test && ` It allows ${test.level.toFixed(2)}${test.key === 'incurrence_leverage' ? ' for new debt or a dividend' : ''}.`}
        </h1>
        {new Set(ways.map((w) => times(w.leverage))).size > 1 && (
          <p className="notice">
            The words of this bond can be read in two ways, and give {ways.map((w) => times(w.leverage)).join(' or ')}. The page shows
            the first until you choose below.
          </p>
        )}
        {Object.keys(edits).length > 0 && period && (
          <p className="notice">
            You changed a number.{' '}
            <button className="link" onClick={() => setEdits({})}>
              Go back to what {name} reported
            </button>
          </p>
        )}
      </section>

      {!way ? (
        <p className="empty">This bond has no covenant on net debt and EBITDA. Pick another bond in the sentence above.</p>
      ) : (
        <>
          <Outcomes outcomes={way.outcomes} />
          {company && <History company={company} sheet={sheet} earnings={earnings!} day={day} pick={pickDay} />}

          <section>
            <h2>How the bond counts</h2>
            <p className="lead">
              The words are from the bond, the numbers beside them are from the reports. Change a number to see what follows.
              {period && (
                <>
                  {' '}
                  Source: <a href={`${period.source}#page=${period.pages[0]}`}>the report, pages {period.pages.join(' and ')}</a>.
                  {period.note && ` ${period.note}`}
                </>
              )}
            </p>
            <Calculation
              title="EBITDA"
              formula={sheet.earnings!}
              worked={way.earnings}
              sheet={sheet}
              unit={unit}
              enter={enter}
              choice={(item) =>
                sheet.earnings!.steps.some((step) => step.item === item && step.or) && (
                  <Choice
                    now={chosen[item]}
                    literal={sheet.earnings!.steps.find((step) => step.item === item)!}
                    why={choices[item] ? undefined : decisions[item]?.why}
                    pick={(effect) => setChoices((all) => ({ ...all, [item]: effect }))}
                    result={(effect) =>
                      run(decide(sheet.earnings!, { ...chosen, [item]: effect }), sheet.net_debt!, sheet.terms, figures, day)[0]!
                    }
                  />
                )
              }
            />
            <Calculation title="Net debt" formula={sheet.net_debt!} worked={way.net_debt} sheet={sheet} unit={unit} enter={enter} />
            {way.outcomes.some((o) => o.measure === 'interest_cover') && (
              <div className="extra">
                <label>
                  {ITEMS.net_finance_costs}, for the interest cover <NumberBox value={figures.net_finance_costs} onChange={(v) => enter('net_finance_costs', v)} />
                </label>
              </div>
            )}
          </section>

          <Others sheets={usable} sheet={sheet} figures={figures} day={day} chosen={chosen} name={company ? name : 'your company'} pick={pickSheet} />
        </>
      )}
    </>
  )
}

function Pick(props: { label: string; value: string; options: [string, string][]; onChange: (value: string) => void }) {
  return (
    <select aria-label={props.label} value={props.value} onChange={(e) => props.onChange(e.target.value)}>
      {props.options.map(([value, name]) => (
        <option key={value} value={value}>
          {name}
        </option>
      ))}
    </select>
  )
}

function Outcomes({ outcomes }: { outcomes: Outcome[] }) {
  if (outcomes.length === 0) return null
  return (
    <section className="outcomes">
      {outcomes.map((o) => {
        const room = o.headroom
        const most = o.measure === 'leverage' ? 'at most' : 'at least'
        const number = (value: number) => (o.measure === 'cash' ? `${amount(value)} million` : times(value))
        return (
          <div key={o.key} className={room ? (room.met ? 'outcome met' : 'outcome missed') : 'outcome'}>
            <h3>{TESTS[o.key]}</h3>
            <p className="verdict">
              <b>{!room ? 'A number is missing' : room.met ? 'Met' : 'Not met'}</b>
            </p>
            <p>
              {room && `${room.ratio === null ? 'No ratio, because EBITDA is not above zero' : number(room.ratio)}, `}
              {most} {number(o.level)}.{!room && o.measure === 'interest_cover' && ' Enter the net finance costs below to see it.'}
              {room?.earnings !== undefined &&
                room.earnings !== null &&
                (room.met
                  ? ` EBITDA can fall by ${percent(room.earnings)}${room.debt ? `, or net debt can rise by ${amount(room.debt)} million` : ''}.`
                  : ` EBITDA would have to be ${percent(-room.earnings)} higher.`)}
            </p>
          </div>
        )
      })}
      {outcomes.some((o) => o.key.startsWith('incurrence')) && (
        <p className="small">
          A test before new debt or a dividend only stops those two. Not meeting it is no default.
        </p>
      )}
    </section>
  )
}

function History(props: { company: Company; sheet: Sheet; earnings: Formula; day: string; pick: (day: string) => void }) {
  const { company, sheet, earnings } = props
  const own = company.bond === sheet.id
  const points = company.periods.flatMap((period) => {
    const way = run(earnings, sheet.net_debt!, sheet.terms, figuresOf(period), period.day)[0]!
    const test = way.outcomes.find((o) => o.measure === 'leverage')
    return test ? [{ day: period.day, ratio: way.leverage, level: test.level, reported: own ? period.reported : undefined }] : []
  })
  if (points.length === 0) return null
  return (
    <section>
      <h2>
        Net debt / EBITDA of {company.name}, {own ? 'quarter by quarter' : `if it had the bond ${sheet.label}`}
      </h2>
      <Chart points={points} day={props.day} pick={props.pick} />
    </section>
  )
}

function Calculation(props: {
  title: string
  formula: Formula
  worked: Worked
  sheet: Sheet
  unit: string
  enter: (item: string, value: number | null) => void
  choice?: (item: string) => ReactNode
}) {
  const rows = props.formula.steps.map((step, at) => ({ step, line: props.worked.lines[at]! }))
  const counts = ({ step, line }: (typeof rows)[number]) =>
    step.effect === 'start' || line.reported !== null || step.or !== undefined || (ENTRIES.includes(step.item) && !line.included)
  const row = ({ step, line }: (typeof rows)[number], at: number) => {
    const left = line.effect === 'leave'
    const item = step.effect === 'start' && step.item === 'profit' ? 'ebitda' : step.item
    return (
      <li key={at} className={left ? 'left' : ''}>
        <blockquote>
          {step.quote}
          <Page sheet={props.sheet} page={step.page} />
        </blockquote>
        <div className="margin">
          <span className="item">
            {ITEMS[item]}
            {step.cap && <em>{limitWords(step)}</em>}
            {left && <em>does not count</em>}
            {line.included && <em>is in the reported EBITDA</em>}
          </span>
          {!line.included && step.item !== 'unknown' && (
            <span className="sum">
              <i aria-hidden="true">{line.effect === 'deduct' ? '−' : line.effect === 'add' ? '+' : ''}</i>
              <NumberBox label={ITEMS[item]!} value={line.reported ?? undefined} onChange={(value) => props.enter(item, value)} />
            </span>
          )}
          {line.limit !== undefined && line.reported !== null && line.counted < line.reported && (
            <span className="capped">only {amount(line.counted)} counts</span>
          )}
        </div>
        {props.choice?.(step.item)}
      </li>
    )
  }
  const quiet = rows.filter((r) => !counts(r))
  return (
    <div className="calculation">
      <h3>
        {props.title} <span>{props.unit}</span>
      </h3>
      <ol>{rows.filter(counts).map(row)}</ol>
      {quiet.length > 0 && (
        <details>
          <summary>
            {quiet.length} more {quiet.length === 1 ? 'point' : 'points'} of the definition, without a number in the reports
          </summary>
          <ol>{quiet.map(row)}</ol>
        </details>
      )}
      <p className="total">
        <span>{props.title}</span> <b>{amount(props.worked.total)}</b>
      </p>
    </div>
  )
}

export function Page({ sheet, page }: { sheet: Sheet; page?: number }) {
  if (!page) return null
  return sheet.url ? (
    <a className="page" href={`${sheet.url}#page=${page}`}>
      page {page}
    </a>
  ) : (
    <span className="page">page {page}</span>
  )
}

function NumberBox(props: { value: number | undefined; onChange: (value: number | null) => void; label?: string }) {
  return (
    <input
      type="number"
      aria-label={props.label}
      placeholder="–"
      value={props.value ?? ''}
      onChange={(e) => props.onChange(e.target.value === '' ? null : Number(e.target.value))}
    />
  )
}

function Choice(props: {
  now?: Effect
  literal: { effect: Effect; or?: Effect }
  why?: string
  pick: (effect: Effect) => void
  result: (effect: Effect) => Way
}) {
  const words: Partial<Record<Effect, string>> = { leave: 'The cost stays in EBITDA', deduct: 'The cost is taken off EBITDA' }
  return (
    <fieldset className="choice">
      <legend>These words can be read in two ways.</legend>
      {[props.literal.or!, props.literal.effect].map((effect) => (
        <label key={effect}>
          <input type="radio" checked={props.now === effect} onChange={() => props.pick(effect)} />
          {words[effect]}: <b>{times(props.result(effect).leverage)}</b>
        </label>
      ))}
      {props.why && <p>{props.why}</p>}
    </fieldset>
  )
}

function Others(props: {
  sheets: Sheet[]
  sheet: Sheet
  figures: Figures
  day: string
  chosen: Record<string, Effect>
  name: string
  pick: (id: string) => void
}) {
  const rows = props.sheets
    .filter((sheet) => sheet.id === props.sheet.id || LEVERAGE.some((key) => (sheet.terms[key] ?? 'none') !== 'none'))
    .map((sheet) => {
      const earnings = decide(sheet.earnings!, sheet.id === props.sheet.id ? props.chosen : {})
      const ways = run(earnings, sheet.net_debt!, sheet.terms, props.figures, props.day)
      const ratios = ways.map((way) => way.leverage ?? Infinity)
      const missing = ways
        .flatMap((way) => [...way.earnings.lines, ...way.net_debt.lines])
        .filter((line) => ENTRIES.includes(line.item) && !line.included && line.effect !== 'leave' && line.reported === null)
      const [low, high] = missing.length > 0 ? [Infinity, Infinity] : [Math.min(...ratios), Math.max(...ratios)]
      return { sheet, earnings, low, high, missing: [...new Set(missing.map((line) => ITEMS[line.item]!))].join(', ') }
    })
    // Infinity less Infinity is no number.
    .sort((a, b) => (a.low === b.low ? 0 : a.low - b.low) || (a.high === b.high ? 0 : a.high - b.high))
  const level = run(props.sheet.earnings!, props.sheet.net_debt!, props.sheet.terms, props.figures, props.day)[0]!.outcomes.find(
    (o) => o.measure === 'leverage',
  )?.level
  const top = Math.max(...rows.map((r) => r.high).filter(Number.isFinite), level ?? 0) * 1.05
  const width = (ratio: number) => `${(100 * Math.max(Math.min(ratio, top), 0)) / top}%`
  const unclear = rows.some((r) => r.high > r.low)
  const ratio = (value: number) => times(Number.isFinite(value) ? value : null)
  return (
    <section>
      <h2>The same numbers in the words of other bonds</h2>
      <p className="lead">
        Net debt / EBITDA of {props.name} on {longDay(props.day)}, as each bond would count it.
        {level && ` The line is the ${levels(String(level))} that ${props.sheet.label} allows.`} {unclear && ' Where the words of a bond can be read in two ways, the light part of the bar shows the second.'} Pick a bond to
        see its words.
      </p>
      <ul className="others">
        {rows.map(({ sheet, earnings, low, high, missing }) => (
          <li key={sheet.id}>
            <button aria-current={sheet.id === props.sheet.id} onClick={() => props.pick(sheet.id)}>
              <span className="who">
                <b>{sheet.label}</b>
                <small>{missing ? `needs a number for: ${missing}` : gist({ ...sheet, earnings })}</small>
              </span>
              <span className="track">
                {high > low && <span className="bar unclear" style={{ width: width(high) }} />}
                <span className="bar" style={{ width: Number.isFinite(low) ? width(low) : 0 }} />
                {level && <span className="limit" style={{ left: width(level) }} />}
              </span>
              <span className="number">
                {ratio(low)}
                {high > low && ` or ${ratio(high)}`}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
}
