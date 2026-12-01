import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  Archive,
  ArrowDownLeft,
  ArrowRight,
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  Clock3,
  Database,
  HardDrive,
  History,
  Layers3,
  LockKeyhole,
  Monitor,
  Pause,
  Play,
  ScanLine,
  Search,
  Settings2,
  ShieldCheck,
  Square,
  Trash2,
  X,
  ZoomIn,
} from "lucide-react";
import { Session, type Status } from "./session";
import { pick } from "./media";
import { captureText, sourceName, highlightParts } from "./search";
import "./style.css";

type Mode = "keyword" | "semantic" | "hybrid";
type IndexStatus = {
  ready: boolean;
  error: string | null;
  indexed: number;
  total: number;
};
function highlighted(text: string, query: string) {
  return highlightParts(text, query).map((part, i) =>
    i % 2 ? <mark key={i}>{part}</mark> : part,
  );
}

type Hit = {
  id: string;
  stamp: number;
  source: string;
  snippet: string;
  preview: string;
  cosine?: number | null;
};
type Dialog = "consent" | "history" | "capture" | null;
const desktop = isTauri();
const pageSize = 24;
const fmt = (time: number) =>
  new Date(time).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
const day = (time: number) =>
  new Date(time).toLocaleDateString([], {
    month: "long",
    day: "numeric",
    year: "numeric",
  });
const err = (e: unknown) => (e instanceof Error ? e.message : String(e));
function bounds(value: string) {
  if (!value) return { start: null, end: null };
  const first = new Date(value + "T00:00:00"),
    next = new Date(first);
  next.setDate(first.getDate() + 1);
  return { start: +first, end: +next };
}
function Picture({ id, small = false }: { id: string; small?: boolean }) {
  const [data, setData] = useState(""),
    [failed, setFailed] = useState(false);
  useEffect(() => {
    let active = true;
    setData("");
    setFailed(false);
    invoke<string>("image", { id, small })
      .then((v) => {
        if (active) setData(v);
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [id, small]);
  return data ? (
    <img
      src={
        "data:image/" +
        (small ? "jpeg" : data.startsWith("UklGR") ? "webp" : "png") +
        ";base64," +
        data
      }
      alt={small ? "Capture thumbnail" : "Original captured screen"}
    />
  ) : (
    <span>{failed ? "Image unavailable" : "Loading image…"}</span>
  );
}
function Modal({
  children,
  close,
  label,
  wide = false,
}: {
  children: React.ReactNode;
  close: () => void;
  label: string;
  wide?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={label}
      className={wide ? "wide" : ""}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      {!wide && (
        <div className="dialogHead">
          <span>{label}</span>
          <button className="icon" aria-label="Close dialog" onClick={close}>
            <X size={18} />
          </button>
        </div>
      )}
      {children}
    </dialog>
  );
}
function App() {
  const [view, setView] = useState<"archive" | "settings">("archive"),
    [status, setStatus] = useState<Status>("idle");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [path, setPath] = useState(""),
    [allowScreenshots, setAllowScreenshots] = useState(
      () => localStorage.getItem("allowStoppedScreenshots") === "true",
    );
  const [protection, setProtection] = useState<
    "pending" | "confirmed" | "failed"
  >("pending");
  const [protectionError, setProtectionError] = useState("");
  const ownWindow = useRef<string | null>(null);
  const protectionQueue = useRef(Promise.resolve());
  const [total, setTotal] = useState(0),
    [refresh, setRefresh] = useState(0),
    [query, setQuery] = useState(""),
    [date, setDate] = useState("");
  const [preferredMode, setPreferredMode] = useState<Mode>("hybrid");
  const [index, setIndex] = useState<IndexStatus | null>(null);
  const [searchError, setSearchError] = useState("");
  const available = !!index?.ready && index.indexed > 0;
  const mode = available ? preferredMode : "keyword";
  const indexedVersion =
    mode === "keyword" || !query.trim() ? 0 : index?.indexed;
  useEffect(() => {
    if (!desktop) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try {
        const state = await invoke<IndexStatus>("index_status");
        if (!live) return;
        setIndex(state);
        if (!state.error && (!state.ready || state.indexed < state.total))
          timer = setTimeout(poll, 1500);
      } catch (e) {
        if (live)
          setIndex({ ready: false, error: err(e), indexed: 0, total: 0 });
      }
    };
    void poll();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [refresh]);
  const [page, setPage] = useState(0),
    [rows, setRows] = useState<Hit[]>([]),
    [loading, setLoading] = useState(desktop);
  const [dialog, setDialog] = useState<Dialog>(null),
    [consent, setConsent] = useState(false),
    [checking, setChecking] = useState(false),
    [deleting, setDeleting] = useState(false);
  const sessionProtected = dialog === "consent" || status !== "idle";
  useLayoutEffect(() => {
    if (!desktop) return;
    let current = true;
    setProtection("pending");
    setProtectionError("");
    // Serialize changes so a slow idle request cannot clear an armed window.
    const apply = protectionQueue.current.then(async () => {
      if (!current) return;
      ownWindow.current = await invoke<string | null>("set_window_protection", {
        exclude: sessionProtected || !allowScreenshots,
      });
      if (current) setProtection("confirmed");
    });
    protectionQueue.current = apply.catch((e) => {
      if (current) {
        setProtection("failed");
        setProtectionError(err(e));
      }
    });
    return () => {
      current = false;
    };
  }, [sessionProtected, allowScreenshots]);
  const [selected, setSelected] = useState<Hit | null>(null),
    [zoom, setZoom] = useState(false);
  const [intervalSec, setIntervalSec] = useState(() => {
    const n = Number(localStorage.getItem("interval"));
    return [15, 30, 60, 120].includes(n) ? n : 30;
  });
  const [sensitivity, setSensitivity] = useState(
    localStorage.getItem("dedup") || "1",
  );
  const [stats, setStats] = useState<number[]>([]);
  useEffect(() => {
    let live = true;
    if (desktop && view === "settings")
      invoke<number[]>("storage_stats")
        .then((v) => {
          if (live) setStats(v);
        })
        .catch((e) => setError(err(e)));
    return () => {
      live = false;
    };
  }, [refresh, view]);
  const searchBox = useRef<HTMLInputElement>(null);
  const [session] = useState(
    () =>
      new Session({
        pick: (ended) => pick(ended, ownWindow.current),
        save: async (frame) => {
          await invoke("store", {
            ...frame,
            tolerance: Number(localStorage.getItem("dedup") || 1),
          });
          setRefresh((r) => r + 1);
        },
        status: setStatus,
        busy: setBusy,
        error: setError,
      }),
  );
  useEffect(() => {
    if (desktop)
      invoke<string>("location")
        .then(setPath)
        .catch((e) => setError(err(e)));
    const stop = () => session.release();
    window.addEventListener("pagehide", stop);
    return () => {
      window.removeEventListener("pagehide", stop);
      stop();
    };
  }, [session]);
  useEffect(() => {
    if (!desktop) return;
    let live = true;
    invoke<number>("count")
      .then((n) => {
        if (live) setTotal(n);
      })
      .catch((e) => {
        if (live) setError(err(e));
      });
    return () => {
      live = false;
    };
  }, [refresh]);
  useEffect(() => {
    if (!desktop) return;
    let live = true;
    setLoading(true);
    setSearchError("");
    const timer = setTimeout(() => {
      invoke<Hit[]>("search", {
        query,
        mode,
        ...bounds(date),
        offset: page * pageSize,
      })
        .then((h) => {
          if (live) {
            setRows(h);
            if (!h.length && page) setPage(page - 1);
          }
        })
        .catch((e) => {
          if (live) {
            setSearchError(err(e));
            setRows([]);
            if (mode !== "keyword") {
              void invoke<IndexStatus>("index_status")
                .then((state) => {
                  if (live) setIndex(state);
                })
                .catch(() => {});
            }
          }
        })
        .finally(() => {
          if (live) setLoading(false);
        });
    }, 100);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [query, date, page, refresh, mode, indexedVersion]);
  useEffect(() => {
    const handle = (e: KeyboardEvent) => {
      if (
        (e.ctrlKey || e.metaKey) &&
        e.key === "k" &&
        !document.querySelector("dialog[open]")
      ) {
        e.preventDefault();
        setView("archive");
        requestAnimationFrame(() => searchBox.current?.focus());
      }
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, []);
  const prepare = async () => {
    setError("");
    if (!desktop) {
      setError(
        "Open Chronos on your Windows desktop to choose a capture source.",
      );
      return;
    }
    setChecking(true);
    try {
      await invoke("ready");
      setConsent(false);
      setDialog("consent");
    } catch (e) {
      setError(err(e));
    } finally {
      setChecking(false);
    }
  };
  const remove = async () => {
    const id = dialog === "history" ? null : selected?.id;
    if (id === undefined) return;
    setDeleting(true);
    session.release();
    try {
      await session.drain();
      await invoke("erase", { id });
      setSelected(null);
      setDialog(null);
      setRefresh((n) => n + 1);
    } catch (e) {
      setError(err(e));
      setDialog(null);
    } finally {
      setDeleting(false);
    }
  };
  const closeViewer = () => {
    const target = selected?.id;
    setSelected(null);
    requestAnimationFrame(() =>
      (
        Array.from(
          document.querySelectorAll<HTMLButtonElement>("button.result"),
        ).find((b) => b.dataset.id === target) ?? searchBox.current
      )?.focus(),
    );
  };
  const open = (hit: Hit) => {
    setZoom(false);
    setSelected(hit);
  };
  const visible = rows.slice(0, pageSize),
    filtered = Boolean(query.trim() || date);
  const label = {
    idle: "Capture off",
    paused: "Paused",
    selecting: "Choosing source",
    recording: "Recording",
  }[status];
  useEffect(() => {
    document.title = `Chronos · ${label}`;
  }, [label]);
  const idx = visible.findIndex((r) => r.id === selected?.id);
  const startButton = (
    <button
      className="primary"
      onClick={status === "paused" ? () => session.resume() : prepare}
      disabled={checking || deleting}
    >
      <Play size={15} fill="currentColor" />
      {checking
        ? "Checking OCR…"
        : status === "paused"
          ? "Resume capture"
          : "Start capture"}
    </button>
  );
  return (
    <div
      className="app"
      onKeyDown={(e) => {
        if (
          document.querySelector("dialog[open]") ||
          !["ArrowDown", "ArrowUp"].includes(e.key)
        )
          return;
        const items = Array.from(
          document.querySelectorAll<HTMLButtonElement>("button.result"),
        );
        const pos = items.indexOf(document.activeElement as HTMLButtonElement);
        if (
          items.length &&
          (pos >= 0 || document.activeElement === searchBox.current)
        ) {
          e.preventDefault();
          items[
            Math.min(
              items.length - 1,
              Math.max(0, pos + (e.key === "ArrowDown" ? 1 : -1)),
            )
          ].focus();
        }
      }}
    >
      <main>
        <header>
          <div className="brand">
            <span className="dial" aria-hidden="true" />
            Chronos
          </div>
          <nav aria-label="Workspace">
            {(["archive", "settings"] as const).map((tab) => (
              <button
                key={tab}
                aria-current={view === tab ? "page" : undefined}
                onClick={() => setView(tab)}
              >
                {tab === "archive" ? "Memory archive" : "Preferences"}
              </button>
            ))}
          </nav>
          <div className="controls">
            <span role="status" className={"status " + status}>
              <i />
              {label}
            </span>
            {(status === "idle" || status === "paused") && startButton}
            {status === "recording" && (
              <button onClick={() => session.pause()}>
                <Pause size={15} />
                Pause
              </button>
            )}
            {(status === "paused" || status === "recording") && (
              <button onClick={() => {
                setError("");
                void session.start(intervalSec * 1000);
              }}>Change source</button>
            )}
            {status !== "idle" && (
              <button onClick={() => session.release()}>
                <Square size={13} />
                Stop
              </button>
            )}
          </div>
        </header>
        <div className="content">
          {error && (
            <div className="error" role="alert">
              <span>{error}</span>
              <button
                className="icon"
                aria-label="Dismiss message"
                onClick={() => setError("")}
              >
                <X size={16} />
              </button>
            </div>
          )}
          {view === "archive" ? (
            <>
              <div className="headline">
                <div>
                  <h1>Search your memory</h1>
                </div>
                <span className="counter">
                  {total} {total === 1 ? "capture" : "captures"}
                </span>
              </div>
              <div className="search">
                <Search size={23} />
                <input
                  ref={searchBox}
                  aria-label="Search your captures"
                  aria-description="Use Down Arrow to focus the first result, then Enter to open it."
                  placeholder={
                    mode === "keyword"
                      ? "Search words from your screen…"
                      : "Search by words or describe what you remember…"
                  }
                  value={query}
                  maxLength={500}
                  onChange={(e) => {
                    setPage(0);
                    setQuery(e.target.value);
                  }}
                />
                {query ? (
                  <button
                    className="icon"
                    aria-label="Clear search"
                    onClick={() => {
                      setPage(0);
                      setQuery("");
                    }}
                  >
                    <X size={16} />
                  </button>
                ) : (
                  <kbd>Ctrl K</kbd>
                )}
              </div>
              <div className="searchTools">
                <label>
                  Search mode{" "}
                  <select
                    aria-label="Search mode"
                    value={mode}
                    onChange={(e) => {
                      setPreferredMode(e.target.value as Mode);
                      setPage(0);
                    }}
                  >
                    <option value="hybrid" disabled={!available}>
                      Hybrid
                    </option>
                    <option value="keyword">Keyword</option>
                    <option value="semantic" disabled={!available}>
                      Semantic
                    </option>
                  </select>
                </label>
                <div className="date">
                  <CalendarDays size={15} />
                  <label>
                    {date || "All dates"}
                    <input
                      aria-label="Filter by date"
                      type="date"
                      value={date}
                      onChange={(e) => {
                        setPage(0);
                        setDate(e.target.value);
                      }}
                    />
                  </label>
                  {date && (
                    <button
                      aria-label="Clear date"
                      className="icon"
                      onClick={() => {
                        setPage(0);
                        setDate("");
                      }}
                    >
                      <X size={14} />
                    </button>
                  )}
                </div>{" "}
                <span role="status">
                  {!desktop
                    ? "Open the desktop app to search"
                    : index?.error
                      ? "Using keyword search"
                      : !index?.ready
                        ? "Loading local search model…"
                        : index.indexed < index.total
                          ? `Indexing text · ${index.indexed} of ${index.total}`
                          : index.total === 0
                            ? "Model ready · Waiting for text"
                            : ""}
                </span>
              </div>
              {index?.error && (
                <details className="indexError">
                  <summary>Semantic search details</summary>
                  {index.error} Check the semantic folder and restart Chronos.
                </details>
              )}
              <section className="timeline">
                <div className="sectionHead">
                  <div className="sectionTitle">
                    <h2>
                      {query.trim() ? "Search results" : "Activity timeline"}
                    </h2>
                  </div>
                </div>
                {loading ? (
                  <div className="empty">
                    <History />
                    Loading archive…
                  </div>
                ) : searchError ? (
                  <div className="empty" role="alert">
                    <h3>Search could not finish</h3>
                    <p>{searchError}</p>
                    <button onClick={() => setRefresh((n) => n + 1)}>
                      Retry search
                    </button>
                  </div>
                ) : visible.length ? (
                  <div className={query.trim() ? "results matches" : "results"}>
                    {visible.map((r, i) => {
                      const text = captureText(r, query);
                      return (
                        <React.Fragment key={r.id}>
                          {!query.trim() &&
                            (i === 0 ||
                              day(visible[i - 1].stamp) !== day(r.stamp)) && (
                              <h3 className="day">{day(r.stamp)}</h3>
                            )}
                          <button
                            className="result"
                            data-id={r.id}
                            onClick={() => open(r)}
                          >
                            <div className="thumb">
                              <Picture id={r.id} small />
                            </div>
                            <div className="hit">
                              <strong>{highlighted(text.title, query)}</strong>
                              <small>
                                {text.source !== text.title
                                  ? text.source + " · "
                                  : ""}
                                {query.trim() ? day(r.stamp) + " · " : ""}
                                {fmt(r.stamp)}
                                {r.cosine != null && (
                                  <span
                                    title={`Cosine similarity: ${r.cosine.toFixed(2)}`}
                                  >
                                    {" "}
                                    · Related match
                                  </span>
                                )}
                              </small>
                              {text.excerpt && (
                                <p>{highlighted(text.excerpt, query)}</p>
                              )}
                            </div>
                            <ChevronRight size={18} />
                          </button>
                        </React.Fragment>
                      );
                    })}
                  </div>
                ) : (
                  <div className="empty">
                    <span className="dial emptyDial" aria-hidden="true" />
                    <h3>
                      {filtered
                        ? "No matching captures"
                        : status === "recording"
                          ? "Waiting for your first capture"
                          : "Your archive starts here"}
                    </h3>
                    <p>
                      {filtered
                        ? mode === "keyword"
                          ? "Try fewer keywords or clear your date filter."
                          : "Try a different description or switch to Keyword for exact words."
                        : "Choose a window or display to start capturing. Its visible text becomes searchable here."}
                    </p>
                    {filtered ? (
                      <button
                        onClick={() => {
                          setQuery("");
                          setDate("");
                          setPage(0);
                        }}
                      >
                        Clear filters <ArrowRight size={15} />
                      </button>
                    ) : status === "idle" ? (
                      <button onClick={prepare} disabled={checking}>
                        <Monitor size={16} />
                        Choose a source
                      </button>
                    ) : null}
                  </div>
                )}
                {(page > 0 || rows.length > pageSize) && (
                  <div className="pager">
                    <button
                      disabled={page === 0}
                      onClick={() => setPage(page - 1)}
                    >
                      <ChevronLeft />
                      Previous
                    </button>
                    <span>Page {page + 1}</span>
                    <button
                      disabled={rows.length <= pageSize}
                      onClick={() => setPage(page + 1)}
                    >
                      Next
                      <ChevronRight />
                    </button>
                  </div>
                )}
              </section>
            </>
          ) : (
            <>
              <div className="headline">
                <div>
                  <h1>
                    Preferences<span>.</span>
                  </h1>
                  <p>Manage capture frequency and your local archive.</p>
                </div>
              </div>
              <section className="pref">
                <Clock3 />
                <div>
                  <h2>Capture</h2>
                  <label htmlFor="interval">Screenshot interval</label>
                  <p>
                    Allow at least this much time between indexed screenshots.
                    Set before starting a session.
                  </p>
                  <select
                    id="interval"
                    aria-label="Capture interval"
                    value={intervalSec}
                    disabled={status === "recording" || status === "selecting"}
                    onChange={(e) => {
                      const n = Number(e.target.value);
                      setIntervalSec(n);
                      localStorage.setItem("interval", String(n));
                    }}
                  >
                    {[15, 30, 60, 120].map((n) => (
                      <option key={n} value={n}>
                        {n} seconds
                      </option>
                    ))}
                  </select>
                </div>
              </section>
              <section className="pref">
                <HardDrive />
                <div>
                  <h2>Storage</h2>
                  <label>
                    Duplicate sensitivity{" "}
                    <select
                      value={sensitivity}
                      onChange={(e) => {
                        setSensitivity(e.target.value);
                        localStorage.setItem("dedup", e.target.value);
                      }}
                    >
                      <option value="0">Exact pixels only</option>
                      <option value="1">Conservative</option>
                      <option value="4">Allow slight color changes</option>
                    </select>
                  </label>
                  {stats.length > 0 && (
                    <dl className="stats">
                      {Object.entries({
                        Captures: total,
                        "Archive size":
                          (stats[3] / 1048576).toFixed(1) + " MiB",
                        "Attempts since reset": stats[0],
                        "Saved since reset": stats[1],
                        "Duplicates avoided": stats[2],
                      }).map(([k, v]) => (
                        <React.Fragment key={k}>
                          <dt>{k}</dt>
                          <dd>{v}</dd>
                        </React.Fragment>
                      ))}
                    </dl>
                  )}
                  <p>
                    Screenshots, thumbnails and the search database are stored
                    here.
                  </p>
                  <code>
                    {path || "Storage location available in the desktop app"}
                  </code>
                </div>
              </section>
              <section className="pref">
                <ShieldCheck />
                <div>
                  <h2>Privacy</h2>
                  <p>
                    Allow Snipping Tool and other screen-sharing tools to see
                    the Chronos window, including any history on screen. Capture
                    sessions keep the window excluded until stopped.
                  </p>
                  <label>
                    <input
                      type="checkbox"
                      checked={allowScreenshots}
                      disabled={!desktop || sessionProtected}
                      onChange={(e) => {
                        const allow = e.target.checked;
                        localStorage.setItem(
                          "allowStoppedScreenshots",
                          String(allow),
                        );
                        setAllowScreenshots(allow);
                      }}
                    />{" "}
                    Allow screenshots of Chronos while capture is stopped
                  </label>
                  {desktop && (
                    <p role="status">
                      {protection === "failed"
                        ? protectionError
                        : protection === "pending"
                          ? "Applying window setting…"
                          : sessionProtected || !allowScreenshots
                            ? "Chronos is excluded from screenshots."
                            : "Chronos is visible in screenshots."}
                    </p>
                  )}
                </div>
              </section>
              <section className="pref">
                <Trash2 />
                <div>
                  <h3>Delete history</h3>
                  <p>
                    Stop capture and permanently remove all saved screenshots,
                    thumbnails and search entries.
                  </p>
                  <button
                    disabled={!total}
                    onClick={() => setDialog("history")}
                  >
                    Delete all history
                  </button>
                </div>
              </section>
            </>
          )}
        </div>
        <footer>
          <span>
            <span className={"dot " + (busy ? "working" : "")} />
            {busy ? "Indexing a capture" : "Local workspace"}
          </span>
          <span>Chronos / v0.4</span>
        </footer>
      </main>
      {dialog === "consent" && (
        <Modal label="Start a capture session" close={() => setDialog(null)}>
          <div className="modalBody">
            <Monitor />
            <h2>Choose what to remember</h2>
            <p>
              Chronos will save a screenshot of your selected source every{" "}
              {intervalSec} seconds while recording. Text in those images
              becomes searchable on this device.
            </p>
            {protection === "failed" && (
              <p role="alert">
                {protectionError} Capture is blocked. Close this dialog and try
                again.
              </p>
            )}
            <label className="consent">
              <input
                type="checkbox"
                checked={consent}
                onChange={(e) => setConsent(e.target.checked)}
              />
              I will avoid recording passwords, private conversations, other
              people’s activity and sensitive information.
            </label>
            <button
              className="primary"
              disabled={!consent || protection !== "confirmed"}
              onClick={() => {
                setDialog(null);
                void session.start(intervalSec * 1000);
              }}
            >
              Choose window or display <ArrowRight size={16} />
            </button>
          </div>
        </Modal>
      )}
      {selected && !dialog && (
        <Modal wide label="Capture viewer" close={closeViewer}>
          <div className="viewerTop">
            <div>
              <h2>{captureText(selected, query).title}</h2>
              <small>
                {sourceName(selected.source)} · {day(selected.stamp)} ·{" "}
                {fmt(selected.stamp)}
              </small>
            </div>
            <button onClick={() => setZoom(!zoom)}>
              <ZoomIn size={16} />
              {zoom ? "Fit image" : "Actual size"}
            </button>
            <button
              className="icon"
              aria-label="Close dialog"
              onClick={closeViewer}
            >
              <X />
            </button>
          </div>
          <div className={"viewer " + (zoom ? "zoom" : "")}>
            <Picture id={selected.id} />
          </div>
          <div className="viewerBottom">
            <button onClick={() => setDialog("capture")}>
              <Trash2 size={15} />
              Delete capture
            </button>
            <div>
              <small>
                {idx + 1} of {visible.length} on this page
              </small>
              <button
                className="icon"
                aria-label="Previous capture"
                disabled={idx <= 0}
                onClick={() => open(visible[idx - 1])}
              >
                <ChevronLeft /> Previous
              </button>
              <button
                className="icon"
                aria-label="Next capture"
                disabled={idx < 0 || idx === visible.length - 1}
                onClick={() => open(visible[idx + 1])}
              >
                Next <ChevronRight />
              </button>
            </div>
          </div>
        </Modal>
      )}
      {(dialog === "history" || dialog === "capture") && (
        <Modal
          label="Confirm deletion"
          close={() => {
            if (!deleting) setDialog(null);
          }}
        >
          <div className="modalBody">
            <Trash2 />
            <h2>
              {dialog === "history"
                ? "Delete all history?"
                : "Delete this capture?"}
            </h2>
            <p>
              Recording will stop. The selected history, including images and
              search entries, will be permanently deleted.
            </p>
            <div className="actions">
              <button disabled={deleting} onClick={() => setDialog(null)}>
                Cancel
              </button>
              <button className="danger" disabled={deleting} onClick={remove}>
                {deleting ? "Deleting…" : "Delete permanently"}
              </button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
