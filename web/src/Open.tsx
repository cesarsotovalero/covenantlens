import { useState } from 'react'
import { OwnFile } from './engine'
import { ask, LOCAL, models, type Server } from './model'
import { Glyph } from './Reader'
import { type Sheet, settle } from './sheet'

/** Reads the file of the person. Nothing leaves the browser. */
export async function open(data: Uint8Array, fileName: string): Promise<Sheet> {
  const file = new OwnFile(data)
  const { record, definitions, pages } = file.read()
  return settle({
    id: 'own',
    label: fileName,
    name: fileName,
    terms: {},
    words: {},
    rules: record.rules,
    model: {},
    earnings: null,
    net_debt: null,
    own: {
      file,
      data,
      fileName: fileName.replace(/\.pdf$/i, ''),
      pages,
      definitions,
      read: { earnings: record.earnings ?? null, net_debt: record.net_debt ?? null },
      dropped: {},
      decided: {},
    },
  })
}

export function Open({ done }: { done: (sheet: Sheet) => void }) {
  const [state, setState] = useState<'' | 'reading' | { error: string }>('')
  const [over, setOver] = useState(false)
  const read = async (load: () => Promise<[ArrayBuffer, string]>) => {
    setState('reading')
    try {
      const [data, name] = await load()
      // The page shows "Reading" before the work starts.
      await new Promise((next) => setTimeout(next, 30))
      done(await open(new Uint8Array(data), name))
      setState('')
    } catch (error) {
      setState({ error: String((error as Error).message ?? error) })
    }
  }
  const take = (file?: File) => file && read(async () => [await file.arrayBuffer(), file.name])
  return (
    <section>
      <h1>Open the terms of a bond</h1>
      <p className="lead">
        Pick a PDF file with the terms and conditions of a Nordic corporate bond, in English. Issuers publish them on their pages for
        investors. The file stays in your browser.
      </p>
      <label
        className={over ? 'drop over' : 'drop'}
        onDragOver={(e) => {
          e.preventDefault()
          setOver(true)
        }}
        onDragLeave={() => setOver(false)}
        onDrop={(e) => {
          e.preventDefault()
          setOver(false)
          void take(e.dataTransfer.files[0])
        }}
      >
        <input type="file" accept="application/pdf" disabled={state === 'reading'} onChange={(e) => void take(e.target.files?.[0])} />
        <span>{state === 'reading' ? 'Reading…' : 'Choose a PDF file, or drop it here'}</span>
      </label>
      <p>
        No file at hand?{' '}
        <button
          className="link"
          disabled={state === 'reading'}
          onClick={() => read(async () => [await (await fetch('example.pdf')).arrayBuffer(), 'example.pdf'])}
        >
          Open the terms of a made-up company
        </button>
        .
      </p>
      {typeof state === 'object' && (
        <p className="notice" role="alert">
          This file can't be read: {state.error}. A scanned document has no text to read.
        </p>
      )}
    </section>
  )
}

/** Connects a model, which reads the same file without knowing what the rules found. */
export function Second({ sheet, change }: { sheet: Sheet; change: (update: (now?: Sheet) => Sheet | undefined) => void }) {
  const [server, setServer] = useState<Server>(LOCAL)
  const [names, setNames] = useState<string[]>([])
  const [progress, setProgress] = useState<[number, number]>()
  const [error, setError] = useState('')
  const connect = async () => {
    setError('')
    for (const url of new Set([server.url, new URL('v1', location.href).href])) {
      try {
        const found = await models(url)
        setNames(found)
        setServer({ url, model: found.includes(server.model) ? server.model : (found[0] ?? server.model) })
        return
      } catch {
        // The next address.
      }
    }
    setError(
      `No model server answers at ${server.url}. Start one, or start this page with “covenantlens serve”, which passes the questions on.`,
    )
  }
  const read = async () => {
    setError('')
    const { file } = sheet.own!
    const forms = file.forms()
    let model: Sheet['model'] = {}
    let dropped: Record<string, string> = {}
    try {
      for (const [at, form] of forms.entries()) {
        setProgress([at, forms.length])
        const answers = file.answer(at, await ask(server, form), sheet.terms.issue_date)
        model = { ...model, ...answers.model }
        dropped = { ...dropped, ...answers.dropped }
      }
      // Meanwhile the person may have decided a term or opened another file.
      change((now) => (now?.own?.file === file ? settle({ ...now, model, own: { ...now.own, dropped } }) : now))
    } catch (reason) {
      setError(`The model stopped: ${(reason as Error).message}`)
    }
    setProgress(undefined)
  }
  const read_before = Object.keys(sheet.model).length > 0
  return (
    <section className="second">
      <h2>
        <Glyph who="model" /> {read_before ? 'A model has read it too' : 'Let a model read it too'}
      </h2>
      {read_before ? (
        <p>
          {Object.keys(sheet.own!.dropped).length > 0 &&
            `${Object.keys(sheet.own!.dropped).length} of its answers were left out, because the words it gave are not in the document or its value has no known form.`}
        </p>
      ) : (
        <p>
          It answers the same questions without knowing what the rules found, so where both agree, the value is more certain. Any server
          with an interface like that of OpenAI works, such as Ollama or llama.cpp on your computer. Passages of the document go to the
          address below, and nowhere else.
        </p>
      )}
      <form
        onSubmit={(e) => {
          e.preventDefault()
          void (names.length ? read() : connect())
        }}
      >
        <label>
          Address{' '}
          <input
            type="url"
            required
            value={server.url}
            onChange={(e) => {
              setServer({ ...server, url: e.target.value })
              setNames([])
            }}
          />
        </label>
        {names.length > 0 && (
          <label>
            Model{' '}
            <select value={server.model} onChange={(e) => setServer({ ...server, model: e.target.value })}>
              {names.map((name) => (
                <option key={name}>{name}</option>
              ))}
            </select>
          </label>
        )}
        <button className="main" disabled={progress !== undefined}>
          {names.length ? 'Read the document' : 'Connect'}
        </button>
      </form>
      {progress && (
        <p role="status">
          <progress value={progress[0]} max={progress[1]} /> Form {progress[0] + 1} of {progress[1]}
        </p>
      )}
      {error && (
        <p className="notice" role="alert">
          {error}
        </p>
      )}
    </section>
  )
}
