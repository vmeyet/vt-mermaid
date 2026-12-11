import type { Color, EngineInterface, Register, RenderViewport } from 'claude-code'

import { initSync, render } from '../vt.js'

type Run = {
  text: string
  role: string
  colour?: string
  fill?: string
  bold?: boolean
  italic?: boolean
  strikethrough?: boolean
  underline?: boolean
  url?: string
}
type Drawing = { rows: Run[][] } | { error: string; message: string }

const MERMAID = { component: 'CodeBlock', props: { language: 'mermaid' } } as const

// The columns the transcript keeps left of a reply, for the `⏺` that leads it.
const TRANSCRIPT_MARGIN = 2

// Theme keys follow the person's theme, light or dark; a role left out is drawn in the default text colour.
// A colour the diagram's source sets, `#rrggbb`, is drawn instead: the host brings it down to what the terminal shows.
const COLOURS: Readonly<Record<string, Color>> = { node: 'claude', edge: 'inactive', label: 'text', group: 'suggestion', code: 'text' }

// Code keeps the label's colour on the theme's own slight shift of the terminal's background, as a user message has.
// `userMessageBackground` is not in the public `ThemeKey` union, so no type checks it: it is the key the host draws its
// own user messages with, and a rename there would drop this background without an error.
const BACKGROUNDS: Readonly<Record<string, Color>> = { code: 'userMessageBackground' }

let renderer: Promise<typeof render> | undefined

export const register: Register = on => {
  on('ui.render', MERMAID, async ($, e, next) => {
    const { Box, Link, Text } = $.ui.resolve(e)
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
            {row.map(run => {
              const text = (
                <Text
                  color={textColour(run)}
                  backgroundColor={run.fill ?? BACKGROUNDS[run.role]}
                  weight={run.bold ? 'bold' : undefined}
                  italic={run.italic}
                  strikethrough={run.strikethrough}
                  underline={run.underline}
                >
                  {withoutControls(run.text)}
                </Text>
              )

              return run.url === undefined ? text : <Link href={run.url}>{text}</Link>
            })}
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

// A fill the source sets does not change with the theme, so text on it takes black or white, not the theme's text colour.
function textColour(run: Run): Color | undefined {
  if (run.colour !== undefined) {
    return run.colour
  }

  return run.fill === undefined ? COLOURS[run.role] : textColourOn(run.fill)
}

// Black and white stand out equally against a colour of relative luminance 0.179, as WCAG measures contrast.
function textColourOn(fill: string): Color {
  return luminance(fill) > 0.179 ? '#000000' : '#ffffff'
}

function luminance(hex: string): number {
  return 0.2126 * channel(hex, 1) + 0.7152 * channel(hex, 3) + 0.0722 * channel(hex, 5)
}

// sRGB's channel at `start` of `#rrggbb`, made linear, as WCAG's relative luminance reads it.
function channel(hex: string, start: number): number {
  const value = parseInt(hex.slice(start, start + 2), 16) / 255

  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
}

// Texts quote the untrusted source: a control character would reach the terminal as an escape.
function withoutControls(text: string): string {
  return text.replace(/\p{Cc}/gu, '')
}
