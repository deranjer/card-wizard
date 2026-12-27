import { readFileSync, readdirSync } from 'node:fs';
import assert from 'node:assert/strict';

const root = 'https://deranjer.github.io/card-wizard/';
const pages = new Map();
for (const file of readdirSync('content').filter(file => /\.mdx?$/.test(file))) {
  const slug = file.startsWith('index.') ? '' : file.replace(/\.mdx?$/, '') + '/';
  const html = readFileSync('out/' + slug + 'index.html', 'utf8');
  pages.set(root + slug, html);
}

function checkLink(url, href) {
  const link = new URL(href, url);
  if (link.origin !== new URL(root).origin) return;
  const hash = decodeURIComponent(link.hash.slice(1));
  link.hash = '';
  const target = pages.get(link.href);
  assert(target && (!hash || target.includes('id="' + hash + '"')), url + ' → ' + href);
}

const screenshots = new Set();
for (const [url, html] of pages) {
  for (const [, href] of html.matchAll(/<a\b[^>]*\bhref="([^"]+)"/g)) checkLink(url, href);
  for (const [, path] of html.matchAll(/<image\b[^>]*\bhref="\/card-wizard\/(screenshots\/[^"]+)"/g)) {
    screenshots.add(path);
  }
}
assert(screenshots.size, 'No screenshots rendered');
for (const path of screenshots) {
  const png = readFileSync('out/' + path);
  assert(png.readUInt32BE(16) === 1440 && png.readUInt32BE(20) === 960, 'Check overlay dimensions for ' + path);
}

const rust = readFileSync('../src/guides.rs', 'utf8');
assert(rust.includes('const ROOT: &str = "' + root + '"'));
const guides = [...rust.matchAll(/\bGuide\(\s*"([^"]*)"/g)];
assert(guides.length && guides.length === rust.match(/: Guide =/g)?.length, 'Check all Studio guides');
for (const [, path] of guides) checkLink(root, path);
JSON.parse(readFileSync('out/search.json', 'utf8'));
console.log(`Verified ${pages.size} pages, ${screenshots.size} screenshots, ${guides.length} Studio links and the search index.`);
