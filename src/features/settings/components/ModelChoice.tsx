import type { ReactNode } from "react";
import { useLingui } from "@lingui/react/macro";
import { Trash } from "@phosphor-icons/react";
import { useShiftHeld } from "../../../shared/hooks/useShiftHeld";
import type { ModelCapability } from "../../../shared/ui/ModelCapabilityIcon";

// One thing a Models list can run: a model on this computer, or the server or
// cloud provider.
export type ModelChoice = {
  id: string;
  name: string;
  // Shown as icons after the name, as in Add Model.
  capabilities?: ModelCapability[];
  // The line under the name: language and size, or why it can't be chosen.
  facts: string;
  factsWarning?: boolean;
  dimmed?: boolean;
  // Absent when it can't be chosen; its facts say why.
  onSelect?: () => void;
  // True for a model that runs whenever it is installed.
  alwaysOn?: boolean;
  action?: ReactNode;
};

// Shows on hover of its row, or on every row while Shift is held.
export const DeleteModelButton = ({ onDelete }: { onDelete: () => void }) => {
  const { t } = useLingui();
  const shiftHeld = useShiftHeld();
  const label = t({
    id: "settings.models.installed.delete_model",
    message: "Delete model",
  });
  return (
    <button
      type="button"
      onClick={onDelete}
      title={label}
      aria-label={label}
      className={`flex h-6 w-6 items-center justify-center rounded-md transition-colors hover:bg-error/10 hover:text-error ${
        shiftHeld
          ? "text-error opacity-100"
          : "text-content-disabled opacity-0 group-hover:opacity-100 focus-visible:opacity-100 focus-visible:text-error"
      }`}
    >
      <Trash size={12} aria-hidden="true" />
    </button>
  );
};
