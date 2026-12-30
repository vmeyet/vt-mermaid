// Draws the diagram on stdin with mermaid's own text output, at most argv[1] columns wide where it can; the scoreboard
// runs it from the folder install.sh fills.
// Exit 2: mermaid's typed error, a refusal. Exit 3: any other throw or its INTERNAL error, a crash.
import mermaid from 'mermaid'

const chunks = []
for await (const chunk of process.stdin) chunks.push(chunk)
try {
  const ascii = { charset: 'unicode', maxWidth: Number(process.argv[1]) }
  const { text } = await mermaid.render('scoreboard', Buffer.concat(chunks).toString('utf8'), { format: 'ascii', ascii })
  process.stdout.write(text)
} catch (error) {
  process.stderr.write(`${error?.shortMessage ?? error?.message ?? error}\n`)
  process.exitCode = error?.name === 'MermaidError' && error.code !== 'INTERNAL' ? 2 : 3
}
