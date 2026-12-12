import { useLingui } from "@lingui/react/macro";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useModelDownloadEvents } from "../../shared/hooks/useModelDownloadEvents";
import { isRemoteSpeechInUse } from "../../shared/lib/speechProviders";
import { shortcutDisplayParts } from "../../shared/lib/shortcuts";
import { checkModelStatus } from "../settings/models-api";
import { modelKeys } from "../settings/models-queries";
import { useSettings } from "../settings/queries";
import {
  DownloadProgress,
  PracticePrompt,
  usePracticeRecording,
} from "./Practice";
import { PRIMARY_BUTTON_CLASS, ShortcutKeys } from "./steps/shared";

export default function HomePractice({
  onOpenModels,
}: {
  onOpenModels: () => void;
}) {
  const { t } = useLingui();
  const { data: settings } = useSettings();
  const model = settings?.local_model ?? "";
  const remote = settings && isRemoteSpeechInUse(settings);
  const {
    data: status,
    refetch,
    isFetching,
  } = useQuery({
    queryKey: modelKeys.status(model),
    queryFn: () => checkModelStatus(model),
    enabled: !!model && !remote,
    staleTime: 0,
  });
  const [progress, setProgress] = useState<number | null>(null);
  const refresh = (event: { model: string }) => {
    if (event.model !== model) return;
    void refetch().then(() => setProgress(null));
  };
  useModelDownloadEvents({
    enabled: !remote,
    onProgress: (event) => {
      if (event.model === model)
        setProgress(Math.min(100, Math.max(0, Math.round(event.percent))));
    },
    onComplete: refresh,
    onCancelled: refresh,
    onError: refresh,
  });
  const percent = progress ?? status?.download_percent;
  const ready = remote || status?.installed;
  const [failed, setFailed] = useState(false);
  const { isListening, button } = usePracticeRecording(!ready, setFailed);
  const shortcut =
    settings?.smart_enabled && settings.shortcut_bindings.smart[0]?.shortcut;

  return (
    <div className="absolute inset-x-8 top-1/2 z-10 mx-auto flex max-w-md -translate-y-1/2 flex-col items-center gap-5 text-center">
      <h2 className="ui-text-title-lg font-semibold text-content-primary">
        {t({
          id: "onboarding.first_dictation.title.v2",
          message: "Try your first dictation",
        })}
      </h2>
      {ready ? (
        <>
          {shortcut && (
            <ShortcutKeys
              highlighted={isListening}
              parts={shortcutDisplayParts(shortcut)}
            />
          )}
          <p className="ui-text-body-lg text-content-secondary">
            <PracticePrompt />
          </p>
          {button}
          {failed && (
            <p
              role="status"
              className="absolute top-full mt-3 ui-text-body-sm text-content-muted"
            >
              {t({
                id: "onboarding.first_dictation.failed_empty",
                message: "No words came through.",
              })}
            </p>
          )}
        </>
      ) : percent != null ? (
        <DownloadProgress percent={percent} />
      ) : (
        !isFetching && (
          <>
            <p className="ui-text-body-sm text-content-muted">
              {t({
                id: "onboarding.speech_model_failed",
                message: "The speech model didn't download.",
              })}
            </p>
            <button
              type="button"
              onClick={onOpenModels}
              className={PRIMARY_BUTTON_CLASS}
            >
              {t({ id: "settings.modal.tab.models", message: "Models" })}
            </button>
          </>
        )
      )}
    </div>
  );
}
