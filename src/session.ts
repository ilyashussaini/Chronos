export type Status = "idle" | "selecting" | "recording" | "paused";
export interface Frame {
  streamId: string;
  png: string;
  thumb: string;
  stamp: number;
  source: string;
}
export interface Feed {
  close(): void;
  enable(value: boolean): boolean;
  frame(): Promise<Frame>;
}
export interface SessionIO {
  pick(ended: () => void): Promise<Feed>;
  save(frame: Frame): Promise<void>;
  status(value: Status): void;
  busy(value: boolean): void;
  error(message: string): void;
}

// One frame at a time. Releasing a session also invalidates pending picker and frame promises.
export class Session {
  private generation = 0;
  private feed?: Feed;
  private timer?: ReturnType<typeof setTimeout>;
  private pending: Promise<void> = Promise.resolve();
  private io: SessionIO;
  constructor(io: SessionIO) {
    this.io = io;
  }
  private sampling = 0;
  private paused = false;
  private interval = 0;
  release() {
    ++this.sampling;
    this.paused = false;
    ++this.generation;
    clearTimeout(this.timer);
    this.feed?.close();
    this.feed = undefined;
    this.io.status("idle");
  }
  async drain() {
    await this.pending;
  }
  async start(interval: number) {
    this.release();
    const version = this.generation;
    this.io.status("selecting");
    try {
      const feed = await this.io.pick(() => {
        if (version === this.generation) this.sourceLost();
      });
      if (version !== this.generation) {
        feed.close();
        return;
      }
      this.feed = feed;
      this.interval = interval;
      this.record();
    } catch (e) {
      if (version === this.generation) {
        this.release();
        this.io.error(
          e instanceof DOMException && e.name === "NotAllowedError"
            ? "No source was shared. You can start a new session at any time."
            : e instanceof DOMException && ["AbortError", "NotReadableError"].includes(e.name)
              ? unavailable : String(e),
        );
      }
    }
  }
  private sourceLost() {
    this.release();
    this.io.error(unavailable);
  }
  pause() {
    if (!this.feed || this.paused) return;
    ++this.sampling;
    clearTimeout(this.timer);
    this.feed.enable(false);
    this.paused = true;
    this.io.status("paused");
  }
  resume() {
    if (!this.paused || !this.feed) return;
    if (!this.feed.enable(true)) return this.sourceLost();
    this.paused = false;
    this.record(true);
  }
  private record(resumed = false) {
    const feed = this.feed!;
    const sampling = ++this.sampling;
    this.io.status("recording");
    const tick = async () => {
      await this.pending;
      if (sampling !== this.sampling) return;
      this.pending = (async () => {
        this.io.busy(true);
        try {
          const frame = await feed.frame();
          if (sampling === this.sampling) await this.io.save(frame);
        } catch (e) {
          if (sampling === this.sampling) {
            this.release();
            this.io.error(e instanceof DOMException &&
              ["AbortError", "NotReadableError"].includes(e.name) ? unavailable : String(e));
          }
        } finally {
          this.io.busy(false);
        }
      })();
      await this.pending;
      if (sampling === this.sampling) this.timer = setTimeout(tick, this.interval);
    };
    // Let the enabled track refresh before sampling the resumed source.
    if (resumed) this.timer = setTimeout(tick, this.interval);
    else void tick();
  }
}

const unavailable = "Sharing ended or the selected source is unavailable. Start capture again and select a window other than Chronos, or a display.";
