// Build from the same Markdown shipped with Studio and linked from GitHub.
import { existsSync, readFileSync, mkdirSync, writeFileSync, unlinkSync } from 'node:fs';

mkdirSync('content', { recursive: true });
const read = file => readFileSync('../' + file, 'utf8');
const pages = [];
// Insert figures at stable guide headings without adding markup to the offline manual.
const figures = {
  index: { 'Make a working copy': 'workspace', 'Check the backs and print': 'review' },
  studio: { 'Autosave and recovery': 'autosave' },
  workspace: { 'Layers': 'workspace' },
  templates: { 'Give one card a different layout': 'duplicate' },
  editing: { 'Design and data': 'sheet' },
  artwork: { 'Add artwork to one card': 'images' },
  fonts: { 'Import a typeface': 'typography' },
  printing: { 'Review and production': 'both', 'Page setup': 'print', 'Calibrate duplex printing': 'setup' },
  'live-editing': { 'Live editing with Codex Desktop': 'file' },
};
function page(slug, title, description, body) {
  pages.push(slug);
  let content = body.trim().replace(/^# .*\n/, '')
    .replace(/\]\(\.\.\//g, '](https://github.com/deranjer/card-wizard/blob/main/')
    .replace(/\]\((?:docs\/)?([\w-]+)\.md(#[\w-]+)?/g, (_, file, hash = '') => {
      const destination = file === 'studio' && hash ? {
        '#design-and-data': 'editing',
        '#layers': 'workspace',
        '#review-and-production': 'printing',
        '#calibrate-duplex-printing': 'printing',
        '#live-editing-with-codex-desktop': 'live-editing',
      }[hash] : undefined;
      return '](/' + (destination || file) + '/' + hash;
    });
  for (const [heading, name] of Object.entries(figures[slug] ?? {})) {
    const marker = '# ' + heading + '\n';
    if (!content.includes(marker)) throw Error('Missing screenshot heading ' + heading);
    content = content.replace(marker, marker + '\n<Screenshot name="' + name + '" />\n');
  }
  const ext = figures[slug] ? '.mdx' : '.md';
  const previous = 'content/' + slug + (figures[slug] ? '.md' : '.mdx');
  if (existsSync(previous)) unlinkSync(previous);
  writeFileSync('content/' + slug + ext, [
    '---', 'title: ' + JSON.stringify(title), 'description: ' + JSON.stringify(description),
    '---', '', content.trim(), '',
  ].join('\n'));
}

page('index', 'Your first deck', 'Install Studio and print a two-sided test sheet from the Wayfarers sample.', read('docs/getting-started.md'));
const guide = read('docs/studio.md').split(/^## /m).slice(1);
function sections(...titles) {
  return titles.map(title => {
    const i = guide.findIndex(section => section.startsWith(title + '\n'));
    if (i < 0) throw Error('Missing guide section ' + title);
    return '## ' + guide.splice(i, 1)[0];
  }).join('\n');
}
page('studio', 'Projects and recovery', 'Save your work, restore a snapshot and check for updates.',
  sections('Saving', 'Version and release checks'));
page('workspace', 'Workspace and layers', 'Navigate decks, resize cards and find properties in the Inspector.',
  sections('Workspace navigation', 'Inspector pickers'));
page('templates', 'Shared templates', 'Preview a layout and give one card its own design.', read('docs/templates.md'));
page('artwork', 'Artwork and images', 'Assign, replace and relink card illustrations.', read('docs/artwork.md'));
page('fonts', 'Fonts and typography', 'Import a font into a deck and use it on a text layer.', read('docs/fonts.md'));
page('editing', 'Cards and spreadsheets', 'Work with shared designs, individual cards and workbook imports.',
  sections('Design and data', 'Editing a game'));
page('printing', 'Print and export', 'Proof both faces, calibrate your printer and export PDF or PNG files.',
  sections('Review and production'));
page('troubleshooting', 'Troubleshooting', 'Resolve common editing, import, recovery and printing problems.', read('docs/troubleshooting.md'));
pages.push('---Automation---');
page('live-editing', 'Connect to Codex', 'Set up live editing or run a separate headless session.',
  sections('Live editing with Codex Desktop'));
page('studio-mcp', 'MCP tool reference', 'Look up tool arguments and follow an example design workflow.', read('docs/studio-mcp.md'));
pages.push('---Development---');
page('testing', 'Build and test', 'Run Studio locally and exercise the recovery workflow.',
  read('README.md').split('## Run from source')[1].split('See the [Studio guide]')[0] +
  sections('Developer checks') + '\n' + read('TESTING.md').replace(/^# .*\n/, ''));
page('studio-releases', 'Releases', 'Package and publish the desktop app for all four targets.', read('docs/studio-releases.md'));
page('studio-verification', 'Verification notes', 'Review previous release checks, performance measurements and manual test results.', read('docs/studio-verification.md'));
page('studio-feature-gap', 'Feature status', 'Track implemented workflows and remaining gaps.', read('docs/studio-feature-gap.md'));
page('workspace-backlog', 'Workspace backlog', 'Explore deferred workspace proposals.', read('docs/workspace-backlog.md'));
if (guide.length) throw Error('Unassigned Studio guide section: ' + guide[0]);
writeFileSync('content/meta.json', JSON.stringify({ pages }));
