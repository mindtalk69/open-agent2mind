import { cva, type VariantProps } from "class-variance-authority";
import * as React from "react";
import { cn } from "../../lib/utils";

const buttonVariants = cva(
  "inline-flex h-9 items-center justify-center gap-2 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--button-border)] px-3.5 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-[var(--primary)] focus-visible:outline-offset-2 disabled:pointer-events-none disabled:opacity-60 [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default:
          "[background:var(--button-bg)] hover:[background:var(--button-hover-bg)]",
        primary:
          "border-transparent text-[var(--primary-foreground)] [background:var(--primary)] hover:[background:var(--primary)]",
        ghost:
          "border-transparent text-[var(--muted-foreground)] [background:transparent] hover:[background:var(--button-ghost-hover)] hover:text-[var(--foreground)]",
        danger:
          "border-[var(--danger-border)] [background:var(--danger-bg)] hover:[background:var(--danger-bg)] text-[var(--danger-fg)]",
      },
      size: {
        default: "h-9",
        sm: "h-[30px] px-2.5 text-[13px]",
        block: "h-9 w-full",
      },
    },
    defaultVariants: { variant: "default", size: "default" },
  },
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {}

const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, type, ...props }, ref) => (
    <button
      ref={ref}
      type={type ?? "button"}
      className={cn(buttonVariants({ variant, size }), className)}
      {...props}
    />
  ),
);
Button.displayName = "Button";

export { Button, buttonVariants };
