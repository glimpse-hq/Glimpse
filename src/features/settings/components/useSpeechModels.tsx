import { useEffect, useState } from "react";
import { plural } from "@lingui/core/macro";
import { useLingui } from "@lingui/react/macro";
import { AnimatePresence } from "framer-motion";
import {
  CLOUD_SPEECH_PROVIDERS,
  getSpeechProviderPreset,
  isRemoteSpeechConfigured,
  LOCAL_SPEECH_PROVIDERS,
  resolvedSpeechModel,
  supportsSpeechProviderModelDiscovery,
  type SpeechProviderPreset,
} from "../../../shared/lib/speechProviders";
import {
  deriveModelStats,
  formatModelSize,
  isBuiltInModel,
  modelSizeMb,
  sortInstalledModels,
} from "../../../shared/lib/modelStats";
import { showErrorToast } from "../../../shared/lib/errorToast";
import {
  hasModelCapability,
  MODEL_CAPABILITY_TIMESTAMPS,
} from "../../../shared/lib/modelCapabilities";
import {
  capabilityCopy,
  MODEL_CAPABILITY_ORDER,
} from "../../../shared/ui/ModelCapabilityIcon";
import { setLocalModelAuto } from "../models-api";
import {
  resolveLocalFallbackModel,
  useFetchRemoteSpeechModels,
  useLoadingSpeechModel,
  useModelRecommendation,
} from "../models-queries";
import { useSettings } from "../queries";
import { DeleteModelButton, hostOf, type ModelChoice } from "./ModelChoice";
import ProviderSheet, {
  ProviderSheetButton,
  type ProviderChoice,
  type ProviderDraft,
} from "./ProviderSheet";
import type {
  DownloadEvent,
  ModelInfo,
  ModelStatus,
  RemoteSpeechProvider,
} from "../../../types";

type SpeechModelsProps = {
  modelCatalog: ModelInfo[];
  modelStatus: Record<string, ModelStatus>;
  downloadState: Record<string, DownloadEvent>;
  /** The dictation language's name, when the model can't transcribe it. */
  unsupportedLanguage: (model: ModelInfo) => string | null;
  localModel: string;
  setLocalModel: (value: string) => void;
  onDelete: (modelKey: string) => void;
  enabled: boolean;
  setEnabled: (value: boolean) => void;
  configReady: boolean;
  provider: RemoteSpeechProvider;
  setProvider: (value: RemoteSpeechProvider) => void;
  endpoint: string;
  setEndpoint: (value: string) => void;
  apiKey: string;
  setApiKey: (value: string) => void;
  model: string;
  setModel: (value: string) => void;
};

const toChoice = (
  preset: SpeechProviderPreset,
  server: boolean,
): ProviderChoice => ({
  id: preset.id,
  label: preset.label,
  server,
  endpoint: preset.endpoint,
  editableEndpoint: server,
  apiKeyRequired: preset.apiKeyRequired,
  defaultModel: preset.defaultModel,
  canDiscoverModels: supportsSpeechProviderModelDiscovery(preset.id),
});

// What speech can run: the models, the provider, and the provider sheet.
const useSpeechModels = ({
  modelCatalog,
  modelStatus,
  downloadState,
  unsupportedLanguage: unsupportedLanguageOf,
  localModel,
  setLocalModel,
  onDelete,
  enabled,
  setEnabled,
  configReady,
  provider,
  setProvider,
  endpoint,
  setEndpoint,
  apiKey,
  setApiKey,
  model,
  setModel,
}: SpeechModelsProps) => {
  const { t } = useLingui();
  const [sheetOpen, setSheetOpen] = useState(false);
  // Turns cloud speech on once the settings from the sheet have landed.
  const [enableWhenReady, setEnableWhenReady] = useState(false);
  const { mutateAsync: fetchSpeechModels } = useFetchRemoteSpeechModels();
  const automatic = useSettings().data?.local_model_auto ?? false;
  const recommendedKey = useModelRecommendation().data?.key;
  const loadingModel = useLoadingSpeechModel();
  const cloud = enabled && configReady;
  const localInUse = resolveLocalFallbackModel(
    modelCatalog,
    modelStatus,
    localModel,
  );
  const installed = sortInstalledModels(
    modelCatalog.filter((item) => modelStatus[item.key]?.installed),
  );
  const preset = getSpeechProviderPreset(provider);
  const custom = getSpeechProviderPreset("custom");
  const choices = [
    ...LOCAL_SPEECH_PROVIDERS.map((item) => toChoice(item, true)),
    ...(custom
      ? [
          {
            ...toChoice(custom, true),
            label: t({
              id: "settings.speech_model.provider.custom",
              message: "Custom",
            }),
          },
        ]
      : []),
    ...CLOUD_SPEECH_PROVIDERS.map((item) => toChoice(item, false)),
  ];

  useEffect(() => {
    if (!enableWhenReady || !configReady) return;
    setEnableWhenReady(false);
    if (!enabled) setEnabled(true);
  }, [configReady, enableWhenReady, enabled, setEnabled]);

  const done = (draft: ProviderDraft) => {
    setSheetOpen(false);
    if (!draft.provider) return;
    setProvider(draft.provider as RemoteSpeechProvider);
    setEndpoint(draft.endpoint);
    setApiKey(draft.apiKey);
    setModel(draft.model);
    setEnableWhenReady(true);
  };

  const pickAutomatic = async () => {
    try {
      await setLocalModelAuto(true);
    } catch (err) {
      showErrorToast(String(err));
      return;
    }
    if (enabled) setEnabled(false);
  };
  // Choosing a model by hand turns Automatic off.
  const choose = async (key: string) => {
    if (automatic) {
      try {
        await setLocalModelAuto(false);
      } catch (err) {
        showErrorToast(String(err));
        return;
      }
    }
    setLocalModel(key);
  };

  const download = recommendedKey ? downloadState[recommendedKey] : undefined;
  const modelLabel = modelCatalog.find(
    (item) => item.key === recommendedKey,
  )?.label;
  const percent = Math.round(download?.percent ?? 0);

  // Nearly every model has timestamps, so the list leaves them out.
  const capabilities = (item: ModelInfo) =>
    MODEL_CAPABILITY_ORDER.filter(
      (capability) =>
        capability !== MODEL_CAPABILITY_TIMESTAMPS &&
        hasModelCapability(item, capability),
    ).map((capability) => capabilityCopy(capability).label);
  const join = (parts: (string | null | false | undefined)[]) =>
    parts.filter(Boolean).join("  ·  ");

  const modelCard = (item: ModelInfo): ModelChoice => {
    const unsupportedLanguage = unsupportedLanguageOf(item);
    const stats = deriveModelStats(item);
    const builtIn = isBuiltInModel(item);
    return {
      id: `speech:${item.key}`,
      name: item.label,
      facts: join([
        unsupportedLanguage
          ? t({
              id: "model_picker.language_unsupported",
              message: `Doesn't support ${unsupportedLanguage}`,
            })
          : stats.englishOnly
            ? t({ id: "model_picker.english", message: "English" })
            : t({
                id: "settings.models.language_count",
                message: plural(stats.langCount, {
                  one: "# language",
                  other: "# languages",
                }),
              }),
        ...capabilities(item),
        // Cloud speech runs first; this model takes over when it fails.
        cloud &&
          item.key === localInUse?.key &&
          t({ id: "settings.models.card.fallback", message: "Fallback" }),
        !item.downloadable &&
          t({ id: "settings.models.installed.legacy", message: "Legacy" }),
      ]),
      size: builtIn
        ? t({ id: "model_picker.built_in", message: "Built in" })
        : formatModelSize(
            modelSizeMb(item, Boolean(modelStatus[item.key]?.ane_installed)),
          ),
      factsWarning:
        !cloud &&
        item.key === localInUse?.key &&
        unsupportedLanguageOf(item) !== null,
      onSelect: () => void choose(item.key),
      action: builtIn ? undefined : (
        <DeleteModelButton onDelete={() => onDelete(item.key)} />
      ),
    };
  };
  const providerEndpoint = endpoint.trim() || preset?.endpoint || "";
  const providerModel = resolvedSpeechModel(provider, model);
  const providerCard: ModelChoice = {
    id: "speech:provider",
    name:
      configReady && preset
        ? preset.label
        : t({
            id: "settings.models.provider.title",
            message: "Server or cloud",
          }),
    facts:
      configReady && preset
        ? join([providerModel, hostOf(providerEndpoint)])
        : t({ id: "settings.models.status.not_set_up", message: "Not set up" }),
    dimmed: !configReady,
    onSelect: configReady ? () => setEnabled(true) : () => setSheetOpen(true),
    action: (
      <ProviderSheetButton
        configured={configReady}
        onClick={() => setSheetOpen(true)}
      />
    ),
  };
  const cards = [...installed.map(modelCard), providerCard];
  const inUseId = cloud ? providerCard.id : `speech:${localInUse?.key}`;

  return {
    models: installed.map(modelCard),
    provider: providerCard,
    inUse: cards.find((card) => card.id === inUseId) ?? null,
    automatic: {
      enabled: automatic,
      onChange: (on: boolean) =>
        on
          ? void pickAutomatic()
          : void setLocalModelAuto(false).catch((err) =>
              showErrorToast(String(err)),
            ),
    },
    note:
      loadingModel && loadingModel === localInUse?.key && !cloud ? (
        <span className="ui-color-local">
          {t({
            id: "settings.models.installed.loading",
            message: "Getting ready…",
          })}
        </span>
      ) : automatic && modelLabel && download?.status === "downloading" ? (
        t({
          id: "settings.models.automatic.downloading",
          message: `Downloading ${modelLabel} ${percent}%`,
        })
      ) : null,
    sheet: (
      <AnimatePresence>
        {sheetOpen && (
          <ProviderSheet
            title={t({
              id: "settings.models.provider.speech_title",
              message: "Speech provider",
            })}
            choices={choices}
            initial={{
              provider: configReady ? provider : null,
              endpoint: configReady ? endpoint : "",
              apiKey,
              model: configReady ? model : "auto",
            }}
            automaticModel={(choice) =>
              t({
                id: "settings.speech_model.model.automatic_default",
                message: `Automatic (${choice.defaultModel})`,
              })
            }
            isValid={(draft) =>
              draft.provider !== null &&
              isRemoteSpeechConfigured({
                enabled: true,
                provider: draft.provider as RemoteSpeechProvider,
                endpoint: draft.endpoint,
                model: draft.model,
                apiKey: draft.apiKey,
              })
            }
            fetchModels={(nextEndpoint, nextApiKey) =>
              fetchSpeechModels({
                endpoint: nextEndpoint,
                apiKey: nextApiKey,
              })
            }
            onCancel={() => setSheetOpen(false)}
            onDone={done}
          />
        )}
      </AnimatePresence>
    ),
  };
};

export default useSpeechModels;
