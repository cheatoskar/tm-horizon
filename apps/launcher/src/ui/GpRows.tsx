// Building blocks of the game page's settings lists (Performance sections, Extras, Settings tab):
// a row with label (and at most one dim line) on the left and its control on the right, a drawn select
// and the action row at the bottom of a card. Styles: styles-056-game.css (docs/design/launcher-look-056.md, rule 6).
import type { ReactNode } from 'react';
import { ChevronDown } from 'lucide-react';

/** One setting: label and at most one dim line left, its control right, vertically centred. */
export function GpRow({ label, note, tip, icon, children }: { label?: ReactNode; note?: ReactNode; tip?: string; icon?: ReactNode; children?: ReactNode }) {
  return (
    <div className="gp-row" title={tip}>
      {icon && <span className="gp-row-ico">{icon}</span>}
      <div className="gp-row-text">{label && <b>{label}</b>}{note && <span className="dim small">{note}</span>}</div>
      {children && <div className="gp-ctl">{children}</div>}
    </div>
  );
}

/** The action row of a card: buttons at the bottom right, one height. */
export function GpActions({ children }: { children: ReactNode }) {
  return <div className="gp-actions">{children}</div>;
}

/** A select drawn like the other controls (the list itself is the system's). */
export function GpSelect({ value, onChange, options, label, disabled, title }: { value: string | number; onChange: (v: string) => void; options: { value: string | number; label: string; disabled?: boolean }[]; label: string; disabled?: boolean; title?: string }) {
  return (
    <span className={'gp-select' + (disabled ? ' disabled' : '')}>
      <select value={value} disabled={disabled} aria-label={label} title={title} onChange={(e) => onChange(e.target.value)}>
        {options.map((o) => <option key={o.value} value={o.value} disabled={o.disabled}>{o.label}</option>)}
      </select>
      <ChevronDown size={14} />
    </span>
  );
}
