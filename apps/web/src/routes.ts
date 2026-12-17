import type { MessageKey } from './i18n';

export type RouteId = 'clock' | 'home' | 'calendar' | 'workplaces' | 'reports' | 'settings' | 'entry' | 'week';

export interface RouteDef {
  readonly id: RouteId;
  readonly hash: `#/${RouteId}`;
  readonly navLabel: MessageKey;
  readonly title: MessageKey;
}

/** Navigation order: first item sits at the inline start (the right edge in RTL). */
export const ROUTES: readonly RouteDef[] = [
  { id: 'clock', hash: '#/clock', navLabel: 'nav.clock', title: 'screens.clock.title' },
  { id: 'home', hash: '#/home', navLabel: 'nav.home', title: 'screens.home.title' },
  { id: 'calendar', hash: '#/calendar', navLabel: 'nav.calendar', title: 'screens.calendar.title' },
  { id: 'workplaces', hash: '#/workplaces', navLabel: 'nav.workplaces', title: 'screens.workplaces.title' },
  { id: 'reports', hash: '#/reports', navLabel: 'nav.reports', title: 'screens.reports.title' },
  { id: 'settings', hash: '#/settings', navLabel: 'nav.settings', title: 'screens.settings.title' },
];

/** Screens reached from inside other screens, not from the navigation bar. */
export const INNER_ROUTES: readonly RouteDef[] = [
  { id: 'entry', hash: '#/entry', navLabel: 'nav.clock', title: 'screens.entry.title' },
  { id: 'week', hash: '#/week', navLabel: 'nav.calendar', title: 'screens.week.title' },
];

/** Hash of one week's screen; `sunday` is YYYY-MM-DD. */
export function weekHash(sunday: string): string {
  return `#/week/${sunday}`;
}

/** Hash of the totals screen for one month (`YYYY-MM`) or one year (`YYYY`, the yearly view). */
export function reportsHash(period: string): string {
  return `#/reports/${period}`;
}

/** The path segment after the route id, e.g. "2026-12-13" in "#/week/2026-12-13"; '' when absent. */
export function routeParam(hash: string): string {
  return hash.replace(/^#\/?/, '').split('?')[0]?.split('/')[1] ?? '';
}

export const DEFAULT_ROUTE: RouteId = 'clock';

/** Maps a location hash to a known route; anything unknown falls back to the clock. */
export function routeFromHash(hash: string): RouteDef {
  const id = hash.replace(/^#\/?/, '').split(/[/?]/)[0] ?? '';
  const found = [...ROUTES, ...INNER_ROUTES].find((route) => route.id === id);
  if (found !== undefined) {
    return found;
  }
  const fallback = ROUTES.find((route) => route.id === DEFAULT_ROUTE);
  if (fallback === undefined) {
    throw new Error('Default route missing');
  }
  return fallback;
}

/** The navigation item to highlight: inner screens belong to the clock. */
export function navRouteId(id: RouteId): RouteId {
  if (id === 'entry') {
    return 'clock';
  }
  return id === 'week' ? 'calendar' : id;
}
