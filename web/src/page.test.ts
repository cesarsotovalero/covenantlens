import { readFileSync } from 'node:fs'
import { beforeAll, expect, test } from 'vitest'
import { count } from './Accuracy'
import { decide, figuresOf, type Library, OwnFile, run } from './engine'
import { initSync } from './engine/covenantlens'
import { settle, type Sheet, sheetsOf, status, testCase } from './sheet'
import { levels, shown } from './words'

const read = (path: string) => readFileSync(new URL(path, import.meta.url))
let library: Library

beforeAll(() => {
  initSync({ module: read('./engine/covenantlens_bg.wasm') })
  library = JSON.parse(read('./engine/library.json').toString())
})

const example = (): Sheet => {
  const data = new Uint8Array(read('../public/example.pdf'))
  const file = new OwnFile(data)
  const { record, definitions, pages } = file.read()
  const own = { file, data, fileName: 'example', pages, definitions, dropped: {}, decided: {} }
  const formulas = { earnings: record.earnings!, net_debt: record.net_debt! }
  return settle({ id: 'own', label: '', name: '', terms: {}, words: {}, rules: record.rules, model: {}, earnings: null, net_debt: null, own: { ...own, read: formulas } })
}

test('the ratio of every quarter is the one that the company reports', () => {
  const bonds = sheetsOf(library)
  for (const company of library.companies) {
    const bond = bonds.find((b) => b.id === company.bond)!
    const choices = Object.fromEntries(Object.entries(company.decisions).map(([item, decision]) => [item, decision.effect]))
    for (const period of company.periods) {
      const [way] = run(decide(bond.earnings!, choices), bond.net_debt!, bond.terms, figuresOf(period), period.day)
      const digits = String(period.reported).split('.')[1]?.length ?? 0
      // The numbers of the reports are whole millions, which moves the ratio by less than 0.002.
      const most = 0.5 * 10 ** -digits + 0.002
      expect(Math.abs(way!.leverage! - period.reported!), `${company.name} ${period.day}`).toBeLessThan(most)
    }
  }
})

test('a file of the person is read, and its values can be corrected', async () => {
  const sheet = example()
  expect(sheet.label).toBe('Exempelbolaget 2025/2029, your file')
  expect(sheet.terms.incurrence_leverage).toBe('4, 3.5 after 24m')
  expect(sheet.words.incurrence_leverage!.marks!.length).toBeGreaterThan(0)
  expect(status(sheet, 'margin')).toBe('one')

  const model = { margin: { value: '6.5' }, put_price: { value: '101' } }
  const both = settle({ ...sheet, model })
  expect([status(both, 'margin'), status(both, 'put_price')]).toEqual(['differ', 'agree'])

  const decided = settle({ ...both, own: { ...both.own!, decided: { margin: '6.5', leases: 'debt' } } })
  expect(status(decided, 'margin')).toBe('person')
  expect(decided.net_debt!.steps.find((step) => step.item === 'leases')!.effect).toBe('add')
  const saved = await testCase(decided, ['issuer', 'margin'])
  expect(saved).toMatch(/^name = "Exempelbolaget"\nurl = ""\nsha256 = "[0-9a-f]{64}"\n\n\[terms\]\nissuer = "Exempelbolaget AB \(publ\)"\nmargin = "6.5"\n$/)
})

test('a page of the file becomes a picture', () => {
  const picture = example().own!.file.page(1, 300)
  expect(picture.length % (300 * 4)).toBe(0)
  expect(picture.some((dot) => dot < 100)).toBe(true)
})

test('agreement counts apart from being right', () => {
  const bond = { ...library.bonds[0]!, terms: { a: '1', b: '1', c: '1' }, rules: { a: '1', b: '2', c: '1' }, model: { a: '1', b: '2' } }
  expect(count([bond], ['a', 'b', 'c'])).toEqual({ terms: 3, rules_right: 2, model_right: 1, agree: 2, agree_right: 1 })
})

test('values are written for a person', () => {
  expect(levels('5.5, 5 after 2026-12-31, 4.5 after 24m')).toBe('5.50x, 5.00x after 2026-12-31, 4.50x after 24 months')
  expect(shown('general_basket', '1.75%')).toBe('1.75 % of total assets')
  expect(shown('maintenance_cash', '150, 100 after 12m')).toBe('150 million, 100 million after 12 months')
  expect(shown('maintenance_cash', '12 months of interest')).toBe('12 months of interest')
  expect(shown('maturity', '2030-06-18')).toBe('18 June 2030')
})
