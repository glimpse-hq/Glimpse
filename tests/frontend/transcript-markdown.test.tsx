import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import ReactMarkdown from "react-markdown";
import remarkBreaks from "remark-breaks";
import TranscriptMarkdown from "../../src/shared/ui/TranscriptMarkdown";

test.each([
  "Please send the report before Friday.",
  "L’été à Montréal, ça va?",
  "明日の会議で確認します。",
  "Cafe\u0301 and tea",
  "Trailing spaces  ",
  "Two lines\nwith a break",
  "First paragraph\n\nSecond paragraph",
  "Use **bold** here.",
  "Rock &amp; roll",
  "Escaped \\*asterisk\\*",
])("transcript matches Markdown rendering for %j", (text) => {
  const expected = renderToStaticMarkup(
    <ReactMarkdown
      remarkPlugins={[remarkBreaks]}
      components={{
        p: ({ children }) => <p className="mb-2 last:mb-0">{children}</p>,
        strong: ({ children }) => (
          <strong className="font-semibold text-content-primary">
            {children}
          </strong>
        ),
      }}
    >
      {text}
    </ReactMarkdown>,
  );
  expect(renderToStaticMarkup(<TranscriptMarkdown text={text} />)).toBe(
    expected,
  );
});
