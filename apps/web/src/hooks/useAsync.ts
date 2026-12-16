import { useCallback, useEffect, useState } from 'react';

export type AsyncState<T> =
  | { readonly status: 'loading' }
  | { readonly status: 'ok'; readonly data: T }
  | { readonly status: 'error'; readonly error: unknown };

/**
 * Runs an async loader when `key` changes; `reload` runs it again. Results of stale runs are ignored.
 * The loader must be stable for a given key (wrap it in useCallback).
 */
export function useAsync<T>(loader: () => Promise<T>, key: string): AsyncState<T> & { readonly reload: () => void } {
  const [state, setState] = useState<{ key: string; version: number; value: AsyncState<T> }>({
    key,
    version: 0,
    value: { status: 'loading' },
  });
  const [version, setVersion] = useState(0);

  useEffect(() => {
    let live = true;
    loader().then(
      (data) => {
        if (live) {
          setState({ key, version, value: { status: 'ok', data } });
        }
      },
      (error: unknown) => {
        if (live) {
          setState({ key, version, value: { status: 'error', error } });
        }
      },
    );
    return () => {
      live = false;
    };
  }, [loader, key, version]);

  const reload = useCallback(() => {
    setVersion((v) => v + 1);
  }, []);

  // A key change shows loading at once instead of the previous key's data.
  const value: AsyncState<T> = state.key === key ? state.value : { status: 'loading' };
  return { ...value, reload };
}
