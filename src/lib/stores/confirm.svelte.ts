export interface ConfirmOptions {
  title: string;
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
}

class ConfirmStore {
  open = $state<boolean>(false);
  title = $state<string>("");
  message = $state<string>("");
  confirmLabel = $state<string>("Confirm");
  cancelLabel = $state<string>("Cancel");
  danger = $state<boolean>(false);
  private resolver: ((accepted: boolean) => void) | null = null;

  ask(opts: ConfirmOptions): Promise<boolean> {
    if (this.resolver) {
      this.resolver(false);
      this.resolver = null;
    }
    this.title = opts.title;
    this.message = opts.message;
    this.confirmLabel = opts.confirmLabel ?? "Confirm";
    this.cancelLabel = opts.cancelLabel ?? "Cancel";
    this.danger = opts.danger ?? false;
    this.open = true;
    return new Promise<boolean>((resolve) => {
      this.resolver = resolve;
    });
  }

  resolve(accepted: boolean): void {
    this.open = false;
    const fn = this.resolver;
    this.resolver = null;
    fn?.(accepted);
  }
}

export const confirmStore = new ConfirmStore();
