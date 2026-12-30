# vt-mermaid for Claude Code

A Claude Code mod that draws the ` ```mermaid ` blocks of Claude's replies as coloured diagrams in your terminal, with [vt-mermaid](https://github.com/vmeyet/vt-mermaid).

![Claude Code replies with two mermaid blocks, drawn as coloured diagrams](demo/demo.gif)

## Install

At the prompt of a Claude Code session in the terminal:

```text
/plugin marketplace add vmeyet/claude-plugins
/plugin install vt-mermaid@vmeyet
```

The older `/plugin marketplace add vmeyet/vt-mermaid` still works.

## What you see

- Each ` ```mermaid ` block is drawn as a diagram, as wide as the reply has room for.
- Colours come from your theme, or from the diagram's own `classDef`, `style` and `linkStyle`.
  A `stroke-width` of 3 or more draws heavy lines.
  Each branch of a git graph or of a mindmap has a colour of its own.
  On a `fill`, text and lines with no colour of their own are drawn black or white, whichever reads better.
- Bold, italic, struck-through and underlined text (`<b>`, `**bold**`, `<i>`, `<s>`, `<u>`…) looks as it does in mermaid.
- Text in `<code>` is drawn on a soft background.
- Font Awesome icons (`fa:fa-check`, `fa:fa-user`…) are drawn as symbols (`✓`, `☻`), or left out when there is none.
- While Claude is still writing the block, one grey line stands in for it.
- When the terminal changes width, the diagram is drawn again to fit.

## Links

A node that a `click` links to a URL can be drawn as a terminal hyperlink (OSC 8).
This is off by default.
To turn it on, set the mod's `links` option in `/config`.
Do so only if your terminal shows hyperlinks.
Other terminals write each URL after its text, which breaks the drawing.

## When you see the source instead

The mod shows the Mermaid source, as Claude Code does without it, when:

- the kind of diagram is not drawn yet (`pie`, `xychart`, `sankey`…);
- the source does not parse;
- the drawing does not fit the screen, or is over a size limit;
- the diagram takes too long to draw: over 0.15 to 0.35 s, as the reply waits for it;
- you are not in the terminal: the desktop app, VS Code and the mobile app always show the source.

## Develop

`scripts/wasm`, run from the repository's root, builds `vt.wasm`, `vt.js` and `vt.d.ts`.
These files are committed, so installing needs no build.

```sh
claude plugin validate claude-plugin
claude plugin test claude-plugin
tsc -p claude-plugin
claude --plugin-dir claude-plugin
```

The test run puts the engine's types in `.claude-plugin/types/`, which `tsc` reads.
CI has no `claude` CLI: run the first three by hand after a change here.

`vhs claude-plugin/demo/demo.tape`, from the repository's root, records `demo/demo.gif` and `demo/demo.mp4` again.
It drives the real Claude Code with this mod and calls the real model.
