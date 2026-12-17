import type { RouteId } from '../routes';

/**
 * Self-drawn navigation icons (no icon package). None implies a direction,
 * so none is mirrored in RTL (the clock face is never mirrored).
 */
export function NavIcon({ id }: { readonly id: RouteId }) {
  return (
    <svg
      className="nav-icon"
      viewBox="0 0 24 24"
      width="24"
      height="24"
      aria-hidden="true"
      focusable="false"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {id === 'clock' && (
        <>
          <circle cx="12" cy="12" r="9" />
          <path d="M12 7v5l3 2" />
        </>
      )}
      {id === 'home' && <path d="M4 11l8-7 8 7M6 9.5V20h12V9.5M10 20v-5h4v5" />}
      {id === 'calendar' && (
        <>
          <rect x="3" y="5" width="18" height="16" rx="2" />
          <path d="M3 10h18M8 3v4M16 3v4" />
        </>
      )}
      {id === 'workplaces' && (
        <>
          <rect x="4" y="3" width="16" height="18" rx="1" />
          <path d="M9 7h2M13 7h2M9 11h2M13 11h2M10 21v-4h4v4" />
        </>
      )}
      {id === 'reports' && <path d="M4 20h16M7 16v-5M12 16V6M17 16v-8" />}
      {id === 'settings' && (
        <>
          <circle cx="12" cy="12" r="3" />
          <path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1" />
        </>
      )}
    </svg>
  );
}
