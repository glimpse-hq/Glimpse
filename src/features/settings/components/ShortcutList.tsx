import {
  Fragment,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useLingui } from "@lingui/react/macro";
import {
  AnimatePresence,
  animate,
  motion,
  useMotionValue,
  useReducedMotion,
  useSpring,
  useTransform,
} from "framer-motion";
import { Broom, DotsThree, Ghost, Plus, Trash } from "@phosphor-icons/react";
import HoverTip from "../../../shared/ui/HoverTip";
import SettingCard from "../../../shared/ui/SettingCard";
import Checkbox from "../../../shared/ui/Checkbox";
import { Dropdown } from "../../../shared/ui/Dropdown";
import { useClickOutside } from "../../../shared/hooks/useClickOutside";
import { useMenuKeyboard } from "../../../shared/hooks/useMenuKeyboard";
import { formatShortcutForDisplay } from "../../../shared/lib/shortcuts";
import { showErrorToast } from "../../../shared/lib/errorToast";
import { useLicenseGate } from "../../license/queries";
import { useActions } from "../../actions/queries";
import { revealActionFile } from "../../actions/api";
import { detectAppPlatform } from "../../../platform/service";
import type { ShortcutBinding, ShortcutBindings } from "../../../types";

const isWindows = detectAppPlatform() === "windows";

type ShortcutMode = "smart" | "hold" | "toggle";
type CaptureMode = {
  mode: ShortcutMode;
  index: number;
  action?: string;
} | null;
type ActionShortcutError = {
  action: string;
  index: number;
  shortcut: string;
} | null;

const MODES: ShortcutMode[] = ["smart", "hold", "toggle"];
export const MAX_PER_MODE = 3;

type ShortcutListProps = {
  bindings: ShortcutBindings;
  invalidDrafts: Partial<Record<ShortcutMode, Record<number, string>>>;
  captureActive: CaptureMode;
  capturePreview: string;
  actionShortcutError: ActionShortcutError;
  cleanupDisabled: boolean;
  onStartCapture: (mode: ShortcutMode, index?: number, action?: string) => void;
  onUpdateActionShortcut: (
    action: string,
    index: number,
    shortcut: string,
    mode: ShortcutMode,
  ) => void;
  onUpdate: (
    mode: ShortcutMode,
    index: number,
    patch: Partial<ShortcutBinding>,
  ) => void;
  onAdd: (mode: ShortcutMode) => number | undefined;
  onRemove: (mode: ShortcutMode, index: number) => void;
  onMove: (from: ShortcutMode, index: number, to: ShortcutMode) => void;
};

const ShortcutList = ({
  bindings,
  invalidDrafts,
  captureActive,
  capturePreview,
  actionShortcutError,
  cleanupDisabled,
  onStartCapture,
  onUpdateActionShortcut,
  onUpdate,
  onAdd,
  onRemove,
  onMove,
}: ShortcutListProps) => {
  const { t } = useLingui();
  const licensed = useLicenseGate();
  const { data: actionsList } = useActions(licensed);
  const actions = licensed
    ? (actionsList?.actions ?? []).filter(
        (action) => action.enabled && action.shortcuts.length > 0,
      )
    : [];
  const rows = MODES.flatMap((mode) =>
    bindings[mode].map((binding, index) => ({ mode, index, binding })),
  );
  const modeWithRoom = MODES.find(
    (mode) => bindings[mode].length < MAX_PER_MODE,
  );
  const behaviorOptions = [
    {
      value: "smart" as const,
      label: t({ id: "settings.general.shortcuts.smart", message: "Smart" }),
      description: t({
        id: "settings.general.shortcuts.smart_description",
        message: "tap to toggle, hold to talk",
      }),
    },
    {
      value: "hold" as const,
      label: t({ id: "settings.general.shortcuts.hold", message: "Hold" }),
      description: t({
        id: "settings.general.shortcuts.hold_description",
        message: "hold to talk, release to stop",
      }),
    },
    {
      value: "toggle" as const,
      label: t({ id: "settings.general.shortcuts.toggle", message: "Toggle" }),
      description: t({
        id: "settings.general.shortcuts.toggle_description",
        message: "tap to start, tap to stop",
      }),
    },
  ];
  const behaviorLabel = t({
    id: "settings.general.shortcuts.column.behavior",
    message: "Behavior",
  });
  const addShortcutLabel = t({
    id: "settings.general.shortcuts.add_shortcut",
    message: "+ Add shortcut",
  });
  const cleanupLabel = t({
    id: "settings.general.shortcuts.column.cleanup",
    message: "Clean up",
  });
  const notSavedLabel = t({
    id: "settings.general.shortcuts.not_saved.v2",
    message: "Don't save to Library",
  });
  const notSavedDetail = t({
    id: "settings.general.shortcuts.not_saved_detail.v2",
    message:
      "Dictation from this shortcut is pasted, but its audio and transcript aren't kept.",
  });

  const reduceMotion = useReducedMotion();
  const cardRef = useRef<HTMLDivElement>(null);
  const cardHeight = useMotionValue(0);
  const tagY = useSpring(0, TAG_SPRING);
  const tagWidth = useMotionValue(TAG_WIDTH);
  const tagHeight = useMotionValue(TAG_HEIGHT);
  // A growing card pushes the tag instead of sliding over it while the spring catches up.
  const tagTop = useTransform(() =>
    Math.max(tagY.get(), cardHeight.get() + TAG_GAP),
  );
  const goop = useTransform(() =>
    goopPath(cardHeight.get(), tagTop.get(), tagWidth.get(), tagHeight.get()),
  );
  // Hidden until measured, set in the same frame as the first position.
  const placed = useMotionValue(0);
  const pullTo = useRef(0);
  const pullTimer = useRef<number | undefined>(undefined);
  const rowHeight = useRef<number | "auto">("auto");
  const newRowKey = useRef<string | null>(null);

  useEffect(() => () => window.clearTimeout(pullTimer.current), []);

  useLayoutEffect(() => {
    const card = cardRef.current;
    if (!card) return;
    let measured = false;
    const observer = new ResizeObserver(() => {
      const rest = card.offsetHeight + TAG_GAP;
      cardHeight.set(card.offsetHeight);
      if (measured && !reduceMotion) {
        tagY.set(Math.max(rest, pullTo.current));
      } else {
        tagY.jump(rest);
        placed.set(1);
        measured = true;
      }
    });
    observer.observe(card);
    return () => observer.disconnect();
  }, [cardHeight, placed, reduceMotion, tagY]);

  const squashTag = () => {
    if (reduceMotion) return;
    for (const [value, to, rest] of [
      [tagWidth, TAG_WIDTH * 1.2, TAG_WIDTH],
      [tagHeight, TAG_HEIGHT * 0.8, TAG_HEIGHT],
    ] as const) {
      void animate(value, to, { duration: 0.08 }).then(() =>
        animate(value, rest, TAG_SQUASH),
      );
    }
  };

  // Pulls the tag down by one row first, then the row opens into the stretched bridge.
  const addShortcut = () => {
    if (!modeWithRoom) return;
    const index = onAdd(modeWithRoom);
    const card = cardRef.current;
    // An unsaved invalid row is replaced in place, so no row opens.
    if (
      index === undefined ||
      index < bindings[modeWithRoom].length ||
      !card ||
      reduceMotion
    )
      return;
    newRowKey.current = `${modeWithRoom}-${index}`;
    // Measured once, before any row is mid-open.
    if (rowHeight.current === "auto") {
      rowHeight.current =
        card.querySelector<HTMLElement>('[role="group"]')?.offsetHeight ??
        "auto";
    }
    pullTo.current =
      Math.max(pullTo.current, card.offsetHeight + TAG_GAP) +
      (rowHeight.current === "auto" ? TAG_HEIGHT : rowHeight.current);
    tagY.set(pullTo.current);
    window.clearTimeout(pullTimer.current);
    pullTimer.current = window.setTimeout(() => {
      pullTo.current = 0;
      newRowKey.current = null;
      tagY.set(card.offsetHeight + TAG_GAP);
    }, 900);
  };

  return (
    <div className="relative" style={{ paddingBottom: TAG_GAP + TAG_HEIGHT }}>
      <motion.svg
        aria-hidden="true"
        className="pointer-events-none absolute left-1/2 top-0 h-full overflow-visible fill-surface-surface"
        style={{ width: GOOP_BOX, marginLeft: -GOOP_BOX / 2, opacity: placed }}
      >
        <motion.path d={goop} />
      </motion.svg>
      <div ref={cardRef} className="relative">
        <SettingCard>
          <div className="grid grid-cols-[minmax(0,1fr)_auto_auto_auto_auto] items-center gap-x-3 px-2 py-1.5">
            <div className="col-span-5 grid grid-cols-subgrid items-center pb-1 ui-text-meta ui-color-muted">
              <span>
                {t({
                  id: "settings.general.shortcuts.column.shortcut",
                  message: "Shortcut",
                })}
              </span>
              <span className="px-1">{behaviorLabel}</span>
              <HoverTip
                label={cleanupLabel}
                detail={t({
                  id: "settings.general.shortcuts.column.cleanup_tip.v2",
                  message:
                    "Sends dictation from this shortcut through your language model and writing modes. With text selected, speak an instruction to rewrite it. Choose the model in Models.",
                })}
                className="inline-flex w-6 justify-center justify-self-center"
              >
                <Broom size={13} aria-label={cleanupLabel} />
              </HoverTip>
              <HoverTip
                label={notSavedLabel}
                detail={notSavedDetail}
                className="inline-flex w-6 justify-center justify-self-center"
              >
                <Ghost size={13} aria-label={notSavedLabel} />
              </HoverTip>
              <span aria-hidden="true" className="w-6" />
            </div>

            {rows.map(({ mode, index, binding }) => {
              const capturing =
                !captureActive?.action &&
                captureActive?.mode === mode &&
                captureActive.index === index;
              const display = binding.shortcut
                ? formatShortcutForDisplay(binding.shortcut, { symbols: true })
                : addShortcutLabel;
              const invalid = Boolean(invalidDrafts[mode]?.[index]);
              return (
                <motion.div
                  key={`${mode}-${index}`}
                  role="group"
                  aria-label={display}
                  className={rowClassName(capturing, invalid)}
                  initial={
                    newRowKey.current === `${mode}-${index}`
                      ? ROW_CLOSED
                      : false
                  }
                  animate={{ ...ROW_OPEN, height: rowHeight.current }}
                  transition={ROW_EXPAND}
                >
                  <ShortcutKeyButton
                    display={display}
                    capturing={capturing}
                    capturePreview={capturePreview}
                    invalid={invalid}
                    onClick={() => onStartCapture(mode, index)}
                  />
                  <Dropdown<ShortcutMode>
                    value={mode}
                    ariaLabel={behaviorLabel}
                    onChange={(next) => onMove(mode, index, next)}
                    options={behaviorOptions.map((option) => ({
                      ...option,
                      locked:
                        option.value !== mode &&
                        bindings[option.value].length >= MAX_PER_MODE,
                    }))}
                    fitButtonToWidestOption
                    buttonClassName={BEHAVIOR_BUTTON_CLASS}
                    menuClassName="!right-auto min-w-[220px]"
                  />
                  <div className="flex w-6 justify-center justify-self-center">
                    <Checkbox
                      checked={binding.cleanup_enabled}
                      disabled={cleanupDisabled}
                      tone="cloud"
                      ariaLabel={`${cleanupLabel}, ${display}`}
                      onChange={() =>
                        onUpdate(mode, index, {
                          cleanup_enabled: !binding.cleanup_enabled,
                        })
                      }
                    />
                  </div>
                  <div className="flex w-6 justify-center justify-self-center">
                    <Checkbox
                      checked={binding.temporary}
                      tone="local"
                      ariaLabel={`${notSavedLabel}, ${display}`}
                      onChange={() =>
                        onUpdate(mode, index, { temporary: !binding.temporary })
                      }
                    />
                  </div>
                  <ShortcutRowMenu
                    label={t({
                      id: "settings.general.shortcuts.remove_shortcut",
                      message: "Remove shortcut",
                    })}
                    icon={<Trash size={12} aria-hidden="true" />}
                    destructive
                    disabled={rows.length <= 1}
                    onSelect={() => onRemove(mode, index)}
                  />
                </motion.div>
              );
            })}

            {actions.map((action) => (
              <Fragment key={action.file}>
                <div className="col-span-5 flex h-5 min-w-0 items-end mt-3">
                  <span className="truncate ui-text-uppercase-meta ui-color-disabled font-semibold">
                    {action.name}
                  </span>
                </div>
                {action.shortcuts.map((entry, index) => {
                  const capturing =
                    captureActive?.action === action.file &&
                    captureActive.index === index;
                  const failed =
                    actionShortcutError?.action === action.file &&
                    actionShortcutError.index === index
                      ? actionShortcutError
                      : null;
                  const display = formatShortcutForDisplay(
                    failed?.shortcut ?? entry.shortcut,
                    { symbols: true },
                  );
                  return (
                    <div
                      key={index}
                      role="group"
                      aria-label={`${action.name}, ${display}`}
                      className={rowClassName(
                        capturing,
                        Boolean(failed || entry.problem),
                      )}
                    >
                      <ShortcutKeyButton
                        display={display}
                        capturing={capturing}
                        capturePreview={capturePreview}
                        invalid={Boolean(failed || entry.problem)}
                        onClick={() =>
                          onStartCapture(entry.behavior, index, action.file)
                        }
                      />
                      {action.listen ? (
                        <Dropdown<ShortcutMode>
                          value={entry.behavior}
                          ariaLabel={behaviorLabel}
                          onChange={(next) =>
                            onUpdateActionShortcut(
                              action.file,
                              index,
                              entry.shortcut,
                              next,
                            )
                          }
                          options={behaviorOptions}
                          fitButtonToWidestOption
                          buttonClassName={BEHAVIOR_BUTTON_CLASS}
                          menuClassName="!right-auto min-w-[220px]"
                        />
                      ) : (
                        <span className="px-1 ui-text-body-sm ui-color-primary">
                          {t({
                            id: "settings.general.shortcuts.press",
                            message: "Press",
                          })}
                        </span>
                      )}
                      <span aria-hidden="true" className="w-6" />
                      <span aria-hidden="true" className="w-6" />
                      <ShortcutRowMenu
                        label={
                          isWindows
                            ? t({
                                id: "actions.show_in_explorer",
                                message: "Show in File Explorer",
                              })
                            : t({
                                id: "actions.show_in_finder",
                                message: "Show in Finder",
                              })
                        }
                        onSelect={() =>
                          void revealActionFile(action.file).catch((err) =>
                            showErrorToast(String(err)),
                          )
                        }
                      />
                      {entry.problem && !failed && (
                        <p className="col-span-5 -mt-1 pb-0.5 ui-text-meta ui-color-error">
                          {entry.problem}
                        </p>
                      )}
                    </div>
                  );
                })}
              </Fragment>
            ))}
          </div>
        </SettingCard>
      </div>
      <motion.button
        type="button"
        onPointerDown={squashTag}
        onClick={addShortcut}
        disabled={!modeWithRoom}
        aria-label={addShortcutLabel}
        title={addShortcutLabel}
        style={{
          y: tagTop,
          opacity: placed,
          width: TAG_WIDTH,
          height: TAG_HEIGHT,
          marginLeft: -TAG_WIDTH / 2,
        }}
        className={`absolute left-1/2 top-0 flex items-center justify-center transition-colors disabled:pointer-events-none ${
          modeWithRoom
            ? "ui-color-muted hover:text-content-primary"
            : "ui-color-disabled"
        }`}
      >
        <Plus size={12} weight="bold" aria-hidden="true" />
      </motion.button>
    </div>
  );
};

const TAG_GAP = 8;
const TAG_WIDTH = 40;
const TAG_HEIGHT = 28;
const TAG_RADIUS = 6;
const TAG_SPRING = { stiffness: 320, damping: 24 };
const TAG_SQUASH = { type: "spring", stiffness: 500, damping: 14 } as const;
const GOOP_BOX = 64;
// Bridge sizes as fractions of the tag width, half on each side.
const BRIDGE_FLARE = 0.45;
const BRIDGE_WAIST = 0.14;
const BRIDGE_THINNEST = 0.09;
// Control point distance that makes a cubic curve a quarter ellipse.
const QUARTER = 0.552;

// The bridge and the tag as one outline, so they never separate.
const goopPath = (
  top: number,
  tagTop: number,
  width: number,
  height: number,
) => {
  const cx = GOOP_BOX / 2;
  const neckBottom = Math.max(tagTop, top);
  const gap = neckBottom - top;
  const mid = top + gap / 2;
  const reach = (gap / 2) * QUARTER;
  const waist = Math.max(
    width * BRIDGE_THINNEST,
    width * BRIDGE_WAIST - (gap - TAG_GAP) * 0.04,
  );
  const r = TAG_RADIUS;
  const foot = width / 2 - r;
  const flare = width * BRIDGE_FLARE;
  const flareIn = (flare - waist) * QUARTER;
  const footIn = (foot - waist) * QUARTER;
  const left = cx - width / 2;
  const right = cx + width / 2;
  const bottom = neckBottom + height;
  return [
    `M${cx - flare} ${top - 8}H${cx + flare}V${top}`,
    `C${cx + flare - flareIn} ${top} ${cx + waist} ${mid - reach} ${cx + waist} ${mid}`,
    `C${cx + waist} ${mid + reach} ${cx + foot - footIn} ${neckBottom} ${cx + foot} ${neckBottom}`,
    `A${r} ${r} 0 0 1 ${right} ${neckBottom + r}V${bottom - r}`,
    `A${r} ${r} 0 0 1 ${right - r} ${bottom}H${left + r}`,
    `A${r} ${r} 0 0 1 ${left} ${bottom - r}V${neckBottom + r}`,
    `A${r} ${r} 0 0 1 ${cx - foot} ${neckBottom}`,
    `C${cx - foot + footIn} ${neckBottom} ${cx - waist} ${mid + reach} ${cx - waist} ${mid}`,
    `C${cx - waist} ${mid - reach} ${cx - flare + flareIn} ${top} ${cx - flare} ${top}Z`,
  ].join("");
};

const ROW_CLOSED = {
  height: 0,
  minHeight: 0,
  paddingTop: 0,
  paddingBottom: 0,
  borderBottomWidth: 0,
  opacity: 0,
  overflow: "hidden",
};
// Opens to a measured height: "auto" is measured before the padding animates in, then snaps.
const ROW_OPEN = {
  minHeight: "2rem",
  paddingTop: "0.25rem",
  paddingBottom: "0.25rem",
  borderBottomWidth: 1,
  opacity: 1,
  overflow: "visible",
};
// Overflow flips once the spring settles: framer-motion drops transitionEnd after a height animation.
const ROW_EXPAND = {
  default: { type: "spring", stiffness: 380, damping: 38, delay: 0.14 },
  opacity: { delay: 0.24, duration: 0.15 },
  overflow: { delay: 0.5, duration: 0 },
} as const;

const BEHAVIOR_BUTTON_CLASS =
  "h-7 !rounded-md !border-0 !bg-transparent !px-1 !py-0 ui-text-body-sm hover:!bg-transparent";

const rowClassName = (capturing: boolean, invalid: boolean) =>
  `group col-span-5 grid min-h-8 grid-cols-subgrid items-center border-b py-1 transition-colors ${
    capturing
      ? "border-border-hover"
      : invalid
        ? "border-error/40"
        : "border-border-primary hover:border-border-secondary"
  }`;

const ShortcutKeyButton = ({
  display,
  capturing,
  capturePreview,
  invalid,
  onClick,
}: {
  display: string;
  capturing: boolean;
  capturePreview: string;
  invalid: boolean;
  onClick: () => void;
}) => (
  <button
    type="button"
    onClick={onClick}
    className={`flex min-w-0 items-center gap-1.5 text-left ui-text-kbd transition-colors hover:text-content-primary ${
      invalid
        ? "ui-color-error"
        : capturing
          ? "ui-color-primary"
          : "ui-color-secondary"
    }`}
  >
    {capturing ? (
      <>
        <motion.span
          aria-hidden="true"
          className="h-1 w-1 shrink-0 rounded-full bg-cloud"
          animate={{ opacity: [0.3, 1, 0.3] }}
          transition={{ duration: 1, repeat: Infinity }}
        />
        <span
          aria-live="polite"
          className={`truncate ${capturePreview ? "ui-color-primary" : "ui-color-muted"}`}
        >
          {capturePreview || "..."}
        </span>
      </>
    ) : (
      <span className="truncate">{display}</span>
    )}
  </button>
);

const ShortcutRowMenu = ({
  label,
  icon,
  destructive = false,
  disabled = false,
  onSelect,
}: {
  label: string;
  icon?: ReactNode;
  destructive?: boolean;
  disabled?: boolean;
  onSelect: () => void;
}) => {
  const { t } = useLingui();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  useClickOutside(ref, () => setOpen(false), open);
  useMenuKeyboard(menuRef, open, () => setOpen(false));
  const moreLabel = t({
    id: "settings.general.shortcuts.more",
    message: "Shortcut options",
  });

  return (
    <div className="relative flex w-6 justify-center" ref={ref}>
      <button
        type="button"
        onClick={() => setOpen((value) => !value)}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={moreLabel}
        className={`ui-button-ghost h-6 w-6 transition-opacity ${
          open
            ? "opacity-100"
            : "opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
        }`}
      >
        <DotsThree size={14} aria-hidden="true" />
      </button>

      <AnimatePresence>
        {open && (
          <motion.div
            ref={menuRef}
            role="menu"
            aria-label={moreLabel}
            initial={{ opacity: 0, scale: 0.95, y: -4 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95, y: -4 }}
            transition={{ duration: 0.12 }}
            className="ui-surface-menu absolute right-0 top-full mt-1 z-[100] min-w-[184px] origin-top-right py-1"
          >
            <button
              type="button"
              role="menuitem"
              disabled={disabled}
              onClick={() => {
                onSelect();
                setOpen(false);
              }}
              className={`mx-1 flex w-[calc(100%-0.5rem)] items-center gap-2 rounded-md px-2 py-1 text-left ui-text-body-sm transition-colors hover:bg-[var(--surface-interactive)] focus-visible:bg-[var(--surface-interactive)] focus-visible:outline-none disabled:pointer-events-none disabled:opacity-40 ${destructive ? "ui-color-error" : "ui-color-primary"}`}
            >
              {icon}
              <span>{label}</span>
            </button>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};

export default ShortcutList;
