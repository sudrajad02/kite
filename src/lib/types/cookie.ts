export interface CookieRecord {
  id: string;
  domain: string;
  path: string;
  name: string;
  value: string;
  secure: boolean;
  httpOnly: boolean;
  expiresAt: number | null;
}
