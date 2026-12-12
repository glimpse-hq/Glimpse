import { invoke } from "@tauri-apps/api/core";

export type DictationDay = {
  day: string;
  count: number;
  words: number;
};

export const ACTIVITY_WEEKS = 53;
export const ACTIVITY_ROWS = 7;

export type ActivityMode = "daily" | "weekly" | "cumulative";

const ASSUMED_TYPING_WPM = 40;

type DictationActivity = {
  days: DictationDay[];
  currentStreak: number;
  bestStreak: number;
};

export async function getDictationActivity(
  startMs: number,
): Promise<DictationActivity> {
  return invoke<DictationActivity>("get_dictation_activity", { startMs });
}

export function localDayKey(date: Date): string {
  const month = `${date.getMonth() + 1}`.padStart(2, "0");
  const day = `${date.getDate()}`.padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

export function activityStart(today: Date): Date {
  const start = new Date(today);
  start.setHours(0, 0, 0, 0);
  // The last column is the current week, so its days after today are future.
  start.setDate(start.getDate() - start.getDay() - (ACTIVITY_WEEKS - 1) * 7);
  return start;
}

export type ActivityCell = {
  key: string;
  date: Date;
  count: number;
  words: number;
  future: boolean;
};

export function buildActivityGrid(
  days: DictationDay[],
  today: Date,
): ActivityCell[][] {
  const byDay = new Map(days.map((entry) => [entry.day, entry]));
  const start = activityStart(today);
  const todayKey = localDayKey(today);
  const columns: ActivityCell[][] = [];

  for (let week = 0; week < ACTIVITY_WEEKS; week += 1) {
    const column: ActivityCell[] = [];
    for (let weekday = 0; weekday < 7; weekday += 1) {
      const date = new Date(start);
      date.setDate(start.getDate() + week * 7 + weekday);
      const key = localDayKey(date);
      const entry = byDay.get(key);
      column.push({
        key,
        date,
        count: entry?.count ?? 0,
        words: entry?.words ?? 0,
        future: key > todayKey,
      });
    }
    columns.push(column);
  }

  return columns;
}

export type ActivityWeek = {
  key: string;
  start: Date;
  count: number;
  words: number;
  cumulativeWords: number;
};

export function buildActivityWeeks(grid: ActivityCell[][]): ActivityWeek[] {
  let running = 0;
  return grid.map((column) => {
    const past = column.filter((cell) => !cell.future);
    const words = past.reduce((sum, cell) => sum + cell.words, 0);
    const count = past.reduce((sum, cell) => sum + cell.count, 0);
    running += words;
    return {
      key: column[0].key,
      start: column[0].date,
      count,
      words,
      cumulativeWords: running,
    };
  });
}

export function columnDots(value: number, max: number): number {
  if (value <= 0) return 0;
  if (max <= 0) return 1;
  const dots = Math.round((value / max) * ACTIVITY_ROWS);
  return Math.min(ACTIVITY_ROWS, Math.max(1, dots));
}

export function activityLevel(words: number, busiest: number): number {
  if (words <= 0) return 0;
  if (busiest <= 0) return 1;
  const ratio = words / busiest;
  if (ratio > 0.66) return 4;
  if (ratio > 0.33) return 3;
  if (ratio > 0.1) return 2;
  return 1;
}

export function speakingWpm(totalWords: number, totalDurationMs: number) {
  const minutes = totalDurationMs / 60000;
  if (minutes <= 0) return 0;
  return Math.round(totalWords / minutes);
}

export function minutesSaved(totalWords: number, totalDurationMs: number) {
  const typedMinutes = totalWords / ASSUMED_TYPING_WPM;
  const spokenMinutes = totalDurationMs / 60000;
  return Math.max(0, typedMinutes - spokenMinutes);
}

export function monthLabels(grid: ActivityCell[][]) {
  const labels: Array<{ column: number; month: number }> = [];
  let previous = -1;
  grid.forEach((column, index) => {
    const month = column[0].date.getMonth();
    if (month !== previous) {
      labels.push({ column: index, month });
      previous = month;
    }
  });
  return labels.filter((label, index) =>
    index === 0
      ? labels.length === 1 || labels[1].column > 1
      : label.column > 0,
  );
}
