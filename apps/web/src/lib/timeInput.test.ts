import { describe, expect, it } from 'vitest';
import { parseTimeText, stepTime } from './timeInput';

describe('parseTimeText', () => {
  it.each([
    ['8', '08:00'],
    ['08', '08:00'],
    ['0', '00:00'],
    ['23', '23:00'],
    ['830', '08:30'],
    ['0830', '08:30'],
    ['8:30', '08:30'],
    ['08:30', '08:30'],
    ['08.30', '08:30'],
    ['8,30', '08:30'],
    ['2215', '22:15'],
    ['1630', '16:30'],
    [' 7 ', '07:00'],
    ['000', '00:00'],
    ['2359', '23:59'],
  ])('%s -> %s', (input, expected) => {
    expect(parseTimeText(input)).toBe(expected);
  });

  it.each(['', 'abc', '24', '2400', '860', '12:60', '25:00', '12345', '8:3', '-1', '1:2:3'])('rejects %j', (input) => {
    expect(parseTimeText(input)).toBeNull();
  });
});

describe('stepTime', () => {
  it.each([
    ['08:00', 1, '08:15'],
    ['08:00', -1, '07:45'],
    ['08:07', 1, '08:15'],
    ['08:07', -1, '08:00'],
    ['23:50', 1, '00:00'],
    ['00:00', -1, '23:45'],
    ['', 1, '00:15'],
    ['8', 1, '08:15'],
  ] as const)('%s %i -> %s', (input, direction, expected) => {
    expect(stepTime(input, direction)).toBe(expected);
  });
});
