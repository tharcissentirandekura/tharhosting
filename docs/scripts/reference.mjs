/**
 * Writes the Code Reference pages from the doc comments in `../src`.
 * Runs before `npm run dev` and `npm run build`, so the pages match the code.
 *
 * It reads code formatted by rustfmt, line by line. It isn't a Rust parser.
 */
import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'

const DOCS = join(import.meta.dirname, '..')
const ROOT = join(DOCS, '..')

const PAGES = {
  'api/reference.md': ['src/api'],
  'services/reference.md': ['src/services'],
  'worker/reference.md': ['src/worker.rs'],
  'db/reference.md': ['src/db'],
  'domain/reference.md': ['src/domain'],
  'tools/reference.md': ['src/tools'],
  'storage/reference.md': ['src/storage'],
  'startup-reference.md': ['src/main.rs', 'src/config.rs', 'src/context.rs'],
}

/** Every Rust file under `path`, with `mod.rs` first in its folder. */
function rustFiles(path) {
  if (statSync(path).isFile()) return [path]
  const rank = (name) => (name === 'mod.rs' ? 0 : name.endsWith('.rs') ? 1 : 2)
  return readdirSync(path)
    .filter((name) => name !== 'tests.rs')
    .sort((a, b) => rank(a) - rank(b) || a.localeCompare(b))
    .flatMap((name) => rustFiles(join(path, name)))
    .filter((file) => file.endsWith('.rs'))
}

/** Reads the comment starting at line `i`. Returns its text and the next line. */
function readComment(lines, i) {
  const text = []
  if (lines[i].trim().startsWith('///')) {
    for (; lines[i]?.trim().startsWith('///'); i++) {
      text.push(lines[i].trim().replace(/^\/\/\/ ?/, ''))
    }
    return [text.join('\n'), i]
  }
  for (; ; i++) {
    const last = lines[i].includes('*/')
    text.push(
      lines[i]
        .trim()
        .replace(/^\/\*[*!] ?/, '')
        .replace(/\s*\*\/$/, '')
        .replace(/^\* ?/, ''),
    )
    if (last) return [text.join('\n').trim(), i + 1]
  }
}

/** Turns rustdoc text into markdown that VitePress accepts. */
function toMarkdown(doc) {
  return doc
    .split(/(```[\s\S]*?```)/)
    .map((part) =>
      part.startsWith('```')
        ? part
        : part
            .replace(/^\[`[^\]]+`\]: .*$/gm, '') // link targets
            .replace(/\[(`[^`]+`)\](\([^)]*\))?/g, '$1') // links to Rust items
            .replace(/^# (.+)$/gm, '**$1**')
            .split(/(`[^`]*`)/)
            .map((s) => (s.startsWith('`') ? s : s.replace(/</g, '&lt;')))
            .join(''),
    )
    .join('')
    .trim()
}

/** A struct or enum as code, without its private fields. */
function definition(lines, start) {
  if (!lines[start].endsWith('{')) return lines[start]
  const isEnum = /\benum\b/.test(lines[start])
  const kept = []
  let hidden = false
  let comment = []

  for (let i = start + 1; lines[i] !== '}'; ) {
    const line = lines[i]
    if (/^ {4}(\/\*\*|\/\/\/)/.test(line)) {
      const [text, next] = readComment(lines, i)
      comment = text.split('\n').map((l) => `    // ${l}`.trimEnd())
      i = next
      continue
    }
    if (/^ {4}(#|\/\/)/.test(line) || !line.trim()) {
      i++
      continue
    }
    const visible = isEnum || /^ {4}pub\b/.test(line)
    if (visible) kept.push(...comment, line)
    else hidden = true
    comment = []
    // An item over several lines ends at the next line with its indentation.
    if (/[{(]$/.test(line)) {
      for (i++; !/^ {4}[})]/.test(lines[i]); i++) if (visible) kept.push(lines[i])
      if (visible) kept.push(lines[i])
    }
    i++
  }
  if (hidden) kept.push('    // private fields')
  return [lines[start], ...kept, '}'].join('\n')
}

/** The reference section of one file, or '' if there is nothing to show. */
function fileSection(file) {
  const source = readFileSync(file, 'utf8').split(/^#\[cfg\(test\)\]$/m)[0]
  const lines = source.split('\n')
  const out = []
  let intro = ''
  let doc = ''
  let owner = ''

  for (let i = 0; i < lines.length; ) {
    const line = lines[i]

    if (line.startsWith('/*!')) {
      ;[intro, i] = readComment(lines, i)
      continue
    }
    if (/^( {4})?(\/\*\*|\/\/\/)/.test(line)) {
      ;[doc, i] = readComment(lines, i)
      continue
    }
    if (/^\s*#\[/.test(line)) {
      i++
      continue
    }

    const impl = line.match(/^impl(?:<[^>]*>)? (\w+)(?:<[^>]*>)? \{/)
    if (impl) owner = impl[1]
    else if (line === '}') owner = ''

    const item = line.match(
      /^( {4})?(?:pub(?:\(in [\w:]+\)|\(crate\))? )?(?:async )?(fn|struct|enum|type) (\w+)/,
    )
    const isPublic = /^\s*pub(\(in|\(crate| )/.test(line) || /fn main\(/.test(line)

    if (item && isPublic && (!item[1] || owner)) {
      const [, , kind, name] = item
      let code
      if (kind === 'fn') {
        let end = i
        while (!/[{;]$/.test(lines[end])) end++
        code = lines
          .slice(i, end + 1)
          .map((l) => l.slice(item[1] ? 4 : 0))
          .join('\n')
          .replace(/\s*[{;]$/, '')
      } else {
        code = definition(lines, i)
      }
      const title = item[1] ? `#### ${owner}::${name}` : `### ${name}`
      out.push(title, '```rust\n' + code + '\n```')
      if (doc) out.push(toMarkdown(doc))
    }
    doc = ''
    i++
  }

  if (!out.length && !intro) return ''
  const heading = `## ${relative(ROOT, file)}`
  return [heading, intro && toMarkdown(intro), ...out].filter(Boolean).join('\n\n')
}

for (const [page, sources] of Object.entries(PAGES)) {
  const sections = sources
    .flatMap((source) => rustFiles(join(ROOT, source)))
    .map(fileSection)
    .filter(Boolean)
  const text = [
    '<!-- Generated by scripts/reference.mjs. Edit the comments in src/ instead. -->',
    '# Code Reference',
    'Taken from the comments in the source code. Private items and tests are left out.',
    ...sections,
  ].join('\n\n')
  writeFileSync(join(DOCS, page), text + '\n')
}
console.log(`wrote ${Object.keys(PAGES).length} reference pages`)
