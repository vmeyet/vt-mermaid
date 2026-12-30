import { expect, test } from 'claude-code/testing'

const FENCE = { plugin: 'vt-mermaid', surface: 'terminal', component: 'CodeBlock', viewport: { columns: 100, rows: 40 } } as const

const closed = (source: string, language = 'mermaid') => ({ ...FENCE, props: { language, source, isClosed: true } })

test('a closed mermaid fence draws its rows with a theme colour for each role', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A --> B'))

  const runs = await ui.findAll({ type: 'Text' })
  expect(runs.some(run => run.props['color'] === 'claude' && run.text.includes('┌'))).toBe(true)
  expect(runs.some(run => run.props['color'] === 'inactive')).toBe(true)
  expect(await ui.keepsBeneath()).toBe(false)
  await ui.unmount()
})

test('a colour the source styles a node with is drawn instead of its role\'s', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A --> B\n  style B fill:#ffc9c9,stroke:#e03131,color:#1a1a1a'))

  const runs = await ui.findAll({ type: 'Text' })
  const label = runs.find(run => run.text === 'B')
  expect(label?.props['color']).toBe('#1a1a1a')
  expect(label?.props['backgroundColor']).toBe('#ffc9c9')
  expect(runs.some(run => run.props['color'] === '#e03131' && run.text.includes('┌'))).toBe(true)
  expect(runs.find(run => run.text === 'A')?.props['backgroundColor']).toBeUndefined()
  await ui.unmount()
})

test('a class with a wide stroke draws its nodes in heavy lines of its colour and leaves the others alone', async $ => {
  const source = [
    'flowchart TD',
    '  a["<b><code>checkRecordAgain</code></b><br/>rules checked again"] -->|"rules pass"| b["showRefreshedCard"]',
    '  a --> c["Connect card"]',
    '  classDef added stroke:#2f9e44,stroke-width:4px',
    '  class a,b added',
  ].join('\n')
  const ui = await $.ui.mount(closed(source))

  const runs = await ui.findAll({ type: 'Text' })
  const green = runs.filter(run => run.props['color'] === '#2f9e44')
  expect(green.filter(run => run.text.startsWith('┏')).length).toBe(2)
  expect(green.every(run => /^[━┃┏┓┗┛┯]+$/u.test(run.text))).toBe(true)
  expect(runs.some(run => run.props['color'] === 'claude' && run.text.startsWith('┌'))).toBe(true)
  await ui.unmount()
})

test('text on a fill with no colour of its own is drawn black on a pale fill and white on a dark one', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A["pale <code>x</code>"] --> B[dark]\n  style A fill:#ffc9c9\n  style B fill:#1971c2'))

  const runs = await ui.findAll({ type: 'Text' })
  expect(runs.find(run => run.text === 'pale ')?.props['color']).toBe('#000000')
  expect(runs.find(run => run.text === 'x')?.props['color']).toBe('#000000')
  expect(runs.find(run => run.text === 'dark')?.props['color']).toBe('#ffffff')
  await ui.unmount()
})

test('lines and texts in the filled area of a sequence diagram are drawn black on a pale fill and white on a dark one', async $ => {
  const ui = await $.ui.mount(
    closed('sequenceDiagram\n  rect rgb(200, 220, 255)\n    A->>B: pale\n  end\n  rect rgb(30, 60, 120)\n    A->>B: dark\n  end'),
  )

  const runs = await ui.findAll({ type: 'Text' })
  const coloursOn = (fill: string) => [...new Set(runs.filter(run => run.props['backgroundColor'] === fill && run.text.trim() !== '').map(run => run.props['color']))]
  expect(coloursOn('#c8dcff')).toEqual(['#000000'])
  expect(coloursOn('#1e3c78')).toEqual(['#ffffff'])
  expect(runs.some(run => run.text.includes('pale') && run.props['backgroundColor'] === '#c8dcff')).toBe(true)
  await ui.unmount()
})

test('a label marked bold or italic is drawn bold or italic', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A["<b>bold</b> <i>it</i> plain"]'))

  const runs = await ui.findAll({ type: 'Text' })
  const bold = runs.find(run => run.text === 'bold')
  const italic = runs.find(run => run.text === 'it')
  expect(bold?.props['weight']).toBe('bold')
  expect(bold?.props['italic']).toBeUndefined()
  expect(italic?.props['italic']).toBe(true)
  expect(italic?.props['weight']).toBeUndefined()
  expect(runs.find(run => run.text === ' plain')?.props['weight']).toBeUndefined()
  await ui.unmount()
})

test('a label struck through or underlined is drawn struck through or underlined', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A["<s>old</s> <u>new</u> plain"]'))

  const runs = await ui.findAll({ type: 'Text' })
  const struck = runs.find(run => run.text === 'old')
  const underlined = runs.find(run => run.text === 'new')
  expect(struck?.props['strikethrough']).toBe(true)
  expect(struck?.props['underline']).toBeUndefined()
  expect(underlined?.props['underline']).toBe(true)
  expect(underlined?.props['strikethrough']).toBeUndefined()
  const plain = runs.find(run => run.text === ' plain')
  expect(plain?.props['strikethrough']).toBeUndefined()
  expect(plain?.props['underline']).toBeUndefined()
  await ui.unmount()
})

test('code in a label is drawn in the label\'s colour on a soft background, keeping its bold', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A["run <b><code>make</code></b>"]'))

  const runs = await ui.findAll({ type: 'Text' })
  const code = runs.find(run => run.text === 'make')
  expect(code?.props['color']).toBe('text')
  expect(code?.props['backgroundColor']).toBe('userMessageBackground')
  expect(code?.props['weight']).toBe('bold')
  expect(runs.find(run => run.text.includes('run'))?.props['backgroundColor']).toBeUndefined()
  await ui.unmount()
})

test('a gantt chart draws its bars done, under way and critical in theme colours of their own', async $ => {
  const ui = await $.ui.mount(closed('gantt\n  a : done, 2014-01-01, 1d\n  b : active, 1d\n  c : crit, 1d'))

  const runs = await ui.findAll({ type: 'Text' })
  const bars = runs.filter(run => run.props['color'] !== undefined && run.text.includes('█')).map(run => run.props['color'])
  expect(bars).toEqual(['subtle', 'permission', 'error'])
  await ui.unmount()
})

test('a gantt chart draws its date lines in a fainter theme colour than its axis', async $ => {
  const ui = await $.ui.mount(closed('gantt\n  a : 2014-01-01, 4d\n  b : 4d'))

  const runs = await ui.findAll({ type: 'Text' })
  const coloursOf = (char: string) => [...new Set(runs.filter(run => run.props['color'] !== undefined && run.text.includes(char)).map(run => run.props['color']))]
  expect(coloursOf('┊')).toEqual(['subtle'])
  expect(coloursOf('┴')).toEqual(['inactive'])
  await ui.unmount()
})

test('each branch of a git graph has a theme colour of its own, its line and its name alike, ids in the text colour', async $ => {
  const ui = await $.ui.mount(closed('gitGraph\n  commit id: "a"\n  branch dev\n  commit id: "b"'))

  const runs = await ui.findAll({ type: 'Text' })
  const colourOf = (text: string) => runs.find(run => run.text === text)?.props['color']
  expect(colourOf('main')).toBe('permission')
  expect(colourOf('dev')).toBe('success')
  expect(colourOf('a')).toBe('text')
  expect(runs.filter(run => run.text.endsWith('●')).some(run => run.props['color'] === 'success')).toBe(true)
  await ui.unmount()
})

test('the branches of a mindmap take turns past the last theme colour', async $ => {
  const ui = await $.ui.mount(closed('mindmap\n  root\n    A\n    B\n    C\n    D\n    E\n    F\n    G'))

  const runs = await ui.findAll({ type: 'Text' })
  const colours = ['root', 'A', 'B', 'C', 'D', 'E', 'F', 'G'].map(text => runs.find(run => run.text === text)?.props['color'])
  expect(new Set(colours.slice(1, 7)).size).toBe(6)
  expect(colours[0]).toBe('text')
  expect(colours[7]).toBe(colours[1])
  await ui.unmount()
})

test('a node a click links to a URL is drawn inside a hyperlink to it, and no other is, once links are on', { options: { links: true } }, async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A --> B\n  click B "https://b.example"'))

  const links = await ui.findAll({ type: 'Link' })
  expect(links.length).toBeGreaterThan(0)
  expect(links.every(link => link.props['href'] === 'https://b.example')).toBe(true)
  expect(links.some(link => link.text.includes('B'))).toBe(true)
  expect(links.some(link => link.text.includes('A'))).toBe(false)
  await ui.unmount()
})

test('a node a click links to a URL is drawn as plain text while links are off, as they are unless turned on', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A --> B\n  click B "https://b.example"'))

  expect(await ui.findAll({ type: 'Link' })).toEqual([])
  expect((await ui.findAll({ type: 'Text' })).some(run => run.text === 'B')).toBe(true)
  await ui.unmount()
})

test('a kind vt-mermaid does not draw shows the source', async $ => {
  const ui = await $.ui.mount(closed('pie\n  "a" : 1'))

  expect(await ui.keepsBeneath()).toBe(true)
  await ui.unmount()
})

test('a diagram that does not parse shows the source', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A -->'))

  expect(await ui.keepsBeneath()).toBe(true)
  await ui.unmount()
})

test('a diagram wider than a narrow screen shows the source', async $ => {
  const source = 'sequenceDiagram\n  participant Alice\n  participant Bob\n  participant Carol\n  participant Dave\n  participant Erin\n  participant Frank'
  const ui = await $.ui.mount({ ...closed(source), viewport: { columns: 30, rows: 40 } })

  expect(await ui.keepsBeneath()).toBe(true)
  await ui.unmount()
})

test('a diagram that fits a narrow screen draws within it', async $ => {
  const ui = await $.ui.mount({ ...closed('flowchart TD\n  A --> B'), viewport: { columns: 30, rows: 40 } })

  expect(await ui.keepsBeneath()).toBe(false)
  for (const row of await ui.findAll({ type: 'Text' })) {
    expect([...row.text].length).toBeLessThanOrEqual(28)
  }
  await ui.unmount()
})

test('a screen with no columns left beside the transcript margin shows the source', async $ => {
  const ui = await $.ui.mount({ ...closed('flowchart TD\n  A --> B'), viewport: { columns: 1, rows: 40 } })

  expect(await ui.keepsBeneath()).toBe(true)
  await ui.unmount()
})

test('an open mermaid fence holds its source behind a placeholder', async $ => {
  const ui = await $.ui.mount({ ...FENCE, props: { language: 'mermaid', source: '', isClosed: false } })

  expect((await ui.find({ type: 'Text' }))?.text).toBe('mermaid diagram…')
  expect(await ui.keepsBeneath()).toBe(false)
  await ui.unmount()
})

test('a fence in another language is left to the engine', async $ => {
  const ui = await $.ui.mount(closed('flowchart LR\n  A --> B', 'rust'))

  expect(await ui.keepsBeneath()).toBe(true)
  await ui.unmount()
})
