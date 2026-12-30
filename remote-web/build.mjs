/**
 * remote-web/build -- Builds the phone page into `resources/remote`, or into the folder given as argument.
 * The packages (vite, react, icons) come from the React app next to this repo; nothing is written there.
 */
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const react_app = resolve(here, '../../presenting-app');
const from_react_app = createRequire(join(react_app, 'package.json'));

/** Import a package that is installed in the React app. */
async function load(name) {
  return import(pathToFileURL(from_react_app.resolve(name)).href);
}

/** Look for packages in the React app, because this folder has no `node_modules`. */
const packages_of_react_app = {
  name: 'packages-of-react-app',
  enforce: 'pre',
  resolveId(source, importer) {
    if (/^react(-dom)?(\/|$)/.test(source)) {
      return from_react_app.resolve(source); // plugin-react makes Vite look for these below `root` only
    }
    const is_package = /^[@a-z]/i.test(source) && !/^[a-z]:/i.test(source);
    if (!is_package || !importer || importer.includes('node_modules')) {
      return null;
    }
    return this.resolve(source, join(react_app, 'src/remote/main.tsx'), { skipSelf: true });
  }
};

const { build } = await load('vite');
const { default: react } = await load('@vitejs/plugin-react');
await build({
  configFile: false,
  root: join(here, 'src/remote'),
  base: './',
  plugins: [packages_of_react_app, react()],
  build: {
    outDir: process.argv[2] ? resolve(process.argv[2]) : join(here, '../resources/remote'),
    emptyOutDir: true
  }
});
