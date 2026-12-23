// npm run check-opentmf -w @tm-hub/server [-- --dry-run]
// Reads the releases of every OpenTMF source now (OPENTMF_SOURCES, src/sources/opentmf.ts), prints what came in,
// left or failed, and rebuilds and re-signs the index when something changed. For operators, on the box, right after
// a plugin release (the hub also checks by itself every CRAWL_ACTIVE_MIN minutes). --dry-run prints the block only.
import { loadConfig } from '../src/config.ts';
import { createCtx } from '../src/ctx.ts';
import { checkOpentmf, currentOpentmfBlock } from '../src/sources/opentmf.ts';
import { rebuildIndex } from '../src/services/hubindex.ts';

const ctx = await createCtx(loadConfig());
if (process.argv.includes('--dry-run')) {
  console.log(JSON.stringify(await currentOpentmfBlock(ctx) ?? null, null, 2));
} else {
  const r = await checkOpentmf(ctx, { force: true });
  for (const x of r.added) console.log(`added   ${x}`);
  for (const x of r.removed) console.log(`removed ${x}`);
  for (const x of r.failed) console.log(`FAILED  ${x}`);
  for (const x of r.errors) console.log(`ERROR   ${x}`);
  if (r.changed) {
    const idx = await rebuildIndex(ctx);
    console.log('index rebuilt, seq', JSON.parse(Buffer.from(idx.payload, 'base64').toString('utf8')).seq);
  } else console.log('nothing changed');
}
await ctx.db.destroy();
