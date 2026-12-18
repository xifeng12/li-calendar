import type { Dayjs } from 'dayjs';
import { HolidayUtil } from 'lunar-typescript';

/** 距离下一个「非工作日」法定节假日的展示文案所需字段 */
export type HolidayCountdownInfo = {
  name: string;
  date: string;
  days: number;
};

let cachedTodayKey: string | null = null;
let cachedCountdown: HolidayCountdownInfo | null = null;

/**
 * 从今天起向后最多扫一年，找到下一个休假日并计算剩余天数（用于页脚倒计时）。
 * `today` 为占位 `dayjs(0)`（后端时间未到）时不展示倒计时。
 * 若**当天**已是休假日（剩余 0 天），则跳过该日，继续找之后的下一个休假日。
 * 同一本地日只扫描一次。
 */
export function getHolidayCountdown(today: Dayjs): HolidayCountdownInfo | null {
  if (today.valueOf() === 0) {
    return null;
  }
  const todayKey = today.format('YYYY-MM-DD');
  if (cachedTodayKey === todayKey) {
    return cachedCountdown;
  }
  const result = computeHolidayCountdown(today);
  cachedTodayKey = todayKey;
  cachedCountdown = result;
  return result;
}

/** React 视图层沿用原 hook 名；实现与 `getHolidayCountdown` 相同。 */
export function useHolidayCountdown(today: Dayjs): HolidayCountdownInfo | null {
  return getHolidayCountdown(today);
}

/** 纯函数版，供基准与测试直接调用 */
export function computeHolidayCountdown(today: Dayjs): HolidayCountdownInfo | null {
  const startOf = today.startOf('day');
  const maxSearchDays = 365;
  for (let i = 0; i < maxSearchDays; i++) {
    const date = startOf.add(i, 'day');
    const h = HolidayUtil.getHoliday(date.year(), date.month() + 1, date.date());
    if (h && !h.isWork()) {
      const diff = date.diff(startOf, 'day');
      if (diff === 0) {
        continue;
      }
      return {
        name: h.getName(),
        date: date.format('YYYY年M月D日'),
        days: diff,
      };
    }
  }
  return null;
}

/** 测试与基准可重置倒计时缓存 */
export function clearHolidayCountdownCache(): void {
  cachedTodayKey = null;
  cachedCountdown = null;
}
