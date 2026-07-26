export function labelFromPath(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] || path;
}

export function toDirName(displayName: string): string {
  return displayName.charAt(0).toLowerCase() + displayName.slice(1);
}
