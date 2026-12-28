import type { Language } from '@/types';

interface Props {
  lang: Language;
  canvasActive: boolean;
  node?: { selected: boolean; focused: boolean; canDelete: boolean };
}

export function GraphShortcutHints({ lang, canvasActive, node }: Props): React.ReactElement {
  const cn = lang === 'cn';
  return (
    <span className="canvas-hint canvas-hint--shortcuts">
      <span>
        <kbd>Tab</kbd> {cn ? '切换图层' : 'Switch layers'}
      </span>
      <span>
        <kbd>H</kbd> {cn ? '显示或隐藏监控' : 'Toggle Monitor'}
      </span>
      {canvasActive && !node && (
        <span>
          {cn ? '空格 + 拖动 / 中键拖动：平移画布' : 'Space + drag / Middle-drag: pan canvas'}
        </span>
      )}
      {canvasActive && node && (
        <>
          {!node.selected && (
            <span>
              {node.focused ? (
                <>
                  <kbd>Enter</kbd> / <kbd>{cn ? '空格' : 'Space'}</kbd>{' '}
                  {cn ? '选中节点' : 'Select node'}
                </>
              ) : cn ? (
                '点击选中节点'
              ) : (
                'Click to select node'
              )}
            </span>
          )}
          {node.selected && (
            <>
              <span>
                <kbd>R</kbd> {cn ? '水平镜像选中节点' : 'Mirror selected nodes'}
              </span>
              {node.canDelete && (
                <span>
                  <kbd>Delete</kbd> / <kbd>Backspace</kbd>{' '}
                  {cn ? '删除选中节点' : 'Delete selected nodes'}
                </span>
              )}
              {node.focused && (
                <span>
                  <kbd>↑ ↓ ← →</kbd>{' '}
                  {cn
                    ? '移动选中节点，按住 Shift 加大步长'
                    : 'Move selected nodes, hold Shift for larger steps'}
                </span>
              )}
            </>
          )}
        </>
      )}
    </span>
  );
}
