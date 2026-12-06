import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { readDesktopShellCss } from './helpers/readDesktopStyles';

function source(relativePath: string) {
  return readFileSync(new URL(`../src/${relativePath}`, import.meta.url), 'utf8');
}

function cssBlock(css: string, selector: string) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return Array.from(css.matchAll(new RegExp(`${escaped}\\s*\\{([^}]*)\\}`, 'g')), match => match[1]).join('\n');
}

test('split chat panes share one header, tab, and content geometry contract', () => {
  const chatsPage = source('pages/ChatsPage.tsx');
  const companionLayout = source('pages/chatsPage.companionLayout.tsx');
  const mainHeader = source('pages/chatsPage.mainHeader.tsx');
  const companionHeader = source('pages/chatsPage.companionHeader.tsx');
  const mainWorkspace = source('pages/chatsPage.mainWorkspace.tsx');
  const companionWorkspace = source('pages/chatsPage.companionWorkspace.tsx');
  const css = readDesktopShellCss();

  assert.match(chatsPage, /<ChatCompanionLayout/);
  assert.match(companionLayout, /app-chat-split-workspace/);
  assert.match(companionLayout, /data-chat-split-workspace="true"/);

  for (const header of [mainHeader, companionHeader]) {
    assert.match(header, /app-page-header app-chat-pane-header/);
    assert.match(header, /app-chat-pane-title-row/);
    assert.match(header, /app-chat-pane-metadata-row/);
    assert.doesNotMatch(header, /min-h-\[84px\]|pb-8 pt-2\.5/);
  }

  const workspaceTokens = cssBlock(css, '.app-chat-split-workspace');
  assert.match(workspaceTokens, /--app-chat-pane-header-height:\s*5\.75rem/);
  assert.match(workspaceTokens, /--app-chat-pane-header-inline:\s*1rem/);
  assert.match(workspaceTokens, /--app-chat-pane-tab-height:\s*2\.125rem/);
  assert.match(workspaceTokens, /--app-chat-pane-detail-top:\s*0\.75rem/);

  const headerGeometry = cssBlock(css, '.app-chat-pane-header');
  assert.match(headerGeometry, /height:\s*var\(--app-chat-pane-header-height\)/);
  assert.match(headerGeometry, /min-height:\s*var\(--app-chat-pane-header-height\)/);
  assert.match(headerGeometry, /padding:[^;]*var\(--app-chat-pane-header-inline\)[^;]*var\(--app-chat-pane-tab-height\)/);

  const titleGeometry = cssBlock(css, '.app-chat-pane-title-row');
  assert.match(titleGeometry, /width:\s*100%/);
  assert.match(titleGeometry, /min-width:\s*0/);
  assert.match(companionHeader, /className="flex min-w-0 flex-1 items-center gap-2"/);
  assert.match(companionHeader, /app-page-header-title-row app-chat-pane-title-row flex min-w-0 w-full items-center/);
  assert.match(companionHeader, /<h2\s+className="app-companion-pane-title min-w-0 w-full truncate text-\[17px\] font-semibold leading-6"/);
  assert.doesNotMatch(companionHeader, /app-chat-pane-title-row[^"\n]*max-w-/);
  assert.doesNotMatch(mainHeader, /<h2 className="[^"]*max-w-/);

  const tabGeometry = cssBlock(css, '.app-chat-destination-tabs');
  assert.match(tabGeometry, /right:\s*var\(--app-chat-pane-header-inline\)/);
  assert.match(tabGeometry, /left:\s*calc\(var\(--app-chat-pane-header-inline\) - var\(--app-chat-pane-tab-inline\)\)/);
  assert.match(tabGeometry, /height:\s*var\(--app-chat-pane-tab-height\)/);

  // On the native title row both tab rows are only the tab strip and its 1px border, with tab icons on the avatar column.
  const nativeTabHeader = cssBlock(css, '.app-chat-pane-header.app-chat-native-metadata-header');
  assert.match(nativeTabHeader, /--app-chat-pane-header-inline:\s*16px/);
  const nativeMainTabRow = cssBlock(css, '.app-chat-pane-header.app-chat-native-metadata-header[data-has-destinations]');
  assert.match(nativeMainTabRow, /padding-top:\s*0/);
  assert.match(nativeMainTabRow, /padding-bottom:\s*var\(--app-chat-pane-tab-height\)/);
  const nativeCompanionTabRow = cssBlock(css, '.app-page-header.app-chat-pane-header.app-companion-tabbed-header.app-chat-native-metadata-header');
  assert.match(nativeCompanionTabRow, /height:\s*calc\(var\(--app-chat-pane-tab-height\) \+ 1px\)/);

  // Neutral tabs: the text color marks the open tab and hover changes only the label color.
  assert.match(cssBlock(css, '.app-chat-destination-tab-active::after'), /background:\s*var\(--utility-foreground\)/);
  const tabHover = cssBlock(css, '.app-chat-destination-tab:hover,\n.app-chat-destination-tab-active');
  assert.match(tabHover, /color:\s*var\(--utility-foreground\)/);
  assert.doesNotMatch(tabHover, /background/);
  assert.doesNotMatch(css.match(/\.app-chat-destination-tab[^{]*\{[^}]*\}/g)!.join('\n'), /--app-chat-accent/);

  for (const workspace of [mainWorkspace, companionWorkspace]) {
    assert.match(workspace, /app-chat-pane-transcript-scroll/);
  }
  const transcriptGeometry = cssBlock(css, '.app-chat-pane-transcript-scroll');
  assert.match(transcriptGeometry, /padding:\s*var\(--app-chat-pane-transcript-block\) var\(--app-chat-pane-transcript-inline\) 0\.25rem/);
  // Rows scrolled under the header fade over 16px, inside the 20px leading padding.
  assert.match(transcriptGeometry, /(?<!-webkit-)mask-image:\s*linear-gradient\(to bottom, transparent, #000 16px\)/);
  assert.match(transcriptGeometry, /-webkit-mask-image:\s*linear-gradient\(to bottom, transparent, #000 16px\)/);

  // The line between the panes is the sidebar seam from the top of the window, with a neutral, grip-free rest state.
  assert.match(cssBlock(css, '.kordi-app .app-chat-split-workspace'), /--app-chat-pane-divider:\s*var\(--app-workspace-seam\)/);
  assert.match(cssBlock(css, '.app-chat-split-divider:hover'), /color-mix\(in oklab, var\(--utility-foreground\) 28%, transparent\)/);
  assert.doesNotMatch(cssBlock(css, '.app-chat-split-divider:hover'), /--app-chat-accent/);
  assert.match(cssBlock(css, '.app-chat-split-grip'), /opacity:\s*0;/);
  assert.match(cssBlock(css, '.app-chat-split-divider:is(:hover, :focus-visible) .app-chat-split-grip'), /opacity:\s*\.8/);
  assert.match(cssBlock(css, 'html:is(.kordi-native-shell, .kordi-browser-shell) .app-native-companion-titlebar[data-open="true"]::before'), /background:\s*var\(--app-workspace-seam\)/);
  assert.doesNotMatch(companionWorkspace, /opacity-45|group-hover:opacity/);

  // On the titlebar the strip has no blur, ends on the 12px button edge, and its open tab is flat at 13px/500.
  assert.match(cssBlock(css, '.kordi-app .app-native-companion-titlebar > .app-native-companion-titlebar-surface > .app-page-header.app-chat-pane-header'), /backdrop-filter:\s*none/);
  const documentTabs = source('styles/document-tabs.css');
  assert.match(cssBlock(documentTabs, '.app-native-companion-titlebar .app-page-header.app-chat-pane-header.app-document-tabs-header'), /padding-right:\s*12px/);
  assert.match(nativeCompanionTabRow, /padding-right:\s*12px/);
  assert.match(cssBlock(documentTabs, ".app-native-companion-titlebar .app-document-tabs .app-document-tab > [role='tab']"), /font-size:\s*13px;\s*font-weight:\s*500/);
  assert.match(cssBlock(documentTabs, ".app-native-companion-titlebar .app-document-tab:not(:hover):not(:has(:focus-visible)) kbd"), /display:\s*none/);

  const detailGeometry = cssBlock(css, '.app-right-detail-page-content');
  assert.match(detailGeometry, /padding:\s*var\(--app-chat-pane-detail-top\) var\(--app-chat-pane-detail-inline\) 2\.5rem/);
});
