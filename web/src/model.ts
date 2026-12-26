import type { Form } from './engine'

/** A model server with an interface like that of OpenAI: llama.cpp, Ollama, LM Studio, vLLM. */
export interface Server {
  url: string
  model: string
}

export const LOCAL: Server = { url: 'http://localhost:11434/v1', model: 'gemma4:e4b-it-qat' }

/** The names of the models at a server. Throws if there is no server. */
export async function models(url: string): Promise<string[]> {
  const reply = await fetch(`${url.replace(/\/+$/, '')}/models`)
  if (!reply.ok) throw new Error(`the server answered ${reply.status}`)
  const { data } = (await reply.json()) as { data?: { id: string }[] }
  return (data ?? []).map((model) => model.id)
}

export async function ask(server: Server, form: Form): Promise<string> {
  const reply = await fetch(`${server.url.replace(/\/+$/, '')}/chat/completions`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      model: server.model,
      messages: [
        { role: 'system', content: form.system },
        { role: 'user', content: form.user },
      ],
      temperature: 0,
      max_tokens: 1200,
    }),
  })
  if (!reply.ok) throw new Error(`the server answered ${reply.status}: ${(await reply.text()).slice(0, 200)}`)
  const answer = (await reply.json()) as { choices?: { message?: { content?: string } }[] }
  return answer.choices?.[0]?.message?.content ?? ''
}
