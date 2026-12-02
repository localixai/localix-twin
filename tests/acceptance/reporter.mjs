// A node:test reporter that writes one JSON line per top-level test: {name, file, ok, error}.
// The score scripts count from these lines, never from text printed for a terminal.
function firstLines(error) {
  if (!error) return ''
  const inner = error.cause ?? error
  const text = String(inner?.message ?? inner ?? '')
  return text.split('\n').slice(0, 6).join('\n').slice(0, 900)
}

export default async function* reporter(source) {
  for await (const event of source) {
    if (event.type !== 'test:pass' && event.type !== 'test:fail') continue
    const data = event.data
    if (data.nesting !== 0 || data.details?.type === 'suite') continue
    yield `${JSON.stringify({
      name: data.name,
      file: data.file,
      ok: event.type === 'test:pass' && !data.skip && !data.todo,
      error: event.type === 'test:fail' ? firstLines(data.details?.error) : undefined,
    })}\n`
  }
}
