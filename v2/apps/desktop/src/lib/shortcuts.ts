export function commandShortcut(key: string, platform?: string): string {
  const mac =
    platform === "macos" ||
    (!platform && typeof navigator !== "undefined" && navigator.platform.startsWith("Mac"));
  return mac ? `⌘${key}` : `Ctrl+${key}`;
}
