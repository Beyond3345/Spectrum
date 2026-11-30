// Runs 2.8.1's own composer code (apps/frontend/src/diagram) to write the fixtures the studios' tests
// compare against: `node build.mjs <entry>` bundles <entry>.ts and runs it with the fixtures folder as
// its argument. Needs the 2.8 app's node_modules (`npm install` at the repo root, or
// SPECTRUM_NODE_MODULES=<folder>). 2.8.1's code is frozen, so this only runs again when an entry changes.
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import path from 'node:path';

const here = import.meta.dirname;
const entry = process.argv[2];
const modules = path.resolve(process.env.SPECTRUM_NODE_MODULES ?? path.join(here, '../../../../../../node_modules'));
const esbuild = createRequire(modules + '/')('esbuild');
const outfile = path.join(here, `${entry}.out.mjs`);
await esbuild.build({
  entryPoints: [path.join(here, `${entry}.ts`)],
  bundle: true,
  platform: 'node',
  format: 'esm',
  outfile,
  jsx: 'automatic',
  logLevel: 'warning',
  nodePaths: [modules],
  loader: { '.css': 'empty', '.svg': 'text', '.png': 'empty' },
  banner: { js: "import { createRequire as __cr } from 'node:module'; const require = __cr(import.meta.url);" },
  define: { 'import.meta.env.DEV': 'false' },
  plugins: [
    {
      // Vite's ?url imports mean nothing here
      name: 'url-stub',
      setup(build) {
        build.onResolve({ filter: /\?(url|raw|worker)$/ }, (args) => ({ path: args.path, namespace: 'stub' }));
        build.onLoad({ filter: /.*/, namespace: 'stub' }, () => ({ contents: 'export default ""', loader: 'js' }));
      }
    }
  ]
});
execFileSync(process.execPath, [outfile, path.join(here, '..')], { stdio: 'inherit' });
