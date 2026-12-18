export type ToastVariant = "info" | "success" | "error";

class ToastStore {
  message = $state<string | null>(null);
  variant = $state<ToastVariant>("info");
  private timer: ReturnType<typeof setTimeout> | null = null;

  show(message: string, variant: ToastVariant = "info", durationMs = 3400): void {
    this.message = message;
    this.variant = variant;
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.message = null;
    }, durationMs);
  }

  info(message: string): void {
    this.show(message, "info");
  }

  success(message: string): void {
    this.show(message, "success");
  }

  error(message: string): void {
    this.show(message, "error", 4800);
  }

  dismiss(): void {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
    this.message = null;
  }
}

export const toastStore = new ToastStore();
