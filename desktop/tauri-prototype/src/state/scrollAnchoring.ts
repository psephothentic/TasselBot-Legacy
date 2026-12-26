export function isNearTranscriptEnd(
  scrollHeight: number,
  scrollTop: number,
  clientHeight: number,
  threshold = 48,
): boolean {
  return scrollHeight - scrollTop - clientHeight <= threshold;
}

export function restoredTranscriptScrollTop(
  savedScrollTop: number | undefined,
  scrollHeight: number,
  clientHeight: number,
): number {
  const maximum = Math.max(0, scrollHeight - clientHeight);
  return savedScrollTop === undefined
    ? maximum
    : Math.min(Math.max(0, savedScrollTop), maximum);
}
