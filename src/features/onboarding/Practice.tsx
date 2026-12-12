import { useLingui } from "@lingui/react/macro";
import { invoke } from "@tauri-apps/api/core";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { useTauriEvent } from "../../shared/hooks/useTauriEvent";
import type { PillStatePayload, PillStatus } from "../../types";
import { PRIMARY_BUTTON_CLASS } from "./steps/shared";

export function PracticePrompt() {
  const { t } = useLingui();
  return t({
    id: "onboarding.first_dictation.prompt",
    message: "“This is my first dictation.”",
  });
}

export function DownloadProgress({ percent }: { percent: number }) {
  const { t } = useLingui();
  const label = t({
    id: "onboarding.downloads.speech",
    message: "Speech model",
  });
  return (
    <div className="flex w-64 max-w-full flex-col justify-center gap-2 py-1">
      <div className="flex justify-between gap-3 ui-text-body-sm text-content-secondary">
        <span>{label}</span>
        <span className="tabular-nums">{percent}%</span>
      </div>
      <div
        role="progressbar"
        aria-label={label}
        aria-valuenow={percent}
        className="h-1 overflow-hidden rounded-full bg-border-secondary"
      >
        <div
          className="h-full rounded-full bg-local transition-[width]"
          style={{ width: `${percent}%` }}
        />
      </div>
    </div>
  );
}

export function usePracticeRecording(
  disabled: boolean,
  onFailure: (failed: boolean) => void,
) {
  const { t } = useLingui();
  const holdingRef = useRef(false);
  const [holding, setHolding] = useState(false);
  const [pillStatus, setPillStatus] = useState<PillStatus | null>(null);
  const isListening = holding || pillStatus === "listening";
  const isProcessing = pillStatus === "processing";
  useTauriEvent<PillStatePayload>(
    "pill:state",
    ({ status }) => {
      setPillStatus(status);
      if (status === "listening" || status === "error")
        onFailure(status === "error");
    },
    {
      onListening: () => {
        void invoke<PillStatus>("get_pill_status")
          .then((status) => setPillStatus((current) => current ?? status))
          .catch(() => setPillStatus((current) => current ?? "idle"));
      },
    },
  );
  const cannotStart =
    disabled ||
    pillStatus === null ||
    isProcessing ||
    (isListening && !holding);
  const stopHold = useCallback(() => {
    if (!holdingRef.current) return;
    holdingRef.current = false;
    setHolding(false);
    void invoke("stop_hold_recording").catch(() => {});
  }, []);

  useEffect(() => stopHold, [stopHold]);

  const startHold = (event: ReactPointerEvent<HTMLButtonElement>) => {
    if (cannotStart) {
      return;
    }
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    holdingRef.current = true;
    setHolding(true);
    onFailure(false);
    void invoke("start_hold_recording")
      .then(() => {
        if (!holdingRef.current) {
          void invoke("stop_hold_recording").catch(() => {});
        }
      })
      .catch(() => {
        if (!holdingRef.current) return;
        holdingRef.current = false;
        setHolding(false);
        onFailure(true);
      });
  };

  const holdLabel = isProcessing
    ? t({
        id: "native.pill.processing",
        message: "Processing...",
      })
    : isListening
      ? t({
          id: "onboarding.first_dictation.listening",
          message: "Listening…",
        })
      : t({
          id: "onboarding.first_dictation.hold",
          message: "Hold to dictate",
        });

  const button = (
    <button
      type="button"
      onPointerDown={startHold}
      onPointerUp={stopHold}
      onPointerCancel={stopHold}
      onLostPointerCapture={stopHold}
      disabled={cannotStart}
      aria-pressed={isListening}
      className={`${PRIMARY_BUTTON_CLASS} select-none touch-none`}
    >
      {holdLabel}
    </button>
  );
  return { holding, isListening, isProcessing, button };
}
