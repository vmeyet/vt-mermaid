# Records demo.gif and demo.mp4, calling the real model: run `vhs claude-plugin/demo/demo.tape` from the repository's root.
# Then crop off the prompt box and status line, which can show account usage and background agents, and hide the plan name in the header:
#   ffmpeg -i demo.gif -vf "crop=820:812:0:0,drawbox=x=212:y=50:w=145:h=22:color=black:t=fill:enable='lt(t,14.5)',split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" cropped.gif
#   ffmpeg -i demo.mp4 -vf "crop=820:812:0:0,drawbox=x=212:y=50:w=145:h=22:color=black:t=fill:enable='lt(t,14.5)'" -c:v libx264 -pix_fmt yuv420p -crf 23 -movflags +faststart cropped.mp4

Output claude-plugin/demo/demo.gif
Output claude-plugin/demo/demo.mp4

Set Shell bash
Set FontSize 14
Set Width 820
Set Height 980
Set Padding 16
Set Framerate 12
Set Theme "Builtin Dark"
Set TypingSpeed 15ms

Hide
# A parent Claude Code session's variables would mark this one as its child.
Type `unset ${!CLAUDE@} && claude --plugin-dir ./claude-plugin --model haiku --permission-mode default --settings '{"theme":"dark","statusLine":{"type":"command","command":"true"}}'`
Enter
Sleep 8s
Show

Type "Reply with only this mermaid diagram in a mermaid code block, one statement per line, nothing else: flowchart LR; A[Push] --> B{Tests pass?}; B -->|yes| C[Deploy]; B -->|no| D[Fix]; D --> A"
Sleep 500ms
Enter
Wait+Screen@60s /│ Fix │/
Sleep 4s

Hide
Type "/clear"
Enter
Sleep 2s
Show

Type "Reply with the content of claude-plugin/demo/turn.mmd, unchanged, in a mermaid code block, nothing else."
Sleep 500ms
Enter
Wait+Screen@90s /⚑ Done/
Sleep 6s
