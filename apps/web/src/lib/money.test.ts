import { describe, expect, it } from 'vitest';
import { agorotToInput, formatAgorot, formatBasisPoints, formatShekelsAxis, parseShekelsToAgorot } from './money';

describe('money', () => {
  it('formats integer agorot as shekels', () => {
    const text = formatAgorot(123_450);
    expect(text).toContain('₪');
    expect(text).toContain('1,234.50');
  });

  it('parses typed shekel amounts into agorot without floating point', () => {
    expect(parseShekelsToAgorot('45')).toBe(4500);
    expect(parseShekelsToAgorot('45.5')).toBe(4550);
    expect(parseShekelsToAgorot('45.05')).toBe(4505);
    expect(parseShekelsToAgorot('1,234.56')).toBe(123_456);
    expect(parseShekelsToAgorot('0.29')).toBe(29);
    expect(parseShekelsToAgorot('-1')).toBeNull();
    expect(parseShekelsToAgorot('1.234')).toBeNull();
    expect(parseShekelsToAgorot('abc')).toBeNull();
  });

  it('round-trips agorot for editing', () => {
    expect(agorotToInput(4505)).toBe('45.05');
    expect(parseShekelsToAgorot(agorotToInput(99_999))).toBe(99_999);
  });

  it('formats overtime basis points as a percentage', () => {
    expect(formatBasisPoints(12_500)).toBe('125%');
    expect(formatBasisPoints(15_000)).toBe('150%');
  });

  it('formats chart axis values as whole shekels without a sign', () => {
    expect(formatShekelsAxis(500_000)).toBe('5,000');
    expect(formatShekelsAxis(0)).toBe('0');
    expect(formatShekelsAxis(12_345)).toBe('123');
  });
});
