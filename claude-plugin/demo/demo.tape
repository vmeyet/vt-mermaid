# Records demo.gif, calling the real model: run `vhs claude-plugin/demo/demo.tape` from the repository's root.

Output claude-plugin/demo/demo.gif

Set Shell bash
Set FontSize 16
Set Width 1150
Set Height 620
Set Padding 16
Set Theme "Builtin Dark"
Set TypingSpeed 20ms

Hide
# A parent Claude Code session's variables would mark this one as its child.
Type `unset ${!CLAUDE@} && claude --plugin-dir ./claude-plugin --model haiku --permission-mode default --settings '{"theme":"dark","statusLine":{"type":"command","command":"true"}}'`
Enter
Sleep 8s
Show

Type "Reply with only this mermaid diagram in a mermaid code block, one statement per line, nothing else: flowchart LR; A[Push] --> B{Tests pass?}; B -->|yes| C[Build]; B -->|no| D[Fix]; D --> A; subgraph Release; C --> E[Deploy]; end"
Sleep 500ms
Enter
Wait+Screen@60s /╭─ Release/
Sleep 5s
