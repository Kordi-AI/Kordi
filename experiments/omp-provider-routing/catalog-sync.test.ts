import { expect, test } from 'bun:test';
import path from 'node:path';
import { buildCatalogOutput } from './catalog-builder';

// Regenerates the model catalog in memory (from the pinned OMP catalogs in
// this package's node_modules and shared/model-catalog/curated.json) and
// asserts it deep-equals the checked-in shared/model-catalog/catalog.json.
//
// If a catalog package is bumped or the overlay edited without re-running
// `bun run export-catalog.ts`, this test fails so the checked-in catalog can
// never silently drift.
test('checked-in model catalog matches the pinned OMP catalogs and the curated overlay', async () => {
  const regenerated = await buildCatalogOutput();

  const checkedInPath = path.join(import.meta.dir, '../../shared/model-catalog/catalog.json');
  const checkedIn = await Bun.file(checkedInPath).json();

  expect(regenerated).toEqual(checkedIn);
  expect(JSON.stringify(await buildCatalogOutput(), null, 2) + '\n').toBe(await Bun.file(checkedInPath).text());
});

test('GitLab callback instructions refer to Kordi in the bundled catalog', async () => {
  const { providers } = await buildCatalogOutput();
  const directions = providers.find(provider => provider.id === 'gitlab-duo-agent')?.login.instructions;
  expect(directions).toContain('vscode://');
  expect(directions).toContain('Kordi');
});
