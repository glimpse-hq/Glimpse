import { useEffect, useRef, useState, type RefObject } from "react";
import { readFeedbackDraft, saveFeedbackDraft, SITE_URL } from "../api";

const LOAD_TIMEOUT_MS = 6000;

type FeedbackFrameProps = {
  id: string;
  url: string;
  title: string;
  held: RefObject<boolean>;
  onShown: () => void;
  onFailed: () => void;
  onSent: () => void;
  onClose: () => void;
};

export default function FeedbackFrame(props: FeedbackFrameProps) {
  const { id, url, title } = props;
  const frameRef = useRef<HTMLIFrameElement>(null);
  const callbacks = useRef(props);
  useEffect(() => {
    callbacks.current = props;
  });
  const [height, setHeight] = useState(0);
  const [src] = useState(
    () => `${url}?theme=${document.documentElement.dataset.theme ?? "dark"}`,
  );

  useEffect(() => {
    let shown = false;
    const timer = setTimeout(
      () => callbacks.current.onFailed(),
      LOAD_TIMEOUT_MS,
    );

    const receive = (event: MessageEvent) => {
      const page = frameRef.current?.contentWindow;
      if (!page || event.source !== page || event.origin !== SITE_URL) return;
      const { held, onShown, onSent, onClose } = callbacks.current;
      const { type, value } = event.data ?? {};

      if (type === "height" && Number.isFinite(value)) {
        setHeight(value);
        if (shown) return;
        shown = true;
        clearTimeout(timer);
        const draft = readFeedbackDraft(id);
        held.current = !!draft.trim();
        page.postMessage({ type: "draft", value: draft }, SITE_URL);
        onShown();
      } else if (type === "draft" && typeof value === "string") {
        saveFeedbackDraft(id, value);
        held.current = !!value.trim();
      } else if (type === "sent") {
        saveFeedbackDraft(id, "");
        held.current = false;
        onSent();
      } else if (type === "close") {
        saveFeedbackDraft(id, "");
        onClose();
      }
    };

    window.addEventListener("message", receive);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("message", receive);
    };
  }, [id]);

  // The page loops Tab through its own controls. These hand it the focus when the dialog
  // opens, or if focus ever lands beside the frame.
  const edge = <div tabIndex={0} onFocus={() => frameRef.current?.focus()} />;

  return (
    <>
      {edge}
      <iframe
        ref={frameRef}
        src={src}
        title={title}
        sandbox="allow-scripts allow-same-origin allow-forms"
        className="block min-h-0 w-full border-0"
        style={{ height }}
      />
      {edge}
    </>
  );
}
