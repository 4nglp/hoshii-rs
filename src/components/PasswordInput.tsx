import { forwardRef, useState, type InputHTMLAttributes } from "react";

type Props = Omit<InputHTMLAttributes<HTMLInputElement>, "type"> & { label?: string };

/** Password field with a show/hide toggle. Hidden by default. */
export const PasswordInput = forwardRef<HTMLInputElement, Props>(function PasswordInput(
  { className = "", label = "password", ...rest },
  ref,
) {
  const [shown, setShown] = useState(false);
  return (
    <div className="flex">
      <input
        ref={ref}
        type={shown ? "text" : "password"}
        autoComplete="off"
        spellCheck={false}
        className={`input font-mono ${className}`}
        {...rest}
      />
      <button
        type="button"
        className="btn btn-sm -ml-[3px] shrink-0 shadow-none!"
        aria-pressed={shown}
        aria-label={shown ? `Hide ${label}` : `Show ${label}`}
        title={shown ? "Hide" : "Show"}
        onClick={() => setShown((s) => !s)}
      >
        {shown ? "Hide" : "Show"}
      </button>
    </div>
  );
});
