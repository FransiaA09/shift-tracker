import type { ReactNode } from 'react';
import type { RouteId } from '../routes';

export function screenTitleId(id: RouteId | 'login'): string {
  return `screen-title-${id}`;
}

/** A screen: one h1 (focused after navigation) and its content. */
export function Screen({ id, title, children }: { readonly id: RouteId | 'login'; readonly title: string; readonly children: ReactNode }) {
  return (
    <section className="screen" aria-labelledby={screenTitleId(id)}>
      <h1 id={screenTitleId(id)} className="screen-title" tabIndex={-1}>
        {title}
      </h1>
      {children}
    </section>
  );
}
