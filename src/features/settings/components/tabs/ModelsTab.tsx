import { useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useLingui } from "@lingui/react/macro";
import { AnimatePresence, motion } from "framer-motion";
import { Broom, Plus, Square } from "@phosphor-icons/react";
import { DeleteModelButton, type ModelChoice } from "../ModelChoice";
import ModelList from "../ModelList";
import ModelCatalog from "../ModelCatalog";
import useCleanupModels from "../useCleanupModels";
import useSpeechModels from "../useSpeechModels";
import {
  downloadFailureLabel,
  formatModelSize,
} from "../../../../shared/lib/modelStats";
import { useFocusTrap } from "../../../../shared/hooks/useFocusTrap";
import { useSettings } from "../../queries";
import { useLanguageModelStatus } from "../../useLanguageModelStatus";
import {
  languageName,
  languageSupportedByModel,
} from "../../../../shared/lib/transcriptionLanguages";
import type {
  DownloadEvent,
  LlmProvider,
  ModelInfo,
  ModelStatus,
  RemoteSpeechProvider,
} from "../../../../types";

const GHOST_BUTTON_CLASS =
  "ui-button-ghost h-6 whitespace-nowrap px-2 ui-text-meta font-medium";

const LINK_CLASS =
  "ui-color-primary underline underline-offset-2 decoration-[var(--color-border-secondary)] transition-colors hover:decoration-[var(--color-text-primary)]";

type ModelsTabProps = {
  modelCatalog: ModelInfo[];
  diarizerModel: ModelInfo | null;
  modelStatus: Record<string, ModelStatus>;
  downloadState: Record<string, DownloadEvent>;
  localModel: string;
  remoteSpeechEnabled: boolean;
  setRemoteSpeechEnabled: (value: boolean) => void;
  remoteSpeechProvider: RemoteSpeechProvider;
  setRemoteSpeechProvider: (value: RemoteSpeechProvider) => void;
  remoteSpeechEndpoint: string;
  setRemoteSpeechEndpoint: (value: string) => void;
  remoteSpeechApiKey: string;
  setRemoteSpeechApiKey: (value: string) => void;
  remoteSpeechModel: string;
  setRemoteSpeechModel: (value: string) => void;
  remoteSpeechConfigReady: boolean;
  llmProvider: LlmProvider;
  setLlmProvider: (value: LlmProvider) => void;
  llmEndpoint: string;
  setLlmEndpoint: (value: string) => void;
  llmApiKey: string;
  setLlmApiKey: (value: string) => void;
  llmModel: string;
  setLlmModel: (value: string) => void;
  llmServiceProvider: string;
  setLlmServiceProvider: (value: string) => void;
  llmAuto: boolean;
  setLlmAuto: (value: boolean) => void;
  cleanupOffEverywhere: boolean;
  onOpenShortcuts: () => void;
  onOpenAccount: () => void;
  licenseGateActive: boolean;
  setLocalModel: (value: string) => void;
  handleDownload: (modelKey: string, ane?: boolean) => void;
  handleDelete: (modelKey: string) => void;
  handleCancelDownload: (modelKey: string) => void;
};

const ModelsTab = ({
  modelCatalog,
  diarizerModel,
  modelStatus,
  downloadState,
  localModel,
  remoteSpeechEnabled,
  setRemoteSpeechEnabled,
  remoteSpeechProvider,
  setRemoteSpeechProvider,
  remoteSpeechEndpoint,
  setRemoteSpeechEndpoint,
  remoteSpeechApiKey,
  setRemoteSpeechApiKey,
  remoteSpeechModel,
  setRemoteSpeechModel,
  remoteSpeechConfigReady,
  llmProvider,
  setLlmProvider,
  llmEndpoint,
  setLlmEndpoint,
  llmApiKey,
  setLlmApiKey,
  llmModel,
  setLlmModel,
  llmServiceProvider,
  setLlmServiceProvider,
  llmAuto,
  setLlmAuto,
  cleanupOffEverywhere,
  onOpenShortcuts,
  onOpenAccount,
  licenseGateActive,
  setLocalModel,
  handleDownload,
  handleDelete,
  handleCancelDownload,
}: ModelsTabProps) => {
  const { t, i18n } = useLingui();
  const [adding, setAdding] = useState(false);
  const dialogRef = useRef<HTMLDivElement>(null);
  useFocusTrap(dialogRef, adding, () => setAdding(false));
  const language = useSettings().data?.language ?? "";
  const unsupportedLanguage = (model: ModelInfo) =>
    languageSupportedByModel(model, language)
      ? null
      : languageName(language, i18n.locale);
  const cleanupStatus = useLanguageModelStatus({
    llmProvider,
    llmAuto,
    llmServiceProvider,
    llmEndpoint,
    llmApiKey,
    llmModel,
    licenseGateActive,
  });
  const addLabel = t({ id: "settings.models.add", message: "Add Model…" });

  const speech = useSpeechModels({
    modelCatalog,
    modelStatus,
    downloadState,
    unsupportedLanguage,
    localModel,
    setLocalModel,
    onDelete: handleDelete,
    enabled: remoteSpeechEnabled,
    setEnabled: setRemoteSpeechEnabled,
    configReady: remoteSpeechConfigReady,
    provider: remoteSpeechProvider,
    setProvider: setRemoteSpeechProvider,
    endpoint: remoteSpeechEndpoint,
    setEndpoint: setRemoteSpeechEndpoint,
    apiKey: remoteSpeechApiKey,
    setApiKey: setRemoteSpeechApiKey,
    model: remoteSpeechModel,
    setModel: setRemoteSpeechModel,
  });
  const cleanup = useCleanupModels({
    llmProvider,
    setLlmProvider,
    llmEndpoint,
    setLlmEndpoint,
    llmApiKey,
    setLlmApiKey,
    llmModel,
    setLlmModel,
    llmServiceProvider,
    setLlmServiceProvider,
    llmAuto,
    setLlmAuto,
    licenseGateActive,
    status: cleanupStatus,
    downloadState,
    onDownload: handleDownload,
  });

  const diarizerDownload = diarizerModel
    ? downloadState[diarizerModel.key]
    : undefined;
  const diarizerInstalled = Boolean(
    diarizerModel && modelStatus[diarizerModel.key]?.installed,
  );
  const cancelLabel = t({ id: "model_picker.cancel", message: "Cancel" });
  const speakersLabel = t({
    id: "onboarding.downloads.speakers",
    message: "Speaker detection",
  });
  // Runs whenever it is installed, so there is nothing to choose.
  const speakers: ModelChoice | null = diarizerModel && {
    id: "speakers",
    name: diarizerModel.label,
    alwaysOn: true,
    dimmed: !diarizerInstalled,
    facts: `${speakersLabel}  ·  ${
      diarizerDownload?.status === "downloading"
        ? `${Math.round(diarizerDownload.percent)}%`
        : !diarizerInstalled && diarizerDownload?.status === "error"
          ? diarizerDownload.reason
            ? downloadFailureLabel(diarizerDownload.reason)
            : diarizerDownload.message
          : formatModelSize(diarizerModel.size_mb)
    }`,
    factsWarning: !diarizerInstalled && diarizerDownload?.status === "error",
    action:
      diarizerDownload?.status === "downloading" ? (
        <button
          type="button"
          onClick={() => handleCancelDownload(diarizerModel.key)}
          title={cancelLabel}
          aria-label={cancelLabel}
          className="flex h-6 w-6 items-center justify-center rounded-md text-error transition-colors hover:bg-error/10"
        >
          <Square size={10} weight="fill" aria-hidden="true" />
        </button>
      ) : diarizerInstalled ? (
        <DeleteModelButton onDelete={() => handleDelete(diarizerModel.key)} />
      ) : (
        <button
          type="button"
          onClick={() => handleDownload(diarizerModel.key, false)}
          className={GHOST_BUTTON_CLASS}
        >
          {t({ id: "model_picker.download", message: "Download" })}
        </button>
      ),
  };
  const speechLabel = t({ id: "settings.models.speech", message: "Speech" });
  const cleanupLabel = t({ id: "settings.models.cleanup", message: "Cleanup" });
  const cleanupNote = !licenseGateActive ? (
    <p>
      {t({
        id: "settings.general.shortcuts.cleanup_locked.v4",
        message: "Cleanup comes with a Glimpse license.",
      })}{" "}
      <button type="button" onClick={onOpenAccount} className={LINK_CLASS}>
        {t({
          id: "settings.general.shortcuts.cleanup_locked.unlock.v3",
          message: "Unlock",
        })}
      </button>
    </p>
  ) : cleanupOffEverywhere ? (
    <p className="flex items-start gap-1.5">
      <Broom size={13} aria-hidden="true" className="shrink-0" />
      <span>
        {t({
          id: "settings.models.cleanup_off",
          message: "Cleanup is off for all your shortcuts.",
        })}{" "}
        <button type="button" onClick={onOpenShortcuts} className={LINK_CLASS}>
          {t({
            id: "settings.models.cleanup_off.shortcuts",
            message: "Shortcuts",
          })}
        </button>
      </span>
    </p>
  ) : null;
  return (
    <>
      <div className="max-w-column space-y-6">
        <ModelList
          title={speechLabel}
          trailing={
            <button
              type="button"
              onClick={() => setAdding(true)}
              className={`${GHOST_BUTTON_CLASS} -ml-1 flex items-center gap-1`}
            >
              <Plus size={11} aria-hidden="true" />
              {addLabel}
            </button>
          }
          automatic={speech.automatic}
          note={speech.note}
          rows={[
            ...speech.models,
            speech.provider,
            ...(speakers ? [speakers] : []),
          ]}
          inUseId={speech.inUse?.id ?? null}
        />
        <ModelList
          title={cleanupLabel}
          automatic={{ ...cleanup.automatic, disabled: !licenseGateActive }}
          note={cleanupNote}
          rows={[...cleanup.models, cleanup.provider]}
          inUseId={cleanup.inUse?.id ?? null}
        />
      </div>
      {speech.sheet}
      {cleanup.sheet}
      {createPortal(
        <AnimatePresence>
          {adding && (
            <motion.div
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              className="settings-typescale font-sans fixed inset-0 z-[100] flex items-center justify-center bg-black/70 px-6 backdrop-blur-xs"
              onClick={() => setAdding(false)}
            >
              <motion.div
                ref={dialogRef}
                role="dialog"
                aria-modal="true"
                aria-label={addLabel}
                initial={{ scale: 0.96, opacity: 0 }}
                animate={{ scale: 1, opacity: 1 }}
                exit={{ scale: 0.96, opacity: 0 }}
                transition={{ duration: 0.18 }}
                className="flex h-[min(36rem,calc(100vh-6rem))] w-full max-w-xl flex-col rounded-2xl border border-border-primary bg-surface-tertiary p-5 ui-shadow-modal-deep"
                onClick={(event) => event.stopPropagation()}
              >
                <ModelCatalog
                  className="min-h-0 flex-1"
                  catalog={modelCatalog}
                  isInstalled={(key) => Boolean(modelStatus[key]?.installed)}
                  isAneInstalled={(key) =>
                    Boolean(modelStatus[key]?.ane_installed)
                  }
                  progressFor={(key) => downloadState[key]}
                  unsupportedLanguage={unsupportedLanguage}
                  onDownload={handleDownload}
                  onDelete={handleDelete}
                  onCancel={handleCancelDownload}
                />
                <div className="mt-4 flex justify-end">
                  <button
                    type="button"
                    onClick={() => setAdding(false)}
                    className="ui-button-primary rounded-lg px-4 py-2 ui-text-body-sm"
                  >
                    {t({
                      id: "settings.models.provider.done",
                      message: "Done",
                    })}
                  </button>
                </div>
              </motion.div>
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </>
  );
};

export default ModelsTab;
