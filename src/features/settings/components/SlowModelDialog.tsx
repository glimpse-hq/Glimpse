import { useId, useRef } from "react";
import { createPortal } from "react-dom";
import { plural } from "@lingui/core/macro";
import { useLingui } from "@lingui/react/macro";
import { AnimatePresence, motion } from "framer-motion";
import { useFocusTrap } from "../../../shared/hooks/useFocusTrap";

const SlowModelDialog = ({
  open,
  seconds,
  onCancel,
  onConfirm,
}: {
  open: boolean;
  seconds: number;
  onCancel: () => void;
  onConfirm: () => void;
}) => {
  const { t } = useLingui();
  const dialogRef = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const detailId = useId();
  const rounded = Math.max(1, Math.round(seconds));
  useFocusTrap(dialogRef, open, onCancel);

  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          className="settings-typescale font-sans fixed inset-0 z-[100] flex items-center justify-center bg-black/70 px-6 backdrop-blur-xs"
          onClick={onCancel}
        >
          <motion.div
            ref={dialogRef}
            initial={{ scale: 0.96, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            exit={{ scale: 0.96, opacity: 0 }}
            transition={{ duration: 0.18 }}
            className="w-full max-w-sm rounded-2xl border border-border-primary bg-surface-tertiary p-5 ui-shadow-modal-deep"
            onClick={(event) => event.stopPropagation()}
            role="alertdialog"
            aria-modal="true"
            aria-labelledby={titleId}
            aria-describedby={detailId}
          >
            <p
              id={titleId}
              className="ui-text-body-lg font-semibold text-content-primary"
            >
              {t({
                id: "settings.models.slow_notice.title",
                message: "Glimpse C1 is slow on this computer",
              })}
            </p>
            <p
              id={detailId}
              className="mt-0.5 ui-text-label text-content-muted"
            >
              {t({
                id: "settings.models.slow_notice.detail",
                message: plural(rounded, {
                  one: "Cleanup will take about # second per dictation.",
                  other: "Cleanup will take about # seconds per dictation.",
                }),
              })}
            </p>
            <div className="mt-4 flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={onCancel}
                className="rounded-lg px-3 py-2 ui-text-body-sm font-medium text-content-muted transition-colors hover:text-content-primary"
              >
                {t({ id: "settings.app.cancel", message: "Cancel" })}
              </button>
              <button
                type="button"
                onClick={onConfirm}
                className="ui-button-primary rounded-lg px-4 py-2 ui-text-body-sm"
              >
                {t({
                  id: "settings.models.slow_notice.confirm",
                  message: "Use Glimpse C1",
                })}
              </button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
};

export default SlowModelDialog;
