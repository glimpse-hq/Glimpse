import type { ReactNode } from "react";
import { useLingui } from "@lingui/react/macro";
import { Check } from "@phosphor-icons/react";
import SectionLabel from "../../../shared/ui/SectionLabel";
import ToggleSwitch from "../../../shared/ui/ToggleSwitch";
import ModelCapabilityIcon from "../../../shared/ui/ModelCapabilityIcon";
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

// One kind of model as a list: click a row to use it, and the check marks the
// one that runs. A row is the one Add Model draws: the name with icons for
// what the model supports, then its language and size.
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
      <div className="divide-y divide-border-primary overflow-hidden rounded-lg bg-surface-surface">
        <div
          role={automatic ? "radiogroup" : undefined}
          aria-label={automatic ? title : undefined}
          className="scroll-quiet max-h-[16.25rem] divide-y divide-border-primary overflow-y-auto"
        >
          {rows.map((row) => {
            const inUse = row.id === inUseId;
            return (
              <div
                key={row.id}
                className="group relative flex h-[3.25rem] items-center gap-3 px-3 transition-colors has-[[role=radio]:enabled:hover]:bg-[var(--surface-interactive)]"
              >
                {automatic && !row.alwaysOn && (
                  <button
                    type="button"
                    role="radio"
                    aria-checked={inUse}
                    aria-label={row.name}
                    onClick={row.onSelect}
                    disabled={!row.onSelect || inUse}
                    className="absolute inset-0 focus-visible:outline-none focus-visible:shadow-[inset_var(--focus-ring)] disabled:cursor-default"
                  />
                )}
                <div className="pointer-events-none min-w-0 flex-1">
                  <p
                    className={`flex min-w-0 items-center gap-1.5 ui-text-label-strong ${
                      row.dimmed ? "ui-color-muted" : "ui-color-primary"
                    }`}
                  >
                    <span className="truncate">{row.name}</span>
                    {row.capabilities?.map((capability) => (
                      <span
                        key={capability}
                        className="pointer-events-auto relative inline-flex"
                      >
                        <ModelCapabilityIcon capability={capability} />
                      </span>
                    ))}
                  </p>
                  <p
                    className={`mt-0.5 truncate ui-text-meta tabular-nums ${
                      row.factsWarning ? "ui-color-warning" : "ui-color-muted"
                    }`}
                  >
                    {row.facts}
                  </p>
                </div>
                <span className="relative -mr-2 flex shrink-0 items-center">
                  {row.action}
                </span>
                <span className="pointer-events-none flex w-4 shrink-0 justify-end ui-color-cloud">
                  {inUse && <Check size={14} aria-hidden="true" />}
                </span>
              </div>
            );
          })}
        </div>
      </div>
      {(trailing || note) && (
        <div className="flex min-h-6 items-center justify-between gap-3 px-1">
          {trailing}
          <div className="min-w-0 ui-text-meta ui-color-muted">{note}</div>
        </div>
      )}
    </section>
  );
};

export default ModelList;
