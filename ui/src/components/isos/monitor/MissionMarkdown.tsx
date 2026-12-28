import {
  readJsonContainer,
  StructuredCode,
  StructuredValue,
} from '@/components/ui/StructuredValue';
import ReactMarkdown from 'react-markdown';

export function MissionMarkdown({ text }: { text: string }): React.ReactElement {
  const value = readJsonContainer(text);
  if (value !== undefined) return <StructuredValue value={value} />;
  return (
    <div className="mission-monitor__markdown">
      <ReactMarkdown
        skipHtml
        urlTransform={(url) => (/^(https?:\/\/|#)/i.test(url) ? url : '')}
        components={{
          code: ({ node: _node, ...props }) => <StructuredCode {...props} />,
          pre: ({ node, children }) => {
            const code = node?.children[0];
            const literal = code?.type === 'element' && code.tagName === 'code' && code.children[0];
            const parsed =
              literal && literal.type === 'text' ? readJsonContainer(literal.value) : undefined;
            return parsed === undefined ? (
              <pre>{children}</pre>
            ) : (
              <StructuredValue value={parsed} />
            );
          },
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
