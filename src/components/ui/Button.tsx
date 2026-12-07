import type { ComponentChildren, HTMLAttributes } from "preact";
import styles from "@/styles/ui/Button.module.css";

export type ButtonVariant =
  | "primary"
  | "accent"
  | "secondary"
  | "danger"
  | "dangerOutline"
  | "ghost";
export type ButtonSize = "sm" | "md";

export interface ButtonProps
  extends Omit<HTMLAttributes<HTMLButtonElement>, "size"> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  fullWidth?: boolean;
  leftIcon?: ComponentChildren;
  disabled?: boolean;
  type?: "button" | "submit" | "reset";
  children?: ComponentChildren;
}

export function Button({
  variant = "secondary",
  size = "md",
  fullWidth = false,
  leftIcon,
  class: className,
  type = "button",
  children,
  ...rest
}: ButtonProps) {
  const classes = [
    styles.btn,
    styles[variant],
    styles[size],
    fullWidth ? styles.fullWidth : "",
    className ?? "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <button type={type} class={classes} {...rest}>
      {leftIcon}
      {children}
    </button>
  );
}
