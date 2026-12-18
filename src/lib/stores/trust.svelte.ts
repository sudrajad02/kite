import { formatKiteError } from "$lib/api/errors";
import { getWorkspaceTrustStatus, setWorkspaceTrust } from "$lib/api/trust";
import type { WorkspaceTrustStatus } from "$lib/types/script";

class TrustStore {
  status = $state<WorkspaceTrustStatus | null>(null);
  modalOpen = $state<boolean>(false);
  bannerDismissed = $state<boolean>(false);
  pendingReason = $state<string | null>(null);
  loading = $state<boolean>(false);
  error = $state<string | null>(null);

  private pendingRetry: (() => Promise<void>) | null = null;

  hasPendingRetry = $derived<boolean>(this.pendingRetry !== null);

  async loadForWorkspace(rootPath: string | null): Promise<void> {
    this.bannerDismissed = false;
    this.error = null;
    if (!rootPath) {
      this.status = null;
      return;
    }
    try {
      this.status = await getWorkspaceTrustStatus(rootPath);
    } catch (err) {
      this.error = formatKiteError(err);
    }
  }

  openReviewModal(reason: string | null = null): void {
    this.pendingReason = reason;
    this.pendingRetry = null;
    this.error = null;
    this.modalOpen = true;
  }

  promptTrust(reason: string, onTrustedRetry?: () => Promise<void>): void {
    this.pendingReason = reason;
    this.pendingRetry = onTrustedRetry ?? null;
    this.error = null;
    this.modalOpen = true;
  }

  closeModal(): void {
    this.modalOpen = false;
    this.pendingReason = null;
    this.pendingRetry = null;
    this.error = null;
  }

  async setTrust(trusted: boolean): Promise<void> {
    const root = this.status?.workspaceRoot;
    if (!root) return;
    this.loading = true;
    this.error = null;
    try {
      this.status = await setWorkspaceTrust(root, trusted);
      const retry = trusted ? this.pendingRetry : null;
      this.modalOpen = false;
      this.pendingReason = null;
      this.pendingRetry = null;
      if (retry) {
        await retry();
      }
    } catch (err) {
      this.error = formatKiteError(err);
    } finally {
      this.loading = false;
    }
  }
}

export const trustStore = new TrustStore();
