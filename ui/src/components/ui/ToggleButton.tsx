import { useId, type ButtonHTMLAttributes } from 'react';

interface ToggleButtonProps
  extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children' | 'onChange' | 'onClick'> {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

export function ToggleButton({
  label,
  checked,
  onChange,
  className,
  ...props
}: ToggleButtonProps): React.ReactElement {
  const labelId = useId();
  return (
    <span className="control-toggle-field">
      <span id={labelId}>{label}</span>
      <button
        aria-labelledby={props['aria-label'] ? undefined : labelId}
        {...props}
        type="button"
        role="switch"
        aria-checked={checked}
        className={
          className
            ? `control-toggle icon-only icon-toggle ${className}`
            : 'control-toggle icon-only icon-toggle'
        }
        onClick={() => onChange(!checked)}
      >
        <span className="control-toggle__track" aria-hidden="true" />
      </button>
    </span>
  );
}
