export function sourceName(label: string, surface?: string) {
  const value = label.trim();
  if (/^screen:(?:\d+:)*\d+$/i.test(value)) return "Selected display";
  if (/^window:(?:\d+:)*\d+$/i.test(value)) return "Selected window";
  if (value && !value.includes("://")) return value;
  return surface === "monitor"
    ? "Selected display"
    : surface === "window"
      ? "Selected window"
      : surface === "browser"
        ? "Selected tab"
        : "Selected source";
}

export function highlightParts(text: string, query: string) {
  const terms = query.match(/[\p{L}\p{N}]+/gu)?.slice(0, 32);
  if (!terms?.length) return [text];
  const pattern = new RegExp(
    "(?<![\\p{L}\\p{N}])(" + terms.join("|") + ")(?![\\p{L}\\p{N}])",
    "giu",
  );
  return text.split(pattern);
}

// Presentation only: preserve the archive's OCR and its matching semantics.
function readableLines(text: string) {
  return text
    .split(/\n|(?<=[.!?])\s+/)
    .map((s) => s.trim())
    .filter(
      (s) =>
        /[\p{L}\p{N}]{2}/u.test(s) &&
        !/^(?:(?:File|Edit|View|Help|Format|Tools|Window|Bookmarks|Recent|Settings|Directory|Events)[\s|·]*)+$/i.test(
          s,
        ) &&
        !/^(?:\d+\s+(?:characters?|words?)|(?:character|word) count\s*:\s*\d+)$/i.test(
          s,
        ),
    );
}
export function captureText(
  hit: { source: string; preview: string; snippet: string; cosine?: number | null },
  query: string,
) {
  const source = sourceName(hit.source);
  const lines = readableLines(hit.preview);
  const heading = lines.find(
    (s) =>
      s.length >= 4 &&
      s.length <= 76 &&
      !/[.!?…]$/.test(s) &&
      !/^(?:\d+\s|.*\bsample document$)/i.test(s),
  );
  const title = /^Selected (window|display|tab|source)$/i.test(source)
    ? heading || source
    : source;
  const terms = query.toLowerCase().match(/[\p{L}\p{N}]+/gu) || [];
  const candidates = readableLines(hit.snippet).filter((s) => s !== title);
  const score = (s: string) =>
    terms.reduce((n, t) => n + Number(s.toLowerCase().includes(t)), 0);
  // A conceptual match can have zero literal overlap. In that case the
  // first sentence wins a tie, so reject OCR debris before scoring.
  const readableExcerpt = (s: string) => {
    const words = s.match(/[\p{L}\p{N}]+/gu) || [];
    return words.some((word) => word.length >= 3) &&
      words.join("").length >= 5 &&
      words.join("").length >= s.replace(/\s/g, "").length / 2;
  };
  const semantic = hit.cosine != null;
  const eligible = semantic ? candidates.filter(readableExcerpt) : candidates;
  const excerpt = eligible.sort((a, b) => score(b) - score(a))[0] ||
    (semantic && lines.find((line) => line !== title && readableExcerpt(line))) || "";
  return {
    title,
    source,
    excerpt:
      !query && (/^(?:\d+\s|\W+$)/.test(excerpt) || excerpt.length < 12)
        ? ""
        : excerpt,
  };
}
