/** Generate a root in the shared Foundation indexed identity format. */
export function newEventId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return `id1_${Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('')}`;
}
