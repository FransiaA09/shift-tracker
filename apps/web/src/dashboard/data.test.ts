import { describe, expect, it } from 'vitest';
import { monthsOfYear } from './data';

describe('dashboard data helpers', () => {
  it('lists the twelve months of a year, January first', () => {
    const months = monthsOfYear(2026);
    expect(months).toHaveLength(12);
    expect(months[0]).toBe('2026-01');
    expect(months[11]).toBe('2026-12');
  });
});
