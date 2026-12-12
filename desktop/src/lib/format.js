export function bytes(n) {
  if (!n) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), units.length - 1);
  const v = n / 1024 ** i;
  return `${v >= 100 || i === 0 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
}

export function speed(bps) {
  return bps > 0 ? `${bytes(bps)}/s` : "";
}

export function eta(t) {
  if (!t.speed || t.sent >= t.size) return "";
  const s = Math.round((t.size - t.sent) / t.speed);
  if (s < 60) return `${s}s left`;
  return `${Math.floor(s / 60)}m ${s % 60}s left`;
}

export function kind(name) {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  if (["jpg", "jpeg", "png", "gif", "webp", "heic", "bmp", "svg", "avif"].includes(ext)) return "image";
  if (["mp4", "mov", "mkv", "avi", "webm", "m4v"].includes(ext)) return "video";
  if (["mp3", "wav", "flac", "m4a", "ogg", "aac", "opus"].includes(ext)) return "audio";
  if (["zip", "rar", "7z", "tar", "gz", "xz"].includes(ext)) return "archive";
  if (["apk", "exe", "msi"].includes(ext)) return "app";
  return "doc";
}
