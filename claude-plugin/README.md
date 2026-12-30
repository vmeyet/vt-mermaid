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
- Colours come from your theme, or from the diagram's own `classDef`, `style` and `linkStyle`, and the `rect` and `box` of a sequence diagram.
  A `stroke-width` of 3 or more draws heavy lines.
  Each branch of a git graph or of a mindmap has a colour of its own, as has each section of a timeline or a journey, and each actor of a journey.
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
claude --plugin-dir claude-plugin
tsc -p claude-plugin
```

Starting Claude Code with the mod puts the engine's types in `.claude-plugin/types/`, which `tsc` reads.
CI has no `claude` CLI: run all four by hand after a change here.

### Record the demo again

It drives the real Claude Code with this mod, so it needs `vhs`, `ffmpeg` and a signed-in `claude`, and calls the real model.

1. Run `scripts/wasm` on an up to date `main`, from the main checkout: the header shows its path.
2. From the repository's root, run `vhs claude-plugin/demo/demo.tape`.
   It writes `demo.gif` and `demo.mp4` in `claude-plugin/demo/`.
3. Play `demo.gif` and note the second the first diagram is cleared: it is the `14.5` of the two `ffmpeg` commands at the top of `demo.tape`.
4. In `claude-plugin/demo/`, run these two commands with that number.
   They crop off the prompt and the status line, and cover the plan's name.
5. Check on a few frames that no account name, plan or usage is left, then move `cropped.gif` and `cropped.mp4` over `demo.gif` and `demo.mp4`.
