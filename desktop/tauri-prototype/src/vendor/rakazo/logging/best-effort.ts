/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
/**
 * Awaits work whose failure the caller can ignore, such as cleanup. It never rejects: a failure
 * resolves to undefined when the optional renderer chunk is unavailable.
 * Pass the `signal` the work ran under when its owner can abort with a reason of their own, as a
 * closed request does.
 */
export async function bestEffort<T>(
  label: string,
  attempt: PromiseLike<T> | undefined,
  signal?: AbortSignal,
): Promise<T | undefined> {
  try {
    return await attempt;
  } catch (error) {
    // In TasselBot's native host, keep optional renderer chunk errors out of console/log payloads.
    // The caller retains the original text when an optional renderer is unavailable.
    void label;
    void error;
    void signal;
    return undefined;
  }
}

