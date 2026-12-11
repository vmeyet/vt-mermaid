# vt-mermaid for Claude Code

A Claude Code mod that draws the ` ```mermaid ` blocks of Claude's replies as coloured text, with [vt-mermaid](https://github.com/vmeyet/vt-mermaid).

![Claude replies with a mermaid block, drawn as a coloured diagram](demo/demo.gif)

## Install

At the prompt of a Claude Code session in the terminal:

```text
/plugin marketplace add vmeyet/vt-mermaid
/plugin install vt-mermaid@vt-mermaid
```

## What it does

- A closed `mermaid` block is drawn as a diagram, as wide as the reply leaves room for, in your theme's colours, or in those its `classDef`, `style` and `linkStyle` set.
- A `stroke-width` of 3 or more draws heavy lines, and text and lines on a `fill` with no colour of their own is drawn in black or white, whichever reads better on it.
- Text a label's markup sets bold, italic, struck through or underlined (`<b>`, `**md**`, `<s>`, `<u>`…) is drawn so, where mermaid shows it so.
- Text inside `<code>` in a label is drawn on a soft background, your theme's shade behind your own messages.
- A Font Awesome icon in a label (`fa:fa-check`, `fab:fa-github`…) is drawn as a symbol (`✓`, `🚗`) where one stands for it, else left out, where mermaid shows it.
- A node a `click` links to a URL is drawn as a hyperlink to it (OSC 8) once you turn on the mod's `links` option in `/config` (off by default).
  Turn it on only in a terminal that draws hyperlinks: another one writes each link's URL after its text, which breaks the drawing.
- While the block streams, one dim line stands in for it.
- A diagram vt-mermaid does not draw shows as the source: a kind not drawn yet, a source that does not parse, a drawing too wide for the screen, or one over a limit.
- A width change draws the diagram again at the new width.
- The terminal alone draws it: the desktop app, VS Code and the mobile app show the source.

The mod cannot cut a drawing short, so it gives each diagram a bounded amount of work, 0.15 to 0.35 s at most, and shows the source of one needing more; the reply waits for it.

## Develop

`vt.wasm`, `vt.js` and `vt.d.ts` are built by `scripts/wasm` from the repository's root and committed, so an install needs no build.

```sh
claude plugin validate claude-plugin
claude plugin test claude-plugin
tsc -p claude-plugin
claude --plugin-dir claude-plugin
```

The test run lays the engine's types in `.claude-plugin/types/`, which `tsc` reads.
CI has no `claude` CLI: run the first three by hand after a change here.

`vhs claude-plugin/demo/demo.tape`, from the repository's root, records `demo/demo.gif` again; it calls the real model.
