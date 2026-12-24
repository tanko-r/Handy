import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

const messages: Record<string, string> = {
  vocabulary: "Sent to the speech model as vocabulary.",
  corrected: "Spelling check changed the transcript before formatting.",
  unchanged: "Spelling check found no changes to make.",
  retention:
    "Only the latest recording appears here. Closing this preview clears it.",
  waiting:
    "Leave this page open and dictate in another app. Return here after stopping.",
  reading: "Recording. Stop dictation to see which hints Handy kept.",
  disabled:
    "Skipped. Check that translation is off and Foreground Context is on.",
  unavailable:
    "Couldn’t read this field. Try an editable field with no text selected.",
  timeout: "The app took too long to confirm focus. Handy skipped the hints.",
  discarded:
    "Couldn’t confirm the same field at stop. Handy discarded the hints.",
  captured: "Handy read the field and found no eligible names or phrases.",
};

export function ContextInspector() {
  const [usage, setUsage] = useState("");
  const [open, setOpen] = useState(false);
  const [[status, words], setResult] = useState<[string, string[]]>([
    "waiting",
    [],
  ]);
  useEffect(() => {
    if (!open) return;
    const start = listen<boolean>("context-start", ({ payload }) => {
      setUsage("");
      setResult([payload ? "reading" : "disabled", []]);
    });
    const used = listen<string>("context-usage", ({ payload }) =>
      setUsage(payload),
    );
    const result = listen<[string, string[]]>("context-result", ({ payload }) =>
      setResult(payload),
    );
    return () => {
      void used.then((off) => off());
      void start.then((off) => off());
      void result.then((off) => off());
    };
  }, [open]);

  return (
    <div className="px-4 py-3 text-sm">
      <button
        type="button"
        className="font-medium underline underline-offset-4"
        aria-expanded={open}
        onClick={() => {
          setResult(["waiting", []]);
          setUsage("");
          setOpen(!open);
        }}
      >
        {open ? "Clear and close context preview" : "Preview context hints"}
      </button>
      {open && (
        <div role="status" className="mt-3 space-y-2">
          <p>
            {words.length
              ? `Handy kept ${words.length} ${words.length === 1 ? "hint" : "hints"} for this recording.`
              : messages[status]}
          </p>
          {words.length > 0 && (
            <ul className="flex flex-wrap gap-2">
              {words.map((word) => (
                <li
                  key={word}
                  className="rounded-md border border-current/20 px-2 py-1 select-text"
                >
                  {word}
                </li>
              ))}
            </ul>
          )}
          {words.length > 0 && usage && <p>{messages[usage]}</p>}
          <p className="text-xs opacity-70">{messages.retention}</p>
        </div>
      )}
    </div>
  );
}
