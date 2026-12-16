import { t } from '../i18n';
import { ROUTES, type RouteId } from '../routes';
import { NavIcon } from './NavIcon';

export function NavBar({ current }: { readonly current: RouteId }) {
  return (
    <nav className="nav" aria-label={t('nav.label')}>
      <ul className="nav-list">
        {ROUTES.map((route) => (
          <li key={route.id} className="nav-item">
            <a
              className="nav-link"
              href={route.hash}
              aria-current={route.id === current ? 'page' : undefined}
            >
              <NavIcon id={route.id} />
              <span className="nav-text">{t(route.navLabel)}</span>
            </a>
          </li>
        ))}
      </ul>
    </nav>
  );
}
