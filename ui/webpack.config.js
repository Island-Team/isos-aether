const fs = require('node:fs');
const path = require('path');
const webpack = require('webpack');

const chillRoundDir = path.dirname(require.resolve('@chinese-fonts/hcqyt/package.json')) + path.sep;

function workbenchStyles(source, { resourcePath }) {
  if (!resourcePath.startsWith(chillRoundDir)) return source;

  // The package names the bold face separately. Group both weights and leave
  // Latin glyphs to the existing UI, heading and monospace font stacks.
  return source
    .replaceAll('font-family:"寒蝉全圆体 Bold"', 'font-family:"寒蝉全圆体"')
    .replace(/@font-face\s*\{[^}]*unicode-range:([^;}]+)[^}]*\}/g, (face, ranges) => {
      const cjk = ranges.split(',').filter((range) => parseInt(range.slice(2), 16) >= 0x3000);
      return cjk.length ? face.replace(ranges, cjk.join(',')) : '';
    });
}

class WorkbenchHtmlPlugin {
  apply(compiler) {
    const name = 'WorkbenchHtmlPlugin';
    const templatePath = path.join(compiler.context, 'public/index.html');
    const faviconPath = path.join(compiler.context, 'src/assets/brand/isos-mark.svg');
    compiler.hooks.thisCompilation.tap(name, (compilation) => {
      compilation.fileDependencies.add(templatePath);
      compilation.fileDependencies.add(faviconPath);
      compilation.hooks.processAssets.tap(
        {
          name,
          stage: webpack.Compilation.PROCESS_ASSETS_STAGE_REPORT,
        },
        () => {
          const base = compilation.outputOptions.publicPath;
          const scripts = compilation.entrypoints
            .get('main')
            .getFiles()
            .filter((file) => file.endsWith('.js') && !file.endsWith('.hot-update.js'))
            .map((file) => `<script defer src="${base}${file}"></script>`)
            .join('\n');
          const favicon = `<link rel="icon" type="image/svg+xml" href="${base}isos-mark.svg">`;
          const html = fs
            .readFileSync(templatePath, 'utf8')
            .replace('</head>', `${favicon}\n${scripts}\n</head>`);
          compilation.emitAsset('index.html', new webpack.sources.RawSource(html));
          compilation.emitAsset(
            'isos-mark.svg',
            new webpack.sources.RawSource(fs.readFileSync(faviconPath)),
          );
        },
      );
    });
  }
}

module.exports = (env = {}, argv = {}) => {
  const target = env.target === 'hosted' ? 'hosted' : 'local';
  const development = argv.mode === 'development';
  const host = process.env.ISOSUI_HOST || '127.0.0.1';
  const port = Number(process.env.ISOSUI_PORT || 17003);
  const apiOrigin = process.env.ISOSUI_API_ORIGIN || 'http://127.0.0.1:17000';
  const parsedApi = new URL(apiOrigin);
  if (
    parsedApi.protocol !== 'http:' ||
    parsedApi.hostname !== '127.0.0.1' ||
    !parsedApi.port ||
    parsedApi.pathname !== '/' ||
    parsedApi.search ||
    parsedApi.hash ||
    parsedApi.username ||
    parsedApi.password
  ) {
    throw new Error('ISOSUI_API_ORIGIN must be http://127.0.0.1:<port>');
  }
  if (host !== '127.0.0.1' || !Number.isInteger(port) || port < 1 || port > 65535) {
    throw new Error('ISOSUI_HOST must be 127.0.0.1 and ISOSUI_PORT must be a valid port');
  }
  return {
    // Persist module transforms across dev-server restarts; webpack still watches
    // sources and recompiles only the invalidated dependency graph on edits.
    cache: development
      ? {
          type: 'filesystem',
          cacheDirectory: path.resolve(__dirname, 'node_modules/.cache/webpack-dev'),
        }
      : false,
    entry: './src/index.tsx',
    output: {
      path: path.resolve(__dirname, `dist/${target}`),
      filename: 'assets/[name].[contenthash].js',
      clean: true,
      publicPath: target === 'hosted' ? '/isosui/' : '/',
    },
    resolve: { extensions: ['.ts', '.tsx', '.js'], alias: { '@': path.resolve(__dirname, 'src') } },
    module: {
      rules: [
        {
          test: /\.tsx?$/,
          use: { loader: 'ts-loader', options: { transpileOnly: true } },
          exclude: /node_modules/,
        },
        {
          test: /\.(png|jpe?g|gif|webp|svg)$/i,
          type: 'asset/resource',
          generator: { filename: 'assets/[name].[contenthash][ext]' },
        },
        {
          test: /\.(woff2?|ttf|otf|eot)$/,
          type: 'asset/resource',
          generator: { filename: 'assets/fonts/[name].[contenthash][ext]' },
        },
        {
          test: /\.s?css$/,
          use: [
            'style-loader',
            'css-loader',
            {
              loader: 'sass-loader',
              options: { sassOptions: { charset: false }, additionalData: workbenchStyles },
            },
          ],
        },
      ],
    },
    plugins: [
      new webpack.DefinePlugin({
        ISOSUI_TARGET: JSON.stringify(target),
        ISOSUI_API_ORIGIN: JSON.stringify(apiOrigin),
      }),
      new WorkbenchHtmlPlugin(),
    ],
    optimization: { runtimeChunk: 'single' },
    devServer: {
      historyApiFallback: true,
      host,
      port,
      allowedHosts: ['127.0.0.1'],
      client: { overlay: { errors: true, warnings: false } },
      setupMiddlewares(middlewares, server) {
        server.app.get('/isosui-runtime.json', (_request, response) =>
          response.json({ api_origin: apiOrigin }),
        );
        return middlewares;
      },
    },
    performance: {
      hints: 'warning',
      maxAssetSize: 350 * 1024,
      maxEntrypointSize: 244 * 1024,
      // CJK font faces are optional browser requests, not startup JavaScript assets.
      assetFilter: (asset) => !/assets\/fonts\/.*\.woff2$/.test(asset),
    },
  };
};
