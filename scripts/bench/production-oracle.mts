/**
 * 直接导入生产 TS 模块，对多场景输出做完整 checksum 比对（非脚本内自实现）。
 *
 * 用法: pnpm exec tsx scripts/bench/production-oracle.mts
 */
import dayjs from 'dayjs';
import {
  clearHolidayCountdownCache,
  computeHolidayCountdown,
  getHolidayCountdown,
} from '../../src/hooks/calender/useHolidayCountdown.ts';
import {
  clearCalendarCellModelCache,
  getCachedMonthBaseModels,
  getCalendarCellViewModel,
  mergeCellSelectionState,
} from '../../src/utils/calendar/calendarCellModel.ts';
import {
  getAllFestivals,
  getSelectedFestivalsWithJieQi,
} from '../../src/utils/calendar/calendarFestivals.ts';
import { buildMonthCells } from '../../src/utils/calendar/calendarMonthUtils.ts';

type Scenario = {
  id: string;
  panel: string;
  selected: string;
  today: string;
};

const SCENARIOS: Scenario[] = [
  { id: 'mid-month', panel: '2024-12-01', selected: '2024-12-18', today: '2024-12-18' },
  { id: 'month-start', panel: '2024-12-01', selected: '2024-12-01', today: '2024-12-18' },
  { id: 'cross-year-panel', panel: '2025-01-01', selected: '2025-01-01', today: '2024-12-31' },
  { id: 'leap-feb', panel: '2024-02-01', selected: '2024-02-29', today: '2024-02-29' },
  { id: 'other-month-cell', panel: '2024-12-01', selected: '2024-11-30', today: '2024-12-18' },
  { id: 'spring-festival-week', panel: '2025-01-01', selected: '2025-01-28', today: '2025-01-20' },
];

function cellFingerprint(cell: ReturnType<typeof getCalendarCellViewModel>): string {
  return [
    cell.dateKey,
    cell.displayText,
    cell.hasJieQi ? '1' : '0',
    cell.tooltipTitle ?? '',
    cell.isToday ? '1' : '0',
    cell.isSelected ? '1' : '0',
    cell.isOtherMonth ? '1' : '0',
    cell.badgeText,
    cell.badgeVariant ?? '',
  ].join('|');
}

function runScenario(scenario: Scenario) {
  clearCalendarCellModelCache();
  clearHolidayCountdownCache();

  const panelMonth = dayjs(scenario.panel);
  const selectedDate = dayjs(scenario.selected);
  const calendarToday = dayjs(scenario.today);
  const monthCells = buildMonthCells(panelMonth);

  // 路径 A：逐格旧式 API（无缓存）
  const directModels = monthCells.map((date) =>
    getCalendarCellViewModel(date, panelMonth, selectedDate, calendarToday),
  );

  // 路径 B：生产缓存路径
  const base = getCachedMonthBaseModels(panelMonth, monthCells);
  const cachedModels = mergeCellSelectionState(base, selectedDate, calendarToday);

  // 同月二次选中：应命中缓存且仅选中态变化
  const selectedAlt = monthCells[10] ?? selectedDate;
  const cachedAgain = mergeCellSelectionState(base, selectedAlt, calendarToday);
  const baseAgain = getCachedMonthBaseModels(panelMonth, monthCells);

  const festivals = getAllFestivals(selectedDate);
  const festivalsWithJieQi = getSelectedFestivalsWithJieQi(selectedDate);
  const countdownPure = computeHolidayCountdown(calendarToday);
  const countdownCached1 = getHolidayCountdown(calendarToday);
  const countdownCached2 = getHolidayCountdown(calendarToday);

  const directChecksum = directModels.map(cellFingerprint).join('\n');
  const cachedChecksum = cachedModels.map(cellFingerprint).join('\n');
  const cacheHitSameRef = baseAgain === base;

  const mismatches: string[] = [];
  if (directChecksum !== cachedChecksum) {
    mismatches.push('direct_vs_cached_cell_mismatch');
  }
  if (!cacheHitSameRef) {
    mismatches.push('month_cache_miss_on_second_call');
  }
  if (JSON.stringify(countdownCached1) !== JSON.stringify(countdownPure)) {
    mismatches.push('countdown_cached_vs_pure');
  }
  if (JSON.stringify(countdownCached1) !== JSON.stringify(countdownCached2)) {
    mismatches.push('countdown_cache_unstable');
  }

  // 选中态切换后：除 isSelected 外字段应与 base 一致
  for (let i = 0; i < base.length; i++) {
    const a = base[i];
    const b = cachedAgain[i];
    if (
      a.dateKey !== b.dateKey ||
      a.displayText !== b.displayText ||
      a.hasJieQi !== b.hasJieQi ||
      a.tooltipTitle !== b.tooltipTitle ||
      a.isOtherMonth !== b.isOtherMonth ||
      a.badgeText !== b.badgeText ||
      a.badgeVariant !== b.badgeVariant
    ) {
      mismatches.push(`selection_overlay_mutated_base@${i}`);
      break;
    }
  }

  return {
    id: scenario.id,
    panel: scenario.panel,
    selected: scenario.selected,
    today: scenario.today,
    cellCount: monthCells.length,
    firstCell: monthCells[0]?.format('YYYY-MM-DD'),
    lastCell: monthCells[41]?.format('YYYY-MM-DD'),
    festivals,
    festivalsWithJieQi,
    countdown: countdownPure,
    cacheHitSameRef,
    selectionAltKey: selectedAlt.format('YYYY-MM-DD'),
    checksumShaPreview: cachedChecksum.slice(0, 120),
    checksumLength: cachedChecksum.length,
    fullChecksum: cachedChecksum,
    mismatches,
  };
}

const results = SCENARIOS.map(runScenario);
const failed = results.filter((r) => r.mismatches.length > 0);
const stablePayload = {
  ok: failed.length === 0,
  scenarioCount: results.length,
  failed: failed.map((r) => ({ id: r.id, mismatches: r.mismatches })),
  scenarios: results.map(({ fullChecksum, ...rest }) => rest),
  // 完整 checksum 单独给出，便于 diff；主 JSON 不含动态计时字段
  checksums: Object.fromEntries(results.map((r) => [r.id, r.fullChecksum])),
};

process.stdout.write(`${JSON.stringify(stablePayload, null, 2)}\n`);
process.exit(failed.length === 0 ? 0 : 1);
