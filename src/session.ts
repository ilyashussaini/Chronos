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
  release(status: "idle" | "paused" = "idle") {
    ++this.generation;
    clearTimeout(this.timer);
    this.feed?.close();
    this.feed = undefined;
    this.io.status(status);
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
        if (version === this.generation) this.release();
      });
      if (version !== this.generation) {
        feed.close();
        return;
      }
      this.feed = feed;
      this.io.status("recording");
      const tick = async () => {
        await this.pending;
        if (version !== this.generation) return;
        this.pending = (async () => {
          this.io.busy(true);
          try {
            const frame = await feed.frame();
            if (this.generation === version) await this.io.save(frame);
          } catch (e) {
            if (this.generation === version) this.release();
            this.io.error(String(e));
          } finally {
            this.io.busy(false);
          }
        })();
        await this.pending;
        if (version === this.generation)
          this.timer = setTimeout(tick, interval);
      };
      void tick();
    } catch (e) {
      if (version === this.generation) {
        this.release();
        this.io.error(
          e instanceof DOMException && e.name === "NotAllowedError"
            ? "No source was shared. You can start a new session at any time."
            : String(e),
        );
      }
    }
  }
}
