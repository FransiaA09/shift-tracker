import { useId, useState } from 'react';
import { t } from '../i18n';
import { parseTimeText, stepTime } from '../lib/timeInput';

interface TimeFieldProps {
  readonly id: string;
  readonly label: string;
  /** "HH:MM" once normalised; raw typed text while the user is typing. */
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly required?: boolean;
}

/**
 * Time of day typed on the keyboard (replaces <input type="time">): digits only, normalised on blur,
 * ArrowUp/ArrowDown move by 15 minutes. LTR inside the RTL page so "08:30" reads naturally.
 */
export function TimeField({ id, label, value, onChange, required = false }: TimeFieldProps) {
  const [touched, setTouched] = useState(false);
  const errorId = useId();
  const invalid = touched && value.trim() !== '' && parseTimeText(value) === null;

  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        className="input input-time"
        type="text"
        inputMode="numeric"
        autoComplete="off"
        dir="ltr"
        maxLength={5}
        required={required}
        aria-invalid={invalid ? true : undefined}
        aria-describedby={invalid ? errorId : undefined}
        value={value}
        onChange={(e) => {
          setTouched(false);
          onChange(e.target.value);
        }}
        onBlur={() => {
          setTouched(true);
          const normal = parseTimeText(value);
          if (normal !== null && normal !== value) {
            onChange(normal);
          }
        }}
        onKeyDown={(e) => {
          if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
            e.preventDefault();
            onChange(stepTime(value, e.key === 'ArrowUp' ? 1 : -1));
          }
        }}
      />
      {invalid && (
        <p id={errorId} className="error field-error">
          {t('time_field.invalid')}
        </p>
      )}
    </div>
  );
}
