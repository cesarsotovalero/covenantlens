import '@fontsource-variable/atkinson-hyperlegible-next'
import '@fontsource-variable/literata'
import '@fontsource-variable/literata/wght-italic.css'
import './style.css'
import { StrictMode, useEffect, useState, useSyncExternalStore } from 'react'
import { createRoot } from 'react-dom/client'
import { Accuracy } from './Accuracy'
import { Covenants } from './Covenants'
import { type Library, start } from './engine'
import { Market } from './Market'
import { Open, Second } from './Open'
import { settle, type Sheet, sheetsOf } from './sheet'
import { Terms } from './Terms'

const PAGES = { covenants: 'Covenants', terms: 'Terms', market: 'Market', accuracy: 'Accuracy', open: 'Open a bond' }
type Name = keyof typeof PAGES

const listen = (changed: () => void) => {
  addEventListener('hashchange', changed)
  return () => removeEventListener('hashchange', changed)
}
const go = (page: Name, bond?: string) => {
  location.hash = bond ? `/${page}/${bond}` : `/${page}`
}

function App({ library }: { library: Library }) {
  const hash = useSyncExternalStore(listen, () => location.hash)
  const [name, id] = hash.replace(/^#\/?/, '').split('/')
  const page: Name = name && name in PAGES ? (name as Name) : 'covenants'
  const [own, setOwn] = useState<Sheet>()
  const [collection] = useState(() => sheetsOf(library))
  const sheets = own ? [own, ...collection] : collection
  const sheet = sheets.find((s) => s.id === id) ?? sheets.find((s) => s.id === 'meko-2025')!
  const decide = (key: string, value: string | undefined) => {
    const { [key]: _, ...others } = own!.own!.decided
    setOwn(settle({ ...own!, own: { ...own!.own!, decided: value === undefined ? others : { ...others, [key]: value } } }))
  }
  useEffect(() => {
    scrollTo(0, 0)
  }, [page])
  return (
    <>
      <header>
        <a className="brand" href="#/covenants">
          <img src="mark.svg" alt="" width="34" height="34" /> CovenantLens
        </a>
        <nav>
          {Object.entries(PAGES).map(([key, label]) => (
            <a key={key} href={`#/${key}${id && (key === 'covenants' || key === 'terms') ? `/${sheet.id}` : ''}`} aria-current={key === page ? 'page' : undefined}>
              {label}
            </a>
          ))}
        </nav>
      </header>
      <main>
        {page === 'covenants' && (
          <Covenants key={sheet.id === 'own' ? 'own' : ''} sheets={sheets} sheet={sheet} pickSheet={(next) => go('covenants', next)} companies={library.companies} />
        )}
        {page === 'terms' && (
          <>
            <h1>
              The terms of{' '}
              <select aria-label="Bond" value={sheet.id} onChange={(e) => go('terms', e.target.value)}>
                {sheets.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.label}
                  </option>
                ))}
              </select>
            </h1>
            {sheet.own && sheet.own.definitions < 20 && (
              <p className="notice" role="alert">
                Only {sheet.own.definitions} definitions were found, so most values are missing or wrong. The program looks for definitions like
                “Net Leverage” means. A document in another form or in another language can't be read yet.
              </p>
            )}
            <Terms key={sheet.id} sheet={sheet} terms={library.terms} decide={decide} />
            {sheet.own && <Second sheet={sheet} change={setOwn} />}
          </>
        )}
        {page === 'market' && <Market sheets={collection} open={(next) => go('terms', next)} />}
        {page === 'accuracy' && <Accuracy library={library} />}
        {page === 'open' && (
          <Open
            done={(next) => {
              setOwn(next)
              go('terms', 'own')
            }}
          />
        )}
      </main>
      <footer>
        <p>
          The terms and reports are public documents of the companies, and only short quotes are shown here. No company is connected with
          this page. A program can read a contract wrongly, so open the page of the document before you rely on a value. This is no
          investment or legal advice. <a href="https://github.com/cesarsotovalero/covenantlens">Source code</a>
        </p>
      </footer>
    </>
  )
}

const root = createRoot(document.getElementById('root')!)
start().then(
  (library) =>
    root.render(
      <StrictMode>
        <App library={library} />
      </StrictMode>,
    ),
  (error: unknown) => root.render(<p className="notice">The page could not start: {String(error)}</p>),
)
