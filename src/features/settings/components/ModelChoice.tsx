import type { ReactNode } from "react";
import { useLingui } from "@lingui/react/macro";
import { Square, Trash } from "@phosphor-icons/react";
import { useShiftHeld } from "../../../shared/hooks/useShiftHeld";

// One thing a Models list can run: a model on this computer, or the server or
// cloud provider.
export type ModelChoice = {
  id: string;
  name: string;
  // Under the name: what it supports, or why it can't be chosen.
  facts: string;
  factsWarning?: boolean;
  // Download size, or "Built in".
  size?: string;
  dimmed?: boolean;
  // Absent when it can't be chosen; its facts say why.
  onSelect?: () => void;
  // True for a model that runs whenever it is installed.
  alwaysOn?: boolean;
  action?: ReactNode;
};

export const hostOf = (endpoint: string) =>
  endpoint.replace(/^[a-z]+:\/\//i, "").replace(/\/.*$/, "");

// Download, cancel while downloading, or delete once installed.
export const ModelFileButton = ({
  installed,
  downloading,
  onDownload,
  onCancel,
  onDelete,
}: {
  installed: boolean;
  downloading: boolean;
  onDownload?: () => void;
  onCancel: () => void;
  onDelete: () => void;
}) => {
  const { t } = useLingui();
  const cancelLabel = t({ id: "model_picker.cancel", message: "Cancel" });
  if (downloading)
    return (
      <button
        type="button"
        onClick={onCancel}
        title={cancelLabel}
        aria-label={cancelLabel}
        className="flex h-6 w-6 items-center justify-center rounded-md text-error transition-colors hover:bg-error/10"
      >
        <Square size={10} weight="fill" aria-hidden="true" />
      </button>
    );
  if (installed) return <DeleteModelButton onDelete={onDelete} />;
  if (!onDownload) return null;
  return (
    <button
      type="button"
      onClick={onDownload}
      className="ui-button-ghost h-6 whitespace-nowrap px-2 ui-text-meta font-medium"
    >
      {t({ id: "model_picker.download", message: "Download" })}
    </button>
  );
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
