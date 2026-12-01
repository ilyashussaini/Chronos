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

export async function pick(ended: () => void): Promise<Feed> {
  if (!navigator.mediaDevices?.getDisplayMedia)
    throw new Error(
      "Install the current Microsoft Edge WebView2 Runtime to use the source picker.",
    );
  const stream = await navigator.mediaDevices.getDisplayMedia({
    audio: false,
    video: { frameRate: { ideal: 1, max: 2 } },
  });
  const video = document.createElement("video");
  video.muted = true;
  const track = stream.getVideoTracks()[0];
  const surface = track.getSettings().displaySurface;
  const fallback =
    surface === "monitor"
      ? "Selected display"
      : surface === "window"
        ? "Selected window"
        : surface === "browser"
          ? "Selected tab"
          : "Selected source";
  const source =
    track.label && !track.label.includes("://") ? track.label : fallback;
  const close = () => {
    stream.getTracks().forEach((t) => t.stop());
    video.pause();
    video.srcObject = null;
  };
  track.addEventListener("ended", ended, { once: true });
  video.srcObject = stream;
  // Return ownership of the stream immediately, even while the first frame is loading.
  const playing = video.play();
  playing.catch(() => {});
  return {
    close,
    async frame() {
      await playing;
      if (track.readyState !== "live" || track.muted || !video.videoWidth)
        throw new Error(
          "The selected source is unavailable. Select it again to resume.",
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
        source,
      };
    },
  };
}
