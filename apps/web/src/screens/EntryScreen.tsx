import { useState } from 'react';
import type { ShiftInput } from '../api/types';
import { Screen } from '../components/Screen';
import { errorMessage } from '../errors';
import { t } from '../i18n';
import { defaultWorkplaceId } from '../lib/prefs';
import { jerusalemDate, monthOf } from '../lib/time';
import { useServices } from '../services';
import { useWorkplaces } from './ClockScreen';
import { ShiftForm } from './ShiftForm';
import { CombinedTotals, useTotals } from './TotalsScreen';

/** Manual entry and back-fill (T2.4): the form stays open between shifts; month totals refresh after each save. */
export function EntryScreen() {
  const { now } = useServices();
  const workplaces = useWorkplaces();
  const today = jerusalemDate(new Date(now()));
  const [month, setMonth] = useState(monthOf(today));
  const totals = useTotals(month);

  const onDone = (_outcome: string, shift: ShiftInput): void => {
    const shiftMonth = monthOf(jerusalemDate(new Date(shift.start_utc)));
    if (shiftMonth === month) {
      totals.reload();
    } else {
      setMonth(shiftMonth);
    }
  };

  return (
    <Screen id="entry" title={t('screens.entry.title')}>
      <p className="hint">{t('entry.intro')}</p>
      {workplaces.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {workplaces.status === 'error' && <p role="alert">{errorMessage(workplaces.error)}</p>}
      {workplaces.status === 'ok' && (
        <ShiftForm
          workplaces={workplaces.data.list}
          defaultDate={today}
          defaultWorkplaceId={defaultWorkplaceId(workplaces.data.list)}
          stayAfterSave
          onDone={onDone}
        />
      )}
      <section aria-label={t('entry.totals_label')}>
        {totals.status === 'ok' && <CombinedTotals totals={totals.data} workplaces={workplaces.status === 'ok' ? workplaces.data.list : []} />}
        {totals.status === 'error' && <p className="hint">{errorMessage(totals.error)}</p>}
      </section>
    </Screen>
  );
}
