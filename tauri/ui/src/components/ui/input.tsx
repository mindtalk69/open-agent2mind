import * as React from "react";
import { cn } from "../../lib/utils";

export interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {}

const Input = React.forwardRef<HTMLInputElement, InputProps>(
  ({ className, type, ...props }, ref) => (
    <input
      ref={ref}
      type={type ?? "text"}
      className={cn(
        "h-9 w-full rounded-[var(--radius-sm)] border border-[var(--input)] bg-[var(--input-bg)] px-2.5 text-sm text-[var(--input-color)] outline-none transition-colors placeholder:text-[var(--muted-foreground)] placeholder:opacity-80 focus-visible:border-[var(--primary-border)] focus-visible:shadow-[0_0_0_3px_var(--selection-soft)] disabled:cursor-not-allowed disabled:opacity-60 data-[mono=true]:font-[var(--font-mono)] data-[mono=true]:text-[13px]",
        className,
      )}
      {...props}
    />
  ),
);
Input.displayName = "Input";

export { Input };
