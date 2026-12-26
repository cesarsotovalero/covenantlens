import type { Bond, Outcome, Step } from './engine'

/** What each item of a formula is called on the page. */
export const ITEMS: Record<string, string> = {
  ebitda: 'EBITDA as reported',
  profit: 'Profit',
  tax: 'Tax',
  finance_costs: 'Finance costs',
  depreciation: 'Depreciation and amortisation',
  exceptional_items: 'One-off costs',
  restructuring: 'Restructuring costs',
  transaction_costs: 'Transaction costs',
  share_based_pay: 'Share-based pay',
  synergies: 'Expected savings',
  derivatives: 'Unrealised gains and losses on derivatives',
  disposals: 'Gains and losses on sold assets',
  revaluations: 'Revaluations',
  earn_out_changes: 'Changes in earn-outs',
  debt_buybacks: 'Gains from buying back debt',
  minorities: 'Profit of minority owners',
  associates: 'Share in associated companies',
  insurance: 'Insurance payments',
  lease_costs: 'Cost of leases',
  capital_expenditure: 'Capital expenditure',
  group_interest: 'Interest inside the group',
  subordinated_interest: 'Interest on subordinated debt',
  pension_interest: 'Interest on pensions',
  debt: 'Debt, without IFRS 16 leases',
  leases: 'Leases under IFRS 16',
  subordinated: 'Subordinated debt',
  hybrids: 'Hybrid capital',
  pensions: 'Pensions',
  earn_outs: 'Earn-outs',
  hedging: 'Hedging',
  guarantees: 'Guarantees',
  group_loans: 'Loans inside the group',
  own_bonds: 'Own bonds',
  bond_proceeds: 'Proceeds of the bonds',
  cash: 'Cash',
  net_finance_costs: 'Net finance costs',
  unknown: 'No kind of its own',
}

/** The numbers that decide most covenants, in the order in which a person enters them. */
export const ENTRIES = ['ebitda', 'exceptional_items', 'lease_costs', 'debt', 'leases', 'cash', 'net_finance_costs']

export const TESTS: Record<Outcome['key'], string> = {
  maintenance_leverage: 'At all times, net debt / EBITDA',
  maintenance_cover: 'At all times, interest cover',
  maintenance_cash: 'At all times, cash',
  incurrence_leverage: 'Before new debt or a dividend, net debt / EBITDA',
  distribution_leverage: 'Before a dividend, net debt / EBITDA',
  incurrence_cover: 'Before new debt or a dividend, interest cover',
}

export const title = (bond: Pick<Bond, 'name' | 'terms'>) => {
  const [from, to] = [bond.terms.issue_date, bond.terms.maturity].map((date) => date?.slice(0, 4))
  return from && to && from !== 'none' ? `${bond.name} ${from}/${to}` : bond.name
}

const day = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' })
export const longDay = (iso: string) => day.format(new Date(`${iso}T00:00:00Z`))
export const quarter = (iso: string) => `Q${Math.ceil(Number(iso.slice(5, 7)) / 3)} ${iso.slice(2, 4)}`

export const times = (ratio: number | null | undefined) => (ratio == null ? 'no ratio' : `${ratio.toFixed(2)}x`)
const whole = new Intl.NumberFormat('en-GB', { maximumFractionDigits: 0 })
export const amount = (value: number) => whole.format(value).replace('-', '−')
export const percent = (share: number) => `${Math.abs(share * 100).toFixed(0)}\u00a0%`

/** "3.5, 3.25 after 12m" for a person. */
export function levels(value: string, unit = 'x'): string {
  if (value === 'none' || !value) return '–'
  return value
    .split(', ')
    .map((part) => {
      const [level, start] = part.split(' after ')
      const number = unit === 'x' ? Number(level).toFixed(2) : level
      const time = start?.replace(/^(\d+)m$/, '$1 months')
      return `${number}${unit}${time ? ` after ${time}` : ''}`
    })
    .join(', ')
}

/** The value of a term for a person. */
export function shown(key: string, value: string | undefined): string {
  if (value === undefined) return 'not found'
  if (value === 'none') return 'none'
  if (/_(leverage|cover)$/.test(key)) return levels(value)
  if (key.endsWith('_equity')) return levels(value, ' %')
  if (key === 'maintenance_cash') return /[a-z]{4}/.test(value.replace('after', '')) ? value : levels(value, ' million')
  if (/^(initial_amount|maximum_amount|general_basket|cross_default)$/.test(key))
    return value.endsWith('%') ? value.replace('%', ' % of total assets') : `${value} million`
  if (/^(margin|call_price|put_price|control_threshold|equity_claw|exceptional_cap|distribution_cap)$/.test(key))
    return value === 'no limit' ? value : `${value} %`
  if (/^(first_call|annual_report|quarterly_report)$/.test(key)) return `${value} months`
  if (/^(issue_date|maturity)$/.test(key)) return longDay(value)
  if (key === 'leases') return value === 'debt' ? 'count as debt' : 'are not debt'
  return value
}

/** How a definition treats one-off costs and leases, in a few words. */
export function gist(bond: Pick<Bond, 'terms' | 'earnings'>): string {
  const cap = bond.terms.exceptional_cap
  const steps = bond.earnings?.steps ?? []
  const costs = steps.find((step) => step.item === 'lease_costs')
  return [
    cap === 'none' ? 'no one-off costs added back' : cap === 'no limit' ? 'all one-off costs added back' : `one-off costs up to ${cap} %`,
    bond.terms.leases === 'debt' ? 'leases are debt' : 'leases are not debt',
    costs?.or ? 'the cost of leases is unclear' : costs?.effect === 'deduct' ? 'the cost of leases is taken off' : '',
  ]
    .filter(Boolean)
    .join(', ')
}

export function limitWords(step: Step): string {
  if (!step.cap) return ''
  const { share, amount: most, before, higher } = step.cap
  const parts = [
    share === undefined ? '' : `${short(share * 100)} % of EBITDA${before ? ' before them' : ''}`,
    most === undefined ? '' : `${amount(most)} million`,
  ].filter(Boolean)
  return `at most ${parts.join(' or ')}${parts.length > 1 ? `, the ${higher ? 'higher' : 'lower'} one` : ''}`
}

const short = (value: number) => String(Math.round(value * 100) / 100)
