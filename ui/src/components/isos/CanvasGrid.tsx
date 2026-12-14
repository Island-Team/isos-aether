import 'reactflow/dist/style.css';
import { Background, BackgroundVariant } from 'reactflow';
import { GRAPH_GRID } from './graph-canvas-state';

export function CanvasGrid(): React.ReactElement {
  return <Background variant={BackgroundVariant.Dots} gap={GRAPH_GRID} size={1.5} color="var(--border-hover)" id="graph-grid" />;
}
