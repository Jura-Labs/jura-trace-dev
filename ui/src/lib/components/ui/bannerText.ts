// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Drop a leading "Error:", "Failed:" or "Verification failed:" style label
 * from a message, because the error banner already says it is an error
 * (DES-023). Capitalises the first remaining letter.
 */
export function stripLeadingLabel(message: string): string {
  const m = message.trim().replace(/^(?:[A-Z][\w ]{0,30}?\s)?(?:error|failed|failure|warning)\s*:\s*/i, '');
  return m.length > 0 ? m.charAt(0).toUpperCase() + m.slice(1) : message.trim();
}
