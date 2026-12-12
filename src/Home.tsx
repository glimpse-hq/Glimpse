import { useLingui } from "@lingui/react/macro";
import {
  lazy,
  Suspense,
  useState,
  useEffect,
  useRef,
  useCallback,
} from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  CaretLeft as ChevronLeft,
  House as HomeIcon,
  BookBookmark as Book,
  CardsThree as Brain,
  Info,
  Question as HelpCircle,
  Bug,
  Check,
  Copy,
  X,
  ArrowCircleUp as ArrowUpCircle,
  Books as Library,
  Record as RecordIcon,
  Lightning,
} from "@phosphor-icons/react";
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import WindowControls from "./shared/ui/WindowControls";
import SidebarItem from "./shared/ui/SidebarItem";
import SidebarTip from "./shared/ui/SidebarTip";
import { GlimpseLogo } from "./shared/ui/GlimpseLogo";
import SettingsNavToggle from "./features/settings/components/SettingsNavToggle";
import {
  SETTINGS_PANE_GROUPS,
  type SettingsPane,
} from "./features/settings/settingsPanes";
import { i18n } from "./i18n";
import { detectAppPlatform } from "./platform/service";
import { useClickOutside } from "./shared/hooks/useClickOutside";
import { useMenuKeyboard } from "./shared/hooks/useMenuKeyboard";
import { useCopyToClipboard } from "./shared/hooks/useCopyToClipboard";
import { useTauriEvent } from "./shared/hooks/useTauriEvent";
import HomePractice from "./features/onboarding/HomePractice";
import HomeTodayHeader from "./features/transcriptions/components/HomeTodayHeader";
import TranscriptionList from "./features/transcriptions/components/TranscriptionList";
import {
  transcriptionKeys,
  useTodayDictationStats,
} from "./features/transcriptions/queries";
import { EMPTY_TODAY_DICTATION_STATS } from "./features/transcriptions/todayStats";
import { useTimeOfDayPeriodTick } from "./features/transcriptions/homeGreeting";
import DictionaryView from "./features/dictionary/components/DictionaryView";
import PersonalizationView from "./features/personalization/components/PersonalizationView";
import LibraryView from "./features/library/components/LibraryView";
import RecordingView from "./features/recording/components/RecordingView";
import ActionsView from "./features/actions/components/ActionsView";
import { actionFiles, addActionFiles } from "./features/actions/api";
import LocalApiSidebarStatus from "./features/settings/components/LocalApiSidebarStatus";
import NewsMenu from "./features/news/components/NewsMenu";
import AskPrompt from "./features/asks/components/AskPrompt";
import AnnouncementScreen from "./features/news/components/AnnouncementScreen";
import { newsKeys, useAnnouncement } from "./features/news/queries";
import {
  SUPPORTED_EXTENSIONS,
  getFileExtension,
} from "./features/library/components/library-utils";
import { showErrorToast } from "./shared/lib/errorToast";
import AccountPill from "./features/license/components/AccountPill";
import { getLocalApiStatus } from "./features/settings/models-api";
import type { LocalApiStatus } from "./types";
import {
  licenseKeys,
  useDictationStats,
  useLicenseGate,
  useLicenseState,
  useTrialEndedScreen,
} from "./features/license/queries";
import LockedFeature from "./features/license/components/LockedFeature";
import TrialEndedScreen from "./features/license/components/TrialEndedScreen";
import { useIsFetching, useQueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import type { PurchaseSource } from "./features/license/purchaseConfig";
import { useSettings } from "./features/settings/queries";
import { updateKeys, useUpdateStatus } from "./features/updates/queries";
import { isRemoteSpeechInUse } from "./shared/lib/speechProviders";
import { isCloudLlmInUse, isLlmInUse } from "./shared/lib/llmProviders";
import { GITHUB_URL, SUPPORT_EMAIL } from "./shared/lib/links";

const importSettingsScreen = () =>
  import("./features/settings/components/SettingsScreen");
const SettingsScreen = lazy(importSettingsScreen);
const FAQModal = lazy(() => import("./shared/ui/FAQModal"));

type ActiveView =
  "home" | "dictionary" | "brain" | "library" | "record" | "actions";
type GatedView = Exclude<ActiveView, "home" | "dictionary">;

let cachedLocalApiStatus: LocalApiStatus | null = null;

const isMac = detectAppPlatform() === "macos";
const isWindows = detectAppPlatform() === "windows";

const SUPPORT_GITHUB_URL = `${GITHUB_URL}/issues/new/choose`;

const FIRST_SCREEN_QUERY_ROOTS: readonly string[] = [
  licenseKeys.state()[0],
  transcriptionKeys.all[0],
  updateKeys.status()[0],
];

const gatedFeatureName = (view: GatedView) =>
  view === "brain" ? "personalization" : view;

type HomeProps = {
  onReady: () => void;
};

const Home = ({ onReady }: HomeProps) => {
  const { t } = useLingui();
  const queryClient = useQueryClient();
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  // The nav animates when it swaps, not when the window first opens.
  const [navSwapped, setNavSwapped] = useState(false);
  if (isSettingsOpen && !navSwapped) setNavSwapped(true);
  const [settingsMounted, setSettingsMounted] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsPane>("account");
  const [accountSource, setAccountSource] =
    useState<PurchaseSource>("settings_account");
  const [focusLicenseKey, setFocusLicenseKey] = useState(false);
  const handleLicenseKeyFocused = useCallback(
    () => setFocusLicenseKey(false),
    [],
  );
  const [sidebarCollapsedPref, setSidebarCollapsedPref] = useState(true);
  // Settings always shows its sections by name; leaving it puts the sidebar
  // back the way the user had it.
  const isSidebarCollapsed = sidebarCollapsedPref && !isSettingsOpen;
  // Entering or leaving Settings sets the sidebar's width at once, so the
  // screen beside it is laid out at its final size and nothing in it moves.
  const [settingsOpenSeen, setSettingsOpenSeen] = useState(isSettingsOpen);
  const [sidebarWidthSnaps, setSidebarWidthSnaps] = useState(false);
  if (settingsOpenSeen !== isSettingsOpen) {
    setSettingsOpenSeen(isSettingsOpen);
    setSidebarWidthSnaps(true);
  }
  const [activeView, setActiveView] = useState<ActiveView>("home");
  useEffect(() => {
    void invoke("track_screen_viewed", { screen: activeView }).catch(() => {});
  }, [activeView]);
  const [openLibraryItemId, setOpenLibraryItemId] = useState<string | null>(
    null,
  );
  const licenseGateActive = useLicenseGate();
  const { data: licenseState, isFetched: licenseFetched } = useLicenseState();
  const activeLicense = licenseState?.status === "active";
  const [showSupportPopup, setShowSupportPopup] = useState(false);
  const {
    copied: supportEmailCopied,
    copy: copyEmail,
    reset: resetEmailCopied,
  } = useCopyToClipboard(1200);
  const [showFAQ, setShowFAQ] = useState(false);
  const [faqOpened, setFaqOpened] = useState(false);
  const supportMenuRef = useRef<HTMLDivElement>(null);
  const supportPopupRef = useRef<HTMLDivElement>(null);

  const [dragKind, setDragKind] = useState<"library" | "actions" | null>(null);
  const dragPathsRef = useRef<string[] | null>(null);
  const [localApiStatus, setLocalApiStatus] = useState<LocalApiStatus | null>(
    () => cachedLocalApiStatus,
  );
  const [pendingImportPaths, setPendingImportPaths] = useState<string[] | null>(
    null,
  );
  const licenseGateActiveRef = useRef(false);

  const { data: settings } = useSettings();
  const { data: updateStatus } = useUpdateStatus();

  const llmEnabled = settings?.llm_enabled ?? false;
  const remoteSpeechInUse = settings ? isRemoteSpeechInUse(settings) : false;
  const cloudLlmInUse = settings ? isCloudLlmInUse(settings) : false;
  const localLlmInUse = settings
    ? isLlmInUse(settings) && !cloudLlmInUse
    : false;
  const appVersion = window.__GLIMPSE_BOOT__?.version ?? "-";
  const updateAvailable = updateStatus?.available ?? false;

  useEffect(() => {
    if (isSettingsOpen) setSettingsMounted(true);
  }, [isSettingsOpen]);

  useEffect(() => {
    const warm = () => {
      void importSettingsScreen().then(() => setSettingsMounted(true));
    };
    const idle = window.requestIdleCallback?.(warm);
    if (idle === undefined) {
      const timer = window.setTimeout(warm, 1500);
      return () => window.clearTimeout(timer);
    }
    return () => window.cancelIdleCallback?.(idle);
  }, []);

  const closeSettings = useCallback(() => {
    setIsSettingsOpen(false);
    setSettingsTab("account");
    setAccountSource("settings_account");
    setFocusLicenseKey(false);
  }, []);

  // While any sidebar tip is showing (or was within the last moment), the
  // next item's tip appears with no delay so sweeping down the rail feels instant.
  const [tipsWarm, setTipsWarm] = useState(false);
  const tipsWarmTimer = useRef<number | null>(null);
  const handleSidebarPointerOver = useCallback((event: React.PointerEvent) => {
    if (!(event.target as Element).closest(".group")) return;
    if (tipsWarmTimer.current !== null) {
      window.clearTimeout(tipsWarmTimer.current);
      tipsWarmTimer.current = null;
    }
    setTipsWarm(true);
  }, []);
  const handleSidebarPointerOut = useCallback((event: React.PointerEvent) => {
    const from = (event.target as Element).closest(".group");
    if (!from) return;
    const to = event.relatedTarget as Element | null;
    if (to && from.contains(to)) return;
    tipsWarmTimer.current = window.setTimeout(() => {
      setTipsWarm(false);
      tipsWarmTimer.current = null;
    }, 350);
  }, []);

  const toggleSidebarCollapsed = useCallback(() => {
    setSidebarWidthSnaps(false);
    setSidebarCollapsedPref((collapsed) => !collapsed);
  }, []);

  useEffect(() => {
    if (showFAQ) setFaqOpened(true);
  }, [showFAQ]);

  const paywallShownRef = useRef(false);
  useEffect(() => {
    if (licenseState && !licenseGateActive && !paywallShownRef.current) {
      paywallShownRef.current = true;
      void invoke("track_paywall_shown", { source: "sidebar_lock" }).catch(
        () => {},
      );
    }
  }, [licenseGateActive, licenseState]);

  const openAccountSettings = useCallback(
    (source: PurchaseSource = "settings_account") => {
      setAccountSource(source);
      setSettingsTab("account");
      setIsSettingsOpen(true);
    },
    [],
  );

  useEffect(() => {
    licenseGateActiveRef.current = licenseGateActive;
    if (!licenseGateActive) {
      setDragKind(null);
      setPendingImportPaths(null);
    }
  }, [licenseGateActive]);

  // A locked view opens on its locked screen, which offers it in place.
  const openGatedView = useCallback((view: GatedView) => {
    setIsSettingsOpen(false);
    setActiveView(view);
    if (licenseGateActiveRef.current) return;
    void invoke("track_paywall_clicked", { source: "sidebar_lock" }).catch(
      () => {},
    );
    void invoke("track_gate_blocked", {
      feature: gatedFeatureName(view),
    }).catch(() => {});
  }, []);

  const wideLights = isMac && (window.__GLIMPSE_BOOT__?.osMajor ?? 26) >= 26;
  const collapsedWidth = wideLights ? 78 : 68;
  const sidebarIconPl = wideLights ? 21 : isWindows ? 16 : 17;
  const sidebarWidth = isSidebarCollapsed ? collapsedWidth : 200;

  const updateLocalApiStatus = useCallback((status: LocalApiStatus) => {
    cachedLocalApiStatus = status;
    setLocalApiStatus(status);
  }, []);

  const openLocalApiSettings = useCallback(() => {
    setSettingsTab("api");
    setIsSettingsOpen(true);
  }, []);

  useEffect(() => {
    let cancelled = false;
    getLocalApiStatus()
      .then((status) => {
        if (!cancelled) updateLocalApiStatus(status);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [updateLocalApiStatus]);

  useTauriEvent<LocalApiStatus>("local-api:status", updateLocalApiStatus);

  // The backend holds navigation until every listener is registered.
  useEffect(() => {
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];
    const openView = (
      view: "dictionary" | "brain" | "library" | "record" | "actions",
    ) => {
      if (view === "dictionary") {
        setIsSettingsOpen(false);
        setActiveView(view);
      } else {
        openGatedView(view);
      }
    };
    const handlers: [string, () => void][] = [
      [
        "navigate:about",
        () => {
          setSettingsTab("about");
          setIsSettingsOpen(true);
          emit("updater:check").catch(() => {});
        },
      ],
      [
        "navigate:history",
        () => {
          setIsSettingsOpen(false);
          setAccountSource("settings_account");
          setActiveView("home");
          dragPathsRef.current = null;
          setDragKind(null);
          setPendingImportPaths(null);
        },
      ],
      [
        "navigate:models",
        () => {
          setSettingsTab("models");
          setIsSettingsOpen(true);
        },
      ],
      [
        "navigate:account",
        () => {
          setAccountSource("trial_toast");
          setSettingsTab("account");
          setIsSettingsOpen(true);
        },
      ],
      ...(["general", "app", "api"] as const).map(
        (pane): [string, () => void] => [
          `navigate:${pane}`,
          () => {
            setSettingsTab(pane);
            setIsSettingsOpen(true);
          },
        ],
      ),
      ["navigate:dictionary", () => openView("dictionary")],
      ["navigate:personalization", () => openView("brain")],
      ["navigate:library", () => openView("library")],
      ["navigate:record", () => openView("record")],
      ["navigate:actions", () => openView("actions")],
      [
        "navigate:announcement",
        () =>
          void queryClient.invalidateQueries({
            queryKey: newsKeys.announcement(),
          }),
      ],
      [
        "license:checkout-returned",
        () => {
          // QuerySyncBridge refetches the license state.
          setAccountSource("checkout_return");
          setSettingsTab("account");
          setIsSettingsOpen(true);
        },
      ],
    ];

    Promise.all(
      handlers.map(([event, handler]) =>
        listen(event, handler).then((fn) => {
          if (cancelled) fn();
          else unlisteners.push(fn);
        }),
      ),
    )
      .then(() => {
        if (!cancelled) {
          emit("settings:renderer_ready").catch(() => {});
        }
      })
      .catch((err) => {
        console.error("Failed to register settings navigation listeners:", err);
      });

    return () => {
      cancelled = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [openGatedView, queryClient]);

  const endDrag = () => {
    dragPathsRef.current = null;
    setDragKind(null);
  };
  const isMedia = (path: string) =>
    SUPPORTED_EXTENSIONS.includes(getFileExtension(path));
  useTauriEvent<{ paths?: string[] }>("tauri://drag-enter", (payload) => {
    const paths = payload?.paths;
    if (!licenseGateActiveRef.current || !paths?.length) return;
    if (paths.some(isMedia)) {
      setDragKind("library");
      return;
    }
    dragPathsRef.current = paths;
    actionFiles(paths)
      .catch(() => [])
      .then((actions) => {
        if (dragPathsRef.current !== paths) return;
        setDragKind(actions.length === paths.length ? "actions" : "library");
      });
  });
  useTauriEvent("tauri://drag-leave", endDrag);
  useTauriEvent<{ paths?: string[] }>("tauri://drag-drop", async (payload) => {
    endDrag();
    if (!payload?.paths?.length) return;
    if (!licenseGateActiveRef.current) {
      openGatedView("library");
      return;
    }
    const paths = Array.from(new Set(payload.paths));
    const media = paths.filter(isMedia);
    const others = paths.filter((path) => !isMedia(path));
    let rest: string[] = [];
    if (others.length) {
      try {
        rest = await addActionFiles(others);
      } catch (err) {
        showErrorToast(String(err));
      }
    }
    const imports = [...media, ...rest];
    setIsSettingsOpen(false);
    if (imports.length) {
      setPendingImportPaths(imports);
      setActiveView("library");
    } else {
      setActiveView("actions");
    }
  });
  useTauriEvent<string[]>(
    "library:open_import",
    (paths) => {
      if (!licenseGateActiveRef.current) return;
      if (paths?.length) {
        setPendingImportPaths(Array.from(new Set(paths)));
        setActiveView("library");
        setIsSettingsOpen(false);
      }
    },
    { onListening: () => emit("library:renderer_ready").catch(() => {}) },
  );

  useClickOutside(
    supportMenuRef,
    () => setShowSupportPopup(false),
    showSupportPopup,
  );
  useMenuKeyboard(supportPopupRef, showSupportPopup, () =>
    setShowSupportPopup(false),
  );

  const copySupportEmail = () => copyEmail(SUPPORT_EMAIL);

  useEffect(() => {
    const handleCopy = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      if (!((event.metaKey || event.ctrlKey) && key === "c")) return;

      const active = document.activeElement as HTMLElement | null;
      if (
        active &&
        (active.tagName === "INPUT" ||
          active.tagName === "TEXTAREA" ||
          active.isContentEditable)
      ) {
        return;
      }

      const selection = window.getSelection();
      const text = selection?.toString() ?? "";
      if (!text.trim()) return;

      event.preventDefault();
      navigator.clipboard.writeText(text).catch((err) => {
        console.error("Failed to copy selection:", err);
      });
    };

    document.addEventListener("keydown", handleCopy);
    return () => document.removeEventListener("keydown", handleCopy);
  }, []);

  const showCleanupButtons = llmEnabled && licenseGateActive;
  const lockedHint = t({
    id: "home.sidebar.locked_hint.v4",
    message: "Comes with a Glimpse license.",
  });

  const homeViewActive = activeView === "home" && !isSettingsOpen;
  // While the license loads, gated views stay as they are rather than flash locked.
  const lockedFeature =
    licenseState && !licenseState.licenseGateActive && activeView !== "home"
      ? activeView === "dictionary"
        ? null
        : gatedFeatureName(activeView)
      : null;
  const { data: trialEndedScreen } = useTrialEndedScreen(
    Boolean(licenseState && !licenseState.licenseGateActive),
  );
  const { data: announcement } = useAnnouncement(licenseFetched);
  const returnIcon = {
    home: HomeIcon,
    dictionary: Book,
    brain: Brain,
    library: Library,
    record: RecordIcon,
    actions: Lightning,
  }[activeView];
  useTimeOfDayPeriodTick(homeViewActive);
  const {
    data: todayStats = EMPTY_TODAY_DICTATION_STATS,
    isFetched: todayStatsFetched,
  } = useTodayDictationStats(homeViewActive);
  const { data: lifetime } = useDictationStats(
    homeViewActive && todayStats.count === 0,
  );
  const needsPractice =
    todayStats.count === 0 && lifetime?.totalDictations === 0;
  // News is remote and can fill in later; the rest is local and quick.
  const firstScreenFetching =
    useIsFetching({
      predicate: (query) =>
        FIRST_SCREEN_QUERY_ROOTS.includes(String(query.queryKey[0])),
    }) > 0;
  // Today's stats only load on Home; a cold open can land on another view.
  const firstScreenReady =
    licenseFetched &&
    (todayStatsFetched || !homeViewActive) &&
    !firstScreenFetching;

  useEffect(() => {
    if (firstScreenReady) onReady();
  }, [firstScreenReady, onReady]);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-transparent font-sans ui-color-on-solid select-none">
      <WindowControls />
      <aside
        data-app-sidebar
        data-tips-warm={tipsWarm ? "" : undefined}
        onPointerOver={handleSidebarPointerOver}
        onPointerOut={handleSidebarPointerOut}
        style={
          {
            width: sidebarWidth,
            "--sidebar-icon-pl": `${sidebarIconPl}px`,
          } as React.CSSProperties
        }
        className={`relative z-30 flex flex-col border-r bg-[var(--color-bg-primary)]/85 backdrop-blur-2xl shrink-0 ${
          sidebarWidthSnaps
            ? ""
            : "transition-[width] duration-200 ease-out will-change-[width]"
        } ${isSettingsOpen ? "border-transparent" : "border-border-primary"}`}
      >
        <div data-tauri-drag-region className="h-8 w-full shrink-0" />

        <div className="px-2 pb-6 pt-1">
          <div
            className={`flex items-center h-6 pl-[var(--sidebar-icon-pl,17px)] pr-3 ${isSidebarCollapsed ? "gap-0" : "gap-3"}`}
          >
            <div className="flex w-[20px] shrink-0 items-center justify-center">
              <GlimpseLogo
                size="sm"
                lit={{
                  cloud: remoteSpeechInUse || cloudLlmInUse,
                  local: !remoteSpeechInUse || localLlmInUse,
                }}
              />
            </div>
            <span
              style={{
                width: isSidebarCollapsed ? 0 : "auto",
                opacity: isSidebarCollapsed ? 0 : 1,
              }}
              className="font-satoshi ui-text-nav-brand ui-color-primary whitespace-nowrap overflow-hidden transition-[width,opacity] duration-200 ease-out"
            >
              Glimpse
            </span>
          </div>
        </div>

        <nav className="flex-1 flex flex-col px-2">
          <div
            key={isSettingsOpen ? "settings-nav" : "app-nav"}
            className={`${navSwapped ? "nav-swap " : ""}space-y-1`}
          >
            {isSettingsOpen ? (
              SETTINGS_PANE_GROUPS.map((group, groupIndex) => {
                const panes = group.panes;
                if (panes.length === 0) return null;
                return (
                  <div key={groupIndex} className="space-y-1">
                    {groupIndex > 0 && (
                      <div className="flex h-5 items-center pr-3 pl-[var(--sidebar-icon-pl,17px)]">
                        {isSidebarCollapsed || !group.caption ? (
                          <div className="flex w-[20px] shrink-0 justify-center">
                            <div className="h-px w-3.5 bg-[var(--border-strong)]" />
                          </div>
                        ) : (
                          <span className="ui-text-uppercase-meta ui-color-disabled font-semibold whitespace-nowrap">
                            {i18n._(group.caption)}
                          </span>
                        )}
                      </div>
                    )}
                    {panes.map((paneDef) => {
                      const locked =
                        paneDef.licensed === true && !licenseGateActive;
                      return (
                        <SidebarItem
                          key={paneDef.id}
                          icon={paneDef.icon}
                          label={i18n._(paneDef.label)}
                          active={settingsTab === paneDef.id}
                          collapsed={isSidebarCollapsed}
                          locked={locked}
                          lockedHint={lockedHint}
                          onClick={() => {
                            if (locked) {
                              void invoke("track_paywall_clicked", {
                                source: "settings_lock",
                              }).catch(() => {});
                              void invoke("track_gate_blocked", {
                                feature: paneDef.id,
                              }).catch(() => {});
                            }
                            setSettingsTab(paneDef.id);
                          }}
                        />
                      );
                    })}
                  </div>
                );
              })
            ) : (
              <>
                <SidebarItem
                  icon={HomeIcon}
                  label={t({
                    id: "home.sidebar.home",
                    message: "Home",
                  })}
                  active={activeView === "home"}
                  collapsed={isSidebarCollapsed}
                  onClick={() => setActiveView("home")}
                />
                <SidebarItem
                  icon={Book}
                  label={t({
                    id: "home.sidebar.dictionary",
                    message: "Dictionary",
                  })}
                  active={activeView === "dictionary"}
                  collapsed={isSidebarCollapsed}
                  onClick={() => setActiveView("dictionary")}
                />
                <SidebarItem
                  icon={Brain}
                  label={t({
                    id: "home.sidebar.personalization",
                    message: "Personalization",
                  })}
                  active={activeView === "brain"}
                  collapsed={isSidebarCollapsed}
                  locked={!licenseGateActive}
                  lockedHint={lockedHint}
                  onClick={() => openGatedView("brain")}
                />
                <div className="flex h-5 items-center pr-3 pl-[var(--sidebar-icon-pl,17px)]">
                  <div className="flex w-[20px] shrink-0 justify-center">
                    <div className="h-px w-3.5 bg-[var(--border-strong)]" />
                  </div>
                </div>
                <SidebarItem
                  icon={Library}
                  label={t({
                    id: "home.sidebar.library",
                    message: "Library",
                  })}
                  active={activeView === "library"}
                  collapsed={isSidebarCollapsed}
                  locked={!licenseGateActive}
                  lockedHint={lockedHint}
                  onClick={() => openGatedView("library")}
                />
                <SidebarItem
                  icon={RecordIcon}
                  label={t({
                    id: "home.sidebar.record",
                    message: "Record",
                  })}
                  active={activeView === "record"}
                  collapsed={isSidebarCollapsed}
                  locked={!licenseGateActive}
                  lockedHint={lockedHint}
                  onClick={() => openGatedView("record")}
                />
                <div className="flex h-5 items-center pr-3 pl-[var(--sidebar-icon-pl,17px)]">
                  <div className="flex w-[20px] shrink-0 justify-center">
                    <div className="h-px w-3.5 bg-[var(--border-strong)]" />
                  </div>
                </div>
                <SidebarItem
                  icon={Lightning}
                  label={t({
                    id: "home.sidebar.actions",
                    message: "Actions",
                  })}
                  active={activeView === "actions"}
                  collapsed={isSidebarCollapsed}
                  locked={!licenseGateActive}
                  lockedHint={lockedHint}
                  onClick={() => openGatedView("actions")}
                />
              </>
            )}
          </div>
          <div className="flex-1" />
        </nav>

        <div className="shrink-0">
          {localApiStatus?.running ? (
            <div className="px-2 pb-1.5">
              <LocalApiSidebarStatus
                collapsed={isSidebarCollapsed}
                status={localApiStatus}
                onOpenSettings={openLocalApiSettings}
              />
            </div>
          ) : null}

          <div className="mx-3 h-px bg-border-primary" />
          <div className="space-y-1 p-2">
            <AnimatePresence initial={false}>
              {!isSettingsOpen && (
                <motion.div
                  key="collapse"
                  initial={{ height: 0, opacity: 0, overflow: "hidden" }}
                  animate={{
                    height: "auto",
                    opacity: 1,
                    // The button's tip sits outside it.
                    transitionEnd: { overflow: "visible" },
                  }}
                  exit={{ height: 0, opacity: 0, overflow: "hidden" }}
                  transition={{ duration: 0.2, ease: [0.16, 1, 0.3, 1] }}
                >
                  <button
                    onClick={toggleSidebarCollapsed}
                    className={`ui-nav-item group relative h-9 pl-[var(--sidebar-icon-pl,17px)] pr-3 mb-[2px] ${
                      isSidebarCollapsed ? "gap-0" : "gap-3"
                    }`}
                    aria-label={
                      isSidebarCollapsed
                        ? t({
                            id: "home.sidebar.expand",
                            message: "Expand sidebar",
                          })
                        : t({
                            id: "home.sidebar.collapse",
                            message: "Collapse sidebar",
                          })
                    }
                  >
                    <div className="flex w-[20px] shrink-0 items-center justify-center">
                      <motion.div
                        animate={{ rotate: isSidebarCollapsed ? 180 : 0 }}
                        transition={{ type: "tween", duration: 0.2 }}
                      >
                        <ChevronLeft size={18} aria-hidden="true" />
                      </motion.div>
                    </div>
                    <span
                      style={{
                        width: isSidebarCollapsed ? 0 : "auto",
                        opacity: isSidebarCollapsed ? 0 : 1,
                      }}
                      className="ui-text-nav-item whitespace-nowrap overflow-hidden transition-[width,opacity] duration-200 ease-out"
                    >
                      {t({
                        id: "home.sidebar.collapse_label",
                        message: "Collapse",
                      })}
                    </span>
                    <SidebarTip
                      label={t({
                        id: "home.sidebar.expand",
                        message: "Expand sidebar",
                      })}
                      show={isSidebarCollapsed}
                    />
                  </button>
                </motion.div>
              )}
            </AnimatePresence>

            <div className="relative" ref={supportMenuRef}>
              <button
                onClick={() => {
                  if (!showSupportPopup) resetEmailCopied();
                  setShowSupportPopup(!showSupportPopup);
                }}
                data-active={showSupportPopup ? "true" : "false"}
                className={`ui-nav-item group relative h-9 pl-[var(--sidebar-icon-pl,17px)] pr-3 mb-[2px] ${
                  isSidebarCollapsed ? "gap-0" : "gap-3"
                }`}
                aria-expanded={showSupportPopup}
                aria-haspopup="dialog"
                aria-label={t({
                  id: "home.support.menu_aria",
                  message: "Support menu",
                })}
              >
                <div className="flex items-center justify-center w-[20px] shrink-0 group-hover:text-content-secondary">
                  <Info size={20} weight="regular" aria-hidden="true" />
                </div>
                <span
                  style={{
                    width: isSidebarCollapsed ? 0 : "auto",
                    opacity: isSidebarCollapsed ? 0 : 1,
                  }}
                  className="ui-text-nav-item whitespace-nowrap overflow-hidden transition-[width,opacity] duration-200 ease-out"
                >
                  {t({
                    id: "home.support.label",
                    message: "Support",
                  })}
                </span>
                <SidebarTip
                  label={t({ id: "home.support.label", message: "Support" })}
                  show={isSidebarCollapsed && !showSupportPopup}
                />
              </button>

              <AnimatePresence>
                {showSupportPopup && (
                  <motion.div
                    ref={supportPopupRef}
                    role="dialog"
                    aria-labelledby="home-support-title"
                    initial={{ opacity: 0, y: 8, scale: 0.95 }}
                    animate={{ opacity: 1, y: 0, scale: 1 }}
                    exit={{ opacity: 0, y: 8, scale: 0.95 }}
                    transition={{ duration: 0.15, ease: "easeOut" }}
                    className="ui-surface-menu absolute bottom-full left-2 mb-2 w-56 z-[60]"
                  >
                    <div className="px-3 pt-3 pb-1">
                      <div className="flex items-center justify-between">
                        <span
                          id="home-support-title"
                          className="ui-text-body-sm-strong ui-color-primary"
                        >
                          {t({
                            id: "home.support.title",
                            message: "Get Support",
                          })}
                        </span>
                        <button
                          type="button"
                          onClick={() => setShowSupportPopup(false)}
                          aria-label={t({
                            id: "home.support.close_aria",
                            message: "Close support",
                          })}
                          className="p-1 rounded-md hover:bg-surface-elevated text-content-muted hover:text-content-secondary transition-colors"
                        >
                          <X size={14} aria-hidden="true" />
                        </button>
                      </div>
                    </div>
                    <div className="px-2 pb-2 space-y-1">
                      <button
                        onClick={() => {
                          setShowSupportPopup(false);
                          setShowFAQ(true);
                        }}
                        className="flex items-center gap-3 px-3 py-2 rounded-lg hover:bg-surface-elevated transition-colors group w-full text-left"
                      >
                        <HelpCircle
                          size={16}
                          style={{ color: "var(--color-support-help)" }}
                          aria-hidden="true"
                        />
                        <div>
                          <div className="ui-text-body-sm-strong ui-color-primary">
                            {t({
                              id: "home.support.faq.title",
                              message: "FAQ",
                            })}
                          </div>
                          <div className="ui-text-meta ui-color-muted">
                            {t({
                              id: "home.support.faq.subtitle",
                              message: "Common questions",
                            })}
                          </div>
                        </div>
                      </button>
                      <div className="flex items-center gap-3 px-3 py-2 rounded-lg hover:bg-surface-elevated transition-colors w-full">
                        <Bug
                          size={16}
                          className="ui-color-secondary shrink-0"
                          aria-hidden="true"
                        />
                        <div className="min-w-0">
                          <div className="ui-text-body-sm-strong ui-color-primary">
                            {t({
                              id: "home.support.feedback.title",
                              message: "Feedback",
                            })}
                          </div>
                          <div className="ui-text-meta ui-color-muted flex items-center flex-nowrap gap-x-1.5">
                            <a
                              href={SUPPORT_GITHUB_URL}
                              target="_blank"
                              rel="noopener noreferrer"
                              onClick={() => setShowSupportPopup(false)}
                              className="inline-flex items-center gap-0.5 underline underline-offset-2 decoration-border-hover hover:text-content-secondary transition-colors"
                            >
                              <Bug size={10} aria-hidden="true" />
                              {t({
                                id: "home.support.feedback.github.v2",
                                message: "GitHub issue",
                              })}
                            </a>
                            <span aria-hidden="true">·</span>
                            <button
                              type="button"
                              onClick={() => {
                                void copySupportEmail();
                              }}
                              className="inline-flex items-center gap-0.5 underline underline-offset-2 decoration-border-hover hover:text-content-secondary transition-colors"
                            >
                              {supportEmailCopied ? (
                                <Check size={10} aria-hidden="true" />
                              ) : (
                                <Copy size={10} aria-hidden="true" />
                              )}
                              {supportEmailCopied
                                ? t({
                                    id: "home.support.feedback.email_copied.v2",
                                    message: "Copied",
                                  })
                                : t({
                                    id: "home.support.feedback.email",
                                    message: "Email",
                                  })}
                            </button>
                          </div>
                        </div>
                      </div>
                      <button
                        onClick={() => {
                          setShowSupportPopup(false);
                          setSettingsTab("about");
                          setIsSettingsOpen(true);
                        }}
                        className="flex items-center gap-3 px-3 py-2 rounded-lg hover:bg-surface-elevated transition-colors group w-full text-left"
                      >
                        <Info
                          size={16}
                          style={{ color: "var(--color-support-info)" }}
                          aria-hidden="true"
                        />
                        <div>
                          <div className="ui-text-body-sm-strong ui-color-primary">
                            {t({
                              id: "home.support.about.title",
                              message: "About",
                            })}
                          </div>
                          <div className="ui-text-meta ui-color-muted">
                            v{appVersion}
                          </div>
                        </div>
                      </button>
                    </div>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>

            {updateAvailable && (
              <button
                onClick={() => {
                  setSettingsTab("about");
                  setIsSettingsOpen(true);
                }}
                className={`ui-nav-item group h-9 pl-[var(--sidebar-icon-pl,17px)] pr-3 mb-[2px] ${isSidebarCollapsed ? "gap-0" : "gap-3"}`}
                style={{ color: "var(--color-accent)" }}
              >
                <div className="flex items-center justify-center w-[20px] shrink-0">
                  <ArrowUpCircle
                    size={20}
                    weight="regular"
                    aria-hidden="true"
                  />
                </div>
                <span
                  style={{
                    width: isSidebarCollapsed ? 0 : "auto",
                    opacity: isSidebarCollapsed ? 0 : 1,
                  }}
                  className="ui-text-nav-item whitespace-nowrap overflow-hidden transition-[width,opacity] duration-200 ease-out"
                >
                  {t({
                    id: "home.update_available",
                    message: "Update available",
                  })}
                </span>
              </button>
            )}

            <SettingsNavToggle
              open={isSettingsOpen}
              collapsed={isSidebarCollapsed}
              openLabel={t({
                id: "home.sidebar.settings",
                message: "Settings",
              })}
              returnIcon={returnIcon}
              closeLabel={t({
                id: "home.sidebar.back",
                message: "Back",
              })}
              onClick={() =>
                isSettingsOpen ? closeSettings() : setIsSettingsOpen(true)
              }
            />
          </div>
        </div>
      </aside>

      <main
        className={`flex flex-1 flex-col min-w-0 overflow-hidden relative will-change-contents ${
          isSettingsOpen
            ? "bg-[var(--color-bg-primary)]/85 backdrop-blur-2xl"
            : "bg-surface-tertiary"
        }`}
      >
        <div data-tauri-drag-region className="h-8 w-full shrink-0" />

        {homeViewActive && (
          <div className="absolute right-8 top-8 z-40 flex h-8 items-center overflow-visible rounded-full border border-border-primary bg-surface-surface shadow-[var(--shadow-sm)]">
            <NewsMenu />
            <div
              aria-hidden="true"
              className="h-4 w-px shrink-0 bg-border-primary"
            />
            <AccountPill
              onClick={() => {
                if (!activeLicense) {
                  void invoke("track_paywall_clicked", {
                    source: "home_pill",
                  }).catch(() => {});
                }
                openAccountSettings("home_pill");
              }}
            />
          </div>
        )}

        {settingsMounted && (
          <div className={`settings-layer ${isSettingsOpen ? "is-open" : ""}`}>
            <Suspense fallback={null}>
              <SettingsScreen
                active={isSettingsOpen}
                pane={settingsTab}
                onPaneChange={setSettingsTab}
                onClose={closeSettings}
                accountSource={accountSource}
                focusLicenseKey={focusLicenseKey}
                onLicenseKeyFocused={handleLicenseKeyFocused}
              />
            </Suspense>
          </div>
        )}

        <div
          className={`flex-1 flex flex-col px-8 min-h-0 ${
            isSettingsOpen ? "hidden" : activeView === "home" ? "pb-3" : "pb-6"
          }`}
        >
          <div
            className={`w-full max-w-column mx-auto flex-1 flex flex-col min-h-0 ${activeView === "home" ? "" : "hidden"}`}
          >
            <TranscriptionList
              renderHeader={(showingPractice) => (
                <HomeTodayHeader
                  transcriptionsFetched={todayStatsFetched && !showingPractice}
                  stats={todayStats}
                  active={homeViewActive}
                />
              )}
              emptyState={
                needsPractice && homeViewActive ? (
                  <HomePractice
                    key={settings?.local_model}
                    onOpenModels={() => {
                      setSettingsTab("models");
                      setIsSettingsOpen(true);
                    }}
                  />
                ) : null
              }
              showLlmButtons={showCleanupButtons}
              isActive={homeViewActive}
            />
          </div>

          <div
            className={`w-full max-w-column-wide mx-auto min-w-0 ${activeView === "dictionary" ? "" : "hidden"}`}
          >
            <DictionaryView isActive={activeView === "dictionary"} />
          </div>

          {lockedFeature && (
            <div className="flex min-h-0 flex-1 flex-col pt-8">
              <LockedFeature
                feature={lockedFeature}
                onEnterKey={() => {
                  setFocusLicenseKey(true);
                  openAccountSettings();
                }}
              />
            </div>
          )}

          <div
            className={`w-full max-w-column-wide mx-auto min-h-0 flex-1 ${activeView === "brain" && !lockedFeature ? "flex flex-col" : "hidden"}`}
          >
            <PersonalizationView
              isActive={activeView === "brain" && licenseGateActive}
            />
          </div>

          <div
            className={`w-full min-w-0 flex-1 min-h-0 ${activeView === "library" && !lockedFeature ? "" : "hidden"}`}
          >
            <LibraryView
              pendingImportPaths={pendingImportPaths}
              onSetImportPaths={setPendingImportPaths}
              openItemId={openLibraryItemId}
              onOpenItemHandled={() => setOpenLibraryItemId(null)}
              isActive={activeView === "library" && licenseGateActive}
            />
          </div>

          <div
            className={`w-full max-w-[400px] mx-auto pt-8 min-h-0 flex-1 ${activeView === "record" && !lockedFeature ? "flex flex-col" : "hidden"}`}
          >
            <RecordingView
              isActive={
                activeView === "record" && licenseGateActive && !isSettingsOpen
              }
              onOpenLibraryItem={(id) => {
                setOpenLibraryItemId(id);
                setActiveView("library");
              }}
            />
          </div>

          <div
            className={`w-full max-w-column-wide mx-auto min-h-0 flex-1 ${activeView === "actions" && !lockedFeature ? "flex flex-col" : "hidden"}`}
          >
            <ActionsView
              isActive={activeView === "actions" && licenseGateActive}
            />
          </div>
        </div>
      </main>

      <AnimatePresence>
        {dragKind && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.15 }}
            className="fixed inset-0 z-[70] flex items-center justify-center bg-black/60 backdrop-blur-xs"
          >
            <motion.div
              initial={{ scale: 0.96, y: 12 }}
              animate={{ scale: 1, y: 0 }}
              exit={{ scale: 0.96, y: 12 }}
              transition={{ duration: 0.2, ease: "easeOut" }}
              className="flex flex-col items-center justify-center rounded-2xl border border-border-secondary bg-surface-overlay px-8 py-6 shadow-2xl"
            >
              {dragKind === "actions" ? (
                <>
                  <div className="ui-text-section-label ui-color-muted">
                    {t({
                      id: "home.sidebar.actions",
                      message: "Actions",
                    })}
                  </div>
                  <div className="mt-2 ui-text-title font-medium ui-color-primary">
                    {t({
                      id: "home.drag_actions.title",
                      message: "Drop to add",
                    })}
                  </div>
                </>
              ) : (
                <>
                  <div className="ui-text-section-label ui-color-muted">
                    {t({
                      id: "home.drag_import.eyebrow",
                      message: "Library Import",
                    })}
                  </div>
                  <div className="mt-2 ui-text-title font-medium ui-color-primary">
                    {t({
                      id: "home.drag_import.title",
                      message: "Drop files to transcribe",
                    })}
                  </div>
                  <div className="mt-1 ui-text-body-sm ui-color-disabled">
                    {t({
                      id: "home.drag_import.subtitle",
                      message: "MP3, WAV, M4A, MP4, MOV, and more",
                    })}
                  </div>
                </>
              )}
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence>
        {trialEndedScreen && !licenseGateActive && (
          <TrialEndedScreen
            summary={trialEndedScreen}
            onEnterKey={() => {
              setFocusLicenseKey(true);
              openAccountSettings();
            }}
          />
        )}
      </AnimatePresence>

      <AskPrompt
        active={homeViewActive && !announcement && !trialEndedScreen}
      />

      <AnimatePresence>
        {announcement && !trialEndedScreen && (
          <AnnouncementScreen announcement={announcement} />
        )}
      </AnimatePresence>

      <Suspense fallback={null}>
        {faqOpened && (
          <FAQModal isOpen={showFAQ} onClose={() => setShowFAQ(false)} />
        )}
      </Suspense>
    </div>
  );
};

export default Home;
