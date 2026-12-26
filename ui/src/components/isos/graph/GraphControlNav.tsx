import React from 'react';
import Server from 'lucide-react/icons/server';
import Library from 'lucide-react/icons/library';
import Settings from 'lucide-react/icons/settings';
import SlidersHorizontal from 'lucide-react/icons/sliders-horizontal';
import Waypoints from 'lucide-react/icons/waypoints';
import type { Language } from '@/types';

const panels = [
  { tab: 'graph', id: 'node-graph-inspector', Icon: SlidersHorizontal },
  { tab: 'library', id: 'node-graph-library-panel', Icon: Library },
  { tab: 'wiring', id: 'node-graph-wiring', Icon: Waypoints },
  { tab: 'deployment', id: 'node-graph-deployment', Icon: Server },
  { tab: 'settings', id: 'node-graph-settings', Icon: Settings },
] as const;

export type ControlTab = (typeof panels)[number]['tab'];

interface Props {
  lang: Language;
  catalogLabel: string;
  selected: ControlTab;
  onSelect: (tab: ControlTab) => void;
  hasSettings: boolean;
}

export function GraphControlNav({
  lang,
  catalogLabel,
  selected,
  onSelect,
  hasSettings,
}: Props): React.ReactElement {
  const cn = lang === 'cn';
  const labels = {
    graph: cn ? '图控制' : 'Graph controls',
    library: catalogLabel,
    wiring: cn ? '布线指南' : 'Wiring guide',
    deployment: cn ? '部署' : 'Deployment',
    settings: cn ? '设置' : 'Settings',
  };
  return (
    <nav className="node-graph-control-tabs" aria-label={cn ? '控制面板' : 'Control panels'}>
      {panels.map(({ tab, id, Icon }) =>
        tab === 'settings' && !hasSettings ? null : (
          <button
            key={tab}
            type="button"
            aria-pressed={selected === tab}
            aria-controls={id}
            onClick={() => onSelect(tab)}
          >
            <Icon aria-hidden="true" size={16} />
            {labels[tab]}
          </button>
        ),
      )}
    </nav>
  );
}
