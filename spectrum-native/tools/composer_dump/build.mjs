// Bundles entry.tsx, which runs 2.8.1's own composer code (apps/frontend/src/diagram) to dump its starters, card
// drawings, symbol sets and compatibility fixtures. Needs the 2.8 app's node_modules (`npm install` at the repo root,
// or SPECTRUM_NODE_MODULES=<folder>). Then: node out.mjs "$PWD/data" "$PWD/../../../apps/frontend/src/diagram"
import { createRequire } from 'node:module';
import path from 'node:path';

const modules = path.resolve(process.env.SPECTRUM_NODE_MODULES ?? '../../../node_modules');
const esbuild = createRequire(modules + '/')('esbuild');
await esbuild.build({
  entryPoints: ['entry.tsx'],
  bundle: true,
  platform: 'node',
  format: 'esm',
  outfile: 'out.mjs',
  jsx: 'automatic',
  logLevel: 'warning',
  nodePaths: [modules],
  loader: { '.css': 'empty', '.svg': 'text', '.png': 'empty' },
  banner: { js: "import { createRequire as __cr } from 'node:module'; const require = __cr(import.meta.url);" },
  define: { 'import.meta.env.DEV': 'false' },
  plugins: [
    {
      // Vite's ?url imports (the PDF worker) mean nothing here
      name: 'url-stub',
      setup(build) {
        build.onResolve({ filter: /\?(url|raw|worker)$/ }, (args) => ({ path: args.path, namespace: 'stub' }));
        build.onLoad({ filter: /.*/, namespace: 'stub' }, () => ({ contents: 'export default ""', loader: 'js' }));
      }
    }
  ]
});
