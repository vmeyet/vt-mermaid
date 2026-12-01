import type { Color, EngineInterface, Register, RenderViewport } from 'claude-code'

import { initSync, render } from '../vt.js'

type Run = { text: string; role: string; bold?: boolean; italic?: boolean }
type Drawing = { rows: Run[][] } | { error: string; message: string }

const MERMAID = { component: 'CodeBlock', props: { language: 'mermaid' } } as const

// The columns the transcript keeps left of a reply, for the `⏺` that leads it.
const TRANSCRIPT_MARGIN = 2

// Theme keys follow the person's theme, light or dark; a role left out is drawn in the default text colour.
const COLOURS: Readonly<Record<string, Color>> = { node: 'claude', edge: 'inactive', label: 'text', group: 'suggestion' }

let renderer: Promise<typeof render> | undefined

export const register: Register = on => {
  on('ui.render', MERMAID, async ($, e, next) => {
    const { Box, Text } = $.ui.resolve(e)
    if (!e.props.isClosed) {
      return <Text dimColor>mermaid diagram…</Text>
    }

    const rows = await draw($, e.props.source, e.viewport)
    if (rows === undefined) {
      return next(e)
    }

    return (
      <Box flexDirection="column">
        {rows.map(row => (
          <Text>
            {row.map(run => (
              <Text color={COLOURS[run.role]} weight={run.bold ? 'bold' : undefined} italic={run.italic}>
                {withoutControls(run.text)}
              </Text>
            ))}
          </Text>
        ))}
      </Box>
    )
  })
}

async function draw($: EngineInterface, source: string, viewport: RenderViewport | undefined): Promise<Run[][] | undefined> {
  const width = viewport === undefined ? 0 : viewport.columns - TRANSCRIPT_MARGIN
  // The width crosses to WebAssembly as a u32: a negative one would wrap round to the widest drawing.
  if (width <= 0) {
    return undefined
  }
  try {
    const renderDiagram = await loadRenderer($)
    const drawing: Drawing = JSON.parse(renderDiagram(source, width))

    return 'rows' in drawing && drawing.rows.length > 0 ? drawing.rows : undefined
  } catch {
    return undefined
  }
}

function loadRenderer($: EngineInterface): Promise<typeof render> {
  renderer ??= $.wasm.compile('../vt.wasm').then(module => {
    initSync({ module })

    return render
  })

  return renderer
}

// Texts quote the untrusted source: a control character would reach the terminal as an escape.
function withoutControls(text: string): string {
  return text.replace(/\p{Cc}/gu, '')
}
