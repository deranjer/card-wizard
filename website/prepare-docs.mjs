// Build from the same Markdown shipped with Studio and linked from GitHub.
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';

mkdirSync('content', { recursive: true });
const read = file => readFileSync('../' + file, 'utf8');
const pages = [];
function page(slug, title, description, body) {
  pages.push(slug);
  const content = body.trim().replace(/^# .*\n/, '')
    .replace(/\]\(\.\.\//g, '](https://github.com/deranjer/card-wizard/blob/main/')
    .replaceAll('studio.md#design-and-data', 'editing.md#design-and-data')
    .replaceAll('studio.md#review-and-production', 'printing.md#review-and-production')
    .replaceAll('studio.md#live-editing-with-codex-desktop', 'live-editing.md#live-editing-with-codex-desktop')
    .replace(/\]\((?:docs\/)?([\w-]+)\.md/g, '](/$1/');
  writeFileSync('content/' + slug + '.md', [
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
page('editing', 'Cards and spreadsheets', 'Work with shared designs, individual cards and workbook imports.',
  sections('Design and data', 'Editing a game'));
page('printing', 'Print and export', 'Proof both faces, calibrate your printer and export PDF or PNG files.',
  sections('Review and production'));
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
