import { useCallback, useId, useState, type ReactNode } from 'react';

export function CollapsibleFieldset({
  title,
  children,
  disabled,
}: {
  title: ReactNode;
  children: ReactNode;
  disabled?: boolean;
}): React.ReactElement {
  const [open, setOpen] = useState(false);
  const id = useId();
  const fenceFocus = useCallback(
    (element: HTMLDivElement | null) => {
      if (element) element.inert = !open;
    },
    [open],
  );
  return (
    <fieldset className="control-fieldset" data-expanded={open} disabled={disabled}>
      <legend>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setOpen(!open)}
        >
          {title}
        </button>
      </legend>
      <div id={id} ref={fenceFocus} aria-hidden={!open} className="control-fieldset__fold">
        <div className="control-fieldset__clip">
          <div className="control-fieldset__content">{children}</div>
        </div>
      </div>
    </fieldset>
  );
}
