/**
 * 分析 dist：各 window= 路径实际会加载的 chunk。
 * 入口 main.tsx 对所有窗口做了 lazy()，静态扫入口会误含全部 loader；
 * 因此按目标窗口排除其它 *Window-* loader 再做闭包展开。
 *
 * 用法: node scripts/bench/analyze-window-chunks.mjs
 */
import fs from 'node:fs';
import path from 'node:path';

const distDir = path.resolve('dist');
const assetsDir = path.join(distDir, 'assets');

function listAssets() {
  return fs.readdirSync(assetsDir).filter((f) => f.endsWith('.js'));
}

function readAsset(name) {
  return fs.readFileSync(path.join(assetsDir, name), 'utf8');
}

function findByPrefix(prefix) {
  return listAssets().find((f) => f.startsWith(prefix));
}

function extractImportedChunkFiles(source) {
  const files = new Set();
  const re = /["']\.\/([^"']+\.js)["']/g;
  let match = re.exec(source);
  while (match) {
    files.add(match[1]);
    match = re.exec(source);
  }
  return [...files];
}

function resolveClosure(entryFiles, skip = new Set()) {
  const seen = new Set();
  const queue = [...entryFiles];
  while (queue.length > 0) {
    const file = queue.shift();
    if (!file || seen.has(file) || skip.has(file)) continue;
    if (!fs.existsSync(path.join(assetsDir, file))) continue;
    seen.add(file);
    for (const next of extractImportedChunkFiles(readAsset(file))) {
      if (!skip.has(next)) queue.push(next);
    }
  }
  return [...seen].sort();
}

function summarize(files) {
  const sizes = files.map((f) => ({
    file: f,
    bytes: fs.statSync(path.join(assetsDir, f)).size,
  }));
  const totalBytes = sizes.reduce((sum, x) => sum + x.bytes, 0);
  const has = (needle) => sizes.some((s) => s.file.includes(needle));
  return {
    files: sizes,
    totalBytes,
    totalKb: Number((totalBytes / 1024).toFixed(1)),
    includesAntd: has('antd-'),
    includesSettings: has('settings-'),
    includesCalendarUi: has('calendar-ui-'),
    includesLunar: has('lunar-'),
  };
}

function isWindowLoader(file) {
  return /^(Popup|Desktop|MacosPopup|Main|Mobile)Window-/.test(file);
}

const indexHtml = fs.readFileSync(path.join(distDir, 'index.html'), 'utf8');
const entryMatch = indexHtml.match(/assets\/(index-[^"]+\.js)/);
if (!entryMatch) {
  console.error('cannot find entry script in dist/index.html');
  process.exit(1);
}

const entry = entryMatch[1];
const windowLoaders = {
  popup: findByPrefix('PopupWindow-'),
  desktop: findByPrefix('DesktopWindow-'),
  'macos-popup': findByPrefix('MacosPopupWindow-'),
  main: findByPrefix('MainWindow-'),
  mobile: findByPrefix('MobileWindow-'),
};

const allLoaders = new Set(Object.values(windowLoaders).filter(Boolean));

const report = {
  entry,
  entryBytes: fs.statSync(path.join(assetsDir, entry)).size,
  windows: {},
};

for (const [kind, loader] of Object.entries(windowLoaders)) {
  if (!loader) {
    report.windows[kind] = { error: 'loader chunk missing' };
    continue;
  }
  // 排除其它窗口的 lazy loader，模拟「仅该 window= 路径」实际执行的 import
  const skip = new Set([...allLoaders].filter((f) => f !== loader));
  const closure = resolveClosure([entry, loader], skip);
  report.windows[kind] = {
    loader,
    skippedOtherWindowLoaders: [...skip],
    ...summarize(closure),
  };
}

report.assertions = {
  popupLoadsSettingsChunk: report.windows.popup?.includesSettings === true,
  popupLoadsAntdChunk: report.windows.popup?.includesAntd === true,
  mainLoadsSettingsChunk: report.windows.main?.includesSettings === true,
  mainLoadsAntdChunk: report.windows.main?.includesAntd === true,
  desktopLoadsSettingsChunk: report.windows.desktop?.includesSettings === true,
  desktopLoadsAntdChunk: report.windows.desktop?.includesAntd === true,
  note: [
    'popup/desktop 因 CalendarMonthGrid→antd Tooltip 仍会加载 antd chunk（预期，未强行去 Tooltip）。',
    'settings 分包应仅 main（及 mobile settings）路径加载。',
  ].join(' '),
};

process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);

// 失败条件：日历弹窗误加载 settings 分包
if (report.assertions.popupLoadsSettingsChunk || report.assertions.desktopLoadsSettingsChunk) {
  process.exitCode = 2;
}
