import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const readStyle = (name: string) => readFileSync(new URL(`../src/styles/${name}`, import.meta.url), 'utf8');

const pinCss = readStyle('pinned-message-stack.css');
const themeCss = readStyle('theme-tokens.css');
const paletteCss = readStyle('theme-palette.css');

function listRules() {
  return pinCss.split('\n').filter((line) => line.startsWith('.app-pin-list-'));
}

test('pinned message list dialog paints an opaque surface', () => {
  const dialog = listRules().find((line) => line.startsWith('.app-pin-list-dialog {'));
  assert.ok(dialog, 'Missing .app-pin-list-dialog rule');
  assert.match(dialog, /background:\s*var\(--app-transient-surface-fallback\);/);
  // theme-palette.css binds --app-transient-surface-bg to translucent glass meant for blurred popovers.
  assert.doesNotMatch(dialog, /--app-transient-surface-bg/);
  assert.match(dialog, /color:\s*var\(--app-transient-text\)/);
  assert.match(dialog, /border:\s*1px solid var\(--app-transient-border\)/);
  assert.match(dialog, /box-shadow:\s*var\(--app-transient-shadow\)/);
});

test('the transient fallback resolves to an opaque palette surface', () => {
  assert.match(paletteCss, /--app-transient-surface-fallback:\s*var\(--app-palette-surface\);/);
  const surfaces = [...paletteCss.matchAll(/--app-palette-surface:\s*([^;]+);/g)].map((match) => match[1]);
  assert.ok(surfaces.length >= 2, 'Expected light and dark palette surfaces');
  for (const value of surfaces) {
    if (value.startsWith('var(')) continue;
    assert.doesNotMatch(value, /\//, `${value} is translucent`);
  }
});

test('pinned message list only uses tokens the app theme defines', () => {
  const used = new Set<string>();
  for (const line of listRules()) {
    for (const match of line.matchAll(/var\((--[\w-]+)/g)) used.add(match[1]);
  }
  assert.ok(used.size > 0);
  const lightTheme = themeCss.slice(themeCss.indexOf('body.theme-light, .kordi-app.theme-light, .app-transient-theme-light'));
  for (const token of used) {
    const definition = new RegExp(`${token}\\s*:`);
    assert.match(themeCss, definition, `${token} is not defined in theme-tokens.css`);
    if (token.startsWith('--app-transient-')) {
      assert.match(lightTheme, definition, `${token} has no light theme value`);
    }
  }
});

test('pinned banner only uses tokens the app theme defines', () => {
  const blocks = [...pinCss.matchAll(/(\.app-pin-stack[^{]*)\{([^}]*)\}/g)].map((match) => match[2]);
  const declared = new Set([...pinCss.matchAll(/(--[\w-]+)\s*:/g)].map((match) => match[1]));
  const used = new Set<string>();
  for (const block of blocks) {
    // A token read with a fallback is an optional override.
    for (const match of block.matchAll(/var\((--[\w-]+)\s*\)/g)) used.add(match[1]);
  }
  assert.ok(used.size > 0);
  // The banner is neutral: no accent color for the heading, marker or button.
  assert.doesNotMatch(blocks.join('\n'), /accent/);
  for (const token of used) {
    if (declared.has(token)) continue;
    assert.match(`${themeCss}\n${paletteCss}`, new RegExp(`${token}\\s*:`), `${token} is not defined by the app theme`);
  }
});
