import { Fragment } from 'react';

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

/** Display records and arrays as named fields, including at nested paths. */
export function StructuredValue({ value, formatText = String }: { value: unknown; formatText?: (text: string) => string }): React.ReactElement {
  if (value === null || value === undefined) return <span>—</span>;
  if (Array.isArray(value)) return value.length
    ? <ol className="control-value-array">{value.map((item, index) => <li key={index}><StructuredValue value={item} formatText={formatText} /></li>)}</ol>
    : <span>—</span>;
  if (typeof value !== 'object') return <span>{formatText(String(value))}</span>;
  const fields = Object.entries(value);
  return fields.length ? <dl className="control-value-list">{fields.map(([name, item]) => (
    <div key={name}><dt>{formatText(name)}</dt><dd><StructuredValue value={item} formatText={formatText} /></dd></div>
  ))}</dl> : <span>—</span>;
}

function readJsonContainer(text: string): object | undefined {
  if (!/^[{\[]/.test(text)) return;
  try {
    const value: unknown = JSON.parse(text);
    if (value !== null && typeof value === 'object') return value;
  } catch { /* Ordinary text can start with punctuation. */ }
}

export function StructuredText({ text, formatText = String }: { text: string; formatText?: (text: string) => string }): React.ReactElement {
  const value = readJsonContainer(text.trim());
  if (value) return <StructuredValue value={value} formatText={formatText} />;
  return <>{text.split(/(```(?:json)?[ \t]*\r?\n[\s\S]*?\r?\n```)/gi).map((part, index) => {
    const block = part.match(/^```(?:json)?[ \t]*\r?\n([\s\S]*?)\r?\n```$/i);
    const parsed = block && readJsonContainer(block[1].trim());
    return <Fragment key={index}>{parsed ? <StructuredValue value={parsed} formatText={formatText} /> : formatText(part)}</Fragment>;
  })}</>;
}
