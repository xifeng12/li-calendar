import { createRequire } from 'node:module';
import { performance } from 'node:perf_hooks';
const require = createRequire(import.meta.url);
const { HolidayUtil, Solar } = require('lunar-typescript');
const dayjs = require('dayjs');

const PANEL = dayjs('2024-12-01');
const TODAY = dayjs('2024-12-18');
const ITER = Number(process.env.BENCH_ITERS || 400);

function buildMonthCells(panelMonth) {
  const startOfMonth = panelMonth.startOf('month');
  const startWeekday = (startOfMonth.day() + 6) % 7;
  const first = startOfMonth.subtract(startWeekday, 'day');
  return Array.from({ length: 42 }, (_, i) => first.add(i, 'day'));
}

function baseModel(date, panelMonth) {
  const solar = Solar.fromDate(date.toDate());
  const lunar = solar.getLunar();
  const jieQi = lunar.getJieQi();
  const festivals = [...solar.getFestivals(), ...lunar.getFestivals()];
  let displayText = lunar.getDayInChinese();
  if (jieQi) displayText = jieQi;
  else if (lunar.getDay() === 1) displayText = `${lunar.getMonthInChinese()}月`;
  else {
    const s = festivals.find((f) => f.length < 4);
    if (s) displayText = s;
  }
  const h = HolidayUtil.getHoliday(date.year(), date.month() + 1, date.date());
  const isHoliday = h?.isWork() === false;
  const isWorkday = h?.isWork() === true;
  const isWeekend = date.day() === 0 || date.day() === 6;
  const badgeText = isHoliday ? '休' : isWorkday && isWeekend ? '班' : '';
  return {
    dateKey: date.format('YYYY-MM-DD'),
    displayText,
    badgeText,
    tooltipTitle: (jieQi ? [jieQi, ...festivals] : festivals).join(' · ') || undefined,
  };
}

function fullModel(date, panelMonth, selected, today) {
  const b = baseModel(date, panelMonth);
  return { ...b, isSelected: date.isSame(selected, 'date'), isToday: date.isSame(today, 'date') };
}

function countdown(today) {
  const start = today.startOf('day');
  for (let i = 0; i < 365; i++) {
    const d = start.add(i, 'day');
    const h = HolidayUtil.getHoliday(d.year(), d.month() + 1, d.date());
    if (h && !h.isWork()) {
      const diff = d.diff(start, 'day');
      if (diff === 0) continue;
      return { name: h.getName(), days: diff, date: d.format('YYYY年M月D日') };
    }
  }
  return null;
}

const cells = buildMonthCells(PANEL);
const mode = process.env.BENCH_MODE || 'cached';

let checksum = '';
let cd = null;
const t0 = performance.now();
if (mode === 'uncached') {
  for (let i = 0; i < ITER; i++) {
    const selected = cells[i % 42];
    const models = cells.map((d) => fullModel(d, PANEL, selected, TODAY));
    cd = countdown(TODAY);
    checksum = models.map((m) => m.dateKey + m.displayText + m.isSelected).join('|');
  }
} else {
  const base = cells.map((d) => baseModel(d, PANEL));
  cd = countdown(TODAY); // once
  for (let i = 0; i < ITER; i++) {
    const selectedKey = cells[i % 42].format('YYYY-MM-DD');
    const todayKey = TODAY.format('YYYY-MM-DD');
    const models = base.map((b) => ({
      ...b,
      isSelected: b.dateKey === selectedKey,
      isToday: b.dateKey === todayKey,
    }));
    checksum = models.map((m) => m.dateKey + m.displayText + m.isSelected).join('|');
  }
}
const ms = performance.now() - t0;
const mem = process.memoryUsage();
process.stdout.write(JSON.stringify({
  mode, iterations: ITER, countdown: cd,
  checksumHead: checksum.slice(0, 48), checksumLen: checksum.length,
  totalMs: Number(ms.toFixed(3)), avgMs: Number((ms / ITER).toFixed(4)),
  heapUsedMb: Number((mem.heapUsed / 1024 / 1024).toFixed(2)),
  rssMb: Number((mem.rss / 1024 / 1024).toFixed(2)),
}) + '\n');
