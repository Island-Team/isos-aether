import { getNodeGraph, type NodeGraph } from './node-graph';
import { subscribeRuntimeStatus } from './runtime-status-stream';

/** Keep the shell's saved graph current without revalidating on every tab return. */
export function subscribeSavedGraph(listener: (document: { revision: string; graph: NodeGraph } | null) => void): () => void {
  let disposed = false;
  let request = 0;
  let savedRevision = '';
  let graphAvailable = false;
  let requestedRevision = '';
  let expectedRevision = '';
  let streamConnected = false;
  const refresh = async (): Promise<void> => {
    const current = ++request;
    try { const document = await getNodeGraph(); if (!disposed && current === request) { graphAvailable = true; savedRevision = document.revision; requestedRevision = document.revision; listener({ revision: document.revision, graph: document.graph }); } }
    catch { if (!disposed && current === request) { graphAvailable = false; requestedRevision = ''; listener(null); } }
  };
  void refresh();
  const unsubscribe = subscribeRuntimeStatus((snapshot) => {
    streamConnected = snapshot !== null;
    const revision = snapshot?.process_status.saved_revision;
    if (revision) expectedRevision = revision;
    if (revision && revision !== savedRevision && revision !== requestedRevision) { requestedRevision = revision; void refresh(); }
  });
  const needsRefresh = (): boolean => !streamConnected || !!expectedRevision && expectedRevision !== savedRevision;
  const timer = window.setInterval(() => { if (document.visibilityState === 'visible' && needsRefresh()) void refresh(); }, 30_000);
  const onVisible = (): void => { if (document.visibilityState === 'visible' && (!graphAvailable || !!expectedRevision && expectedRevision !== savedRevision)) void refresh(); };
  document.addEventListener('visibilitychange', onVisible);
  return () => { disposed = true; unsubscribe(); window.clearInterval(timer); document.removeEventListener('visibilitychange', onVisible); };
}
