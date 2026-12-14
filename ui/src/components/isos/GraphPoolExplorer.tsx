import File from 'lucide-react/icons/file';
import { ExplorerFolderIcon } from '@/components/ui/ExplorerFolderIcon';
import { useEffect, useState } from 'react';
import type { Language } from '@/types';
import { GRAPH_PLANES, type GraphPlane } from './graph-canvas-state';
import { planeLabel } from './GraphPlanes';

interface FolderProps {
  name: string;
  label: string;
  active: boolean;
  plane: GraphPlane;
  planes: readonly GraphPlane[];
  lang: Language;
  busy: boolean;
  onOpen: (name: string, plane: GraphPlane) => void;
}

function GraphFolder({
  name,
  label,
  active,
  plane,
  planes,
  lang,
  busy,
  onOpen,
}: FolderProps): React.ReactElement {
  const [expanded, setExpanded] = useState(active);
  useEffect(() => {
    if (active) setExpanded(true);
  }, [active]);

  return (
    <details
      className="graph-pool-explorer__folder"
      data-graph={name}
      open={expanded}
      onToggle={(event) => setExpanded(event.currentTarget.open)}
    >
      <summary><ExplorerFolderIcon />{label}</summary>
      <ul aria-label={label}>
        {planes.map((item) => (
          <li key={item}>
            <button
              type="button"
              aria-current={active && item === plane ? 'page' : undefined}
              disabled={busy}
              onClick={() => onOpen(name, item)}
            >
              <File aria-hidden="true" />
              {planeLabel(item, lang)}
            </button>
          </li>
        ))}
      </ul>
    </details>
  );
}

interface Props {
  names: string[];
  activeName: string;
  hasGraph: boolean;
  plane: GraphPlane;
  lang: Language;
  busy: boolean;
  onOpen: FolderProps['onOpen'];
  activePlanes?: readonly GraphPlane[];
}

export function GraphPoolExplorer({
  names,
  activeName,
  hasGraph,
  activePlanes = GRAPH_PLANES,
  ...folder
}: Props): React.ReactElement {
  const cn = folder.lang === 'cn';
  const folders = [...new Set([...names, ...(hasGraph ? [activeName] : [])])];
  return (
    <nav className="graph-pool-explorer" aria-label={cn ? '图库' : 'Graph pool'}>
      {folders.length ? (
        folders.map((name) => (
          <GraphFolder
            key={name}
            name={name}
            label={name || (cn ? '未保存的图' : 'Unsaved graph')}
            active={hasGraph && name === activeName}
            planes={name === activeName ? activePlanes : GRAPH_PLANES}
            {...folder}
          />
        ))
      ) : (
        <p>{cn ? '图库为空。' : 'The graph pool is empty.'}</p>
      )}
    </nav>
  );
}
