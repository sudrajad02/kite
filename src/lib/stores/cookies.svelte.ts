import {
  clearCookies as apiClearCookies,
  deleteCookie as apiDeleteCookie,
  listCookies,
  upsertCookie as apiUpsertCookie,
} from "$lib/api/cookie";
import { formatKiteError } from "$lib/api/errors";
import type { CookieRecord } from "$lib/types/cookie";

class CookiesStore {
  cookies = $state<CookieRecord[]>([]);
  domainFilter = $state<string>("");
  loading = $state<boolean>(false);
  error = $state<string | null>(null);

  async refresh(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      this.cookies = await listCookies(this.domainFilter.trim() || null);
    } catch (err) {
      this.error = formatKiteError(err);
    } finally {
      this.loading = false;
    }
  }

  async upsert(cookie: CookieRecord): Promise<void> {
    await apiUpsertCookie(cookie);
    await this.refresh();
  }

  async remove(id: string): Promise<void> {
    await apiDeleteCookie(id);
    this.cookies = this.cookies.filter((c) => c.id !== id);
  }

  async clear(domain?: string): Promise<void> {
    const target = domain?.trim() || null;
    await apiClearCookies(target);
    await this.refresh();
  }
}

export const cookiesStore = new CookiesStore();
