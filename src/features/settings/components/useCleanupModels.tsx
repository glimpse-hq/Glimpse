import { useState } from "react";
import { plural } from "@lingui/core/macro";
import { useLingui } from "@lingui/react/macro";
import { AnimatePresence } from "framer-motion";
import {
  CLOUD_PROVIDERS,
  getProviderPreset,
  LOCAL_PROVIDERS,
  resolvedLlmEndpoint,
  type LlmProviderPreset,
} from "../../../shared/lib/llmProviders";
import {
  downloadFailureLabel,
  formatModelSize,
} from "../../../shared/lib/modelStats";
import {
  languageName,
  languageSupportedByModel,
} from "../../../shared/lib/transcriptionLanguages";
import type { DownloadEvent, LlmProvider } from "../../../types";
import {
  useCleanupModel,
  useFetchLlmModels,
  useModelRecommendation,
} from "../models-queries";
import { useSettings } from "../queries";
import {
  isLlmProviderReady,
  type useLanguageModelStatus,
} from "../useLanguageModelStatus";
import { hostOf, ModelFileButton, type ModelChoice } from "./ModelChoice";
import SlowModelDialog from "./SlowModelDialog";
import ProviderSheet, {
  ProviderSheetButton,
  type ProviderChoice,
  type ProviderDraft,
} from "./ProviderSheet";

type CleanupModelsProps = {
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
  licenseGateActive: boolean;
  status: ReturnType<typeof useLanguageModelStatus>;
  downloadState: Record<string, DownloadEvent>;
  onDownload: (modelKey: string, ane?: boolean) => void;
  onCancel: (modelKey: string) => void;
  onDelete: (modelKey: string) => void;
};

const toChoice = (
  preset: LlmProviderPreset,
  server: boolean,
): ProviderChoice => ({
  id: preset.id,
  label: preset.label,
  server,
  endpoint: preset.endpoint,
  editableEndpoint: server,
  apiKeyRequired: preset.apiKeyRequired,
  defaultModel: preset.defaultModel,
  canDiscoverModels: true,
});

const SLOW_NOTICE_SEEN_KEY = "cleanup-model-slow-notice-seen";

// What cleanup can run: the models, the provider, and the provider sheet.
const useCleanupModels = ({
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
  status,
  downloadState,
  onDownload,
  onCancel,
  onDelete,
}: CleanupModelsProps) => {
  const { t, i18n } = useLingui();
  const cleanupModel = useCleanupModel().data;
  const dictationLanguage = useSettings().data?.language ?? "";
  const userLanguages = useModelRecommendation().data?.languages;
  const cleanupDownload = cleanupModel
    ? downloadState[cleanupModel.key]
    : undefined;
  const [sheetOpen, setSheetOpen] = useState(false);
  const { mutateAsync: fetchLlmModels } = useFetchLlmModels();
  const preset = getProviderPreset(llmServiceProvider as LlmProvider);
  const service = preset && !preset.onDevice ? preset : null;
  const {
    activeProvider,
    serviceReady,
    ready,
    appleAvailability,
    cleanupModelInstalled,
    cleanupModelGpuUnsupported,
    cleanupModelSlowSeconds,
    showCleanupModel,
  } = status;
  const cleanupModelSlow = cleanupModelSlowSeconds !== null;
  const [slowNoticeOpen, setSlowNoticeOpen] = useState(false);
  // A model chosen by hand that can't run says why; Automatic skips it.
  const chosenButBlocked = (id: string) => !llmAuto && llmProvider === id;

  const choices = [
    ...LOCAL_PROVIDERS.filter((p) => !p.onDevice && p.id !== "custom").map(
      (p) => toChoice(p, true),
    ),
    ...LOCAL_PROVIDERS.filter((p) => p.id === "custom").map((p) => ({
      ...toChoice(p, true),
      label: t({
        id: "settings.language_model.provider.custom",
        message: "Custom",
      }),
    })),
    ...CLOUD_PROVIDERS.map((p) => toChoice(p, false)),
  ];

  const done = (draft: ProviderDraft) => {
    setSheetOpen(false);
    if (!draft.provider) return;
    setLlmServiceProvider(draft.provider);
    setLlmEndpoint(draft.endpoint);
    setLlmApiKey(draft.apiKey);
    setLlmModel(draft.model);
    if (!llmAuto) setLlmProvider(draft.provider as LlmProvider);
  };

  // Choosing a model by hand turns Automatic off and keeps the server or
  // cloud setup, so switching back is one click.
  const select = (value: LlmProvider) => {
    setLlmAuto(false);
    if (value !== llmProvider) setLlmProvider(value);
  };

  const unsupported = t({
    id: "settings.models.status.unsupported",
    message: "Not supported",
  });
  const downloading = cleanupDownload?.status === "downloading";
  const cleanupModelBlocker = cleanupModelGpuUnsupported
    ? unsupported
    : cleanupModelInstalled === false
      ? t({
          id: "settings.models.status.not_installed",
          message: "Not installed",
        })
      : null;
  // A failed download or delete, until the next one starts.
  const cleanupError =
    cleanupDownload?.status === "error"
      ? cleanupDownload.reason
        ? downloadFailureLabel(cleanupDownload.reason)
        : cleanupDownload.message
      : null;
  const appleBlocker =
    appleAvailability === "not_enabled"
      ? t({ id: "settings.models.status.off", message: "Off" })
      : appleAvailability === "not_ready"
        ? t({
            id: "settings.models.status.downloading",
            message: "Downloading",
          })
        : appleAvailability === "unsupported"
          ? unsupported
          : null;
  // Like the backend: the dictation language, or on Auto the user's
  // languages, one of which the cleanup model has to know.
  const cleanupLanguages = dictationLanguage
    ? [dictationLanguage.split("-")[0]]
    : (userLanguages ?? []);
  const missingLanguage =
    cleanupModel &&
    cleanupLanguages.length > 0 &&
    !cleanupLanguages.some((code) =>
      languageSupportedByModel(cleanupModel, code),
    )
      ? languageName(cleanupLanguages[0], i18n.locale)
      : null;
  const serviceId = service?.id ?? null;

  const notSetUp = t({
    id: "settings.models.status.not_set_up",
    message: "Not set up",
  });
  const serviceEndpoint = service
    ? resolvedLlmEndpoint(service.id, llmEndpoint)
    : "";
  const cards: ModelChoice[] = [
    ...(showCleanupModel
      ? [
          {
            id: "bonsai",
            name: "Glimpse C1.3 2B",
            facts:
              cleanupError ??
              cleanupModelBlocker ??
              (chosenButBlocked("bonsai") && missingLanguage
                ? t({
                    id: "settings.models.language.cleanup_language_unsupported",
                    message: `Glimpse C1 doesn't support ${missingLanguage} yet.`,
                  })
                : cleanupModelSlow
                  ? t({
                      id: "settings.models.status.slow",
                      message: "Slow on this computer",
                    })
                  : cleanupModel
                    ? t({
                        id: "settings.models.language_count",
                        message: plural(
                          cleanupModel.supported_languages.length,
                          {
                            one: "# language",
                            other: "# languages",
                          },
                        ),
                      })
                    : ""),
            size: downloading
              ? `${Math.round(cleanupDownload.percent)}%`
              : cleanupModel
                ? formatModelSize(cleanupModel.size_mb)
                : undefined,
            factsWarning:
              cleanupError !== null ||
              (chosenButBlocked("bonsai") &&
                (cleanupModelBlocker !== null ||
                  missingLanguage !== null ||
                  cleanupModelSlow)),
            dimmed: cleanupModelBlocker !== null,
            onSelect:
              licenseGateActive && cleanupModelBlocker === null
                ? () =>
                    cleanupModelSlow &&
                    (llmAuto || llmProvider !== "bonsai") &&
                    !localStorage.getItem(SLOW_NOTICE_SEEN_KEY)
                      ? setSlowNoticeOpen(true)
                      : select("bonsai")
                : undefined,
            action: cleanupModel ? (
              <ModelFileButton
                installed={cleanupModelInstalled === true}
                downloading={downloading}
                onDownload={
                  licenseGateActive && !cleanupModelGpuUnsupported
                    ? () => onDownload(cleanupModel.key, false)
                    : undefined
                }
                onCancel={() => onCancel(cleanupModel.key)}
                onDelete={() => onDelete(cleanupModel.key)}
              />
            ) : undefined,
          },
        ]
      : []),
    ...(appleAvailability !== null
      ? [
          {
            id: "apple",
            name: "Apple Intelligence",
            facts:
              chosenButBlocked("apple") && appleAvailability === "not_enabled"
                ? t({
                    id: "settings.language_model.apple.not_enabled",
                    message:
                      "Turn on Apple Intelligence in System Settings to use this.",
                  })
                : (appleBlocker ??
                  t({ id: "model_picker.built_in", message: "Built in" })),
            factsWarning: chosenButBlocked("apple") && appleBlocker !== null,
            dimmed: appleBlocker !== null,
            onSelect:
              licenseGateActive && appleBlocker === null
                ? () => select("apple")
                : undefined,
          },
        ]
      : []),
    {
      id: serviceReady && serviceId ? serviceId : "cleanup-provider",
      name:
        service && serviceReady
          ? service.label
          : t({
              id: "settings.models.provider.title",
              message: "Server or cloud",
            }),
      facts:
        service && serviceReady
          ? [llmModel, hostOf(serviceEndpoint)].filter(Boolean).join("  ·  ")
          : notSetUp,
      factsWarning:
        !serviceReady && serviceId !== null && chosenButBlocked(serviceId),
      dimmed: !serviceReady,
      onSelect:
        !serviceReady || !serviceId
          ? () => setSheetOpen(true)
          : licenseGateActive
            ? () => select(serviceId)
            : undefined,
      action: (
        <ProviderSheetButton
          configured={serviceReady}
          onClick={() => setSheetOpen(true)}
        />
      ),
    },
  ];
  // The model that runs, or the one chosen by hand that can't.
  const inUseId = llmAuto
    ? ready === true
      ? activeProvider
      : null
    : serviceReady || llmProvider !== serviceId
      ? llmProvider
      : "cleanup-provider";

  return {
    models: cards.slice(0, -1),
    provider: cards[cards.length - 1],
    inUse: cards.find((card) => card.id === inUseId) ?? null,
    automatic: { enabled: llmAuto, onChange: setLlmAuto },
    sheet: (
      <>
        <SlowModelDialog
          open={slowNoticeOpen}
          seconds={cleanupModelSlowSeconds ?? 0}
          onCancel={() => setSlowNoticeOpen(false)}
          onConfirm={() => {
            localStorage.setItem(SLOW_NOTICE_SEEN_KEY, "1");
            setSlowNoticeOpen(false);
            select("bonsai");
          }}
        />
        <AnimatePresence>
          {sheetOpen && (
            <ProviderSheet
              title={t({
                id: "settings.models.provider.language_title",
                message: "Language provider",
              })}
              choices={choices}
              initial={{
                provider: serviceId,
                endpoint: llmEndpoint,
                apiKey: llmApiKey,
                model: llmModel,
              }}
              automaticModel={null}
              isValid={(draft) =>
                draft.provider !== null &&
                isLlmProviderReady({
                  provider: draft.provider as LlmProvider,
                  endpoint: draft.endpoint,
                  apiKey: draft.apiKey,
                  model: draft.model,
                })
              }
              fetchModels={(endpoint, apiKey) =>
                fetchLlmModels({ endpoint, apiKey })
              }
              onCancel={() => setSheetOpen(false)}
              onDone={done}
            />
          )}
        </AnimatePresence>
      </>
    ),
  };
};

export default useCleanupModels;
