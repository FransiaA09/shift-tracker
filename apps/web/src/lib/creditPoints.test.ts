import { describe, expect, it } from 'vitest';
import { formatCreditPoints, parseCreditPoints } from './creditPoints';

describe('credit points', () => {
  it('parses decimal text into integer hundredths', () => {
    expect(parseCreditPoints('2.25')).toBe(225);
    expect(parseCreditPoints(' 2,75 ')).toBe(275);
    expect(parseCreditPoints('2.5')).toBe(250);
    expect(parseCreditPoints('3')).toBe(300);
    expect(parseCreditPoints('0')).toBe(0);
    expect(parseCreditPoints('100')).toBe(10_000);
  });

  it('rejects out-of-range or malformed values', () => {
    expect(parseCreditPoints('')).toBeNull();
    expect(parseCreditPoints('-1')).toBeNull();
    expect(parseCreditPoints('2.255')).toBeNull();
    expect(parseCreditPoints('100.01')).toBeNull();
    expect(parseCreditPoints('abc')).toBeNull();
  });

  it('formats hundredths without trailing zeros', () => {
    expect(formatCreditPoints(225)).toBe('2.25');
    expect(formatCreditPoints(250)).toBe('2.5');
    expect(formatCreditPoints(300)).toBe('3');
    expect(formatCreditPoints(5)).toBe('0.05');
  });
});
