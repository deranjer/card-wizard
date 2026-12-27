import { readFileSync, readdirSync } from 'node:fs';
import assert from 'node:assert/strict';

const root = 'https://deranjer.github.io/card-wizard/';
const pages = new Map();
for (const file of readdirSync('content').filter(file => file.endsWith('.md'))) {
  const slug = file === 'index.md' ? '' : file.slice(0, -3) + '/';
  const html = readFileSync('out/' + slug + 'index.html', 'utf8');
  pages.set(root + slug, html);
}

for (const [url, html] of pages) {
  for (const [, href] of html.matchAll(/<a\b[^>]*\bhref="([^"]+)"/g)) {
    const link = new URL(href, url);
    if (link.origin !== new URL(root).origin) continue;
    const hash = decodeURIComponent(link.hash.slice(1));
    link.hash = '';
    const target = pages.get(link.href);
    assert(target && (!hash || target.includes('id="' + hash + '"')), url + ' → ' + href);
  }
}
JSON.parse(readFileSync('out/search.json', 'utf8'));
console.log('Verified internal links across ' + pages.size + ' pages and parsed search index.');
