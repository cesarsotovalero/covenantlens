import { type Bond, corrected, type Formula, type Found, type Library, type OwnFile, same } from './engine'
import { title } from './words'

/** A bond on the page, from the collection or from the person's own file. */
export interface Sheet {
  id: string
  label: string
  name: string
  /** Where the document is. Missing for the person's own file. */
  url?: string
  terms: Record<string, string>
  /** The words behind each value. */
  words: Record<string, Found>
  rules: Record<string, Found>
  model: Record<string, Found>
  earnings: Formula | null
  net_debt: Formula | null
  own?: Own
}

export interface Own {
  file: OwnFile
  data: Uint8Array
  fileName: string
  pages: [number, number][]
  definitions: number
  /** The formulas as the rules read them. */
  read: { earnings: Formula | null; net_debt: Formula | null }
  dropped: Record<string, string>
  /** What the person decided. */
  decided: Record<string, string>
}

export type Status = 'agree' | 'differ' | 'one' | 'none' | 'person'

/** Who stands behind the value of a term. */
export function status(sheet: Pick<Sheet, 'rules' | 'model' | 'own'>, key: string): Status {
  if (sheet.own?.decided[key] !== undefined) return 'person'
  const [rules, model] = [sheet.rules[key]?.value, sheet.model[key]?.value]
  if (rules === undefined && model === undefined) return 'none'
  if (rules === undefined || model === undefined) return 'one'
  return same(rules, model) ? 'agree' : 'differ'
}

const values = (reader: Record<string, string>): Record<string, Found> =>
  Object.fromEntries(Object.entries(reader).map(([key, value]) => [key, { value }]))

const sheetOf = (bond: Bond): Sheet => ({
  ...bond,
  label: title(bond),
  words: Object.fromEntries(Object.entries(bond.words).map(([key, found]) => [key, { value: bond.terms[key]!, ...found }])),
  rules: values(bond.rules),
  model: values(bond.model),
})

export const sheetsOf = (library: Library) =>
  library.bonds.map(sheetOf).sort((a, b) => a.label.localeCompare(b.label, 'sv'))

/** The values of the person's own bond: what the person decided, else what the rules or the model found. */
export function settle(sheet: Sheet): Sheet {
  const terms: Record<string, string> = {}
  const words: Record<string, Found> = {}
  for (const key of new Set([...Object.keys(sheet.rules), ...Object.keys(sheet.model), ...Object.keys(sheet.own!.decided)])) {
    const value = sheet.own!.decided[key] ?? sheet.rules[key]?.value ?? sheet.model[key]?.value
    if (value === undefined) continue
    terms[key] = value
    const source = [sheet.rules[key], sheet.model[key]].find((found) => found?.value === value)
    if (source) words[key] = source
  }
  const name = (terms.issuer ?? 'none') === 'none' ? sheet.own!.fileName : terms.issuer!.replace(/ (AB|ASA|A\/S|Oyj).*$/, '')
  const { earnings, net_debt } = sheet.own!.read
  return {
    ...sheet,
    name,
    terms,
    words,
    earnings: earnings && corrected(earnings, terms),
    net_debt: net_debt && corrected(net_debt, terms),
    label: `${title({ name, terms })}, your file`,
  }
}

const quoted = (value: string) => JSON.stringify(value)

/** The person's bond as a test case, in the form of the files in `bonds/`. */
export async function testCase(sheet: Sheet, order: string[]): Promise<string> {
  const hash = await crypto.subtle.digest('SHA-256', sheet.own!.data as Uint8Array<ArrayBuffer>)
  const hex = Array.from(new Uint8Array(hash), (byte) => byte.toString(16).padStart(2, '0')).join('')
  const lines = order.filter((key) => sheet.terms[key] !== undefined).map((key) => `${key} = ${quoted(sheet.terms[key]!)}`)
  return `name = ${quoted(sheet.name)}\nurl = ""\nsha256 = "${hex}"\n\n[terms]\n${lines.join('\n')}\n`
}
