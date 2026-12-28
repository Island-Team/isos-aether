import { Fragment, useState } from 'react';

export function DescriptionFields({
  fields,
}: {
  fields: ReadonlyArray<readonly [string, React.ReactNode]>;
}): React.ReactElement {
  return (
    <>
      {fields.map(([label, value]) => (
        <Fragment key={label}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </Fragment>
      ))}
    </>
  );
}

const PREVIEW_LENGTH = 96;

/** Short payloads fit inline. Larger ones expose the complete formatted JSON on demand. */
export function StructuredValue({
  value,
  formatText = String,
}: {
  value: unknown;
  formatText?: (text: string) => string;
}): React.ReactElement {
  const [open, setOpen] = useState(false);
  if (value === undefined) return <span>—</span>;
  if (value === null || (typeof value !== 'object' && typeof value !== 'string'))
    return <span>{formatText(String(value))}</span>;

  const compact = formatText(JSON.stringify(value));
  if (compact.length <= PREVIEW_LENGTH) return <code className="control-json">{compact}</code>;
  return (
    <details
      className="control-json-details"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>
        <code>{compact.slice(0, PREVIEW_LENGTH - 1)}…</code>
      </summary>
      {open && <pre>{JSON.stringify(value, null, 2).split('\n').map(formatText).join('\n')}</pre>}
    </details>
  );
}

function readJsonContainer(text: string): object | undefined {
  if (!/^[{\[]/.test(text)) return;
  try {
    const value: unknown = JSON.parse(text);
    if (value !== null && typeof value === 'object') return value;
  } catch {
    /* Ordinary text can start with punctuation. */
  }
}

export function StructuredText({
  text,
  formatText = String,
}: {
  text: string;
  formatText?: (text: string) => string;
}): React.ReactElement {
  const value = readJsonContainer(text.trim());
  if (value) return <StructuredValue value={value} formatText={formatText} />;
  return (
    <>
      {text.split(/(```(?:json)?[ \t]*\r?\n[\s\S]*?\r?\n```)/gi).map((part, index) => {
        const block = part.match(/^```(?:json)?[ \t]*\r?\n([\s\S]*?)\r?\n```$/i);
        const parsed = block && readJsonContainer(block[1].trim());
        return (
          <Fragment key={index}>
            {parsed ? <StructuredValue value={parsed} formatText={formatText} /> : formatText(part)}
          </Fragment>
        );
      })}
    </>
  );
}
