import { useLingui } from "@lingui/react/macro";
import { useEffect, useState, type FormEvent } from "react";
import {
  readFeedbackDraft,
  saveFeedbackDraft,
  sendFeedback,
  type AnnouncementForm,
} from "../api";
import "./FeedbackForm.css";

function Postmark() {
  return (
    <div aria-hidden="true" className="pointer-events-none">
      <div className="feedback-stamp" />
      <svg
        viewBox="0 0 104 48"
        className="absolute top-[4.5rem] right-20 w-28 -rotate-12 text-content-secondary opacity-75"
        fill="none"
        stroke="currentColor"
      >
        {[14, 20, 26, 32].map((y) => (
          <path key={y} d={`M2 ${y} q8 -5 16 0 t16 0 t16 0 t16 0`} />
        ))}
        <circle cx="79" cy="24" r="22" />
        <circle cx="79" cy="24" r="18" />
        <path
          d="M70 22v4m4-9v14m5-19v24m5-17v10m4-7v4"
          strokeWidth="2.5"
          strokeLinecap="round"
        />
      </svg>
    </div>
  );
}

export default function FeedbackForm({
  dismiss,
  onAnswered,
  onHoldChange,
  id,
  form,
}: {
  dismiss: () => void;
  onAnswered: () => void;
  onHoldChange: (held: boolean) => void;
  id: string;
  form: AnnouncementForm;
}) {
  const { t } = useLingui();
  const postcard = form.layout === "postcard";
  const [message, setMessage] = useState(() =>
    form.choices ? "" : readFeedbackDraft(id),
  );
  const [status, setStatus] = useState<
    "idle" | "sending" | "sent" | "closed" | "error"
  >("idle");
  const sending = status === "sending";
  const done = status === "sent" || status === "closed";
  const canSend = !sending && !!message.trim();
  const held = sending || (!done && !form.choices && !!message.trim());

  useEffect(() => onHoldChange(held), [held, onHoldChange]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSend) return;
    setStatus("sending");
    const result = await sendFeedback(id, message.trim()).catch(
      () => "error" as const,
    );
    setStatus(result);
    if (result === "error") return;
    saveFeedbackDraft(id, "");
    onAnswered();
  }

  const reply = (
    <textarea
      aria-labelledby="feedback-question"
      rows={3}
      maxLength={2000}
      readOnly={sending || done}
      value={message}
      onChange={(event) => {
        setMessage(event.target.value);
        saveFeedbackDraft(id, event.target.value);
      }}
      className={`mt-3 block h-24 w-full resize-none ui-text-body-lg ui-color-primary caret-cloud outline-hidden ${postcard ? "feedback-reply" : "rounded-lg border border-border-secondary bg-surface-overlay p-3 focus:border-cloud"}`}
    />
  );

  return (
    <div
      className={`settings-scroll relative overflow-y-auto [overflow-wrap:anywhere] ${postcard ? "feedback-card px-7 pt-7" : "p-6"}`}
    >
      {postcard && <Postmark />}
      <h2
        id="announcement-title"
        className={
          postcard
            ? "min-h-[2lh] max-w-[65%] ui-text-display font-[Fraunces] tracking-tight text-balance text-content-primary"
            : "ui-text-title-lg font-semibold ui-color-primary"
        }
      >
        {form.title}
      </h2>
      <p
        id="feedback-question"
        className={`ui-text-body-lg leading-relaxed text-content-secondary ${postcard ? "mt-9 max-w-xs text-balance" : "mt-2"}`}
      >
        {form.question}
      </p>
      {status === "closed" && !form.choices && reply}
      {done ? (
        <div className="mt-6 flex items-center justify-between gap-3">
          <p role="status" className="ui-text-body ui-color-primary">
            {status === "closed"
              ? t({
                  id: "announcement.feedback.closed",
                  message: "This form is closed.",
                })
              : (form.thanks ??
                t({
                  id: "announcement.feedback.thanks",
                  message: "Thanks for sharing your feedback.",
                }))}
          </p>
          <button
            type="button"
            className="ui-button-primary h-9 rounded-full px-5 ui-text-body-sm"
            onClick={dismiss}
          >
            {t({ id: "announcement.feedback.done", message: "Done" })}
          </button>
        </div>
      ) : (
        <form onSubmit={submit} aria-busy={sending}>
          {form.choices ? (
            <fieldset
              aria-labelledby="feedback-question"
              disabled={sending}
              className="mt-4 divide-y divide-border-primary"
            >
              {form.choices.map((choice) => (
                <label
                  key={choice}
                  className="flex cursor-pointer items-center gap-3 py-3 ui-text-body ui-color-primary"
                >
                  <input
                    type="radio"
                    name="choice"
                    className="shrink-0 accent-cloud"
                    checked={message === choice}
                    onChange={() => setMessage(choice)}
                  />
                  {choice}
                </label>
              ))}
            </fieldset>
          ) : (
            reply
          )}
          {status === "error" && (
            <p className="mt-2 ui-text-body-sm ui-color-warning" role="alert">
              {t({
                id: "announcement.feedback.error",
                message: "Couldn’t send. Please try again.",
              })}
            </p>
          )}
          <div className="mt-5 flex justify-between items-center gap-2">
            <button
              type="button"
              onClick={() => {
                saveFeedbackDraft(id, "");
                dismiss();
              }}
              disabled={sending}
              className="h-10 ui-text-body ui-color-muted hover:text-content-primary"
            >
              {t({ id: "announcement.feedback.skip", message: "Skip" })}
            </button>
            <button
              disabled={!canSend}
              className="group flex h-10 items-center gap-2 ui-text-body font-semibold ui-color-primary disabled:text-content-muted"
            >
              {sending
                ? t({
                    id: "announcement.feedback.sending",
                    message: "Sending…",
                  })
                : t({ id: "announcement.feedback.sendShort", message: "Send" })}
              <svg
                aria-hidden="true"
                width="24"
                height="16"
                viewBox="0 0 24 16"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.6"
                strokeLinecap="round"
                strokeLinejoin="round"
                className="transition-transform group-enabled:group-hover:translate-x-0.5 rtl:rotate-180"
              >
                <path d="M1 8h21m-7-6 7 6-7 6" />
              </svg>
            </button>
          </div>
        </form>
      )}
    </div>
  );
}
