import { useLingui } from "@lingui/react/macro";
import React, {
  useState,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
} from "react";
import { motion, AnimatePresence } from "framer-motion";
import { MagnifyingGlass as Search, X } from "@phosphor-icons/react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import {
  useTranscriptionList,
  useDeleteTranscription,
  useRetryTranscription,
  useRetryLlmCleanup,
  useUndoLlmCleanup,
} from "../queries";
import { useSpeechModels } from "../../settings/models-queries";
import TranscriptionItem from "./TranscriptionItem";
import DotMatrix from "../../../shared/ui/DotMatrix";
import { useDebouncedValue } from "../../../shared/hooks/useDebouncedValue";
import { useShiftHeld } from "../../../shared/hooks/useShiftHeld";
import { useClickOutside } from "../../../shared/hooks/useClickOutside";
import FilterMenu from "../../../shared/ui/FilterMenu";
import {
  parseTranscriptionSearch,
  withSortToken,
  withTimePreset,
  currentTimePreset,
  type TranscriptionSort,
  type TimePreset,
} from "../searchQuery";
import { areSameDay, formatDayLabel } from "../../../shared/lib/dayLabel";
import { isFindShortcut } from "../../../shared/lib/shortcuts";

interface TranscriptionListProps {
  renderHeader: (showingEmptyPanel: boolean) => React.ReactNode;
  emptyState?: React.ReactNode;
  showLlmButtons?: boolean;
  isActive?: boolean;
}

const VirtualListHeader = () => <div className="h-3" />;
const VirtualListFooter = () => <div className="h-3" />;
const virtuosoComponents = {
  Header: VirtualListHeader,
  Footer: VirtualListFooter,
};

const TranscriptionList: React.FC<TranscriptionListProps> = ({
  renderHeader,
  emptyState,
  showLlmButtons = false,
  isActive = true,
}) => {
  const { i18n, t } = useLingui();
  const [searchQuery, setSearchQuery] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const searchRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const refocusSearchButton = useRef(false);
  const debouncedSearchQuery = useDebouncedValue(searchQuery, 75);
  const shiftHeld = useShiftHeld(isActive);

  useClickOutside(
    searchRef,
    () => {
      if (!searchQuery.trim()) setSearchOpen(false);
    },
    searchOpen,
  );

  useEffect(() => {
    if (!searchOpen) return;
    const id = requestAnimationFrame(() => {
      searchInputRef.current?.focus();
    });
    return () => cancelAnimationFrame(id);
  }, [searchOpen]);

  useEffect(() => {
    if (!isActive) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (!isFindShortcut(event)) return;
      event.preventDefault();
      // Hidden views keep their dialogs mounted.
      const modals = document.querySelectorAll('[aria-modal="true"]');
      if ([...modals].some((modal) => modal.getClientRects().length)) return;
      refocusSearchButton.current = false;
      setSearchOpen(true);
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isActive]);

  const parsed = useMemo(
    () => parseTranscriptionSearch(searchQuery),
    [searchQuery],
  );
  const filter = useMemo(() => {
    const { text, after, before, sort } =
      parseTranscriptionSearch(debouncedSearchQuery);
    return {
      search: text || undefined,
      afterMs: after?.getTime(),
      beforeMs: before?.getTime(),
      sort,
    };
  }, [debouncedSearchQuery]);

  const {
    firstPage,
    isPlaceholder,
    filterKey,
    totalCount,
    recordAt,
    previousTimestampAt,
    requestRange,
    isLoading,
    isFetched,
  } = useTranscriptionList(filter, isActive);
  const { data: speechModels } = useSpeechModels(isActive && totalCount > 0);
  // mutateAsync is stable across renders, unlike the mutation objects.
  const { mutateAsync: deleteTranscription } = useDeleteTranscription();
  const {
    retry: { mutateAsync: retryTranscription },
    cancelRetry: { mutateAsync: cancelRetryTranscription },
    retryingIds,
  } = useRetryTranscription(isActive);
  const {
    retryLlm: { mutateAsync: retryLlmCleanup },
    cleaningIds,
  } = useRetryLlmCleanup();
  const { mutateAsync: undoLlmCleanup } = useUndoLlmCleanup();
  const retryingIdSet = useMemo(() => new Set(retryingIds), [retryingIds]);
  const cleaningIdSet = useMemo(() => new Set(cleaningIds), [cleaningIds]);
  const overflowByIdRef = useRef(new Map<string, boolean>());
  const rememberOverflow = useCallback((id: string, overflowing: boolean) => {
    overflowByIdRef.current.set(id, overflowing);
  }, []);

  const listRef = useRef<VirtuosoHandle>(null);
  useLayoutEffect(() => {
    listRef.current?.scrollTo({ top: 0 });
  }, [filterKey]);

  const previousHead = useRef<{ filterKey: string; timestamp: number } | null>(
    null,
  );
  const [freshIds, setFreshIds] = useState<ReadonlySet<string>>(
    () => new Set(),
  );

  useLayoutEffect(() => {
    if (!firstPage || isPlaceholder || filter.sort !== "recent") return;
    const previous = previousHead.current;
    const head = firstPage.items[0];
    previousHead.current = {
      filterKey,
      timestamp: head ? Date.parse(head.timestamp) : 0,
    };
    if (previous?.filterKey !== filterKey || !head) return;
    const fresh = new Set<string>();
    for (const record of firstPage.items) {
      if (Date.parse(record.timestamp) <= previous.timestamp) break;
      fresh.add(record.id);
    }
    if (fresh.size) setFreshIds(fresh);
  }, [firstPage, isPlaceholder, filterKey, filter.sort]);

  useEffect(() => {
    if (freshIds.size === 0) return;
    const timer = setTimeout(() => setFreshIds(new Set()), 600);
    return () => clearTimeout(timer);
  }, [freshIds]);

  const isTimeSorted = filter.sort === "recent" || filter.sort === "oldest";

  const formatGroupLabel = useCallback(
    (date: Date) => formatDayLabel(date, i18n),
    [i18n, i18n.locale],
  );

  const sortOptions: { value: TranscriptionSort; label: string }[] = [
    {
      value: "recent",
      label: t({
        id: "transcriptions.sort.recent",
        message: "Newest first",
      }),
    },
    {
      value: "oldest",
      label: t({
        id: "transcriptions.sort.oldest",
        message: "Oldest first",
      }),
    },
    {
      value: "longest",
      label: t({
        id: "transcriptions.sort.longest",
        message: "Longest",
      }),
    },
    {
      value: "shortest",
      label: t({
        id: "transcriptions.sort.shortest",
        message: "Shortest",
      }),
    },
  ];

  const timeOptions: { value: TimePreset; label: string }[] = [
    {
      value: "any",
      label: t({ id: "transcriptions.time.any", message: "Any time" }),
    },
    {
      value: "today",
      label: t({ id: "transcriptions.time.today", message: "Today" }),
    },
    {
      value: "7d",
      label: t({ id: "transcriptions.time.7d", message: "Past 7 days" }),
    },
  ];

  if (parsed.text) {
    sortOptions.unshift({
      value: "relevance",
      label: t({ id: "transcriptions.sort.relevance", message: "Best match" }),
    });
  }

  const activeTimePreset = currentTimePreset(parsed.after, parsed.before);

  const renderEntry = useCallback(
    (index: number) => {
      const record = recordAt(index);
      if (!record) {
        return <div className="h-[124px]" aria-hidden="true" />;
      }
      const timestamp = new Date(record.timestamp);
      const previousTimestamp = previousTimestampAt(index);
      const startsGroup =
        isTimeSorted &&
        (!previousTimestamp ||
          !areSameDay(timestamp, new Date(previousTimestamp)));

      return (
        <div
          className={
            freshIds.has(record.id)
              ? "transcription-entry transcription-entry-fade"
              : "transcription-entry"
          }
        >
          {startsGroup && (
            <div
              className={`flex items-center gap-3 pb-2 px-3 ${index === 0 ? "pt-1" : "pt-6"}`}
            >
              <span
                role="heading"
                aria-level={3}
                className="ui-text-body-sm-strong ui-color-secondary shrink-0"
              >
                {formatGroupLabel(timestamp)}
              </span>
              <div className="ui-divider-trailing flex-1" aria-hidden="true" />
            </div>
          )}
          <TranscriptionItem
            record={record}
            speechModels={speechModels}
            initialOverflowing={overflowByIdRef.current.get(record.id)}
            onOverflowChange={rememberOverflow}
            isRetrying={retryingIdSet.has(record.id)}
            isCleaning={cleaningIdSet.has(record.id)}
            onDelete={deleteTranscription}
            onRetry={retryTranscription}
            onCancelRetry={cancelRetryTranscription}
            onRetryLlm={retryLlmCleanup}
            onUndoLlm={undoLlmCleanup}
            showLlmButtons={showLlmButtons}
            shiftHeld={shiftHeld}
            showDate={!isTimeSorted}
          />
        </div>
      );
    },
    [
      speechModels,
      freshIds,
      formatGroupLabel,
      isTimeSorted,
      previousTimestampAt,
      recordAt,
      retryingIdSet,
      cleaningIdSet,
      rememberOverflow,
      deleteTranscription,
      retryTranscription,
      cancelRetryTranscription,
      retryLlmCleanup,
      undoLlmCleanup,
      showLlmButtons,
      shiftHeld,
    ],
  );

  const hasQuery = searchQuery.trim().length > 0;
  const resultSearchText = parsed.text.trim();
  const showInitialLoading = isLoading && !isFetched;
  const hasAnyResults = totalCount > 0;
  const showEmptyState = isFetched && totalCount === 0 && !hasQuery;
  const showNoResults = isFetched && !hasAnyResults && hasQuery;

  return (
    <div className="w-full flex-1 min-h-0 h-0 flex flex-col">
      {renderHeader(showEmptyState && !!emptyState)}
      <div className="mb-2 h-8 shrink-0 flex justify-end" ref={searchRef}>
        <AnimatePresence initial={false} mode="wait">
          {searchOpen ? (
            <motion.div
              key="search-input"
              initial={{ opacity: 0, width: 32 }}
              animate={{ opacity: 1, width: 272 }}
              exit={{ opacity: 0, width: 32 }}
              transition={{ duration: 0.2, ease: "easeOut" }}
              className="flex items-center gap-2 h-8 px-0.5 border-b border-border-secondary bg-transparent transition-colors focus-within:border-content-primary"
            >
              <Search
                size={12}
                className="text-content-disabled shrink-0"
                aria-hidden="true"
              />
              <input
                ref={searchInputRef}
                type="text"
                autoFocus
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    e.preventDefault();
                    setSearchQuery("");
                    setSearchOpen(false);
                    refocusSearchButton.current = true;
                  }
                }}
                placeholder={t({
                  id: "transcriptions.list.search.placeholder_short",
                  message: "Search",
                })}
                aria-label={t({
                  id: "transcriptions.list.search.aria",
                  message: "Search transcriptions",
                })}
                className="bg-transparent ui-text-body-sm ui-color-secondary placeholder-content-disabled outline-hidden flex-1 min-w-0"
              />
              {hasQuery && (
                <button
                  onClick={() => {
                    setSearchQuery("");
                    searchInputRef.current?.focus();
                  }}
                  aria-label={t({
                    id: "transcriptions.list.search.clear",
                    message: "Clear search",
                  })}
                  className="p-0.5 rounded text-content-disabled hover:text-content-muted transition-colors shrink-0"
                >
                  <X size={12} aria-hidden="true" />
                </button>
              )}
              <FilterMenu
                ariaLabel={t({
                  id: "transcriptions.list.filter.aria",
                  message: "Sort and filter transcriptions",
                })}
                active={
                  parsed.sort !== (parsed.text ? "relevance" : "recent") ||
                  activeTimePreset !== "any"
                }
                onClear={() =>
                  setSearchQuery((q) =>
                    withTimePreset(withSortToken(q, "recent"), "any"),
                  )
                }
                sections={[
                  {
                    key: "sort",
                    title: t({
                      id: "transcriptions.filter.sort",
                      message: "Sort",
                    }),
                    items: sortOptions.map((opt) => ({
                      key: opt.value,
                      label: opt.label,
                      selected: opt.value === parsed.sort,
                      onSelect: () =>
                        setSearchQuery((q) =>
                          withSortToken(q, opt.value, !!parsed.text),
                        ),
                    })),
                  },
                  {
                    key: "when",
                    title: t({
                      id: "transcriptions.filter.when",
                      message: "When",
                    }),
                    items: timeOptions.map((opt) => ({
                      key: opt.value,
                      label: opt.label,
                      selected: opt.value === activeTimePreset,
                      onSelect: () =>
                        setSearchQuery((q) => withTimePreset(q, opt.value)),
                    })),
                  },
                ]}
              />
            </motion.div>
          ) : (
            <motion.button
              key="search-button"
              ref={(button: HTMLButtonElement | null) => {
                if (!button || !refocusSearchButton.current) return;
                refocusSearchButton.current = false;
                button.focus();
              }}
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.12 }}
              onClick={() => setSearchOpen(true)}
              aria-label={t({
                id: "transcriptions.list.search.open",
                message: "Search transcriptions",
              })}
              className="ui-button-ghost h-8 w-8"
            >
              <Search size={13} aria-hidden="true" />
            </motion.button>
          )}
        </AnimatePresence>
      </div>

      {showEmptyState && emptyState}
      <div className="relative -mx-3 flex-1 min-h-0">
        <div
          className="pointer-events-none absolute inset-x-0 top-0 h-6 z-10"
          style={{
            background:
              "linear-gradient(to bottom, var(--color-bg-tertiary), transparent)",
          }}
          aria-hidden="true"
        />
        <div
          className="pointer-events-none absolute inset-x-0 bottom-0 h-8 z-10"
          style={{
            background:
              "linear-gradient(to top, var(--color-bg-tertiary), transparent)",
          }}
          aria-hidden="true"
        />
        {showEmptyState ? (
          !emptyState && (
            <div className="h-full flex flex-col items-center justify-center text-center">
              <DotMatrix
                rows={4}
                cols={4}
                activeDots={[0, 3, 5, 6, 9, 10, 12, 15]}
                dotSize={4}
                gap={4}
                color="var(--color-text-disabled)"
                className="opacity-40 mb-4"
                aria-hidden="true"
              />
              <p className="ui-text-body ui-color-muted max-w-xs">
                {t({
                  id: "transcriptions.list.empty",
                  message: "Your recent transcriptions will appear here",
                })}
              </p>
            </div>
          )
        ) : showNoResults ? (
          <div
            role="status"
            className="h-full flex flex-col items-center justify-center"
          >
            <Search
              size={18}
              className="text-content-disabled mb-2"
              aria-hidden="true"
            />
            <p className="ui-text-body-sm ui-color-muted">
              {resultSearchText
                ? t({
                    id: "transcriptions.list.no_results",
                    message: `No results for "${resultSearchText}"`,
                  })
                : t({
                    id: "transcriptions.list.no_results_filters",
                    message: "No results for selected filters",
                  })}
            </p>
          </div>
        ) : (
          <>
            {showInitialLoading && (
              <div className="absolute inset-0 z-20 flex items-center justify-center pointer-events-none">
                <DotMatrix
                  rows={2}
                  cols={8}
                  activeDots={[0, 1, 2, 3, 4, 5, 6, 7]}
                  dotSize={3}
                  gap={3}
                  color="var(--color-text-muted)"
                  animated
                  className="opacity-50"
                />
              </div>
            )}
            {/* .column-scroll's side padding would overflow Virtuoso's rows. */}
            <Virtuoso
              ref={listRef}
              style={{ height: "100%", overflowY: "scroll" }}
              totalCount={showInitialLoading ? 0 : totalCount}
              defaultItemHeight={124}
              overscan={400}
              increaseViewportBy={400}
              computeItemKey={(index) =>
                recordAt(index)?.id ?? `loading-${index}`
              }
              components={virtuosoComponents}
              itemContent={renderEntry}
              rangeChanged={requestRange}
              className="custom-scrollbar -mr-[6px]"
            />
          </>
        )}
      </div>
    </div>
  );
};

export default React.memo(TranscriptionList);
