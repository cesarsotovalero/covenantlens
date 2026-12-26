import init, * as wasm from './engine/covenantlens'

export interface Term {
  key: string
  name: string
  question: string
}

export interface Mark {
  page: number
  left: number
  top: number
  right: number
  bottom: number
}

export interface Found {
  value: string
  page?: number
  quote?: string
  marks?: Mark[]
}

export type Effect = 'start' | 'add' | 'deduct' | 'leave'

export interface Step {
  item: string
  effect: Effect
  cap?: { share?: number; amount?: number; before: boolean; higher?: boolean }
  or?: Effect
  page: number
  quote: string
}

export interface Formula {
  term: string
  steps: Step[]
}

export type Figures = Record<string, number>

export interface Period {
  day: string
  source: string
  pages: number[]
  note?: string
  reported?: number
  reported_cover?: number
  [item: string]: unknown
}

export interface Company {
  name: string
  bond: string
  currency: string
  decisions: Record<string, { effect: Effect; why: string }>
  periods: Period[]
}

export interface Score {
  terms: number
  rules_right: number
  model_right: number
  agree: number
  agree_right: number
}

export interface Bond {
  id: string
  name: string
  url: string
  kept_aside: boolean
  terms: Record<string, string>
  words: Record<string, { page: number; quote: string }>
  rules: Record<string, string>
  model: Record<string, string>
  earnings: Formula | null
  net_debt: Formula | null
}

export interface Library {
  terms: Term[]
  bonds: Bond[]
  companies: Company[]
  /** The bonds used to write the rules, and the bonds kept aside. */
  scores: [Score, Score]
}

export interface Line {
  item: string
  effect: Effect
  reported: number | null
  included: boolean
  counted: number
  limit?: number
}

export interface Worked {
  total: number
  lines: Line[]
}

export interface Outcome {
  key: string
  measure: 'leverage' | 'interest_cover' | 'cash'
  level: number
  headroom: { ratio: number | null; level: number; met: boolean; earnings?: number; debt?: number } | null
}

export interface Way {
  earnings: Worked
  net_debt: Worked
  leverage: number | null
  outcomes: Outcome[]
}

export interface Form {
  name: string
  keys: string[]
  system: string
  user: string
}

export interface OwnRecord {
  record: { rules: Record<string, Found>; earnings?: Formula; net_debt?: Formula }
  definitions: number
  pages: [number, number][]
}

export async function start(): Promise<Library> {
  await init()
  const { default: url } = await import('./engine/library.json?url')
  return (await fetch(url)).json()
}

export const run = (earnings: Formula, netDebt: Formula, terms: Record<string, string>, figures: Figures, day: string) =>
  JSON.parse(
    wasm.run(JSON.stringify(earnings), JSON.stringify(netDebt), JSON.stringify(terms), JSON.stringify(figures), day),
  ) as Way[]

/** The formula, made to fit terms that a person has checked. */
export const corrected = (formula: Formula, terms: Record<string, string>) =>
  JSON.parse(wasm.corrected(JSON.stringify(formula), JSON.stringify(terms))) as Formula

/** Names are often in capital letters on the first page. */
export const same = (one?: string, other?: string) => one !== undefined && one.toLowerCase() === other?.toLowerCase()

/** What a person typed, in the way that values are written. */
export const normal = (key: string, value: string, issued?: string) => wasm.normal(key, value, issued)

/** A PDF file that the person opened. */
export class OwnFile {
  private file: wasm.Bond
  constructor(data: Uint8Array) {
    this.file = new wasm.Bond(data)
  }
  read = () => JSON.parse(this.file.record()) as OwnRecord
  forms = () => JSON.parse(this.file.forms()) as Form[]
  answer = (form: number, reply: string, issued?: string) =>
    JSON.parse(this.file.answer(form, reply, issued)) as { model: Record<string, Found>; dropped: Record<string, string> }
  page = (number: number, width: number) => this.file.page(number, width)
}

const NOT_FIGURES = new Set(['day', 'source', 'pages', 'note', 'reported', 'reported_cover'])

export const figuresOf = (period: Period): Figures =>
  Object.fromEntries(Object.entries(period).filter(([key]) => !NOT_FIGURES.has(key))) as Figures

/** The formula with the choices of a person where the words can be read in two ways. */
export function decide(formula: Formula, choices: Record<string, Effect>): Formula {
  return {
    ...formula,
    steps: formula.steps.map((step) =>
      step.or && choices[step.item] ? { ...step, effect: choices[step.item]!, or: undefined } : step,
    ),
  }
}
