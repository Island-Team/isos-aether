import React, { useSyncExternalStore } from 'react';
import {
  getUiMessages,
  subscribeUiMessages,
  type UiMessageLevel,
} from '@/services/isos/ui-messages';

export interface WorkbenchNotice {
  text: string;
  level: UiMessageLevel;
  logsLabel?: string;
}

export function NoticeItems({
  notices,
  onOpenLogs,
}: {
  notices: readonly WorkbenchNotice[];
  onOpenLogs?: () => void;
}): React.ReactElement {
  const unique = new Map<string, WorkbenchNotice>();
  for (const notice of notices) {
    const text = notice.text.trim();
    if (text && !unique.has(text)) unique.set(text, notice);
  }
  return (
    <>
      {[...unique].map(([text, notice]) => (
        <div
          key={text}
          role={notice.level === 'error' ? 'alert' : 'status'}
          className="isos-workbench__notice"
          data-level={notice.level}
          data-tooltip={text}
        >
          {text}
          {notice.logsLabel && onOpenLogs && (
            <button type="button" onClick={onOpenLogs}>
              {notice.logsLabel}
            </button>
          )}
        </div>
      ))}
    </>
  );
}

export function UiMessages({
  notices,
  onOpenLogs,
}: {
  notices: readonly WorkbenchNotice[];
  onOpenLogs: () => void;
}): React.ReactElement {
  const messages = useSyncExternalStore(subscribeUiMessages, getUiMessages);
  return <NoticeItems notices={[...notices, ...messages]} onOpenLogs={onOpenLogs} />;
}
