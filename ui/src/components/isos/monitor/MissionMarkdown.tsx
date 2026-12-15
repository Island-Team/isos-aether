import ReactMarkdown from 'react-markdown';

export function MissionMarkdown({ text }: { text: string }): React.ReactElement {
  return (
    <div className="mission-monitor__markdown">
      <ReactMarkdown
        skipHtml
        urlTransform={(url) => (/^(https?:\/\/|#)/i.test(url) ? url : '')}
        components={{
          img: ({ alt }) => <span>{alt}</span>,
          a: ({ href, children }) =>
            href ? (
              <a href={href} target="_blank" rel="noreferrer noopener">
                {children}
              </a>
            ) : (
              <span>{children}</span>
            ),
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}
