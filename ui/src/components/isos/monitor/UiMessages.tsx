import React, { useSyncExternalStore } from 'react';
import type { Language } from '@/types';
import { getUiMessages, subscribeUiMessages } from '@/services/isos/ui-messages';

export function UiMessages({ lang }: { lang: Language }): React.ReactElement {
  const messages = useSyncExternalStore(subscribeUiMessages, getUiMessages);
  return (
    <div className="isos-ui-messages" aria-label={lang === 'cn' ? '通知' : 'Notifications'}>
      {messages.map((message) => (
        <div
          key={message.id}
          role={message.level === 'error' ? 'alert' : 'status'}
          className="isos-workbench__notice"
          data-level={message.level}
          title={message.text}
        >
          <span>{message.text}</span>
        </div>
      ))}
    </div>
  );
}
