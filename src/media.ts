import { sourceName } from "./search";
import type { Feed } from "./session";

async function encode(
  canvas: HTMLCanvasElement,
  type: string,
): Promise<string> {
  const blob = await new Promise<Blob>((resolve, reject) =>
    canvas.toBlob(
      (value) =>
        value ? resolve(value) : reject(new Error("Frame encoding failed")),
      type,
      0.76,
    ),
  );
  const data = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
  return data.slice(data.indexOf(",") + 1);
}

export async function pick(ended: () => void, ownWindow: string | null): Promise<Feed> {
  if (!navigator.mediaDevices?.getDisplayMedia)
    throw new Error(
      "Install the current Microsoft Edge WebView2 Runtime to use the source picker.",
    );
  const stream = await navigator.mediaDevices.getDisplayMedia({
    selfBrowserSurface: "exclude",
    audio: false,
    video: { frameRate: { ideal: 1, max: 2 } },
  } as DisplayMediaStreamOptions);
  const video = document.createElement("video");
  video.muted = true;
  const track = stream.getVideoTracks()[0];
  const label = track.label.trim();
  const windowId = /^window:(\d+)(?::\d+)*$/i.exec(label)?.[1];
  const ownTitle = /^Chronos(?: · (?:Memory archive|Capture off|Choosing source|Recording|Paused))?$/i;
  if (track.getSettings().displaySurface !== "monitor" &&
      ((ownWindow && windowId === ownWindow) || ownTitle.test(label))) {
    stream.getTracks().forEach((t) => t.stop());
    throw new Error("Chronos cannot record its own window. Start capture again and choose another window or a display.");
  }
  const streamId = crypto.randomUUID();
  const source = sourceName(track.label, track.getSettings().displaySurface);
  const close = () => {
    track.removeEventListener("ended", ended);
    stream.getTracks().forEach((t) => t.stop());
    video.pause();
    video.srcObject = null;
  };
  track.addEventListener("ended", ended, { once: true });
  video.srcObject = stream;
  // Return ownership of the stream immediately, even while the first frame is loading.
  // Some protected or unavailable sources never deliver a playable frame.
  let timeout: ReturnType<typeof setTimeout>;
  const playing = Promise.race([
    video.play(),
    new Promise<never>((_, reject) => {
      timeout = setTimeout(() => reject(new DOMException(
        "Source did not become readable", "NotReadableError")), 10000);
    }),
  ]).finally(() => clearTimeout(timeout));
  playing.catch(() => {});
  return {
    close,
    enable(value) {
      if (track.readyState !== "live") return false;
      track.enabled = value;
      return true;
    },
    async frame() {
      await playing;
      if (track.readyState !== "live" || track.muted || !video.videoWidth)
        throw new Error(
          "The selected source is unavailable. Start capture again and select another window or display.",
        );
      const stamp = Date.now();
      const canvas = document.createElement("canvas");
      canvas.width = video.videoWidth;
      canvas.height = video.videoHeight;
      canvas.getContext("2d")!.drawImage(video, 0, 0);
      const thumb = document.createElement("canvas");
      thumb.width = Math.min(320, canvas.width);
      thumb.height = Math.max(
        1,
        Math.round((canvas.height * thumb.width) / canvas.width),
      );
      thumb
        .getContext("2d")!
        .drawImage(canvas, 0, 0, thumb.width, thumb.height);
      const [png, thumbnail] = await Promise.all([
        encode(canvas, "image/png"),
        encode(thumb, "image/jpeg"),
      ]);
      return {
        png,
        thumb: thumbnail,
        stamp,
        streamId,
        source,
      };
    },
  };
}
