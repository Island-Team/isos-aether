/** Split a current graph path into its editor tree coordinates. */
export function nodePathParts(path: string): [string, string, string, string] | undefined {
  const [core, first, second, third, fourth, ...extra] = path.split('/');
  if (!first || !second || !third || extra.length) return;
  if (core === 'eos') {
    if (fourth) return [`eos/${first}`, second, third, fourth];
  } else if ((core === 'isos' || core === 'ei') && fourth === undefined) {
    return [core, first, second, third];
  }
}

const escapePointer = (value: string): string => value.replace(/~/g, '~0').replace(/\//g, '~1');

/** Graph validation can report paths in the saved graph or the owner projection. */
export function nodeInputPointers(path: string, input: string): string[] {
  const parts = nodePathParts(path);
  if (!parts) return [];
  const [core, layer, group, id] = parts.map(escapePointer);
  const port = escapePointer(input);
  return [
    `/nodes/${escapePointer(path)}/inputs/${port}`,
    `/cores/${core}/layers/${layer}/groups/${group}/nodes/${id}/inputs/${port}`,
  ];
}
