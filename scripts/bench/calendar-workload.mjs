/**
 * 确定性 workload：42 格月历生成 + 节日倒计时扫描。
 * 供 Fast Anything / 本地基准对比；打印稳定 checksum 与耗时。
 *
 * 用法: node scripts/bench/calendar-workload.mjs
 */
import { createRequire } from 'node:module';
import { performance } from 'node:perf_hooks';

const require = createRequire(import.meta.url);

// lunar-typescript 为 CJS；dayjs 亦可用 require
const { HolidayUtil, Solar } = require('lunar-typescript');
const dayjs = require('dayjs');

const ITERATIONS = Number(process.env.BENCH_ITERS || 200);
const PANEL = dayjs('2026-12-01');

function buildMonthCells(panelMonth) {
  const startOfMonth = panelMonth.startOf('month');
  const startWeekday = (startOfMonth.day() + 6) % 7;
  const firstCellDate = startOfMonth.subtract(startWeekday, 'day');
  return Array.from({ length: 42 }, (_, index) => firstCellDate.add(index, 'day'));
}

function getAllFestivals(date) {
  const solar = Solar.fromDate(date.toDate());
  const lunar = solar.getLunar();
  return [...solar.getFestivals(), ...lunar.getFestivals()];
}

/** 基线：每格重复 Solar + getAllFestivals 再 Solar（模拟优化前重复转换） */
function cellModelBaseline(date, panelMonth, selectedDate, calendarToday) {
  const solar = Solar.fromDate(date.toDate());
  const lunar = solar.getLunar();
  const jieQi = lunar.getJieQi();
  const allFestivals = getAllFestivals(date); // 二次 Solar（旧路径）
  let displayText = lunar.getDayInChinese();
  if (jieQi) displayText = jieQi;
  else if (lunar.getDay() === 1) displayText = `${lunar.getMonthInChinese()}月`;
  else {
    const shortFestival = allFestivals.find((f) => f.length < 4);
    if (shortFestival) displayText = shortFestival;
  }
  const h = HolidayUtil.getHoliday(date.year(), date.month() + 1, date.date());
  const isHoliday = h?.isWork() === false;
  const isWorkday = h?.isWork() === true;
  const isWeekend = date.day() === 0 || date.day() === 6;
  const badgeText = isHoliday ? '休' : isWorkday && isWeekend ? '班' : '';
  const cellFestivals = [...allFestivals];
  if (jieQi) cellFestivals.unshift(jieQi);
  return {
    dateKey: date.format('YYYY-MM-DD'),
    displayText,
    hasJieQi: Boolean(jieQi),
    tooltipTitle: cellFestivals.length > 0 ? cellFestivals.join(' · ') : undefined,
    isToday: date.isSame(calendarToday, 'date'),
    isSelected: selectedDate.isSame(date, 'date'),
    isOtherMonth: date.month() !== panelMonth.month(),
    badgeText,
  };
}

/** 优化：单次 Solar；基础模型可按月缓存后只叠选中态 */
function cellModelOptimized(date, panelMonth) {
  const solar = Solar.fromDate(date.toDate());
  const lunar = solar.getLunar();
  const jieQi = lunar.getJieQi();
  const allFestivals = [...solar.getFestivals(), ...lunar.getFestivals()];
  let displayText = lunar.getDayInChinese();
  if (jieQi) displayText = jieQi;
  else if (lunar.getDay() === 1) displayText = `${lunar.getMonthInChinese()}月`;
  else {
    const shortFestival = allFestivals.find((f) => f.length < 4);
    if (shortFestival) displayText = shortFestival;
  }
  const h = HolidayUtil.getHoliday(date.year(), date.month() + 1, date.date());
  const isHoliday = h?.isWork() === false;
  const isWorkday = h?.isWork() === true;
  const isWeekend = date.day() === 0 || date.day() === 6;
  const badgeText = isHoliday ? '休' : isWorkday && isWeekend ? '班' : '';
  const cellFestivals = [...allFestivals];
  if (jieQi) cellFestivals.unshift(jieQi);
  return {
    dateKey: date.format('YYYY-MM-DD'),
    displayText,
    hasJieQi: Boolean(jieQi),
    tooltipTitle: cellFestivals.length > 0 ? cellFestivals.join(' · ') : undefined,
    isOtherMonth: date.month() !== panelMonth.month(),
    badgeText,
  };
}

function holidayCountdown(today) {
  const startOf = today.startOf('day');
  for (let i = 0; i < 365; i++) {
    const date = startOf.add(i, 'day');
    const h = HolidayUtil.getHoliday(date.year(), date.month() + 1, date.date());
    if (h && !h.isWork()) {
      const diff = date.diff(startOf, 'day');
      if (diff === 0) continue;
      return { name: h.getName(), date: date.format('YYYY年M月D日'), days: diff };
    }
  }
  return null;
}

function checksumMonth(models) {
  return models
    .map((m) => `${m.dateKey}|${m.displayText}|${m.badgeText}|${m.tooltipTitle || ''}`)
    .join(';');
}

function runBaseline(today) {
  const cells = buildMonthCells(PANEL);
  const models = cells.map((d) => cellModelBaseline(d, PANEL, today, today));
  const countdown = holidayCountdown(today);
  return { checksum: checksumMonth(models), countdown };
}

function runOptimized(today) {
  const cells = buildMonthCells(PANEL);
  // 模拟缓存：基础模型算一次，再叠选中（此处 today 固定，叠两轮）
  const base = cells.map((d) => cellModelOptimized(d, PANEL));
  const selectedKey = today.format('YYYY-MM-DD');
  const models = base.map((b) => ({
    ...b,
    isToday: b.dateKey === selectedKey,
    isSelected: b.dateKey === selectedKey,
  }));
  // 倒计时同日缓存：只算一次
  const countdown = holidayCountdown(today);
  return { checksum: checksumMonth(models), countdown };
}

const today = dayjs('2026-12-18');
const mode = process.env.BENCH_MODE || 'optimized';

const first = mode === 'baseline' ? runBaseline(today) : runOptimized(today);
let last = first;
const t0 = performance.now();
for (let i = 0; i < ITERATIONS; i++) {
  last = mode === 'baseline' ? runBaseline(today) : runOptimized(today);
}
const ms = performance.now() - t0;

const mem = process.memoryUsage();
const out = {
  mode,
  iterations: ITERATIONS,
  panel: PANEL.format('YYYY-MM'),
  today: today.format('YYYY-MM-DD'),
  checksum: last.checksum.slice(0, 64),
  checksumLength: last.checksum.length,
  countdown: last.countdown,
  totalMs: Number(ms.toFixed(3)),
  avgMs: Number((ms / ITERATIONS).toFixed(4)),
  heapUsedMb: Number((mem.heapUsed / 1024 / 1024).toFixed(2)),
  rssMb: Number((mem.rss / 1024 / 1024).toFixed(2)),
};

// 稳定单行 JSON，便于 Fast Anything / 差分
process.stdout.write(`${JSON.stringify(out)}\n`);
