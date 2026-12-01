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
