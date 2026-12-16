import type { Workplace } from '../api/types';
import { t } from '../i18n';

/** Workplace picker with the workplace colour next to it; one tap to switch (feature 14). */
export function WorkplaceSelect({
  id,
  workplaces,
  value,
  onChange,
}: {
  readonly id: string;
  readonly workplaces: readonly Workplace[];
  readonly value: string;
  readonly onChange: (id: string) => void;
}) {
  const colour = workplaces.find((w) => w.id === value)?.colour;
  return (
    <div className="field">
      <label htmlFor={id}>{t('common.workplace')}</label>
      <div className="select-with-chip">
        <span className="chip-dot" style={{ backgroundColor: colour ?? 'transparent' }} />
        <select
          id={id}
          className="input"
          value={value}
          onChange={(event) => {
            onChange(event.target.value);
          }}
        >
          {workplaces.map((w) => (
            <option key={w.id} value={w.id}>
              {w.name}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
