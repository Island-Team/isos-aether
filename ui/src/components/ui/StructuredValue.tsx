import { Fragment, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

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

const PAGE_SIZE = 6;
const TEXT_LIMIT = 160;

type ValueProps = { value: unknown; formatText?: (text: string) => string };
function ValueView({
  value,
  formatText = String,
  nested = false,
}: ValueProps & { nested?: boolean }) {
  const [open, setOpen] = useState(false);
  const [limit, setLimit] = useState(PAGE_SIZE);
  const cn = typeof document !== 'undefined' && document.documentElement.lang.startsWith('zh');
  if (typeof value === 'string') {
    const parsed = readJsonContainer(value);
    if (parsed) return <ValueView value={parsed} formatText={formatText} nested={nested} />;
    if (!value.length)
      return <span className="structured-muted">{cn ? '空字符串' : 'Empty string'}</span>;
    const text = formatText(value);
    if (text.length > TEXT_LIMIT)
      return (
        <details
          className="structured-branch"
          onToggle={(event) => setOpen(event.currentTarget.open)}
        >
          <summary>{open ? (cn ? '文本' : 'Text') : text.slice(0, TEXT_LIMIT) + '…'}</summary>
          {open && <span className="structured-text">{text}</span>}
        </details>
      );
    return <span className="structured-text">{text}</span>;
  }
  if (value === undefined || value === null)
    return <span className="structured-muted">{value === null ? 'null' : '—'}</span>;
  if (typeof value !== 'object')
    return (
      <span className={typeof value === 'boolean' ? 'structured-boolean' : 'structured-number'}>
        {formatText(String(value))}
      </span>
    );

  const array = Array.isArray(value);
  const keys = array ? [] : Object.keys(value);
  const count = array ? value.length : keys.length;
  const unit = array
    ? cn
      ? '项'
      : count === 1
        ? 'item'
        : 'items'
    : cn
      ? '个字段'
      : count === 1
        ? 'field'
        : 'fields';
  const countLabel = `${count} ${unit}`;
  if (!count) return <span className="structured-muted">{countLabel}</span>;
  const content = (!nested || open) && (
    <>
      {array ? (
        <ol className="structured-items">
          {value.slice(0, limit).map((item, i) => (
            <li key={i}>
              <ValueView value={item} nested formatText={formatText} />
            </li>
          ))}
        </ol>
      ) : (
        <dl className="structured-fields">
          {keys.slice(0, limit).map((key) => (
            <div key={key}>
              <dt>{key ? formatText(key) : cn ? '空键名' : 'Empty key'}</dt>
              <dd>
                <ValueView
                  value={(value as Record<string, unknown>)[key]}
                  nested
                  formatText={formatText}
                />
              </dd>
            </div>
          ))}
        </dl>
      )}
      {count > limit && (
        <button
          className="structured-more"
          type="button"
          onClick={() => setLimit(limit + PAGE_SIZE)}
        >
          {cn ? '显示更多' : 'Show more'} ({Math.min(limit, count)}/{count})
        </button>
      )}
    </>
  );
  return nested ? (
    <details className="structured-branch" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{countLabel}</summary>
      {content}
    </details>
  ) : (
    <div className="structured-value">{content}</div>
  );
}

export function StructuredValue(props: ValueProps): React.ReactElement {
  return <ValueView {...props} />;
}

export function readJsonContainer(raw: string): object | undefined {
  const text = raw.trim();
  if (!/^[{\[]/.test(text)) return;
  try {
    const value: unknown = JSON.parse(text);
    if (value !== null && typeof value === 'object') return value;
  } catch {
    /* Ordinary text can start with punctuation. */
  }
}

/** Keep inline code inside its paragraph while opening structured examples in a dialog. */
export function StructuredCode({ children, ...props }: React.ComponentProps<'code'>) {
  const dialog = useRef<HTMLDialogElement>(null);
  const parsed = !props.className && typeof children === 'string' && readJsonContainer(children);
  if (!parsed) return <code {...props}>{children}</code>;
  const cn = typeof document !== 'undefined' && document.documentElement.lang.startsWith('zh');
  const keys = Object.keys(parsed);
  const title = Array.isArray(parsed)
    ? cn
      ? `列表（${keys.length} 项）`
      : `List (${keys.length})`
    : keys.slice(0, 2).join(' · ') + (keys.length > 2 ? '…' : '') ||
      (cn ? '空对象' : 'Empty object');
  return (
    <>
      <button
        type="button"
        className="structured-inline"
        aria-haspopup="dialog"
        onClick={() => dialog.current?.showModal()}
      >
        {title}
      </button>
      {typeof document !== 'undefined' &&
        createPortal(
          <dialog ref={dialog} className="structured-dialog" aria-label={title}>
            <StructuredValue value={parsed} />
            <form method="dialog">
              <button type="submit">{cn ? '关闭' : 'Close'}</button>
            </form>
          </dialog>,
          document.body,
        )}
    </>
  );
}

export function StructuredText({
  text,
  formatText = String,
}: {
  text: string;
  formatText?: (text: string) => string;
}): React.ReactElement {
  const value = readJsonContainer(text);
  if (value) return <StructuredValue value={value} formatText={formatText} />;
  return (
    <>
      {text.split(/(```(?:json)?[ \t]*\r?\n[\s\S]*?\r?\n```)/gi).map((part, index) => {
        const block = part.match(/^```(?:json)?[ \t]*\r?\n([\s\S]*?)\r?\n```$/i);
        const parsed = block && readJsonContainer(block[1]);
        return (
          <Fragment key={index}>
            {parsed ? <StructuredValue value={parsed} formatText={formatText} /> : formatText(part)}
          </Fragment>
        );
      })}
    </>
  );
}
