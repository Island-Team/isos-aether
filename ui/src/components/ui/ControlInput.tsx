import { useRef, type InputHTMLAttributes } from 'react';

export function ControlInput(props: InputHTMLAttributes<HTMLInputElement>): React.ReactElement {
  const input = useRef<HTMLInputElement>(null);
  if (props.type !== 'number') return <input {...props} />;

  const adjust = (direction: number): void => {
    const field = input.current;
    if (!field || field.readOnly || field.matches(':disabled')) return;
    const before = field.value;
    const step = field.step;
    if (step === 'any') field.step = '1';
    try {
      direction > 0 ? field.stepUp() : field.stepDown();
    } finally {
      field.step = step;
    }
    if (field.value !== before) field.dispatchEvent(new Event('input', { bubbles: true }));
    field.focus();
  };

  return (
    <span className="control-number">
      <input {...props} ref={input} />
      <span className="control-number__steps">
        {[1, -1].map((direction) => (
          <button
            type="button"
            className="icon-only"
            key={direction}
            aria-label={direction > 0 ? 'Increase' : 'Decrease'}
            disabled={props.disabled || props.readOnly}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => adjust(direction)}
          >
            {direction > 0 ? '▴' : '▾'}
          </button>
        ))}
      </span>
    </span>
  );
}
