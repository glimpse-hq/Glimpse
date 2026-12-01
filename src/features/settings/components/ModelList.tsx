import type { ReactNode } from "react";
import { useLingui } from "@lingui/react/macro";
import SectionLabel from "../../../shared/ui/SectionLabel";
import ToggleSwitch from "../../../shared/ui/ToggleSwitch";
import type { ModelChoice } from "./ModelChoice";

type ModelListProps = {
  title: string;
  // Sits under the list, e.g. Add Model.
  trailing?: ReactNode;
  // Absent for a list with nothing to choose between.
  automatic?: {
    enabled: boolean;
    onChange: (on: boolean) => void;
    disabled?: boolean;
  };
  // A line under the list, e.g. that cleanup is off everywhere.
  note?: ReactNode;
  rows: ModelChoice[];
  // The row that runs, or the one chosen by hand that can't.
  inUseId: string | null;
};

// A radio row to choose, or a plain row for a model that always runs.
const Row = ({ row, inUse }: { row: ModelChoice; inUse: boolean }) => (
  <div className="group relative flex h-[3.25rem] items-center gap-3 px-3 transition-colors has-[>button:enabled:hover]:bg-[var(--surface-interactive)]">
    {!row.alwaysOn && (
      <>
        <button
          type="button"
          role="radio"
          aria-checked={inUse}
          aria-label={row.name}
          onClick={row.onSelect}
          disabled={!row.onSelect || inUse}
          className="absolute inset-0 focus-visible:outline-none focus-visible:shadow-[inset_var(--focus-ring)] disabled:cursor-default"
        />
        <span
          aria-hidden="true"
          className={`pointer-events-none flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full border transition-colors ${
            inUse ? "border-cloud bg-cloud-10" : "border-border-secondary"
          }`}
        >
          {inUse && <span className="h-1.5 w-1.5 rounded-full bg-cloud" />}
        </span>
      </>
    )}
    <div className="pointer-events-none min-w-0 flex-1">
      <p
        className={`truncate ui-text-label-strong ${
          row.dimmed ? "ui-color-muted" : "ui-color-primary"
        }`}
      >
        {row.name}
      </p>
      <p
        className={`mt-0.5 truncate ui-text-meta ${
          row.factsWarning ? "ui-color-warning" : "ui-color-muted"
        }`}
      >
        {[row.facts, row.size].filter(Boolean).join("  ·  ")}
      </p>
    </div>
    <span className="relative -mr-2 flex shrink-0 items-center">
      {row.action}
    </span>
  </div>
);

// One kind of model as a list: click a row to use it, and the filled radio
// marks the one that runs. A model that runs whenever it is installed sits in
// its own box below, since there is nothing to choose.
const ModelList = ({
  title,
  trailing,
  automatic,
  note,
  rows,
  inUseId,
}: ModelListProps) => {
  const { t } = useLingui();
  const automaticLabel = t({
    id: "settings.models.automatic",
    message: "Automatic",
  });
  const choices = rows.filter((row) => !row.alwaysOn);
  const alwaysOn = rows.filter((row) => row.alwaysOn);
  const box = "divide-y divide-border-primary rounded-lg bg-surface-surface";
  return (
    <section className="space-y-2">
      <div className="flex h-6 items-center gap-2">
        <SectionLabel className="flex-1">{title}</SectionLabel>
        {automatic && (
          <label className="flex items-center gap-2 ui-text-meta ui-color-secondary">
            {automaticLabel}
            <ToggleSwitch
              size="xs"
              enabled={automatic.enabled}
              disabled={automatic.disabled}
              onToggle={() => automatic.onChange(!automatic.enabled)}
              ariaLabel={`${title}: ${automaticLabel}`}
            />
          </label>
        )}
      </div>
      <div
        role="radiogroup"
        aria-label={title}
        className={`scroll-quiet max-h-[16.25rem] overflow-y-auto ${box}`}
      >
        {choices.map((row) => (
          <Row key={row.id} row={row} inUse={row.id === inUseId} />
        ))}
      </div>
      {(trailing || note) && (
        <div className="flex min-h-6 items-center justify-between gap-3 px-1">
          {trailing}
          <div className="min-w-0 ui-text-meta ui-color-muted">{note}</div>
        </div>
      )}
      {alwaysOn.length > 0 && (
        <div className={`mt-3 ${box}`}>
          {alwaysOn.map((row) => (
            <Row key={row.id} row={row} inUse={false} />
          ))}
        </div>
      )}
    </section>
  );
};

export default ModelList;
